use syringa_p::audio::{AudioBus, AudioOutput, EffectKind};
use syringa_p::physics::Vec2;

use crate::audio_sfx::{GameSound, SfxStats};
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
    sample_rate: u32,
    sample_fraction: f64,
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
            sample_rate,
            sample_fraction: 0.0,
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
            if let Err(error) =
                output.set_effect_bypass(AudioBus::Sfx, EffectKind::Distortion, true)
            {
                eprintln!("SFX distortion update failed: {error}");
            }
            for (bus, effect) in [
                (AudioBus::Music, EffectKind::Reverb),
                (AudioBus::Sfx, EffectKind::Delay),
                (AudioBus::Sfx, EffectKind::Distortion),
            ] {
                let amount = settings.preferences.effect_intensity * 0.25;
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
        if let AudioBackend::Native(output) = &mut self.backend {
            if let Err(error) = self.feedback.tick_output(output) {
                eprintln!("SFX cleanup failed: {error}");
            }
        }
        self.stream_audio();
    }

    fn stream_audio(&mut self) {
        let exact_samples = f64::from(self.sample_rate) / 60.0;
        let count = (self.sample_fraction + exact_samples).round() as usize;
        self.sample_fraction += exact_samples - count as f64;
        let mut music = [0.0_f32; 2_048];
        let mut sfx = [0.0_f32; 2_048];
        self.feedback
            .render_audio_buses(&mut music[..count], &mut sfx[..count]);
        let music_volume = self.settings.preferences.music_volume;
        let sfx_volume = self.settings.preferences.sfx_volume;
        let mut stereo = [0.0_f32; 4_096];
        mix_stereo(
            &music[..count],
            &sfx[..count],
            music_volume,
            sfx_volume,
            &mut stereo[..count * 2],
        );
        if let AudioBackend::Native(output) = &mut self.backend {
            if let Err(error) = output.queue_samples(&stereo[..count * 2]) {
                eprintln!("Music streaming failed: {error}");
            }
        }
    }

    pub fn render_audio(&mut self, output: &mut [f32]) {
        self.feedback.render_audio(output);
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn music_total_samples(&self) -> u64 {
        self.feedback.music_total_samples()
    }

    pub fn sfx_stats(&self) -> SfxStats {
        self.feedback.sfx_stats()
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
            if let Err(error) = self.feedback.trigger_output(sound, output) {
                eprintln!("Sound playback failed: {error}");
            }
        }
    }
}

fn mix_stereo(music: &[f32], sfx: &[f32], music_volume: f32, sfx_volume: f32, output: &mut [f32]) {
    for (index, frame) in output.chunks_exact_mut(2).enumerate() {
        let sample = music[index] * music_volume + sfx[index] * sfx_volume;
        frame[0] = sample;
        frame[1] = sample;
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

#[cfg(test)]
mod tests {
    use crate::campaign_balance::balance_operators;

    use super::*;

    #[test]
    fn menu_sfx_expire_instead_of_humming() {
        let mut audio =
            ApplicationAudio::new(&balance_operators()[0], 0, GameSettings::default()).unwrap();
        audio.handle_menu_event(&MenuEvent::SettingsOpened);
        for _ in 0..20 {
            audio.step(0.0, true);
        }
        assert!(audio.sfx_stats().expired >= 1);
    }

    #[test]
    fn mono_music_is_duplicated_to_both_stereo_channels() {
        let music = [0.1, 0.2];
        let sfx = [0.0, 0.0];
        let mut output = [0.0; 4];
        mix_stereo(&music, &sfx, 0.5, 0.0, &mut output);
        assert_eq!(output, [0.05, 0.05, 0.1, 0.1]);
    }

    #[test]
    fn streaming_advances_music_at_native_sample_rate() {
        let mut audio =
            ApplicationAudio::new(&balance_operators()[0], 0, GameSettings::default()).unwrap();
        for _ in 0..60 {
            audio.step(0.0, true);
        }
        assert_eq!(audio.music_total_samples(), u64::from(audio.sample_rate));
        let mut samples = [0.0_f32; 960];
        audio.render_audio(&mut samples);
        assert!(samples.iter().all(|sample| sample.is_finite()));
        assert!(samples.iter().any(|sample| sample.abs() > 0.0001));
    }
}
