//! Deterministic offline/caller-thread signal analysis models for sound graphics.
//!
//! These types are computed outside the audio callback and never depend on game rules.
//! FFT scratch buffers, twiddle tables, bit-reversal indices, and window weights are
//! preallocated once and reused without heap allocations during analysis.

use std::f32::consts::{PI, TAU};

/// Window functions for spectral analysis and leakage control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowFunction {
    Rectangular,
    Hann,
    Hamming,
}

impl WindowFunction {
    pub fn weight(self, index: usize, length: usize) -> f32 {
        if length <= 1 {
            return 1.0;
        }
        let phase = TAU * index as f32 / (length - 1) as f32;
        match self {
            Self::Rectangular => 1.0,
            Self::Hann => 0.5 - 0.5 * phase.cos(),
            Self::Hamming => 0.54 - 0.46 * phase.cos(),
        }
    }
}

/// Spectrum curve with linear frequency axis and magnitude in dB.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumCurve {
    pub bin_hz: f32,
    pub sample_rate: u32,
    pub frequencies_hz: Vec<f32>,
    pub magnitudes_db: Vec<f32>,
    pub peak_bin: usize,
    pub peak_frequency_hz: f32,
    pub peak_db: f32,
}

impl SpectrumCurve {
    pub fn len(&self) -> usize {
        self.magnitudes_db.len()
    }

    pub fn is_empty(&self) -> bool {
        self.magnitudes_db.is_empty()
    }

    pub fn level_at(&self, bin: usize) -> f32 {
        self.magnitudes_db.get(bin).copied().unwrap_or(-160.0)
    }
}

/// Own radix-2 iterative FFT on preallocated buffers (real and imaginary parts).
pub struct SpectrumAnalyzer {
    fft_size: usize,
    sample_rate: u32,
    window: WindowFunction,
    min_db: f32,
    real: Vec<f32>,
    imag: Vec<f32>,
    window_weights: Vec<f32>,
    window_sum: f32,
    bit_reverse: Vec<usize>,
    twiddle_cos: Vec<f32>,
    twiddle_sin: Vec<f32>,
    curve: SpectrumCurve,
}

impl SpectrumAnalyzer {
    pub fn new(fft_size: usize, window: WindowFunction, sample_rate: u32, min_db: f32) -> Self {
        let size = fft_size.max(8).next_power_of_two();
        let bins = size / 2;
        let mut bit_reverse = vec![0_usize; size];
        let bits = size.trailing_zeros();
        for (index, slot) in bit_reverse.iter_mut().enumerate() {
            *slot = index.reverse_bits() >> (usize::BITS - bits);
        }
        let mut twiddle_cos = vec![0.0_f32; size / 2];
        let mut twiddle_sin = vec![0.0_f32; size / 2];
        for i in 0..size / 2 {
            let angle = TAU * i as f32 / size as f32;
            twiddle_cos[i] = angle.cos();
            twiddle_sin[i] = angle.sin();
        }
        let mut analyzer = Self {
            fft_size: size,
            sample_rate: sample_rate.max(1),
            window,
            min_db: if min_db.is_finite() {
                min_db.min(-1.0)
            } else {
                -120.0
            },
            real: vec![0.0; size],
            imag: vec![0.0; size],
            window_weights: vec![0.0; size],
            window_sum: 1.0,
            bit_reverse,
            twiddle_cos,
            twiddle_sin,
            curve: SpectrumCurve {
                bin_hz: sample_rate.max(1) as f32 / size as f32,
                sample_rate: sample_rate.max(1),
                frequencies_hz: (0..bins)
                    .map(|bin| bin as f32 * sample_rate.max(1) as f32 / size as f32)
                    .collect(),
                magnitudes_db: vec![min_db; bins],
                peak_bin: 0,
                peak_frequency_hz: 0.0,
                peak_db: -120.0,
            },
        };
        analyzer.rebuild_window();
        analyzer
    }

    pub fn fft_size(&self) -> usize {
        self.fft_size
    }

    pub fn bin_hz(&self) -> f32 {
        self.curve.bin_hz
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn set_window(&mut self, window: WindowFunction) {
        self.window = window;
        self.rebuild_window();
    }

    pub fn window(&self) -> WindowFunction {
        self.window
    }

    fn rebuild_window(&mut self) {
        let mut sum = 0.0;
        for (index, weight) in self.window_weights.iter_mut().enumerate() {
            let value = self.window.weight(index, self.fft_size);
            *weight = value;
            sum += value;
        }
        self.window_sum = sum.max(1e-6);
    }

    /// Computes normalized linear magnitudes (`2 * |X[k]| / sum(window)`) into `out`.
    /// Writes `fft_size / 2` bins and returns the number of bins written.
    pub fn magnitudes_into(&mut self, samples: &[f32], out: &mut [f32]) -> usize {
        self.forward(samples);
        let bins = self.fft_size / 2;
        let written = bins.min(out.len());
        let norm = 2.0 / self.window_sum;
        for bin in 0..written {
            let re = self.real[bin];
            let im = self.imag[bin];
            let mag = (re * re + im * im).sqrt() * norm;
            out[bin] = if mag.is_finite() { mag } else { 0.0 };
        }
        written
    }

    /// Updates the in-memory spectrum curve and returns it (no heap allocations).
    pub fn spectrum_db(&mut self, samples: &[f32]) -> &SpectrumCurve {
        self.forward(samples);
        let bins = self.fft_size / 2;
        let norm = 2.0 / self.window_sum;
        let mut best_bin = 0_usize;
        let mut best_db = self.min_db;
        for bin in 0..bins {
            let re = self.real[bin];
            let im = self.imag[bin];
            let magnitude = (re * re + im * im).sqrt() * norm;
            let db = if magnitude.is_finite() && magnitude > 0.0 {
                (20.0 * magnitude.log10()).max(self.min_db)
            } else {
                self.min_db
            };
            self.curve.magnitudes_db[bin] = db;
            if db > best_db {
                best_db = db;
                best_bin = bin;
            }
        }
        self.curve.peak_bin = best_bin;
        self.curve.peak_db = best_db;
        self.curve.peak_frequency_hz = self.curve.frequencies_hz[best_bin];
        &self.curve
    }

    fn forward(&mut self, samples: &[f32]) {
        let n = self.fft_size;
        for i in 0..n {
            let raw = samples.get(i).copied().unwrap_or(0.0);
            self.real[i] = finite_or_zero(raw) * self.window_weights[i];
            self.imag[i] = 0.0;
        }
        for i in 0..n {
            let j = self.bit_reverse[i];
            if j > i {
                self.real.swap(i, j);
            }
        }
        let mut half_span = 1_usize;
        while half_span < n {
            let span = half_span * 2;
            let twiddle_step = n / span;
            for base in (0..n).step_by(span) {
                for offset in 0..half_span {
                    let twiddle_index = offset * twiddle_step;
                    let wr = self.twiddle_cos[twiddle_index];
                    let wi = -self.twiddle_sin[twiddle_index];
                    let even = base + offset;
                    let odd = even + half_span;
                    let xr = self.real[odd] * wr - self.imag[odd] * wi;
                    let xi = self.real[odd] * wi + self.imag[odd] * wr;
                    self.real[odd] = self.real[even] - xr;
                    self.imag[odd] = self.imag[even] - xi;
                    self.real[even] += xr;
                    self.imag[even] += xi;
                }
            }
            half_span = span;
        }
    }
}

/// Runs an in-place radix-2 FFT on caller-provided complex buffers (reused allocations).
pub struct FftBuffers {
    real: Vec<f32>,
    imag: Vec<f32>,
}

impl FftBuffers {
    pub fn new(size: usize) -> Self {
        let size = size.max(8).next_power_of_two();
        Self {
            real: vec![0.0; size],
            imag: vec![0.0; size],
        }
    }

    pub fn len(&self) -> usize {
        self.real.len()
    }

    pub fn is_empty(&self) -> bool {
        self.real.is_empty()
    }

    /// Performs in-place FFT on the internal preallocated complex buffers from `samples`.
    pub fn transform(&mut self, samples: &[f32]) -> (&[f32], &[f32]) {
        let n = self.real.len();
        for i in 0..n {
            self.real[i] = finite_or_zero(samples.get(i).copied().unwrap_or(0.0));
            self.imag[i] = 0.0;
        }
        fft_in_place(&mut self.real, &mut self.imag);
        (&self.real, &self.imag)
    }

    /// Exposes internal mutable complex buffers for callers managing their own input.
    pub fn buffers_mut(&mut self) -> (&mut [f32], &mut [f32]) {
        (&mut self.real, &mut self.imag)
    }

    /// Runs an in-place radix-2 FFT on the internal complex buffers (power-of-two length).
    pub fn run(&mut self) {
        fft_in_place(&mut self.real, &mut self.imag);
    }
}

/// Deterministic in-place radix-2 Cooley–Tukey FFT on caller-owned slices (no allocations).
pub fn fft_in_place(real: &mut [f32], imag: &mut [f32]) {
    let n = real.len().min(imag.len());
    if n < 2 || !n.is_power_of_two() {
        return;
    }
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }
    let mut span = 2_usize;
    while span <= n {
        let half = span / 2;
        let angle = -TAU / span as f32;
        let (step_cos, step_sin) = (angle.cos(), angle.sin());
        for base in (0..n).step_by(span) {
            let (mut wr, mut wi) = (1.0_f32, 0.0_f32);
            for offset in 0..half {
                let even = base + offset;
                let odd = even + half;
                let xr = real[odd] * wr - imag[odd] * wi;
                let xi = real[odd] * wi + imag[odd] * wr;
                real[odd] = real[even] - xr;
                imag[odd] = imag[even] - xi;
                real[even] += xr;
                imag[even] += xi;
                let next_wr = wr * step_cos - wi * step_sin;
                wi = wr * step_sin + wi * step_cos;
                wr = next_wr;
            }
        }
        span *= 2;
    }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Min-max waveform envelope columns (preserves isolated peaks after decimation).
#[derive(Debug, Clone, PartialEq)]
pub struct MinMaxEnvelope {
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

impl MinMaxEnvelope {
    /// Groups samples into `columns` buckets and keeps exact min and max in each bucket.
    pub fn decimate(samples: &[f32], columns: usize) -> Self {
        let count = columns.max(1);
        let mut min = vec![0.0_f32; count];
        let mut max = vec![0.0_f32; count];
        if samples.is_empty() {
            return Self { min, max };
        }
        for bucket in 0..count {
            let start = bucket * samples.len() / count;
            let end = ((bucket + 1) * samples.len() / count)
                .max(start + 1)
                .min(samples.len());
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for &sample in &samples[start.min(samples.len())..end] {
                let value = finite_or_zero(sample);
                lo = lo.min(value);
                hi = hi.max(value);
            }
            if lo > hi {
                lo = 0.0;
                hi = 0.0;
            }
            min[bucket] = lo;
            max[bucket] = hi;
        }
        Self { min, max }
    }

    pub fn len(&self) -> usize {
        self.min.len()
    }

    pub fn is_empty(&self) -> bool {
        self.min.is_empty()
    }

    pub fn column(&self, index: usize) -> Option<(f32, f32)> {
        self.min
            .get(index)
            .zip(self.max.get(index))
            .map(|(a, b)| (*a, *b))
    }
}

/// Plain time/value waveform series for callers that want full-resolution samples.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeSeries {
    pub time_seconds: Vec<f32>,
    pub values: Vec<f32>,
}

impl TimeSeries {
    pub fn from_samples(samples: &[f32], sample_rate: u32) -> Self {
        let rate = sample_rate.max(1) as f32;
        Self {
            time_seconds: (0..samples.len()).map(|i| i as f32 / rate).collect(),
            values: samples.iter().map(|s| finite_or_zero(*s)).collect(),
        }
    }
}

/// One RMS and peak measurement window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopePoint {
    pub time_seconds: f32,
    pub rms: f32,
    pub peak: f32,
}

/// Windowed RMS/peak envelope over a signal.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeSeries {
    pub window_frames: usize,
    pub hop_frames: usize,
    pub points: Vec<EnvelopePoint>,
}

impl EnvelopeSeries {
    pub fn from_samples(
        samples: &[f32],
        sample_rate: u32,
        window_frames: usize,
        hop_frames: usize,
    ) -> Self {
        let window = window_frames.max(1);
        let hop = hop_frames.max(1);
        let rate = sample_rate.max(1) as f32;
        let mut points = Vec::new();
        let mut start = 0_usize;
        while start < samples.len() {
            let end = (start + window).min(samples.len());
            let slice = &samples[start..end];
            points.push(EnvelopePoint {
                time_seconds: start as f32 / rate,
                rms: rms_level(slice),
                peak: peak_level(slice),
            });
            start += hop;
        }
        Self {
            window_frames: window,
            hop_frames: hop,
            points,
        }
    }
}

/// Root-mean-square amplitude of finite samples (non-finite values treated as 0).
pub fn rms_level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let energy: f32 = samples
        .iter()
        .map(|sample| {
            let value = finite_or_zero(*sample);
            value * value
        })
        .sum();
    (energy / samples.len() as f32).sqrt()
}

/// Peak absolute amplitude of finite samples.
pub fn peak_level(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |peak, sample| {
        peak.max(finite_or_zero(*sample).abs())
    })
}

/// Phase correlation and Lissajous scatter model for stereo L/R data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhasePoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCloud {
    pub points: Vec<PhasePoint>,
    pub correlation: f32,
}

impl PhaseCloud {
    /// Builds Lissajous points (`x` = L−R or L mapped to `[-1,1]`, `y` = R) and L/R correlation
    /// from interleaved stereo samples (or mono slices via `stereo_correlation`).
    pub fn from_interleaved(interleaved: &[f32], channels: usize, max_points: usize) -> Self {
        let ch = channels.max(1);
        let frames = interleaved.len() / ch;
        let stride = if frames > max_points.max(1) {
            (frames / max_points.max(1)).max(1)
        } else {
            1
        };
        let mut points = Vec::new();
        let mut left_values = Vec::new();
        let mut right_values = Vec::new();
        let mut frame = 0_usize;
        while frame < frames {
            let l = finite_or_zero(interleaved[frame * ch]);
            let r = if ch > 1 {
                finite_or_zero(interleaved[frame * ch + 1])
            } else {
                l
            };
            points.push(PhasePoint { x: l, y: r });
            left_values.push(l);
            right_values.push(r);
            frame += stride;
        }
        let correlation = stereo_correlation(&left_values, &right_values);
        Self {
            points,
            correlation,
        }
    }
}

/// Pearson correlation of left and right channels in `[-1, 1]` (0 for flat/silent inputs).
pub fn stereo_correlation(left: &[f32], right: &[f32]) -> f32 {
    let count = left.len().min(right.len());
    if count < 2 {
        return 0.0;
    }
    let mut mean_l = 0.0_f32;
    let mut mean_r = 0.0_f32;
    for i in 0..count {
        mean_l += finite_or_zero(left[i]);
        mean_r += finite_or_zero(right[i]);
    }
    mean_l /= count as f32;
    mean_r /= count as f32;
    let mut cov = 0.0_f32;
    let mut var_l = 0.0_f32;
    let mut var_r = 0.0_f32;
    for i in 0..count {
        let dl = finite_or_zero(left[i]) - mean_l;
        let dr = finite_or_zero(right[i]) - mean_r;
        cov += dl * dr;
        var_l += dl * dl;
        var_r += dr * dr;
    }
    let denom = (var_l * var_r).sqrt();
    if denom <= 1e-20 {
        0.0
    } else {
        (cov / denom).clamp(-1.0, 1.0)
    }
}

/// One lane (track, voice group, or instrument category) of a timeline view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineLane {
    pub id: String,
    pub label: String,
}

/// Interval or point event on a timeline lane (seconds).
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineEvent {
    pub lane: usize,
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub label: String,
    pub value: f32,
}

/// Time-lane event model shared by sequencer, voice, and SFX timeline views.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TimelineLanes {
    pub duration_seconds: f32,
    pub lanes: Vec<TimelineLane>,
    pub events: Vec<TimelineEvent>,
}

impl TimelineLanes {
    pub fn add_lane(&mut self, id: impl Into<String>, label: impl Into<String>) -> usize {
        let index = self.lanes.len();
        self.lanes.push(TimelineLane {
            id: id.into(),
            label: label.into(),
        });
        index
    }

    pub fn lane_index(&self, id: &str) -> Option<usize> {
        self.lanes.iter().position(|lane| lane.id == id)
    }

    pub fn push_event(
        &mut self,
        lane: usize,
        start_seconds: f32,
        end_seconds: f32,
        label: impl Into<String>,
        value: f32,
    ) -> bool {
        if lane >= self.lanes.len() {
            return false;
        }
        let start = if start_seconds.is_finite() {
            start_seconds.max(0.0)
        } else {
            0.0
        };
        let mut end = if end_seconds.is_finite() {
            end_seconds.max(start)
        } else {
            start
        };
        self.duration_seconds = self.duration_seconds.max(end);
        if end < start {
            end = start;
        }
        self.events.push(TimelineEvent {
            lane,
            start_seconds: start,
            end_seconds: end,
            label: label.into(),
            value: finite_or_zero(value),
        });
        true
    }

    /// Counts events intersecting `[range_start, range_end)` on a specific or any lane.
    pub fn count_intersecting(
        &self,
        lane: Option<usize>,
        range_start: f32,
        range_end: f32,
    ) -> usize {
        self.events
            .iter()
            .filter(|event| lane.is_none_or(|l| event.lane == l))
            .filter(|event| event.end_seconds > range_start && event.start_seconds < range_end)
            .count()
    }

    /// Returns active events at time `t` on a specific or any lane.
    pub fn active_at(&self, lane: Option<usize>, time_seconds: f32) -> Vec<&TimelineEvent> {
        self.events
            .iter()
            .filter(|event| lane.is_none_or(|l| event.lane == l))
            .filter(|event| event.start_seconds <= time_seconds && time_seconds < event.end_seconds)
            .collect()
    }
}

/// STFT spectrogram matrix stored row-major (`time_bin * freq_bins + freq_bin`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpectrogramMatrix {
    pub sample_rate: u32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub time_bins: usize,
    pub freq_bins: usize,
    pub bin_hz: f32,
    pub min_db: f32,
    pub time_seconds: Vec<f32>,
    pub frequencies_hz: Vec<f32>,
    pub levels_db: Vec<f32>,
}

impl SpectrogramMatrix {
    pub fn level_at(&self, time_bin: usize, freq_bin: usize) -> Option<f32> {
        if time_bin >= self.time_bins || freq_bin >= self.freq_bins {
            return None;
        }
        self.levels_db
            .get(time_bin * self.freq_bins + freq_bin)
            .copied()
    }

    pub fn max_level_db(&self) -> f32 {
        self.levels_db
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
    }

    /// Returns average magnitude in dB inside a frequency band for one time frame.
    pub fn band_energy_db(&self, time_bin: usize, low_hz: f32, high_hz: f32) -> f32 {
        if time_bin >= self.time_bins || self.freq_bins == 0 {
            return self.min_db.max(-160.0);
        }
        let mut sum = 0.0;
        let mut count = 0_usize;
        for bin in 0..self.freq_bins {
            let freq = self.frequencies_hz[bin];
            if freq >= low_hz && freq <= high_hz {
                if let Some(value) = self.level_at(time_bin, bin) {
                    sum += value;
                    count += 1;
                }
            }
        }
        if count == 0 {
            self.min_db.max(-160.0)
        } else {
            sum / count as f32
        }
    }
}

/// Reusable STFT analyzer with preallocated FFT buffers and window weights.
pub struct StftAnalyzer {
    fft_size: usize,
    hop_size: usize,
    sample_rate: u32,
    min_db: f32,
    weights: Vec<f32>,
    window_sum: f32,
    real: Vec<f32>,
    imag: Vec<f32>,
}

impl StftAnalyzer {
    pub fn new(
        fft_size: usize,
        hop_size: usize,
        sample_rate: u32,
        window: WindowFunction,
        min_db: f32,
    ) -> Self {
        let size = fft_size.max(8).next_power_of_two();
        let weights: Vec<f32> = (0..size).map(|i| window.weight(i, size)).collect();
        let window_sum = weights.iter().sum::<f32>().max(1e-6);
        Self {
            fft_size: size,
            hop_size: hop_size.max(1),
            sample_rate: sample_rate.max(1),
            min_db: if min_db.is_finite() {
                min_db.min(-1.0)
            } else {
                -120.0
            },
            weights,
            window_sum,
            real: vec![0.0; size],
            imag: vec![0.0; size],
        }
    }

    /// Computes spectrogram into `out`, reusing preallocated FFT and `out` buffers on repeated calls.
    pub fn compute(&mut self, samples: &[f32], out: &mut SpectrogramMatrix) {
        self.compute_windowed(samples, self.hop_size, out);
    }

    pub fn compute_windowed(
        &mut self,
        samples: &[f32],
        hop_size: usize,
        out: &mut SpectrogramMatrix,
    ) {
        let hop = hop_size.max(1);
        let n = self.fft_size;
        let bins = n / 2 + 1;
        out.sample_rate = self.sample_rate;
        out.fft_size = n;
        out.hop_size = hop;
        out.freq_bins = bins;
        out.bin_hz = self.sample_rate as f32 / n as f32;
        out.min_db = self.min_db;
        out.frequencies_hz.clear();
        out.frequencies_hz.reserve(bins);
        for bin in 0..bins {
            out.frequencies_hz.push(bin as f32 * out.bin_hz);
        }
        out.time_seconds.clear();
        out.levels_db.clear();

        if samples.len() >= n {
            let mut start = 0_usize;
            while start + n <= samples.len() {
                self.push_frame(&samples[start..start + n], start, out);
                start += hop;
            }
        } else if !samples.is_empty() {
            self.push_frame(samples, 0, out);
        }
        out.time_bins = out.time_seconds.len();
    }

    fn push_frame(&mut self, chunk: &[f32], start: usize, out: &mut SpectrogramMatrix) {
        let n = self.fft_size;
        for i in 0..n {
            self.real[i] =
                chunk.get(i).copied().map(finite_or_zero).unwrap_or(0.0) * self.weights[i];
            self.imag[i] = 0.0;
        }
        fft_in_place(&mut self.real, &mut self.imag);
        let norm = 2.0 / self.window_sum;
        let base = out.levels_db.len();
        out.levels_db.resize(base + out.freq_bins, self.min_db);
        for bin in 0..out.freq_bins {
            let magnitude =
                (self.real[bin] * self.real[bin] + self.imag[bin] * self.imag[bin]).sqrt() * norm;
            out.levels_db[base + bin] = if magnitude > 0.0 && magnitude.is_finite() {
                (20.0 * magnitude.log10()).max(self.min_db)
            } else {
                self.min_db
            };
        }
        out.time_seconds
            .push(start as f32 / self.sample_rate as f32);
    }
}

/// Thresholds for click, clipping, and dropout detectors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DefectConfig {
    /// Maximum adjacent sample jump below which a sample is considered continuous.
    pub click_jump_threshold: f32,
    /// Absolute sample level at or above which samples are marked as clipped.
    pub clip_threshold: f32,
    /// Absolute sample level at or below which samples count toward silence/dropout.
    pub dropout_level_threshold: f32,
    /// Minimum consecutive quiet samples required to report a dropout range.
    pub min_dropout_samples: usize,
}

impl Default for DefectConfig {
    fn default() -> Self {
        Self {
            click_jump_threshold: 0.5,
            clip_threshold: 0.98,
            dropout_level_threshold: 0.001,
            min_dropout_samples: 480,
        }
    }
}

/// Detected signal defects with sample indices and `(start, end_exclusive)` ranges.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DefectReport {
    pub click_indices: Vec<usize>,
    pub clip_ranges: Vec<(usize, usize)>,
    pub dropout_ranges: Vec<(usize, usize)>,
    pub non_finite_indices: Vec<usize>,
}

impl DefectReport {
    pub fn is_clean(&self) -> bool {
        self.click_indices.is_empty()
            && self.clip_ranges.is_empty()
            && self.dropout_ranges.is_empty()
            && self.non_finite_indices.is_empty()
    }
}

/// Detects clicks/jumps, clipping, energy dropouts, and non-finite samples.
pub fn detect_defects(samples: &[f32], config: &DefectConfig) -> DefectReport {
    let mut report = DefectReport::default();
    if samples.is_empty() {
        return report;
    }
    let clean: Vec<f32> = samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            if sample.is_finite() {
                *sample
            } else {
                report.non_finite_indices.push(index);
                0.0
            }
        })
        .collect();
    let jump_limit = config.click_jump_threshold.abs().max(1e-4);
    for i in 1..clean.len() {
        if (clean[i] - clean[i - 1]).abs() > jump_limit {
            report.click_indices.push(i);
        }
    }
    report.clip_ranges = contiguous_ranges(&clean, |value| value.abs() >= config.clip_threshold, 1);
    report.dropout_ranges = contiguous_ranges(
        &clean,
        |value| value.abs() <= config.dropout_level_threshold.max(0.0),
        config.min_dropout_samples.max(1),
    );
    report
}

fn contiguous_ranges<F: Fn(f32) -> bool>(
    samples: &[f32],
    predicate: F,
    min_length: usize,
) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = None;
    for (index, sample) in samples.iter().enumerate() {
        if predicate(*sample) {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take()
            && index - begin >= min_length
        {
            ranges.push((begin, index));
        }
    }
    if let Some(begin) = start
        && samples.len() - begin >= min_length
    {
        ranges.push((begin, samples.len()));
    }
    ranges
}

/// Trigger-aligned waveform slice model for oscilloscope displays.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggeredWaveform {
    pub time_seconds: Vec<f32>,
    pub values: Vec<f32>,
    pub trigger_index: usize,
}

impl TriggeredWaveform {
    /// Finds the first rising zero crossing after `start_index` and returns `window_samples` values.
    pub fn capture(
        samples: &[f32],
        sample_rate: u32,
        start_index: usize,
        window_samples: usize,
    ) -> Self {
        let rate = sample_rate.max(1) as f32;
        let start = start_index.min(samples.len());
        let mut trigger = start;
        for i in (start + 1)..samples.len() {
            if finite_or_zero(samples[i - 1]) <= 0.0 && finite_or_zero(samples[i]) > 0.0 {
                trigger = i;
                break;
            }
        }
        let mut values = Vec::with_capacity(window_samples.max(1));
        let mut times = Vec::with_capacity(window_samples.max(1));
        for offset in 0..window_samples.max(1) {
            let index = (trigger + offset).min(samples.len().saturating_sub(1));
            let value = samples
                .get(index)
                .copied()
                .map(finite_or_zero)
                .unwrap_or(0.0);
            values.push(value);
            times.push(offset as f32 / rate);
        }
        Self {
            time_seconds: times,
            values,
            trigger_index: trigger,
        }
    }
}

/// Reusable FFT planner exposed for callers that only need `FftBuffers` + convenience size checks.
pub fn is_power_of_two_fft_size(size: usize) -> bool {
    size >= 8 && size.is_power_of_two()
}

/// Converts linear magnitude to decibels with a floor for log(0).
pub fn magnitude_to_db(magnitude: f32) -> f32 {
    let value = finite_or_zero(magnitude);
    if value <= 1e-8 {
        -160.0
    } else {
        (20.0 * value.log10()).max(-160.0)
    }
}

/// Phase angle in `[-PI, PI]` for a complex bin (utility for phase-aware callers).
pub fn bin_phase(re: f32, im: f32) -> f32 {
    finite_or_zero(re).atan2(finite_or_zero(im)).clamp(-PI, PI)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{FmPatch, FmSynth};

    #[test]
    fn fft_finds_exact_frequency_and_amplitude_of_sine() {
        let sr = 48_000;
        let size = 4096;
        let bin = 43_usize;
        let frequency = bin as f32 * sr as f32 / size as f32;
        let samples: Vec<f32> = (0..size)
            .map(|i| 0.8 * (TAU * frequency * i as f32 / sr as f32).sin())
            .collect();
        let mut analyzer = SpectrumAnalyzer::new(size, WindowFunction::Hann, sr, -120.0);
        let curve = analyzer.spectrum_db(&samples);
        assert_eq!(curve.peak_bin, bin);
        assert!((curve.peak_frequency_hz - frequency).abs() < 1e-3);
        let amplitude = 10.0_f32.powf(curve.peak_db / 20.0);
        assert!((amplitude - 0.8).abs() < 0.02, "amplitude {amplitude}");

        let sr_1k = 48_000;
        let freq_1k = 1_000.0;
        let signal_1k: Vec<f32> = (0..8192)
            .map(|i| (TAU * freq_1k * i as f32 / sr_1k as f32).sin())
            .collect();
        let mut analyzer_1k = SpectrumAnalyzer::new(8192, WindowFunction::Hamming, sr_1k, -120.0);
        let curve_1k = analyzer_1k.spectrum_db(&signal_1k);
        assert!((curve_1k.peak_frequency_hz - freq_1k).abs() < curve_1k.bin_hz);
    }

    #[test]
    fn engine_synthesized_pure_fm_sine_matches_fft_amplitude_and_frequency() {
        let mut patch = FmPatch::simple();
        patch.operators[0].level = 0.75;
        patch.operators[0].envelope.attack = 0.001;
        patch.operators[0].envelope.decay = 0.0;
        patch.operators[0].envelope.sustain = 1.0;
        patch.master_level = 0.8;
        let mut synth = FmSynth::new(1, 48_000);
        synth.note_on(patch, 480.0, 1.0);
        let mut samples = vec![0.0_f32; 8192];
        synth.render(&mut samples);
        let steady = &samples[4096..];
        let expected_freq = 480.0;
        let mut analyzer = SpectrumAnalyzer::new(4096, WindowFunction::Hann, 48_000, -120.0);
        let curve = analyzer.spectrum_db(steady);
        assert!((curve.peak_frequency_hz - expected_freq).abs() <= curve.bin_hz * 0.6);
        let expected_amp = 0.75 * 0.8;
        let measured_amp = 10.0_f32.powf(curve.peak_db / 20.0);
        assert!(
            (measured_amp - expected_amp).abs() < 0.05,
            "amp {measured_amp}"
        );
        assert!(rms_level(steady) > 0.1);
    }

    #[test]
    fn min_max_decimation_preserves_single_spike_and_envelope_rms() {
        let mut samples = vec![0.0_f32; 10_000];
        samples[4321] = 0.95;
        samples[4322] = -0.88;
        let envelope = MinMaxEnvelope::decimate(&samples, 200);
        assert_eq!(envelope.len(), 200);
        let has_spike = (0..envelope.len()).any(|col| {
            envelope
                .column(col)
                .is_some_and(|(lo, hi)| lo <= -0.88 && hi >= 0.95)
        });
        assert!(has_spike, "min-max lost spike");
        assert!(envelope.column(199).unwrap().1 >= 0.0);

        let sine: Vec<f32> = (0..4800)
            .map(|i| (TAU * 100.0 * i as f32 / 48_000.0).sin())
            .collect();
        let rms = rms_level(&sine);
        assert!(
            (rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
            "rms {rms}"
        );
        let series = EnvelopeSeries::from_samples(&sine, 48_000, 240, 240);
        assert_eq!(series.points.len(), 20);
        assert!((series.points[0].rms - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.05);
    }

    #[test]
    fn phase_correlation_and_lissajous_points_detect_in_and_out_of_phase() {
        let left: Vec<f32> = (0..512).map(|i| (i as f32 * 0.2).sin() * 0.5).collect();
        let right = left.clone();
        assert!(stereo_correlation(&left, &right) > 0.999);
        let inverse: Vec<f32> = left.iter().map(|v| -*v).collect();
        assert!(stereo_correlation(&left, &inverse) < -0.999);
        let mut interleaved = Vec::new();
        for (l, r) in left.iter().zip(inverse.iter()) {
            interleaved.push(*l);
            interleaved.push(*r);
        }
        let cloud = PhaseCloud::from_interleaved(&interleaved, 2, 64);
        assert_eq!(cloud.points.len(), 64);
        assert!(cloud.correlation < -0.99);
        assert!(
            cloud
                .points
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite())
        );
    }

    #[test]
    fn defect_detectors_find_click_clip_dropout_and_nan_and_stay_quiet_on_clean_signal() {
        let mut patch = FmPatch::simple();
        patch.operators[0].envelope.sustain = 1.0;
        patch.operators[0].envelope.decay = 0.0;
        patch.master_level = 0.8;
        let mut synth = FmSynth::new(1, 48_000);
        synth.note_on(patch, 220.0, 1.0);
        let mut clean = vec![0.0_f32; 96_000];
        synth.render(&mut clean);
        let clean_report = detect_defects(&clean[4_000..], &DefectConfig::default());
        assert!(
            clean_report.is_clean(),
            "false positives on clean FM sine: {clean_report:?}"
        );

        let mut broken = clean[4_000..12_000].to_vec();
        broken[500] = 1.0;
        broken[501] = -1.0;
        for value in &mut broken[1500..1650] {
            *value = 1.0;
        }
        for value in &mut broken[3000..4200] {
            *value = 0.0;
        }
        broken[6000] = f32::NAN;
        let report = detect_defects(&broken, &DefectConfig::default());
        assert!(report.click_indices.iter().any(|i| (490..=505).contains(i)));
        assert!(
            report
                .clip_ranges
                .iter()
                .any(|(s, e)| *s <= 1500 && *e >= 1650)
        );
        assert!(
            report
                .dropout_ranges
                .iter()
                .any(|(s, e)| *s <= 3000 && *e >= 4200)
        );
        assert_eq!(report.non_finite_indices, vec![6000]);
        assert!(!report.is_clean());
    }

    #[test]
    fn stft_matrix_tracks_tone_switch_over_time_without_allocating_in_fft() {
        let sr = 48_000;
        let mut signal = vec![0.0_f32; sr as usize];
        for (index, sample) in signal.iter_mut().enumerate() {
            let freq = if index < sr as usize / 2 {
                250.0
            } else {
                2_000.0
            };
            *sample = (TAU * freq * index as f32 / sr as f32).sin();
        }
        let mut analyzer = StftAnalyzer::new(1024, 256, sr, WindowFunction::Hann, -100.0);
        let mut matrix = SpectrogramMatrix::default();
        analyzer.compute(&signal, &mut matrix);
        assert!(matrix.time_bins > 100);
        assert_eq!(matrix.levels_db.len(), matrix.time_bins * matrix.freq_bins);
        let early =
            matrix.band_energy_db(10, 200.0, 300.0) - matrix.band_energy_db(10, 1800.0, 2200.0);
        let late_bin = matrix.time_bins - 10;
        let late = matrix.band_energy_db(late_bin, 1800.0, 2200.0)
            - matrix.band_energy_db(late_bin, 200.0, 300.0);
        assert!(early > 25.0 && late > 25.0, "early {early}, late {late}");
        assert!(matrix.level_at(0, 0).is_some());
        assert!(matrix.level_at(matrix.time_bins, 0).is_none());

        let _ = FftBuffers::new(64);
        let mut small_real = vec![0.0_f32; 64];
        let mut small_imag = vec![0.0_f32; 64];
        small_real[2] = 1.0;
        fft_in_place(&mut small_real, &mut small_imag);
        assert!(small_real.iter().all(|v| v.is_finite()));
        assert!(is_power_of_two_fft_size(1024));
        assert!(!is_power_of_two_fft_size(1000));
        assert!((magnitude_to_db(1.0) - 0.0).abs() < 1e-6);
        assert!(bin_phase(0.0, 0.0).abs() < 1e-6);
    }

    #[test]
    fn timeline_lanes_models_tracks_and_note_events() {
        let mut timeline = TimelineLanes::default();
        let bass = timeline.add_lane("bass", "Bass");
        let lead = timeline.add_lane("lead", "Lead");
        assert_eq!(timeline.lane_index("lead"), Some(lead));
        assert_eq!(timeline.lane_index("missing"), None);
        assert!(timeline.push_event(bass, 0.0, 1.0, "110 Hz", 110.0));
        assert!(timeline.push_event(bass, 0.5, 1.5, "130 Hz", 130.0));
        assert!(timeline.push_event(lead, 0.25, 0.75, "440 Hz", 440.0));
        assert!(!timeline.push_event(9, 0.0, 1.0, "bad lane", 0.0));
        assert_eq!(timeline.count_intersecting(Some(bass), 0.6, 0.9), 2);
        assert_eq!(timeline.count_intersecting(None, 0.6, 0.9), 3);
        assert_eq!(timeline.active_at(Some(lead), 0.5).len(), 1);
        assert_eq!(timeline.active_at(Some(lead), 1.0).len(), 0);
        assert!((timeline.duration_seconds - 1.5).abs() < 1e-6);

        let trigger = TriggeredWaveform::capture(&[0.0, -0.2, -0.1, 0.1, 0.2, 0.1], 48_000, 0, 4);
        assert_eq!(trigger.trigger_index, 3);
        assert!((trigger.values[0] - 0.1).abs() < 1e-6);
    }
}
