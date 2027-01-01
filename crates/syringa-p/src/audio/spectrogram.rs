//! Spectrogram model, engine-native vector geometry, SVG export, and reference comparison.
//!
//! The module turns PCM samples from offline renders, WAV buffers, or live bus/master/effect
//! taps into a time-frequency model built on preallocated STFT buffers. The model produces
//! `Scene` and `BatchedScene` geometry for the engine `Renderer` and self-contained SVG text,
//! and compares candidate audio against compact JSON reference profiles.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::analysis::{SpectrogramMatrix, StftAnalyzer, WindowFunction, rms_level};
use super::recording::{DIAGNOSTICS_OUTPUT_DIR, RecordedAudio, WavError};
use crate::graphics::Color;
use crate::graphics::layers::{BatchedScene, Layer, LayeredScene};
use crate::graphics::text::{TextRun, TextStyle, VectorFont};
use crate::graphics::vector::{
    Camera2, Fill, Paint, Scene, Stroke, Transform2, VectorError, VectorPath, VectorPoint,
};

/// Current JSON schema version of serialized spectrogram reference profiles.
pub const SPECTROGRAM_PROFILE_SCHEMA_VERSION: u32 = 1;

const STFT_FLOOR_DB: f32 = -140.0;
const DEFAULT_PROFILE_WINDOWS: usize = 32;

/// Frequency axis mapping used to place rows and ticks of a spectrogram display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpectrogramFrequencyScale {
    Linear,
    Logarithmic,
}

/// Configuration of STFT analysis and frequency/dB display ranges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectrogramConfig {
    pub sample_rate: u32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: WindowFunction,
    pub scale: SpectrogramFrequencyScale,
    pub min_db: f32,
    pub max_db: f32,
    /// Lowest displayed frequency in Hz (clamped to at least 20 Hz for log scale).
    pub min_freq_hz: f32,
    /// Highest displayed frequency in Hz; `0.0` selects the Nyquist frequency.
    pub max_freq_hz: f32,
}

impl Default for SpectrogramConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            fft_size: 1024,
            hop_size: 256,
            window: WindowFunction::Hann,
            scale: SpectrogramFrequencyScale::Logarithmic,
            min_db: -96.0,
            max_db: -6.0,
            min_freq_hz: 40.0,
            max_freq_hz: 0.0,
        }
    }
}

impl SpectrogramConfig {
    pub fn with_scale(mut self, scale: SpectrogramFrequencyScale) -> Self {
        self.scale = scale;
        self
    }

    pub fn frequency_range_hz(&self) -> (f32, f32) {
        let nyquist = (self.sample_rate.max(1) as f32 * 0.5).max(20.0);
        let upper = if self.max_freq_hz > 0.0 && self.max_freq_hz.is_finite() {
            self.max_freq_hz.min(nyquist)
        } else {
            nyquist
        };
        let lower_floor = match self.scale {
            SpectrogramFrequencyScale::Linear => 0.0,
            SpectrogramFrequencyScale::Logarithmic => 20.0,
        };
        let lower = if self.min_freq_hz.is_finite() {
            self.min_freq_hz.clamp(lower_floor, upper * 0.95)
        } else {
            lower_floor.max(20.0)
        };
        (lower.min(upper * 0.95), upper.max(lower + 1.0))
    }

    pub fn position_for_freq(&self, freq_hz: f32) -> f32 {
        let (low, high) = self.frequency_range_hz();
        if freq_hz <= low || !freq_hz.is_finite() {
            return 0.0;
        }
        if freq_hz >= high {
            return 1.0;
        }
        match self.scale {
            SpectrogramFrequencyScale::Linear => ((freq_hz - low) / (high - low)).clamp(0.0, 1.0),
            SpectrogramFrequencyScale::Logarithmic => {
                let ratio = (freq_hz / low.max(1.0)).ln() / (high / low.max(1.0)).ln();
                if ratio.is_finite() {
                    ratio.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
        }
    }

    pub fn freq_at_position(&self, position: f32) -> f32 {
        let t = if position.is_finite() {
            position.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (low, high) = self.frequency_range_hz();
        match self.scale {
            SpectrogramFrequencyScale::Linear => low + (high - low) * t,
            SpectrogramFrequencyScale::Logarithmic => {
                let base = low.max(1.0);
                base * (high / base).powf(t)
            }
        }
    }
}

/// Axis tick with a normalized position along the plot (`0..1`) and display label.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrogramTick {
    pub value: f32,
    pub position: f32,
    pub label: String,
}

/// Frequency-vs-time model with display scale metadata and axis ticks.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectrogram {
    pub config: SpectrogramConfig,
    pub matrix: SpectrogramMatrix,
    pub duration_seconds: f32,
    pub time_ticks: Vec<SpectrogramTick>,
    pub frequency_ticks: Vec<SpectrogramTick>,
}

impl Spectrogram {
    pub fn duration_seconds(&self) -> f32 {
        self.duration_seconds
    }

    pub fn peak_level_db(&self) -> f32 {
        self.matrix.max_level_db()
    }

    /// Interpolated bin level in dB at `freq_hz` (unaffected by the display scale).
    pub fn level_db_at(&self, time_bin: usize, freq_hz: f32) -> f32 {
        let matrix = &self.matrix;
        if matrix.freq_bins == 0 || matrix.time_bins == 0 || time_bin >= matrix.time_bins {
            return STFT_FLOOR_DB;
        }
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return matrix.level_at(time_bin, 0).unwrap_or(STFT_FLOOR_DB);
        }
        let position = (freq_hz / matrix.bin_hz.max(1e-6)).min((matrix.freq_bins - 1) as f32);
        let lower = position.floor() as usize;
        let upper = (lower + 1).min(matrix.freq_bins - 1);
        let blend = position - lower as f32;
        let a = matrix.level_at(time_bin, lower).unwrap_or(STFT_FLOOR_DB);
        let b = matrix.level_at(time_bin, upper).unwrap_or(STFT_FLOOR_DB);
        a + (b - a) * blend
    }

    /// Average band magnitude in dB at `time_bin`, interpolating narrow bands without bins.
    pub fn band_level_db(&self, time_bin: usize, low_hz: f32, high_hz: f32) -> f32 {
        band_level_from_matrix(&self.matrix, time_bin, low_hz, high_hz)
    }

    pub fn draw_into(
        &self,
        font: &VectorFont<'_>,
        scene: &mut Scene,
        options: &SpectrogramSceneOptions,
    ) {
        draw_spectrogram_into(self, font, scene, options);
    }

    pub fn to_scene(&self, font: &VectorFont<'_>, options: &SpectrogramSceneOptions) -> Scene {
        let mut scene = Scene::new(options.clear_color, options.camera_for());
        self.draw_into(font, &mut scene, options);
        scene
    }

    pub fn to_batched_scene(
        &self,
        font: &VectorFont<'_>,
        options: &SpectrogramSceneOptions,
    ) -> Result<BatchedScene, VectorError> {
        let scene = self.to_scene(font, options);
        let mut layered = LayeredScene::new(scene.clear, scene.camera);
        layered.effects = scene.effects;
        for command in scene.commands {
            layered.insert(Layer::Ui, command.path, command.transform, command.paint);
        }
        layered.build()
    }

    pub fn to_svg(&self, options: &SpectrogramSceneOptions) -> String {
        render_svg(self, options)
    }

    pub fn save_svg(
        &self,
        path: impl AsRef<Path>,
        options: &SpectrogramSceneOptions,
    ) -> io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.to_svg(options))
    }

    pub fn save_to_diagnostics(
        &self,
        file_name: &str,
        options: &SpectrogramSceneOptions,
    ) -> io::Result<PathBuf> {
        let path = PathBuf::from(DIAGNOSTICS_OUTPUT_DIR).join(file_name);
        self.save_svg(&path, options)?;
        Ok(path)
    }

    /// Compares PCM samples and their spectrogram against a reference profile.
    pub fn compare_with_profile(
        &self,
        samples: &[f32],
        profile: &SpectrogramProfile,
    ) -> SpectrogramComparison {
        compare_spectrogram_with_profile(self, samples, profile)
    }
}

/// Reusable STFT spectrogram builder accepting PCM from any engine audio source.
pub struct SpectrogramAnalyzer {
    stft: StftAnalyzer,
    stft_key: (usize, usize, u32, WindowFunction),
}

impl Default for SpectrogramAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl SpectrogramAnalyzer {
    pub fn new() -> Self {
        Self {
            stft: StftAnalyzer::new(1024, 256, 48_000, WindowFunction::Hann, STFT_FLOOR_DB),
            stft_key: (1024, 256, 48_000, WindowFunction::Hann),
        }
    }

    pub fn from_samples(&mut self, samples: &[f32], config: &SpectrogramConfig) -> Spectrogram {
        let sr = config.sample_rate.max(1);
        let hop = config.hop_size.max(1);
        let key = (config.fft_size, hop, sr, config.window);
        if key != self.stft_key {
            self.stft = StftAnalyzer::new(key.0, key.1, sr, config.window, STFT_FLOOR_DB);
            self.stft_key = key;
        }
        let mut matrix = SpectrogramMatrix::default();
        self.stft.compute(samples, &mut matrix);
        build_view(matrix, config, sr, samples.len())
    }

    /// Builds a spectrogram from interleaved PCM (`channels` averaged to mono).
    pub fn from_interleaved(
        &mut self,
        interleaved: &[f32],
        channels: usize,
        config: &SpectrogramConfig,
    ) -> Spectrogram {
        let channels = channels.max(1);
        if channels == 1 {
            return self.from_samples(interleaved, config);
        }
        let mono = mix_to_mono(interleaved, channels);
        self.from_samples(&mono, config)
    }

    pub fn from_recorded(
        &mut self,
        audio: &RecordedAudio,
        config: &SpectrogramConfig,
    ) -> Spectrogram {
        let mut adjusted = config.clone();
        adjusted.sample_rate = audio.sample_rate.max(1);
        self.from_interleaved(&audio.samples, audio.channels as usize, &adjusted)
    }

    pub fn from_wav_bytes(
        &mut self,
        bytes: &[u8],
        config: &SpectrogramConfig,
    ) -> Result<Spectrogram, WavError> {
        let audio = RecordedAudio::from_wav_bytes(bytes)?;
        Ok(self.from_recorded(&audio, config))
    }

    /// One-call comparison of raw mono samples against a stored reference profile.
    pub fn compare_samples(
        &mut self,
        samples: &[f32],
        config: &SpectrogramConfig,
        profile: &SpectrogramProfile,
    ) -> SpectrogramComparison {
        let mut adjusted = config.clone();
        adjusted.sample_rate = profile.sample_rate.max(1);
        let view = self.from_samples(samples, &adjusted);
        view.compare_with_profile(samples, profile)
    }
}

fn build_view(
    matrix: SpectrogramMatrix,
    config: &SpectrogramConfig,
    sample_rate: u32,
    sample_count: usize,
) -> Spectrogram {
    let duration = if matrix.time_bins > 1 {
        let last = matrix.time_seconds[matrix.time_bins - 1];
        (last + matrix.hop_size as f32 / sample_rate.max(1) as f32).max(0.0)
    } else {
        sample_count as f32 / sample_rate.max(1) as f32
    }
    .max(1e-6);

    let time_tick_count = 6_usize;
    let mut time_ticks = Vec::with_capacity(time_tick_count);
    for i in 0..time_tick_count {
        let position = i as f32 / (time_tick_count - 1) as f32;
        let value = duration * position;
        time_ticks.push(SpectrogramTick {
            value,
            position,
            label: format!("{value:.2}s"),
        });
    }

    let (low, high) = config.frequency_range_hz();
    let frequencies = match config.scale {
        SpectrogramFrequencyScale::Linear => (0..6)
            .map(|i| low + (high - low) * (i as f32 / 5.0))
            .collect::<Vec<_>>(),
        SpectrogramFrequencyScale::Logarithmic => {
            const CANDIDATES: [f32; 14] = [
                30.0, 50.0, 100.0, 200.0, 400.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 5_000.0,
                8_000.0, 10_000.0, 16_000.0, 20_000.0,
            ];
            let mut chosen: Vec<f32> = CANDIDATES
                .into_iter()
                .filter(|freq| *freq > low * 1.02 && *freq < high * 0.98)
                .collect();
            chosen.insert(0, low);
            chosen.push(high);
            if chosen.len() < 4 {
                chosen = (0..5)
                    .map(|i| config.freq_at_position(i as f32 / 4.0))
                    .collect();
            }
            chosen
        }
    };
    let frequency_ticks = frequencies
        .into_iter()
        .map(|freq| SpectrogramTick {
            value: freq,
            position: config.position_for_freq(freq),
            label: format_frequency_label(freq),
        })
        .collect();

    Spectrogram {
        config: config.clone(),
        matrix,
        duration_seconds: duration,
        time_ticks,
        frequency_ticks,
    }
}

fn format_frequency_label(freq: f32) -> String {
    if freq >= 1000.0 {
        let khz = freq / 1000.0;
        if (khz - khz.round()).abs() < 0.05 {
            format!("{khz:.0}k")
        } else {
            format!("{khz:.1}k")
        }
    } else {
        format!("{freq:.0}")
    }
}

fn format_hz_label(freq: f32) -> String {
    if freq >= 1000.0 {
        format!("{:.1}kHz", freq / 1000.0)
    } else {
        format!("{freq:.0}Hz")
    }
}

fn mix_to_mono(interleaved: &[f32], channels: usize) -> Vec<f32> {
    let channels = channels.max(1);
    let frames = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    for frame in 0..frames {
        let base = frame * channels;
        let mut sum = 0.0_f32;
        for channel in 0..channels {
            let sample = interleaved[base + channel];
            sum += if sample.is_finite() { sample } else { 0.0 };
        }
        mono.push(sum / channels as f32);
    }
    mono
}

fn band_level_from_matrix(
    matrix: &SpectrogramMatrix,
    time_bin: usize,
    low_hz: f32,
    high_hz: f32,
) -> f32 {
    if matrix.freq_bins == 0 || matrix.time_bins == 0 || time_bin >= matrix.time_bins {
        return STFT_FLOOR_DB;
    }
    let mut sum = 0.0_f32;
    let mut count = 0_usize;
    for bin in 0..matrix.freq_bins {
        let freq = matrix.frequencies_hz[bin];
        if freq >= low_hz
            && freq <= high_hz
            && let Some(value) = matrix.level_at(time_bin, bin)
        {
            sum += value;
            count += 1;
        }
    }
    if count > 0 {
        sum / count as f32
    } else {
        let center = (low_hz.max(0.0) * high_hz.max(0.0))
            .sqrt()
            .max(matrix.bin_hz * 0.5);
        let position = (center / matrix.bin_hz.max(1e-6)).min((matrix.freq_bins - 1) as f32);
        let lower = position.floor() as usize;
        let upper = (lower + 1).min(matrix.freq_bins - 1);
        let blend = position - lower as f32;
        let a = matrix.level_at(time_bin, lower).unwrap_or(STFT_FLOOR_DB);
        let b = matrix.level_at(time_bin, upper).unwrap_or(STFT_FLOOR_DB);
        a + (b - a) * blend
    }
}

/// Maps a dB intensity level to the spectrogram color ramp (deep blue to warm yellow).
pub fn spectrogram_color(level_db: f32, min_db: f32, max_db: f32) -> Color {
    let span = (max_db - min_db).max(1e-3);
    let raw = if level_db.is_finite() {
        (level_db - min_db) / span
    } else {
        0.0
    };
    let t = raw.clamp(0.0, 1.0);
    const STOPS: [(f32, f32, f32); 5] = [
        (0.04, 0.05, 0.16),
        (0.16, 0.14, 0.52),
        (0.58, 0.16, 0.46),
        (0.93, 0.45, 0.12),
        (1.0, 0.94, 0.72),
    ];
    let scaled = t * (STOPS.len() - 1) as f32;
    let index = (scaled.floor() as usize).min(STOPS.len() - 2);
    let local = scaled - index as f32;
    let a = STOPS[index];
    let b = STOPS[index + 1];
    Color::rgba(
        a.0 + (b.0 - a.0) * local,
        a.1 + (b.1 - a.1) * local,
        a.2 + (b.2 - a.2) * local,
        1.0,
    )
}

/// Geometry and layout parameters for `Scene`, `BatchedScene`, and SVG export.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrogramSceneOptions {
    pub width: f32,
    pub height: f32,
    pub world_height: f32,
    pub max_columns: usize,
    pub max_rows: usize,
    pub colorbar_steps: usize,
    pub clear_color: Color,
    pub panel_color: Color,
    pub text_color: Color,
}

impl Default for SpectrogramSceneOptions {
    fn default() -> Self {
        Self {
            width: 960.0,
            height: 600.0,
            world_height: 12.0,
            max_columns: 160,
            max_rows: 64,
            colorbar_steps: 24,
            clear_color: Color::rgba(0.03, 0.04, 0.07, 1.0),
            panel_color: Color::rgba(0.05, 0.06, 0.1, 1.0),
            text_color: Color::rgba(0.86, 0.91, 0.96, 1.0),
        }
    }
}

impl SpectrogramSceneOptions {
    pub fn camera_for(&self) -> Camera2 {
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(self.width.max(1.0), self.height.max(1.0)),
            world_height: self.world_height.max(1.0),
        }
    }

    fn grid_shape(&self) -> (usize, usize) {
        (self.max_columns.clamp(1, 512), self.max_rows.clamp(1, 256))
    }
}

struct WorldPlot {
    px0: f32,
    px1: f32,
    py0: f32,
    py1: f32,
    unit: f32,
    font_size: f32,
}

fn world_plot(camera: Camera2) -> WorldPlot {
    let h = camera.world_height.max(1.0);
    let half_w = h * (camera.viewport.x / camera.viewport.y.max(1.0)).max(0.5) * 0.5;
    let half_h = h * 0.5;
    let unit = h / 12.0;
    let cx = camera.center.x;
    let cy = camera.center.y;
    let left = cx - half_w;
    let right = cx + half_w;
    let bottom = cy - half_h;
    let top = cy + half_h;
    let mut margin_left = 1.15 * unit;
    let mut margin_right = 1.75 * unit;
    let mut margin_top = 0.9 * unit;
    let mut margin_bottom = 0.95 * unit;
    if right - left < (margin_left + margin_right + 2.0) {
        margin_left = (right - left) * 0.15;
        margin_right = (right - left) * 0.2;
    }
    if top - bottom < (margin_top + margin_bottom + 2.0) {
        margin_top = (top - bottom) * 0.14;
        margin_bottom = (top - bottom) * 0.15;
    }
    WorldPlot {
        px0: left + margin_left,
        px1: (right - margin_right).max(left + margin_left + 0.5),
        py0: bottom + margin_bottom,
        py1: (top - margin_top).max(bottom + margin_bottom + 0.5),
        unit,
        font_size: 0.22 * unit,
    }
}

fn draw_rect_fill(scene: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32, color: Color) {
    scene.draw(
        VectorPath::rectangle(
            VectorPoint::new(x0.min(x1), y0.min(y1)),
            VectorPoint::new(x0.max(x1), y0.max(y1)),
        ),
        Transform2::IDENTITY,
        Paint::Fill(Fill { color }),
    );
}

fn draw_line(scene: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32, color: Color, width: f32) {
    let mut path = VectorPath::new(VectorPoint::new(x0, y0));
    path.line_to(VectorPoint::new(x1, y1));
    scene.draw(
        path,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke { color, width }),
    );
}

fn draw_centered_text(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    x: f32,
    y: f32,
    text: &str,
    style: TextStyle,
    color: Color,
) {
    let layout = font.layout(text, style);
    layout.draw(scene, VectorPoint::new(x - layout.width * 0.5, y), color);
}

fn draw_spectrogram_into(
    view: &Spectrogram,
    font: &VectorFont<'_>,
    scene: &mut Scene,
    options: &SpectrogramSceneOptions,
) {
    let plot = world_plot(scene.camera);
    let (cols, rows) = options.grid_shape();
    let min_db = view.config.min_db;
    let max_db = view.config.max_db.max(min_db + 1.0);

    scene.clear = options.clear_color;
    draw_rect_fill(
        scene,
        plot.px0,
        plot.py0,
        plot.px1,
        plot.py1,
        options.panel_color,
    );

    let width = plot.px1 - plot.px0;
    let height = plot.py1 - plot.py0;
    for col in 0..cols {
        let time_bin = col * view.matrix.time_bins.max(1) / cols;
        let time_bin = time_bin.min(view.matrix.time_bins.saturating_sub(1));
        let x0 = plot.px0 + width * col as f32 / cols as f32;
        let x1 = plot.px0 + width * (col + 1) as f32 / cols as f32;
        for row in 0..rows {
            let freq = view
                .config
                .freq_at_position((row as f32 + 0.5) / rows as f32);
            let level = if view.matrix.time_bins == 0 {
                STFT_FLOOR_DB
            } else {
                view.level_db_at(time_bin, freq)
            };
            let y0 = plot.py0 + height * row as f32 / rows as f32;
            let y1 = plot.py0 + height * (row + 1) as f32 / rows as f32;
            draw_rect_fill(
                scene,
                x0,
                y0,
                x1 + width / cols as f32 * 0.03,
                y1,
                spectrogram_color(level, min_db, max_db),
            );
        }
    }

    let axis_color = Color::rgba(0.62, 0.7, 0.82, 1.0);
    draw_line(
        scene,
        plot.px0,
        plot.py0,
        plot.px1,
        plot.py0,
        axis_color,
        0.022 * plot.unit,
    );
    draw_line(
        scene,
        plot.px0,
        plot.py0,
        plot.px0,
        plot.py1,
        axis_color,
        0.022 * plot.unit,
    );
    draw_line(
        scene,
        plot.px0,
        plot.py1,
        plot.px1,
        plot.py1,
        axis_color,
        0.012 * plot.unit,
    );
    draw_line(
        scene,
        plot.px1,
        plot.py0,
        plot.px1,
        plot.py1,
        axis_color,
        0.012 * plot.unit,
    );

    let text_style = TextStyle {
        font_size: plot.font_size,
        line_height: plot.font_size * 1.3,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    let label_style = TextStyle {
        font_size: plot.font_size * 0.86,
        line_height: plot.font_size,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };

    let title = match view.config.scale {
        SpectrogramFrequencyScale::Linear => "Spectrogram - linear Hz",
        SpectrogramFrequencyScale::Logarithmic => "Spectrogram - log Hz",
    };
    TextRun {
        origin: VectorPoint::new(plot.px0, plot.py1 + 0.36 * plot.unit),
        color: options.text_color,
        style: text_style,
    }
    .draw(font, scene, title);

    TextRun {
        origin: VectorPoint::new(plot.px0 - 0.95 * plot.unit, plot.py1 + 0.32 * plot.unit),
        color: options.text_color,
        style: label_style,
    }
    .draw(font, scene, "Hz");

    for tick in &view.frequency_ticks {
        if tick.position < -0.01 || tick.position > 1.01 {
            continue;
        }
        let y = plot.py0 + height * tick.position.clamp(0.0, 1.0);
        draw_line(
            scene,
            plot.px0 - 0.1 * plot.unit,
            y,
            plot.px0,
            y,
            axis_color,
            0.016 * plot.unit,
        );
        TextRun {
            origin: VectorPoint::new(plot.px0 - 0.98 * plot.unit, y - 0.08 * plot.unit),
            color: options.text_color,
            style: label_style,
        }
        .draw(font, scene, &tick.label);
    }

    for tick in &view.time_ticks {
        let x = plot.px0 + width * tick.position;
        draw_line(
            scene,
            x,
            plot.py0 - 0.1 * plot.unit,
            x,
            plot.py0,
            axis_color,
            0.016 * plot.unit,
        );
        draw_centered_text(
            font,
            scene,
            x,
            plot.py0 - 0.46 * plot.unit,
            &tick.label,
            label_style,
            options.text_color,
        );
    }

    let steps = options.colorbar_steps.clamp(2, 128);
    let cb_x0 = plot.px1 + 0.26 * plot.unit;
    let cb_x1 = cb_x0 + 0.28 * plot.unit;
    for i in 0..steps {
        let y0 = plot.py0 + height * i as f32 / steps as f32;
        let y1 = plot.py0 + height * (i + 1) as f32 / steps as f32;
        let level = min_db + (max_db - min_db) * ((i as f32 + 0.5) / steps as f32);
        draw_rect_fill(
            scene,
            cb_x0,
            y0,
            cb_x1,
            y1,
            spectrogram_color(level, min_db, max_db),
        );
    }
    draw_line(
        scene,
        cb_x0,
        plot.py0,
        cb_x0,
        plot.py1,
        axis_color,
        0.012 * plot.unit,
    );
    draw_line(
        scene,
        cb_x1,
        plot.py0,
        cb_x1,
        plot.py1,
        axis_color,
        0.012 * plot.unit,
    );

    for (frac, level) in [(1.0, max_db), (0.5, (max_db + min_db) * 0.5), (0.0, min_db)] {
        let y = plot.py0 + height * frac;
        TextRun {
            origin: VectorPoint::new(cb_x1 + 0.1 * plot.unit, y - 0.08 * plot.unit),
            color: options.text_color,
            style: label_style,
        }
        .draw(font, scene, &format!("{level:.0}"));
    }
    TextRun {
        origin: VectorPoint::new(cb_x0 - 0.05 * plot.unit, plot.py1 + 0.12 * plot.unit),
        color: options.text_color,
        style: label_style,
    }
    .draw(font, scene, "dB");
}

fn color_hex(color: Color) -> String {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}

fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn render_svg(view: &Spectrogram, options: &SpectrogramSceneOptions) -> String {
    let width = options.width.max(64.0);
    let height = options.height.max(64.0);
    let (cols, rows) = options.grid_shape();
    let unit = height / 600.0;
    let margin_left = 74.0 * unit;
    let margin_right = 108.0 * unit;
    let margin_top = 48.0 * unit;
    let margin_bottom = 48.0 * unit;
    let px0 = margin_left;
    let px1 = (width - margin_right).max(px0 + 16.0);
    let py_top = margin_top;
    let py_bottom = (height - margin_bottom).max(py_top + 16.0);
    let plot_w = px1 - px0;
    let plot_h = py_bottom - py_top;
    let min_db = view.config.min_db;
    let max_db = view.config.max_db.max(min_db + 1.0);

    let mut svg = String::with_capacity(cols * rows * 96 + 8192);
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" viewBox=\"0 0 {width:.0} {height:.0}\">\n"
    ));
    svg.push_str(&format!(
        "<title>Spectrogram ({:?}, {} Hz, FFT {})</title>\n",
        view.config.scale, view.config.sample_rate, view.config.fft_size
    ));
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{width:.0}\" height=\"{height:.0}\" fill=\"{}\"/>\n",
        color_hex(options.clear_color)
    ));
    svg.push_str(&format!(
        "<rect x=\"{px0:.2}\" y=\"{py_top:.2}\" width=\"{plot_w:.2}\" height=\"{plot_h:.2}\" fill=\"{}\"/>\n",
        color_hex(options.panel_color)
    ));

    for display_row in 0..rows {
        let frac = (display_row as f32 + 0.5) / rows as f32;
        let freq = view.config.freq_at_position(frac);
        let y0 = py_bottom - plot_h * (display_row + 1) as f32 / rows as f32;
        let y1 = py_bottom - plot_h * display_row as f32 / rows as f32;
        for col in 0..cols {
            let time_bin = (col * view.matrix.time_bins.max(1) / cols)
                .min(view.matrix.time_bins.saturating_sub(1));
            let level = if view.matrix.time_bins == 0 {
                STFT_FLOOR_DB
            } else {
                view.level_db_at(time_bin, freq)
            };
            let x0 = px0 + plot_w * col as f32 / cols as f32;
            let x1 = px0 + plot_w * (col + 1) as f32 / cols as f32;
            svg.push_str(&format!(
                "<rect x=\"{x0:.2}\" y=\"{y0:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                (x1 - x0 + 0.25).max(0.5),
                (y1 - y0 + 0.25).max(0.5),
                color_hex(spectrogram_color(level, min_db, max_db))
            ));
        }
    }

    let stroke_color = "#9eb0c7";
    svg.push_str(&format!(
        "<path d=\"M {px0:.2} {py_top:.2} L {px0:.2} {py_bottom:.2} L {px1:.2} {py_bottom:.2} M {px0:.2} {py_top:.2} L {px1:.2} {py_top:.2} L {px1:.2} {py_bottom:.2}\" stroke=\"{stroke_color}\" stroke-width=\"1.4\" fill=\"none\"/>\n"
    ));

    let font_px = 12.0 * unit;
    let text_fill = "#dce6f4";
    let scale_name = match view.config.scale {
        SpectrogramFrequencyScale::Linear => "linear Hz",
        SpectrogramFrequencyScale::Logarithmic => "log Hz",
    };
    svg.push_str(&format!(
        "<text x=\"{px0:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{text_fill}\">{}</text>\n",
        margin_top * 0.55,
        escape_xml(&format!("Spectrogram - {scale_name} ({} Hz)", view.config.sample_rate))
    ));

    for tick in &view.frequency_ticks {
        if tick.position < -0.01 || tick.position > 1.01 {
            continue;
        }
        let y = py_bottom - plot_h * tick.position.clamp(0.0, 1.0);
        svg.push_str(&format!(
            "<path d=\"M {:.2} {y:.2} L {px0:.2} {y:.2}\" stroke=\"{stroke_color}\" stroke-width=\"1.2\" fill=\"none\"/>\n",
            px0 - 6.0 * unit
        ));
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{text_fill}\">{}</text>\n",
            px0 - 9.0 * unit,
            y + font_px * 0.35,
            escape_xml(&tick.label)
        ));
    }

    for tick in &view.time_ticks {
        let x = px0 + plot_w * tick.position;
        svg.push_str(&format!(
            "<path d=\"M {x:.2} {py_bottom:.2} L {x:.2} {:.2}\" stroke=\"{stroke_color}\" stroke-width=\"1.2\" fill=\"none\"/>\n",
            py_bottom + 6.0 * unit
        ));
        svg.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{text_fill}\">{}</text>\n",
            py_bottom + 22.0 * unit,
            escape_xml(&tick.label)
        ));
    }

    let steps = options.colorbar_steps.clamp(2, 128);
    let cb_x0 = px1 + 20.0 * unit;
    let cb_w = 20.0 * unit;
    for i in 0..steps {
        let level = min_db + (max_db - min_db) * ((i as f32 + 0.5) / steps as f32);
        let y1 = py_bottom - plot_h * i as f32 / steps as f32;
        let y0 = py_bottom - plot_h * (i + 1) as f32 / steps as f32;
        svg.push_str(&format!(
            "<rect x=\"{cb_x0:.2}\" y=\"{y0:.2}\" width=\"{cb_w:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            (y1 - y0 + 0.25).max(0.5),
            color_hex(spectrogram_color(level, min_db, max_db))
        ));
    }
    for (frac, level) in [(1.0, max_db), (0.5, (max_db + min_db) * 0.5), (0.0, min_db)] {
        let y = py_bottom - plot_h * frac;
        svg.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{text_fill}\">{level:.0}</text>\n",
            cb_x0 + cb_w + 6.0 * unit,
            y + font_px * 0.35
        ));
    }
    svg.push_str(&format!(
        "<text x=\"{cb_x0:.2}\" y=\"{:.2}\" font-family=\"sans-serif\" font-size=\"{font_px:.1}\" fill=\"{text_fill}\">dB</text>\n",
        margin_top * 0.55
    ));
    svg.push_str("</svg>\n");
    svg
}

/// Frequency band of a reference profile in Hz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralBand {
    pub name: String,
    pub low_hz: f32,
    pub high_hz: f32,
}

/// Thresholds used by `compare_with_profile` detectors and energy metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpectrogramTolerances {
    pub max_mean_band_abs_diff_db: f32,
    pub max_window_band_abs_diff_db: f32,
    pub parasitic_band_excess_db: f32,
    pub max_parasitic_bands: usize,
    pub dropout_drop_db: f32,
    pub dropout_quiet_dbfs: f32,
    pub max_dropout_windows: usize,
    pub click_jump_threshold: f32,
    pub max_clicks: usize,
    pub clip_level: f32,
    pub max_clipped_samples: usize,
    pub max_flux_mean_ratio: f32,
    pub max_flux_peak_ratio: f32,
}

impl Default for SpectrogramTolerances {
    fn default() -> Self {
        Self {
            max_mean_band_abs_diff_db: 4.0,
            max_window_band_abs_diff_db: 16.0,
            parasitic_band_excess_db: 7.0,
            max_parasitic_bands: 0,
            dropout_drop_db: 30.0,
            dropout_quiet_dbfs: -45.0,
            max_dropout_windows: 0,
            click_jump_threshold: 0.45,
            max_clicks: 0,
            clip_level: 0.98,
            max_clipped_samples: 0,
            max_flux_mean_ratio: 2.5,
            max_flux_peak_ratio: 8.0,
        }
    }
}

/// Compact serde JSON reference profile with STFT metadata, tolerances, and band energies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpectrogramProfile {
    pub schema_version: u32,
    pub sample_rate: u32,
    pub fft_size: usize,
    pub hop_size: usize,
    pub window: WindowFunction,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    pub duration_seconds: f32,
    pub time_windows: usize,
    pub bands: Vec<SpectralBand>,
    /// Row-major (`time_window * bands.len() + band`) mean band levels in dB.
    pub band_levels_db: Vec<f32>,
    pub window_rms_db: Vec<f32>,
    pub reference_rms: f32,
    pub reference_flux_mean: f32,
    pub reference_flux_max: f32,
    pub tolerances: SpectrogramTolerances,
}

/// Default 24 log-spaced bands from 50 Hz to the upper frequency limit.
pub fn default_profile_bands(upper_hz: f32) -> Vec<SpectralBand> {
    const COUNT: usize = 24;
    let low = 50.0_f32;
    let high = upper_hz.max(500.0);
    let ratio = high / low;
    (0..COUNT)
        .map(|index| {
            let b0 = low * ratio.powf(index as f32 / COUNT as f32);
            let b1 = low * ratio.powf((index + 1) as f32 / COUNT as f32);
            SpectralBand {
                name: format!("{}-{}", format_hz_label(b0), format_hz_label(b1)),
                low_hz: b0,
                high_hz: b1,
            }
        })
        .collect()
}

impl SpectrogramProfile {
    pub fn from_samples(
        samples: &[f32],
        config: &SpectrogramConfig,
        tolerances: SpectrogramTolerances,
    ) -> Self {
        let mut analyzer = SpectrogramAnalyzer::new();
        let view = analyzer.from_samples(samples, config);
        let (_, upper) = view.config.frequency_range_hz();
        let bands = default_profile_bands(upper);
        Self::from_view(samples, &view, bands, DEFAULT_PROFILE_WINDOWS, tolerances)
    }

    pub fn from_view(
        samples: &[f32],
        view: &Spectrogram,
        bands: Vec<SpectralBand>,
        time_windows: usize,
        tolerances: SpectrogramTolerances,
    ) -> Self {
        let time_windows = time_windows.max(1);
        let mut band_levels_db = Vec::with_capacity(time_windows * bands.len());
        let mut window_rms_db = Vec::with_capacity(time_windows);
        let duration = view.duration_seconds.max(1e-3);

        for window in 0..time_windows {
            let s0 = samples.len() * window / time_windows;
            let s1 = samples.len() * (window + 1) / time_windows;
            let chunk = samples.get(s0..s1).unwrap_or(&[]);
            let rms = if chunk.is_empty() {
                0.0
            } else {
                rms_level(chunk)
            };
            window_rms_db.push(round_db(20.0 * rms.max(1e-6).log10()));

            let t0 = duration * window as f32 / time_windows as f32;
            let t1 = duration * (window + 1) as f32 / time_windows as f32;
            let frames: Vec<usize> = view
                .matrix
                .time_seconds
                .iter()
                .enumerate()
                .filter(|(_, time)| **time >= t0 && (**time < t1 || window + 1 == time_windows))
                .map(|(index, _)| index)
                .collect();
            for band in &bands {
                let value = if frames.is_empty() || view.matrix.time_bins == 0 {
                    band_level_from_matrix(&view.matrix, 0, band.low_hz, band.high_hz)
                } else {
                    let sum: f32 = frames
                        .iter()
                        .map(|frame| {
                            band_level_from_matrix(&view.matrix, *frame, band.low_hz, band.high_hz)
                        })
                        .sum();
                    sum / frames.len() as f32
                };
                band_levels_db.push(round_db(value));
            }
        }

        let (flux_mean, flux_max) = spectral_flux_stats(&view.matrix, view.config.sample_rate);
        let rms = if samples.is_empty() {
            0.0
        } else {
            rms_level(samples)
        };
        Self {
            schema_version: SPECTROGRAM_PROFILE_SCHEMA_VERSION,
            sample_rate: view.config.sample_rate,
            fft_size: view.config.fft_size,
            hop_size: view.config.hop_size,
            window: view.config.window,
            min_freq_hz: view.config.min_freq_hz,
            max_freq_hz: view.config.max_freq_hz,
            duration_seconds: round3(duration),
            time_windows,
            bands,
            band_levels_db,
            window_rms_db,
            reference_rms: rms,
            reference_flux_mean: flux_mean,
            reference_flux_max: flux_max,
            tolerances,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(text: &str) -> Result<Self, SpectrogramProfileError> {
        let profile: Self = serde_json::from_str(text)
            .map_err(|error| SpectrogramProfileError(format!("invalid profile JSON: {error}")))?;
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), SpectrogramProfileError> {
        if self.schema_version != SPECTROGRAM_PROFILE_SCHEMA_VERSION {
            return Err(SpectrogramProfileError(format!(
                "unsupported profile schema_version {}",
                self.schema_version
            )));
        }
        if self.sample_rate == 0
            || self.hop_size == 0
            || self.fft_size < 8
            || !self.fft_size.is_power_of_two()
        {
            return Err(SpectrogramProfileError(
                "invalid STFT metadata in profile".to_owned(),
            ));
        }
        if self.time_windows == 0 || self.bands.is_empty() {
            return Err(SpectrogramProfileError(
                "profile needs at least one time window and band".to_owned(),
            ));
        }
        if self.band_levels_db.len() != self.time_windows * self.bands.len()
            || self.window_rms_db.len() != self.time_windows
        {
            return Err(SpectrogramProfileError(
                "profile band/RMS array dimensions do not match metadata".to_owned(),
            ));
        }
        for band in &self.bands {
            if !band.low_hz.is_finite()
                || !band.high_hz.is_finite()
                || band.low_hz < 0.0
                || band.high_hz <= band.low_hz
            {
                return Err(SpectrogramProfileError(format!(
                    "invalid band '{}'",
                    band.name
                )));
            }
        }
        if self.band_levels_db.iter().any(|v| !v.is_finite())
            || self.window_rms_db.iter().any(|v| !v.is_finite())
        {
            return Err(SpectrogramProfileError(
                "profile contains non-finite levels".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Validation or JSON decode failure of a reference profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpectrogramProfileError(pub String);

impl fmt::Display for SpectrogramProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "spectrogram profile error: {}", self.0)
    }
}

impl std::error::Error for SpectrogramProfileError {}

fn round_db(value: f32) -> f32 {
    let finite = if value.is_finite() {
        value
    } else {
        STFT_FLOOR_DB
    };
    (finite * 10.0).round() / 10.0
}

fn round3(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0
}

fn spectral_flux_stats(matrix: &SpectrogramMatrix, sample_rate: u32) -> (f32, f32) {
    if matrix.time_bins < 2 || matrix.freq_bins == 0 {
        return (0.0, 0.0);
    }
    let max_freq = (sample_rate.max(1) as f32 * 0.5).min(20_000.0);
    let mut sum = 0.0_f32;
    let mut peak = 0.0_f32;
    let mut count = 0_usize;
    for time in 1..matrix.time_bins {
        let mut rise = 0.0_f32;
        let mut bins = 0_usize;
        for bin in 0..matrix.freq_bins {
            if matrix.frequencies_hz[bin] > max_freq {
                continue;
            }
            let current = matrix.level_at(time, bin).unwrap_or(STFT_FLOOR_DB);
            let previous = matrix.level_at(time - 1, bin).unwrap_or(STFT_FLOOR_DB);
            rise += (current - previous).max(0.0);
            bins += 1;
        }
        if bins > 0 {
            let frame_flux = rise / bins as f32;
            sum += frame_flux;
            peak = peak.max(frame_flux);
            count += 1;
        }
    }
    if count == 0 {
        (0.0, 0.0)
    } else {
        (sum / count as f32, peak)
    }
}

/// Result of comparing a candidate signal against a reference profile.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrogramComparison {
    pub passed: bool,
    pub mean_band_abs_diff_db: f32,
    pub max_window_band_abs_diff_db: f32,
    pub max_band_mean_excess_db: f32,
    pub parasitic_band_count: usize,
    pub parasitic_detected: bool,
    pub band_energy_within_tolerance: bool,
    pub dropout_windows: usize,
    pub dropout_fraction: f32,
    pub dropout_detected: bool,
    pub click_count: usize,
    pub click_detected: bool,
    pub clipped_samples: usize,
    pub max_abs_sample: f32,
    pub clipping_detected: bool,
    pub spectral_flux_mean: f32,
    pub spectral_flux_max: f32,
    pub spectral_flux_mean_ratio: f32,
    pub spectral_flux_within_tolerance: bool,
    pub non_finite_samples: usize,
    pub failures: Vec<String>,
}

fn compare_spectrogram_with_profile(
    view: &Spectrogram,
    samples: &[f32],
    profile: &SpectrogramProfile,
) -> SpectrogramComparison {
    let tolerances = &profile.tolerances;
    let mut failures = Vec::new();
    if let Err(error) = profile.validate() {
        failures.push(error.to_string());
        return SpectrogramComparison {
            passed: false,
            mean_band_abs_diff_db: 0.0,
            max_window_band_abs_diff_db: 0.0,
            max_band_mean_excess_db: 0.0,
            parasitic_band_count: 0,
            parasitic_detected: false,
            band_energy_within_tolerance: false,
            dropout_windows: 0,
            dropout_fraction: 0.0,
            dropout_detected: false,
            click_count: 0,
            click_detected: false,
            clipped_samples: 0,
            max_abs_sample: 0.0,
            clipping_detected: false,
            spectral_flux_mean: 0.0,
            spectral_flux_max: 0.0,
            spectral_flux_mean_ratio: 0.0,
            spectral_flux_within_tolerance: false,
            non_finite_samples: 0,
            failures,
        };
    }

    let bands = profile.bands.len();
    let windows = profile.time_windows;
    let mut total_abs_diff = 0.0_f32;
    let mut max_window_abs_diff = 0.0_f32;
    let mut band_signed_sum = vec![0.0_f32; bands];
    let mut window_count = 0_usize;
    let duration = view.duration_seconds.max(1e-3);

    for window in 0..windows {
        let t0 = duration * window as f32 / windows as f32;
        let t1 = duration * (window + 1) as f32 / windows as f32;
        let frames: Vec<usize> = view
            .matrix
            .time_seconds
            .iter()
            .enumerate()
            .filter(|(_, time)| **time >= t0 && (**time < t1 || window + 1 == windows))
            .map(|(index, _)| index)
            .collect();
        let mut window_abs_sum = 0.0_f32;
        for band_index in 0..bands {
            let band = &profile.bands[band_index];
            let candidate = if frames.is_empty() || view.matrix.time_bins == 0 {
                band_level_from_matrix(&view.matrix, 0, band.low_hz, band.high_hz)
            } else {
                let sum: f32 = frames
                    .iter()
                    .map(|frame| {
                        band_level_from_matrix(&view.matrix, *frame, band.low_hz, band.high_hz)
                    })
                    .sum();
                sum / frames.len() as f32
            };
            let reference = profile.band_levels_db[window * bands + band_index];
            let diff = candidate - reference;
            total_abs_diff += diff.abs();
            window_abs_sum += diff.abs();
            band_signed_sum[band_index] += diff;
        }
        max_window_abs_diff = max_window_abs_diff.max(window_abs_sum / bands as f32);
        window_count += 1;
    }

    let cells = (window_count * bands).max(1) as f32;
    let mean_band_abs_diff_db = total_abs_diff / cells;
    let mut max_band_mean_excess_db = 0.0_f32;
    let mut parasitic_band_count = 0_usize;
    for sum in &band_signed_sum {
        let mean_diff = *sum / window_count.max(1) as f32;
        max_band_mean_excess_db = max_band_mean_excess_db.max(mean_diff);
        if mean_diff > tolerances.parasitic_band_excess_db {
            parasitic_band_count += 1;
        }
    }
    let parasitic_detected = parasitic_band_count > tolerances.max_parasitic_bands;
    let band_energy_within_tolerance = mean_band_abs_diff_db
        <= tolerances.max_mean_band_abs_diff_db
        && max_window_abs_diff <= tolerances.max_window_band_abs_diff_db;

    let mut dropout_windows = 0_usize;
    let mut evaluated_windows = 0_usize;
    for (window, &reference_rms_db) in profile.window_rms_db.iter().enumerate().take(windows) {
        let s0 = samples.len() * window / windows;
        let s1 = samples.len() * (window + 1) / windows;
        if s0 == s1 {
            continue;
        }
        let chunk = &samples[s0..s1];
        let finite_chunk: Vec<f32> = chunk
            .iter()
            .copied()
            .map(|s| if s.is_finite() { s } else { 0.0 })
            .collect();
        let rms_db = 20.0 * rms_level(&finite_chunk).max(1e-6).log10();
        if rms_db < reference_rms_db - tolerances.dropout_drop_db
            && rms_db < tolerances.dropout_quiet_dbfs
        {
            dropout_windows += 1;
        }
        evaluated_windows += 1;
    }
    let dropout_fraction = if evaluated_windows == 0 {
        0.0
    } else {
        dropout_windows as f32 / evaluated_windows as f32
    };
    let dropout_detected = dropout_windows > tolerances.max_dropout_windows;

    let mut click_count = 0_usize;
    let jump_threshold = tolerances.click_jump_threshold.abs().max(1e-4);
    let non_finite_samples = samples.iter().filter(|s| !s.is_finite()).count();
    let mut prev = if samples.first().copied().unwrap_or(0.0).is_finite() {
        samples.first().copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let mut max_abs_sample = 0.0_f32;
    let mut clipped_samples = 0_usize;
    for sample in samples {
        if !sample.is_finite() {
            continue;
        }
        let abs = sample.abs();
        max_abs_sample = max_abs_sample.max(abs);
        if abs >= tolerances.clip_level {
            clipped_samples += 1;
        }
        if (*sample - prev).abs() > jump_threshold {
            click_count += 1;
        }
        prev = *sample;
    }
    let click_detected = click_count > tolerances.max_clicks;
    let clipping_detected = clipped_samples > tolerances.max_clipped_samples;

    let (flux_mean, flux_max) = spectral_flux_stats(&view.matrix, view.config.sample_rate);
    let reference_mean = profile.reference_flux_mean.max(0.01);
    let spectral_flux_mean_ratio = flux_mean / reference_mean;
    let spectral_flux_within_tolerance = spectral_flux_mean_ratio <= tolerances.max_flux_mean_ratio
        && flux_max <= profile.reference_flux_max * tolerances.max_flux_peak_ratio + 6.0;

    if !band_energy_within_tolerance {
        failures.push(format!(
            "band energy difference too large: mean={mean_band_abs_diff_db:.2} dB, max_window_mean={max_window_abs_diff:.2} dB"
        ));
    }
    if parasitic_detected {
        failures.push(format!(
            "parasitic harmonics/second tone detected in {parasitic_band_count} bands (max excess {max_band_mean_excess_db:.1} dB)"
        ));
    }
    if dropout_detected {
        failures.push(format!(
            "audio dropout/silence detected in {dropout_windows}/{evaluated_windows} windows ({:.1}%)",
            dropout_fraction * 100.0
        ));
    }
    if click_detected {
        failures.push(format!(
            "clicks/phase discontinuities detected: {click_count} jumps above {}",
            tolerances.click_jump_threshold
        ));
    }
    if clipping_detected {
        failures.push(format!(
            "clipping/overload detected: {clipped_samples} samples >= {}, peak={max_abs_sample:.3}",
            tolerances.clip_level
        ));
    }
    if !spectral_flux_within_tolerance {
        failures.push(format!(
            "spectral flux deviation: mean ratio {spectral_flux_mean_ratio:.2}, peak {flux_max:.2} dB"
        ));
    }
    if non_finite_samples > 0 {
        failures.push(format!("{non_finite_samples} non-finite samples in input"));
    }

    SpectrogramComparison {
        passed: failures.is_empty(),
        mean_band_abs_diff_db,
        max_window_band_abs_diff_db: max_window_abs_diff,
        max_band_mean_excess_db,
        parasitic_band_count,
        parasitic_detected,
        band_energy_within_tolerance,
        dropout_windows,
        dropout_fraction,
        dropout_detected,
        click_count,
        click_detected,
        clipped_samples,
        max_abs_sample,
        clipping_detected,
        spectral_flux_mean: flux_mean,
        spectral_flux_max: flux_max,
        spectral_flux_mean_ratio,
        spectral_flux_within_tolerance,
        non_finite_samples,
        failures,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{FmPatch, FmSynth, OfflineAudioRenderer, WavFormat};

    const SR: u32 = 48_000;

    fn reference_signal(seconds: f32) -> Vec<f32> {
        let frames = (SR as f32 * seconds) as usize;
        let mut synth = FmSynth::new(4, SR);
        let _voice = synth.note_on(FmPatch::electric_piano(), 261.63, 0.65);
        let mut renderer = OfflineAudioRenderer::new(SR, 512);
        let audio = renderer.render_synth_with(&mut synth, frames, 512, |position, synth| {
            if position == (SR / 2) as u64 {
                let _ = synth.note_on(FmPatch::bell(), 392.0, 0.35);
            }
            if position == (SR * 2) as u64 {
                let _ = synth.note_on(FmPatch::reed(), 329.63, 0.4);
            }
        });
        let mono = mix_to_mono(&audio.samples, audio.channels as usize);
        let peak = mono
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()))
            .max(1e-6);
        mono.into_iter().map(|s| s * (0.45 / peak)).collect()
    }

    fn max_adjacent_delta(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max)
    }

    fn test_config() -> SpectrogramConfig {
        SpectrogramConfig {
            sample_rate: SR,
            fft_size: 1024,
            hop_size: 256,
            ..SpectrogramConfig::default()
        }
    }

    #[test]
    fn linear_and_log_scales_map_positions_and_ticks_distinctly() {
        let linear = SpectrogramConfig {
            min_freq_hz: 0.0,
            ..test_config().with_scale(SpectrogramFrequencyScale::Linear)
        };
        let log = test_config().with_scale(SpectrogramFrequencyScale::Logarithmic);
        assert_eq!(linear.position_for_freq(linear.frequency_range_hz().0), 0.0);
        assert!((linear.position_for_freq(12_000.0) - 0.5).abs() < 1e-5);
        let log_quarter = log.freq_at_position(0.25);
        let log_three_quarter = log.freq_at_position(0.75);
        assert!((log.position_for_freq(log_quarter) - 0.25).abs() < 1e-4);
        assert!(log_three_quarter / log_quarter > 2.0);
        for position in [0.0, 0.2, 0.5, 0.9, 1.0] {
            assert!(
                (log.position_for_freq(log.freq_at_position(position)) - position).abs() < 1e-4
            );
        }
    }

    #[test]
    fn reference_signal_is_clean_against_its_own_profile_and_json_roundtrips() {
        let samples = reference_signal(4.0);
        let config = test_config();
        let profile =
            SpectrogramProfile::from_samples(&samples, &config, SpectrogramTolerances::default());
        let json = profile.to_json().unwrap();
        assert!(!json.contains('\n'));
        assert!(json.contains("\"fft_size\":1024"));
        assert!(json.contains("\"window\":\"hann\""));
        let parsed = SpectrogramProfile::from_json(&json).unwrap();
        assert_eq!(parsed, profile);

        let mut analyzer = SpectrogramAnalyzer::new();
        let clean = analyzer.compare_samples(&samples, &config, &parsed);
        assert!(
            clean.passed,
            "clean reference failed: {:?} (mean_diff={:.2}, window_diff={:.2}, flux_ratio={:.2}, clicks={})",
            clean.failures,
            clean.mean_band_abs_diff_db,
            clean.max_window_band_abs_diff_db,
            clean.spectral_flux_mean_ratio,
            clean.click_count
        );
        assert_eq!(clean.click_count, 0);
        assert_eq!(clean.dropout_windows, 0);
        assert_eq!(clean.clipped_samples, 0);
        assert_eq!(clean.parasitic_band_count, 0);
        assert!(max_adjacent_delta(&samples) < 0.36);

        let mut invalid = profile.clone();
        invalid.schema_version = 99;
        assert!(SpectrogramProfile::from_json(&invalid.to_json().unwrap()).is_err());
    }

    #[test]
    fn detectors_find_dropout_second_tone_click_and_clipping_by_threshold() {
        let base = reference_signal(4.0);
        let config = test_config();
        let profile =
            SpectrogramProfile::from_samples(&base, &config, SpectrogramTolerances::default());
        let mut analyzer = SpectrogramAnalyzer::new();

        let mut silence = base.clone();
        let start = SR as usize / 3;
        for sample in &mut silence[start..start + SR as usize / 2] {
            *sample = 0.0;
        }
        let silence_result = analyzer.compare_samples(&silence, &config, &profile);
        assert!(silence_result.dropout_detected, "{silence_result:?}");
        assert!(silence_result.dropout_windows >= 3, "{silence_result:?}");
        assert!(!silence_result.passed);

        let mut second_tone = base.clone();
        for (index, sample) in second_tone.iter_mut().enumerate() {
            let t = index as f32 / SR as f32;
            *sample += 0.22 * (std::f32::consts::TAU * 2_650.0 * t).sin();
        }
        let tone_result = analyzer.compare_samples(&second_tone, &config, &profile);
        assert!(tone_result.parasitic_detected, "{tone_result:?}");
        assert!(tone_result.parasitic_band_count >= 1);
        assert!(tone_result.max_band_mean_excess_db > 7.0);
        assert!(!tone_result.passed);

        let mut clicked = base.clone();
        for position in [4000_usize, 23_000, 61_000, 110_500, 150_000] {
            clicked[position] = 0.85;
            clicked[position + 1] = -0.85;
        }
        let click_result = analyzer.compare_samples(&clicked, &config, &profile);
        assert!(click_result.click_detected, "{click_result:?}");
        assert!(click_result.click_count >= 5, "{click_result:?}");
        assert!(!click_result.passed);

        let mut clipped = base.clone();
        for sample in &mut clipped {
            *sample = (*sample * 6.0).clamp(-1.0, 1.0);
        }
        let clip_result = analyzer.compare_samples(&clipped, &config, &profile);
        assert!(clip_result.clipping_detected, "{clip_result:?}");
        assert!(clip_result.clipped_samples > 100, "{clip_result:?}");
        assert!(clip_result.max_abs_sample >= 0.98);
        assert!(!clip_result.passed);
    }

    #[test]
    fn sources_from_wav_offline_and_tap_build_bounded_tessellated_geometry_and_svg() {
        use crate::audio::telemetry::{SignalSource, SignalTapHub};
        let samples = reference_signal(2.0);
        let recorded = RecordedAudio::new(SR, 1, samples.clone());
        let wav_bytes = recorded.to_wav_bytes(WavFormat::Pcm16);
        let config = test_config();
        let font = VectorFont::neurocast().unwrap();

        let mut analyzer = SpectrogramAnalyzer::new();
        let from_wav = analyzer.from_wav_bytes(&wav_bytes, &config).unwrap();
        assert_eq!(from_wav.config.sample_rate, SR);
        assert!(from_wav.matrix.time_bins > 100);
        assert!(from_wav.peak_level_db() > -40.0);

        let hub = SignalTapHub::new(8_192);
        let mut drained_sources: Vec<Vec<f32>> = (0..4).map(|_| Vec::new()).collect();
        for chunk in samples.chunks(4_096) {
            for (index, source) in [
                SignalSource::Master,
                SignalSource::MusicBus,
                SignalSource::SfxBus,
                SignalSource::EffectOutput,
            ]
            .into_iter()
            .enumerate()
            {
                hub.push_pcm(source, chunk);
                hub.drain(source, &mut drained_sources[index]);
            }
        }
        for drained in &drained_sources {
            assert_eq!(drained.len(), samples.len());
            let view = analyzer.from_samples(drained, &config);
            assert_eq!(view.matrix.time_bins, from_wav.matrix.time_bins);
        }

        for scale in [
            SpectrogramFrequencyScale::Linear,
            SpectrogramFrequencyScale::Logarithmic,
        ] {
            let scaled = config.clone().with_scale(scale);
            let view = analyzer.from_samples(&samples, &scaled);
            let options = SpectrogramSceneOptions {
                max_columns: 120,
                max_rows: 48,
                ..SpectrogramSceneOptions::default()
            };
            let scene = view.to_scene(&font, &options);
            assert!(scene.commands.len() > 120 * 48);
            assert!(scene.commands.len() < 30_000);
            let mesh = scene.tessellate().expect("scene tessellates");
            assert!(mesh.indices.len() >= 120 * 48 * 6);
            assert!(mesh.vertices.iter().all(|vertex| {
                vertex.position.iter().all(|coord| coord.is_finite())
                    && vertex.color.iter().all(|coord| coord.is_finite())
            }));
            for vertex in mesh.vertices.iter().take(200) {
                let clip = scene
                    .camera
                    .world_to_clip(VectorPoint::new(vertex.position[0], vertex.position[1]));
                assert!(
                    clip.x.abs() <= 1.05 && clip.y.abs() <= 1.05,
                    "clip={clip:?}"
                );
            }

            let batch = view.to_batched_scene(&font, &options).unwrap();
            assert!(!batch.mesh.indices.is_empty());
            assert!(!batch.draw_order.is_empty());
            assert!(batch.stats.draw_calls >= 1);

            let svg = view.to_svg(&options);
            assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
            assert!(svg.trim_end().ends_with("</svg>"));
            assert!(svg.contains("dB"));
            assert!(svg.contains("linear Hz") == (scale == SpectrogramFrequencyScale::Linear));
            assert!(!svg.contains("NaN") && !svg.contains("inf"));
            assert_eq!(
                svg.matches("<rect ").count(),
                2 + 120 * 48 + options.colorbar_steps
            );
            let path = view
                .save_to_diagnostics("spectrogram-unit-test.svg", &options)
                .unwrap();
            let saved = std::fs::read_to_string(path).unwrap();
            assert_eq!(saved, svg);
        }
    }

    #[test]
    fn live_effect_output_tap_and_stereo_float_wav_produce_spectrograms() {
        use std::sync::Arc;

        use crate::audio::telemetry::{EngineTelemetry, SignalSource};
        use crate::audio::{AudioBus, AudioEffects, EffectKind};

        let samples = reference_signal(2.0);
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(true);
        let mut effects = AudioEffects::new(SR);
        effects.set_telemetry(Some(Arc::clone(&telemetry)));
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.35);

        let mut processed = Vec::with_capacity(samples.len());
        for chunk in samples.chunks(512) {
            let mut block = chunk.to_vec();
            effects.process_bus(AudioBus::Music, &mut block, 1);
            processed.extend_from_slice(&block);
        }
        let mut tapped = Vec::new();
        telemetry
            .taps
            .drain(SignalSource::EffectOutput, &mut tapped);
        assert_eq!(tapped.len(), processed.len());

        let config = test_config();
        let mut analyzer = SpectrogramAnalyzer::new();
        let tap_view = analyzer.from_samples(&tapped, &config);
        assert!(tap_view.matrix.time_bins > 200);
        assert!(tap_view.peak_level_db() > -40.0);

        let stereo = RecordedAudio::new(SR, 2, {
            let mut interleaved = Vec::with_capacity(processed.len() * 2);
            for sample in &processed {
                interleaved.push(*sample);
                interleaved.push(*sample * 0.8);
            }
            interleaved
        });
        let bytes = stereo.to_wav_bytes(WavFormat::Float32);
        let wav_view = analyzer.from_wav_bytes(&bytes, &config).unwrap();
        assert_eq!(wav_view.config.sample_rate, SR);
        assert!((wav_view.peak_level_db() - tap_view.peak_level_db()).abs() < 6.0);
        assert!((wav_view.duration_seconds() - tap_view.duration_seconds()).abs() < 0.02);
    }

    #[test]
    fn palette_clamps_and_interpolates() {
        let low = spectrogram_color(-120.0, -100.0, -10.0);
        let high = spectrogram_color(-1.0, -100.0, -10.0);
        let nan = spectrogram_color(f32::NAN, -100.0, -10.0);
        assert_eq!(low, spectrogram_color(-500.0, -100.0, -10.0));
        assert_eq!(high, spectrogram_color(20.0, -100.0, -10.0));
        assert_eq!(nan, low);
        assert!(high.r > low.r);
    }
}
