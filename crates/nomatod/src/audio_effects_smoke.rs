use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use syringa_p::audio::{
    AudioBus, AudioEffects, AudioOutput, DelayParameters, DistortionParameters, EffectKind,
    EffectProfile, FmPatch, FmPreset, FmSynth, ReverbParameters, StereoMixer, VoiceKind, VoiceSpec,
};

const SAMPLE_RATE: u32 = 48_000;
const TOTAL_SAMPLES: usize = 24_000;

fn configured_effects(enabled: bool) -> AudioEffects {
    let mut effects = AudioEffects::new(SAMPLE_RATE);
    if enabled {
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.8);
        effects.set_send(AudioBus::Music, EffectKind::Reverb, 0.5);
        effects.set_send(AudioBus::Sfx, EffectKind::Distortion, 0.8);
        effects.set_delay_parameters(
            AudioBus::Music,
            DelayParameters {
                time_seconds: 0.003,
                feedback: 0.4,
                mix: 0.8,
            },
        );
        effects.set_reverb_parameters(
            AudioBus::Music,
            ReverbParameters {
                room_size: 0.7,
                damping: 0.25,
                mix: 0.6,
            },
        );
        effects.set_distortion_parameters(
            AudioBus::Sfx,
            DistortionParameters {
                drive: 8.0,
                mix: 1.0,
            },
        );
    }
    effects
}

fn render_blocks(chunk_sizes: &[usize], enabled: bool) -> (Vec<f32>, [EffectProfile; 2]) {
    let mut mixer = StereoMixer::new(8, 32);
    mixer.start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 0.2, -0.25));
    mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.15, 0.5));
    let mut synth = FmSynth::new(8, SAMPLE_RATE);
    synth.note_on(FmPatch::bell(), 440.0, 0.4);
    let mut effects = configured_effects(enabled);
    let mut rendered = Vec::with_capacity(TOTAL_SAMPLES);
    let mut music = [0.0_f32; 512];
    let mut sfx = [0.0_f32; 512];
    let mut block = 0;
    while rendered.len() < TOTAL_SAMPLES {
        let length = chunk_sizes[block % chunk_sizes.len()].min(TOTAL_SAMPLES - rendered.len());
        mixer.mix_buses(&mut music[..length], &mut sfx[..length], 2, SAMPLE_RATE);
        synth.mix_into(&mut music[..length]);
        effects.process_bus(AudioBus::Music, &mut music[..length], 2);
        effects.process_bus(AudioBus::Sfx, &mut sfx[..length], 2);
        for index in 0..length {
            let sample = music[index] + sfx[index];
            rendered.push(if sample.is_finite() {
                sample.clamp(-1.0, 1.0)
            } else {
                0.0
            });
        }
        block += 1;
    }
    (
        rendered,
        [
            effects.profile(AudioBus::Music),
            effects.profile(AudioBus::Sfx),
        ],
    )
}

fn difference(first: &[f32], second: &[f32]) -> f32 {
    first
        .iter()
        .zip(second)
        .map(|(left, right)| (left - right).abs())
        .fold(0.0_f32, f32::max)
}

fn effect_output(effect: EffectKind) -> Vec<f32> {
    let bus = if effect == EffectKind::Distortion {
        AudioBus::Sfx
    } else {
        AudioBus::Music
    };
    let mut effects = AudioEffects::new(SAMPLE_RATE);
    effects.set_send(bus, effect, 1.0);
    effects.set_delay_parameters(
        bus,
        DelayParameters {
            time_seconds: 0.004,
            feedback: 0.45,
            mix: 1.0,
        },
    );
    effects.set_reverb_parameters(
        bus,
        ReverbParameters {
            room_size: 0.8,
            damping: 0.2,
            mix: 1.0,
        },
    );
    effects.set_distortion_parameters(
        bus,
        DistortionParameters {
            drive: 9.0,
            mix: 1.0,
        },
    );
    let mut output: Vec<f32> = (0..8_192)
        .flat_map(|frame| {
            let envelope = (-(frame as f32) / 700.0).exp();
            let sample = (frame as f32 * 0.083).sin() * envelope * 0.4;
            [sample, sample * 0.8]
        })
        .collect();
    effects.process_bus(bus, &mut output, 2);
    output
}

fn offline_check() -> Result<[EffectProfile; 2], String> {
    let (sparse, _) = render_blocks(&[64, 128, 254], true);
    let (dense, profiles) = render_blocks(&[512], true);
    let (dry, _) = render_blocks(&[512], false);
    let mismatch = difference(&sparse, &dense);
    if mismatch > 0.0001 {
        return Err(format!("effect chunking changed output by {mismatch}"));
    }
    if difference(&dense, &dry) < 0.001 {
        return Err("music/SFX effect sends did not change the mix".to_owned());
    }
    if !dense
        .iter()
        .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    {
        return Err("effect mix is non-finite or outside [-1, 1]".to_owned());
    }
    if profiles.iter().any(|profile| profile.frames != 12_000) {
        return Err(format!("incorrect effect profiles: {profiles:?}"));
    }

    let delay = effect_output(EffectKind::Delay);
    let reverb = effect_output(EffectKind::Reverb);
    let distortion = effect_output(EffectKind::Distortion);
    if difference(&delay, &reverb) < 0.001
        || difference(&delay, &distortion) < 0.001
        || difference(&reverb, &distortion) < 0.001
    {
        return Err("effect signatures are not distinct".to_owned());
    }
    for (effect, original) in [
        (EffectKind::Delay, delay),
        (EffectKind::Reverb, reverb),
        (EffectKind::Distortion, distortion),
    ] {
        let bus = if effect == EffectKind::Distortion {
            AudioBus::Sfx
        } else {
            AudioBus::Music
        };
        let mut effects = AudioEffects::new(SAMPLE_RATE);
        effects.set_send(bus, effect, 1.0);
        effects.set_bypass(bus, effect, true);
        let mut bypassed = original.clone();
        effects.process_bus(bus, &mut bypassed, 2);
        if bypassed != original {
            return Err(format!("{effect:?} bypass changed dry samples"));
        }
    }
    Ok(profiles)
}

fn device_check() -> Result<(), String> {
    let mut output = AudioOutput::new(8, 64).map_err(|error| error.to_string())?;
    output
        .set_delay_parameters(
            AudioBus::Music,
            DelayParameters {
                time_seconds: 0.08,
                feedback: 0.35,
                mix: 0.6,
            },
        )
        .map_err(|error| error.to_string())?;
    output
        .set_effect_send(AudioBus::Music, EffectKind::Delay, 0.7)
        .map_err(|error| error.to_string())?;
    output
        .set_effect_send(AudioBus::Music, EffectKind::Reverb, 0.4)
        .map_err(|error| error.to_string())?;
    output
        .set_distortion_parameters(
            AudioBus::Sfx,
            DistortionParameters {
                drive: 6.0,
                mix: 0.8,
            },
        )
        .map_err(|error| error.to_string())?;
    output
        .set_effect_send(AudioBus::Sfx, EffectKind::Distortion, 0.7)
        .map_err(|error| error.to_string())?;
    let music = output
        .start_fm(FmPreset::Bell, 440.0, 0.45)
        .map_err(|error| error.to_string())?;
    let sfx = output
        .start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.12, 0.25))
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(250));
    output
        .set_effect_bypass(AudioBus::Music, EffectKind::Delay, true)
        .map_err(|error| error.to_string())?;
    output
        .set_effect_bypass(AudioBus::Sfx, EffectKind::Distortion, true)
        .map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(100));
    output.stop_fm(music).map_err(|error| error.to_string())?;
    output.stop_voice(sfx).map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(100));
    if output.stream_errors() != 0 {
        return Err(format!(
            "effect stream reported {} errors",
            output.stream_errors()
        ));
    }
    println!(
        "Audio effects device: {}, {} Hz, {} channels",
        output.info().device_name,
        output.info().sample_rate,
        output.info().channels
    );
    Ok(())
}

pub fn run() -> ExitCode {
    match offline_check().and_then(|profiles| {
        println!(
            "Effect frames: music={}, sfx={}, clamped={}/{}",
            profiles[0].frames,
            profiles[1].frames,
            profiles[0].clamped_samples,
            profiles[1].clamped_samples
        );
        device_check()
    }) {
        Ok(()) => {
            println!(
                "Audio effects smoke passed: distinct delay/reverb/distortion, Music+FM/SFX sends, bypass, chunk-invariant bounded output, real-time commands"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio effects smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
