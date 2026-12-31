use std::process::ExitCode;

use syringa_p::audio::FmSynth;

use nomatod::audio_sfx::{GameSound, SfxDirector};
use nomatod::campaign_music::MusicCue;
use nomatod::content::audio_resources::{
    embedded_music_resources, embedded_sfx_resources, validate_embedded_audio_resources,
};
use nomatod::music_director::MusicDirector;

const SAMPLE_RATE: u32 = 48_000;

fn verify() -> Result<String, String> {
    validate_embedded_audio_resources().map_err(|errors| errors.join("; "))?;
    let music_count = embedded_music_resources().len();
    let sfx_count = embedded_sfx_resources().len();

    let cues = [
        MusicCue::Menu,
        MusicCue::Level(1),
        MusicCue::Level(2),
        MusicCue::Level(3),
        MusicCue::Level(4),
        MusicCue::Level(5),
        MusicCue::Boss,
        MusicCue::Evacuation,
    ];
    for cue in cues {
        let mut director =
            MusicDirector::new(cue, SAMPLE_RATE).map_err(|error| error.to_string())?;
        let samples = director.current_loop_samples() as usize + 512;
        let mut buffer = vec![0.0_f32; samples];
        director.render(&mut buffer);
        if !buffer.iter().any(|sample| sample.abs() > 0.001)
            || !buffer
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        {
            return Err(format!("cue {cue:?} produced invalid audio"));
        }
    }

    for sound in GameSound::ALL {
        let definition = sound.definition();
        let mut synth = FmSynth::new(1, SAMPLE_RATE);
        let mut director = SfxDirector::new(1, 42);
        director
            .trigger_with_synth(sound, &mut synth)
            .ok_or_else(|| format!("SFX {sound:?} was not triggered"))?;
        let mut buffer = [0.0_f32; 1024];
        synth.render(&mut buffer);
        if !buffer.iter().any(|sample| sample.abs() > 0.001)
            || !buffer
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        {
            return Err(format!("SFX {sound:?} produced invalid samples"));
        }
        for _ in 0..definition.duration_ticks + 2 {
            director.tick_with_synth(&mut synth);
        }
        let mut tail = vec![0.0_f32; 32_000];
        synth.render(&mut tail);
        if synth.active_voices() != 0 {
            return Err(format!("SFX {sound:?} did not release voices"));
        }
    }

    Ok(format!(
        "Embedded audio smoke passed: {music_count} music cues and {sfx_count} SFX played from in-memory binary resources"
    ))
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Embedded audio smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
