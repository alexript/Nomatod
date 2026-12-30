use syringa_p::audio::{AudioBus, AudioOutput, EffectKind};
use syringa_p::physics::Vec2;

use crate::audio_sfx::GameSound;
use crate::campaign_music::MusicCue;
use crate::content::{Operator, OperatorRole};
use crate::feedback::GameFeedback;
use crate::menu::MenuEvent;
use crate::music_director::MusicDirectorError;
use crate::settings::GameSettings;
use crate::vertical_slice::VerticalSliceEvent;

enum AudioBackend {
    Native(AudioOutput),
    Silent,
}

pub struct ApplicationAudio {
    feedback: GameFeedback,
    backend: AudioBackend,
    settings: GameSettings,
}

impl ApplicationAudio {
    pub fn new(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
    ) -> Result<Self, MusicDirectorError> {
        let backend = match AudioOutput::new(16, 1_024) {
            Ok(output) => AudioBackend::Native(output),
            Err(error) => {
                eprintln!("Audio output is unavailable; continuing silently: {error}");
                AudioBackend::Silent
            }
        };
        let sample_rate = match &backend {
            AudioBackend::Native(output) => output.info().sample_rate,
            AudioBackend::Silent => 48_000,
        };
        let feedback = GameFeedback::new(operator, level_order, settings.clone(), sample_rate)?;
        let mut audio = Self {
            feedback,
            backend,
            settings: GameSettings::default(),
        };
        audio.apply_settings(settings);
        Ok(audio)
    }

    pub fn apply_settings(&mut self, settings: GameSettings) {
        if self.settings == settings {
            return;
        }
        self.settings = settings.clone();
        self.feedback.apply_settings(settings.clone());
        if let AudioBackend::Native(output) = &mut self.backend {
            if let Err(error) = output.set_music_volume(settings.preferences.music_volume) {
                eprintln!("Music volume update failed: {error}");
            }
            if let Err(error) = output.set_sfx_volume(settings.preferences.sfx_volume) {
                eprintln!("SFX volume update failed: {error}");
            }
            for (bus, effect) in [
                (AudioBus::Music, EffectKind::Reverb),
                (AudioBus::Sfx, EffectKind::Delay),
                (AudioBus::Sfx, EffectKind::Distortion),
            ] {
                let amount = settings.preferences.effect_intensity;
                if let Err(error) = output.set_effect_send(bus, effect, amount) {
                    eprintln!("Audio effect update failed: {error}");
                }
            }
        }
    }

    pub fn handle_menu_event(&mut self, event: &MenuEvent) {
        match event {
            MenuEvent::Paused => {
                self.play_sound(GameSound::UiCancel);
                if let AudioBackend::Native(output) = &mut self.backend {
                    if let Err(error) = output.pause() {
                        eprintln!("Audio pause failed: {error}");
                    }
                }
            }
            MenuEvent::Resumed => {
                if let AudioBackend::Native(output) = &mut self.backend {
                    if let Err(error) = output.resume() {
                        eprintln!("Audio resume failed: {error}");
                    }
                }
                self.play_sound(GameSound::UiConfirm);
            }
            MenuEvent::Started | MenuEvent::Continued | MenuEvent::CampaignStateChanged(_) => {
                self.play_sound(GameSound::UiConfirm);
            }
            MenuEvent::RestartAttempt | MenuEvent::ExitRequested => {
                self.play_sound(GameSound::UiCancel);
            }
            MenuEvent::SettingsOpened => self.play_sound(GameSound::UiConfirm),
            MenuEvent::SettingsClosed => self.play_sound(GameSound::UiCancel),
            MenuEvent::EquipmentOpened => self.play_sound(GameSound::Equip),
            MenuEvent::EquipmentClosed => self.play_sound(GameSound::UiCancel),
        }
    }

    pub fn handle_gameplay_event(
        &mut self,
        event: &VerticalSliceEvent,
        position: Vec2,
    ) -> Result<(), MusicDirectorError> {
        self.feedback.handle_event(event, position)?;
        if let Some(sound) = event_sound(event) {
            self.play_sound(sound);
        }
        Ok(())
    }

    pub fn step(&mut self, speed: f32, grounded: bool) {
        self.feedback.step(speed, grounded, 1.0 / 60.0);
    }

    pub fn render_audio(&mut self, output: &mut [f32]) {
        self.feedback.render_audio(output);
    }

    pub fn music_cue(&self) -> MusicCue {
        self.feedback.music_cue()
    }

    pub fn pending_music_cue(&self) -> Option<MusicCue> {
        self.feedback.pending_music_cue()
    }

    pub fn has_native_output(&self) -> bool {
        matches!(self.backend, AudioBackend::Native(_))
    }

    pub fn is_paused(&self) -> bool {
        match &self.backend {
            AudioBackend::Native(output) => output.is_paused(),
            AudioBackend::Silent => false,
        }
    }

    pub fn stream_errors(&self) -> u64 {
        match &self.backend {
            AudioBackend::Native(output) => output.stream_errors(),
            AudioBackend::Silent => 0,
        }
    }

    fn play_sound(&mut self, sound: GameSound) {
        if let AudioBackend::Native(output) = &mut self.backend {
            let definition = sound.definition();
            if let Err(error) =
                output.start_fm_patch(definition.patch, definition.frequency, definition.velocity)
            {
                eprintln!("Sound playback failed: {error}");
            }
        }
    }
}

fn event_sound(event: &VerticalSliceEvent) -> Option<GameSound> {
    match event {
        VerticalSliceEvent::ShotFired => Some(GameSound::Hit),
        VerticalSliceEvent::SpecialUsed(role) => Some(match role {
            OperatorRole::Marksman => GameSound::MarksmanAttack,
            OperatorRole::Mage => GameSound::MageAttack,
            OperatorRole::Bombardier => GameSound::BombardierAttack,
            OperatorRole::Fighter => GameSound::FighterAttack,
            OperatorRole::Roboticist => GameSound::RoboticistAttack,
            OperatorRole::General => GameSound::GeneralistAttack,
        }),
        VerticalSliceEvent::WeaponChanged(_) | VerticalSliceEvent::ArtifactEquipped(_) => {
            Some(GameSound::Equip)
        }
        VerticalSliceEvent::ArtifactPickedUp(_) => Some(GameSound::Pickup),
        VerticalSliceEvent::CheckpointActivated(_) => Some(GameSound::UiConfirm),
        VerticalSliceEvent::BossEngaged(_) => Some(GameSound::Boss),
        VerticalSliceEvent::EnemyDamaged(_) | VerticalSliceEvent::PlayerDamaged(_) => {
            Some(GameSound::Hit)
        }
        VerticalSliceEvent::EnemyDefeated(_) => Some(GameSound::Explosion),
        VerticalSliceEvent::PlayerDied(_) => Some(GameSound::Death),
        VerticalSliceEvent::AttemptRestarted(_) => Some(GameSound::UiCancel),
        VerticalSliceEvent::Evacuated => Some(GameSound::Evacuation),
    }
}
