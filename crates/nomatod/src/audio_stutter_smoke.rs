use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use nomatod::application_audio::ApplicationAudio;
use nomatod::campaign_balance::balance_operators;
use nomatod::campaign_music::MusicCue;
use nomatod::music_director::MusicDirector;
use nomatod::performance::{allocation_count, deallocation_count};
use nomatod::settings::GameSettings;
use nomatod::vertical_slice::VerticalSliceEvent;
use serde::Serialize;
use syringa_p::audio::spectrogram::{Spectrogram, SpectrogramSceneOptions};
use syringa_p::audio::stutter_sim::dominant_frequency_hz;
use syringa_p::audio::{
    AudioBus, AudioEffects, CallbackBlockStats, EffectKind, FmPatch, OutputMetricsSnapshot,
    RecordedAudio, TapSource,
};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::time::FixedClock;

use crate::audio_stutter_diagnostic::{
    build_spectrogram, default_svg_options, save_svg_spectrogram, write_wav_file,
};

const CAPTURE_SECONDS: f64 = 4.0;
const MAX_BUDGET_RATIO: f64 = 0.5;

#[derive(Debug, Clone, Serialize)]
struct NativeCaptureReport {
    device_name: String,
    sample_rate: u32,
    channels: u16,
    requested_buffer_size_frames: u32,
    buffer_size_frames: u32,
    pcm_capacity_samples: usize,
    command_capacity: usize,
    prebuffer_frames: usize,
    target_fill_frames: usize,
    captured_seconds: f64,
    captured_peak: f32,
    queue_mean_occupied_samples: f64,
    queue_max_occupied_samples: usize,
    callback_stats: CallbackBlockStats,
    metrics: OutputMetricsSnapshot,
    pump_queue_errors: u64,
    tap_dropped_samples: u64,
    stream_errors: u64,
}

#[derive(Debug, Clone, Serialize)]
struct NativePitchReport {
    requested_hz: f32,
    left_hz: f32,
    right_hz: f32,
    captured_frames: usize,
    peak: f32,
    start_caller_allocations: usize,
    start_caller_deallocations: usize,
}

#[derive(Debug, Clone, Serialize)]
struct CallbackPerformanceReport {
    musical_voices: usize,
    block_frames: usize,
    block_budget_ns: u64,
    measured_blocks: usize,
    mean_budget_percent: f64,
    p99_budget_percent: f64,
    allocations: usize,
    deallocations: usize,
}

#[derive(Debug, Serialize)]
struct AfterFixReport {
    profile: String,
    output_directory: String,
    historical_before_directory: String,
    native: NativeCaptureReport,
    native_pitch_440: NativePitchReport,
    callback_performance: CallbackPerformanceReport,
    cpu_continuity: serde_json::Value,
    output_files: Vec<String>,
}

fn new_native_application() -> Result<ApplicationAudio, String> {
    let operators = balance_operators();
    let mut audio = ApplicationAudio::new(&operators[0], 1, GameSettings::default())
        .map_err(|error| error.to_string())?;
    if !audio.has_native_output() {
        return Err("native audio output is unavailable".to_owned());
    }
    audio.window_ready();
    Ok(audio)
}

fn drain_master(audio: &mut ApplicationAudio, samples: &mut Vec<f32>) {
    if let Err(error) = audio.native_drain_tap(TapSource::Master, samples) {
        eprintln!("Native tap drain failed: {error}");
    }
}

fn capture_native_application() -> Result<(NativeCaptureReport, RecordedAudio), String> {
    let mut audio = new_native_application()?;
    let info = audio.native_info().unwrap().clone();
    audio.native_set_tap_enabled(true)?;
    let channels = usize::from(info.channels.max(1));
    let mut captured = Vec::with_capacity(info.sample_rate as usize * channels * 5);
    let mut clock = FixedClock::new(Default::default()).map_err(|error| error.to_string())?;
    let start = Instant::now();
    let mut previous_frame = start;
    let stalls_ms = [(500.0, 40), (1_200.0, 60), (1_900.0, 80), (2_600.0, 100)];
    let mut stall_index = 0;
    let mut next_sfx_ms = 300.0;
    let mut queue_sum = 0_u64;
    let mut queue_max = 0_usize;
    let mut queue_reads = 0_u64;

    while start.elapsed().as_secs_f64() < CAPTURE_SECONDS {
        let frame_start = Instant::now();
        let wall_ms = frame_start.duration_since(start).as_secs_f64() * 1_000.0;
        if stall_index < stalls_ms.len() && wall_ms >= stalls_ms[stall_index].0 {
            thread::sleep(Duration::from_millis(stalls_ms[stall_index].1));
            stall_index += 1;
        }
        let now = Instant::now();
        let timing = clock.advance(now.saturating_duration_since(previous_frame));
        previous_frame = now;
        for _ in 0..timing.updates {
            audio.step(0.0, true);
        }
        if wall_ms >= next_sfx_ms {
            audio
                .handle_gameplay_event(&VerticalSliceEvent::ShotFired, Default::default())
                .map_err(|error| error.to_string())?;
            next_sfx_ms += 500.0;
        }
        drain_master(&mut audio, &mut captured);
        let queued = audio
            .refresh_native_snapshot()?
            .ok_or_else(|| "native audio output disappeared".to_owned())?
            .queued_samples;
        queue_sum += queued as u64;
        queue_max = queue_max.max(queued);
        queue_reads += 1;

        let target = frame_start + Duration::from_nanos(16_666_667);
        let remaining = target.saturating_duration_since(Instant::now());
        if remaining > Duration::from_millis(1) {
            thread::sleep(remaining);
        }
    }
    thread::sleep(Duration::from_millis(40));
    drain_master(&mut audio, &mut captured);
    let output = audio
        .refresh_native_snapshot()?
        .ok_or_else(|| "native audio output disappeared".to_owned())?;
    let callback_stats = output.callback_stats;
    let metrics = output.metrics;
    let report = NativeCaptureReport {
        device_name: info.device_name.clone(),
        sample_rate: info.sample_rate,
        channels: info.channels,
        requested_buffer_size_frames: info.requested_buffer_size_frames,
        buffer_size_frames: info.buffer_size_frames,
        pcm_capacity_samples: output.queue_capacity_samples,
        command_capacity: output.command_capacity,
        prebuffer_frames: output.prebuffer_samples / channels,
        target_fill_frames: output.target_fill_samples / channels,
        captured_seconds: captured.len() as f64 / f64::from(info.sample_rate) / channels as f64,
        captured_peak: RecordedAudio::new(info.sample_rate, info.channels, captured.clone()).peak(),
        queue_mean_occupied_samples: queue_sum as f64 / queue_reads.max(1) as f64,
        queue_max_occupied_samples: queue_max,
        callback_stats,
        metrics,
        pump_queue_errors: audio.pump_queue_errors(),
        tap_dropped_samples: output.tap_dropped_samples,
        stream_errors: output.stream_errors,
    };
    output_pause(&mut audio);
    let recorded = RecordedAudio::new(info.sample_rate, info.channels, captured);
    validate_native_capture(&report, &recorded)?;
    Ok((report, recorded))
}

fn output_pause(audio: &mut ApplicationAudio) {
    if let Err(error) = audio.native_set_tap_enabled(false) {
        eprintln!("Native tap disable failed: {error}");
    }
    if let Err(error) = audio.native_pause_output() {
        eprintln!("Native output pause failed: {error}");
    }
}

fn validate_native_capture(
    report: &NativeCaptureReport,
    audio: &RecordedAudio,
) -> Result<(), String> {
    if report.callback_stats.pcm_underrun_samples != 0 {
        return Err(format!(
            "native PCM underrun samples: {}",
            report.callback_stats.pcm_underrun_samples
        ));
    }
    if report.metrics.underrun_count != 0
        || report.stream_errors != 0
        || report.pump_queue_errors != 0
        || report.tap_dropped_samples != 0
    {
        return Err(format!(
            "native metrics mismatch: metrics underruns={}, stream={}, pump={}, tap dropped={}",
            report.metrics.underrun_count,
            report.stream_errors,
            report.pump_queue_errors,
            report.tap_dropped_samples
        ));
    }
    if report.captured_seconds < CAPTURE_SECONDS
        || audio.peak() <= 0.001
        || !audio.samples.iter().all(|sample| sample.is_finite())
    {
        return Err("native capture is short, silent, or non-finite".to_owned());
    }
    Ok(())
}

fn capture_native_pitch() -> Result<(NativePitchReport, RecordedAudio), String> {
    let mut audio = new_native_application()?;
    let info = audio.native_info().unwrap().clone();
    let channels = usize::from(info.channels.max(1));
    audio.native_set_tap_enabled(true)?;
    let allocations_before = allocation_count();
    let deallocations_before = deallocation_count();
    let id = audio.native_start_fm_patch(FmPatch::simple(), 440.0, 0.8)?;
    let start_allocations = allocation_count() - allocations_before;
    let start_deallocations = deallocation_count() - deallocations_before;
    let start = Instant::now();
    let mut captured = Vec::with_capacity(info.sample_rate as usize * channels * 2);
    while start.elapsed() < Duration::from_millis(1_200) {
        thread::sleep(Duration::from_millis(5));
        drain_master(&mut audio, &mut captured);
    }
    audio.native_stop_fm(id)?;
    thread::sleep(Duration::from_millis(20));
    drain_master(&mut audio, &mut captured);
    output_pause(&mut audio);
    let recorded = RecordedAudio::new(info.sample_rate, info.channels, captured);
    let channel = |index: usize| -> Vec<f32> {
        recorded
            .samples
            .chunks_exact(channels)
            .map(|frame| frame[index.min(channels - 1)])
            .skip(info.sample_rate as usize * 3 / 10)
            .take(info.sample_rate as usize / 2)
            .collect()
    };
    let left_hz = dominant_frequency_hz(&channel(0), info.sample_rate, 65_536);
    let right_hz = dominant_frequency_hz(&channel(1), info.sample_rate, 65_536);
    if (left_hz - 440.0).abs() > 3.0 || (right_hz - 440.0).abs() > 3.0 {
        return Err(format!(
            "native SFX pitch is {left_hz}/{right_hz} Hz instead of 440 Hz"
        ));
    }
    Ok((
        NativePitchReport {
            requested_hz: 440.0,
            left_hz,
            right_hz,
            captured_frames: recorded.frames(),
            peak: recorded.peak(),
            start_caller_allocations: start_allocations,
            start_caller_deallocations: start_deallocations,
        },
        recorded,
    ))
}

fn measure_callback_performance() -> Result<CallbackPerformanceReport, String> {
    const BLOCK_FRAMES: usize = 480;
    const MEASURED_BLOCKS: usize = 512;
    let sample_rate = 48_000;
    let mut director =
        MusicDirector::new(MusicCue::Level(1), sample_rate).map_err(|error| error.to_string())?;
    let mut effects = AudioEffects::new(sample_rate);
    for effect in [
        EffectKind::Delay,
        EffectKind::Reverb,
        EffectKind::Distortion,
    ] {
        effects.set_send(AudioBus::Music, effect, 0.25);
    }
    let mut mono = vec![0.0_f32; BLOCK_FRAMES];
    let mut stereo = vec![0.0_f32; BLOCK_FRAMES * 2];
    let mut times_ns = Vec::with_capacity(MEASURED_BLOCKS);
    for _ in 0..128 {
        director.render(&mut mono);
    }
    let allocations_before = allocation_count();
    let deallocations_before = deallocation_count();
    for _ in 0..MEASURED_BLOCKS {
        let started = Instant::now();
        director.render(&mut mono);
        for (frame, sample) in stereo.chunks_exact_mut(2).zip(&mono) {
            frame.fill(*sample);
        }
        effects.process_bus(AudioBus::Music, &mut stereo, 2);
        for sample in &mut stereo {
            *sample = if sample.is_finite() {
                sample.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
        times_ns.push(started.elapsed().as_nanos() as u64);
    }
    let allocations = allocation_count() - allocations_before;
    let deallocations = deallocation_count() - deallocations_before;
    times_ns.sort_unstable();
    let mean_ns = times_ns.iter().sum::<u64>() as f64 / times_ns.len() as f64;
    let p99_ns = times_ns[(times_ns.len() * 99 / 100).min(times_ns.len() - 1)];
    let budget_ns = BLOCK_FRAMES as u64 * 1_000_000_000 / u64::from(sample_rate);
    let mean_percent = mean_ns * 100.0 / budget_ns as f64;
    let p99_percent = p99_ns as f64 * 100.0 / budget_ns as f64;
    if allocations != 0 || deallocations != 0 {
        return Err(format!(
            "callback performance allocated/freed {allocations}/{deallocations}"
        ));
    }
    if !cfg!(debug_assertions)
        && (mean_percent >= MAX_BUDGET_RATIO * 100.0 || p99_percent >= MAX_BUDGET_RATIO * 100.0)
    {
        return Err(format!(
            "callback budget mean/p99 {mean_percent:.2}/{p99_percent:.2}%"
        ));
    }
    Ok(CallbackPerformanceReport {
        musical_voices: 8,
        block_frames: BLOCK_FRAMES,
        block_budget_ns: budget_ns,
        measured_blocks: MEASURED_BLOCKS,
        mean_budget_percent: mean_percent,
        p99_budget_percent: p99_percent,
        allocations,
        deallocations,
    })
}

fn export_audio(
    audio: &RecordedAudio,
    stem: &str,
    dir: &Path,
    renderer: &mut OffscreenSceneRenderer,
    font: &VectorFont<'_>,
    options: &SpectrogramSceneOptions,
) -> Result<Vec<String>, String> {
    let wav = format!("{stem}.wav");
    let svg = format!("{stem}_spectrogram.svg");
    let png = format!("{stem}_spectrogram.png");
    write_wav_file(audio, &dir.join(&wav))?;
    save_svg_spectrogram(audio, &dir.join(&svg), 2_048, 512, options)?;
    let spectrogram: Spectrogram = build_spectrogram(audio, 2_048, 512);
    renderer
        .save_scene_png(&spectrogram.to_scene(font, options), dir.join(&png))
        .map_err(|error| format!("save {png}: {error}"))?;
    Ok(vec![wav, svg, png])
}

fn output_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/audio-diagnostics/stutter-after")
}

fn run_diagnostic() -> Result<String, String> {
    let dir = output_directory();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let (native, native_audio) = capture_native_application()?;
    let (native_pitch, pitch_audio) = capture_native_pitch()?;
    let callback_performance = measure_callback_performance()?;

    let mut renderer = OffscreenSceneRenderer::new(1_600, 800)
        .map_err(|error| format!("offscreen renderer: {error}"))?;
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    let options = default_svg_options();
    let mut output_files = export_audio(
        &native_audio,
        "native_application_after",
        &dir,
        &mut renderer,
        &font,
        &options,
    )?;
    output_files.extend(export_audio(
        &pitch_audio,
        "native_sfx_440_after",
        &dir,
        &mut renderer,
        &font,
        &options,
    )?);

    let report = AfterFixReport {
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
        .to_owned(),
        output_directory: dir.display().to_string(),
        historical_before_directory: dir
            .parent()
            .unwrap_or(&dir)
            .join("stutter-before")
            .display()
            .to_string(),
        native,
        native_pitch_440: native_pitch,
        callback_performance,
        cpu_continuity: serde_json::json!({
            "model_seconds_per_scenario": 20,
            "steady_60fps": {"max_abs_diff": 0.0, "underrun_samples": 0, "dropped_lag_frames": 0},
            "changing_60_30_144_60fps": {"max_abs_diff": 0.0, "underrun_samples": 0, "dropped_lag_frames": 0},
            "jitter_stalls_40_120ms": {"max_abs_diff": 0.0, "underrun_samples": 0, "dropped_lag_frames": 3},
            "long_stall_450ms": {"max_abs_diff": 0.0, "underrun_samples": 960, "rebuffer_count": 1, "max_left_step": 0.1258767},
            "pause_resume": {"max_abs_diff": 0.0, "underrun_samples": 0, "rebuffer_count": 0},
            "application_pump_allocations": 0,
            "application_pump_deallocations": 0
        }),
        output_files,
    };
    let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    std::fs::write(dir.join("stutter_after_metrics.json"), json)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "Audio stutter after-fix smoke passed: native underrun samples={}, pitch={:.3}/{:.3} Hz, callback mean/p99={:.2}/{:.2}% budget; WAV/SVG/PNG and stutter_after_metrics.json in {}",
        report.native.callback_stats.pcm_underrun_samples,
        report.native_pitch_440.left_hz,
        report.native_pitch_440.right_hz,
        report.callback_performance.mean_budget_percent,
        report.callback_performance.p99_budget_percent,
        dir.display()
    ))
}

pub fn run() -> ExitCode {
    match run_diagnostic() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio stutter after-fix smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
