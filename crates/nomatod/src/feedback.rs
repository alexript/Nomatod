use syringa_p::audio::{
    AudioError, FmSynth, NoteEventProducer, SequencerSnapshot, SfxEngineSnapshot, VoiceKind,
    VoiceSnapshot,
};
use syringa_p::graphics::camera::GameCamera;
use syringa_p::graphics::shadows::{ShadowSettings, draw_dynamic_shadow};
use syringa_p::graphics::vector::{Scene, Transform2};
use syringa_p::particles::{
    EffectProfile, ParticleBudget, ParticleEmission, ParticleSpace, ParticleSystem,
};
use syringa_p::physics::{Aabb, Vec2};

use crate::audio_sfx::{GameSound, SfxDirector, SfxOutput, SfxStats};
use crate::campaign_music::MusicCue;
use crate::character_animation::{
    CharacterAnimation, CharacterAnimationState, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::{Operator, OperatorRole};
use crate::music_director::{MusicDirector, MusicDirectorError};
use crate::settings::GameSettings;
use crate::vertical_slice::VerticalSliceEvent;

#[derive(Debug)]
pub struct GameFeedback {
    settings: GameSettings,
    level_order: u32,
    role: OperatorRole,
    animation: CharacterAnimation,
    particles: ParticleSystem,
    sfx: SfxDirector,
    synth: FmSynth,
    music: MusicDirector,
    external_sfx_output: bool,
    attack_ticks: u16,
    hit_ticks: u16,
}

impl GameFeedback {
    pub fn new(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
        sample_rate: u32,
    ) -> Result<Self, MusicDirectorError> {
        let cue = if level_order == 0 {
            MusicCue::Menu
        } else {
            MusicCue::Level(level_order)
        };
        let mut particles = ParticleSystem::new(0xfeed, ParticleBudget::default());
        particles.set_intensity(settings.preferences.effect_intensity);
        let mut synth = FmSynth::new(4, sample_rate);
        synth.set_telemetry(VoiceKind::Sfx, None);
        Ok(Self {
            settings,
            level_order,
            role: operator.role,
            animation: CharacterAnimation::new(OperatorAnimationProfile::for_gait(
                operator.movement.gait,
            )),
            particles,
            sfx: SfxDirector::new(4, 0x5eed),
            synth,
            music: MusicDirector::new(cue, sample_rate)?,
            external_sfx_output: false,
            attack_ticks: 0,
            hit_ticks: 0,
        })
    }

    pub fn set_external_sfx_output(&mut self, external: bool) {
        self.external_sfx_output = external;
    }

    pub fn handle_event(
        &mut self,
        event: &VerticalSliceEvent,
        position: Vec2,
    ) -> Result<GameSound, MusicDirectorError> {
        let (sound, profile, space) = match event {
            VerticalSliceEvent::ShotFired | VerticalSliceEvent::SpecialUsed(_) => {
                self.attack_ticks = 6;
                (
                    attack_sound(self.role),
                    EffectProfile::Shot,
                    ParticleSpace::World,
                )
            }
            VerticalSliceEvent::ArtifactPickedUp(_) => {
                (GameSound::Pickup, EffectProfile::Hit, ParticleSpace::World)
            }
            VerticalSliceEvent::WeaponChanged(_) | VerticalSliceEvent::ArtifactEquipped(_) => {
                (GameSound::Equip, EffectProfile::Ambient, ParticleSpace::Ui)
            }
            VerticalSliceEvent::CheckpointActivated(_) => (
                GameSound::UiConfirm,
                EffectProfile::Telegraph,
                ParticleSpace::World,
            ),
            VerticalSliceEvent::BossEngaged(_) => {
                self.music.set_cue(MusicCue::Boss)?;
                (
                    GameSound::Boss,
                    EffectProfile::Telegraph,
                    ParticleSpace::World,
                )
            }
            VerticalSliceEvent::EnemyDamaged(_) | VerticalSliceEvent::PlayerDamaged(_) => {
                if matches!(event, VerticalSliceEvent::PlayerDamaged(_)) {
                    self.hit_ticks = 8;
                }
                (GameSound::Hit, EffectProfile::Hit, ParticleSpace::World)
            }
            VerticalSliceEvent::EnemyDefeated(id) if id.0.starts_with("enemy.boss") => (
                GameSound::Boss,
                EffectProfile::Explosion,
                ParticleSpace::World,
            ),
            VerticalSliceEvent::EnemyDefeated(_) => (
                GameSound::Explosion,
                EffectProfile::Explosion,
                ParticleSpace::World,
            ),
            VerticalSliceEvent::PlayerDied(_) => {
                self.hit_ticks = 12;
                (
                    GameSound::Death,
                    EffectProfile::Explosion,
                    ParticleSpace::World,
                )
            }
            VerticalSliceEvent::AttemptRestarted(_) => {
                self.particles.clear();
                self.music.set_cue(MusicCue::Level(self.level_order))?;
                (
                    GameSound::UiCancel,
                    EffectProfile::Ambient,
                    ParticleSpace::Ui,
                )
            }
            VerticalSliceEvent::Evacuated => {
                self.music.set_cue(MusicCue::Evacuation)?;
                (
                    GameSound::Evacuation,
                    EffectProfile::Telegraph,
                    ParticleSpace::Ui,
                )
            }
        };
        if !self.external_sfx_output {
            self.sfx.trigger_with_synth(sound, &mut self.synth);
        }
        self.particles
            .emit(ParticleEmission::new(profile, space, position));
        Ok(sound)
    }

    pub fn apply_settings(&mut self, settings: GameSettings) {
        self.particles
            .set_intensity(settings.preferences.effect_intensity);
        self.settings = settings;
    }

    pub fn step(&mut self, speed: f32, grounded: bool, fixed_dt: f32) {
        self.attack_ticks = self.attack_ticks.saturating_sub(1);
        self.hit_ticks = self.hit_ticks.saturating_sub(1);
        self.animation.update(CharacterVisualState {
            speed,
            grounded,
            attacking: self.attack_ticks > 0,
            hit: self.hit_ticks > 0,
        });
        self.animation.step();
        self.particles.step(fixed_dt);
        if !self.external_sfx_output {
            self.sfx.tick_with_synth(&mut self.synth);
        }
    }

    pub fn trigger_output<O: SfxOutput>(
        &mut self,
        sound: GameSound,
        output: &mut O,
    ) -> Result<(), AudioError> {
        self.sfx.trigger_with_output(sound, output).map(|_| ())
    }

    pub fn tick_output<O: SfxOutput>(&mut self, output: &mut O) -> Result<(), AudioError> {
        self.sfx.tick_with_output(output)
    }

    pub fn render_music(&mut self, output: &mut [f32]) {
        self.music.render(output);
        for sample in output {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }

    pub fn render_audio(&mut self, output: &mut [f32]) {
        self.music.render(output);
        self.synth.mix_into(output);
        for sample in output {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }

    pub fn render_audio_buses(&mut self, music: &mut [f32], sfx: &mut [f32]) {
        self.music.render(music);
        self.synth.mix_into(sfx);
        for sample in music {
            *sample = sample.clamp(-1.0, 1.0);
        }
        for sample in sfx {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }

    pub fn render(
        &mut self,
        scene: &mut Scene,
        camera: &mut GameCamera,
        root: Transform2,
        body: Aabb,
    ) {
        self.settings
            .apply_visuals(scene, &mut self.particles, camera);
        draw_dynamic_shadow(
            scene,
            body,
            1.0,
            ShadowSettings::default(),
            self.settings.preferences.effect_intensity,
        );
        self.animation.draw(scene, root);
        self.particles.draw(scene);
    }

    pub fn animation_state(&self) -> CharacterAnimationState {
        self.animation.state()
    }

    pub fn particle_count(&self, space: ParticleSpace) -> usize {
        self.particles.len(space)
    }

    pub fn set_music_note_tap(&mut self, producer: NoteEventProducer) {
        self.music.set_note_event_tap(producer);
    }

    pub fn music_voice_snapshot(&self) -> VoiceSnapshot {
        self.music.voice_snapshot()
    }

    pub fn music_sequencer_snapshot(&self) -> SequencerSnapshot {
        self.music.sequencer_snapshot()
    }

    pub fn sfx_voice_snapshot(&self) -> VoiceSnapshot {
        self.synth.voice_snapshot()
    }

    pub fn sfx_engine_snapshot(&self) -> SfxEngineSnapshot {
        self.sfx.engine_snapshot()
    }

    pub fn sfx_stats(&self) -> SfxStats {
        self.sfx.stats()
    }

    pub fn music_cue(&self) -> MusicCue {
        self.music.cue()
    }

    pub fn pending_music_cue(&self) -> Option<MusicCue> {
        self.music.pending_cue()
    }

    pub fn music_marker(&self) -> Option<u16> {
        self.music.last_marker()
    }

    pub fn music_id(&self) -> &crate::content::Id {
        self.music.music_id()
    }

    pub fn music_total_samples(&self) -> u64 {
        self.music.total_samples()
    }

    pub fn music_sample_for_tick(&self, tick: u32) -> u64 {
        self.music.sample_for_tick(tick)
    }

    pub fn music_current_loop_samples(&self) -> u64 {
        self.music.current_loop_samples()
    }
}

pub fn attack_sound(role: OperatorRole) -> GameSound {
    match role {
        OperatorRole::Marksman => GameSound::MarksmanAttack,
        OperatorRole::Mage => GameSound::MageAttack,
        OperatorRole::Bombardier => GameSound::BombardierAttack,
        OperatorRole::Fighter => GameSound::FighterAttack,
        OperatorRole::Roboticist => GameSound::RoboticistAttack,
        OperatorRole::General => GameSound::GeneralistAttack,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use syringa_p::audio::{FmNoteId, FmPatch};
    use syringa_p::graphics::Color;
    use syringa_p::graphics::camera::CameraParameters;
    use syringa_p::graphics::vector::{Camera2, VectorPoint};

    use crate::campaign_balance::balance_operators;
    use crate::content::Id;
    use crate::settings::EffectQuality;

    use super::*;

    #[derive(Default)]
    struct RecordingSfxOutput {
        started: Vec<FmNoteId>,
        stopped: Vec<FmNoteId>,
    }

    impl SfxOutput for RecordingSfxOutput {
        fn start_fm_patch_with_id(
            &mut self,
            id: FmNoteId,
            _patch: FmPatch,
            _frequency: f32,
            _velocity: f32,
        ) -> Result<(), AudioError> {
            self.started.push(id);
            Ok(())
        }

        fn stop_fm(&mut self, id: FmNoteId) -> Result<(), AudioError> {
            self.stopped.push(id);
            Ok(())
        }
    }

    #[test]
    fn external_sfx_event_runs_once_and_expires_after_exact_duration() {
        let operator = balance_operators().remove(0);
        let mut feedback =
            GameFeedback::new(&operator, 1, GameSettings::default(), 48_000).unwrap();
        feedback.set_external_sfx_output(true);
        let mut output = RecordingSfxOutput::default();

        let sound = feedback
            .handle_event(&VerticalSliceEvent::ShotFired, Vec2::ZERO)
            .unwrap();
        assert_eq!(sound, attack_sound(operator.role));
        feedback.trigger_output(sound, &mut output).unwrap();
        assert_eq!(output.started.len(), 1);
        assert_eq!(feedback.sfx_stats().triggered, 1);
        assert_eq!(feedback.sfx_voice_snapshot().active_voices, 0);

        let duration = sound.definition().duration_ticks;
        for _ in 1..duration {
            feedback.step(0.0, true, 1.0 / 60.0);
            feedback.tick_output(&mut output).unwrap();
        }
        assert_eq!(feedback.sfx_stats().expired, 0);
        assert!(output.stopped.is_empty());
        feedback.step(0.0, true, 1.0 / 60.0);
        feedback.tick_output(&mut output).unwrap();
        assert_eq!(feedback.sfx_stats().expired, 1);
        assert_eq!(output.stopped, output.started);
        assert_eq!(feedback.sfx_voice_snapshot().active_voices, 0);
    }

    #[test]
    fn all_specializations_have_distinct_attack_sound_and_feedback() {
        let sounds: BTreeSet<_> = balance_operators()
            .iter()
            .map(|operator| attack_sound(operator.role))
            .collect();
        assert_eq!(sounds.len(), 6);
        for operator in balance_operators() {
            let mut feedback =
                GameFeedback::new(&operator, 1, GameSettings::default(), 48_000).unwrap();
            feedback
                .handle_event(&VerticalSliceEvent::ShotFired, Vec2::new(1.0, 1.0))
                .unwrap();
            assert_eq!(feedback.sfx_stats().triggered, 1);
            assert!(feedback.particle_count(ParticleSpace::World) > 0);
            feedback.step(1.0, true, 1.0 / 60.0);
            assert_eq!(feedback.animation_state(), CharacterAnimationState::Attack);
            let mut audio = vec![0.0; 512];
            feedback.render_audio(&mut audio);
            assert!(audio.iter().any(|sample| sample.abs() > 0.0));
            assert!(audio.iter().all(|sample| sample.is_finite()));
        }
    }

    #[test]
    fn zero_intensity_preserves_telegraphs_music_and_vector_geometry() {
        let operator = balance_operators().remove(0);
        let mut settings = GameSettings::default();
        settings.preferences.effect_intensity = 0.0;
        settings.preferences.effect_quality = EffectQuality::Low;
        let mut feedback = GameFeedback::new(&operator, 2, settings, 48_000).unwrap();
        feedback
            .handle_event(
                &VerticalSliceEvent::BossEngaged(Id("enemy.boss_relay_warden".to_owned())),
                Vec2::new(18.0, 1.0),
            )
            .unwrap();
        assert_eq!(feedback.pending_music_cue(), Some(MusicCue::Boss));
        assert_eq!(feedback.particle_count(ParticleSpace::World), 16);
        feedback
            .handle_event(&VerticalSliceEvent::ShotFired, Vec2::new(18.0, 1.0))
            .unwrap();
        assert_eq!(feedback.particle_count(ParticleSpace::World), 16);
        let samples = feedback.music.current_loop_samples() as usize + 137;
        let mut audio = vec![0.0; samples];
        feedback.render_audio(&mut audio);
        assert_eq!(feedback.music_cue(), MusicCue::Boss);
        assert_eq!(feedback.music_marker(), Some(1));

        feedback
            .handle_event(&VerticalSliceEvent::Evacuated, Vec2::new(21.0, 1.0))
            .unwrap();
        let samples = feedback.music.current_loop_samples() as usize + 137;
        feedback.render_audio(&mut vec![0.0; samples]);
        assert_eq!(feedback.music_cue(), MusicCue::Evacuation);
        assert_eq!(feedback.music_marker(), Some(2));

        let mut scene = Scene::new(
            Color::rgba(0.043, 0.063, 0.094, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(900.0, 600.0),
                world_height: 12.0,
            },
        );
        let mut camera = GameCamera::new(
            Aabb::new(Vec2::new(-10.0, -10.0), Vec2::new(10.0, 10.0)),
            Vec2::new(900.0, 600.0),
            CameraParameters::default(),
            1,
        );
        feedback.render(
            &mut scene,
            &mut camera,
            Transform2::IDENTITY,
            Aabb::new(Vec2::ZERO, Vec2::new(1.0, 2.0)),
        );
        assert!(!scene.tessellate().unwrap().indices.is_empty());
    }
}
