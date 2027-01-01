//! Multi-section audio diagnostics panel and stateful `AudioDebugOverlay`.

use super::{
    AudioGraphWindow, BusLevels, EffectReturnLevels, EffectsMixerInput, EffectsMixerPanelOptions,
    EnvelopePanelOptions, GraphViewMode, LiveAudioBuffer, NoteSpan, NoteTimelineAnomalies,
    NoteTimelineOptions, OutputLoadInput, OutputLoadOptions, PhasePanelOptions, RecordingCursor,
    SfxEventOutcome, SfxEventRecord, SfxPanelOptions, SpectrumPanelOptions, VoiceHistory,
    VoiceHistorySample, VoicePanelOptions, WaveformPanelOptions, draw_effects_mixer_panel,
    draw_envelope_panel, draw_note_timeline_panel, draw_output_load_panel, draw_phase_panel,
    draw_sfx_events_panel, draw_spectrum_panel, draw_viz_rect, draw_viz_rect_stroke,
    draw_voice_polyphony_panel, draw_waveform_panel, note_spans_from_events,
};
use super::{VIZ_BORDER, VIZ_PANEL_BG, VIZ_TEXT};
use crate::audio::analysis::TimelineLanes;
use crate::audio::telemetry::{
    EffectsSnapshot, EngineTelemetry, OutputMetricsSnapshot, SequencerNoteEvent, SequencerSnapshot,
    SfxEngineSnapshot, SignalSource, VoiceSnapshot,
};
use crate::audio::{AudioEffects, VoiceKind};
use crate::graphics::text::{TextRun, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Scene, VectorPoint};

/// Owned snapshot of every instrument telemetry store plus measured bus levels.
#[derive(Debug, Clone)]
pub struct AudioDiagnosticsSnapshot {
    pub music_voices: VoiceSnapshot,
    pub sfx_voices: VoiceSnapshot,
    pub sequencer: SequencerSnapshot,
    pub sfx: SfxEngineSnapshot,
    pub effects: EffectsSnapshot,
    pub metrics: OutputMetricsSnapshot,
    pub music_bus: BusLevels,
    pub sfx_bus: BusLevels,
    pub return_levels: EffectReturnLevels,
    pub music_muted: bool,
    pub sfx_muted: bool,
    pub queue_fill_ratio: f32,
}

impl Default for AudioDiagnosticsSnapshot {
    fn default() -> Self {
        Self {
            music_voices: VoiceSnapshot::default(),
            sfx_voices: VoiceSnapshot {
                kind: VoiceKind::Sfx,
                ..VoiceSnapshot::default()
            },
            sequencer: SequencerSnapshot::default(),
            sfx: SfxEngineSnapshot::default(),
            effects: EffectsSnapshot::capture(&AudioEffects::new(48_000)),
            metrics: OutputMetricsSnapshot {
                underrun_count: 0,
                stream_errors: 0,
                render_block_ns: 0,
                budget_ns: 10_000_000,
                budget_overruns: 0,
            },
            music_bus: BusLevels::default(),
            sfx_bus: BusLevels::default(),
            return_levels: EffectReturnLevels::default(),
            music_muted: false,
            sfx_muted: false,
            queue_fill_ratio: 0.0,
        }
    }
}

impl AudioDiagnosticsSnapshot {
    /// Reads all atomic stores of `EngineTelemetry` without touching PCM taps.
    pub fn from_telemetry(telemetry: &EngineTelemetry) -> Self {
        Self {
            music_voices: telemetry.music_voices.read(),
            sfx_voices: telemetry.sfx_voices.read(),
            sequencer: telemetry.sequencer.read(),
            sfx: telemetry.sfx.read(),
            effects: telemetry.effects.read(),
            metrics: telemetry.metrics.read(),
            ..Self::default()
        }
    }
}

/// Borrowed inputs for rendering all sections of `AudioDiagnosticsPanel`.
#[derive(Debug, Clone, Copy)]
pub struct AudioPanelData<'a> {
    pub sample_rate: u32,
    pub window: AudioGraphWindow<'a>,
    pub dry_signal: &'a [f32],
    pub wet_signal: &'a [f32],
    pub snapshot: &'a AudioDiagnosticsSnapshot,
    pub music_muted: bool,
    pub sfx_muted: bool,
    pub queue_fill_ratio: f32,
    pub voice_history: &'a [VoiceHistorySample],
    pub metrics_history: &'a [(f32, f32)],
    pub queue_history: &'a [(f32, f32)],
    pub timeline: &'a TimelineLanes,
    pub note_spans: Option<&'a [NoteSpan]>,
    pub sfx_events: &'a [SfxEventRecord],
    pub timeline_time_range: (f32, f32),
}

/// Selection of sections shown by the multi-section panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioPanelPreset {
    /// All 9 required graph sections in a 3x3 grid.
    Full,
    /// Signal graphs only (waveform, envelope, spectrum, phase) in 2x2.
    SignalOnly,
    /// Waveform, spectrum, voices, and output load in 2x2.
    Compact,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioPanelOptions {
    pub preset: AudioPanelPreset,
    pub waveform: WaveformPanelOptions,
    pub envelope: EnvelopePanelOptions,
    pub spectrum: SpectrumPanelOptions,
    pub phase: PhasePanelOptions,
    pub voices: VoicePanelOptions,
    pub notes: NoteTimelineOptions,
    pub sfx: SfxPanelOptions,
    pub effects: EffectsMixerPanelOptions,
    pub load: OutputLoadOptions,
}

impl Default for AudioPanelOptions {
    fn default() -> Self {
        Self {
            preset: AudioPanelPreset::Full,
            waveform: WaveformPanelOptions::default(),
            envelope: EnvelopePanelOptions::default(),
            spectrum: SpectrumPanelOptions::default(),
            phase: PhasePanelOptions::default(),
            voices: VoicePanelOptions::default(),
            notes: NoteTimelineOptions::default(),
            sfx: SfxPanelOptions::default(),
            effects: EffectsMixerPanelOptions::default(),
            load: OutputLoadOptions::default(),
        }
    }
}

/// Stateless compositor of the audio diagnostic sections into a single `Scene`.
#[derive(Debug, Clone)]
pub struct AudioDiagnosticsPanel {
    pub options: AudioPanelOptions,
}

impl Default for AudioDiagnosticsPanel {
    fn default() -> Self {
        Self::new(AudioPanelOptions::default())
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioPanelSummary {
    pub sections_drawn: usize,
    pub commands_added: usize,
    pub anomalies: NoteTimelineAnomalies,
    pub budget_exceeded: bool,
    pub clipping: bool,
}

impl AudioDiagnosticsPanel {
    pub fn new(options: AudioPanelOptions) -> Self {
        Self { options }
    }

    pub fn draw_into(
        &self,
        font: &VectorFont<'_>,
        scene: &mut Scene,
        frame_rect: UiRect,
        data: &AudioPanelData<'_>,
    ) -> AudioPanelSummary {
        let commands_before = scene.commands.len();
        let fw = (frame_rect.max.x - frame_rect.min.x).abs();
        let fh = (frame_rect.max.y - frame_rect.min.y).abs();
        draw_viz_rect(
            scene,
            frame_rect,
            crate::graphics::Color {
                a: 0.95,
                ..VIZ_PANEL_BG
            },
        );
        draw_viz_rect_stroke(scene, frame_rect, VIZ_BORDER, fh * 0.002);

        let header_style = TextStyle {
            font_size: (fh * 0.024).clamp(0.12, 0.5),
            line_height: fh * 0.03,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        };
        let mode_label = match data.timeline_time_range {
            (start, end) if (end - start - data.window.duration_seconds).abs() < 0.02 => {
                format!("t {:.3}s  win {:.3}s", start, data.window.duration_seconds)
            }
            _ => String::new(),
        };
        TextRun {
            origin: VectorPoint::new(frame_rect.min.x + fw * 0.01, frame_rect.max.y - fh * 0.034),
            color: VIZ_TEXT,
            style: header_style,
        }
        .draw(
            font,
            scene,
            &format!(
                "Audio Diagnostics  {mode_label}  peak {:.1}dBFS",
                dbfs(data.window.left)
            ),
        );

        let header_h = fh * 0.05;
        let content = UiRect::new(
            VectorPoint::new(frame_rect.min.x + fw * 0.006, frame_rect.min.y + fh * 0.006),
            VectorPoint::new(frame_rect.max.x - fw * 0.006, frame_rect.max.y - header_h),
        );
        let (cols, rows, section_indices): (usize, usize, Vec<usize>) = match self.options.preset {
            AudioPanelPreset::Full => (3, 3, (0..9).collect()),
            AudioPanelPreset::SignalOnly => (2, 2, vec![0, 1, 2, 3]),
            AudioPanelPreset::Compact => (2, 2, vec![0, 2, 4, 8]),
        };
        let cw = (content.max.x - content.min.x).abs();
        let ch = (content.max.y - content.min.y).abs();
        let gap_x = cw * 0.006;
        let gap_y = ch * 0.008;
        let cell_w = (cw - gap_x * (cols - 1) as f32) / cols as f32;
        let cell_h = (ch - gap_y * (rows - 1) as f32) / rows as f32;

        let mut summary = AudioPanelSummary::default();
        for (index, section) in section_indices.into_iter().enumerate() {
            let col = index % cols;
            let row = index / cols;
            let left = content.min.x + col as f32 * (cell_w + gap_x);
            let top = content.max.y - row as f32 * (cell_h + gap_y);
            let cell_rect = UiRect::new(
                VectorPoint::new(left, top - cell_h),
                VectorPoint::new(left + cell_w, top),
            );
            match section {
                0 => {
                    let s = draw_waveform_panel(
                        font,
                        scene,
                        cell_rect,
                        &data.window,
                        data.sample_rate,
                        &self.options.waveform,
                    );
                    if s.clip_ranges > 0 {
                        summary.clipping = true;
                    }
                }
                1 => {
                    let s = draw_envelope_panel(
                        font,
                        scene,
                        cell_rect,
                        &data.window,
                        data.sample_rate,
                        &self.options.envelope,
                    );
                    if s.clipping {
                        summary.clipping = true;
                    }
                }
                2 => {
                    let _ = draw_spectrum_panel(
                        font,
                        scene,
                        cell_rect,
                        &data.window,
                        data.sample_rate,
                        &self.options.spectrum,
                    );
                }
                3 => {
                    let _ =
                        draw_phase_panel(font, scene, cell_rect, &data.window, &self.options.phase);
                }
                4 => {
                    let _ = draw_voice_polyphony_panel(
                        font,
                        scene,
                        cell_rect,
                        Some(&data.snapshot.music_voices),
                        Some(&data.snapshot.sfx_voices),
                        data.voice_history,
                        &self.options.voices,
                    );
                }
                5 => {
                    let mut note_options = self.options.notes.clone();
                    note_options.time_range = data.timeline_time_range;
                    let s = draw_note_timeline_panel(
                        font,
                        scene,
                        cell_rect,
                        data.timeline,
                        data.note_spans,
                        Some(&data.snapshot.sequencer),
                        &note_options,
                    );
                    summary.anomalies = s.anomalies;
                }
                6 => {
                    let mut sfx_options = self.options.sfx.clone();
                    sfx_options.time_range = data.timeline_time_range;
                    let _ = draw_sfx_events_panel(
                        font,
                        scene,
                        cell_rect,
                        Some(&data.snapshot.sfx),
                        data.sfx_events,
                        &sfx_options,
                    );
                }
                7 => {
                    let input = EffectsMixerInput {
                        snapshot: Some(&data.snapshot.effects),
                        music_bus: data.snapshot.music_bus,
                        sfx_bus: data.snapshot.sfx_bus,
                        returns: data.snapshot.return_levels,
                        music_muted: data.music_muted || data.snapshot.music_muted,
                        sfx_muted: data.sfx_muted || data.snapshot.sfx_muted,
                        dry: data.dry_signal,
                        wet: data.wet_signal,
                    };
                    let _ = draw_effects_mixer_panel(
                        font,
                        scene,
                        cell_rect,
                        &input,
                        &self.options.effects,
                    );
                }
                _ => {
                    let load_input = OutputLoadInput {
                        metrics: &data.snapshot.metrics,
                        queue_fill_ratio: data.queue_fill_ratio,
                        render_ratio_history: data.metrics_history,
                        queue_history: data.queue_history,
                    };
                    let s = draw_output_load_panel(
                        font,
                        scene,
                        cell_rect,
                        &load_input,
                        &self.options.load,
                    );
                    if s.overloaded() {
                        summary.budget_exceeded = true;
                    }
                }
            }
            summary.sections_drawn += 1;
        }
        summary.commands_added = scene.commands.len() - commands_before;
        summary
    }

    pub fn to_scene(
        &self,
        font: &VectorFont<'_>,
        viewport_px: (f32, f32),
        world_height: f32,
        data: &AudioPanelData<'_>,
    ) -> Scene {
        let world_h = world_height.max(4.0);
        let half_h = world_h * 0.485;
        let half_w = half_h * (viewport_px.0.max(1.0) / viewport_px.1.max(1.0));
        let camera = crate::graphics::vector::Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(viewport_px.0.max(1.0), viewport_px.1.max(1.0)),
            world_height: world_h,
        };
        let mut scene = Scene::new(crate::graphics::Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
        self.draw_into(
            font,
            &mut scene,
            UiRect::new(
                VectorPoint::new(-half_w, -half_h),
                VectorPoint::new(half_w, half_h),
            ),
            data,
        );
        scene
    }
}

fn dbfs(samples: &[f32]) -> f32 {
    let peak = samples.iter().fold(0.0_f32, |acc, s| {
        acc.max(if s.is_finite() { s.abs() } else { 0.0 })
    });
    if peak <= 1e-6 {
        -120.0
    } else {
        (20.0 * peak.log10()).max(-120.0)
    }
}

fn lane_template() -> TimelineLanes {
    let mut lanes = TimelineLanes::default();
    for channel in 0..8 {
        lanes.add_lane(format!("track_{channel}"), format!("Track {channel}"));
    }
    lanes
}

fn push_bounded<T>(vec: &mut Vec<T>, value: T, capacity: usize) {
    if vec.len() >= capacity {
        let excess = vec.len() + 1 - capacity;
        vec.drain(..excess);
    }
    vec.push(value);
}

fn drain_level(
    taps: &crate::audio::telemetry::SignalTapHub,
    source: SignalSource,
    scratch: &mut Vec<f32>,
) -> BusLevels {
    scratch.clear();
    taps.drain(source, scratch);
    BusLevels::from_pcm(scratch)
}

/// Which clock a `AudioDebugOverlay` renders from: live tail or recorded window cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    Live,
    Recording,
}

/// Stateful engine audio debug overlay, composited into a host `Scene` by `AudioDebugOverlay`.
///
/// Automatic capture (`update_from_telemetry`) runs only while `enabled`; recorded history
/// continues to accumulate while enabled even in `Recording` view mode, so entering playback
/// never shows an empty window. All sections use the same drawing code in both modes.
pub struct AudioDebugOverlay {
    enabled: bool,
    pub mode: OverlayMode,
    pub cursor: RecordingCursor,
    pub live_window_seconds: f32,
    pub panel: AudioDiagnosticsPanel,
    pub snapshot: AudioDiagnosticsSnapshot,
    buffer: LiveAudioBuffer,
    dry_buffer: LiveAudioBuffer,
    wet_buffer: LiveAudioBuffer,
    voice_history: VoiceHistory,
    metrics_history: Vec<(f32, f32)>,
    queue_history: Vec<(f32, f32)>,
    sfx_events: Vec<SfxEventRecord>,
    note_events: Vec<SequencerNoteEvent>,
    note_spans_cache: Vec<NoteSpan>,
    lane_template: TimelineLanes,
    last_sfx_counters: [u64; 3],
    last_sfx_active: u32,
    scratch: Vec<f32>,
}

impl Default for AudioDebugOverlay {
    fn default() -> Self {
        Self::new(48_000, 4.0)
    }
}

impl AudioDebugOverlay {
    pub fn new(sample_rate: u32, retention_seconds: f32) -> Self {
        Self {
            enabled: false,
            mode: OverlayMode::Live,
            cursor: RecordingCursor::default(),
            live_window_seconds: 0.25,
            panel: AudioDiagnosticsPanel::default(),
            snapshot: AudioDiagnosticsSnapshot::default(),
            buffer: LiveAudioBuffer::new(sample_rate, retention_seconds),
            dry_buffer: LiveAudioBuffer::new(sample_rate, retention_seconds),
            wet_buffer: LiveAudioBuffer::new(sample_rate, retention_seconds),
            voice_history: VoiceHistory::new(256),
            metrics_history: Vec::with_capacity(256),
            queue_history: Vec::with_capacity(256),
            sfx_events: Vec::with_capacity(512),
            note_events: Vec::with_capacity(8192),
            note_spans_cache: Vec::new(),
            lane_template: lane_template(),
            last_sfx_counters: [0; 3],
            last_sfx_active: 0,
            scratch: Vec::with_capacity(8192),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn toggle(&mut self) -> bool {
        self.enabled = !self.enabled;
        self.enabled
    }

    pub fn sample_rate(&self) -> u32 {
        self.buffer.sample_rate()
    }

    pub fn buffer(&self) -> &LiveAudioBuffer {
        &self.buffer
    }

    pub fn set_preset(&mut self, preset: AudioPanelPreset) {
        self.panel.options.preset = preset;
    }

    pub fn mode(&self) -> OverlayMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: OverlayMode) {
        self.mode = mode;
        if mode == OverlayMode::Recording {
            let total = self.buffer.total_duration_seconds();
            self.cursor = RecordingCursor {
                start_seconds: (total - self.cursor.window_seconds).max(0.0),
                window_seconds: self.cursor.window_seconds,
            }
            .sanitized(total);
        }
    }

    pub fn toggle_mode(&mut self) -> OverlayMode {
        let next = match self.mode {
            OverlayMode::Live => OverlayMode::Recording,
            OverlayMode::Recording => OverlayMode::Live,
        };
        self.set_mode(next);
        next
    }

    pub fn seek_seconds(&mut self, start_seconds: f32) {
        if self.mode != OverlayMode::Recording {
            self.mode = OverlayMode::Recording;
        }
        self.cursor.seek_seconds(start_seconds);
        self.cursor = self.cursor.sanitized(self.buffer.total_duration_seconds());
    }

    pub fn pan_seconds(&mut self, delta_seconds: f32) {
        if self.mode != OverlayMode::Recording {
            self.mode = OverlayMode::Recording;
        }
        self.cursor.pan_seconds(delta_seconds);
        self.cursor = self.cursor.sanitized(self.buffer.total_duration_seconds());
    }

    pub fn zoom(&mut self, factor: f32) {
        match self.mode {
            OverlayMode::Live => {
                if factor.is_finite() && factor > 0.0 {
                    self.live_window_seconds =
                        (self.live_window_seconds / factor).clamp(0.01, 60.0);
                }
            }
            OverlayMode::Recording => {
                self.cursor.zoom(factor);
                self.cursor = self.cursor.sanitized(self.buffer.total_duration_seconds());
            }
        }
    }

    pub fn set_queue_fill_ratio(&mut self, ratio: f32) {
        if ratio.is_finite() {
            self.snapshot.queue_fill_ratio = ratio.clamp(0.0, 1.0);
        }
    }

    /// Explicit PCM push (works regardless of `enabled`, e.g. loading a recording for review).
    pub fn record_pcm_stereo(&mut self, left: &[f32], right: &[f32]) {
        self.buffer.push_stereo(left, right);
    }

    pub fn record_pcm_mono(&mut self, mono: &[f32]) {
        self.buffer.push_mono(mono);
    }

    pub fn push_note_events(&mut self, events: &[SequencerNoteEvent]) {
        for &event in events {
            if self.note_events.len() >= 8192 {
                self.note_events.drain(..1024);
            }
            self.note_events.push(event);
        }
    }

    pub fn push_sfx_event(&mut self, event: SfxEventRecord) {
        push_bounded(&mut self.sfx_events, event, 512);
    }

    /// Captures live PCM and telemetry snapshots while enabled (UI/caller thread only).
    pub fn update_from_telemetry(
        &mut self,
        telemetry: &EngineTelemetry,
        left_pcm: &[f32],
        right_pcm: &[f32],
    ) {
        if !self.enabled {
            return;
        }
        self.record_pcm_stereo(left_pcm, right_pcm);

        let music_levels = drain_level(&telemetry.taps, SignalSource::MusicBus, &mut self.scratch);
        let sfx_levels = drain_level(&telemetry.taps, SignalSource::SfxBus, &mut self.scratch);
        let delay_ret = drain_level(
            &telemetry.taps,
            SignalSource::DelayReturn,
            &mut self.scratch,
        )
        .rms;
        let reverb_ret = drain_level(
            &telemetry.taps,
            SignalSource::ReverbReturn,
            &mut self.scratch,
        )
        .rms;
        let dist_ret = drain_level(
            &telemetry.taps,
            SignalSource::DistortionReturn,
            &mut self.scratch,
        )
        .rms;
        self.scratch.clear();
        telemetry
            .taps
            .drain(SignalSource::EffectsInput, &mut self.scratch);
        self.dry_buffer.push_mono(&self.scratch);
        self.scratch.clear();
        telemetry
            .taps
            .drain(SignalSource::EffectOutput, &mut self.scratch);
        self.wet_buffer.push_mono(&self.scratch);

        self.snapshot = AudioDiagnosticsSnapshot {
            music_voices: telemetry.music_voices.read(),
            sfx_voices: telemetry.sfx_voices.read(),
            sequencer: telemetry.sequencer.read(),
            sfx: telemetry.sfx.read(),
            effects: telemetry.effects.read(),
            metrics: telemetry.metrics.read(),
            music_bus: music_levels,
            sfx_bus: sfx_levels,
            return_levels: EffectReturnLevels {
                delay: delay_ret,
                reverb: reverb_ret,
                distortion: dist_ret,
            },
            queue_fill_ratio: self.snapshot.queue_fill_ratio,
            ..self.snapshot.clone()
        };

        let time = self.buffer.total_duration_seconds();
        self.voice_history.record(time, &self.snapshot.music_voices);
        let ratio = if self.snapshot.metrics.budget_ns > 0 {
            self.snapshot.metrics.render_block_ns as f32 / self.snapshot.metrics.budget_ns as f32
        } else {
            0.0
        };
        push_bounded(&mut self.metrics_history, (time, ratio), 256);
        push_bounded(
            &mut self.queue_history,
            (time, self.snapshot.queue_fill_ratio),
            256,
        );

        let counters = [
            self.snapshot.sfx.rate_limited_events,
            self.snapshot.sfx.suppressed_events,
            self.snapshot.sfx.dropped_events,
        ];
        for (index, &counter) in counters.iter().enumerate() {
            let delta = counter.saturating_sub(self.last_sfx_counters[index]).min(4);
            for _ in 0..delta {
                let outcome = match index {
                    0 => SfxEventOutcome::RateLimited,
                    1 => SfxEventOutcome::CooldownSuppressed,
                    _ => SfxEventOutcome::Dropped,
                };
                self.push_sfx_event(SfxEventRecord {
                    time_seconds: time,
                    category: index as u16,
                    label: format!("{outcome:?}"),
                    outcome,
                    active_instances: self.snapshot.sfx.active_instances,
                });
            }
        }
        if self.snapshot.sfx.active_instances > self.last_sfx_active {
            let added = (self.snapshot.sfx.active_instances - self.last_sfx_active).min(4);
            for _ in 0..added {
                self.push_sfx_event(SfxEventRecord {
                    time_seconds: time,
                    category: 3,
                    label: "played".into(),
                    outcome: SfxEventOutcome::Played,
                    active_instances: self.snapshot.sfx.active_instances,
                });
            }
        }
        self.last_sfx_counters = counters;
        self.last_sfx_active = self.snapshot.sfx.active_instances;
    }

    /// Draws the overlay into a host `Scene` using its camera bounds; no-op when disabled.
    pub fn draw_overlay(&mut self, font: &VectorFont<'_>, scene: &mut Scene) -> AudioPanelSummary {
        if !self.enabled {
            return AudioPanelSummary::default();
        }
        self.cursor = self.cursor.sanitized(self.buffer.total_duration_seconds());
        let view_mode = match self.mode {
            OverlayMode::Live => GraphViewMode::Live {
                window_seconds: self.live_window_seconds,
            },
            OverlayMode::Recording => GraphViewMode::Recording {
                cursor: self.cursor,
            },
        };
        let window = self.buffer.window(view_mode);
        let dry_window = self.dry_buffer.window(view_mode);
        let wet_window = self.wet_buffer.window(view_mode);
        let end_time = self
            .buffer
            .total_duration_seconds()
            .max(window.start_seconds + window.duration_seconds);
        self.note_spans_cache =
            note_spans_from_events(&self.note_events, end_time, self.buffer.sample_rate());
        let timeline_range = (
            window.start_seconds,
            window.start_seconds + window.duration_seconds.max(0.05),
        );

        let camera = scene.camera;
        let half_h = camera.world_height.max(1.0) * 0.5;
        let half_w = half_h * (camera.viewport.x / camera.viewport.y.max(1.0)).max(0.5);
        let margin = half_h * 0.025;
        let frame_rect = UiRect::new(
            VectorPoint::new(
                camera.center.x - half_w + margin,
                camera.center.y - half_h + margin,
            ),
            VectorPoint::new(
                camera.center.x + half_w - margin,
                camera.center.y + half_h - margin,
            ),
        );

        let data = AudioPanelData {
            sample_rate: self.buffer.sample_rate(),
            window,
            dry_signal: dry_window.left,
            wet_signal: wet_window.left,
            snapshot: &self.snapshot,
            music_muted: self.snapshot.music_muted,
            sfx_muted: self.snapshot.sfx_muted,
            queue_fill_ratio: self.snapshot.queue_fill_ratio,
            voice_history: self.voice_history.samples(),
            metrics_history: &self.metrics_history,
            queue_history: &self.queue_history,
            timeline: &self.lane_template,
            note_spans: Some(&self.note_spans_cache),
            sfx_events: &self.sfx_events,
            timeline_time_range: timeline_range,
        };
        self.panel.draw_into(font, scene, frame_rect, &data)
    }

    /// Standalone scene of the current overlay state (for examples/tests without a host camera).
    pub fn to_scene(
        &self,
        font: &VectorFont<'_>,
        viewport_px: (f32, f32),
        world_height: f32,
    ) -> Scene {
        let view_mode = match self.mode {
            OverlayMode::Live => GraphViewMode::Live {
                window_seconds: self.live_window_seconds,
            },
            OverlayMode::Recording => GraphViewMode::Recording {
                cursor: self.cursor,
            },
        };
        let window = self.buffer.window(view_mode);
        let dry_window = self.dry_buffer.window(view_mode);
        let wet_window = self.wet_buffer.window(view_mode);
        let timeline_range = (
            window.start_seconds,
            window.start_seconds + window.duration_seconds.max(0.05),
        );
        let data = AudioPanelData {
            sample_rate: self.buffer.sample_rate(),
            window,
            dry_signal: dry_window.left,
            wet_signal: wet_window.left,
            snapshot: &self.snapshot,
            music_muted: self.snapshot.music_muted,
            sfx_muted: self.snapshot.sfx_muted,
            queue_fill_ratio: self.snapshot.queue_fill_ratio,
            voice_history: self.voice_history.samples(),
            metrics_history: &self.metrics_history,
            queue_history: &self.queue_history,
            timeline: &self.lane_template,
            note_spans: None,
            sfx_events: &self.sfx_events,
            timeline_time_range: timeline_range,
        };
        self.panel.to_scene(font, viewport_px, world_height, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{
        AudioBus, AudioEffects, EffectKind, EngineTelemetry, FmPatch, FmSynth,
        OfflineAudioRenderer, Score, Sequencer, SongForm,
    };
    use crate::graphics::Color;
    use crate::graphics::vector::{Camera2, VectorPoint};
    use std::sync::Arc;

    #[test]
    fn full_panel_draws_nine_sections_in_live_and_recording_from_engine_telemetry() {
        let sr = 48_000_u32;
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(true);

        let mut music_synth = FmSynth::new(8, sr);
        music_synth.set_telemetry(VoiceKind::Music, Some(Arc::clone(&telemetry)));
        let _ = music_synth.note_on(FmPatch::lead(), 261.63, 0.6);
        let _ = music_synth.note_on(FmPatch::bell(), 392.0, 0.5);
        let mut sfx_synth = FmSynth::new(4, sr);
        sfx_synth.set_telemetry(VoiceKind::Sfx, Some(Arc::clone(&telemetry)));
        let _ = sfx_synth.note_on(FmPatch::kick(), 110.0, 0.9);

        let form = SongForm::from_score(Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 16,
            tracks: vec![crate::audio::Track::from_notes(
                0,
                crate::audio::FmPreset::Bass,
                &[crate::audio::Note {
                    start_tick: 0,
                    duration_ticks: 4,
                    frequency: 110.0,
                    velocity: 0.8,
                }],
            )],
        });
        let mut sequencer = Sequencer::from_form(form, 8, sr).unwrap();
        sequencer.set_telemetry(Some(Arc::clone(&telemetry)));
        sequencer.set_cue_ids(Some(3), Some(4));

        let mut effects = AudioEffects::new(sr);
        effects.set_telemetry(Some(Arc::clone(&telemetry)));
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.4);
        effects.set_send(AudioBus::Music, EffectKind::Reverb, 0.3);

        let mut left_pcm = Vec::new();
        let mut right_pcm = Vec::new();
        let mut renderer = OfflineAudioRenderer::new(sr, 512);
        let audio = renderer.render_synth(&mut music_synth, sr as usize * 2);
        for frame in audio.samples.chunks(2) {
            left_pcm.push(frame[0]);
            right_pcm.push(frame[1]);
        }
        // Render SFX and sequencer blocks and feed taps to keep telemetry populated.
        let mut sfx_pcm = [0.0_f32; 512];
        let mut seq_pcm = [0.0_f32; 512];
        for _ in 0..20 {
            sfx_synth.render(&mut sfx_pcm);
            sequencer.render(&mut seq_pcm);
            effects.process_bus(AudioBus::Music, &mut seq_pcm, 1);
            telemetry.metrics.publish(&OutputMetricsSnapshot {
                underrun_count: 0,
                stream_errors: 0,
                render_block_ns: 2_500_000,
                budget_ns: 10_000_000,
                budget_overruns: 0,
            });
        }

        let font = VectorFont::neurocast().unwrap();
        let mut overlay = AudioDebugOverlay::new(sr, 4.0);
        overlay.set_enabled(true);
        overlay.snapshot = AudioDiagnosticsSnapshot::from_telemetry(&telemetry);
        overlay.record_pcm_stereo(&left_pcm, &right_pcm);
        overlay.update_from_telemetry(&telemetry, &left_pcm, &right_pcm);

        // Live overlay on a non-centered host camera.
        let camera = Camera2 {
            center: VectorPoint::new(40.0, -15.0),
            viewport: VectorPoint::new(1600.0, 900.0),
            world_height: 14.0,
        };
        let mut host_scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let live_summary = overlay.draw_overlay(&font, &mut host_scene);
        assert_eq!(live_summary.sections_drawn, 9, "{live_summary:?}");
        assert!(live_summary.commands_added > 1000);
        assert!(live_summary.commands_added < 40_000);
        let mesh = host_scene.tessellate().expect("overlay tessellates");
        let max_clip_x = mesh
            .vertices
            .iter()
            .map(|v| {
                camera
                    .world_to_clip(VectorPoint::new(v.position[0], v.position[1]))
                    .x
                    .abs()
            })
            .fold(0.0_f32, f32::max);
        let max_clip_y = mesh
            .vertices
            .iter()
            .map(|v| {
                camera
                    .world_to_clip(VectorPoint::new(v.position[0], v.position[1]))
                    .y
                    .abs()
            })
            .fold(0.0_f32, f32::max);
        assert!(
            max_clip_x <= 1.001 && max_clip_y <= 1.001,
            "overlay exceeds clip: max_x={max_clip_x}, max_y={max_clip_y}"
        );

        // Recording mode with seek/zoom uses same rendering path.
        overlay.set_mode(OverlayMode::Recording);
        overlay.seek_seconds(0.3);
        overlay.zoom(1.5);
        let cursor_snapshot = overlay.cursor;
        let mut host_scene_rec = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let rec_summary = overlay.draw_overlay(&font, &mut host_scene_rec);
        assert_eq!(rec_summary.sections_drawn, 9);
        assert!(rec_summary.commands_added > 1000);
        assert!(cursor_snapshot.start_seconds >= 0.0);

        // Disabled overlay adds nothing.
        overlay.set_enabled(false);
        let mut empty_scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let disabled = overlay.draw_overlay(&font, &mut empty_scene);
        assert_eq!(disabled.sections_drawn, 0);
        assert_eq!(empty_scene.commands.len(), 0);

        // Presets reduce section counts and render cleanly via to_scene.
        overlay.set_enabled(true);
        overlay.set_preset(AudioPanelPreset::SignalOnly);
        let compact = overlay.to_scene(&font, (1280.0, 800.0), 12.0);
        assert!(!compact.tessellate().unwrap().indices.is_empty());
        overlay.set_preset(AudioPanelPreset::Compact);
        let compact2 = overlay.to_scene(&font, (1280.0, 800.0), 12.0);
        assert!(!compact2.tessellate().unwrap().indices.is_empty());
        assert!(
            compact.tessellate().unwrap().indices.len()
                < compact2.tessellate().unwrap().indices.len() * 3
        );
    }

    #[test]
    fn snapshot_from_telemetry_and_overload_flags_work() {
        let telemetry = EngineTelemetry::new(1024);
        telemetry.metrics.publish(&OutputMetricsSnapshot {
            underrun_count: 3,
            stream_errors: 1,
            render_block_ns: 20_000_000,
            budget_ns: 10_000_000,
            budget_overruns: 5,
        });
        let snap = AudioDiagnosticsSnapshot::from_telemetry(&telemetry);
        assert_eq!(snap.metrics.underrun_count, 3);
        assert_eq!(snap.metrics.budget_overruns, 5);

        let font = VectorFont::neurocast().unwrap();
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1200.0, 800.0),
            world_height: 10.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let mut overlay = AudioDebugOverlay::default();
        overlay.set_enabled(true);
        overlay.snapshot = snap;
        overlay.record_pcm_mono(&[0.2_f32; 4096]);
        let summary = overlay.draw_overlay(&font, &mut scene);
        assert!(summary.budget_exceeded);
    }
}
