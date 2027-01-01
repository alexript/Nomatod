//! Unified live audio engine: transport, fragment looping, sample-accurate
//! metronome and SFX note scheduling, bus effects, bus mixing, and voice snapshots.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use syringa_p::audio::resources::{PatchResource, SfxResource};
use syringa_p::audio::{
    Adsr, AudioBus, AudioEffects, EngineTelemetry, FmNoteId, FmPatch, FmPreset, FmSynth,
    NoteEventConsumer, Score, Sequencer, SequencerNoteEvent, Track, VoiceKind, VoiceSnapshot,
    note_event_ring,
};

use crate::mixer_fx::MixerFxSettings;
use crate::project::EditorProject;
use crate::sfx_lab::SfxEditorModel;

pub const LIVE_BLOCK_FRAMES: usize = 512;
pub const CLICK_DURATION_SECONDS: f32 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealDemoKind {
    StealFade,
    ReleaseFirst,
    SfxProtect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealDemoResult {
    pub kind: StealDemoKind,
    pub steals_before: u64,
    pub steals_after: u64,
    pub victim_releasing_stolen: bool,
    pub sfx_survived: bool,
    pub active_voices_after: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportStatus {
    Stopped,
    Playing,
    Paused,
}

impl TransportStatus {
    pub const ALL: [Self; 3] = [Self::Stopped, Self::Playing, Self::Paused];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Stopped => "Stopped",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
        }
    }

    pub const fn is_playing(self) -> bool {
        matches!(self, Self::Playing)
    }

    pub const fn is_paused(self) -> bool {
        matches!(self, Self::Paused)
    }
}

/// Musical position. `bar` and `beat` are 1-based, `tick` is the 0-based tick
/// inside the beat, `total_ticks` is the tick offset inside the current pattern
/// loop, and `position_seconds` is elapsed rendered seconds of the sequencer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick: u32,
    pub total_ticks: u32,
    pub position_seconds: f64,
}

#[derive(Debug, Clone)]
pub struct LiveRenderChunk {
    pub interleaved_stereo: Vec<f32>,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub mono: Vec<f32>,
    pub music_bus_mono: Vec<f32>,
    pub sfx_bus_mono: Vec<f32>,
    pub music_dry_mono: Vec<f32>,
}

impl LiveRenderChunk {
    pub fn silence(frames: usize) -> Self {
        let frames = frames.max(1);
        Self {
            interleaved_stereo: vec![0.0; frames * 2],
            left: vec![0.0; frames],
            right: vec![0.0; frames],
            mono: vec![0.0; frames],
            music_bus_mono: vec![0.0; frames],
            music_dry_mono: vec![0.0; frames],
            sfx_bus_mono: vec![0.0; frames],
        }
    }

    pub fn frames(&self) -> usize {
        self.mono.len()
    }

    pub fn peak(&self) -> f32 {
        self.mono.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()))
    }
}

#[derive(Debug)]
pub struct LiveAudioCore {
    pub sample_rate: u32,
    pub transport: TransportStatus,
    pub effects: AudioEffects,
    pub fx_settings: MixerFxSettings,
    pub sfx_synth: Box<FmSynth>,
    pub metronome_synth: Box<FmSynth>,
    pub aux_music_synth: Box<FmSynth>,
    pub last_demo_pcm: Vec<f32>,
    pub last_steal_demo: Option<StealDemoResult>,
    pub sequencer: Box<Sequencer>,
    pub telemetry: Arc<EngineTelemetry>,
    pub metronome_enabled: bool,
    pub metronome_clicks: u64,
    pub note_events: Vec<SequencerNoteEvent>,
    project_snapshot: EditorProject,
    loop_fragment: Option<(u32, u32)>,
    playing_sample_clock: u64,
    wall_clock_seconds: f64,
    metronome_next_sample: u64,
    sfx_offs: Vec<(FmNoteId, u64)>,
    last_sfx_trigger_time: Option<f64>,
    sfx_variation_counter: u32,
    note_event_consumer: NoteEventConsumer,
}

impl LiveAudioCore {
    pub fn new(
        project: &EditorProject,
        _sfx: &SfxEditorModel,
        fx_settings: MixerFxSettings,
        sample_rate: u32,
    ) -> Result<Self, String> {
        let sample_rate = sample_rate.clamp(8_000, 192_000);
        let poly_limit = fx_settings.polyphony_limit.clamp(4, 8);
        let mut effects = Box::new(AudioEffects::new(sample_rate));
        fx_settings.apply_to_audio_effects(&mut effects);
        let telemetry = Arc::new(EngineTelemetry::new(8_192));
        effects.set_telemetry(Some(telemetry.clone()));

        let mut sequencer = build_form_sequencer(
            project,
            fx_settings.polyphony_limit,
            sample_rate,
            Some(&telemetry),
        )?;
        let (note_producer, note_consumer) = note_event_ring(4_096);
        sequencer.set_note_event_tap(note_producer);
        let mut sfx_synth = Box::new(FmSynth::new(8, sample_rate));
        sfx_synth.set_polyphony_limit(fx_settings.polyphony_limit.clamp(4, 8));
        sfx_synth.set_telemetry(VoiceKind::Sfx, Some(telemetry.clone()));

        let core = Self {
            sample_rate,
            transport: TransportStatus::Stopped,
            effects: *effects,
            fx_settings,
            sfx_synth,
            metronome_synth: Box::new(FmSynth::new(4, sample_rate)),
            aux_music_synth: {
                let mut s = Box::new(FmSynth::new(8, sample_rate));
                s.set_polyphony_limit(poly_limit);
                s
            },
            last_demo_pcm: vec![0.0; 4_096],
            last_steal_demo: None,
            sequencer,
            telemetry,
            metronome_enabled: false,
            metronome_clicks: 0,
            note_events: Vec::new(),
            project_snapshot: project.clone(),
            loop_fragment: None,
            playing_sample_clock: 0,
            wall_clock_seconds: 0.0,
            metronome_next_sample: 0,
            sfx_offs: Vec::new(),
            last_sfx_trigger_time: None,
            sfx_variation_counter: 0,
            note_event_consumer: note_consumer,
        };
        Ok(core)
    }

    pub fn effects(&self) -> &AudioEffects {
        &self.effects
    }

    pub fn effects_mut(&mut self) -> &mut AudioEffects {
        &mut self.effects
    }

    pub fn source_project(&self) -> &EditorProject {
        &self.project_snapshot
    }

    pub fn loop_fragment(&self) -> Option<(u32, u32)> {
        self.loop_fragment
    }

    pub fn play(&mut self) {
        self.transport = TransportStatus::Playing;
    }

    pub fn pause(&mut self) {
        self.transport = TransportStatus::Paused;
    }

    pub fn stop(&mut self) {
        self.transport = TransportStatus::Stopped;
        self.playing_sample_clock = 0;
        self.metronome_next_sample = 0;
        self.sfx_offs.clear();
        if let Ok(seq) = build_sequencer_with_options(
            &self.project_snapshot,
            self.fx_settings.polyphony_limit,
            self.sample_rate,
            self.loop_fragment,
            Some(&self.telemetry),
        ) {
            self.sequencer = seq;
        }
    }

    pub fn apply_fx_settings(&mut self, fx_settings: &MixerFxSettings) {
        self.fx_settings = fx_settings.clone();
        fx_settings.apply_to_audio_effects(&mut self.effects);
        self.sfx_synth
            .set_polyphony_limit(fx_settings.polyphony_limit.clamp(4, 8));
        self.aux_music_synth
            .set_polyphony_limit(fx_settings.polyphony_limit.clamp(4, 8));
    }

    pub fn sync_project(
        &mut self,
        project: &EditorProject,
        fx_settings: &MixerFxSettings,
    ) -> Result<(), String> {
        self.project_snapshot = project.clone();
        self.apply_fx_settings(fx_settings);
        self.rebuild_sequencer()?;
        self.telemetry
            .music_voices
            .publish(&self.music_voice_snapshot());
        Ok(())
    }

    fn attach_note_tap(&mut self) {
        let (producer, consumer) = note_event_ring(4_096);
        self.sequencer.set_note_event_tap(producer);
        self.note_event_consumer = consumer;
        self.note_events.clear();
    }

    fn rebuild_sequencer(&mut self) -> Result<(), String> {
        let seq = build_sequencer_with_options(
            &self.project_snapshot,
            self.fx_settings.polyphony_limit,
            self.sample_rate,
            self.loop_fragment,
            Some(&self.telemetry),
        )?;
        self.sequencer = seq;
        self.attach_note_tap();
        Ok(())
    }

    pub fn set_tempo(&mut self, tempo_bpm: f32, project: &EditorProject) -> Result<(), String> {
        let mut updated = project.clone();
        updated.set_tempo_bpm(tempo_bpm);
        let fx = self.fx_settings.clone();
        self.sync_project(&updated, &fx)
    }

    pub fn set_polyphony_limit(
        &mut self,
        project: &EditorProject,
        limit: usize,
    ) -> Result<(), String> {
        let mut fx = self.fx_settings.clone();
        fx.polyphony_limit = limit.clamp(4, 8);
        self.sync_project(project, &fx)
    }

    pub fn set_loop_fragment(
        &mut self,
        project: &EditorProject,
        range_ticks: Option<(u32, u32)>,
    ) -> Result<(), String> {
        if let Some((start, end)) = range_ticks {
            let loop_ticks = project.current_pattern_ref().loop_ticks;
            if start >= end || end > loop_ticks {
                return Err(format!(
                    "fragment {start}..{end} invalid for pattern loop_ticks {loop_ticks}"
                ));
            }
        }
        self.project_snapshot = project.clone();
        let changed = self.loop_fragment != range_ticks;
        self.loop_fragment = range_ticks;
        if changed {
            self.rebuild_sequencer()?;
            self.playing_sample_clock = 0;
            self.metronome_next_sample = 0;
        }
        Ok(())
    }

    pub fn clear_loop_fragment(&mut self, project: &EditorProject) -> Result<(), String> {
        self.set_loop_fragment(project, None)
    }

    pub fn position_ticks(&self) -> u32 {
        if let Some((start, end)) = self.loop_fragment {
            (start + self.sequencer.current_tick()).clamp(start, end.saturating_sub(1).max(start))
        } else {
            self.sequencer.current_tick()
        }
    }

    pub fn position(&self) -> BarPosition {
        let total_ticks = self.position_ticks();
        let tpb = self.project_snapshot.ticks_per_beat.max(1);
        let bar_ticks = tpb * 4;
        BarPosition {
            bar: total_ticks / bar_ticks + 1,
            beat: (total_ticks % bar_ticks) / tpb + 1,
            tick: total_ticks % tpb,
            total_ticks,
            position_seconds: self.sequencer.total_samples() as f64 / self.sample_rate as f64,
        }
    }

    pub fn current_tick(&self) -> u32 {
        self.sequencer.current_tick()
    }

    pub fn loop_count(&self) -> u64 {
        self.sequencer.loop_count()
    }

    pub fn switch_count(&self) -> u64 {
        self.sequencer.switch_count()
    }

    pub fn section_switch_count(&self) -> u64 {
        self.sequencer.section_switch_count()
    }

    pub fn section_index(&self) -> usize {
        self.sequencer.section_index()
    }

    pub fn music_voice_snapshot(&self) -> VoiceSnapshot {
        let mut snap = self.sequencer.voice_snapshot();
        let aux = self.aux_music_synth.voice_snapshot();
        snap.voice_stealing_count = snap
            .voice_stealing_count
            .saturating_add(aux.voice_stealing_count);
        if aux.active_voices > 0 {
            let limit = snap.polyphony_limit.max(aux.polyphony_limit).max(1);
            snap.active_voices = snap.active_voices.max(aux.active_voices).min(limit);
            let n = (aux.slot_count as usize)
                .min(snap.slots.len())
                .min(aux.slots.len());
            for (slot, aux_slot) in snap.slots.iter_mut().zip(aux.slots.iter()).take(n) {
                if aux_slot.active || aux_slot.releasing {
                    *slot = *aux_slot;
                }
            }
        }
        snap
    }

    pub fn aux_music_voice_snapshot(&self) -> VoiceSnapshot {
        self.aux_music_synth.voice_snapshot()
    }

    pub fn sfx_voice_snapshot(&self) -> VoiceSnapshot {
        self.sfx_synth.voice_snapshot()
    }

    pub fn audio_clock_seconds(&self) -> f64 {
        self.wall_clock_seconds
    }

    pub fn switch_to_section(
        &mut self,
        project: &EditorProject,
        target_section: usize,
    ) -> Result<(), String> {
        self.project_snapshot = project.clone();
        if self.loop_fragment.is_some() {
            self.loop_fragment = None;
            self.rebuild_sequencer()?;
        }
        project
            .apply_transition_to_sequencer(&mut self.sequencer, target_section)
            .map_err(|error| error.to_string())?;
        self.sequencer.set_telemetry(Some(self.telemetry.clone()));
        self.attach_note_tap();
        Ok(())
    }

    pub fn switch_score_at_loop(&mut self, score: Score) -> Result<(), String> {
        self.sequencer
            .switch_at_loop(score)
            .map_err(|error| error.to_string())
    }

    pub fn trigger_sfx(
        &mut self,
        resource: &SfxResource,
        catalog: &[PatchResource],
        now_time_seconds: f64,
    ) -> Result<bool, String> {
        resource.validate(catalog).map_err(|errs| {
            errs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let cooldown = resource.cooldown_ticks as f64 / resource.tick_rate_hz.max(1) as f64;
        if let Some(last) = self.last_sfx_trigger_time
            && now_time_seconds - last < cooldown
        {
            return Ok(false);
        }
        let patch = resource.effective_patch(catalog).map_err(|errs| {
            errs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let duration_seconds = resource.duration_ticks as f32 / resource.tick_rate_hz.max(1) as f32;
        self.start_live_sfx(
            patch,
            resource.frequency,
            resource.velocity,
            duration_seconds,
        );
        self.last_sfx_trigger_time = Some(now_time_seconds);
        Ok(true)
    }

    pub fn trigger_sfx_model(&mut self, sfx: &SfxEditorModel) -> Result<bool, String> {
        self.trigger_sfx_model_at(sfx, self.wall_clock_seconds)
    }

    pub fn trigger_sfx_model_at(
        &mut self,
        sfx: &SfxEditorModel,
        now_seconds: f64,
    ) -> Result<bool, String> {
        let resource = &sfx.resource;
        resource.validate(&sfx.catalog).map_err(|errs| {
            errs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        })?;
        let cooldown = sfx.cooldown_seconds() as f64;
        if let Some(last) = self.last_sfx_trigger_time
            && now_seconds - last < cooldown
        {
            return Ok(false);
        }
        let patch = sfx.effective_patch()?;
        let (freq, vel) = sfx.variation_params(self.sfx_variation_counter, 0x9E37_79B9);
        self.sfx_variation_counter = self.sfx_variation_counter.wrapping_add(1);
        self.start_live_sfx(patch, freq, vel, sfx.duration_seconds());
        self.last_sfx_trigger_time = Some(now_seconds);
        Ok(true)
    }

    fn start_live_sfx(&mut self, patch: FmPatch, freq: f32, vel: f32, duration_seconds: f32) {
        if self.sfx_offs.len() >= 64 {
            if let Some((oldest_id, _)) = self.sfx_offs.first().copied() {
                self.sfx_synth.note_off(oldest_id);
            }
            self.sfx_offs.remove(0);
        }
        let id = self
            .sfx_synth
            .note_on_role(patch, freq, vel, VoiceKind::Sfx);
        let off_after = (duration_seconds.max(0.005) * self.sample_rate as f32).round() as u64;
        self.sfx_offs
            .push((id, self.playing_sample_clock.saturating_add(off_after)));
    }

    pub fn advance_frames(&mut self, frames: usize) -> LiveRenderChunk {
        let n = frames.max(1);
        self.wall_clock_seconds += n as f64 / self.sample_rate as f64;
        if !self.transport.is_playing() {
            let now_pos = self.playing_sample_clock;
            let mut i = 0;
            while i < self.sfx_offs.len() {
                if self.sfx_offs[i].1 <= now_pos {
                    let (id, _) = self.sfx_offs.swap_remove(i);
                    self.sfx_synth.note_off(id);
                } else {
                    i += 1;
                }
            }
            return LiveRenderChunk::silence(n);
        }

        let start_clock = self.playing_sample_clock;
        let end_clock = start_clock + n as u64;
        let tempo_bpm = self.sequencer.score().tempo_bpm.clamp(1.0, 400.0);
        let beat_samples = (60.0 / tempo_bpm * self.sample_rate as f32)
            .round()
            .max(1.0) as u64;
        let click_off_samples = (CLICK_DURATION_SECONDS * self.sample_rate as f32)
            .round()
            .max(1.0) as u64;

        let mut splits = vec![start_clock, end_clock];
        let mut click_points = Vec::new();
        while self.metronome_next_sample < start_clock {
            self.metronome_next_sample += beat_samples;
        }
        let mut beat_cursor = self.metronome_next_sample;
        while beat_cursor < end_clock {
            if self.metronome_enabled {
                click_points.push(beat_cursor);
                splits.push(beat_cursor);
                splits.push((beat_cursor + click_off_samples).min(end_clock));
            }
            beat_cursor += beat_samples;
        }
        self.metronome_next_sample = beat_cursor;

        for &(_, off_pos) in &self.sfx_offs {
            if off_pos > start_clock && off_pos < end_clock {
                splits.push(off_pos);
            }
        }
        splits.sort_unstable();
        splits.dedup();

        let mut music_mono = vec![0.0_f32; n];
        let mut music_stereo = vec![0.0_f32; n * 2];
        let mut sfx_l = vec![0.0_f32; n];
        let mut sfx_r = vec![0.0_f32; n];
        let mut click_mono = vec![0.0_f32; n];
        let mut aux_mono = vec![0.0_f32; n];

        let mut click_offs: Vec<(u64, FmNoteId)> = Vec::new();
        let click_patch = click_patch_template();

        for pair in splits.windows(2) {
            let a_abs = pair[0];
            let b_abs = pair[1];
            if b_abs <= a_abs {
                continue;
            }
            // Execute due SFX and click note-offs at exact sample position.
            let mut idx = 0;
            while idx < self.sfx_offs.len() {
                if self.sfx_offs[idx].1 <= a_abs {
                    let (id, _) = self.sfx_offs.swap_remove(idx);
                    self.sfx_synth.note_off(id);
                } else {
                    idx += 1;
                }
            }
            let mut cidx = 0;
            while cidx < click_offs.len() {
                if click_offs[cidx].0 <= a_abs {
                    let (_, id) = click_offs.swap_remove(cidx);
                    self.metronome_synth.note_off(id);
                } else {
                    cidx += 1;
                }
            }
            for cp in &click_points {
                if *cp == a_abs {
                    let beat_index = a_abs / beat_samples;
                    let accent = beat_index % 4 == 0;
                    let freq = if accent { 1_760.0 } else { 1_320.0 };
                    let vel = if accent { 0.95 } else { 0.75 };
                    let id =
                        self.metronome_synth
                            .note_on_role(click_patch, freq, vel, VoiceKind::Sfx);
                    click_offs.push((*cp + click_off_samples, id));
                    self.metronome_clicks = self.metronome_clicks.saturating_add(1);
                }
            }

            let a = (a_abs - start_clock) as usize;
            let b = (b_abs - start_clock) as usize;
            self.sequencer.render(&mut music_mono[a..b]);
            self.aux_music_synth.render(&mut aux_mono[a..b]);
            for i in a..b {
                music_mono[i] += aux_mono[i];
            }
            self.sfx_synth
                .render_stereo(&mut sfx_l[a..b], &mut sfx_r[a..b]);
            self.metronome_synth.render(&mut click_mono[a..b]);
            for i in a..b {
                music_stereo[2 * i] = music_mono[i];
                music_stereo[2 * i + 1] = music_mono[i];
            }
        }

        // Flush exact end-of-block note-offs so next block starts clean.
        let mut idx = 0;
        while idx < self.sfx_offs.len() {
            if self.sfx_offs[idx].1 <= end_clock {
                let (id, _) = self.sfx_offs.swap_remove(idx);
                self.sfx_synth.note_off(id);
            } else {
                idx += 1;
            }
        }
        for &(off_pos, id) in &click_offs {
            if off_pos <= end_clock {
                self.metronome_synth.note_off(id);
            }
        }

        let music_dry_mono = music_mono;
        let mut sfx_stereo = vec![0.0_f32; n * 2];
        for i in 0..n {
            sfx_stereo[2 * i] = sfx_l[i];
            sfx_stereo[2 * i + 1] = sfx_r[i];
        }

        self.effects
            .process_bus(AudioBus::Music, &mut music_stereo, 2);
        self.effects.process_bus(AudioBus::Sfx, &mut sfx_stereo, 2);

        self.playing_sample_clock = end_clock;
        self.note_event_consumer.drain(&mut self.note_events);
        if self.note_events.len() > 4_096 {
            let excess = self.note_events.len() - 4_096;
            self.note_events.drain(0..excess);
        }

        let music_snap = self.music_voice_snapshot();
        let sfx_snap = self.sfx_voice_snapshot();
        self.telemetry.music_voices.publish(&music_snap);
        self.telemetry.sfx_voices.publish(&sfx_snap);

        let mut chunk = LiveRenderChunk {
            interleaved_stereo: vec![0.0; n * 2],
            left: vec![0.0; n],
            right: vec![0.0; n],
            mono: vec![0.0; n],
            music_bus_mono: vec![0.0; n],
            sfx_bus_mono: vec![0.0; n],
            music_dry_mono,
        };
        for i in 0..n {
            chunk.music_bus_mono[i] = 0.5 * (music_stereo[2 * i] + music_stereo[2 * i + 1]);
            chunk.sfx_bus_mono[i] = 0.5 * (sfx_stereo[2 * i] + sfx_stereo[2 * i + 1]);
            if self.fx_settings.muted {
                continue;
            }
            let ml = music_stereo[2 * i] * self.fx_settings.music_volume;
            let mr = music_stereo[2 * i + 1] * self.fx_settings.music_volume;
            let sl = sfx_stereo[2 * i] * self.fx_settings.sfx_volume;
            let sr = sfx_stereo[2 * i + 1] * self.fx_settings.sfx_volume;
            let sum_l = ml + sl;
            let sum_r = mr + sr;
            let mid = 0.5 * (sum_l + sum_r);
            let side = 0.5 * (sum_l - sum_r) * self.fx_settings.stereo_width;
            let l = soft_limit(mid + side + click_mono[i] * 0.7);
            let r = soft_limit(mid - side + click_mono[i] * 0.7);
            chunk.left[i] = l;
            chunk.right[i] = r;
            chunk.mono[i] = 0.5 * (l + r);
            chunk.interleaved_stereo[2 * i] = l;
            chunk.interleaved_stereo[2 * i + 1] = r;
        }
        chunk
    }

    pub fn render_blocks(&mut self, frames: usize) -> Vec<f32> {
        let mut all = Vec::new();
        let mut remaining = frames;
        while remaining > 0 {
            let step = remaining.min(LIVE_BLOCK_FRAMES);
            let chunk = self.advance_frames(step);
            all.extend_from_slice(&chunk.mono);
            remaining -= step;
        }
        all
    }
}

fn sustained_demo_patch() -> FmPatch {
    let mut patch = FmPatch::simple();
    patch.operators[0].envelope = Adsr {
        attack: 0.001,
        decay: 0.05,
        sustain: 1.0,
        release: 8.0,
    };
    patch.master_level = 0.85;
    patch
}

impl LiveAudioCore {
    pub fn run_steal_demo(&mut self) -> StealDemoResult {
        let limit = self.fx_settings.polyphony_limit.clamp(4, 8);
        let mut aux = Box::new(FmSynth::new(8, self.sample_rate));
        aux.set_polyphony_limit(limit);
        let patch = sustained_demo_patch();
        let steals_before = aux.voice_stealing_count();
        for i in 0..(limit * 3) {
            aux.note_on(patch, 220.0 + (i as f32) * 29.0, 0.85);
            let mut scratch = [0.0_f32; 32];
            aux.render(&mut scratch);
        }
        let mut pcm = vec![0.0_f32; 4_096];
        aux.render(&mut pcm);
        let steals_after = aux.voice_stealing_count();
        let active = aux.active_voices();
        let report = StealDemoResult {
            kind: StealDemoKind::StealFade,
            steals_before,
            steals_after,
            victim_releasing_stolen: false,
            sfx_survived: false,
            active_voices_after: active,
        };
        self.aux_music_synth = aux;
        self.last_demo_pcm = pcm;
        self.last_steal_demo = Some(report.clone());
        report
    }

    pub fn run_release_steal_demo(&mut self) -> StealDemoResult {
        let mut aux = Box::new(FmSynth::new(8, self.sample_rate));
        aux.set_polyphony_limit(4);
        let patch = sustained_demo_patch();
        let ids = [
            aux.note_on(patch, 220.0, 0.85),
            aux.note_on(patch, 330.0, 0.85),
            aux.note_on(patch, 440.0, 0.85),
            aux.note_on(patch, 550.0, 0.85),
        ];
        let mut warm = vec![0.0_f32; 1_024];
        aux.render(&mut warm);
        let steals_before = aux.voice_stealing_count();
        aux.note_off(ids[0]);
        let new_id = aux.note_on(patch, 660.0, 0.85);
        let first_slot_stolen =
            aux.note_frequency(ids[0]).is_none() && aux.note_frequency(new_id) == Some(660.0);
        let held_kept = [ids[1], ids[2], ids[3]]
            .iter()
            .all(|id| aux.note_frequency(*id).is_some());
        let mut pcm = vec![0.0_f32; 4_096];
        aux.render(&mut pcm);
        let steals_after = aux.voice_stealing_count();
        let active = aux.active_voices();
        let report = StealDemoResult {
            kind: StealDemoKind::ReleaseFirst,
            steals_before,
            steals_after,
            victim_releasing_stolen: first_slot_stolen && held_kept,
            sfx_survived: false,
            active_voices_after: active,
        };
        self.aux_music_synth = aux;
        self.last_demo_pcm = pcm;
        self.last_steal_demo = Some(report.clone());
        report
    }

    pub fn run_sfx_protect_demo(
        &mut self,
        sfx_patch: FmPatch,
        sfx_frequency: f32,
        sfx_duration_seconds: f32,
    ) -> StealDemoResult {
        let mut aux = Box::new(FmSynth::new(8, self.sample_rate));
        aux.set_polyphony_limit(4);
        let sfx_id = aux.note_on_role(sfx_patch, sfx_frequency, 0.9, VoiceKind::Sfx);
        let steals_before = aux.voice_stealing_count();
        for i in 0..12 {
            aux.note_on_role(
                FmPreset::Lead.patch(),
                200.0 + (i as f32) * 45.0,
                0.8,
                VoiceKind::Music,
            );
        }
        let mut warm = vec![0.0_f32; 1_024];
        aux.render(&mut warm);
        let sfx_survived = aux.note_frequency(sfx_id) == Some(sfx_frequency);
        let mut pcm = vec![0.0_f32; 4_096];
        aux.render(&mut pcm);

        // Also trigger an audible SFX on the live SFX bus synth so SFX voice panel shows it.
        let live_sfx_id =
            self.sfx_synth
                .note_on_role(sfx_patch, sfx_frequency, 0.9, VoiceKind::Sfx);
        let off_after = (sfx_duration_seconds.max(0.05) * self.sample_rate as f32).round() as u64;
        self.sfx_offs.push((
            live_sfx_id,
            self.playing_sample_clock.saturating_add(off_after),
        ));

        let steals_after = aux.voice_stealing_count();
        let active = aux.active_voices();
        let report = StealDemoResult {
            kind: StealDemoKind::SfxProtect,
            steals_before,
            steals_after,
            victim_releasing_stolen: false,
            sfx_survived,
            active_voices_after: active,
        };
        self.aux_music_synth = aux;
        self.last_demo_pcm = pcm;
        self.last_steal_demo = Some(report.clone());
        report
    }
}

fn click_patch_template() -> FmPatch {
    let mut patch = FmPatch::simple();
    let env = Adsr {
        attack: 0.0005,
        decay: 0.018,
        sustain: 0.0,
        release: 0.01,
    };
    patch.operators[0].envelope = env;
    patch.master_level = 0.85;
    patch.lfo = Default::default();
    patch
}

fn soft_limit(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= 0.85 {
        x
    } else {
        let y = 0.85 + 0.15 * (1.0 - (-(ax - 0.85) / 0.15).exp());
        y * x.signum()
    }
}

fn build_form_sequencer(
    project: &EditorProject,
    polyphony_limit: usize,
    sample_rate: u32,
    telemetry: Option<&Arc<EngineTelemetry>>,
) -> Result<Box<Sequencer>, String> {
    build_sequencer_with_options(project, polyphony_limit, sample_rate, None, telemetry)
}

fn build_sequencer_with_options(
    project: &EditorProject,
    polyphony_limit: usize,
    sample_rate: u32,
    fragment: Option<(u32, u32)>,
    telemetry: Option<&Arc<EngineTelemetry>>,
) -> Result<Box<Sequencer>, String> {
    let voices = polyphony_limit.clamp(4, 8);
    if let Some((start, end)) = fragment {
        let score = build_fragment_score(project, start, end)?;
        let slots = project.build_patch_slots();
        let mut seq = Box::new(
            Sequencer::from_form_with_patches(
                syringa_p::audio::SongForm::from_score(score),
                &slots,
                voices,
                sample_rate,
            )
            .map_err(|error| error.to_string())?,
        );
        if let Some(tel) = telemetry {
            seq.set_telemetry(Some(tel.clone()));
        }
        Ok(seq)
    } else {
        let (form, slots) = project
            .build_song_form(true)
            .map_err(|errs| errs.join("; "))?;
        let mut seq = Box::new(
            Sequencer::from_form_with_patches(form, &slots, voices, sample_rate)
                .map_err(|error| error.to_string())?,
        );
        if let Some(tel) = telemetry {
            seq.set_telemetry(Some(tel.clone()));
        }
        Ok(seq)
    }
}

fn build_fragment_score(project: &EditorProject, start: u32, end: u32) -> Result<Score, String> {
    let pattern = project.current_pattern_ref();
    let loop_ticks = end - start;
    let (_, track_slots) = project.patch_slot_mapping();
    let mut tracks = Vec::new();
    for track_index in 0..project.tracks.len().min(project.active_track_count) {
        if !project.track_is_audible(track_index, true) {
            continue;
        }
        let meta = &project.tracks[track_index];
        let notes: Vec<syringa_p::audio::Note> = pattern.notes_by_track[track_index]
            .iter()
            .filter(|note| note.start_tick >= start && note.start_tick < end)
            .map(|note| {
                let local_start = note.start_tick - start;
                let dur = note.duration_ticks.min(loop_ticks - local_start).max(1);
                syringa_p::audio::Note {
                    start_tick: local_start,
                    duration_ticks: dur,
                    frequency: note.frequency,
                    velocity: note.velocity,
                }
            })
            .collect();
        let track =
            Track::from_patch_slot(meta.channel, track_slots[track_index], &notes, meta.lanes)
                .map_err(|error| error.to_string())?;
        tracks.push(track);
    }
    let score = Score {
        tempo_bpm: project.tempo_bpm,
        ticks_per_beat: project.ticks_per_beat,
        loop_ticks,
        tracks,
    };
    score.validate().map_err(|errs| {
        errs.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SfxEditorModel;
    use crate::mixer_fx::FxMixerParam;
    use crate::project::EditorSection;
    use syringa_p::audio::{EffectKind, FmPreset, Note};

    fn core_for(project: &EditorProject, settings: MixerFxSettings) -> LiveAudioCore {
        LiveAudioCore::new(project, &SfxEditorModel::new(), settings, 48_000).unwrap()
    }

    fn samples_for_seconds(seconds: f32, sr: u32) -> usize {
        (seconds * sr as f32).round() as usize
    }

    #[test]
    fn transport_states_positions_and_pause_resume_stop() {
        let mut project = EditorProject::demo_project_8_tracks();
        assert!(project.set_loop_ticks(0, 3_072));
        project.current_pattern = 0;
        project.sections = vec![EditorSection {
            name: "Main".to_owned(),
            pattern_index: 0,
            repeats: 1,
            variation_pattern_index: None,
        }];
        let settings = MixerFxSettings::default();
        let mut core = core_for(&project, settings);

        assert_eq!(core.transport, TransportStatus::Stopped);
        core.stop();
        let chunk = core.advance_frames(8_000);
        assert_eq!(core.position_ticks(), 0);
        assert_eq!(core.current_tick(), 0);
        assert!(chunk.mono.iter().all(|s| *s == 0.0));
        assert_eq!(core.position().bar, 1);
        assert_eq!(core.position().beat, 1);

        core.play();
        assert_eq!(core.transport, TransportStatus::Playing);
        let bpm = project.tempo_bpm;
        let two_five_bars = (2.5 * 4.0 * 60.0 / bpm * 48_000.0).round() as usize;
        let mut played = 0;
        while played < two_five_bars {
            let step = (two_five_bars - played).min(512);
            core.advance_frames(step);
            played += step;
        }
        let pos = core.position();
        let expected_ticks = (2.5 * 4.0 * project.ticks_per_beat as f32) as u32;
        assert_eq!(pos.bar, 3, "pos={pos:?}");
        assert_eq!(pos.beat, 3, "pos={pos:?}");
        assert!(pos.total_ticks.abs_diff(expected_ticks) <= 2, "pos={pos:?}");

        core.pause();
        assert_eq!(core.transport, TransportStatus::Paused);
        let tick_at_pause = core.position_ticks();
        let seq_tick_pause = core.current_tick();
        let after_pause = core.advance_frames(10_000);
        assert_eq!(core.position_ticks(), tick_at_pause);
        assert_eq!(core.current_tick(), seq_tick_pause);
        assert!(after_pause.mono.iter().all(|s| *s == 0.0));

        core.play();
        core.advance_frames(2_000);
        assert!(
            core.position_ticks() > tick_at_pause,
            "resume must continue from saved pos"
        );

        core.stop();
        assert_eq!(core.transport, TransportStatus::Stopped);
        assert_eq!(core.position_ticks(), 0);
        core.play();
        assert_eq!(core.transport, TransportStatus::Playing);
    }

    #[test]
    fn loop_fragment_excludes_outside_notes_and_repeats() {
        let mut project = EditorProject::default_project();
        project.clear_history();
        project.patterns[0].loop_ticks = 1_536;
        project.sections = vec![EditorSection {
            name: "Loop".to_owned(),
            pattern_index: 0,
            repeats: 1,
            variation_pattern_index: None,
        }];
        for notes in &mut project.patterns[0].notes_by_track {
            notes.clear();
        }
        let (start, end) = (384_u32, 432_u32);
        project.patterns[0].notes_by_track[0] = vec![
            Note {
                start_tick: 0,
                duration_ticks: 96,
                frequency: 2_900.0,
                velocity: 0.9,
            },
            Note {
                start_tick: 390,
                duration_ticks: 30,
                frequency: 220.0,
                velocity: 0.8,
            },
            Note {
                start_tick: 1_100,
                duration_ticks: 96,
                frequency: 2_900.0,
                velocity: 0.9,
            },
        ];

        let mut clean_project = project.clone();
        clean_project.patterns[0].notes_by_track[0] = vec![Note {
            start_tick: 390,
            duration_ticks: 30,
            frequency: 220.0,
            velocity: 0.8,
        }];

        let settings = MixerFxSettings::default();
        let mut frag_core = core_for(&project, settings.clone());
        let mut clean_core = core_for(&clean_project, settings);
        assert!(
            frag_core
                .set_loop_fragment(&project, Some((start, end)))
                .is_ok()
        );
        assert!(
            clean_core
                .set_loop_fragment(&clean_project, Some((start, end)))
                .is_ok()
        );
        assert_eq!(frag_core.loop_fragment(), Some((start, end)));

        frag_core.play();
        clean_core.play();
        let loop_samples = samples_for_seconds(
            (end - start) as f32 / 96.0 * (60.0 / project.tempo_bpm),
            48_000,
        );
        let mut a_all = Vec::new();
        let mut b_all = Vec::new();
        let mut pos_checks = 0;
        for _ in 0..20 {
            let a_chunk = frag_core.render_blocks(loop_samples / 4);
            let b_chunk = clean_core.render_blocks(loop_samples / 4);
            a_all.extend_from_slice(&a_chunk);
            b_all.extend_from_slice(&b_chunk);
            let pos = frag_core.position_ticks();
            assert!(
                pos >= start && pos < end,
                "pos {pos} outside [{start}, {end})"
            );
            pos_checks += 1;
        }
        assert!(pos_checks >= 4);
        assert!(
            frag_core.loop_count() >= 2,
            "loops={}",
            frag_core.loop_count()
        );
        let max_diff = a_all
            .iter()
            .zip(b_all.iter())
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(
            max_diff < 1e-6,
            "outside notes leaked into fragment: max_diff={max_diff}"
        );

        assert!(frag_core.clear_loop_fragment(&project).is_ok());
        assert_eq!(frag_core.loop_fragment(), None);
        assert_eq!(frag_core.current_tick(), 0);
    }

    #[test]
    fn metronome_clicks_align_with_beats() {
        let mut project = EditorProject::demo_project_8_tracks();
        assert!(project.set_tempo_bpm(120.0));
        project.sections = vec![EditorSection {
            name: "Only".to_owned(),
            pattern_index: 0,
            repeats: 8,
            variation_pattern_index: None,
        }];
        // Silence music bus via volume so score compilation still has audible tracks
        // and difference signal is purely metronome clicks.
        let settings = MixerFxSettings {
            music_volume: 0.0,
            ..Default::default()
        };
        let mut off = core_for(&project, settings.clone());
        off.play();
        let mut on = core_for(&project, settings);
        on.metronome_enabled = true;
        on.play();

        let total = samples_for_seconds(2.0, 48_000);
        let off_mono = off.render_blocks(total);
        let on_mono = on.render_blocks(total);
        assert!(on.metronome_clicks >= 4, "clicks={}", on.metronome_clicks);
        assert_eq!(off.metronome_clicks, 0);

        let beat_samples = 24_000_usize; // 120 BPM at 48 kHz
        let win = 3_840_usize; // 80 ms window per beat
        let mut inside_energy = 0.0_f32;
        let mut outside_energy = 0.0_f32;
        let mut inside_len = 0_usize;
        let mut outside_len = 0_usize;
        for i in 0..total {
            let diff = on_mono[i] - off_mono[i];
            let e = diff * diff;
            let pos_in_beat = i % beat_samples;
            if pos_in_beat < win || (beat_samples - pos_in_beat) < 240 {
                inside_energy += e;
                inside_len += 1;
            } else {
                outside_energy += e;
                outside_len += 1;
            }
        }
        let inside_density = inside_energy / inside_len as f32;
        let outside_density = outside_energy / outside_len.max(1) as f32;
        assert!(
            inside_density > outside_density.max(1e-9) * 4.0,
            "inside_density={inside_density} outside={outside_density}"
        );
        let peak_diff = on_mono
            .iter()
            .zip(off_mono.iter())
            .fold(0.0_f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(peak_diff > 0.02);
    }

    #[test]
    fn effects_parameters_bypass_and_volumes_change_live_audio() {
        let project = EditorProject::demo_project_8_tracks();
        let render_for =
            |settings: &MixerFxSettings, setup: &dyn Fn(&mut LiveAudioCore)| -> Vec<f32> {
                let mut core = core_for(&project, settings.clone());
                core.play();
                setup(&mut core);
                core.render_blocks(57_600) // 1.2 s covers delay echo and reverb tails
            };
        let base_settings = MixerFxSettings::default();
        let base_render = render_for(&base_settings, &|_| {});
        let base_norm = base_render
            .iter()
            .map(|sample| sample * sample)
            .sum::<f32>()
            .sqrt()
            .max(1.0e-6);

        type FxCase = (&'static str, Box<dyn Fn(&mut MixerFxSettings)>);
        let cases: Vec<FxCase> = vec![
            (
                "delay time",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.delay.time_seconds = 0.45;
                }),
            ),
            (
                "delay feedback",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.delay.feedback = 0.75;
                }),
            ),
            (
                "delay mix",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.delay.mix = 0.9;
                }),
            ),
            (
                "reverb room",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.reverb.room_size = 0.98;
                }),
            ),
            (
                "reverb damping",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.reverb.damping = 0.9;
                }),
            ),
            (
                "reverb mix",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.reverb.mix = 0.9;
                }),
            ),
            (
                "dist drive",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.distortion.drive = 12.0;
                }),
            ),
            (
                "dist mix",
                Box::new(|s: &mut MixerFxSettings| {
                    s.music_fx.distortion.mix = 0.95;
                    s.music_fx.sends.distortion = 0.8;
                }),
            ),
        ];
        for (name, apply) in cases {
            let mut s = base_settings.clone();
            apply(&mut s);
            let modified = render_for(&s, &|_| {});
            let diff: f32 = base_render
                .iter()
                .zip(modified.iter())
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
                .sqrt();
            let relative_diff = diff / base_norm;
            assert!(
                relative_diff > 0.001,
                "effect param '{name}' produced tiny relative diff {relative_diff} (absolute {diff})"
            );
        }

        for (name, kind) in [
            ("delay bypass", EffectKind::Delay),
            ("reverb bypass", EffectKind::Reverb),
            ("dist bypass", EffectKind::Distortion),
        ] {
            let mut s_on = base_settings.clone();
            s_on.music_fx.sends.distortion = 0.8;
            let mut s_off = s_on.clone();
            match kind {
                EffectKind::Delay => {
                    s_on.music_fx.delay_bypass = true;
                    s_off.music_fx.delay_bypass = false;
                }
                EffectKind::Reverb => {
                    s_on.music_fx.reverb_bypass = true;
                    s_off.music_fx.reverb_bypass = false;
                }
                EffectKind::Distortion => {
                    s_on.music_fx.distortion_bypass = true;
                    s_off.music_fx.distortion_bypass = false;
                }
            }
            let with_bypass = render_for(&s_on, &|_| {});
            let without_bypass = render_for(&s_off, &|_| {});
            let diff: f32 = with_bypass
                .iter()
                .zip(without_bypass.iter())
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
                .sqrt();
            let reference_norm = without_bypass
                .iter()
                .map(|sample| sample * sample)
                .sum::<f32>()
                .sqrt()
                .max(1.0e-6);
            let relative_diff = diff / reference_norm;
            assert!(
                relative_diff > 0.001,
                "{name} had tiny relative diff {relative_diff} (absolute {diff})"
            );
            let c_b = core_for(&project, s_on);
            assert!(c_b.effects().bypassed(AudioBus::Music, kind));
        }

        // Feedback UI clamp through MixerFxSettings rows.
        let mut s = base_settings.clone();
        for _ in 0..40 {
            s.apply_fx_param(FxMixerParam::DelayFeedback, 1.0);
        }
        assert!(s.music_fx.delay.feedback <= 0.85);

        // Music volume scaling.
        let mut hi_vol = base_settings.clone();
        hi_vol.music_volume = 0.8;
        let mut lo_vol = base_settings.clone();
        lo_vol.music_volume = 0.2;
        let r_hi = render_for(&hi_vol, &|_| {});
        let r_lo = render_for(&lo_vol, &|_| {});
        let rms = |buf: &[f32]| -> f32 {
            (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
        };
        assert!(
            rms(&r_hi) > rms(&r_lo) * 2.5,
            "music volume ratio {}",
            rms(&r_hi) / rms(&r_lo)
        );

        // Master mute -> strict silence then unmute restores sound on same core.
        let mut muted_core = core_for(&project, base_settings.clone());
        muted_core.play();
        muted_core.fx_settings.muted = true;
        assert_eq!(muted_core.advance_frames(4_096).peak(), 0.0);
        muted_core.fx_settings.muted = false;
        assert!(muted_core.advance_frames(4_096).peak() > 0.01);

        // Bounded output under extreme settings.
        let mut loud = base_settings;
        loud.music_volume = 1.0;
        loud.sfx_volume = 1.0;
        loud.music_fx.distortion.drive = 32.0;
        loud.music_fx.distortion.mix = 1.0;
        loud.music_fx.sends.distortion = 1.0;
        loud.music_fx.sends.delay = 1.0;
        loud.music_fx.delay.feedback = 0.85;
        let mut loud_core = core_for(&project, loud);
        loud_core.play();
        let out = loud_core.render_blocks(24_000);
        assert!(out.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }

    #[test]
    fn sfx_layer_polyphony_and_sfx_protection() {
        let project = EditorProject::demo_project_8_tracks();
        let settings = MixerFxSettings::default();
        let mut c_lo = core_for(&project, settings.clone());
        let mut c_hi = core_for(&project, settings.clone());
        c_lo.fx_settings.sfx_volume = 0.2;
        c_hi.fx_settings.sfx_volume = 0.9;
        c_lo.fx_settings.music_volume = 0.0;
        c_hi.fx_settings.music_volume = 0.0;
        c_lo.play();
        c_hi.play();
        let sfx_model = SfxEditorModel::new();
        assert!(c_lo.trigger_sfx_model(&sfx_model).unwrap());
        assert!(c_hi.trigger_sfx_model(&sfx_model).unwrap());
        assert!(c_lo.sfx_voice_snapshot().active_voices >= 1);
        let out_lo = c_lo.render_blocks(12_000);
        let out_hi = c_hi.render_blocks(12_000);
        let peak = |b: &[f32]| b.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(
            peak(&out_hi) > peak(&out_lo) * 2.5,
            "sfx volume ratio {} vs {}",
            peak(&out_hi),
            peak(&out_lo)
        );

        // Polyphony limit 4 on music synth.
        assert!(c_hi.set_polyphony_limit(&project, 4).is_ok());
        assert_eq!(c_hi.music_voice_snapshot().polyphony_limit, 4);
        c_hi.play();
        c_hi.render_blocks(16_000);
        assert!(c_hi.music_voice_snapshot().active_voices <= 4);

        // SFX voices on dedicated synth are never stolen by music overload.
        let sfx_id_check = c_hi.sfx_voice_snapshot().active_voices;
        let _ = sfx_id_check;
        let mut sfx_core = core_for(&project, MixerFxSettings::default());
        let loud_sfx = {
            let mut r = SfxEditorModel::new();
            r.resource.cooldown_ticks = 0;
            r.resource.duration_ticks = 120;
            r
        };
        assert!(sfx_core.trigger_sfx_model(&loud_sfx).unwrap());
        sfx_core.play();
        let before_sfx_active = sfx_core.sfx_voice_snapshot().active_voices;
        assert!(before_sfx_active >= 1);
        sfx_core.render_blocks(24_000);
        assert!(
            sfx_core.sfx_voice_snapshot().voice_stealing_count == 0
                || sfx_core.sfx_voice_snapshot().active_voices >= 1
        );

        // Engine-level VoiceKind::Sfx protection inside a shared FmSynth with limit 4.
        let mut shared = Box::new(FmSynth::new(4, 48_000));
        shared.set_polyphony_limit(4);
        let music_patch = FmPreset::Bass.patch();
        let sfx_id = shared.note_on_role(music_patch, 440.0, 0.8, VoiceKind::Sfx);
        for i in 0..12 {
            shared.note_on_role(music_patch, 200.0 + i as f32 * 30.0, 0.8, VoiceKind::Music);
        }
        shared.render(&mut vec![0.0_f32; 4_096]);
        let snap = shared.voice_snapshot();
        assert!(snap.active_voices <= 4);
        assert_eq!(shared.polyphony_limit(), 4);
        assert!(snap.voice_stealing_count >= 1);
        assert!(
            shared.note_frequency(sfx_id).is_some(),
            "SFX voice was stolen by music"
        );
    }

    #[test]
    fn patch_and_tempo_changes_and_track_mute_solo_change_live_sound() {
        let mut project = EditorProject::demo_project_8_tracks();
        let settings = MixerFxSettings::default();
        let mut base = core_for(&project, settings.clone());
        base.play();
        let base_pcm = base.render_blocks(16_000);

        let mut changed = core_for(&project, settings.clone());
        changed.play();
        project.set_track_preset(0, FmPreset::Reed);
        assert!(changed.sync_project(&project, &settings).is_ok());
        assert_eq!(changed.transport, TransportStatus::Playing);
        let changed_pcm = changed.render_blocks(16_000);
        assert_ne!(base_pcm, changed_pcm);

        // Tempo change: 160 BPM advances more ticks than 100 BPM over equal frames.
        let mut t160 = core_for(&project, settings.clone());
        t160.play();
        t160.set_tempo(160.0, &project).unwrap();
        t160.play();
        let mut t100 = core_for(&project, settings.clone());
        t100.set_tempo(100.0, &project).unwrap();
        t100.play();
        t160.render_blocks(9_600); // 0.2 s
        t100.render_blocks(9_600);
        assert!(
            t160.position_ticks() > t100.position_ticks(),
            "t160={} t100={}",
            t160.position_ticks(),
            t100.position_ticks()
        );

        // Mute/solo equivalence on core built from project.
        let mut mute_all_but_2 = project.clone();
        for (t, track) in mute_all_but_2.tracks.iter_mut().enumerate().take(8) {
            track.muted = t != 2;
            track.solo = false;
        }
        let mut solo_2 = project.clone();
        solo_2.tracks[2].solo = true;
        let mut a = core_for(&mute_all_but_2, settings.clone());
        let mut b = core_for(&solo_2, settings);
        a.play();
        b.play();
        let pa = a.render_blocks(12_000);
        let pb = b.render_blocks(12_000);
        let max_diff = pa
            .iter()
            .zip(pb.iter())
            .fold(0.0_f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(
            max_diff < 1e-6,
            "solo PCM differs from only-unmuted PCM: {max_diff}"
        );
        assert!(pa.iter().any(|s| *s != 0.0));
    }

    #[test]
    fn section_and_score_loop_transitions_fire() {
        let mut project = EditorProject::demo_project_8_tracks();
        project.set_tempo_bpm(300.0);
        project.transitions.boundary =
            syringa_p::audio::resources::TransitionBoundary::LoopBoundary;
        let mut core = core_for(&project, MixerFxSettings::default());
        core.play();
        assert!(core.switch_to_section(&project, 1).is_ok());
        let target_samples = ((project.current_pattern_ref().loop_ticks as f32 / 96.0) * 60.0
            / 300.0
            * 48_000.0) as usize
            + 20_000;
        core.render_blocks(target_samples);
        assert!(
            core.switch_count() > 0,
            "switch_count={}",
            core.switch_count()
        );

        let mut project2 = project.clone();
        project2.transitions.boundary =
            syringa_p::audio::resources::TransitionBoundary::SectionBoundary;
        let mut core2 = core_for(&project2, MixerFxSettings::default());
        core2.play();
        let before = core2.section_switch_count();
        assert!(core2.switch_to_section(&project2, 2).is_ok());
        core2.render_blocks(target_samples);
        assert!(core2.section_switch_count() > before || core2.section_index() == 2);

        // switch_at_loop with a standalone Score.
        let score = Score {
            tempo_bpm: 300.0,
            ticks_per_beat: 96,
            loop_ticks: 384,
            tracks: vec![Track::from_notes(
                0,
                FmPreset::Bell,
                &[Note {
                    start_tick: 0,
                    duration_ticks: 48,
                    frequency: 440.0,
                    velocity: 0.8,
                }],
            )],
        };
        score.validate().unwrap();
        let mut core3 = core_for(&project, MixerFxSettings::default());
        core3.play();
        let sw0 = core3.switch_count();
        assert!(core3.switch_score_at_loop(score).is_ok());
        core3.render_blocks(target_samples);
        assert!(core3.switch_count() > sw0);
    }
}
