use std::collections::BTreeMap;

use syringa_p::audio::{Adsr, AudioError, AudioOutput, FmNoteId, FmPatch, FmSynth};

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

    pub fn definition(self) -> SoundDefinition {
        let (patch, frequency, velocity, duration, cooldown, priority, pitch, velocity_variation) =
            match self {
                Self::Footstep => (FmPatch::bass(), 95.0, 0.2, 4, 9, 0, 1.5, 0.18),
                Self::Land => (FmPatch::bass(), 70.0, 0.42, 8, 5, 1, 0.8, 0.12),
                Self::Jump => (FmPatch::lead(), 310.0, 0.4, 13, 5, 1, 0.7, 0.08),
                Self::MarksmanAttack => (FmPatch::lead(), 920.0, 0.58, 7, 3, 1, 0.35, 0.06),
                Self::MageAttack => (FmPatch::bell(), 520.0, 0.55, 30, 8, 1, 0.5, 0.05),
                Self::BombardierAttack => (FmPatch::bass(), 110.0, 0.68, 18, 7, 1, 0.6, 0.08),
                Self::FighterAttack => (FmPatch::simple(), 185.0, 0.72, 6, 3, 1, 0.9, 0.1),
                Self::RoboticistAttack => (FmPatch::bell(), 760.0, 0.48, 9, 4, 1, 0.45, 0.05),
                Self::GeneralistAttack => (FmPatch::lead(), 480.0, 0.5, 11, 4, 1, 0.5, 0.07),
                Self::Hit => (FmPatch::simple(), 125.0, 0.38, 5, 2, 1, 1.0, 0.12),
                Self::Explosion => (FmPatch::bass(), 52.0, 0.8, 36, 10, 2, 0.8, 0.1),
                Self::Pickup => (FmPatch::bell(), 680.0, 0.48, 26, 6, 2, 0.25, 0.04),
                Self::Equip => (FmPatch::lead(), 340.0, 0.38, 15, 5, 2, 0.2, 0.03),
                Self::Death => (FmPatch::bass(), 82.0, 0.68, 72, 30, 3, 0.3, 0.04),
                Self::Boss => (FmPatch::bell(), 68.0, 0.75, 84, 30, 3, 0.4, 0.05),
                Self::Evacuation => (FmPatch::bell(), 880.0, 0.6, 78, 30, 3, 0.2, 0.03),
                Self::UiMove => (FmPatch::simple(), 330.0, 0.10, 3, 2, 2, 0.0, 0.0),
                Self::UiConfirm => (FmPatch::simple(), 440.0, 0.12, 4, 3, 2, 0.0, 0.0),
                Self::UiCancel => (FmPatch::simple(), 220.0, 0.10, 4, 3, 2, 0.0, 0.0),
            };
        let envelope = match self {
            Self::Footstep => (0.001, 0.035, 0.0, 0.025),
            Self::Land | Self::Hit | Self::FighterAttack => (0.001, 0.055, 0.0, 0.035),
            Self::Explosion | Self::Death | Self::Boss => (0.003, 0.45, 0.12, 0.35),
            Self::Evacuation => (0.008, 0.55, 0.25, 0.45),
            Self::MageAttack | Self::Pickup => (0.002, 0.24, 0.08, 0.18),
            _ => (0.002, 0.09, 0.05, 0.07),
        };
        SoundDefinition {
            patch: one_shot(
                patch,
                Adsr {
                    attack: envelope.0,
                    decay: envelope.1,
                    sustain: envelope.2,
                    release: envelope.3,
                },
            ),
            frequency,
            velocity,
            duration_ticks: duration,
            cooldown_ticks: cooldown,
            priority,
            pitch_variation_semitones: pitch,
            velocity_variation,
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

    pub fn trigger_with_output(
        &mut self,
        sound: GameSound,
        output: &mut AudioOutput,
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

    pub fn tick_with_output(&mut self, output: &mut AudioOutput) -> Result<(), AudioError> {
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

pub fn apply_to_output(output: &mut AudioOutput, command: &SoundCommand) -> Result<(), AudioError> {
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

fn one_shot(mut patch: FmPatch, envelope: Adsr) -> FmPatch {
    for operator in &mut patch.operators {
        operator.envelope = envelope;
    }
    patch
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
