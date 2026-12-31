use std::collections::BTreeMap;
use std::sync::OnceLock;

use syringa_p::audio::resources::MusicResource;
use syringa_p::audio::{Score, SongForm};

use crate::content::audio_resources::{
    embedded_music_resources, embedded_patch_catalog, music_resource_by_id,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicCue {
    Menu,
    Level(u32),
    Boss,
    Evacuation,
}

/// Returns the representative main-section pattern score for audit/back-compat callers.
pub fn score(cue: MusicCue) -> Score {
    let form = song_form(cue);
    let main_index = form
        .sections
        .iter()
        .find(|section| section.name == "main")
        .map(|section| section.pattern_index)
        .unwrap_or(0);
    form.patterns[main_index].clone()
}

/// Returns the full multi-section form played in the game for a cue.
pub fn song_form(cue: MusicCue) -> &'static SongForm {
    song_forms()
        .get(cue_resource_id(cue))
        .expect("embedded music cue form is registered")
}

pub fn music_resource(cue: MusicCue) -> &'static MusicResource {
    music_resource_by_id(cue_resource_id(cue)).expect("embedded music resource is registered")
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

fn song_forms() -> &'static BTreeMap<String, SongForm> {
    static CACHE: OnceLock<BTreeMap<String, SongForm>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let catalog = embedded_patch_catalog();
        embedded_music_resources()
            .iter()
            .map(|resource| {
                let form = resource
                    .to_song_form(catalog)
                    .expect("embedded music converts to song form");
                (resource.id.clone(), form)
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use syringa_p::audio::Sequencer;
    use syringa_p::audio::resources::MusicPatternResource;

    use super::*;

    const MAIN_CUES: [MusicCue; 6] = [
        MusicCue::Menu,
        MusicCue::Level(1),
        MusicCue::Level(2),
        MusicCue::Level(3),
        MusicCue::Level(4),
        MusicCue::Level(5),
    ];

    #[test]
    fn six_scores_and_signals_are_distinct_valid_generator_instructions() {
        let mut signatures = BTreeSet::new();
        for (index, score) in level_scores().into_iter().enumerate() {
            score.validate().unwrap();
            assert!((4..=8).contains(&score.tracks.len()));
            assert!(
                signatures.insert(format!("{score:?}")),
                "duplicate score {index}"
            );
        }
        for (signal, marker) in [(score(MusicCue::Boss), 1), (score(MusicCue::Evacuation), 2)] {
            signal.validate().unwrap();
            let mut sequencer = Sequencer::new(signal, 8, 48_000).unwrap();
            sequencer.render(&mut vec![0.0; 128]);
            assert_eq!(sequencer.last_marker(), Some(marker));
        }
    }

    #[test]
    fn rearranged_tracks_have_4_to_8_voices_long_form_sections_and_distinct_material() {
        let catalog = embedded_patch_catalog();
        let mut tempos = BTreeSet::new();
        let mut rhythm_signatures = BTreeSet::new();
        let mut melody_signatures = BTreeSet::new();
        let mut timbre_signatures = BTreeSet::new();

        for cue in MAIN_CUES {
            let resource = music_resource(cue);
            resource.validate(catalog).unwrap();
            let form = resource.to_song_form(catalog).unwrap();
            assert!(form.validate().is_ok());
            assert!(form.is_energetic_tempo());

            let all_patches: BTreeSet<&str> = resource
                .patterns
                .iter()
                .flat_map(|pattern| pattern.tracks.iter())
                .map(|track| track.patch_id.as_str())
                .collect();
            assert!(
                all_patches.len() >= 4,
                "{} needs >=4 patches, found {}",
                resource.id,
                all_patches.len()
            );

            let section_pattern_ids: BTreeSet<&str> = resource
                .sections
                .iter()
                .map(|section| section.pattern_id.as_str())
                .collect();
            assert!(resource.sections.len() >= 4);
            assert!(
                section_pattern_ids.len() >= 4,
                "{} needs >=4 distinct section patterns",
                resource.id
            );

            let bars: u32 = resource
                .sections
                .iter()
                .map(|section| {
                    let pattern = resource
                        .patterns
                        .iter()
                        .find(|pattern| pattern.id == section.pattern_id)
                        .unwrap();
                    pattern.loop_ticks / (resource.ticks_per_beat * 4) * section.repeats
                })
                .sum();
            let duration_seconds = bars as f32 * 4.0 * 60.0 / resource.tempo_bpm;
            assert!(
                (96..=128).contains(&bars),
                "{} bars {bars} outside 96..=128",
                resource.id
            );
            assert!(
                duration_seconds >= 120.0,
                "{} duration {duration_seconds:.1}s below ~2 minutes",
                resource.id
            );

            for pattern in &resource.patterns {
                assert!((4..=8).contains(&pattern.tracks.len()));
                for track in &pattern.tracks {
                    assert!(!track.notes.is_empty());
                }
            }

            let main_pattern = resource
                .patterns
                .iter()
                .find(|pattern| pattern.id == "main_a")
                .unwrap();
            let main_patches: BTreeSet<&str> = main_pattern
                .tracks
                .iter()
                .map(|track| track.patch_id.as_str())
                .collect();
            assert!(main_patches.len() >= 4);
            assert!((4..=8).contains(&max_concurrent_notes(main_pattern)));

            tempos.insert(resource.tempo_bpm.to_bits());
            let rhythm = format!("{:?}", main_pattern.tracks[0].notes);
            rhythm_signatures.insert(rhythm);
            let melody = format!("{:?}", main_pattern.tracks[6].notes);
            melody_signatures.insert(melody);
            timbre_signatures.insert(main_patches.into_iter().collect::<Vec<_>>().join(","));

            let mut sequencer =
                Sequencer::from_form(form, usize::from(resource.polyphony), 48_000).unwrap();
            let mut peak_voices = 0_usize;
            let mut block = [0.0_f32; 512];
            for _ in 0..300 {
                sequencer.render(&mut block);
                peak_voices = peak_voices.max(sequencer.active_voices());
            }
            assert!(
                (4..=8).contains(&peak_voices),
                "{} active synth voices peak {peak_voices}",
                resource.id
            );
            assert!(sequencer.notes_started() > 0);
        }

        assert_eq!(tempos.len(), 6, "tempos must differ between tracks");
        assert_eq!(rhythm_signatures.len(), 6, "rhythms must differ");
        assert_eq!(melody_signatures.len(), 6, "melodies must differ");
        assert_eq!(timbre_signatures.len(), 6, "timbre sets must differ");
    }

    fn max_concurrent_notes(pattern: &MusicPatternResource) -> usize {
        let mut events = Vec::new();
        for track in &pattern.tracks {
            for note in &track.notes {
                events.push((note.start_tick, 1_i32));
                events.push((note.start_tick + note.duration_ticks, -1_i32));
            }
        }
        events.sort_by_key(|(tick, delta)| (*tick, *delta));
        let mut active = 0_i32;
        let mut peak = 0_i32;
        for (_, delta) in events {
            active += delta;
            peak = peak.max(active);
        }
        peak as usize
    }

    #[test]
    fn every_score_loops_and_produces_finite_nonzero_samples() {
        for score in level_scores()
            .into_iter()
            .chain([score(MusicCue::Boss), score(MusicCue::Evacuation)])
        {
            let loop_ticks = score.loop_ticks;
            let mut sequencer = Sequencer::new(score, 8, 48_000).unwrap();
            let samples = sequencer.sample_for_tick(loop_ticks) as usize;
            let mut output = vec![0.0; samples + 137];
            for chunk in output.chunks_mut(397) {
                sequencer.render(chunk);
            }
            assert!(sequencer.loop_count() >= 1);
            assert!(output.iter().any(|sample| sample.abs() > 0.001));
            assert!(
                output
                    .iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
            );
        }
    }
}
