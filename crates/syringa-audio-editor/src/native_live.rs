use std::time::{Duration, Instant};

use syringa_p::audio::telemetry::{EffectsSnapshot, OutputMetricsSnapshot};
use syringa_p::audio::{
    AudioOutput, AudioStreamInfo, AudioWorker, AudioWorkerOptions, AudioWorkerProcessor,
    AudioWorkerStatsSnapshot, CallbackBlockStats, FmNoteId, FmPatch, SequencerNoteEvent,
    SequencerSnapshot, VoiceSnapshot,
};

use crate::live_engine::{
    BarPosition, LiveAudioCore, LiveRenderChunk, StealDemoResult, TransportStatus,
};
use crate::{EditorProject, MixerFxSettings, SfxEditorModel};

const MAX_PUMP_FRAMES: usize = 2_048;
const IDLE_SNAPSHOT_INTERVAL: Duration = Duration::from_millis(50);

pub enum NativeLiveCommand {
    ApplyFx(MixerFxSettings),
    SyncProject(EditorProject, MixerFxSettings),
    SetLoop(EditorProject, Option<(u32, u32)>),
    SetMetronome(bool),
    SetTransport(TransportStatus),
    TriggerSfx(SfxEditorModel),
    SetOutputSettings {
        music: f32,
        sfx: f32,
        muted: bool,
    },
    StartAudition {
        id: FmNoteId,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    },
    StopAudition(FmNoteId),
    RunStealDemo,
    RunReleaseStealDemo,
    RunSfxProtectDemo {
        patch: FmPatch,
        frequency: f32,
        duration_seconds: f32,
    },
    SwitchSectionAtBoundary(usize),
}

#[derive(Clone)]
pub struct NativeLiveSnapshot {
    pub sequence: u64,
    pub chunk: Option<LiveRenderChunk>,
    pub position: BarPosition,
    pub position_ticks: u32,
    pub audio_clock_seconds: f64,
    pub music_total_samples: u64,
    pub sequencer: SequencerSnapshot,
    pub music_voices: VoiceSnapshot,
    pub sfx_voices: VoiceSnapshot,
    pub aux_music_voices: VoiceSnapshot,
    pub effects: EffectsSnapshot,
    pub note_events: Vec<SequencerNoteEvent>,
    pub output_info: AudioStreamInfo,
    pub output_metrics: OutputMetricsSnapshot,
    pub callback_stats: CallbackBlockStats,
    pub queue_fill_ratio: f32,
    pub queued_samples: usize,
    pub pump_queue_errors: u64,
    pub render_block_ns: u64,
    pub last_error: Option<String>,
    pub last_demo_pcm: Vec<f32>,
    pub last_steal_demo: Option<StealDemoResult>,
}

pub struct NativeLiveAudio {
    worker: AudioWorker<NativeLiveCommand, NativeLiveSnapshot>,
    next_note_id: u16,
}

impl NativeLiveAudio {
    pub fn new(
        project: &EditorProject,
        sfx: &SfxEditorModel,
        fx: MixerFxSettings,
        mut output: AudioOutput,
    ) -> Result<Self, String> {
        let sample_rate = output.info().sample_rate;
        let core = LiveAudioCore::new(project, sfx, fx.clone(), sample_rate)?;
        output
            .set_music_volume(fx.music_volume)
            .map_err(|error| error.to_string())?;
        output
            .set_sfx_volume(fx.sfx_volume)
            .map_err(|error| error.to_string())?;
        output
            .set_muted(fx.muted)
            .map_err(|error| error.to_string())?;
        let processor = NativeLiveProcessor::new(core, output);
        let worker = AudioWorker::spawn(
            "syringa-p-editor-audio",
            AudioWorkerOptions::default(),
            processor,
        )
        .map_err(|error| format!("failed to start editor audio worker: {error}"))?;
        Ok(Self {
            worker,
            next_note_id: 0,
        })
    }

    pub fn send(&mut self, command: NativeLiveCommand) -> Result<(), String> {
        self.worker.send(command).map_err(|error| error.to_string())
    }

    pub fn start_audition(
        &mut self,
        patch: FmPatch,
        frequency: f32,
        velocity: f32,
    ) -> Result<FmNoteId, String> {
        self.next_note_id = self.next_note_id.wrapping_add(1).max(1);
        let id = FmNoteId(self.next_note_id);
        self.send(NativeLiveCommand::StartAudition {
            id,
            patch,
            frequency,
            velocity,
        })?;
        Ok(id)
    }

    pub fn latest_snapshot(&mut self) -> Option<NativeLiveSnapshot> {
        self.worker.latest_snapshot()
    }

    pub fn stats_snapshot(&self) -> AudioWorkerStatsSnapshot {
        self.worker.stats_snapshot()
    }
}

struct NativeLiveProcessor {
    core: LiveAudioCore,
    output: AudioOutput,
    channels: usize,
    channel_scratch: Vec<f32>,
    queue_errors: u64,
    last_render_ns: u64,
    last_error: Option<String>,
    sequence: u64,
    dirty: bool,
    last_snapshot: Option<Instant>,
}

impl NativeLiveProcessor {
    fn new(core: LiveAudioCore, output: AudioOutput) -> Self {
        let channels = usize::from(output.info().channels.max(1));
        Self {
            core,
            output,
            channels,
            channel_scratch: vec![0.0; MAX_PUMP_FRAMES * channels],
            queue_errors: 0,
            last_render_ns: 0,
            last_error: None,
            sequence: 0,
            dirty: true,
            last_snapshot: None,
        }
    }

    fn record_result(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.last_error = Some(error);
        }
    }

    fn snapshot(&mut self, chunk: Option<LiveRenderChunk>) -> NativeLiveSnapshot {
        self.sequence = self.sequence.wrapping_add(1);
        self.dirty = false;
        self.last_snapshot = Some(Instant::now());
        NativeLiveSnapshot {
            sequence: self.sequence,
            chunk,
            position: self.core.position(),
            position_ticks: self.core.position_ticks(),
            audio_clock_seconds: self.core.audio_clock_seconds(),
            music_total_samples: self.core.sequencer.total_samples(),
            sequencer: self.core.sequencer.snapshot(),
            music_voices: self.core.music_voice_snapshot(),
            sfx_voices: self.core.sfx_voice_snapshot(),
            aux_music_voices: self.core.aux_music_voice_snapshot(),
            effects: EffectsSnapshot::capture(self.core.effects()),
            note_events: self.core.note_events.clone(),
            output_info: self.output.info().clone(),
            output_metrics: self.output.metrics_snapshot(),
            callback_stats: self.output.callback_block_stats(),
            queue_fill_ratio: self.output.queue_fill_ratio(),
            queued_samples: self.output.queued_samples(),
            pump_queue_errors: self.queue_errors,
            render_block_ns: self.last_render_ns,
            last_error: self.last_error.clone(),
            last_demo_pcm: self.core.last_demo_pcm.clone(),
            last_steal_demo: self.core.last_steal_demo.clone(),
        }
    }
}

impl AudioWorkerProcessor for NativeLiveProcessor {
    type Command = NativeLiveCommand;
    type Snapshot = NativeLiveSnapshot;

    fn handle_command(&mut self, command: Self::Command) {
        self.dirty = true;
        match command {
            NativeLiveCommand::ApplyFx(fx) => {
                self.core.apply_fx_settings(&fx);
                let result = self
                    .output
                    .set_music_volume(fx.music_volume)
                    .and_then(|()| self.output.set_sfx_volume(fx.sfx_volume))
                    .and_then(|()| self.output.set_muted(fx.muted));
                self.record_result(result.map_err(|error| error.to_string()));
            }
            NativeLiveCommand::SyncProject(project, fx) => {
                let result = self.core.sync_project(&project, &fx);
                self.record_result(result);
            }
            NativeLiveCommand::SetLoop(project, range) => {
                let result = self.core.set_loop_fragment(&project, range);
                self.record_result(result);
            }
            NativeLiveCommand::SetMetronome(enabled) => self.core.metronome_enabled = enabled,
            NativeLiveCommand::SetTransport(transport) => match transport {
                TransportStatus::Playing => self.core.play(),
                TransportStatus::Paused => self.core.pause(),
                TransportStatus::Stopped => self.core.stop(),
            },
            NativeLiveCommand::TriggerSfx(sfx) => {
                let result = self.core.trigger_sfx_model(&sfx).map(|_| ());
                self.record_result(result);
            }
            NativeLiveCommand::SetOutputSettings { music, sfx, muted } => {
                let result = self
                    .output
                    .set_music_volume(music)
                    .and_then(|()| self.output.set_sfx_volume(sfx))
                    .and_then(|()| self.output.set_muted(muted));
                self.record_result(result.map_err(|error| error.to_string()));
            }
            NativeLiveCommand::StartAudition {
                id,
                patch,
                frequency,
                velocity,
            } => {
                let result = self
                    .output
                    .start_fm_patch_with_id(id, patch, frequency, velocity);
                self.record_result(result.map_err(|error| error.to_string()));
            }
            NativeLiveCommand::StopAudition(id) => {
                let result = self.output.stop_fm(id);
                self.record_result(result.map_err(|error| error.to_string()));
            }
            NativeLiveCommand::RunStealDemo => {
                self.core.run_steal_demo();
            }
            NativeLiveCommand::RunReleaseStealDemo => {
                self.core.run_release_steal_demo();
            }
            NativeLiveCommand::RunSfxProtectDemo {
                patch,
                frequency,
                duration_seconds,
            } => {
                self.core
                    .run_sfx_protect_demo(patch, frequency, duration_seconds);
            }
            NativeLiveCommand::SwitchSectionAtBoundary(target) => {
                let result = self
                    .core
                    .sequencer
                    .switch_section_at_boundary(target)
                    .map_err(|error| error.to_string());
                self.record_result(result);
            }
        }
    }

    fn pump(&mut self) -> Option<Self::Snapshot> {
        let mut chunk = None;
        if self.core.transport.is_playing() {
            let queued = self.output.queued_samples();
            let target = self.output.queue_capacity_samples() / 2;
            let frames = (target.saturating_sub(queued) / self.channels)
                .min(MAX_PUMP_FRAMES)
                .min(self.output.queue_vacant_samples() / self.channels);
            if frames > 0 {
                let started = Instant::now();
                let rendered = self.core.advance_frames(frames);
                self.last_render_ns = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
                let samples = if self.channels == 2 {
                    &rendered.interleaved_stereo
                } else {
                    for (frame, stereo) in self.channel_scratch[..frames * self.channels]
                        .chunks_exact_mut(self.channels)
                        .zip(rendered.interleaved_stereo.chunks_exact(2))
                    {
                        if self.channels == 1 {
                            frame[0] = 0.5 * (stereo[0] + stereo[1]);
                        } else {
                            frame[0] = stereo[0];
                            frame[1] = stereo[1];
                            for sample in &mut frame[2..] {
                                *sample = 0.5 * (stereo[0] + stereo[1]);
                            }
                        }
                    }
                    &self.channel_scratch[..frames * self.channels]
                };
                if self.output.queue_samples(samples).is_err() {
                    self.queue_errors = self.queue_errors.saturating_add(1);
                }
                chunk = Some(rendered);
            }
        }
        let snapshot_due = self
            .last_snapshot
            .is_none_or(|last| last.elapsed() >= IDLE_SNAPSHOT_INTERVAL);
        if chunk.is_some() || self.dirty || snapshot_due {
            Some(self.snapshot(chunk))
        } else {
            None
        }
    }
}
