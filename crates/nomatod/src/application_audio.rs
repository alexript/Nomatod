use std::sync::Arc;

use syringa_p::audio::{
    AudioBus, AudioDebugOverlay, AudioOutput, AudioPanelSummary, BusLevels, EffectKind,
    EngineTelemetry, NoteEventConsumer, SequencerNoteEvent, note_event_ring,
};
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
    telemetry: Arc<EngineTelemetry>,
    audio_overlay: AudioDebugOverlay,
    note_event_consumer: NoteEventConsumer,
    note_event_scratch: Vec<SequencerNoteEvent>,
    note_base_samples: u64,
    left_scratch: Vec<f32>,
    right_scratch: Vec<f32>,
}

impl ApplicationAudio {
    pub fn new(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
    ) -> Result<Self, MusicDirectorError> {
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(false);
        let backend = match AudioOutput::new_with_telemetry(16, 1_024, Some(Arc::clone(&telemetry)))
        {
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
        let mut feedback = GameFeedback::new(operator, level_order, settings.clone(), sample_rate)?;
        let (note_producer, note_event_consumer) = note_event_ring(1_024);
        feedback.set_music_note_tap(note_producer);
        let mut audio = Self {
            feedback,
            backend,
            settings: GameSettings::default(),
            sample_rate,
            sample_fraction: 0.0,
            telemetry,
            audio_overlay: AudioDebugOverlay::new(sample_rate, 4.0),
            note_event_consumer,
            note_event_scratch: Vec::with_capacity(512),
            note_base_samples: 0,
            left_scratch: Vec::with_capacity(2_048),
            right_scratch: Vec::with_capacity(2_048),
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
        if self.audio_overlay.is_enabled() {
            self.left_scratch.clear();
            self.right_scratch.clear();
            for frame in stereo[..count * 2].chunks_exact(2) {
                self.left_scratch.push(frame[0]);
                self.right_scratch.push(frame[1]);
            }
            self.note_event_scratch.clear();
            self.note_event_consumer.drain(&mut self.note_event_scratch);
            for event in &mut self.note_event_scratch {
                event.sample_time = event.sample_time.saturating_sub(self.note_base_samples);
            }
            self.audio_overlay
                .push_note_events(&self.note_event_scratch);
            let queue_fill = match &self.backend {
                AudioBackend::Native(output) => {
                    let metrics = output.metrics_snapshot();
                    self.telemetry.metrics.publish(&metrics);
                    output.queue_fill_ratio()
                }
                AudioBackend::Silent => 0.0,
            };
            self.audio_overlay.set_queue_fill_ratio(queue_fill);
            self.audio_overlay.update_from_telemetry(
                &self.telemetry,
                &self.left_scratch,
                &self.right_scratch,
            );
            self.audio_overlay.snapshot.music_bus = BusLevels::from_pcm(&music[..count]);
            self.audio_overlay.snapshot.sfx_bus = BusLevels::from_pcm(&sfx[..count]);
            self.audio_overlay.snapshot.music_voices = self.feedback.music_voice_snapshot();
            self.audio_overlay.snapshot.sfx_voices = self.feedback.sfx_voice_snapshot();
            self.audio_overlay.snapshot.sfx = self.feedback.sfx_engine_snapshot();
            self.audio_overlay.snapshot.sequencer = self.feedback.music_sequencer_snapshot();
        }
    }

    pub fn audio_overlay_mode(&self) -> syringa_p::audio::OverlayMode {
        self.audio_overlay.mode()
    }

    pub fn audio_overlay_enabled(&self) -> bool {
        self.audio_overlay.is_enabled()
    }

    pub fn set_audio_overlay_enabled(&mut self, enabled: bool) {
        self.audio_overlay.set_enabled(enabled);
        self.telemetry.set_enabled(enabled);
        if let AudioBackend::Native(output) = &self.backend {
            output.set_telemetry_enabled(enabled);
        }
        if enabled {
            self.note_base_samples = self.feedback.music_total_samples();
        }
    }

    pub fn toggle_audio_overlay(&mut self) -> bool {
        let next = !self.audio_overlay_enabled();
        self.set_audio_overlay_enabled(next);
        next
    }

    pub fn toggle_audio_overlay_mode(&mut self) {
        self.audio_overlay.toggle_mode();
    }

    pub fn draw_audio_overlay(
        &mut self,
        font: &syringa_p::graphics::text::VectorFont<'_>,
        scene: &mut syringa_p::graphics::vector::Scene,
    ) -> AudioPanelSummary {
        self.audio_overlay.draw_overlay(font, scene)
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

pub fn mix_stereo(
    music: &[f32],
    sfx: &[f32],
    music_volume: f32,
    sfx_volume: f32,
    output: &mut [f32],
) {
    for (index, frame) in output.chunks_exact_mut(2).enumerate() {
        let sample = music[index] * music_volume + sfx[index] * sfx_volume;
        frame[0] = sample;
        frame[1] = sample;
    }
}

pub fn event_sound(event: &VerticalSliceEvent) -> Option<GameSound> {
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

    #[test]
    fn audio_overlay_toggle_draws_live_and_recording_panels_and_disables_cleanly() {
        use syringa_p::audio::OverlayMode;
        use syringa_p::graphics::text::VectorFont;
        use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};

        let font = VectorFont::roboto().unwrap();
        let camera = Camera2 {
            center: VectorPoint::new(12.0, 30.0),
            viewport: VectorPoint::new(1600.0, 900.0),
            world_height: 12.0,
        };
        let mut audio =
            ApplicationAudio::new(&balance_operators()[0], 1, GameSettings::default()).unwrap();
        assert!(!audio.audio_overlay_enabled());

        let mut disabled_scene =
            Scene::new(syringa_p::graphics::Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let disabled = audio.draw_audio_overlay(&font, &mut disabled_scene);
        assert_eq!(disabled.sections_drawn, 0);
        assert_eq!(disabled_scene.commands.len(), 0);

        assert!(audio.toggle_audio_overlay());
        for _ in 0..90 {
            audio.step(0.0, true);
            audio
                .handle_gameplay_event(
                    &crate::vertical_slice::VerticalSliceEvent::ShotFired,
                    Vec2::ZERO,
                )
                .ok();
        }
        let mut live_scene =
            Scene::new(syringa_p::graphics::Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let live = audio.draw_audio_overlay(&font, &mut live_scene);
        assert_eq!(live.sections_drawn, 9, "{live:?}");
        assert!(live_scene.commands.len() > 1000);
        assert!(live_scene.tessellate().is_ok());

        audio.toggle_audio_overlay_mode();
        assert_eq!(audio.audio_overlay.mode(), OverlayMode::Recording);
        audio.audio_overlay.seek_seconds(0.1);
        audio.audio_overlay.zoom(1.5);
        let mut rec_scene =
            Scene::new(syringa_p::graphics::Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let rec = audio.draw_audio_overlay(&font, &mut rec_scene);
        assert_eq!(rec.sections_drawn, 9, "{rec:?}");
        assert!(rec_scene.tessellate().is_ok());

        assert!(!audio.toggle_audio_overlay());
        let mut off_scene =
            Scene::new(syringa_p::graphics::Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let off = audio.draw_audio_overlay(&font, &mut off_scene);
        assert_eq!(off.sections_drawn, 0);
        assert_eq!(off_scene.commands.len(), 0);
    }
}
