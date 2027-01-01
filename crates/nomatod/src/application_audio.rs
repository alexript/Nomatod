mod native;

use std::sync::Arc;

use syringa_p::audio::{
    AudioDebugOverlay, AudioOutput, AudioPanelSummary, AudioStreamOptions, BusLevels,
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
pub use native::NativeAudioSnapshot;
use native::{NativeApplicationAudio, NativeAudioCommand};

enum AudioBackend {
    Native(Box<NativeApplicationAudio>),
    Silent,
}

pub struct ApplicationAudio {
    feedback: GameFeedback,
    backend: AudioBackend,
    settings: GameSettings,
    sample_rate: u32,
    silent_sample_fraction: f64,
    telemetry: Arc<EngineTelemetry>,
    audio_overlay: AudioDebugOverlay,
    note_event_consumer: NoteEventConsumer,
    note_event_scratch: Vec<SequencerNoteEvent>,
    note_base_samples: u64,
    left_scratch: Vec<f32>,
    right_scratch: Vec<f32>,
    pump_music: Vec<f32>,
    pump_sfx: Vec<f32>,
    pump_interleaved: Vec<f32>,
    pump_queue_errors: u64,
    window_start_pending: bool,
    paused: bool,
    music_generation: u64,
}

impl ApplicationAudio {
    pub fn new(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
    ) -> Result<Self, MusicDirectorError> {
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(false);
        let backend = match AudioOutput::new_with_options(
            AudioStreamOptions {
                max_voices: 16,
                command_capacity: 1_024,
                pcm_capacity_samples: 131_072,
                prebuffer_frames: 19_200,
                target_fill_frames: 24_000,
                start_paused: true,
                ..AudioStreamOptions::default()
            },
            Some(Arc::clone(&telemetry)),
        ) {
            Ok(output) => match NativeApplicationAudio::new(
                operator,
                level_order,
                settings.clone(),
                output,
                Arc::clone(&telemetry),
            ) {
                Ok(native) => AudioBackend::Native(Box::new(native)),
                Err(error) => {
                    eprintln!("Audio worker is unavailable; continuing silently: {error}");
                    AudioBackend::Silent
                }
            },
            Err(error) => {
                eprintln!("Audio output is unavailable; continuing silently: {error}");
                AudioBackend::Silent
            }
        };
        Self::with_backend(operator, level_order, settings, backend, telemetry)
    }

    /// Creates the deterministic offline path without opening an audio device.
    pub fn new_silent(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
    ) -> Result<Self, MusicDirectorError> {
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(false);
        Self::with_backend(
            operator,
            level_order,
            settings,
            AudioBackend::Silent,
            telemetry,
        )
    }

    fn with_backend(
        operator: &Operator,
        level_order: u32,
        settings: GameSettings,
        backend: AudioBackend,
        telemetry: Arc<EngineTelemetry>,
    ) -> Result<Self, MusicDirectorError> {
        let (sample_rate, channels) = match &backend {
            AudioBackend::Native(native) => {
                let info = &native.latest().expect("primed native snapshot").info;
                (info.sample_rate, usize::from(info.channels))
            }
            AudioBackend::Silent => (48_000, 2),
        };
        let max_pump_frames = (sample_rate as usize / 20).max(128);
        let mut feedback = GameFeedback::new(operator, level_order, settings.clone(), sample_rate)?;
        feedback.set_external_sfx_output(matches!(&backend, AudioBackend::Native(_)));
        let (note_producer, note_event_consumer) = note_event_ring(1_024);
        feedback.set_music_note_tap(note_producer);
        let window_start_pending = matches!(
            &backend,
            AudioBackend::Native(native)
                if native.latest().is_some_and(|snapshot| snapshot.paused)
        );
        let mut audio = Self {
            feedback,
            backend,
            settings: GameSettings::default(),
            sample_rate,
            silent_sample_fraction: 0.0,
            telemetry,
            audio_overlay: AudioDebugOverlay::new(sample_rate, 4.0),
            note_event_consumer,
            note_event_scratch: Vec::with_capacity(512),
            note_base_samples: 0,
            left_scratch: Vec::with_capacity(max_pump_frames),
            right_scratch: Vec::with_capacity(max_pump_frames),
            pump_music: vec![0.0; max_pump_frames],
            pump_sfx: vec![0.0; max_pump_frames],
            pump_interleaved: vec![0.0; max_pump_frames * channels],
            pump_queue_errors: 0,
            paused: window_start_pending,
            window_start_pending,
            music_generation: 0,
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
        if let AudioBackend::Native(native) = &mut self.backend
            && let Err(error) = native.send(NativeAudioCommand::ApplySettings(settings))
        {
            eprintln!("Audio settings update failed: {error}");
        }
    }

    pub fn handle_menu_event(&mut self, event: &MenuEvent) {
        match event {
            MenuEvent::Paused => self.paused = true,
            MenuEvent::Resumed => self.paused = false,
            _ => {}
        }
        if let AudioBackend::Native(native) = &mut self.backend
            && let Err(error) = native.send(NativeAudioCommand::Menu(*event))
        {
            eprintln!("Menu audio command failed: {error}");
        }
    }

    pub fn handle_gameplay_event(
        &mut self,
        event: &VerticalSliceEvent,
        position: Vec2,
    ) -> Result<(), MusicDirectorError> {
        self.feedback.handle_event(event, position)?;
        if let AudioBackend::Native(native) = &mut self.backend {
            self.music_generation = self.music_generation.wrapping_add(1);
            if let Err(error) = native.send(NativeAudioCommand::GameplayEvent {
                event: event.clone(),
                position,
                generation: self.music_generation,
            }) {
                eprintln!("Gameplay audio command failed: {error}");
            }
        }
        Ok(())
    }

    pub fn step(&mut self, speed: f32, grounded: bool) {
        self.feedback.step(speed, grounded, 1.0 / 60.0);
        if let AudioBackend::Native(native) = &mut self.backend
            && let Err(error) = native.send(NativeAudioCommand::Step { speed, grounded })
        {
            eprintln!("Audio step command failed: {error}");
        }
        self.pump_audio();
    }

    pub fn pump_audio(&mut self) {
        let count;
        let channels = 2;
        match &mut self.backend {
            AudioBackend::Native(native) => {
                native.poll();
                let measurements = native
                    .latest()
                    .map(|snapshot| (snapshot.metrics, snapshot.queue_fill_ratio));
                let overlay = native.take_overlay();
                if let Some((metrics, queue_fill_ratio)) = measurements {
                    self.update_native_overlay(metrics, queue_fill_ratio, overlay.as_ref());
                }
                return;
            }
            AudioBackend::Silent => {
                let exact_samples = f64::from(self.sample_rate) / 60.0;
                count = (self.silent_sample_fraction + exact_samples).round() as usize;
                self.silent_sample_fraction += exact_samples - count as f64;
                self.feedback
                    .render_audio_buses(&mut self.pump_music[..count], &mut self.pump_sfx[..count]);
                mix_stereo(
                    &self.pump_music[..count],
                    &self.pump_sfx[..count],
                    self.settings.preferences.music_volume,
                    self.settings.preferences.sfx_volume,
                    &mut self.pump_interleaved[..count * channels],
                );
            }
        }
        self.update_audio_overlay(count, channels);
    }

    fn update_native_overlay(
        &mut self,
        metrics: syringa_p::audio::OutputMetricsSnapshot,
        queue_fill_ratio: f32,
        overlay: Option<&native::NativeOverlayFrame>,
    ) {
        self.telemetry.metrics.publish(&metrics);
        self.audio_overlay.set_queue_fill_ratio(queue_fill_ratio);
        if !self.audio_overlay.is_enabled() {
            return;
        }
        let Some(frame) = overlay else {
            return;
        };
        self.audio_overlay.push_note_events(&frame.note_events);
        self.audio_overlay
            .update_from_telemetry(&self.telemetry, &frame.left, &frame.right);
        self.audio_overlay.snapshot.music_bus = BusLevels::from_pcm(&frame.music);
        self.audio_overlay.snapshot.sfx_bus = BusLevels::from_pcm(&frame.sfx_pcm);
        self.audio_overlay.snapshot.music_voices = frame.music_voices;
        self.audio_overlay.snapshot.sfx_voices = frame.sfx_voices;
        self.audio_overlay.snapshot.sfx = frame.sfx_engine;
        self.audio_overlay.snapshot.sequencer = frame.sequencer;
    }

    fn update_audio_overlay(&mut self, count: usize, channels: usize) {
        if !self.audio_overlay.is_enabled() {
            return;
        }
        self.left_scratch.clear();
        self.right_scratch.clear();
        for frame in self.pump_interleaved[..count * channels].chunks_exact(channels) {
            self.left_scratch.push(frame[0]);
            self.right_scratch
                .push(frame.get(1).copied().unwrap_or(frame[0]));
        }
        self.note_event_scratch.clear();
        self.note_event_consumer.drain(&mut self.note_event_scratch);
        for event in &mut self.note_event_scratch {
            event.sample_time = event.sample_time.saturating_sub(self.note_base_samples);
        }
        self.audio_overlay
            .push_note_events(&self.note_event_scratch);
        let queue_fill = match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| {
                    self.telemetry.metrics.publish(&snapshot.metrics);
                    snapshot.queue_fill_ratio
                })
                .unwrap_or(0.0),
            AudioBackend::Silent => 0.0,
        };
        self.audio_overlay.set_queue_fill_ratio(queue_fill);
        self.audio_overlay.update_from_telemetry(
            &self.telemetry,
            &self.left_scratch,
            &self.right_scratch,
        );
        self.audio_overlay.snapshot.music_bus = BusLevels::from_pcm(&self.pump_music[..count]);
        self.audio_overlay.snapshot.sfx_bus = BusLevels::from_pcm(&self.pump_sfx[..count]);
        self.audio_overlay.snapshot.music_voices = self.feedback.music_voice_snapshot();
        self.audio_overlay.snapshot.sfx_voices = self.feedback.sfx_voice_snapshot();
        self.audio_overlay.snapshot.sfx = self.feedback.sfx_engine_snapshot();
        self.audio_overlay.snapshot.sequencer = self.feedback.music_sequencer_snapshot();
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
        if let AudioBackend::Native(native) = &mut self.backend
            && let Err(error) = native.send(NativeAudioCommand::SetOverlayEnabled(enabled))
        {
            eprintln!("Audio overlay command failed: {error}");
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
        match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| snapshot.music_total_samples)
                .unwrap_or_else(|| self.feedback.music_total_samples()),
            AudioBackend::Silent => self.feedback.music_total_samples(),
        }
    }

    pub fn sfx_stats(&self) -> SfxStats {
        match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| snapshot.sfx_stats)
                .unwrap_or_else(|| self.feedback.sfx_stats()),
            AudioBackend::Silent => self.feedback.sfx_stats(),
        }
    }

    pub fn music_cue(&self) -> MusicCue {
        match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| snapshot.music_cue)
                .unwrap_or_else(|| self.feedback.music_cue()),
            AudioBackend::Silent => self.feedback.music_cue(),
        }
    }

    pub fn pending_music_cue(&self) -> Option<MusicCue> {
        match &self.backend {
            AudioBackend::Native(native) => match native.latest() {
                Some(snapshot) if snapshot.music_generation == self.music_generation => {
                    snapshot.pending_music_cue
                }
                _ => self.feedback.pending_music_cue(),
            },
            AudioBackend::Silent => self.feedback.pending_music_cue(),
        }
    }

    pub fn has_native_output(&self) -> bool {
        matches!(self.backend, AudioBackend::Native(_))
    }

    pub fn native_info(&self) -> Option<&syringa_p::audio::AudioStreamInfo> {
        match &self.backend {
            AudioBackend::Native(native) => native.latest().map(|snapshot| &snapshot.info),
            AudioBackend::Silent => None,
        }
    }

    pub fn refresh_native_snapshot(&mut self) -> Result<Option<NativeAudioSnapshot>, String> {
        match &mut self.backend {
            AudioBackend::Native(native) => native.request_snapshot().map(Some),
            AudioBackend::Silent => Ok(None),
        }
    }

    pub fn native_set_tap_enabled(&mut self, enabled: bool) -> Result<(), String> {
        match &mut self.backend {
            AudioBackend::Native(native) => native.set_tap_enabled(enabled),
            AudioBackend::Silent => Ok(()),
        }
    }

    pub fn native_drain_tap(
        &mut self,
        source: syringa_p::audio::TapSource,
        output: &mut Vec<f32>,
    ) -> Result<(), String> {
        match &mut self.backend {
            AudioBackend::Native(native) => {
                output.extend_from_slice(&native.drain_tap(source)?);
                Ok(())
            }
            AudioBackend::Silent => Ok(()),
        }
    }

    pub fn native_start_fm_patch(
        &mut self,
        patch: syringa_p::audio::FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<syringa_p::audio::FmNoteId, String> {
        match &mut self.backend {
            AudioBackend::Native(native) => native.start_fm_patch(patch, frequency, velocity),
            AudioBackend::Silent => Err("native audio output is unavailable".to_owned()),
        }
    }

    pub fn native_stop_fm(&mut self, id: syringa_p::audio::FmNoteId) -> Result<(), String> {
        match &mut self.backend {
            AudioBackend::Native(native) => native.stop_fm(id),
            AudioBackend::Silent => Ok(()),
        }
    }

    pub fn native_pause_output(&mut self) -> Result<(), String> {
        match &mut self.backend {
            AudioBackend::Native(native) => {
                native.pause()?;
                self.paused = true;
            }
            AudioBackend::Silent => {}
        }
        Ok(())
    }

    pub fn window_ready(&mut self) {
        if !self.window_start_pending {
            return;
        }
        if let AudioBackend::Native(native) = &mut self.backend
            && let Err(error) = native.window_ready()
        {
            eprintln!("Audio startup resume failed: {error}");
            return;
        }
        self.window_start_pending = false;
        self.paused = false;
        self.pump_audio();
    }

    pub fn is_paused(&self) -> bool {
        match &self.backend {
            AudioBackend::Native(_) => self.paused,
            AudioBackend::Silent => false,
        }
    }

    pub fn stream_errors(&self) -> u64 {
        match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| snapshot.stream_errors)
                .unwrap_or(0),
            AudioBackend::Silent => 0,
        }
    }

    pub fn pump_queue_errors(&self) -> u64 {
        match &self.backend {
            AudioBackend::Native(native) => native
                .latest()
                .map(|snapshot| snapshot.pump_queue_errors)
                .unwrap_or(0),
            AudioBackend::Silent => self.pump_queue_errors,
        }
    }

    pub fn native_worker_stats(&self) -> Option<syringa_p::audio::AudioWorkerStatsSnapshot> {
        match &self.backend {
            AudioBackend::Native(native) => Some(native.stats_snapshot()),
            AudioBackend::Silent => None,
        }
    }
}

pub fn plan_watermark_pump_frames(
    occupied_samples: usize,
    target_fill_samples: usize,
    max_pump_frames: usize,
    channels: usize,
) -> usize {
    let channels = channels.max(1);
    let needed_samples = target_fill_samples.saturating_sub(occupied_samples) / channels * channels;
    let frames = (needed_samples / channels).min(max_pump_frames);
    let minimum_frames = max_pump_frames.min(128);
    if frames > 0 && frames >= minimum_frames {
        frames
    } else {
        0
    }
}

fn pack_music_channels(music: &[f32], volume: f32, channels: usize, output: &mut [f32]) {
    for (frame, sample) in output.chunks_exact_mut(channels.max(1)).zip(music) {
        frame.fill(*sample * volume);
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
        if audio.has_native_output() {
            audio.refresh_native_snapshot().unwrap();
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
    fn watermark_planner_is_bounded_aligned_and_avoids_tiny_chunks() {
        assert_eq!(plan_watermark_pump_frames(0, 19_200, 2_400, 2), 2_400);
        assert_eq!(plan_watermark_pump_frames(16_000, 19_200, 2_400, 2), 1_600);
        assert_eq!(plan_watermark_pump_frames(19_100, 19_200, 2_400, 2), 0);
        assert_eq!(plan_watermark_pump_frames(0, 1_001, 1_000, 2), 500);
        assert_eq!(plan_watermark_pump_frames(0, 1_000, 64, 2), 64);
        assert_eq!(plan_watermark_pump_frames(0, 1_000, 0, 2), 0);
        assert_eq!(plan_watermark_pump_frames(0, 128, 128, 0), 128);
    }

    #[test]
    fn music_packaging_replicates_samples_to_every_device_channel() {
        let music = [0.1, -0.2];
        let mut output = [9.0; 7];
        pack_music_channels(&music, 0.5, 3, &mut output);
        assert_eq!(output, [0.05, 0.05, 0.05, -0.1, -0.1, -0.1, 9.0]);
    }

    #[test]
    fn streaming_advances_music_at_native_sample_rate() {
        let mut audio =
            ApplicationAudio::new(&balance_operators()[0], 0, GameSettings::default()).unwrap();
        for _ in 0..60 {
            audio.step(0.0, true);
        }
        let rendered = audio.music_total_samples();
        if audio.has_native_output() {
            assert!(
                rendered >= u64::from(audio.sample_rate) / 5,
                "native pump rendered {rendered} frames without reaching the 200 ms watermark"
            );
            assert_eq!(audio.pump_queue_errors(), 0);
        } else {
            assert_eq!(rendered, u64::from(audio.sample_rate));
        }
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

        let font = VectorFont::neurocast().unwrap();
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
