use std::process::ExitCode;

use nomatod::campaign_balance::load_campaign_levels;
use nomatod::campaign_music::MusicCue;
use nomatod::music_director::{MusicDirector, level_music_id};

fn transition(
    director: &mut MusicDirector,
    cue: MusicCue,
    expected_id: &str,
    expected_marker: Option<u16>,
) -> Result<(), String> {
    let switches = director.switch_count() + 1;
    director.set_cue(cue).map_err(|error| error.to_string())?;
    if director.pending_cue() != Some(cue) {
        return Err(format!("{expected_id} was not queued"));
    }
    let samples = director.current_loop_samples() as usize + 137;
    let mut output = vec![0.0; samples];
    for chunk in output.chunks_mut(401) {
        director.render(chunk);
    }
    if director.switch_count() != switches
        || director.cue() != cue
        || director.music_id().0 != expected_id
        || director.pending_cue().is_some()
    {
        return Err(format!("{expected_id} did not apply at the loop boundary"));
    }
    if expected_marker.is_some() && director.last_marker() != expected_marker {
        return Err(format!("{expected_id} emitted the wrong musical marker"));
    }
    if !output.iter().any(|sample| sample.abs() > 0.001)
        || !output
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
    {
        return Err(format!("{expected_id} produced invalid samples"));
    }
    println!("Music transition: {expected_id}");
    Ok(())
}

fn verify() -> Result<u64, String> {
    for level in load_campaign_levels() {
        let expected = level_music_id(level.order)
            .ok_or_else(|| format!("invalid level order {}", level.order))?;
        if level.music_id != expected {
            return Err(format!(
                "{} references {} instead of {}",
                level.id.0, level.music_id.0, expected.0
            ));
        }
    }
    let mut director =
        MusicDirector::new(MusicCue::Menu, 48_000).map_err(|error| error.to_string())?;
    for order in 1..=5 {
        transition(
            &mut director,
            MusicCue::Level(order),
            &format!("music.biome{order}"),
            None,
        )?;
    }
    transition(&mut director, MusicCue::Boss, "music.boss_signal", Some(1))?;
    transition(
        &mut director,
        MusicCue::Evacuation,
        "music.evacuation_signal",
        Some(2),
    )?;
    director
        .set_cue(MusicCue::Evacuation)
        .map_err(|error| error.to_string())?;
    if director.switch_count() != 7 || director.loop_count() < 7 {
        return Err("music transitions or loop counts drifted".to_owned());
    }
    Ok(director.switch_count())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(switches) => {
            println!(
                "Campaign music smoke passed: six original FM scores, level IDs, boss/evacuation signals, {switches} exact loop transitions, no recorded audio"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Campaign music smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
