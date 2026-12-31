use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use syringa_p::audio::{
    AudioOutput, EngineTelemetry, FmPatch, FmPreset, Note, OfflineAudioRenderer, RecordedAudio,
    Score, Sequencer, SignalSource, TapSource, Track, WavFormat,
};

fn max_silent_run_frames(samples: &[f32], channels: usize) -> usize {
    let mut longest = 0_usize;
    let mut run = 0_usize;
    for frame in samples.chunks_exact(channels.max(1)) {
        if frame.iter().all(|s| s.abs() < 0.0005) {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

fn play_load_window(output: &mut AudioOutput, duration: Duration) -> Result<(), String> {
    let start = Instant::now();
    let mut step = 0_u32;
    while start.elapsed() < duration {
        let preset = [
            FmPreset::Bass,
            FmPreset::Bell,
            FmPreset::Lead,
            FmPreset::Brass,
        ][step as usize % 4];
        let note = output
            .start_fm(preset, 110.0 * 2.0_f32.powf((step % 5) as f32 / 12.0), 0.7)
            .map_err(|error| error.to_string())?;
        let sfx = output
            .start_fm_patch(FmPatch::pluck(), 440.0 + (step % 8) as f32 * 55.0, 0.6)
            .map_err(|error| error.to_string())?;
        thread::sleep(Duration::from_millis(90));
        output.stop_fm(note).map_err(|error| error.to_string())?;
        output.stop_fm(sfx).map_err(|error| error.to_string())?;
        thread::sleep(Duration::from_millis(25));
        step += 1;
    }
    Ok(())
}

fn verify_engine_telemetry_live() -> Result<String, String> {
    let tel = Arc::new(EngineTelemetry::new(65_536));
    let mut output = AudioOutput::new_with_telemetry(16, 512, Some(tel.clone()))
        .map_err(|error| error.to_string())?;
    output.set_telemetry_enabled(true);
    let music = output
        .start_fm(FmPreset::Brass, 220.0, 0.8)
        .map_err(|e| e.to_string())?;
    let sfx = output
        .start_fm_patch(FmPatch::bell(), 660.0, 0.7)
        .map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut master = Vec::new();
    let mut music_bus = Vec::new();
    let mut sfx_bus = Vec::new();
    while start.elapsed() < Duration::from_millis(400) {
        thread::sleep(Duration::from_millis(10));
        tel.taps.drain(SignalSource::Master, &mut master);
        tel.taps.drain(SignalSource::MusicBus, &mut music_bus);
        tel.taps.drain(SignalSource::SfxBus, &mut sfx_bus);
    }
    output.stop_fm(music).map_err(|e| e.to_string())?;
    output.stop_fm(sfx).map_err(|e| e.to_string())?;
    for (label, data) in [
        ("master", &master),
        ("music", &music_bus),
        ("sfx", &sfx_bus),
    ] {
        if data.len() < 4_000 || !data.iter().any(|v| v.abs() > 0.001) {
            return Err(format!(
                "engine telemetry {label} tap silent or short: {} samples",
                data.len()
            ));
        }
    }
    let metrics = tel.metrics.read();
    if metrics.budget_ns == 0 || metrics.render_block_ns == 0 {
        return Err("telemetry output metrics not populated".to_owned());
    }
    let overruns_before = metrics.budget_overruns;
    let errors_before = metrics.stream_errors;

    // Disable collector while sound continues, then re-enable: audio must keep running cleanly.
    output.set_telemetry_enabled(false);
    let continue_note = output
        .start_fm(FmPreset::Lead, 330.0, 0.6)
        .map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(200));
    output.stop_fm(continue_note).map_err(|e| e.to_string())?;
    let mut disabled_samples = Vec::new();
    tel.taps.drain(SignalSource::Master, &mut disabled_samples);
    if !disabled_samples.is_empty() {
        return Err(format!(
            "disabled telemetry still pushed {} samples",
            disabled_samples.len()
        ));
    }

    Ok(format!(
        "engine_telemetry_live [master={} music={} sfx={}] budget_ns={} max/render_ns={} overruns_before={overruns_before} errors_before={errors_before}",
        master.len(),
        music_bus.len(),
        sfx_bus.len(),
        metrics.budget_ns,
        metrics.render_block_ns
    ))
}

fn verify_live() -> Result<String, String> {
    let telemetry_summary = verify_engine_telemetry_live()?;
    let mut output = AudioOutput::new(16, 512).map_err(|error| error.to_string())?;
    let info = output.info().clone();

    let offline_scores = Score {
        tempo_bpm: 140.0,
        ticks_per_beat: 24,
        loop_ticks: 96,
        tracks: vec![Track::from_notes(
            0,
            FmPreset::Bass,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 40,
                    frequency: 110.0,
                    velocity: 0.7,
                },
                Note {
                    start_tick: 48,
                    duration_ticks: 40,
                    frequency: 164.8,
                    velocity: 0.7,
                },
            ],
        )],
    };
    let mut sequencer =
        Sequencer::new(offline_scores, 8, info.sample_rate).map_err(|e| e.to_string())?;
    let mut offline_renderer = OfflineAudioRenderer::new(info.sample_rate, 512);
    let offline_audio =
        offline_renderer.render_sequencer(&mut sequencer, info.sample_rate as usize);
    if offline_audio.is_silent() {
        return Err("offline stereo render is silent".to_owned());
    }
    let offline_wav_path = offline_audio
        .write_to_diagnostics("offline_sequencer_float32.wav", WavFormat::Float32)
        .map_err(|e| e.to_string())?;
    let offline_back = RecordedAudio::read_wav(&offline_wav_path)
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    if offline_back != offline_audio {
        return Err("offline float32 WAV did not round-trip".to_owned());
    }

    let music_note = output
        .start_fm(FmPreset::Bass, 110.0, 0.85)
        .map_err(|e| e.to_string())?;
    let lead_note = output
        .start_fm(FmPreset::Lead, 440.0, 0.7)
        .map_err(|e| e.to_string())?;
    let master_rec = output.record_tap_for(TapSource::Master, Duration::from_millis(400));
    let music_rec = output.record_tap_for(TapSource::MusicBus, Duration::from_millis(250));
    output.stop_fm(music_note).map_err(|e| e.to_string())?;
    output.stop_fm(lead_note).map_err(|e| e.to_string())?;
    let sfx_note = output
        .start_fm_patch(FmPatch::electric_piano(), 660.0, 0.8)
        .map_err(|e| e.to_string())?;
    let sfx_rec = output.record_tap_for(TapSource::SfxBus, Duration::from_millis(300));
    output.stop_fm(sfx_note).map_err(|e| e.to_string())?;

    let mut captured = Vec::new();
    for (name, rec) in [
        ("master", &master_rec),
        ("music", &music_rec),
        ("sfx", &sfx_rec),
    ] {
        if rec.is_silent() || rec.channels == 0 {
            return Err(format!("live {name} tap recording is silent or empty"));
        }
        let path = rec
            .write_to_diagnostics(&format!("live_{name}_pcm16.wav"), WavFormat::Pcm16)
            .map_err(|e| e.to_string())?;
        let decoded = RecordedAudio::read_wav(&path)
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        if decoded.frames() != rec.frames() {
            return Err(format!("live {name} WAV frame count changed on disk"));
        }
        let silent_run = max_silent_run_frames(&rec.samples, usize::from(rec.channels));
        let max_gap_frames = (info.sample_rate as f32 * 0.05) as usize;
        if silent_run > max_gap_frames {
            return Err(format!(
                "live {name} recording has dropout of {silent_run} frames"
            ));
        }
        captured.push(format!("{name}={} frames", rec.frames()));
    }

    let _ = output.record_tap_for(TapSource::Master, Duration::from_millis(150));
    thread::sleep(Duration::from_millis(100));

    output.set_tap_enabled(false);
    let overruns_off_start = output.callback_budget_overruns();
    let errors_off_start = output.stream_errors();
    play_load_window(&mut output, Duration::from_millis(900))?;
    let overruns_off = output.callback_budget_overruns() - overruns_off_start;
    let errors_off = output.stream_errors() - errors_off_start;

    output.set_tap_enabled(true);
    let overruns_on_start = output.callback_budget_overruns();
    let errors_on_start = output.stream_errors();
    let dropped_start = output.tap_dropped_samples(TapSource::Master);
    let mut tapped_samples = Vec::new();
    let start = Instant::now();
    let mut cursor = start;
    let mut tick = 0_u32;
    while start.elapsed() < Duration::from_millis(900) {
        if cursor.elapsed() >= Duration::from_millis(90) {
            cursor = Instant::now();
            let note = output
                .start_fm(FmPreset::Lead, 330.0 + (tick % 4) as f32 * 40.0, 0.65)
                .map_err(|e| e.to_string())?;
            output.stop_fm(note).map_err(|e| e.to_string())?;
            tick += 1;
        }
        thread::sleep(Duration::from_millis(10));
        output.drain_tap(TapSource::Master, &mut tapped_samples);
    }
    output.drain_tap(TapSource::Master, &mut tapped_samples);
    output.set_tap_enabled(false);
    let overruns_on = output.callback_budget_overruns() - overruns_on_start;
    let errors_on = output.stream_errors() - errors_on_start;
    let dropped_on = output.tap_dropped_samples(TapSource::Master) - dropped_start;

    if errors_off > 0 || errors_on > 0 {
        return Err(format!("stream errors off={errors_off} on={errors_on}"));
    }
    if overruns_on > overruns_off.saturating_add(1) {
        return Err(format!(
            "tap introduced callback budget overruns: off={overruns_off}, on={overruns_on}"
        ));
    }
    if dropped_on > 0 {
        return Err(format!("tap dropped {dropped_on} samples while drained"));
    }

    Ok(format!(
        "Audio tap smoke passed on '{}' @ {} Hz, {} ch: offline stereo WAV {:?}, live taps [{}], tap off overruns={overruns_off}, tap on overruns={overruns_on}, stream_errors={errors_on}, dropped={dropped_on}, tap_samples={} | {}",
        info.device_name,
        info.sample_rate,
        info.channels,
        offline_wav_path,
        captured.join(", "),
        tapped_samples.len(),
        telemetry_summary
    ))
}

fn main() {
    match verify_live() {
        Ok(message) => println!("{message}"),
        Err(error) => {
            eprintln!("Audio tap smoke failed: {error}");
            std::process::exit(1);
        }
    }
}
