use std::collections::BTreeMap;
use std::sync::OnceLock;

use syringa_p::audio::Score;

use crate::content::audio_resources::{embedded_builtin_patches, embedded_music_resources};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicCue {
    Menu,
    Level(u32),
    Boss,
    Evacuation,
}

pub fn score(cue: MusicCue) -> Score {
    cached_scores()
        .get(cue_resource_id(cue))
        .expect("embedded music cue is registered")
        .clone()
}

pub fn level_scores() -> [Score; 6] {
    [
        score(MusicCue::Menu),
        score(MusicCue::Level(1)),
        score(MusicCue::Level(2)),
        score(MusicCue::Level(3)),
        score(MusicCue::Level(4)),
        score(MusicCue::Level(5)),
    ]
}

pub fn cue_resource_id(cue: MusicCue) -> &'static str {
    match cue {
        MusicCue::Menu => "music.menu",
        MusicCue::Level(1) => "music.biome1",
        MusicCue::Level(2) => "music.biome2",
        MusicCue::Level(3) => "music.biome3",
        MusicCue::Level(4) => "music.biome4",
        MusicCue::Level(5) => "music.biome5",
        MusicCue::Level(_) => "music.menu",
        MusicCue::Boss => "music.boss_signal",
        MusicCue::Evacuation => "music.evacuation_signal",
    }
}

fn cached_scores() -> &'static BTreeMap<String, Score> {
    static CACHE: OnceLock<BTreeMap<String, Score>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let catalog = embedded_builtin_patches();
        embedded_music_resources()
            .iter()
            .map(|resource| {
                let score = resource
                    .to_score(catalog)
                    .expect("embedded music converts to score");
                (resource.id.clone(), score)
            })
            .collect()
    })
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
        for (signal, marker) in [(score(MusicCue::Boss), 1), (score(MusicCue::Evacuation), 2)] {
            signal.validate().unwrap();
            let mut sequencer = Sequencer::new(signal, 8, 48_000).unwrap();
            sequencer.render(&mut vec![0.0; 128]);
            assert_eq!(sequencer.last_marker(), Some(marker));
        }
    }

    #[test]
    fn cached_scores_match_json_resources_and_validate() {
        let catalog = embedded_builtin_patches();
        for resource in crate::content::audio_resources::embedded_music_resources() {
            let expected = resource.to_score(catalog).unwrap();
            assert_eq!(cached_scores().get(&resource.id), Some(&expected));
        }
    }

    #[test]
    fn every_score_loops_and_produces_finite_nonzero_samples() {
        for score in level_scores()
            .into_iter()
            .chain([score(MusicCue::Boss), score(MusicCue::Evacuation)])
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
