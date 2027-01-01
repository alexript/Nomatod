use std::sync::Arc;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};

use syringa_p::audio::{
    AudioBus, AudioOutput, AudioStreamInfo, AudioWorker, AudioWorkerOptions, AudioWorkerProcessor,
    AudioWorkerStatsSnapshot, CallbackBlockStats, EffectKind, EngineTelemetry, FmNoteId, FmPatch,
    NoteEventConsumer, OutputMetricsSnapshot, SequencerNoteEvent, SequencerSnapshot,
    SfxEngineSnapshot, TapSource, VoiceSnapshot, note_event_ring,
};

use crate::audio_sfx::{GameSound, SfxStats};
use crate::campaign_music::MusicCue;
use crate::feedback::GameFeedback;
use crate::menu::MenuEvent;
use crate::settings::GameSettings;
use crate::vertical_slice::VerticalSliceEvent;
use syringa_p::physics::Vec2;

use super::{pack_music_channels, plan_watermark_pump_frames};

const IDLE_SNAPSHOT_INTERVAL: Duration = Duration::from_millis(50);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);

pub enum NativeAudioCommand {
    ApplySettings(GameSettings),
    Menu(MenuEvent),
    GameplayEvent {
        event: VerticalSliceEvent,
        position: Vec2,
        generation: u64,
    },
    Step {
        speed: f32,
        grounded: bool,
    },
    WindowReady,
    SetOverlayEnabled(bool),
    SetTapEnabled(bool),
    DrainTap {
        source: TapSource,
        reply: SyncSender<Vec<f32>>,
    },
    StartFm {
        patch: Box<FmPatch>,
        frequency: f32,
        velocity: f32,
        reply: SyncSender<Result<FmNoteId, String>>,
    },
    StopFm {
        id: FmNoteId,
        reply: SyncSender<Result<(), String>>,
    },
    Pause(SyncSender<Result<(), String>>),
    Snapshot(SyncSender<NativeAudioSnapshot>),
}

#[derive(Clone)]
pub struct NativeOverlayFrame {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub music: Vec<f32>,
    pub sfx_pcm: Vec<f32>,
    pub note_events: Vec<SequencerNoteEvent>,
    pub music_voices: VoiceSnapshot,
    pub sfx_voices: VoiceSnapshot,
    pub sfx_engine: SfxEngineSnapshot,
    pub sequencer: SequencerSnapshot,
}

#[derive(Clone)]
pub struct NativeAudioSnapshot {
    pub info: AudioStreamInfo,
    pub music_total_samples: u64,
    pub sfx_stats: SfxStats,
    pub music_cue: MusicCue,
    pub pending_music_cue: Option<MusicCue>,
    pub music_generation: u64,
    pub stream_errors: u64,
    pub pump_queue_errors: u64,
    pub paused: bool,
    pub queued_samples: usize,
    pub queue_capacity_samples: usize,
    pub command_capacity: usize,
    pub prebuffer_samples: usize,
    pub target_fill_samples: usize,
    pub metrics: OutputMetricsSnapshot,
    pub callback_stats: CallbackBlockStats,
    pub callback_budget_overruns: u64,
    pub tap_dropped_samples: u64,
    pub queue_fill_ratio: f32,
    pub overlay: Option<NativeOverlayFrame>,
    pub last_error: Option<String>,
}

pub struct NativeApplicationAudio {
    worker: AudioWorker<NativeAudioCommand, NativeAudioSnapshot>,
    latest: Option<NativeAudioSnapshot>,
    window_start_pending: bool,
}

impl NativeApplicationAudio {
    pub fn new(
        operator: &crate::content::Operator,
        level_order: u32,
        settings: GameSettings,
        output: AudioOutput,
        telemetry: Arc<EngineTelemetry>,
    ) -> Result<Self, String> {
        let window_start_pending = output.is_paused();
        let target_samples = output.pcm_target_fill_samples();
        let sample_rate = output.info().sample_rate;
        let mut feedback = GameFeedback::new(operator, level_order, settings.clone(), sample_rate)
            .map_err(|error| error.to_string())?;
        feedback.set_external_sfx_output(true);
        let mut processor = NativeAudioProcessor::new(feedback, output, telemetry);
        processor.apply_settings(settings);
        let worker = AudioWorker::spawn(
            "syringa-p-game-audio",
            AudioWorkerOptions {
                command_capacity: 1_024,
                ..AudioWorkerOptions::default()
            },
            processor,
        )
        .map_err(|error| format!("failed to start game audio worker: {error}"))?;
        let mut native = Self {
            worker,
            latest: None,
            window_start_pending,
        };
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        loop {
            if let Some(snapshot) = native.worker.latest_snapshot() {
                let primed = snapshot.queued_samples >= target_samples;
                native.latest = Some(snapshot);
                if primed {
                    break;
                }
            }
            if Instant::now() >= deadline {
                return Err("game audio worker did not prime the PCM queue".to_owned());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(native)
    }

    pub fn send(&mut self, command: NativeAudioCommand) -> Result<(), String> {
        self.worker.send(command).map_err(|error| error.to_string())
    }

    fn request<T>(
        &mut self,
        command: impl FnOnce(SyncSender<T>) -> NativeAudioCommand,
    ) -> Result<T, String> {
        let (reply, response) = sync_channel(1);
        self.send(command(reply))?;
        response
            .recv_timeout(REQUEST_TIMEOUT)
            .map_err(|error| format!("audio worker request timed out: {error}"))
    }

    pub fn poll(&mut self) {
        if let Some(snapshot) = self.worker.latest_snapshot() {
            self.latest = Some(snapshot);
        }
    }

    pub fn latest(&self) -> Option<&NativeAudioSnapshot> {
        self.latest.as_ref()
    }

    pub fn take_overlay(&mut self) -> Option<NativeOverlayFrame> {
        self.latest.as_mut()?.overlay.take()
    }

    pub fn request_snapshot(&mut self) -> Result<NativeAudioSnapshot, String> {
        let snapshot = self.request(NativeAudioCommand::Snapshot)?;
        self.latest = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn window_ready(&mut self) -> Result<(), String> {
        if self.window_start_pending {
            self.send(NativeAudioCommand::WindowReady)?;
            self.window_start_pending = false;
        }
        Ok(())
    }

    pub fn set_tap_enabled(&mut self, enabled: bool) -> Result<(), String> {
        self.send(NativeAudioCommand::SetTapEnabled(enabled))
    }

    pub fn drain_tap(&mut self, source: TapSource) -> Result<Vec<f32>, String> {
        self.request(|reply| NativeAudioCommand::DrainTap { source, reply })
    }

    pub fn start_fm_patch(
        &mut self,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<FmNoteId, String> {
        self.request(|reply| NativeAudioCommand::StartFm {
            patch: Box::new(patch),
            frequency,
            velocity,
            reply,
        })?
    }

    pub fn stop_fm(&mut self, id: FmNoteId) -> Result<(), String> {
        self.request(|reply| NativeAudioCommand::StopFm { id, reply })?
    }

    pub fn pause(&mut self) -> Result<(), String> {
        self.request(NativeAudioCommand::Pause)?
    }

    pub fn stats_snapshot(&self) -> AudioWorkerStatsSnapshot {
        self.worker.stats_snapshot()
    }
}

struct NativeAudioProcessor {
    feedback: GameFeedback,
    output: AudioOutput,
    settings: GameSettings,
    telemetry: Arc<EngineTelemetry>,
    note_event_consumer: NoteEventConsumer,
    note_event_scratch: Vec<SequencerNoteEvent>,
    note_base_samples: u64,
    music_generation: u64,
    sample_rate: u32,
    channels: usize,
    pump_music: Vec<f32>,
    pump_sfx: Vec<f32>,
    pump_interleaved: Vec<f32>,
    overlay_enabled: bool,
    queue_errors: u64,
    window_start_pending: bool,
    last_error: Option<String>,
    last_snapshot: Option<Instant>,
}

impl NativeAudioProcessor {
    fn new(feedback: GameFeedback, output: AudioOutput, telemetry: Arc<EngineTelemetry>) -> Self {
        let sample_rate = output.info().sample_rate;
        let channels = usize::from(output.info().channels.max(1));
        let max_pump_frames = (sample_rate as usize / 20).max(128);
        let window_start_pending = output.is_paused();
        let (producer, consumer) = note_event_ring(1_024);
        let mut feedback = feedback;
        feedback.set_music_note_tap(producer);
        Self {
            feedback,
            output,
            settings: GameSettings::default(),
            telemetry,
            note_event_consumer: consumer,
            note_event_scratch: Vec::with_capacity(512),
            note_base_samples: 0,
            music_generation: 0,
            sample_rate,
            channels,
            pump_music: vec![0.0; max_pump_frames],
            pump_sfx: vec![0.0; max_pump_frames],
            pump_interleaved: vec![0.0; max_pump_frames * channels],
            overlay_enabled: false,
            queue_errors: 0,
            window_start_pending,
            last_error: None,
            last_snapshot: None,
        }
    }

    fn record_result(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.last_error = Some(error);
        }
    }

    fn apply_settings(&mut self, settings: GameSettings) {
        self.settings = settings.clone();
        self.feedback.apply_settings(settings.clone());
        let mut result = self
            .output
            .set_music_volume(settings.preferences.music_volume)
            .and_then(|()| self.output.set_sfx_volume(settings.preferences.sfx_volume))
            .and_then(|()| {
                self.output
                    .set_effect_bypass(AudioBus::Sfx, EffectKind::Distortion, true)
            });
        for (bus, effect) in [
            (AudioBus::Music, EffectKind::Reverb),
            (AudioBus::Sfx, EffectKind::Delay),
            (AudioBus::Sfx, EffectKind::Distortion),
        ] {
            if result.is_ok() {
                result = self.output.set_effect_send(
                    bus,
                    effect,
                    settings.preferences.effect_intensity * 0.25,
                );
            }
        }
        self.record_result(result.map_err(|error| error.to_string()));
    }

    fn play_sound(&mut self, sound: GameSound) {
        let result = self
            .feedback
            .trigger_output(sound, &mut self.output)
            .map_err(|error| error.to_string());
        self.record_result(result);
    }

    fn overlay_frame(&mut self, frames: usize) -> Option<NativeOverlayFrame> {
        if !self.overlay_enabled || frames == 0 {
            return None;
        }
        self.note_event_scratch.clear();
        self.note_event_consumer.drain(&mut self.note_event_scratch);
        for event in &mut self.note_event_scratch {
            event.sample_time = event.sample_time.saturating_sub(self.note_base_samples);
        }
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        for frame in self.pump_interleaved[..frames * self.channels].chunks_exact(self.channels) {
            left.push(frame[0]);
            right.push(frame.get(1).copied().unwrap_or(frame[0]));
        }
        Some(NativeOverlayFrame {
            left,
            right,
            music: self.pump_music[..frames].to_vec(),
            sfx_pcm: self.pump_sfx[..frames].to_vec(),
            note_events: self.note_event_scratch.clone(),
            music_voices: self.feedback.music_voice_snapshot(),
            sfx_voices: self.feedback.sfx_voice_snapshot(),
            sfx_engine: self.feedback.sfx_engine_snapshot(),
            sequencer: self.feedback.music_sequencer_snapshot(),
        })
    }

    fn snapshot(&mut self, frames: usize) -> NativeAudioSnapshot {
        self.last_snapshot = Some(Instant::now());
        NativeAudioSnapshot {
            info: self.output.info().clone(),
            music_total_samples: self.feedback.music_total_samples(),
            sfx_stats: self.feedback.sfx_stats(),
            music_cue: self.feedback.music_cue(),
            pending_music_cue: self.feedback.pending_music_cue(),
            music_generation: self.music_generation,
            stream_errors: self.output.stream_errors(),
            pump_queue_errors: self.queue_errors,
            paused: self.output.is_paused(),
            queued_samples: self.output.queued_samples(),
            queue_capacity_samples: self.output.queue_capacity_samples(),
            command_capacity: self.output.command_queue_capacity(),
            prebuffer_samples: self.output.pcm_prebuffer_target_samples(),
            target_fill_samples: self.output.pcm_target_fill_samples(),
            metrics: self.output.metrics_snapshot(),
            callback_stats: self.output.callback_block_stats(),
            callback_budget_overruns: self.output.callback_budget_overruns(),
            tap_dropped_samples: self.output.tap_dropped_samples(TapSource::Master),
            queue_fill_ratio: self.output.queue_fill_ratio(),
            overlay: self.overlay_frame(frames),
            last_error: self.last_error.clone(),
        }
    }
}

impl AudioWorkerProcessor for NativeAudioProcessor {
    type Command = NativeAudioCommand;
    type Snapshot = NativeAudioSnapshot;

    fn handle_command(&mut self, command: Self::Command) {
        match command {
            NativeAudioCommand::ApplySettings(settings) => self.apply_settings(settings),
            NativeAudioCommand::Menu(event) => match event {
                MenuEvent::Paused => {
                    self.play_sound(GameSound::UiCancel);
                    let result = self.output.pause().map_err(|error| error.to_string());
                    self.record_result(result);
                }
                MenuEvent::Resumed => {
                    let result = self.output.resume().map_err(|error| error.to_string());
                    self.record_result(result);
                    self.play_sound(GameSound::UiConfirm);
                }
                MenuEvent::Started | MenuEvent::Continued | MenuEvent::CampaignStateChanged(_) => {
                    self.play_sound(GameSound::UiConfirm)
                }
                MenuEvent::RestartAttempt | MenuEvent::ExitRequested => {
                    self.play_sound(GameSound::UiCancel);
                }
                MenuEvent::SettingsOpened => self.play_sound(GameSound::UiConfirm),
                MenuEvent::SettingsClosed => self.play_sound(GameSound::UiCancel),
                MenuEvent::EquipmentOpened => self.play_sound(GameSound::Equip),
                MenuEvent::EquipmentClosed => self.play_sound(GameSound::UiCancel),
            },
            NativeAudioCommand::GameplayEvent {
                event,
                position,
                generation,
            } => {
                self.music_generation = generation;
                let result = self
                    .feedback
                    .handle_event(&event, position)
                    .map_err(|error| error.to_string());
                match result {
                    Ok(sound) => self.play_sound(sound),
                    Err(error) => self.last_error = Some(error),
                }
            }
            NativeAudioCommand::Step { speed, grounded } => {
                self.feedback.step(speed, grounded, 1.0 / 60.0);
                let result = self
                    .feedback
                    .tick_output(&mut self.output)
                    .map_err(|error| error.to_string());
                self.record_result(result);
            }
            NativeAudioCommand::WindowReady => {
                if self.output.is_paused() {
                    let result = self.output.resume().map_err(|error| error.to_string());
                    self.record_result(result);
                }
                self.window_start_pending = false;
            }
            NativeAudioCommand::SetOverlayEnabled(enabled) => {
                self.overlay_enabled = enabled;
                self.telemetry.set_enabled(enabled);
                self.output.set_telemetry_enabled(enabled);
                if enabled {
                    self.note_base_samples = self.feedback.music_total_samples();
                }
            }
            NativeAudioCommand::SetTapEnabled(enabled) => self.output.set_tap_enabled(enabled),
            NativeAudioCommand::DrainTap { source, reply } => {
                let mut samples = Vec::new();
                self.output.drain_tap(source, &mut samples);
                let _ = reply.send(samples);
            }
            NativeAudioCommand::StartFm {
                patch,
                frequency,
                velocity,
                reply,
            } => {
                let result = self
                    .output
                    .start_fm_patch(*patch, frequency, velocity)
                    .map_err(|error| error.to_string());
                let _ = reply.send(result);
            }
            NativeAudioCommand::StopFm { id, reply } => {
                let _ = reply.send(self.output.stop_fm(id).map_err(|error| error.to_string()));
            }
            NativeAudioCommand::Pause(reply) => {
                let _ = reply.send(self.output.pause().map_err(|error| error.to_string()));
            }
            NativeAudioCommand::Snapshot(reply) => {
                let _ = reply.send(self.snapshot(0));
            }
        }
    }

    fn pump(&mut self) -> Option<Self::Snapshot> {
        let mut frames = 0;
        if !self.output.is_paused() || self.window_start_pending {
            let max_pump_frames = (self.sample_rate as usize / 20).max(1);
            let planned = plan_watermark_pump_frames(
                self.output.queued_samples(),
                self.output.pcm_target_fill_samples(),
                max_pump_frames,
                self.channels,
            );
            frames = planned.min(self.output.queue_vacant_samples() / self.channels);
            if frames > 0 {
                self.feedback.render_music(&mut self.pump_music[..frames]);
                self.pump_sfx[..frames].fill(0.0);
                pack_music_channels(
                    &self.pump_music[..frames],
                    self.settings.preferences.music_volume,
                    self.channels,
                    &mut self.pump_interleaved[..frames * self.channels],
                );
                if self
                    .output
                    .queue_samples(&self.pump_interleaved[..frames * self.channels])
                    .is_err()
                {
                    self.queue_errors = self.queue_errors.saturating_add(1);
                }
            }
        }
        let snapshot_due = self
            .last_snapshot
            .is_none_or(|last| last.elapsed() >= IDLE_SNAPSHOT_INTERVAL);
        if frames > 0 || snapshot_due {
            Some(self.snapshot(frames))
        } else {
            None
        }
    }
}
