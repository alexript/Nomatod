use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use nomatod::audio_sfx::{GameSound, SfxDirector, SfxStats};
use syringa_p::audio::{AudioOutput, FmSynth};

const SAMPLE_RATE: u32 = 48_000;
const MAX_VOICES: usize = 4;

fn render_tick(
    synth: &mut FmSynth,
    output: &mut Vec<f32>,
    chunk_sizes: &[usize],
    block: &mut usize,
) {
    let mut remaining = 128;
    let mut buffer = [0.0_f32; 128];
    while remaining > 0 {
        let length = chunk_sizes[*block % chunk_sizes.len()].min(remaining);
        synth.render(&mut buffer[..length]);
        output.extend_from_slice(&buffer[..length]);
        remaining -= length;
        *block += 1;
    }
}

fn render_catalog(chunk_sizes: &[usize]) -> (Vec<f32>, SfxStats, usize) {
    let mut synth = FmSynth::new(MAX_VOICES, SAMPLE_RATE);
    let mut director = SfxDirector::new(MAX_VOICES, 91);
    let mut output = Vec::new();
    let mut block = 0;
    let mut maximum_voices = 0;
    for sound in GameSound::ALL {
        director.trigger_with_synth(sound, &mut synth);
        for _ in 0..sound.definition().duration_ticks + 2 {
            director.tick_with_synth(&mut synth);
            maximum_voices = maximum_voices.max(director.active_voices());
            render_tick(&mut synth, &mut output, chunk_sizes, &mut block);
        }
    }
    for tick in 0..240 {
        director.trigger_with_synth(GameSound::ALL[tick % GameSound::ALL.len()], &mut synth);
        director.tick_with_synth(&mut synth);
        maximum_voices = maximum_voices.max(director.active_voices());
        render_tick(&mut synth, &mut output, chunk_sizes, &mut block);
    }
    for id in director.stop_all() {
        synth.note_off(*id);
    }
    let mut release = [0.0_f32; 512];
    synth.render(&mut release);
    output.extend_from_slice(&release);
    let mut final_release = vec![0.0; 48_000];
    synth.render(&mut final_release);
    output.extend_from_slice(&final_release);
    (output, director.stats(), maximum_voices)
}

fn signature(sound: GameSound) -> Vec<f32> {
    let mut synth = FmSynth::new(1, SAMPLE_RATE);
    let mut director = SfxDirector::new(1, 17);
    director.trigger_with_synth(sound, &mut synth);
    let mut output = vec![0.0; 2_048];
    synth.render(&mut output);
    output
}

fn difference(first: &[f32], second: &[f32]) -> f32 {
    first
        .iter()
        .zip(second)
        .map(|(left, right)| (left - right).abs())
        .sum()
}

fn offline_check() -> Result<SfxStats, String> {
    let (sparse, _, sparse_voices) = render_catalog(&[32, 64, 32]);
    let (dense, stats, dense_voices) = render_catalog(&[128]);
    if sparse != dense {
        return Err("SFX callback chunking changed generated samples".to_owned());
    }
    if sparse_voices > MAX_VOICES || dense_voices > MAX_VOICES {
        return Err(format!("SFX voice limit exceeded: {dense_voices}"));
    }
    if stats.suppressed == 0 || stats.stolen == 0 || stats.expired == 0 {
        return Err(format!("SFX limits were not exercised: {stats:?}"));
    }
    if !dense
        .iter()
        .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    {
        return Err("SFX output is non-finite or outside [-1, 1]".to_owned());
    }
    let attacks = [
        GameSound::MarksmanAttack,
        GameSound::MageAttack,
        GameSound::BombardierAttack,
        GameSound::FighterAttack,
        GameSound::RoboticistAttack,
        GameSound::GeneralistAttack,
    ]
    .map(signature);
    for first in 0..attacks.len() {
        for second in first + 1..attacks.len() {
            if difference(&attacks[first], &attacks[second]) < 0.1 {
                return Err(format!(
                    "attack signatures {first} and {second} are too similar"
                ));
            }
        }
    }
    for pair in [
        (GameSound::UiMove, GameSound::UiConfirm),
        (GameSound::Pickup, GameSound::Equip),
        (GameSound::Death, GameSound::Evacuation),
    ] {
        if difference(&signature(pair.0), &signature(pair.1)) < 0.1 {
            return Err(format!("key signatures {:?} are too similar", pair));
        }
    }
    Ok(stats)
}

fn device_check() -> Result<(), String> {
    let mut output = AudioOutput::new(MAX_VOICES, 128).map_err(|error| error.to_string())?;
    let mut director = SfxDirector::new(MAX_VOICES, 91);
    for sound in GameSound::ALL {
        director
            .trigger_with_output(sound, &mut output)
            .map_err(|error| error.to_string())?;
        for _ in 0..sound.definition().duration_ticks {
            thread::sleep(Duration::from_millis(16));
            director
                .tick_with_output(&mut output)
                .map_err(|error| error.to_string())?;
        }
    }
    for id in director.stop_all() {
        output.stop_fm(*id).map_err(|error| error.to_string())?;
    }
    thread::sleep(Duration::from_millis(200));
    if output.stream_errors() != 0 {
        return Err(format!(
            "SFX stream reported {} errors",
            output.stream_errors()
        ));
    }
    println!(
        "FM SFX device: {}, {} Hz, {} channels",
        output.info().device_name,
        output.info().sample_rate,
        output.info().channels
    );
    Ok(())
}

pub fn run() -> ExitCode {
    match offline_check().and_then(|stats| {
        println!(
            "FM SFX stats: triggered={}, suppressed={}, stolen={}, expired={}",
            stats.triggered, stats.suppressed, stats.stolen, stats.expired
        );
        device_check()
    }) {
        Ok(()) => {
            println!(
                "Audio SFX smoke passed: 19 generated sounds, six distinct attacks/UI, deterministic variation, cooldown/priority/4-voice limit, one-shot release, bounded chunk-invariant output, real-time Sfx bus"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio SFX smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
