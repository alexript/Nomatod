use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use syringa_p::audio::{AudioOutput, FmPatch, FmPreset, FmSynth};

fn offline_check() -> Result<(), String> {
    let mut synth = FmSynth::new(6, 48_000);
    let bass = synth.note_on(FmPatch::bass(), 110.0, 0.7);
    let bell = synth.note_on(FmPatch::bell(), 440.0, 0.6);
    let lead = synth.note_on(FmPatch::lead(), 660.0, 0.5);
    let mut reference = synth.clone();
    let mut output = vec![0.0; 48_000];
    let mut expected = vec![0.0; 48_000];
    for chunk in output.chunks_mut(997) {
        synth.render(chunk);
    }
    reference.render(&mut expected);
    let mismatch = output
        .iter()
        .zip(expected)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0_f32, f32::max);
    if mismatch > 0.0001 {
        return Err(format!("FM chunking changed samples by {mismatch}"));
    }
    if !output.iter().any(|sample| sample.abs() > 0.0)
        || !output
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    {
        return Err("FM output is silent, non-finite, or clipped".to_owned());
    }
    synth.note_off(bass);
    synth.note_off(bell);
    synth.note_off(lead);
    let mut release = vec![0.0; 20_000];
    synth.render(&mut release);
    if synth.active_voices() != 0 {
        return Err("FM notes did not release".to_owned());
    }
    Ok(())
}

fn device_check() -> Result<(), String> {
    let mut output = AudioOutput::new(8, 64).map_err(|error| error.to_string())?;
    let bass = output
        .start_fm(FmPreset::Bass, 110.0, 0.7)
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(200));
    let bell = output
        .start_fm(FmPreset::Bell, 440.0, 0.6)
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(200));
    let lead = output
        .start_fm(FmPreset::Lead, 660.0, 0.5)
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(250));
    output.pause().map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(50));
    output.resume().map_err(|error| error.to_string())?;
    output.stop_fm(bass).map_err(|error| error.to_string())?;
    output.stop_fm(bell).map_err(|error| error.to_string())?;
    output.stop_fm(lead).map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(200));
    if output.stream_errors() != 0 {
        return Err(format!(
            "FM stream reported {} errors",
            output.stream_errors()
        ));
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match offline_check().and_then(|_| device_check()) {
        Ok(()) => {
            println!("FM smoke passed: bass/bell/lead, polyphony, release, real-time output");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("FM smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
