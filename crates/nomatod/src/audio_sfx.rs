use std::collections::BTreeMap;

use syringa_p::audio::SfxEngineSnapshot;
use syringa_p::audio::resources::SfxResource;
use syringa_p::audio::{AudioError, AudioOutput, FmNoteId, FmPatch, FmSynth};

use crate::content::audio_resources::{embedded_patch_catalog, embedded_sfx_resources};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GameSound {
    Footstep,
    Land,
    Jump,
    MarksmanAttack,
    MageAttack,
    BombardierAttack,
    FighterAttack,
    RoboticistAttack,
    GeneralistAttack,
    Hit,
    Explosion,
    Pickup,
    Equip,
    Death,
    Boss,
    Evacuation,
    UiMove,
    UiConfirm,
    UiCancel,
}

impl GameSound {
    pub const ALL: [Self; 19] = [
        Self::Footstep,
        Self::Land,
        Self::Jump,
        Self::MarksmanAttack,
        Self::MageAttack,
        Self::BombardierAttack,
        Self::FighterAttack,
        Self::RoboticistAttack,
        Self::GeneralistAttack,
        Self::Hit,
        Self::Explosion,
        Self::Pickup,
        Self::Equip,
        Self::Death,
        Self::Boss,
        Self::Evacuation,
        Self::UiMove,
        Self::UiConfirm,
        Self::UiCancel,
    ];

    pub fn resource(self) -> &'static SfxResource {
        let id = self.resource_id();
        embedded_sfx_resources()
            .iter()
            .find(|resource| resource.id == id)
            .expect("every GameSound ID has an embedded SFX resource")
    }

    pub fn resource_id(self) -> &'static str {
        match self {
            Self::Footstep => "sfx.footstep",
            Self::Land => "sfx.land",
            Self::Jump => "sfx.jump",
            Self::MarksmanAttack => "sfx.marksman_attack",
            Self::MageAttack => "sfx.mage_attack",
            Self::BombardierAttack => "sfx.bombardier_attack",
            Self::FighterAttack => "sfx.fighter_attack",
            Self::RoboticistAttack => "sfx.roboticist_attack",
            Self::GeneralistAttack => "sfx.generalist_attack",
            Self::Hit => "sfx.hit",
            Self::Explosion => "sfx.explosion",
            Self::Pickup => "sfx.pickup",
            Self::Equip => "sfx.equip",
            Self::Death => "sfx.death",
            Self::Boss => "sfx.boss",
            Self::Evacuation => "sfx.evacuation",
            Self::UiMove => "sfx.ui_move",
            Self::UiConfirm => "sfx.ui_confirm",
            Self::UiCancel => "sfx.ui_cancel",
        }
    }

    pub fn definition(self) -> SoundDefinition {
        let resource = self.resource();
        SoundDefinition {
            patch: resource
                .effective_patch(embedded_patch_catalog())
                .expect("embedded SFX patch is valid"),
            frequency: resource.frequency,
            velocity: resource.velocity,
            duration_ticks: resource.duration_ticks,
            cooldown_ticks: resource.cooldown_ticks,
            priority: resource.priority,
            pitch_variation_semitones: resource.pitch_variation_semitones,
            velocity_variation: resource.velocity_variation,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundDefinition {
    pub patch: FmPatch,
    pub frequency: f32,
    pub velocity: f32,
    pub duration_ticks: u32,
    pub cooldown_ticks: u32,
    pub priority: u8,
    pub pitch_variation_semitones: f32,
    pub velocity_variation: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundStart {
    pub id: FmNoteId,
    pub sound: GameSound,
    pub patch: FmPatch,
    pub frequency: f32,
    pub velocity: f32,
    pub duration_ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundCommand {
    pub start: SoundStart,
    pub replace: Option<FmNoteId>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SfxStats {
    pub triggered: u64,
    pub suppressed: u64,
    pub stolen: u64,
    pub expired: u64,
}

#[derive(Debug, Clone, Copy)]
struct ActiveSound {
    id: FmNoteId,
    priority: u8,
    age: u64,
    remaining_ticks: u32,
}

/// Destination for native SFX commands; implemented by `AudioOutput` and CPU test doubles.
pub trait SfxOutput {
    fn start_fm_patch_with_id(
        &mut self,
        id: FmNoteId,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<(), AudioError>;

    fn stop_fm(&mut self, id: FmNoteId) -> Result<(), AudioError>;
}

impl SfxOutput for AudioOutput {
    fn start_fm_patch_with_id(
        &mut self,
        id: FmNoteId,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<(), AudioError> {
        AudioOutput::start_fm_patch_with_id(self, id, patch, frequency, velocity)
    }

    fn stop_fm(&mut self, id: FmNoteId) -> Result<(), AudioError> {
        AudioOutput::stop_fm(self, id)
    }
}

#[derive(Debug, Clone)]
pub struct SfxDirector {
    voices: Vec<ActiveSound>,
    cooldowns: BTreeMap<GameSound, u32>,
    stopped: Vec<FmNoteId>,
    max_voices: usize,
    next_id: u16,
    age: u64,
    random: u64,
    stats: SfxStats,
}

impl SfxDirector {
    pub fn new(max_voices: usize, seed: u64) -> Self {
        let max_voices = max_voices.max(1);
        Self {
            voices: Vec::with_capacity(max_voices),
            cooldowns: GameSound::ALL.into_iter().map(|sound| (sound, 0)).collect(),
            stopped: Vec::with_capacity(max_voices),
            max_voices,
            next_id: 0,
            age: 0,
            random: seed.max(1),
            stats: SfxStats::default(),
        }
    }

    pub fn trigger(&mut self, sound: GameSound) -> Option<SoundCommand> {
        if self.cooldowns.get(&sound).copied().unwrap_or(0) > 0 {
            self.stats.suppressed += 1;
            return None;
        }
        let definition = sound.definition();
        let mut replace = None;
        if self.voices.len() == self.max_voices {
            let candidate = self
                .voices
                .iter()
                .enumerate()
                .min_by_key(|(_, voice)| (voice.priority, voice.age))
                .map(|(index, voice)| (index, voice.priority, voice.id));
            if let Some((index, priority, id)) = candidate {
                if priority > definition.priority {
                    self.stats.suppressed += 1;
                    return None;
                }
                self.voices.remove(index);
                self.stats.stolen += 1;
                replace = Some(id);
            }
        }
        self.cooldowns.insert(sound, definition.cooldown_ticks);
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.age += 1;
        let id = FmNoteId(self.next_id);
        let pitch_random = self.next_random();
        let velocity_random = self.next_random();
        let frequency = definition.frequency
            * 2.0_f32.powf(pitch_random * definition.pitch_variation_semitones / 12.0);
        let velocity = (definition.velocity
            * (1.0 + velocity_random * definition.velocity_variation))
            .clamp(0.0, 1.0);
        self.voices.push(ActiveSound {
            id,
            priority: definition.priority,
            age: self.age,
            remaining_ticks: definition.duration_ticks,
        });
        self.stats.triggered += 1;
        Some(SoundCommand {
            start: SoundStart {
                id,
                sound,
                patch: definition.patch,
                frequency,
                velocity,
                duration_ticks: definition.duration_ticks,
            },
            replace,
        })
    }

    pub fn trigger_with_synth(
        &mut self,
        sound: GameSound,
        synth: &mut FmSynth,
    ) -> Option<FmNoteId> {
        let command = self.trigger(sound)?;
        apply_to_synth(synth, &command);
        Some(command.start.id)
    }

    pub fn trigger_with_output<O: SfxOutput>(
        &mut self,
        sound: GameSound,
        output: &mut O,
    ) -> Result<Option<FmNoteId>, AudioError> {
        let Some(command) = self.trigger(sound) else {
            return Ok(None);
        };
        apply_to_output(output, &command)?;
        Ok(Some(command.start.id))
    }

    pub fn tick(&mut self) -> &[FmNoteId] {
        for cooldown in self.cooldowns.values_mut() {
            *cooldown = cooldown.saturating_sub(1);
        }
        self.stopped.clear();
        self.voices.retain_mut(|voice| {
            voice.remaining_ticks = voice.remaining_ticks.saturating_sub(1);
            if voice.remaining_ticks == 0 {
                self.stopped.push(voice.id);
                self.stats.expired += 1;
                false
            } else {
                true
            }
        });
        &self.stopped
    }

    pub fn tick_with_synth(&mut self, synth: &mut FmSynth) {
        self.tick();
        for id in &self.stopped {
            synth.note_off(*id);
        }
    }

    pub fn tick_with_output<O: SfxOutput>(&mut self, output: &mut O) -> Result<(), AudioError> {
        self.tick();
        for id in &self.stopped {
            output.stop_fm(*id)?;
        }
        Ok(())
    }

    pub fn stop_all(&mut self) -> &[FmNoteId] {
        self.stopped.clear();
        self.stopped
            .extend(self.voices.iter().map(|voice| voice.id));
        self.voices.clear();
        &self.stopped
    }

    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    /// Engine-agnostic snapshot of SFX director state for syringa-p telemetry.
    pub fn engine_snapshot(&self) -> SfxEngineSnapshot {
        SfxEngineSnapshot {
            active_instances: self.voices.len() as u32,
            max_instances: self.max_voices as u32,
            cooldown_active: self.cooldowns.values().filter(|ticks| **ticks > 0).count() as u32,
            rate_limited_events: self.stats.suppressed,
            suppressed_events: self.stats.suppressed,
            dropped_events: self.stats.stolen,
            volume: 1.0,
        }
    }

    pub fn stats(&self) -> SfxStats {
        self.stats
    }

    fn next_random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        let unit = (self.random >> 40) as f32 / ((1_u64 << 24) - 1) as f32;
        unit * 2.0 - 1.0
    }
}

pub fn apply_to_synth(synth: &mut FmSynth, command: &SoundCommand) {
    if let Some(replace) = command.replace {
        synth.note_off(replace);
    }
    synth.note_on_with_id(
        command.start.id,
        command.start.patch,
        command.start.frequency,
        command.start.velocity,
    );
}

pub fn apply_to_output<O: SfxOutput>(
    output: &mut O,
    command: &SoundCommand,
) -> Result<(), AudioError> {
    if let Some(replace) = command.replace {
        output.stop_fm(replace)?;
    }
    output.start_fm_patch_with_id(
        command.start.id,
        command.start.patch,
        command.start.frequency,
        command.start.velocity,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(sound: GameSound) -> Vec<f32> {
        let mut synth = FmSynth::new(1, 48_000);
        let mut director = SfxDirector::new(1, 42);
        director.trigger_with_synth(sound, &mut synth).unwrap();
        let mut output = vec![0.0; 1_024];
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

    #[test]
    fn every_event_is_finite_and_six_attacks_are_distinct() {
        for sound in GameSound::ALL {
            let output = render(sound);
            assert!(output.iter().any(|sample| sample.abs() > 0.0), "{sound:?}");
            assert!(
                output
                    .iter()
                    .all(|sample| sample.is_finite() && sample.abs() <= 1.0),
                "{sound:?}"
            );
        }
        let attacks = [
            GameSound::MarksmanAttack,
            GameSound::MageAttack,
            GameSound::BombardierAttack,
            GameSound::FighterAttack,
            GameSound::RoboticistAttack,
            GameSound::GeneralistAttack,
        ]
        .map(render);
        for first in 0..attacks.len() {
            for second in first + 1..attacks.len() {
                assert!(difference(&attacks[first], &attacks[second]) > 0.1);
            }
        }
    }

    #[test]
    fn variation_is_repeatable_and_changes_repeated_events() {
        let mut first = SfxDirector::new(2, 99);
        let mut reference = SfxDirector::new(2, 99);
        let one = first.trigger(GameSound::Jump).unwrap();
        let same = reference.trigger(GameSound::Jump).unwrap();
        assert_eq!(one.start.frequency, same.start.frequency);
        assert_eq!(one.start.velocity, same.start.velocity);
        for _ in 0..20 {
            first.tick();
            reference.tick();
        }
        let two = first.trigger(GameSound::Jump).unwrap();
        let same_two = reference.trigger(GameSound::Jump).unwrap();
        assert_ne!(one.start.frequency, two.start.frequency);
        assert_eq!(two.start.frequency, same_two.start.frequency);
        let ui_one = first.trigger(GameSound::UiMove).unwrap();
        let ui_two = reference.trigger(GameSound::UiMove).unwrap();
        assert_eq!(ui_one.start.frequency, 330.0);
        assert_eq!(ui_two.start.frequency, 330.0);
    }

    #[test]
    fn cooldown_priority_and_voice_limit_prevent_unbounded_growth() {
        let mut director = SfxDirector::new(3, 7);
        assert!(director.trigger(GameSound::Footstep).is_some());
        assert!(director.trigger(GameSound::Footstep).is_none());
        assert!(director.trigger(GameSound::Jump).is_some());
        assert!(director.trigger(GameSound::MageAttack).is_some());
        assert_eq!(director.active_voices(), 3);
        assert!(director.trigger(GameSound::UiMove).is_some());
        assert_eq!(director.active_voices(), 3);
        let boss = director.trigger(GameSound::Boss).unwrap();
        assert!(boss.replace.is_some());
        assert_eq!(director.active_voices(), 3);
        assert!(director.stats().suppressed >= 1);
        assert!(director.stats().stolen >= 1);
    }

    #[test]
    fn director_engine_snapshot_publishes_into_engine_store() {
        use syringa_p::audio::SfxSnapshotStore;
        let mut director = SfxDirector::new(4, 7);
        director.trigger(GameSound::Jump).unwrap();
        director.trigger(GameSound::Footstep).unwrap();
        let snapshot = director.engine_snapshot();
        assert_eq!(snapshot.active_instances, 2);
        assert_eq!(snapshot.max_instances, 4);
        assert!(snapshot.cooldown_active >= 2);
        let store = SfxSnapshotStore::new();
        store.publish(&snapshot);
        assert_eq!(store.read(), snapshot);
    }

    #[test]
    fn menu_sounds_are_quiet_and_short() {
        for sound in [GameSound::UiMove, GameSound::UiConfirm, GameSound::UiCancel] {
            let definition = sound.definition();
            assert!(definition.velocity <= 0.12);
            assert!(definition.frequency <= 440.0);
            assert!(definition.duration_ticks <= 4);
        }
    }

    #[test]
    fn one_shot_expiration_releases_synth_voices() {
        let mut director = SfxDirector::new(2, 5);
        let mut synth = FmSynth::new(2, 48_000);
        director.trigger_with_synth(GameSound::UiMove, &mut synth);
        assert_eq!(director.active_voices(), 1);
        for _ in 0..4 {
            director.tick_with_synth(&mut synth);
        }
        assert_eq!(director.active_voices(), 0);
        assert_eq!(director.stats().expired, 1);
        let mut release = vec![0.0; 8_000];
        synth.render(&mut release);
        assert_eq!(synth.active_voices(), 0);
        assert!(release.iter().all(|sample| sample.is_finite()));
    }
}
