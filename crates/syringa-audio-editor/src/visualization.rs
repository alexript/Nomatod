//! Shared visualization model and panel-call functions built strictly from
//! `syringa-p` engine graph panels (same draw code for Live and Recording).

use syringa_p::audio::analysis::TimelineLanes;
use syringa_p::audio::comparison::draw_spectrogram_heatmap_panel;
use syringa_p::audio::spectrogram::Spectrogram;
use syringa_p::audio::telemetry::{
    EffectsSnapshot, OutputMetricsSnapshot, SequencerSnapshot, VoiceSnapshot,
};
use syringa_p::audio::viz::{
    AudioGraphWindow, BusLevels, EffectReturnLevels, EffectsMixerInput, EffectsMixerPanelOptions,
    EnvelopePanelOptions, GraphViewMode, NoteSpan, NoteTimelineOptions, OutputLoadInput,
    OutputLoadOptions, RecordingCursor, SpectrumPanelOptions, VoiceHistorySample,
    VoicePanelOptions, WaveformPanelOptions, draw_effects_mixer_panel, draw_envelope_panel,
    draw_note_timeline_panel, draw_output_load_panel, draw_spectrum_panel,
    draw_voice_polyphony_panel, draw_waveform_panel,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::ui::UiRect;
use syringa_p::graphics::vector::{Scene, VectorPoint};

pub const LIVE_GRAPH_WINDOW_SECONDS: f32 = 0.5;
pub const RECORDING_CAPACITY_SECONDS: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewGraphPage {
    Signal,
    TracksEffects,
}

impl OverviewGraphPage {
    pub const ALL: [Self; 2] = [Self::Signal, Self::TracksEffects];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Signal => "Signal",
            Self::TracksEffects => "Tracks & FX",
        }
    }

    pub fn step(self, direction: i32) -> Self {
        let idx = Self::ALL.iter().position(|p| *p == self).unwrap_or(0) as i32;
        Self::ALL[(idx + direction).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphViewState {
    pub mode: GraphViewMode,
    pub cursor: RecordingCursor,
    pub live_window_seconds: f32,
    pub page: OverviewGraphPage,
    pub recording_duration_seconds: f32,
}

impl Default for GraphViewState {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphViewState {
    pub fn new() -> Self {
        Self {
            mode: GraphViewMode::Live {
                window_seconds: LIVE_GRAPH_WINDOW_SECONDS,
            },
            cursor: RecordingCursor {
                start_seconds: 0.0,
                window_seconds: LIVE_GRAPH_WINDOW_SECONDS,
            },
            live_window_seconds: LIVE_GRAPH_WINDOW_SECONDS,
            page: OverviewGraphPage::Signal,
            recording_duration_seconds: 0.0,
        }
    }

    pub fn is_recording(&self) -> bool {
        matches!(self.mode, GraphViewMode::Recording { .. })
    }

    pub fn mode_title(&self) -> &'static str {
        if self.is_recording() {
            "Recording"
        } else {
            "Live"
        }
    }

    pub fn set_mode(&mut self, mode: GraphViewMode) {
        match mode {
            GraphViewMode::Live { window_seconds } => {
                self.live_window_seconds = window_seconds.max(0.05);
                self.mode = GraphViewMode::Live {
                    window_seconds: self.live_window_seconds.clamp(0.05, 5.0),
                };
            }
            GraphViewMode::Recording { cursor } => {
                self.cursor = cursor.sanitized(self.recording_duration_seconds.max(0.05));
                self.mode = GraphViewMode::Recording {
                    cursor: self.cursor,
                };
            }
        }
    }

    pub fn toggle_mode(&mut self) {
        if self.is_recording() {
            self.mode = GraphViewMode::Live {
                window_seconds: self.live_window_seconds.clamp(0.05, 5.0),
            };
        } else {
            let dur = self.recording_duration_seconds.max(0.05);
            let mut cursor = self.cursor;
            if cursor.start_seconds <= 0.0 {
                cursor.start_seconds = (dur - cursor.window_seconds).max(0.0);
            }
            self.cursor = cursor.sanitized(dur);
            self.mode = GraphViewMode::Recording {
                cursor: self.cursor,
            };
        }
    }

    pub fn seek_recording(&mut self, seconds: f32) {
        self.cursor.seek_seconds(seconds);
        self.sanitize_cursor();
        self.sync_mode();
    }

    pub fn pan_recording(&mut self, delta_seconds: f32) {
        self.cursor.pan_seconds(delta_seconds);
        self.sanitize_cursor();
        self.sync_mode();
    }

    /// `factor > 1.0` zooms in (shrinks window), `0 < factor < 1.0` zooms out.
    pub fn zoom_recording(&mut self, factor: f32) {
        self.cursor.zoom(factor);
        self.sanitize_cursor();
        self.sync_mode();
    }

    pub fn next_page(&mut self) {
        self.page = self.page.step(1);
    }

    pub fn prev_page(&mut self) {
        self.page = self.page.step(-1);
    }

    pub fn effective_mode(&self) -> GraphViewMode {
        if self.is_recording() {
            GraphViewMode::Recording {
                cursor: self
                    .cursor
                    .sanitized(self.recording_duration_seconds.max(0.05)),
            }
        } else {
            GraphViewMode::Live {
                window_seconds: self.live_window_seconds.clamp(0.05, 5.0),
            }
        }
    }

    fn sanitize_cursor(&mut self) {
        self.cursor = self
            .cursor
            .sanitized(self.recording_duration_seconds.max(0.05));
    }

    fn sync_mode(&mut self) {
        self.mode = if self.is_recording() {
            GraphViewMode::Recording {
                cursor: self.cursor,
            }
        } else {
            GraphViewMode::Live {
                window_seconds: self.live_window_seconds.clamp(0.05, 5.0),
            }
        };
    }
}

/// All engine-panel inputs bundled so page/export functions share one call path.
pub struct EnginePanelInputs<'a> {
    pub sample_rate: u32,
    pub window: AudioGraphWindow<'a>,
    pub spectrogram: &'a Spectrogram,
    pub music_voices: VoiceSnapshot,
    pub sfx_voices: VoiceSnapshot,
    pub voice_history: &'a [VoiceHistorySample],
    pub timeline: &'a TimelineLanes,
    pub spans: &'a [NoteSpan],
    pub sequencer: Option<&'a SequencerSnapshot>,
    pub timeline_range_seconds: (f32, f32),
    pub effects_snapshot: &'a EffectsSnapshot,
    pub music_bus_levels: BusLevels,
    pub sfx_bus_levels: BusLevels,
    pub returns: EffectReturnLevels,
    pub dry: &'a [f32],
    pub wet: &'a [f32],
    pub music_muted: bool,
    pub sfx_muted: bool,
    pub output_metrics: &'a OutputMetricsSnapshot,
    pub queue_fill_ratio: f32,
    pub render_ratio_history: &'a [(f32, f32)],
    pub queue_history: &'a [(f32, f32)],
}

pub fn grid_2x2(rects: (f32, f32, f32, f32)) -> [UiRect; 4] {
    let (x0, y0, x1, y1) = rects;
    let gap = 0.18;
    let w = (x1 - x0 - gap) * 0.5;
    let h = (y1 - y0 - gap) * 0.5;
    [
        UiRect::new(
            VectorPoint::new(x0, y0 + h + gap),
            VectorPoint::new(x0 + w, y1),
        ),
        UiRect::new(
            VectorPoint::new(x0 + w + gap, y0 + h + gap),
            VectorPoint::new(x1, y1),
        ),
        UiRect::new(VectorPoint::new(x0, y0), VectorPoint::new(x0 + w, y0 + h)),
        UiRect::new(
            VectorPoint::new(x0 + w + gap, y0),
            VectorPoint::new(x1, y0 + h),
        ),
    ]
}

pub fn export_dashboard_rects(width: u32, height: u32) -> [UiRect; 6] {
    let world_h = 12.0_f32;
    let half_w = 0.5 * world_h * (width.max(1) as f32 / height.max(1) as f32);
    let x0 = -half_w + 0.25;
    let x1 = half_w - 0.25;
    let y0 = -5.85_f32;
    let y1 = 5.45_f32;
    let gx = 0.22;
    let gy = 0.25;
    let cw = (x1 - x0 - 2.0 * gx) / 3.0;
    let ch = (y1 - y0 - gy) * 0.5;
    let mut out = [UiRect::new(VectorPoint::default(), VectorPoint::default()); 6];
    for row in 0..2 {
        for col in 0..3 {
            let cx = x0 + col as f32 * (cw + gx);
            let top = y1 - row as f32 * (ch + gy);
            out[row * 3 + col] = UiRect::new(
                VectorPoint::new(cx, top - ch),
                VectorPoint::new(cx + cw, top),
            );
        }
    }
    out
}

fn draw_waveform_and_spectrum(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    wave_rect: UiRect,
    spec_rect: UiRect,
    inputs: &EnginePanelInputs<'_>,
) {
    let window = &inputs.window;
    let sr = inputs.sample_rate;
    draw_waveform_panel(
        font,
        scene,
        wave_rect,
        window,
        sr,
        &WaveformPanelOptions {
            max_points: 256,
            ..Default::default()
        },
    );
    draw_spectrum_panel(
        font,
        scene,
        spec_rect,
        window,
        sr,
        &SpectrumPanelOptions {
            fft_size: 1024,
            ..Default::default()
        },
    );
}

/// Default Overview page (`Signal`): Waveform, FFT spectrum, Spectrogram, Voices.
/// Shared across Live and Recording via the `AudioGraphWindow` in `inputs`.
pub fn draw_signal_overview_page(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rects: &[UiRect; 4],
    inputs: &EnginePanelInputs<'_>,
) {
    draw_waveform_and_spectrum(font, scene, rects[0], rects[1], inputs);
    draw_spectrogram_heatmap_panel(font, scene, rects[2], inputs.spectrogram);
    draw_voice_polyphony_panel(
        font,
        scene,
        rects[3],
        Some(&inputs.music_voices),
        Some(&inputs.sfx_voices),
        inputs.voice_history,
        &VoicePanelOptions {
            max_curve_points: 180,
        },
    );
}

/// Second Overview page (`TracksEffects`): Note timeline, Effects mixer, Output load, Envelope.
pub fn draw_tracks_effects_page(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rects: &[UiRect; 4],
    inputs: &EnginePanelInputs<'_>,
) {
    draw_note_timeline_panel(
        font,
        scene,
        rects[0],
        inputs.timeline,
        Some(inputs.spans),
        inputs.sequencer,
        &NoteTimelineOptions {
            time_range: inputs.timeline_range_seconds,
            ..Default::default()
        },
    );
    draw_effects_mixer_panel(
        font,
        scene,
        rects[1],
        &EffectsMixerInput {
            snapshot: Some(inputs.effects_snapshot),
            music_bus: inputs.music_bus_levels,
            sfx_bus: inputs.sfx_bus_levels,
            returns: inputs.returns,
            music_muted: inputs.music_muted,
            sfx_muted: inputs.sfx_muted,
            dry: inputs.dry,
            wet: inputs.wet,
        },
        &EffectsMixerPanelOptions::default(),
    );
    draw_output_load_panel(
        font,
        scene,
        rects[2],
        &OutputLoadInput {
            metrics: inputs.output_metrics,
            queue_fill_ratio: inputs.queue_fill_ratio,
            render_ratio_history: inputs.render_ratio_history,
            queue_history: inputs.queue_history,
        },
        &OutputLoadOptions::default(),
    );
    draw_envelope_panel(
        font,
        scene,
        rects[3],
        &inputs.window,
        inputs.sample_rate,
        &EnvelopePanelOptions::default(),
    );
}

/// Full 3x2 diagnostic sheet for SVG/PNG export (one heatmap on the sheet).
pub fn draw_export_diagnostic_sheet(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    width: u32,
    height: u32,
    inputs: &EnginePanelInputs<'_>,
) {
    scene.clear = Color::rgba(0.03, 0.045, 0.075, 1.0);
    let rects = export_dashboard_rects(width, height);
    draw_waveform_and_spectrum(font, scene, rects[0], rects[1], inputs);
    draw_spectrogram_heatmap_panel(font, scene, rects[2], inputs.spectrogram);
    draw_voice_polyphony_panel(
        font,
        scene,
        rects[3],
        Some(&inputs.music_voices),
        Some(&inputs.sfx_voices),
        inputs.voice_history,
        &VoicePanelOptions::default(),
    );
    draw_note_timeline_panel(
        font,
        scene,
        rects[4],
        inputs.timeline,
        Some(inputs.spans),
        inputs.sequencer,
        &NoteTimelineOptions {
            time_range: inputs.timeline_range_seconds,
            ..Default::default()
        },
    );
    draw_effects_mixer_panel(
        font,
        scene,
        rects[5],
        &EffectsMixerInput {
            snapshot: Some(inputs.effects_snapshot),
            music_bus: inputs.music_bus_levels,
            sfx_bus: inputs.sfx_bus_levels,
            returns: inputs.returns,
            music_muted: inputs.music_muted,
            sfx_muted: inputs.sfx_muted,
            dry: inputs.dry,
            wet: inputs.wet,
        },
        &EffectsMixerPanelOptions::default(),
    );
}
