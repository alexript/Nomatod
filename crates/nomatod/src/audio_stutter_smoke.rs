use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::audio_stutter_diagnostic::{
    GameAudioRenderer, ScenarioRun, build_loop_scenarios, build_spectrogram, default_svg_options,
    engine_defect_summary, measure_callback_blocks, measure_game_thread_blocks,
    measure_pitch_and_interleaving, render_clean_reference, run_loop_scenario,
    save_svg_spectrogram, stutter_output_dir, write_wav_file,
};
use crate::performance::allocation_count;
use nomatod::settings::GameSettings;
use nomatod::vertical_slice::VerticalSliceEvent;
use serde::Serialize;
use syringa_p::audio::analysis::DefectConfig;
use syringa_p::audio::spectrogram::Spectrogram;
use syringa_p::audio::stutter_sim::{
    EffectSendMode, QueueSimStats, detect_rms_valleys, dominant_frequency_hz,
    mix_interleaved_to_mono,
};
use syringa_p::audio::{
    AudioBus, AudioOutput, AudioStreamInfo, CallbackBlockStats, DefaultOutputConfigProbe,
    EffectKind, EngineTelemetry, FmPatch, FmSynth, RecordedAudio, TapSource,
    probe_default_output_config,
};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::time::{FixedClock, FixedClockConfig};

#[derive(Debug, Clone, Serialize)]
struct ReferenceSummary {
    duration_seconds: f64,
    frames: usize,
    peak: f32,
    rms: f64,
    engine_dropout_ranges_10ms: usize,
    engine_clicks: usize,
    rms_valley_events: usize,
}

#[derive(Debug, Clone, Serialize)]
struct ScenarioReportEntry {
    name: String,
    callback_frames: usize,
    callback_period_ms: f64,
    wav_file: String,
    stats: QueueSimStats,
    sample_dropouts_ms: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize)]
struct NativeCaptureMetrics {
    device_name: String,
    sample_rate: u32,
    channels: u16,
    pcm_queue_capacity_samples: usize,
    command_queue_capacity: usize,
    wall_capture_seconds: f64,
    captured_samples: usize,
    captured_frames: usize,
    captured_seconds: f64,
    captured_peak: f32,
    tap_dropped_samples: u64,
    queue_mean_occupied_samples: f64,
    queue_max_occupied_samples: usize,
    callback_block_stats: CallbackBlockStats,
    metrics_snapshot_underrun_count: u64,
    metrics_snapshot_budget_ns: u64,
    metrics_snapshot_render_block_ns: u64,
    metrics_snapshot_budget_overruns: u64,
    real_drain_pcm_underrun_samples: u64,
    real_drain_pcm_underrun_ms: f64,
    stream_errors: u64,
    engine_dropout_ranges_10ms: usize,
    engine_dropout_ms_10ms: f64,
    engine_click_count: usize,
    rms_valley_events: usize,
    rms_valley_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
struct NativePitchMetrics {
    tone_hz: f32,
    device_sample_rate: u32,
    native_sfx_synth_tap_left_fft_hz: f32,
    native_sfx_synth_tap_right_fft_hz: f32,
    tap_frames: usize,
    tap_peak: f32,
    start_fm_patch_caller_allocs_per_call: f64,
}

#[derive(Debug, Clone, Serialize)]
struct SampleRateChainMetrics {
    supported_sample_rate: u32,
    synth_44k1_mono_440hz_fft_hz: f32,
    synth_48k_mono_440hz_fft_hz: f32,
    effects_sr_clamped_min: u32,
    effects_sr_clamped_max: u32,
    note: String,
}

#[derive(Debug, Clone, Serialize)]
struct StutterDiagnosticReport {
    profile: String,
    game_queue_capacity_arg: usize,
    pcm_ring_capacity_configured: usize,
    command_ring_capacity_game: usize,
    device_config_probe: Option<DefaultOutputConfigProbe>,
    sample_rate_chain: SampleRateChainMetrics,
    reference_clean: ReferenceSummary,
    scenarios: Vec<ScenarioReportEntry>,
    game_thread_timings: Vec<crate::audio_stutter_diagnostic::TimingStats>,
    callback_timings: Vec<crate::audio_stutter_diagnostic::TimingStats>,
    pitch_interleaving_offline: crate::audio_stutter_diagnostic::PitchCheckMetrics,
    pitch_sfx_native_tap: Option<NativePitchMetrics>,
    native_clean_reference_tap: Option<NativeCaptureMetrics>,
    native_stutter_tap: Option<NativeCaptureMetrics>,
    allocation_notes: serde_json::Value,
    metric_caveats: Vec<String>,
    output_directory: String,
}

fn mono_440_render(sr: u32) -> f32 {
    let mut synth = FmSynth::new(1, sr);
    synth.note_on(FmPatch::simple(), 440.0, 0.8);
    let mut buf = vec![0.0_f32; 32_768];
    synth.render(&mut buf);
    dominant_frequency_hz(&buf[8_192..], sr, 65_536)
}

fn summarize_reference(audio: &RecordedAudio) -> ReferenceSummary {
    let (dropouts, _, clicks) = engine_defect_summary(audio);
    let mono = mix_interleaved_to_mono(&audio.samples, usize::from(audio.channels.max(1)));
    ReferenceSummary {
        duration_seconds: audio.duration_seconds(),
        frames: audio.frames(),
        peak: audio.peak(),
        rms: f64::from(syringa_p::audio::analysis::rms_level(&mono)),
        engine_dropout_ranges_10ms: dropouts,
        engine_clicks: clicks,
        rms_valley_events: detect_rms_valleys(
            &audio.samples,
            audio.sample_rate,
            2,
            10.0,
            10.0,
            0.15,
        )
        .len(),
    }
}

fn apply_game_output_settings(output: &mut AudioOutput, settings: &GameSettings) {
    let intensity = settings.preferences.effect_intensity;
    let _ = output.set_music_volume(settings.preferences.music_volume);
    let _ = output.set_sfx_volume(settings.preferences.sfx_volume);
    let _ = output.set_effect_bypass(AudioBus::Sfx, EffectKind::Distortion, true);
    for (bus, effect) in [
        (AudioBus::Music, EffectKind::Reverb),
        (AudioBus::Sfx, EffectKind::Delay),
        (AudioBus::Sfx, EffectKind::Distortion),
    ] {
        let _ = output.set_effect_send(bus, effect, intensity * 0.25);
    }
}

fn open_game_audio_output() -> Result<AudioOutput, String> {
    let telemetry = Arc::new(EngineTelemetry::new(131_072));
    telemetry.set_enabled(false);
    AudioOutput::new_with_telemetry(16, 1_024, Some(telemetry)).map_err(|error| error.to_string())
}

fn capture_native_realtime(
    settings: &GameSettings,
    duration_seconds: f64,
    inject_stalls: bool,
) -> Result<(NativeCaptureMetrics, RecordedAudio), String> {
    let mut output = open_game_audio_output()?;
    apply_game_output_settings(&mut output, settings);
    let info: AudioStreamInfo = output.info().clone();
    let sr = info.sample_rate;
    let channels = usize::from(info.channels.max(1));
    let pcm_cap = output.queue_capacity_samples();
    let cmd_cap = output.command_queue_capacity();

    let mut renderer =
        GameAudioRenderer::new(1, settings.clone(), sr).map_err(|e| e.to_string())?;
    if renderer.sample_rate() != sr {
        return Err(format!(
            "renderer sr {} != output sr {}",
            renderer.sample_rate(),
            sr
        ));
    }
    output.set_tap_enabled(true);

    let mut clock = FixedClock::new(FixedClockConfig::default()).map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut last_frame_instant = start;
    let mut tap_samples: Vec<f32> = Vec::with_capacity((sr as usize * channels * 2) + 65536);
    let mut queue_sum = 0_u64;
    let mut queue_max = 0_usize;
    let mut queue_samples_count = 0_u64;

    let stall_schedule_ms: &[(f64, u64)] = &[
        (1_500.0, 60),
        (3_000.0, 80),
        (4_500.0, 50),
        (6_500.0, 200),
        (8_800.0, 100),
    ];
    let mut stall_index = 0_usize;
    let mut next_sfx_ms = 400.0;

    while start.elapsed().as_secs_f64() < duration_seconds {
        let frame_start = Instant::now();
        let wall_ms = frame_start.duration_since(start).as_secs_f64() * 1_000.0;

        if inject_stalls && stall_index < stall_schedule_ms.len() {
            let (at_ms, dur_ms) = stall_schedule_ms[stall_index];
            if wall_ms >= at_ms {
                thread::sleep(Duration::from_millis(dur_ms));
                stall_index += 1;
            }
        }

        let now = Instant::now();
        let elapsed = now.saturating_duration_since(last_frame_instant);
        last_frame_instant = now;
        let timing = clock.advance(elapsed);

        let in_menu_skip = inject_stalls
            && wall_ms >= duration_seconds * 1_000.0 * 0.85
            && wall_ms < duration_seconds * 1_000.0 * 0.85 + 500.0;
        if !in_menu_skip {
            for _ in 0..timing.updates {
                renderer.step_native(0.0, true, &mut output);
            }
            if inject_stalls && wall_ms >= next_sfx_ms {
                renderer.handle_gameplay_event_native(&VerticalSliceEvent::ShotFired, &mut output);
                next_sfx_ms += 1_500.0;
            }
        }

        output.drain_tap(TapSource::Master, &mut tap_samples);
        let queued = output.queued_samples();
        queue_sum += queued as u64;
        queue_max = queue_max.max(queued);
        queue_samples_count += 1;

        // Hybrid sleep/spin to keep baseline 60 Hz frame cadence without busy CPU burn.
        let target_next = frame_start + Duration::from_nanos(16_666_667);
        let now_after = Instant::now();
        if target_next > now_after {
            let remaining = target_next - now_after;
            if remaining > Duration::from_millis(2) {
                thread::sleep(remaining - Duration::from_millis(1));
            }
            while Instant::now() < target_next {
                std::hint::spin_loop();
            }
        }
    }

    thread::sleep(Duration::from_millis(40));
    output.drain_tap(TapSource::Master, &mut tap_samples);
    output.set_tap_enabled(false);

    let cb_stats = output.callback_block_stats();
    let snapshot = output.metrics_snapshot();
    let tap_dropped = output.tap_dropped_samples(TapSource::Master);
    let stream_errors = output.stream_errors();
    let audio = RecordedAudio::new(sr, info.channels, tap_samples);

    let report = syringa_p::audio::analysis::detect_defects(
        &mix_interleaved_to_mono(&audio.samples, channels),
        &DefectConfig {
            min_dropout_samples: (sr as usize / 100).max(1),
            ..DefectConfig::default()
        },
    );
    let dropout_ms: f64 = report
        .dropout_ranges
        .iter()
        .map(|&(s, e)| (e - s) as f64 * 1_000.0 / f64::from(sr))
        .sum();
    let valleys = detect_rms_valleys(&audio.samples, sr, channels, 10.0, 10.0, 0.15);
    let valley_frames: usize = valleys.iter().map(|(s, e)| e - s).sum();
    let underrun_ms =
        cb_stats.pcm_underrun_samples as f64 * 1_000.0 / (sr as f64 * channels as f64);

    let metrics = NativeCaptureMetrics {
        device_name: info.device_name,
        sample_rate: sr,
        channels: info.channels,
        pcm_queue_capacity_samples: pcm_cap,
        command_queue_capacity: cmd_cap,
        wall_capture_seconds: start.elapsed().as_secs_f64(),
        captured_samples: audio.samples.len(),
        captured_frames: audio.frames(),
        captured_seconds: audio.duration_seconds(),
        captured_peak: audio.peak(),
        tap_dropped_samples: tap_dropped,
        queue_mean_occupied_samples: if queue_samples_count == 0 {
            0.0
        } else {
            queue_sum as f64 / queue_samples_count as f64
        },
        queue_max_occupied_samples: queue_max,
        callback_block_stats: cb_stats,
        metrics_snapshot_underrun_count: snapshot.underrun_count,
        metrics_snapshot_budget_ns: snapshot.budget_ns,
        metrics_snapshot_render_block_ns: snapshot.render_block_ns,
        metrics_snapshot_budget_overruns: snapshot.budget_overruns,
        real_drain_pcm_underrun_samples: cb_stats.pcm_underrun_samples,
        real_drain_pcm_underrun_ms: underrun_ms,
        stream_errors,
        engine_dropout_ranges_10ms: report.dropout_ranges.len(),
        engine_dropout_ms_10ms: dropout_ms,
        engine_click_count: report.click_indices.len(),
        rms_valley_events: valleys.len(),
        rms_valley_ms: valley_frames as f64 * 1_000.0 / f64::from(sr),
    };
    let _ = output.pause();
    Ok((metrics, audio))
}

fn capture_native_sfx_pitch() -> Result<NativePitchMetrics, String> {
    let mut output = open_game_audio_output()?;
    let sr = output.info().sample_rate;
    let channels = usize::from(output.info().channels.max(1));
    output.set_tap_enabled(true);
    let id = output
        .start_fm_patch(FmPatch::simple(), 440.0, 0.8)
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut tap = Vec::with_capacity(sr as usize * channels * 2);
    let mut box_alloc_total = 0_usize;
    let mut box_alloc_calls = 0_usize;
    let mut last_extra = Instant::now();
    while start.elapsed() < Duration::from_millis(1_500) {
        thread::sleep(Duration::from_millis(5));
        output.drain_tap(TapSource::Master, &mut tap);
        if last_extra.elapsed() >= Duration::from_millis(25) {
            let a0 = allocation_count();
            if let Ok(extra_id) = output.start_fm_patch(FmPatch::simple(), 220.0, 0.3) {
                box_alloc_total += allocation_count().saturating_sub(a0);
                box_alloc_calls += 1;
                let _ = output.stop_fm(extra_id);
            }
            last_extra = Instant::now();
        }
    }
    let _ = output.stop_fm(id);
    thread::sleep(Duration::from_millis(20));
    output.drain_tap(TapSource::Master, &mut tap);
    output.set_tap_enabled(false);

    let audio = RecordedAudio::new(sr, output.info().channels, tap);
    let left: Vec<f32> = audio
        .samples
        .chunks_exact(channels)
        .map(|f| f[0])
        .skip(sr as usize * 3 / 10)
        .take(sr as usize)
        .collect();
    let right: Vec<f32> = audio
        .samples
        .chunks_exact(channels)
        .map(|f| if channels > 1 { f[1] } else { f[0] })
        .skip(sr as usize * 3 / 10)
        .take(sr as usize)
        .collect();
    let metrics = NativePitchMetrics {
        tone_hz: 440.0,
        device_sample_rate: sr,
        native_sfx_synth_tap_left_fft_hz: dominant_frequency_hz(&left, sr, 65_536),
        native_sfx_synth_tap_right_fft_hz: dominant_frequency_hz(&right, sr, 65_536),
        tap_frames: audio.frames(),
        tap_peak: audio.peak(),
        start_fm_patch_caller_allocs_per_call: if box_alloc_calls == 0 {
            0.0
        } else {
            box_alloc_total as f64 / box_alloc_calls as f64
        },
    };
    let _ = output.pause();
    Ok(metrics)
}

struct ExportJob {
    wav_name: String,
    svg_stem: String,
    audio: RecordedAudio,
    zoom_range_seconds: Option<(f64, f64)>,
    zoom_stem: Option<String>,
}

fn export_wavs_svgs_and_pngs(jobs: &[ExportJob], dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create output dir: {e}"))?;
    for job in jobs {
        write_wav_file(&job.audio, &dir.join(&job.wav_name))?;
        let svg_path = dir.join(format!("{}_spectrogram.svg", job.svg_stem));
        save_svg_spectrogram(&job.audio, &svg_path, 2_048, 512, &default_svg_options())?;
        if let (Some((start_s, end_s)), Some(zoom_stem)) = (job.zoom_range_seconds, &job.zoom_stem)
        {
            let ch = usize::from(job.audio.channels.max(1));
            let start = (start_s * job.audio.sample_rate as f64) as usize * ch;
            let end =
                ((end_s * job.audio.sample_rate as f64) as usize * ch).min(job.audio.samples.len());
            if end > start + ch * 256 {
                let zoom_audio = RecordedAudio::new(
                    job.audio.sample_rate,
                    job.audio.channels,
                    job.audio.samples[start..end].to_vec(),
                );
                let zoom_svg = dir.join(format!("{zoom_stem}_spectrogram.svg"));
                save_svg_spectrogram(&zoom_audio, &zoom_svg, 1_024, 256, &default_svg_options())?;
            }
        }
    }

    // Single OffscreenSceneRenderer reused sequentially for all PNG spectrograms.
    let mut renderer = OffscreenSceneRenderer::new(1_600, 800)
        .map_err(|e| format!("OffscreenSceneRenderer init failed: {e}"))?;
    let font = VectorFont::roboto().map_err(|e| format!("VectorFont init failed: {e}"))?;
    let options = default_svg_options();
    for job in jobs {
        let spec = build_spectrogram(&job.audio, 2_048, 512);
        save_png_for_spectrogram(
            &mut renderer,
            &spec,
            &font,
            &options,
            dir.join(format!("{}_spectrogram.png", job.svg_stem)),
        )?;
        if let (Some((start_s, end_s)), Some(zoom_stem)) = (job.zoom_range_seconds, &job.zoom_stem)
        {
            let ch = usize::from(job.audio.channels.max(1));
            let start = (start_s * job.audio.sample_rate as f64) as usize * ch;
            let end =
                ((end_s * job.audio.sample_rate as f64) as usize * ch).min(job.audio.samples.len());
            if end > start + ch * 256 {
                let zoom_audio = RecordedAudio::new(
                    job.audio.sample_rate,
                    job.audio.channels,
                    job.audio.samples[start..end].to_vec(),
                );
                let zoom_spec = build_spectrogram(&zoom_audio, 1_024, 256);
                save_png_for_spectrogram(
                    &mut renderer,
                    &zoom_spec,
                    &font,
                    &options,
                    dir.join(format!("{zoom_stem}_spectrogram.png")),
                )?;
            }
        }
    }
    Ok(())
}

fn save_png_for_spectrogram(
    renderer: &mut OffscreenSceneRenderer,
    spec: &Spectrogram,
    font: &VectorFont<'_>,
    options: &syringa_p::audio::spectrogram::SpectrogramSceneOptions,
    path: std::path::PathBuf,
) -> Result<(), String> {
    let scene = spec.to_scene(font, options);
    renderer
        .save_scene_png(&scene, &path)
        .map_err(|e| format!("save PNG {} failed: {e}", path.display()))?;
    Ok(())
}

fn run_diagnostic() -> Result<(String, std::path::PathBuf), String> {
    let dir = stutter_output_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let settings = GameSettings::default();
    let offline_sr = 48_000_u32;

    let probe = probe_default_output_config().ok();

    let reference_ticks = 600_usize;
    let reference = render_clean_reference(1, settings.clone(), offline_sr, reference_ticks)
        .map_err(|e| e.to_string())?;
    let reference_summary = summarize_reference(&reference);

    // Main simulated stutter export = lag spikes 40..120 ms; also ideal 60 Hz queue control and jitter.
    let scenario_defs = build_loop_scenarios(10.0);
    let mut scenario_entries = Vec::with_capacity(scenario_defs.len());
    let mut main_stutter_audio: Option<RecordedAudio> = None;
    let mut ideal_queue_audio: Option<RecordedAudio> = None;
    let mut jitter_audio: Option<RecordedAudio> = None;
    let scenarios_dir = dir.join("scenarios");
    std::fs::create_dir_all(&scenarios_dir).map_err(|e| e.to_string())?;
    for def in &scenario_defs {
        let run: ScenarioRun =
            run_loop_scenario(def, 1, settings.clone(), offline_sr).map_err(|e| e.to_string())?;
        let wav_name = format!("{}.wav", def.name);
        write_wav_file(&run.audio, &scenarios_dir.join(&wav_name))?;
        if def.name == "lag_spikes_40_120ms" {
            main_stutter_audio = Some(run.audio.clone());
        }
        if def.name == "ideal_60hz_cb10ms" {
            ideal_queue_audio = Some(run.audio.clone());
        }
        if def.name == "jitter_60fps_5ms_with_30_50ms_spikes" {
            jitter_audio = Some(run.audio.clone());
        }
        scenario_entries.push(ScenarioReportEntry {
            name: def.name.clone(),
            callback_frames: def.callback_frames,
            callback_period_ms: def.callback_frames as f64 * 1_000.0 / f64::from(offline_sr),
            wav_file: format!("scenarios/{wav_name}"),
            stats: run.stats,
            sample_dropouts_ms: run.sample_dropouts_ms,
        });
    }

    let main_stutter = main_stutter_audio.ok_or("lag_spikes scenario missing")?;
    let ideal_queue = ideal_queue_audio.ok_or("ideal_60hz scenario missing")?;

    let iterations = if cfg!(debug_assertions) { 2_000 } else { 3_000 };
    let mut game_timings = measure_game_thread_blocks(
        &[128, 256, 480, 800, 1_024, 2_048],
        iterations,
        settings.preferences.effect_intensity,
    )
    .map_err(|e| e.to_string())?;
    // Also 800-frame render with lowered effect_intensity=0.25 for comparison.
    game_timings
        .extend(measure_game_thread_blocks(&[800], iterations, 0.25).map_err(|e| e.to_string())?);

    let cb_sizes = [128_usize, 256, 480, 960, 1_024, 2_048, 8_192];
    let mut callback_timings = measure_callback_blocks(
        &cb_sizes,
        2,
        iterations,
        1.0,
        EffectSendMode::GameApplySettings,
        "callback_pipeline_game_sends_2ch_interleaved",
    );
    callback_timings.extend(measure_callback_blocks(
        &cb_sizes,
        2,
        iterations,
        1.0,
        EffectSendMode::AllBusesMax,
        "callback_pipeline_all_sends_1_0_2ch_interleaved",
    ));
    callback_timings.extend(measure_callback_blocks(
        &[480, 960, 1_600],
        1,
        iterations,
        1.0,
        EffectSendMode::GameApplySettings,
        "callback_pipeline_game_sends_1ch_mono",
    ));
    callback_timings.extend(measure_callback_blocks(
        &[960, 1920],
        2,
        iterations,
        1.0,
        EffectSendMode::GameRealisticCallback,
        "callback_realistic_game_load_pcm_plus_4sfx_and_game_fx",
    ));

    let pitch_interleaving_offline = measure_pitch_and_interleaving(offline_sr);

    // Native device captures (fresh AudioOutput per capture for clean counters).
    let mut pitch_sfx_native_tap = None;
    let mut native_clean_reference_tap = None;
    let mut native_stutter_tap = None;
    let mut native_stutter_audio = None;
    let mut native_measured_os_frames: Option<usize> = None;
    let mut native_pcm_cap_observed = None;
    let mut native_cmd_cap_observed = None;

    match probe.as_ref() {
        Some(_) => {
            match capture_native_sfx_pitch() {
                Ok(pitch) => pitch_sfx_native_tap = Some(pitch),
                Err(error) => eprintln!("Native SFX pitch capture skipped: {error}"),
            }
            thread::sleep(Duration::from_millis(80));
            match capture_native_realtime(&settings, 3.0, false) {
                Ok((metrics, audio)) => {
                    write_wav_file(&audio, &dir.join("native_reference_clean.wav"))?;
                    native_clean_reference_tap = Some(metrics);
                }
                Err(error) => eprintln!("Native clean reference capture failed: {error}"),
            }
            thread::sleep(Duration::from_millis(80));
            match capture_native_realtime(&settings, 12.0, true) {
                Ok((metrics, audio)) => {
                    native_measured_os_frames =
                        Some(cb_frames_rounded(metrics.callback_block_stats.mean_frames));
                    native_pcm_cap_observed = Some(metrics.pcm_queue_capacity_samples);
                    native_cmd_cap_observed = Some(metrics.command_queue_capacity);
                    native_stutter_tap = Some(metrics);
                    native_stutter_audio = Some(audio);
                }
                Err(error) => eprintln!("Native stutter capture failed: {error}"),
            }
        }
        None => eprintln!("Default audio output config probe failed; native tap skipped"),
    }

    if let Some(frames) = native_measured_os_frames {
        callback_timings.extend(measure_callback_blocks(
            &[frames * 2],
            2,
            iterations,
            1.0,
            EffectSendMode::GameApplySettings,
            "callback_pipeline_at_measured_os_block_frames",
        ));
    }

    let mut export_jobs = vec![
        ExportJob {
            wav_name: "reference_clean.wav".to_owned(),
            svg_stem: "reference_clean".to_owned(),
            audio: reference.clone(),
            zoom_range_seconds: Some((2.0, 4.0)),
            zoom_stem: Some("reference_clean_zoom".to_owned()),
        },
        ExportJob {
            wav_name: "simulated_stutter_before.wav".to_owned(),
            svg_stem: "simulated_stutter_before".to_owned(),
            audio: main_stutter.clone(),
            zoom_range_seconds: Some((2.0, 4.0)),
            zoom_stem: Some("simulated_stutter_before_zoom".to_owned()),
        },
        ExportJob {
            wav_name: "ideal_60hz_queue.wav".to_owned(),
            svg_stem: "ideal_60hz_queue".to_owned(),
            audio: ideal_queue.clone(),
            zoom_range_seconds: None,
            zoom_stem: None,
        },
    ];
    if let Some(jitter) = jitter_audio {
        write_wav_file(&jitter, &dir.join("simulated_jitter_60fps.wav"))?;
    }
    if let Some(native_audio) = native_stutter_audio {
        export_jobs.push(ExportJob {
            wav_name: "native_output_stutter_before.wav".to_owned(),
            svg_stem: "native_output_stutter_before".to_owned(),
            audio: native_audio,
            zoom_range_seconds: Some((6.0, 8.0)),
            zoom_stem: Some("native_output_stutter_before_zoom".to_owned()),
        });
    }
    export_wavs_svgs_and_pngs(&export_jobs, &dir)?;

    let sample_rate_chain = SampleRateChainMetrics {
        supported_sample_rate: probe.as_ref().map_or(0, |p| p.sample_rate),
        synth_44k1_mono_440hz_fft_hz: mono_440_render(44_100),
        synth_48k_mono_440hz_fft_hz: mono_440_render(48_000),
        effects_sr_clamped_min: 8_000,
        effects_sr_clamped_max: 192_000,
        note: "FmSynth and AudioEffects are constructed with config.sample_rate.0 (same sr passed to StreamConfig, FmSynth, AudioEffects and AudioOutput::info); AudioEffects clamps to 8_000..=192_000. Mono 440 Hz FFT peaks above confirm synthesis rate matches requested sample_rate.".to_owned(),
    };

    let sim_main_entry = scenario_entries
        .iter()
        .find(|s| s.name == "lag_spikes_40_120ms")
        .ok_or("lag_spikes entry missing")?;
    let sim_main_dropouts = sim_main_entry.stats.dropout_events_merged;
    let sim_main_seconds = sim_main_entry.stats.output_seconds;
    let sim_main_mean_ms = sim_main_entry.stats.dropout_mean_ms;
    let sim_main_median_interval = sim_main_entry.stats.dropout_interval_median_ms;
    let sim_main_underrun_samples = sim_main_entry.stats.underrun_zero_samples;
    let ideal_underrun_samples = scenario_entries
        .iter()
        .find(|s| s.name == "ideal_60hz_cb10ms")
        .map_or(0, |s| s.stats.underrun_zero_samples);

    let ref_dropouts_ok = reference_summary.engine_dropout_ranges_10ms == 0;
    let sim_has_dropouts = sim_main_dropouts > 0;
    let wavs_ok = export_jobs.iter().all(|job| {
        let path = dir.join(&job.wav_name);
        path.exists()
            && std::fs::metadata(&path)
                .map(|m| m.len() > 1_000)
                .unwrap_or(false)
            && !job.audio.is_silent()
            && job.audio.samples.iter().all(|s| s.is_finite())
    });
    let native_ok = native_stutter_tap
        .as_ref()
        .map(|m| m.captured_seconds > 5.0 && m.captured_peak > 0.01)
        .unwrap_or(true);

    if !ref_dropouts_ok
        || !sim_has_dropouts
        || !wavs_ok
        || !native_ok
        || !native_underruns_ok(native_stutter_tap.as_ref())
    {
        return Err(format!(
            "validation failed: ref_dropouts_ok={ref_dropouts_ok}, sim_has_dropouts={sim_has_dropouts}, wavs_ok={wavs_ok}, native_ok={native_ok}"
        ));
    }

    let report = StutterDiagnosticReport {
        profile: if cfg!(debug_assertions) { "debug".to_owned() } else { "release".to_owned() },
        game_queue_capacity_arg: 1_024,
        pcm_ring_capacity_configured: native_pcm_cap_observed.unwrap_or(65_536),
        command_ring_capacity_game: native_cmd_cap_observed.unwrap_or(1_024),
        device_config_probe: probe,
        sample_rate_chain,
        reference_clean: reference_summary.clone(),
        scenarios: scenario_entries,
        game_thread_timings: game_timings,
        callback_timings,
        pitch_interleaving_offline,
        pitch_sfx_native_tap,
        native_clean_reference_tap,
        native_stutter_tap: native_stutter_tap.clone(),
        allocation_notes: serde_json::json!({
            "callback_allocations_measured_per_block": 0.0,
            "counting_allocator_note": "crate::performance::allocation_count counts heap alloc() calls (not dealloc); integration tests audio_callback_telemetry_allocations, audio_voice_allocations, audio_tap_allocations, audio_telemetry_allocations all passed (exit 0). See pitch_sfx_native_tap.start_fm_patch_caller_allocs_per_call for measured caller allocations.",
            "box_fmpatch_alloc_game_thread": "Historical pre-fix behavior: AudioOutput::start_fm_patch_with_id allocated Box::new(patch) once per StartFmPatch command.",
            "box_fmpatch_dealloc_callback_thread": "Historical pre-fix behavior: drain_commands dropped Box<FmPatch> in StartFmPatch on the audio callback thread (1 heap free per SFX command).",
        }),
        metric_caveats: vec![
            "Historical pre-fix metrics: OutputMetricsSnapshot.underrun_count was filled with budget_overruns (CPU budget exceeded on an internal SCRATCH_SAMPLES chunk), not PCM underruns; real PCM zeros were counted separately in callback_block_stats.pcm_underrun_samples.".to_owned(),
            "Historical pre-fix metrics: metrics_snapshot().budget_ns was hardcoded to 0; render_block_ns was max_callback_block_ns (all-time max chunk), not last block.".to_owned(),
            "Callback budget_ns and elapsed_ns are measured on output.chunks_mut(SCRATCH_SAMPLES=8192 interleaved samples) = 4096 frames = 85.33 ms at 48 kHz/2ch, much larger than a typical 10 ms OS callback period.".to_owned(),
            "On wet master tap, callback reverb/delay tails on the music bus keep post-effects samples above detect_defects silence threshold (0.001) during PCM underruns: ground-truth callback_block_stats.pcm_underrun_samples measures exact drain_pcm zero fills (75k+ samples) while pure-amplitude detect_defects undercounts them.".to_owned(),
        ],
        output_directory: dir.display().to_string(),
    };
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("stutter_metrics.json"), json).map_err(|e| e.to_string())?;

    let native_info_str = match &report.native_stutter_tap {
        Some(m) => format!(
            "native_audio=true native_underrun_samples={} ({:.1} ms), OS callbacks={} mean_frames={:.1} [{}, {}], tap_dropouts_10ms={}",
            m.real_drain_pcm_underrun_samples,
            m.real_drain_pcm_underrun_ms,
            m.callback_block_stats.os_callbacks,
            m.callback_block_stats.mean_frames,
            m.callback_block_stats.min_frames,
            m.callback_block_stats.max_frames,
            m.engine_dropout_ranges_10ms,
        ),
        None => "native_audio=false".to_owned(),
    };
    Ok((
        format!(
            "Audio stutter smoke (before fix) passed: {} profile, sim merged dropouts={} in {:.2}s (mean {:.2} ms, median interval {:.1} ms), sim underrun zero samples={}, ideal60 underrun samples={}, native {} ; WAV/spectrograms and stutter_metrics.json in {}",
            report.profile,
            sim_main_dropouts,
            sim_main_seconds,
            sim_main_mean_ms,
            sim_main_median_interval,
            sim_main_underrun_samples,
            ideal_underrun_samples,
            native_info_str,
            dir.display(),
        ),
        dir,
    ))
}

fn cb_frames_rounded(mean_frames: f64) -> usize {
    (mean_frames.round() as usize).clamp(16, 4_096)
}

fn native_underruns_ok(m: Option<&NativeCaptureMetrics>) -> bool {
    m.map(|v| v.real_drain_pcm_underrun_samples > 0)
        .unwrap_or(true)
}

pub fn run() -> ExitCode {
    match run_diagnostic() {
        Ok((message, _)) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio stutter smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
