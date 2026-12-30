use syringa_p::audio::{FmPreset, MusicInstruction, Note, Score, TimedInstruction, Track};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicCue {
    Menu,
    Level(u32),
    Boss,
    Evacuation,
}

pub fn score(cue: MusicCue) -> Score {
    match cue {
        MusicCue::Menu => menu(),
        MusicCue::Level(1) => level1(),
        MusicCue::Level(2) => level2(),
        MusicCue::Level(3) => level3(),
        MusicCue::Level(4) => level4(),
        MusicCue::Level(5) => level5(),
        MusicCue::Level(_) => menu(),
        MusicCue::Boss => boss_signal(),
        MusicCue::Evacuation => evacuation_signal(),
    }
}

pub fn level_scores() -> [Score; 6] {
    [menu(), level1(), level2(), level3(), level4(), level5()]
}

fn menu() -> Score {
    composition(
        92.0,
        &notes(&[110.0, 130.81, 164.81, 98.0]),
        &notes(&[440.0, 523.25, 493.88, 392.0]),
        &notes(&[329.63, 392.0, 440.0, 523.25, 440.0, 392.0, 329.63, 293.66]),
        FmPreset::Bell,
        None,
    )
}

fn level1() -> Score {
    composition(
        112.0,
        &notes(&[110.0, 146.83, 130.81, 196.0]),
        &notes(&[523.25, 659.25, 587.33, 783.99]),
        &notes(&[329.63, 392.0, 440.0, 587.33, 523.25, 440.0, 392.0, 329.63]),
        FmPreset::Lead,
        None,
    )
}

fn level2() -> Score {
    composition(
        126.0,
        &notes(&[98.0, 123.47, 146.83, 110.0]),
        &notes(&[466.16, 554.37, 622.25, 493.88]),
        &notes(&[
            311.13, 369.99, 415.30, 554.37, 493.88, 415.30, 369.99, 311.13,
        ]),
        FmPreset::Bell,
        None,
    )
}

fn level3() -> Score {
    composition(
        134.0,
        &notes(&[130.81, 155.56, 196.0, 174.61]),
        &notes(&[523.25, 622.25, 739.99, 659.25]),
        &notes(&[
            523.25, 659.25, 783.99, 1046.5, 880.0, 783.99, 659.25, 622.25,
        ]),
        FmPreset::Lead,
        None,
    )
}

fn level4() -> Score {
    composition(
        148.0,
        &notes(&[82.41, 110.0, 123.47, 92.5]),
        &notes(&[329.63, 415.30, 493.88, 369.99]),
        &notes(&[
            659.25, 739.99, 830.61, 987.77, 830.61, 739.99, 659.25, 554.37,
        ]),
        FmPreset::Lead,
        None,
    )
}

fn level5() -> Score {
    composition(
        164.0,
        &notes(&[73.42, 98.0, 116.54, 87.31]),
        &notes(&[293.66, 349.23, 440.0, 523.25]),
        &notes(&[
            587.33, 739.99, 880.0, 1174.66, 1046.5, 880.0, 739.99, 659.25,
        ]),
        FmPreset::Bell,
        None,
    )
}

fn boss_signal() -> Score {
    composition(
        180.0,
        &notes(&[65.41, 69.30, 73.42, 61.74]),
        &notes(&[311.13, 329.63, 293.66, 277.18]),
        &notes(&[
            622.25, 659.25, 622.25, 466.16, 622.25, 659.25, 739.99, 622.25,
        ]),
        FmPreset::Lead,
        Some(1),
    )
}

fn evacuation_signal() -> Score {
    composition(
        120.0,
        &notes(&[130.81, 164.81, 196.0, 261.63]),
        &notes(&[523.25, 659.25, 783.99, 1046.5]),
        &notes(&[
            523.25, 659.25, 783.99, 1046.5, 783.99, 1046.5, 1318.51, 1046.5,
        ]),
        FmPreset::Bell,
        Some(2),
    )
}

fn notes(frequencies: &[f32]) -> Vec<Note> {
    frequencies
        .iter()
        .map(|frequency| Note {
            start_tick: 0,
            duration_ticks: 8,
            frequency: *frequency,
            velocity: 0.45,
        })
        .collect()
}

fn composition(
    tempo_bpm: f32,
    bass: &[Note],
    bells: &[Note],
    lead: &[Note],
    lead_preset: FmPreset,
    marker: Option<u16>,
) -> Score {
    let bass = phrase(bass, 8, 8, 0.5);
    let bells = phrase(bells, 8, 8, 0.3);
    let lead = phrase(lead, 4, 4, 0.42);
    let mut tracks = vec![
        Track::from_notes(0, FmPreset::Bass, &bass),
        Track::from_notes(1, FmPreset::Bell, &bells),
        Track::from_notes(2, lead_preset, &lead),
    ];
    if let Some(marker) = marker {
        tracks[2].instructions.push(TimedInstruction {
            tick: 0,
            instruction: MusicInstruction::Marker(marker),
        });
        tracks[2]
            .instructions
            .sort_by_key(|instruction| instruction.tick);
    }
    Score {
        tempo_bpm,
        ticks_per_beat: 4,
        loop_ticks: 32,
        tracks,
    }
}

fn phrase(notes: &[Note], stride: u32, duration: u32, velocity: f32) -> Vec<Note> {
    notes
        .iter()
        .enumerate()
        .map(|(index, note)| Note {
            start_tick: index as u32 * stride,
            duration_ticks: duration,
            frequency: note.frequency,
            velocity,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use syringa_p::audio::Sequencer;

    use super::*;

    #[test]
    fn six_scores_and_signals_are_distinct_valid_generator_instructions() {
        let mut signatures = BTreeSet::new();
        for score in level_scores() {
            score.validate().unwrap();
            assert_eq!(score.loop_ticks, 32);
            assert_eq!(score.tracks.len(), 3);
            assert!(signatures.insert(format!("{score:?}")));
        }
        assert_eq!(signatures.len(), 6);
        for (signal, marker) in [(boss_signal(), 1), (evacuation_signal(), 2)] {
            signal.validate().unwrap();
            let mut sequencer = Sequencer::new(signal, 8, 48_000).unwrap();
            sequencer.render(&mut vec![0.0; 128]);
            assert_eq!(sequencer.last_marker(), Some(marker));
        }
    }

    #[test]
    fn every_score_loops_and_produces_finite_nonzero_samples() {
        for score in level_scores()
            .into_iter()
            .chain([boss_signal(), evacuation_signal()])
        {
            let mut sequencer = Sequencer::new(score, 8, 48_000).unwrap();
            let samples = sequencer.sample_for_tick(32) as usize;
            let mut output = vec![0.0; samples * 2 + 137];
            for chunk in output.chunks_mut(397) {
                sequencer.render(chunk);
            }
            assert!(sequencer.loop_count() >= 2);
            assert!(output.iter().any(|sample| sample.abs() > 0.001));
            assert!(
                output
                    .iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
            );
        }
    }
}
