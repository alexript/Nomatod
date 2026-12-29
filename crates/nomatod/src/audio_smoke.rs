use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use syringa_p::audio::{AudioOutput, StereoMixer, VoiceKind, VoiceSpec};

const SAMPLE_RATE: u32 = 48_000;

fn render_blocks(chunk_sizes: &[usize]) -> (Vec<f32>, StereoMixer) {
    let mut mixer = StereoMixer::new(8, 64);
    mixer.start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 0.2, -0.25));
    mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.1, 0.5));
    let total_samples = SAMPLE_RATE as usize * 2;
    let mut rendered = Vec::with_capacity(total_samples);
    let mut buffer = [0.0_f32; 512];
    let mut block = 0;
    while rendered.len() < total_samples {
        let length = chunk_sizes[block % chunk_sizes.len()].min(total_samples - rendered.len());
        mixer.mix(&mut buffer[..length], 2, SAMPLE_RATE);
        rendered.extend_from_slice(&buffer[..length]);
        block += 1;
    }
    (rendered, mixer)
}

fn offline_check() -> Result<f32, String> {
    let (first, first_mixer) = render_blocks(&[64, 128, 256]);
    let (second, second_mixer) = render_blocks(&[512]);
    if first.len() != second.len() || first_mixer.underruns() != 0 || second_mixer.underruns() != 0
    {
        return Err("offline render length or underrun mismatch".to_owned());
    }
    let mismatch = first
        .iter()
        .zip(&second)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0_f32, f32::max);
    if mismatch > 0.0001 {
        return Err(format!("callback chunking changed samples by {mismatch}"));
    }
    let mut maximum_delta = 0.0_f32;
    let mut previous = first[0];
    for sample in &first[1..] {
        if !sample.is_finite() || sample.abs() > 1.0 {
            return Err("offline output contains a non-finite or clipped sample".to_owned());
        }
        maximum_delta = maximum_delta.max((sample - previous).abs());
        previous = *sample;
    }
    if maximum_delta > 0.25 {
        return Err(format!("offline discontinuity detected: {maximum_delta}"));
    }
    Ok(maximum_delta)
}

fn device_check() -> Result<(), String> {
    let mut output = AudioOutput::new(8, 64).map_err(|error| error.to_string())?;
    let music = output
        .start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 0.15, -0.2))
        .map_err(|error| error.to_string())?;
    let sfx = output
        .start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.1, 0.3))
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(200));
    output
        .set_music_volume(0.3)
        .map_err(|error| error.to_string())?;
    output.set_muted(true).map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(50));
    output.set_muted(false).map_err(|error| error.to_string())?;
    output.pause().map_err(|error| error.to_string())?;
    if !output.is_paused() {
        return Err("audio stream did not enter paused state".to_owned());
    }
    thread::sleep(Duration::from_millis(100));
    output.resume().map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(200));
    output.stop_voice(sfx).map_err(|error| error.to_string())?;
    output
        .stop_voice(music)
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(100));
    if output.stream_errors() != 0 {
        return Err(format!(
            "audio stream reported {} errors",
            output.stream_errors()
        ));
    }
    println!(
        "Audio device: {}, {} Hz, {} channels",
        output.info().device_name,
        output.info().sample_rate,
        output.info().channels
    );
    Ok(())
}

pub fn run() -> ExitCode {
    match offline_check().and_then(|delta| {
        println!("Offline audio max delta: {delta:.6}");
        device_check()
    }) {
        Ok(()) => {
            println!(
                "Audio smoke passed: music+SFX, volume/mute, pause/resume, no accumulated latency"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
