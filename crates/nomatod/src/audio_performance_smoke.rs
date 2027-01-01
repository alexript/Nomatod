use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use serde::Serialize;
use syringa_p::audio::{
    AudioBus, AudioEffects, EffectKind, FmPreset, FmStereoMix, FmSynth, RecordedAudio,
    SpectrumAnalyzer, VoiceKind, WindowFunction,
};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;

use crate::audio_stutter_diagnostic::{
    build_spectrogram, default_svg_options, save_svg_spectrogram, write_wav_file,
};
use crate::performance::{allocation_count, deallocation_count};
use nomatod::settings::GameSettings;

const SAMPLE_RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 480;
const MEASURED_BLOCKS: usize = 512;
const MAX_BUDGET_PERCENT: f64 = 50.0;
const MUSIC_FREQUENCIES: [f32; 8] = [110.0, 165.0, 220.0, 277.0, 330.0, 440.0, 554.0, 660.0];

struct VoiceGraph {
    music_synth: FmSynth,
    sfx_synth: FmSynth,
    effects: AudioEffects,
    left: Vec<f32>,
    right: Vec<f32>,
    delay: Vec<f32>,
    reverb: Vec<f32>,
    distortion: Vec<f32>,
    music: Vec<f32>,
    sfx: Vec<f32>,
    master: Vec<f32>,
    music_volume: f32,
    sfx_volume: f32,
}

impl VoiceGraph {
    fn new() -> Self {
        let mut music_synth = FmSynth::new(8, SAMPLE_RATE);
        for (index, frequency) in MUSIC_FREQUENCIES.into_iter().enumerate() {
            let mut patch = FmPreset::ALL[index].patch();
            for operator in &mut patch.operators {
                operator.envelope.attack = 0.005;
                operator.envelope.decay = 0.05;
                operator.envelope.sustain = 0.8;
                operator.envelope.release = 0.2;
            }
            patch.lfo.rate_hz = 1.5 + index as f32 * 0.25;
            patch.lfo.vibrato_cents = 2.0;
            patch.lfo.tremolo_depth = 0.04;
            patch.sends.delay = 0.1;
            patch.sends.reverb = 0.15;
            patch.sends.distortion = 0.05;
            patch.pan = -0.85 + index as f32 * 1.7 / 7.0;
            music_synth.note_on(patch, frequency, 0.65);
        }
        let mut sfx_synth = FmSynth::new(4, SAMPLE_RATE);
        for (index, frequency) in [880.0, 990.0, 1_100.0, 1_320.0].into_iter().enumerate() {
            let mut patch = FmPreset::Bell.patch();
            patch.pan = -0.6 + index as f32 * 0.4;
            sfx_synth.note_on_role(patch, frequency, 0.18, VoiceKind::Sfx);
        }
        let mut effects = AudioEffects::new(SAMPLE_RATE);
        for bus in [AudioBus::Music, AudioBus::Sfx] {
            for (effect, amount) in [
                (EffectKind::Delay, 0.2),
                (EffectKind::Reverb, 0.2),
                (EffectKind::Distortion, 0.08),
            ] {
                effects.set_send(bus, effect, amount);
            }
        }
        let preferences = GameSettings::default().preferences;
        Self {
            music_synth,
            sfx_synth,
            effects,
            left: vec![0.0; BLOCK_FRAMES],
            right: vec![0.0; BLOCK_FRAMES],
            delay: vec![0.0; BLOCK_FRAMES],
            reverb: vec![0.0; BLOCK_FRAMES],
            distortion: vec![0.0; BLOCK_FRAMES],
            music: vec![0.0; BLOCK_FRAMES * 2],
            sfx: vec![0.0; BLOCK_FRAMES * 2],
            master: vec![0.0; BLOCK_FRAMES * 2],
            music_volume: preferences.music_volume,
            sfx_volume: preferences.sfx_volume,
        }
    }

    fn render_block(&mut self) -> &[f32] {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.delay.fill(0.0);
        self.reverb.fill(0.0);
        self.distortion.fill(0.0);
        self.music_synth.mix_stereo(&mut FmStereoMix {
            left: &mut self.left,
            right: &mut self.right,
            delay: &mut self.delay,
            reverb: &mut self.reverb,
            distortion: &mut self.distortion,
        });
        for (index, frame) in self.music.chunks_exact_mut(2).enumerate() {
            frame[0] = self.left[index];
            frame[1] = self.right[index];
        }
        self.sfx_synth.mix_into_interleaved(&mut self.sfx, 2);
        self.effects
            .process_bus(AudioBus::Music, &mut self.music, 2);
        self.effects.process_bus(AudioBus::Sfx, &mut self.sfx, 2);
        for index in 0..self.master.len() {
            let sample = self.music[index] * self.music_volume + self.sfx[index] * self.sfx_volume;
            self.master[index] = if sample.is_finite() { sample } else { 0.0 };
        }
        &self.master
    }
}

#[derive(Debug, Serialize)]
struct PerformanceReport {
    profile: String,
    musical_voices: usize,
    active_sfx_voices: usize,
    block_frames: usize,
    block_budget_ns: u64,
    measured_blocks: usize,
    mean_budget_percent: f64,
    p99_budget_percent: f64,
    allocations: usize,
    deallocations: usize,
    reference_frames: usize,
    reference_peak: f32,
    headroom_db: f32,
    clipped_samples: usize,
    voice_levels_db: BTreeMap<String, f32>,
    output_directory: String,
}

fn output_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/audio-diagnostics/performance")
}

fn run_performance_check() -> Result<PerformanceReport, String> {
    let mut graph = VoiceGraph::new();
    for _ in 0..128 {
        graph.render_block();
    }
    let mut times_ns = Vec::with_capacity(MEASURED_BLOCKS);
    let allocations_before = allocation_count();
    let deallocations_before = deallocation_count();
    for _ in 0..MEASURED_BLOCKS {
        let started = Instant::now();
        graph.render_block();
        times_ns.push(started.elapsed().as_nanos() as u64);
    }
    let allocations = allocation_count() - allocations_before;
    let deallocations = deallocation_count() - deallocations_before;
    times_ns.sort_unstable();
    let mean_ns = times_ns.iter().sum::<u64>() as f64 / times_ns.len() as f64;
    let p99_ns = times_ns[(times_ns.len() * 99 / 100).min(times_ns.len() - 1)];
    let budget_ns = BLOCK_FRAMES as u64 * 1_000_000_000 / u64::from(SAMPLE_RATE);
    let mean_percent = mean_ns * 100.0 / budget_ns as f64;
    let p99_percent = p99_ns as f64 * 100.0 / budget_ns as f64;
    if !cfg!(debug_assertions)
        && (mean_percent >= MAX_BUDGET_PERCENT || p99_percent >= MAX_BUDGET_PERCENT)
    {
        return Err(format!(
            "callback mean/p99 {mean_percent:.2}/{p99_percent:.2}%"
        ));
    }
    if allocations != 0 || deallocations != 0 {
        return Err(format!(
            "callback allocated/freed {allocations}/{deallocations}"
        ));
    }

    let mut reference_samples = Vec::with_capacity(SAMPLE_RATE as usize * 2 * 2);
    for _ in 0..200 {
        reference_samples.extend_from_slice(graph.render_block());
    }
    let reference = RecordedAudio::new(SAMPLE_RATE, 2, reference_samples);
    let peak = reference.peak();
    let clipped_samples = reference
        .samples
        .iter()
        .filter(|sample| sample.abs() >= 1.0)
        .count();
    if clipped_samples != 0 {
        return Err(format!(
            "8-voice mix has {clipped_samples} clipped samples, peak {peak}"
        ));
    }
    let mono: Vec<f32> = reference
        .samples
        .chunks_exact(2)
        .map(|frame| (frame[0] + frame[1]) * 0.5)
        .collect();
    let analysis_start = mono.len() / 2 - 16_384;
    let mut analyzer = SpectrumAnalyzer::new(16_384, WindowFunction::Hann, SAMPLE_RATE, -120.0);
    let curve = analyzer.spectrum_db(&mono[analysis_start..]);
    let mut voice_levels_db = BTreeMap::new();
    for frequency in MUSIC_FREQUENCIES {
        let bin = (frequency / curve.bin_hz).round() as usize;
        let level = curve.level_at(bin);
        voice_levels_db.insert(format!("{frequency:.0}"), level);
    }
    println!("Eight-voice spectral levels: {voice_levels_db:?}");
    for frequency in MUSIC_FREQUENCIES {
        let level = voice_levels_db[&format!("{frequency:.0}")];
        if level < -50.0 {
            return Err(format!("voice {frequency} Hz is masked: {level:.2} dB"));
        }
    }

    let dir = output_directory();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    write_wav_file(&reference, &dir.join("eight_voice_reference.wav"))?;
    let options = default_svg_options();
    save_svg_spectrogram(
        &reference,
        &dir.join("eight_voice_reference_spectrogram.svg"),
        2_048,
        256,
        &options,
    )?;
    let mut renderer = OffscreenSceneRenderer::new(1_600, 800)
        .map_err(|error| format!("offscreen renderer: {error}"))?;
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    renderer
        .save_scene_png(
            &build_spectrogram(&reference, 2_048, 256).to_scene(&font, &options),
            dir.join("eight_voice_reference_spectrogram.png"),
        )
        .map_err(|error| error.to_string())?;

    Ok(PerformanceReport {
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .to_owned(),
        musical_voices: 8,
        active_sfx_voices: 4,
        block_frames: BLOCK_FRAMES,
        block_budget_ns: budget_ns,
        measured_blocks: MEASURED_BLOCKS,
        mean_budget_percent: mean_percent,
        p99_budget_percent: p99_percent,
        allocations,
        deallocations,
        reference_frames: reference.frames(),
        reference_peak: peak,
        headroom_db: -20.0 * peak.max(1.0e-6).log10(),
        clipped_samples,
        voice_levels_db,
        output_directory: dir.display().to_string(),
    })
}

pub fn run() -> ExitCode {
    match run_performance_check() {
        Ok(report) => {
            let json = match serde_json::to_string_pretty(&report) {
                Ok(json) => json,
                Err(error) => {
                    eprintln!("Audio performance report serialization failed: {error}");
                    return ExitCode::FAILURE;
                }
            };
            if let Err(error) = std::fs::write(
                Path::new(&report.output_directory).join("audio_performance_report.json"),
                json,
            ) {
                eprintln!("Audio performance report write failed: {error}");
                return ExitCode::FAILURE;
            }
            println!(
                "Audio performance smoke passed: 8 FM voices + 4 SFX + effects, mean/p99 {:.2}/{:.2}% of 10 ms budget, peak {:.4} ({:.2} dB headroom), {} clipped samples, 0 alloc/dealloc; reference in {}",
                report.mean_budget_percent,
                report.p99_budget_percent,
                report.reference_peak,
                report.headroom_db,
                report.clipped_samples,
                report.output_directory
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio performance smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
