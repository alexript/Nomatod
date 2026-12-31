use std::error::Error;
use std::fmt;

use syringa_p::audio::{
    NoteEventProducer, Sequencer, SequencerError, SequencerSnapshot, VoiceSnapshot,
};

use crate::campaign_music::{MusicCue, song_form};
use crate::content::Id;

#[derive(Debug)]
pub enum MusicDirectorError {
    InvalidLevel(u32),
    Sequencer(SequencerError),
    InvalidEmbeddedResources(String),
}

impl fmt::Display for MusicDirectorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLevel(level) => write!(formatter, "invalid music level {level}"),
            Self::Sequencer(error) => error.fmt(formatter),
            Self::InvalidEmbeddedResources(errors) => {
                write!(
                    formatter,
                    "embedded music resource validation failed: {errors}"
                )
            }
        }
    }
}

impl Error for MusicDirectorError {}

impl From<SequencerError> for MusicDirectorError {
    fn from(error: SequencerError) -> Self {
        Self::Sequencer(error)
    }
}

#[derive(Debug)]
pub struct MusicDirector {
    sequencer: Sequencer,
    cue: MusicCue,
    pending_cue: Option<MusicCue>,
    music_id: Id,
    applied_switches: u64,
}

impl MusicDirector {
    pub fn new(cue: MusicCue, sample_rate: u32) -> Result<Self, MusicDirectorError> {
        validate_cue(cue)?;
        crate::content::audio_resources::validate_embedded_audio_resources()
            .map_err(|errors| MusicDirectorError::InvalidEmbeddedResources(errors.join("; ")))?;
        let mut sequencer = Sequencer::from_form(song_form(cue).clone(), 8, sample_rate)?;
        sequencer.set_cue_ids(Some(cue_numeric_id(cue)), None);
        Ok(Self {
            sequencer,
            cue,
            pending_cue: None,
            music_id: music_id(cue),
            applied_switches: 0,
        })
    }

    pub fn set_cue(&mut self, cue: MusicCue) -> Result<(), MusicDirectorError> {
        validate_cue(cue)?;
        if cue == self.cue && self.pending_cue.is_none() {
            return Ok(());
        }
        if self.pending_cue == Some(cue) {
            return Ok(());
        }
        self.sequencer.switch_form_at_loop(song_form(cue).clone())?;
        self.pending_cue = Some(cue);
        self.sequencer
            .set_cue_ids(Some(cue_numeric_id(self.cue)), Some(cue_numeric_id(cue)));
        Ok(())
    }

    pub fn render(&mut self, output: &mut [f32]) {
        self.sequencer.render(output);
        if self.sequencer.switch_count() > self.applied_switches {
            self.applied_switches = self.sequencer.switch_count();
            if let Some(cue) = self.pending_cue.take() {
                self.cue = cue;
                self.music_id = music_id(cue);
            }
            self.sequencer.set_cue_ids(
                Some(cue_numeric_id(self.cue)),
                self.pending_cue.map(cue_numeric_id),
            );
        }
    }

    pub fn set_note_event_tap(&mut self, producer: NoteEventProducer) {
        self.sequencer.set_note_event_tap(producer);
    }

    pub fn voice_snapshot(&self) -> VoiceSnapshot {
        self.sequencer.voice_snapshot()
    }

    pub fn sequencer_snapshot(&self) -> SequencerSnapshot {
        self.sequencer.snapshot()
    }

    pub fn cue(&self) -> MusicCue {
        self.cue
    }

    pub fn pending_cue(&self) -> Option<MusicCue> {
        self.pending_cue
    }

    pub fn music_id(&self) -> &Id {
        &self.music_id
    }

    pub fn total_samples(&self) -> u64 {
        self.sequencer.total_samples()
    }

    pub fn sample_for_tick(&self, tick: u32) -> u64 {
        self.sequencer.sample_for_tick(tick)
    }

    /// Returns the loop length in ticks of the currently active section pattern.
    pub fn current_loop_ticks(&self) -> u32 {
        self.sequencer.current_loop_ticks()
    }

    /// Returns the exact sample length of the currently active section pattern loop.
    pub fn current_loop_samples(&self) -> u64 {
        self.sample_for_tick(self.current_loop_ticks())
    }

    pub fn switch_count(&self) -> u64 {
        self.sequencer.switch_count()
    }

    pub fn loop_count(&self) -> u64 {
        self.sequencer.loop_count()
    }

    pub fn last_marker(&self) -> Option<u16> {
        self.sequencer.last_marker()
    }
}

pub fn level_music_id(level: u32) -> Option<Id> {
    if (1..=5).contains(&level) {
        Some(Id(format!("music.biome{level}")))
    } else {
        None
    }
}

fn music_id(cue: MusicCue) -> Id {
    match cue {
        MusicCue::Menu => Id("music.menu".to_owned()),
        MusicCue::Level(level) => level_music_id(level).expect("validated music level"),
        MusicCue::Boss => Id("music.boss_signal".to_owned()),
        MusicCue::Evacuation => Id("music.evacuation_signal".to_owned()),
    }
}

fn cue_numeric_id(cue: MusicCue) -> u32 {
    match cue {
        MusicCue::Menu => 0,
        MusicCue::Boss => 1,
        MusicCue::Evacuation => 2,
        MusicCue::Level(level) => 10 + level,
    }
}

fn validate_cue(cue: MusicCue) -> Result<(), MusicDirectorError> {
    match cue {
        MusicCue::Level(level) if !(1..=5).contains(&level) => {
            Err(MusicDirectorError::InvalidLevel(level))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_apply_once_at_loop_boundaries_without_redundant_switches() {
        let mut director = MusicDirector::new(MusicCue::Menu, 48_000).unwrap();
        director.set_cue(MusicCue::Level(2)).unwrap();
        director.set_cue(MusicCue::Level(2)).unwrap();
        assert_eq!(director.cue(), MusicCue::Menu);
        assert_eq!(director.pending_cue(), Some(MusicCue::Level(2)));
        let samples = director.current_loop_samples() as usize + 137;
        director.render(&mut vec![0.0; samples]);
        assert_eq!(director.cue(), MusicCue::Level(2));
        assert_eq!(director.music_id().0, "music.biome2");
        assert_eq!(director.switch_count(), 1);
        assert!(director.loop_count() >= 1);
        director.set_cue(MusicCue::Level(2)).unwrap();
        assert_eq!(director.switch_count(), 1);
        assert!(MusicDirector::new(MusicCue::Level(6), 48_000).is_err());
    }
}
