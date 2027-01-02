//! Vector audio diagnostic panels rendered by the engine's own `Scene`/`Renderer` pipeline.
//!
//! Every graph draws vector paths and vector text in world coordinates inside a caller
//! supplied `UiRect`, so the same drawing code works for live telemetry views, recorded
//! buffer playback, standalone panels, and overlays composited into a host scene.

use super::analysis::{
    DefectConfig, EnvelopeSeries, SpectrumAnalyzer, WindowFunction, detect_defects,
    stereo_correlation,
};
use super::spectrogram::{SpectrogramConfig, SpectrogramFrequencyScale};
use super::telemetry::{
    EffectsSnapshot, OutputMetricsSnapshot, SequencerSnapshot, SfxEngineSnapshot, VoiceSnapshot,
};
use crate::graphics::Color;
use crate::graphics::text::{TextRun, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};

mod effects_load_panels;
mod instrument_panels;
mod overlay_panel;
pub use effects_load_panels::*;
pub use instrument_panels::*;
pub use overlay_panel::*;

pub const VIZ_CYAN: Color = Color::rgba(0.32, 0.86, 0.92, 1.0);
pub const VIZ_AMBER: Color = Color::rgba(0.98, 0.72, 0.24, 1.0);
pub const VIZ_GREEN: Color = Color::rgba(0.38, 0.9, 0.52, 1.0);
pub const VIZ_RED: Color = Color::rgba(0.98, 0.34, 0.32, 1.0);
pub const VIZ_MAGENTA: Color = Color::rgba(0.88, 0.42, 0.88, 1.0);
pub const VIZ_VIOLET: Color = Color::rgba(0.52, 0.56, 0.98, 1.0);
pub const VIZ_TEXT: Color = Color::rgba(0.86, 0.91, 0.96, 1.0);
pub const VIZ_MUTED_TEXT: Color = Color::rgba(0.62, 0.7, 0.8, 1.0);
pub const VIZ_GRID: Color = Color::rgba(0.2, 0.27, 0.36, 0.85);
pub const VIZ_PANEL_BG: Color = Color::rgba(0.04, 0.055, 0.085, 0.96);
pub const VIZ_PLOT_BG: Color = Color::rgba(0.025, 0.035, 0.055, 1.0);
pub const VIZ_BORDER: Color = Color::rgba(0.28, 0.38, 0.52, 1.0);

const DEFAULT_MAX_POLYLINE_POINTS: usize = 2048;

/// One entry in a graph legend.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioLegendItem {
    pub label: String,
    pub color: Color,
}

impl AudioLegendItem {
    pub fn new(label: impl Into<String>, color: Color) -> Self {
        Self {
            label: label.into(),
            color,
        }
    }
}

/// Mapped plotting area inside a panel frame with world-coordinate helpers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotArea {
    pub rect: UiRect,
    pub x_min: f32,
    pub x_max: f32,
    pub y_min: f32,
    pub y_max: f32,
}

impl PlotArea {
    pub fn map_point(&self, x: f32, y: f32) -> VectorPoint {
        let x_span = (self.x_max - self.x_min).abs().max(1e-6);
        let y_span = (self.y_max - self.y_min).abs().max(1e-6);
        let tx = ((x - self.x_min) / x_span).clamp(-0.05, 1.05);
        let ty = ((y - self.y_min) / y_span).clamp(-0.05, 1.05);
        VectorPoint::new(
            self.rect.min.x + (self.rect.max.x - self.rect.min.x) * tx,
            self.rect.min.y + (self.rect.max.y - self.rect.min.y) * ty,
        )
    }

    pub fn map_unit(&self, tx: f32, ty: f32) -> VectorPoint {
        VectorPoint::new(
            self.rect.min.x
                + (self.rect.max.x - self.rect.min.x) * if tx.is_finite() { tx } else { 0.0 },
            self.rect.min.y
                + (self.rect.max.y - self.rect.min.y) * if ty.is_finite() { ty } else { 0.0 },
        )
    }

    pub fn unit_point(&self, position: VectorPoint) -> (f32, f32) {
        let width = (self.rect.max.x - self.rect.min.x).max(1e-6);
        let height = (self.rect.max.y - self.rect.min.y).max(1e-6);
        (
            ((position.x - self.rect.min.x) / width).clamp(0.0, 1.0),
            ((position.y - self.rect.min.y) / height).clamp(0.0, 1.0),
        )
    }

    pub fn draw_polyline(
        &self,
        scene: &mut Scene,
        points: &[(f32, f32)],
        color: Color,
        width: f32,
        max_points: usize,
    ) -> usize {
        let cap = max_points.max(2);
        if points.len() < 2 {
            return 0;
        }
        let stride = if points.len() > cap {
            (points.len() - 1).div_ceil(cap - 1).max(1)
        } else {
            1
        };
        let mut path: Option<VectorPath> = None;
        let mut drawn = 0_usize;
        for (index, &(x, y)) in points.iter().enumerate() {
            if index % stride != 0 && index + 1 != points.len() {
                continue;
            }
            let fx = if x.is_finite() { x } else { self.x_min };
            let fy = if y.is_finite() { y } else { self.y_min };
            let point = self.map_point(fx, fy);
            match &mut path {
                None => path = Some(VectorPath::new(point)),
                Some(path) => {
                    path.line_to(point);
                }
            }
            drawn += 1;
        }
        if let Some(path) = path {
            scene.draw(
                path,
                Transform2::IDENTITY,
                Paint::Stroke(Stroke { color, width }),
            );
        }
        drawn
    }

    pub fn draw_vertical_marker(&self, scene: &mut Scene, x: f32, color: Color, width: f32) {
        let point = self.map_point(x, self.y_min);
        draw_viz_line(
            scene,
            point.x,
            self.rect.min.y,
            point.x,
            self.rect.max.y,
            color,
            width,
        );
    }

    pub fn draw_horizontal_marker(&self, scene: &mut Scene, y: f32, color: Color, width: f32) {
        let point = self.map_point(self.x_min, y);
        draw_viz_line(
            scene,
            self.rect.min.x,
            point.y,
            self.rect.max.x,
            point.y,
            color,
            width,
        );
    }
}

/// Draws panel background, title, legend, axes with units and grid; returns inner plot area.
/// Draws text scaled down when necessary so its layout width never exceeds `max_width`.
pub fn draw_fitted_text(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    origin: VectorPoint,
    text: &str,
    mut style: TextStyle,
    color: Color,
    max_width: f32,
) {
    let layout = font.layout(text, style);
    if layout.width > max_width.max(0.01) && layout.width > 1e-6 {
        let ratio = (max_width / layout.width).clamp(0.15, 1.0);
        style.font_size *= ratio;
        style.line_height *= ratio;
    }
    TextRun {
        origin,
        color,
        style,
    }
    .draw(font, scene, text);
}

/// Title, axis ranges/units, and legend describing one framed graph panel.
#[derive(Debug, Clone, Copy)]
pub struct AudioAxesSpec<'a> {
    pub title: &'a str,
    pub x_range: (f32, f32),
    pub x_unit: &'a str,
    pub y_range: (f32, f32),
    pub y_unit: &'a str,
    pub legend: &'a [AudioLegendItem],
}

pub fn draw_audio_frame(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    spec: AudioAxesSpec<'_>,
) -> PlotArea {
    let title = spec.title;
    let x_range = spec.x_range;
    let x_unit = spec.x_unit;
    let y_range = spec.y_range;
    let y_unit = spec.y_unit;
    let legend = spec.legend;
    let frame = normalized_ui_rect(frame_rect);
    let width = (frame.max.x - frame.min.x).max(0.1);
    let height = (frame.max.y - frame.min.y).max(0.1);
    let font_size = (height * 0.085).max(0.04);
    let label_style = TextStyle {
        font_size: font_size * 0.86,
        line_height: font_size,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };

    draw_viz_rect(scene, frame, VIZ_PANEL_BG);
    draw_viz_rect_stroke(scene, frame, VIZ_BORDER, (height * 0.008).max(0.005));

    let left_pad = width * 0.13;
    let right_pad = (width * 0.035).max(height * 0.06);
    let top_pad = (height * 0.26).max(font_size * 2.2).min(height * 0.34);
    let bottom_pad = (height * 0.2).max(font_size * 1.8).min(height * 0.3);
    let plot_rect = UiRect::new(
        VectorPoint::new(
            frame.min.x + left_pad,
            (frame.min.y + bottom_pad).min(frame.max.y - height * 0.2),
        ),
        VectorPoint::new(
            (frame.max.x - right_pad).max(frame.min.x + left_pad + width * 0.2),
            (frame.max.y - top_pad).max(frame.min.y + height * 0.3),
        ),
    );

    let area = PlotArea {
        rect: plot_rect,
        x_min: x_range.0.min(x_range.1),
        x_max: x_range.0.max(x_range.1).max(x_range.0 + 1e-6),
        y_min: y_range.0.min(y_range.1),
        y_max: y_range.0.max(y_range.1).max(y_range.0 + 1e-6),
    };

    draw_viz_rect(scene, plot_rect, VIZ_PLOT_BG);

    let text_origin_y = frame.max.y - font_size * 1.45;
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(frame.min.x + width * 0.015, text_origin_y),
        title,
        TextStyle {
            font_size,
            line_height: font_size * 1.2,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        VIZ_TEXT,
        width * 0.33,
    );

    let mut legend_x = plot_rect.min.x + (plot_rect.max.x - plot_rect.min.x) * 0.35;
    let legend_y = text_origin_y;
    for item in legend.iter().take(6) {
        let swatch = (font_size * 0.65).max(0.03);
        let item_w = font.layout(&item.label, label_style).width;
        if legend_x + swatch + font_size * 0.3 + item_w > plot_rect.max.x {
            break;
        }
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(legend_x, legend_y + font_size * 0.1),
                VectorPoint::new(legend_x + swatch, legend_y + font_size * 0.75),
            ),
            item.color,
        );
        legend_x += swatch + font_size * 0.3;
        TextRun {
            origin: VectorPoint::new(legend_x, legend_y),
            color: VIZ_TEXT,
            style: label_style,
        }
        .draw(font, scene, &item.label);
        legend_x += item_w + font_size * 1.1;
    }

    for i in 0..=4_usize {
        let frac = i as f32 / 4.0;
        let y = plot_rect.min.y + (plot_rect.max.y - plot_rect.min.y) * frac;
        let value = area.y_min + (area.y_max - area.y_min) * frac;
        draw_viz_line(
            scene,
            plot_rect.min.x,
            y,
            plot_rect.max.x,
            y,
            VIZ_GRID,
            0.008 * (height / 4.0),
        );
        TextRun {
            origin: VectorPoint::new(frame.min.x + width * 0.008, y - font_size * 0.35),
            color: VIZ_MUTED_TEXT,
            style: label_style,
        }
        .draw(font, scene, &format_axis_value(value, y_unit));
    }

    for i in 0..=4_usize {
        let frac = i as f32 / 4.0;
        let x = plot_rect.min.x + (plot_rect.max.x - plot_rect.min.x) * frac;
        let value = area.x_min + (area.x_max - area.x_min) * frac;
        draw_viz_line(
            scene,
            x,
            plot_rect.min.y,
            x,
            plot_rect.max.y,
            VIZ_GRID,
            0.008 * (height / 4.0),
        );
        let label = format_axis_value(value, x_unit);
        let label_w = font.layout(&label, label_style).width.min(width * 0.95);
        let origin_x = (x - label_w * 0.5).clamp(
            frame.min.x + width * 0.005,
            (frame.max.x - label_w - width * 0.005).max(frame.min.x + width * 0.005),
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(origin_x, frame.min.y + font_size * 0.25),
            &label,
            label_style,
            VIZ_MUTED_TEXT,
            width * 0.2,
        );
    }

    TextRun {
        origin: VectorPoint::new(
            frame.min.x + width * 0.008,
            plot_rect.max.y + font_size * 0.35,
        ),
        color: VIZ_MUTED_TEXT,
        style: label_style,
    }
    .draw(font, scene, y_unit);
    let x_unit_label = x_unit.to_owned();
    TextRun {
        origin: VectorPoint::new(
            plot_rect.max.x - text_width_approx(&x_unit_label, label_style.font_size),
            frame.min.y + font_size * 1.3,
        ),
        color: VIZ_MUTED_TEXT,
        style: label_style,
    }
    .draw(font, scene, &x_unit_label);

    area
}

fn format_axis_value(value: f32, unit: &str) -> String {
    if unit == "Hz" {
        if value >= 1000.0 {
            format!("{:.1}k", value / 1000.0)
        } else {
            format!("{value:.0}")
        }
    } else if value.abs() >= 100.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}

fn text_width_approx(text: &str, font_size: f32) -> f32 {
    text.chars().count() as f32 * font_size * 0.58
}

pub fn normalized_ui_rect(rect: UiRect) -> UiRect {
    UiRect::new(
        VectorPoint::new(rect.min.x.min(rect.max.x), rect.min.y.min(rect.max.y)),
        VectorPoint::new(rect.min.x.max(rect.max.x), rect.min.y.max(rect.max.y)),
    )
}

pub fn draw_viz_rect(scene: &mut Scene, rect: UiRect, color: Color) {
    let rect = normalized_ui_rect(rect);
    scene.draw(
        VectorPath::rectangle(rect.min, rect.max),
        Transform2::IDENTITY,
        Paint::Fill(Fill { color }),
    );
}

pub fn draw_viz_rect_stroke(scene: &mut Scene, rect: UiRect, color: Color, width: f32) {
    let rect = normalized_ui_rect(rect);
    scene.draw(
        VectorPath::rectangle(rect.min, rect.max),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color,
            width: width.max(1e-4),
        }),
    );
}

pub fn draw_viz_line(
    scene: &mut Scene,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
    width: f32,
) {
    let mut path = VectorPath::new(VectorPoint::new(x0, y0));
    path.line_to(VectorPoint::new(x1, y1));
    scene.draw(
        path,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color,
            width: width.max(1e-4),
        }),
    );
}

/// Mode of a diagnostic view: following the live tail or playing back a recorded window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphViewMode {
    Live { window_seconds: f32 },
    Recording { cursor: RecordingCursor },
}

/// Position and zoom window of recorded playback (seconds from capture start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordingCursor {
    pub start_seconds: f32,
    pub window_seconds: f32,
}

impl Default for RecordingCursor {
    fn default() -> Self {
        Self {
            start_seconds: 0.0,
            window_seconds: 0.25,
        }
    }
}

impl RecordingCursor {
    pub fn sanitized(&self, total_duration_seconds: f32) -> Self {
        let duration = total_duration_seconds.max(0.0);
        let window = if self.window_seconds.is_finite() {
            self.window_seconds.clamp(0.005, duration.max(0.005))
        } else {
            0.25_f32.min(duration.max(0.005))
        };
        let max_start = (duration - window).max(0.0);
        let start = if self.start_seconds.is_finite() {
            self.start_seconds.clamp(0.0, max_start)
        } else {
            0.0
        };
        Self {
            start_seconds: start,
            window_seconds: window,
        }
    }

    pub fn seek_seconds(&mut self, start_seconds: f32) {
        if start_seconds.is_finite() {
            self.start_seconds = start_seconds.max(0.0);
        }
    }

    pub fn zoom(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.window_seconds = (self.window_seconds / factor).clamp(0.005, 60.0);
        }
    }

    pub fn pan_seconds(&mut self, delta_seconds: f32) {
        if delta_seconds.is_finite() {
            self.start_seconds = (self.start_seconds + delta_seconds).max(0.0);
        }
    }
}

/// Bounded stereo sample history owned by the UI/render thread (never the audio callback).
/// Serves both live tail views and recorded-window playback from one contiguous store.
#[derive(Debug, Clone)]
pub struct LiveAudioBuffer {
    sample_rate: u32,
    capacity_samples: usize,
    left: Vec<f32>,
    right: Vec<f32>,
    first_sample_index: u64,
    total_pushed_samples: u64,
}

impl LiveAudioBuffer {
    pub fn new(sample_rate: u32, capacity_seconds: f32) -> Self {
        let capacity = (sample_rate.max(1) as f32 * capacity_seconds.max(0.05)).max(64.0) as usize;
        Self {
            sample_rate: sample_rate.max(1),
            capacity_samples: capacity,
            left: Vec::with_capacity(capacity),
            right: Vec::with_capacity(capacity),
            first_sample_index: 0,
            total_pushed_samples: 0,
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn capacity_seconds(&self) -> f32 {
        self.capacity_samples as f32 / self.sample_rate as f32
    }

    pub fn stored_samples(&self) -> usize {
        self.left.len()
    }

    pub fn total_pushed_samples(&self) -> u64 {
        self.total_pushed_samples
    }

    pub fn total_duration_seconds(&self) -> f32 {
        self.total_pushed_samples as f32 / self.sample_rate as f32
    }

    pub fn retained_duration_seconds(&self) -> f32 {
        self.left.len() as f32 / self.sample_rate as f32
    }

    pub fn clear(&mut self) {
        self.left.clear();
        self.right.clear();
        self.first_sample_index = self.total_pushed_samples;
    }

    pub fn push_mono(&mut self, samples: &[f32]) {
        self.push_stereo(samples, samples);
    }

    pub fn push_stereo(&mut self, left: &[f32], right: &[f32]) {
        let count = left.len().min(right.len());
        for index in 0..count {
            self.left.push(finite_sample(left[index]));
            self.right.push(finite_sample(right[index]));
        }
        self.total_pushed_samples += count as u64;
        self.trim_to_capacity();
    }

    pub fn push_interleaved(&mut self, interleaved: &[f32], channels: usize) {
        let channels = channels.max(1);
        for frame in interleaved.chunks_exact(channels) {
            let left = finite_sample(frame[0]);
            let right = if channels > 1 {
                finite_sample(frame[1])
            } else {
                left
            };
            self.left.push(left);
            self.right.push(right);
        }
        let frames = interleaved.len() / channels;
        self.total_pushed_samples += frames as u64;
        self.trim_to_capacity();
    }

    fn trim_to_capacity(&mut self) {
        if self.left.len() > self.capacity_samples {
            let excess = self.left.len() - self.capacity_samples;
            self.left.drain(..excess);
            self.right.drain(..excess);
            self.first_sample_index += excess as u64;
        }
    }

    /// Selects the window for `mode` without copying samples.
    pub fn window(&self, mode: GraphViewMode) -> AudioGraphWindow<'_> {
        let sr = self.sample_rate as f32;
        let retained_start = self.first_sample_index;
        let retained_end = retained_start + self.left.len() as u64;

        let (start_abs, end_abs) = match mode {
            GraphViewMode::Live { window_seconds } => {
                let count = (window_seconds.max(0.005) * sr).round() as u64;
                let end = retained_end;
                let start = end.saturating_sub(count).max(retained_start);
                (start, end)
            }
            GraphViewMode::Recording { cursor } => {
                let total_duration = self.total_duration_seconds();
                let cursor = cursor.sanitized(total_duration);
                let want_start = (cursor.start_seconds * sr).round() as u64;
                let count = (cursor.window_seconds * sr).round() as u64;
                let start = want_start.clamp(retained_start, retained_end);
                let end = (start + count).min(retained_end).max(start);
                (start, end)
            }
        };
        let slice_start = (start_abs - retained_start) as usize;
        let slice_end = (end_abs - retained_start) as usize;
        let slice_end = slice_end.min(self.left.len()).max(slice_start);
        let length = slice_end - slice_start;
        AudioGraphWindow {
            left: &self.left[slice_start..slice_end],
            right: &self.right[slice_start..slice_end],
            start_seconds: start_abs as f32 / sr,
            duration_seconds: length as f32 / sr,
        }
    }

    /// Latest window in recording mode, clamped to retained history.
    pub fn latest_recording_cursor(&self, window_seconds: f32) -> RecordingCursor {
        let duration = self.total_duration_seconds();
        let cursor = RecordingCursor {
            start_seconds: (duration - window_seconds).max(0.0),
            window_seconds,
        };
        cursor.sanitized(duration)
    }
}

/// Contiguous PCM window selected by `LiveAudioBuffer::window` or directly from a recording.
#[derive(Debug, Clone, Copy)]
pub struct AudioGraphWindow<'a> {
    pub left: &'a [f32],
    pub right: &'a [f32],
    pub start_seconds: f32,
    pub duration_seconds: f32,
}

impl<'a> AudioGraphWindow<'a> {
    pub fn from_mono(mono: &'a [f32], sample_rate: u32, start_seconds: f32) -> Self {
        Self {
            left: mono,
            right: mono,
            start_seconds,
            duration_seconds: mono.len() as f32 / sample_rate.max(1) as f32,
        }
    }

    pub fn sample_rate_from_duration(&self) -> u32 {
        if self.duration_seconds > 0.0 && !self.left.is_empty() {
            (self.left.len() as f32 / self.duration_seconds).round() as u32
        } else {
            48_000
        }
    }
}

/// Immutable bundle of PCM windows and telemetry snapshots for one panel render pass.
#[derive(Debug, Clone)]
pub struct AudioGraphFrame<'a> {
    pub mono: &'a [f32],
    pub left: &'a [f32],
    pub right: &'a [f32],
    pub sample_rate: u32,
    pub window_start_seconds: f32,
    pub music_voices: Option<VoiceSnapshot>,
    pub sfx_voices: Option<VoiceSnapshot>,
    pub sequencer: Option<SequencerSnapshot>,
    pub sfx: Option<SfxEngineSnapshot>,
    pub effects: Option<EffectsSnapshot>,
    pub metrics: Option<OutputMetricsSnapshot>,
}

impl Default for AudioGraphFrame<'_> {
    fn default() -> Self {
        Self {
            mono: &[],
            left: &[],
            right: &[],
            sample_rate: 48_000,
            window_start_seconds: 0.0,
            music_voices: None,
            sfx_voices: None,
            sequencer: None,
            sfx: None,
            effects: None,
            metrics: None,
        }
    }
}

fn finite_sample(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Options for the trigger-synchronized waveform panel with defect markers.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveformPanelOptions {
    pub max_points: usize,
    pub trigger: bool,
    pub amplitude_limit: f32,
    pub defect_config: DefectConfig,
    pub max_drawn_markers: usize,
}

impl Default for WaveformPanelOptions {
    fn default() -> Self {
        Self {
            max_points: DEFAULT_MAX_POLYLINE_POINTS,
            trigger: true,
            amplitude_limit: 1.0,
            defect_config: DefectConfig {
                click_jump_threshold: 0.45,
                clip_threshold: 0.98,
                dropout_level_threshold: 0.0005,
                min_dropout_samples: 240,
            },
            max_drawn_markers: 48,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaveformPanelSummary {
    pub samples_shown: usize,
    pub trigger_index: usize,
    pub click_markers: usize,
    pub clip_ranges: usize,
    pub dropout_ranges: usize,
    pub peak: f32,
}

pub fn draw_waveform_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    window: &AudioGraphWindow<'_>,
    sample_rate: u32,
    options: &WaveformPanelOptions,
) -> WaveformPanelSummary {
    let sr = sample_rate.max(1);
    let limit = options.amplitude_limit.abs().max(0.05);
    let samples = window.left;
    let report = detect_defects(samples, &options.defect_config);

    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "Waveform (trigger)",
            x_range: (0.0, window.duration_seconds.max(1e-3)),
            x_unit: "s",
            y_range: (-limit, limit),
            y_unit: "amp",
            legend: &[
                AudioLegendItem::new("wave", VIZ_CYAN),
                AudioLegendItem::new("click", VIZ_AMBER),
                AudioLegendItem::new("clip", VIZ_RED),
                AudioLegendItem::new("drop", VIZ_MAGENTA),
            ],
        },
    );

    if samples.is_empty() {
        return WaveformPanelSummary {
            samples_shown: 0,
            trigger_index: 0,
            click_markers: report.click_indices.len(),
            clip_ranges: report.clip_ranges.len(),
            dropout_ranges: report.dropout_ranges.len(),
            peak: 0.0,
        };
    }

    let visible_count = (window.duration_seconds * sr as f32).round().max(2.0) as usize;
    let visible_count = visible_count.min(samples.len()).max(1);
    let start_index = samples.len() - visible_count;
    let visible = &samples[start_index..];

    let stride = (visible.len() / options.max_points.max(64)).max(1);
    let stride = if visible.len() > options.max_points.max(64) {
        stride
    } else {
        1
    };

    let (wave_points, trigger_index) = if options.trigger && visible.len() > 64 {
        let capture_window = visible.len() / 2;
        let trigger_window =
            crate::audio::analysis::TriggeredWaveform::capture(visible, sr, 0, capture_window);
        let points: Vec<(f32, f32)> = trigger_window
            .time_seconds
            .iter()
            .zip(trigger_window.values.iter())
            .step_by(stride)
            .map(|(time, value)| (*time, *value))
            .collect();
        let trigger_rel = trigger_window.trigger_index;
        (points, trigger_rel)
    } else {
        let points: Vec<(f32, f32)> = visible
            .iter()
            .enumerate()
            .step_by(stride)
            .map(|(i, value)| (i as f32 / sr as f32, *value))
            .collect();
        (points, 0)
    };

    for (start, end) in report.dropout_ranges.iter().take(options.max_drawn_markers) {
        let x0 = area.x_min + (area.x_max - area.x_min) * (*start as f32 / visible_count as f32);
        let x1 = area.x_min + (area.x_max - area.x_min) * (*end as f32 / visible_count as f32);
        let p0 = area.map_point(x0, area.y_min);
        let p1 = area.map_point(x1, area.y_max);
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(p0.x, p0.y),
                VectorPoint::new(p1.x.max(p0.x + 0.01), p1.y),
            ),
            Color::rgba(0.88, 0.42, 0.88, 0.35),
        );
    }

    for &(start, end) in report.clip_ranges.iter().take(options.max_drawn_markers) {
        let x0 = area.x_min + (area.x_max - area.x_min) * (start as f32 / visible_count as f32);
        let x1 = area.x_min + (area.x_max - area.x_min) * (end as f32 / visible_count as f32);
        let p0 = area.map_point(x0, area.y_min);
        let p1 = area.map_point(x1.max(x0 + 0.0005), area.y_max);
        draw_viz_rect(
            scene,
            UiRect::new(p0, VectorPoint::new(p1.x, p1.y)),
            Color::rgba(0.98, 0.34, 0.32, 0.4),
        );
    }

    area.draw_polyline(
        scene,
        &wave_points,
        VIZ_CYAN,
        (frame_rect.max.y - frame_rect.min.y).abs() * 0.006,
        options.max_points,
    );

    for &index in report
        .click_indices
        .iter()
        .filter(|index| **index >= start_index)
        .take(options.max_drawn_markers)
    {
        let rel = index - start_index;
        let x = (area.x_max - area.x_min) * (rel as f32 / visible_count.max(1) as f32);
        area.draw_vertical_marker(scene, x, VIZ_AMBER, 0.015);
    }

    let peak = visible
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()));
    WaveformPanelSummary {
        samples_shown: wave_points.len(),
        trigger_index,
        click_markers: report.click_indices.len(),
        clip_ranges: report.clip_ranges.len(),
        dropout_ranges: report.dropout_ranges.len(),
        peak,
    }
}

/// Options for RMS/peak envelope curves and level/overload meters.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopePanelOptions {
    pub window_frames: usize,
    pub hop_frames: usize,
    pub clip_threshold: f32,
    pub max_points: usize,
}

impl Default for EnvelopePanelOptions {
    fn default() -> Self {
        Self {
            window_frames: 256,
            hop_frames: 128,
            clip_threshold: 0.95,
            max_points: 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopePanelSummary {
    pub points: usize,
    pub current_rms_db: f32,
    pub peak_db: f32,
    pub peak_linear: f32,
    pub clipping: bool,
}

pub fn draw_envelope_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    window: &AudioGraphWindow<'_>,
    sample_rate: u32,
    options: &EnvelopePanelOptions,
) -> EnvelopePanelSummary {
    let sr = sample_rate.max(1);
    let series =
        EnvelopeSeries::from_samples(window.left, sr, options.window_frames, options.hop_frames);
    let duration = window.duration_seconds.max(1e-3);
    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "RMS / Peak envelope & meters",
            x_range: (0.0, duration),
            x_unit: "s",
            y_range: (0.0, 1.05),
            y_unit: "amp",
            legend: &[
                AudioLegendItem::new("RMS", VIZ_CYAN),
                AudioLegendItem::new("Peak", VIZ_AMBER),
                AudioLegendItem::new("Clip", VIZ_RED),
            ],
        },
    );

    let rms_points: Vec<(f32, f32)> = series
        .points
        .iter()
        .map(|point| (point.time_seconds, point.rms))
        .collect();
    let peak_points: Vec<(f32, f32)> = series
        .points
        .iter()
        .map(|point| (point.time_seconds, point.peak))
        .collect();
    let width = (frame_rect.max.y - frame_rect.min.y).abs() * 0.006;
    area.draw_polyline(scene, &rms_points, VIZ_CYAN, width, options.max_points);
    area.draw_polyline(scene, &peak_points, VIZ_AMBER, width, options.max_points);
    area.draw_horizontal_marker(scene, options.clip_threshold, VIZ_RED, width * 0.8);

    let last_rms = series.points.last().map(|p| p.rms).unwrap_or(0.0);
    let peak_linear = series
        .points
        .iter()
        .fold(0.0_f32, |acc, point| acc.max(point.peak))
        .max(peak_level(window.left));
    let clipping = peak_linear >= options.clip_threshold;

    let meter_w = ((plot_width(&area)) * 0.045).max(0.02);
    let meter_x1 = area.rect.max.x - meter_w * 0.4;
    let meter_x0 = meter_x1 - meter_w;
    let plot_h = area.rect.max.y - area.rect.min.y;
    draw_viz_rect_stroke(
        scene,
        UiRect::new(area.map_unit(0.95, 0.0), area.map_unit(1.0, 1.0)),
        VIZ_BORDER,
        0.01,
    );
    let peak_h = plot_h * peak_linear.clamp(0.0, 1.05) / 1.05;
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(meter_x0, area.rect.min.y),
            VectorPoint::new(meter_x1, area.rect.min.y + peak_h),
        ),
        if clipping { VIZ_RED } else { VIZ_AMBER },
    );
    let rms_h = plot_h * last_rms.clamp(0.0, 1.05) / 1.05;
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(meter_x0 - meter_w * 1.1, area.rect.min.y),
            VectorPoint::new(meter_x0 - meter_w * 0.1, area.rect.min.y + rms_h),
        ),
        VIZ_CYAN,
    );

    let db_text = format!(
        "peak {:.1} dBFS{}",
        db_from_linear(peak_linear),
        if clipping { " CLIP" } else { "" }
    );
    TextRun {
        origin: VectorPoint::new(
            area.rect.min.x + 0.04,
            area.rect.max.y + (frame_rect.max.y - frame_rect.min.y).abs() * 0.065,
        ),
        color: if clipping { VIZ_RED } else { VIZ_TEXT },
        style: TextStyle {
            font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.07,
            line_height: 0.1,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
    }
    .draw(font, scene, &db_text);

    EnvelopePanelSummary {
        points: series.points.len(),
        current_rms_db: db_from_linear(last_rms),
        peak_db: db_from_linear(peak_linear),
        peak_linear,
        clipping,
    }
}

fn plot_width(area: &PlotArea) -> f32 {
    (area.rect.max.x - area.rect.min.x).abs()
}

fn peak_level(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0_f32, |acc, s| acc.max(finite_sample(*s).abs()))
}

fn db_from_linear(value: f32) -> f32 {
    if value <= 1e-6 {
        -120.0
    } else {
        (20.0 * value.log10()).max(-120.0)
    }
}

/// Options for the FFT spectrum curve panel.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumPanelOptions {
    pub fft_size: usize,
    pub window: WindowFunction,
    pub min_db: f32,
    pub max_db: f32,
    pub scale: SpectrogramFrequencyScale,
    pub min_freq_hz: f32,
    pub peak_label_count: usize,
}

impl Default for SpectrumPanelOptions {
    fn default() -> Self {
        Self {
            fft_size: 2048,
            window: WindowFunction::Hann,
            min_db: -100.0,
            max_db: 0.0,
            scale: SpectrogramFrequencyScale::Logarithmic,
            min_freq_hz: 30.0,
            peak_label_count: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumPanelSummary {
    pub peak_frequency_hz: f32,
    pub peak_db: f32,
    pub peak_labels_hz: Vec<f32>,
    pub points_drawn: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct FrequencyTickLabel {
    x: f32,
    text: String,
    origin_x: f32,
    width: f32,
}

fn layout_frequency_tick_labels(
    font: &VectorFont<'_>,
    ticks: &[f32],
    position: impl Fn(f32) -> f32,
    area: PlotArea,
    frame_rect: UiRect,
    style: TextStyle,
) -> Vec<FrequencyTickLabel> {
    let frame_width = (frame_rect.max.x - frame_rect.min.x).abs();
    let inset = frame_width * 0.005;
    let mut labels = Vec::new();
    let mut next_left = f32::INFINITY;
    for &freq in ticks.iter().rev() {
        let text = if freq >= 1000.0 {
            format!("{}kHz", freq / 1000.0)
        } else {
            format!("{freq:.0}Hz")
        };
        let width = font.layout(&text, style).width;
        let x = area.map_unit(position(freq), 0.0).x;
        let origin_x = (x - width * 0.5).clamp(
            frame_rect.min.x + inset,
            (frame_rect.max.x - width - inset).max(frame_rect.min.x + inset),
        );
        if origin_x + width + style.font_size * 0.35 > next_left {
            continue;
        }
        next_left = origin_x;
        labels.push(FrequencyTickLabel {
            x,
            text,
            origin_x,
            width,
        });
    }
    labels.reverse();
    labels
}

pub fn draw_spectrum_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    window: &AudioGraphWindow<'_>,
    sample_rate: u32,
    options: &SpectrumPanelOptions,
) -> SpectrumPanelSummary {
    let sr = sample_rate.max(1);
    let nyquist = sr as f32 * 0.5;
    let mut analyzer = SpectrumAnalyzer::new(options.fft_size, options.window, sr, options.min_db);
    let spectrum = analyzer.spectrum_db(window.left);

    let mapping_config = SpectrogramConfig {
        sample_rate: sr,
        scale: options.scale,
        min_freq_hz: if options.scale == SpectrogramFrequencyScale::Linear {
            options.min_freq_hz.max(0.0)
        } else {
            options.min_freq_hz.max(20.0)
        },
        max_freq_hz: nyquist,
        ..SpectrogramConfig::default()
    };
    let (freq_low, freq_high) = mapping_config.frequency_range_hz();
    let x_min = if options.scale == SpectrogramFrequencyScale::Linear {
        freq_low
    } else {
        mapping_config.position_for_freq(freq_low)
    };
    let x_max = if options.scale == SpectrogramFrequencyScale::Linear {
        freq_high
    } else {
        mapping_config.position_for_freq(freq_high)
    };

    let scale_title = match options.scale {
        SpectrogramFrequencyScale::Linear => "FFT spectrum (linear Hz)",
        SpectrogramFrequencyScale::Logarithmic => "FFT spectrum (log Hz)",
    };
    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: scale_title,
            x_range: (x_min, x_max),
            x_unit: "Hz",
            y_range: (options.min_db, options.max_db),
            y_unit: "dB",
            legend: &[
                AudioLegendItem::new("FFT mag", VIZ_CYAN),
                AudioLegendItem::new("peaks", VIZ_AMBER),
            ],
        },
    );

    let db_floor = options.min_db.min(options.max_db);
    let db_ceil = options.min_db.max(options.max_db);
    let mut points = Vec::with_capacity(spectrum.magnitudes_db.len());
    for (bin, &db) in spectrum.magnitudes_db.iter().enumerate() {
        let freq = bin as f32 * spectrum.bin_hz;
        if freq < freq_low || freq > freq_high {
            continue;
        }
        let x = if options.scale == SpectrogramFrequencyScale::Linear {
            freq
        } else {
            mapping_config.position_for_freq(freq)
        };
        points.push((x, db.clamp(db_floor, db_ceil)));
    }
    let points_drawn = area.draw_polyline(
        scene,
        &points,
        VIZ_CYAN,
        (frame_rect.max.y - frame_rect.min.y).abs() * 0.006,
        2048,
    );

    // Custom frequency ticks matching linear or log scale positions.
    let label_style = TextStyle {
        font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.068,
        line_height: 0.1,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    let ticks: Vec<f32> = match options.scale {
        SpectrogramFrequencyScale::Linear => (0..5)
            .map(|i| freq_low + (freq_high - freq_low) * (i as f32 / 4.0))
            .collect(),
        SpectrogramFrequencyScale::Logarithmic => [30.0, 100.0, 1_000.0, 10_000.0, 20_000.0]
            .into_iter()
            .filter(|f| *f >= freq_low && *f <= freq_high)
            .collect(),
    };

    // Clear generic x tick labels from draw_audio_frame before drawing scale-specific Hz labels.
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(frame_rect.min.x, frame_rect.min.y),
            VectorPoint::new(
                frame_rect.max.x,
                area.rect.min.y - label_style.font_size * 0.2,
            ),
        ),
        VIZ_PANEL_BG,
    );
    let labels = layout_frequency_tick_labels(
        font,
        &ticks,
        |freq| mapping_config.position_for_freq(freq),
        area,
        frame_rect,
        label_style,
    );
    for label in labels {
        draw_viz_line(
            scene,
            label.x,
            area.rect.min.y - 0.03,
            label.x,
            area.rect.min.y,
            VIZ_TEXT,
            0.012,
        );
        TextRun {
            origin: VectorPoint::new(
                label.origin_x,
                area.rect.min.y - label_style.font_size * 1.35,
            ),
            color: VIZ_TEXT,
            style: label_style,
        }
        .draw(font, scene, &label.text);
    }

    // Local maxima above floor, sorted strongest first, separated in bin index.
    let bins = spectrum.magnitudes_db.len();
    let mut candidates: Vec<(usize, f32)> = Vec::new();
    if bins >= 3 {
        for bin in 1..bins - 1 {
            let db = spectrum.magnitudes_db[bin];
            if db >= options.min_db + 15.0
                && db > spectrum.magnitudes_db[bin - 1]
                && db >= spectrum.magnitudes_db[bin + 1]
            {
                let freq = bin as f32 * spectrum.bin_hz;
                if freq >= freq_low && freq <= freq_high {
                    candidates.push((bin, db));
                }
            }
        }
    }
    candidates.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut chosen_bins: Vec<usize> = Vec::new();
    let min_separation = (bins / 32).max(4);
    for (bin, _) in &candidates {
        if chosen_bins.len() >= options.peak_label_count {
            break;
        }
        if chosen_bins
            .iter()
            .all(|other| bin.abs_diff(*other) >= min_separation)
        {
            chosen_bins.push(*bin);
        }
    }
    chosen_bins.sort_unstable();
    let peak_labels_hz: Vec<f32> = chosen_bins
        .iter()
        .map(|bin| spectrum.frequencies_hz.get(*bin).copied().unwrap_or(0.0))
        .collect();
    let marker_style = TextStyle {
        font_size: label_style.font_size * 0.92,
        line_height: 0.1,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    let mut placed_labels: Vec<(f32, f32, f32, f32)> = Vec::new();
    for bin in &chosen_bins {
        let freq = spectrum.frequencies_hz.get(*bin).copied().unwrap_or(0.0);
        let db = spectrum.magnitudes_db[*bin];
        let x = if options.scale == SpectrogramFrequencyScale::Linear {
            freq
        } else {
            mapping_config.position_for_freq(freq)
        };
        let point = area.map_point(x, db);
        let label = if freq >= 1000.0 {
            format!("{:.2}k", freq / 1000.0)
        } else {
            format!("{freq:.0}")
        };
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(point.x - 0.03, point.y - 0.03),
                VectorPoint::new(point.x + 0.03, point.y + 0.03),
            ),
            VIZ_AMBER,
        );
        let width = font.layout(&label, marker_style).width;
        let height = marker_style.font_size;
        let origin_x = (point.x - width * 0.5).clamp(
            area.rect.min.x,
            (area.rect.max.x - width).max(area.rect.min.x),
        );
        let origin_y = (point.y + height * 0.4).clamp(
            area.rect.min.y,
            (area.rect.max.y - height).max(area.rect.min.y),
        );
        let bounds = (origin_x, origin_y, origin_x + width, origin_y + height);
        let padding = height * 0.35;
        if placed_labels.iter().all(|(x0, y0, x1, y1)| {
            bounds.2 + padding < *x0
                || bounds.0 > *x1 + padding
                || bounds.3 + padding < *y0
                || bounds.1 > *y1 + padding
        }) {
            placed_labels.push(bounds);
            TextRun {
                origin: VectorPoint::new(origin_x, origin_y),
                color: VIZ_AMBER,
                style: marker_style,
            }
            .draw(font, scene, &label);
        }
    }

    SpectrumPanelSummary {
        peak_frequency_hz: spectrum.peak_frequency_hz,
        peak_db: spectrum.peak_db,
        peak_labels_hz,
        points_drawn,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhasePanelOptions {
    pub max_points: usize,
}

impl Default for PhasePanelOptions {
    fn default() -> Self {
        Self { max_points: 512 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhasePanelSummary {
    pub correlation: f32,
    pub points_drawn: usize,
}

/// Draws a Lissajous vector trace plus L/R correlation meter; returns the summary.
pub fn draw_phase_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    window: &AudioGraphWindow<'_>,
    options: &PhasePanelOptions,
) -> PhasePanelSummary {
    let correlation = stereo_correlation(window.left, window.right);
    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "Stereo phase Lissajous & correlation",
            x_range: (-1.0, 1.0),
            x_unit: "L",
            y_range: (-1.0, 1.0),
            y_unit: "R",
            legend: &[
                AudioLegendItem::new("Lissajous", VIZ_CYAN),
                AudioLegendItem::new("corr", VIZ_GREEN),
            ],
        },
    );

    let count = window.left.len().min(window.right.len());
    let stride = if count > options.max_points.max(16) {
        count / options.max_points.max(16)
    } else {
        1
    };
    let trace: Vec<(f32, f32)> = (0..count)
        .step_by(stride.max(1))
        .take(options.max_points.max(16))
        .map(|index| {
            let l = finite_sample(window.left[index]);
            let r = finite_sample(window.right[index]);
            (l.clamp(-1.05, 1.05), r.clamp(-1.05, 1.05))
        })
        .collect();
    let points_drawn = area.draw_polyline(
        scene,
        &trace,
        VIZ_CYAN,
        (frame_rect.max.y - frame_rect.min.y).abs() * 0.005,
        options.max_points,
    );

    // Reference diagonals (in-phase and anti-phase) and unit circle.
    area.draw_polyline(scene, &[(-1.0, -1.0), (1.0, 1.0)], VIZ_GRID, 0.012, 4);
    area.draw_polyline(scene, &[(-1.0, 1.0), (1.0, -1.0)], VIZ_GRID, 0.012, 4);
    let circle = VectorPath::circle(
        VectorPoint::new(area.map_unit(0.5, 0.5).x, area.map_unit(0.5, 0.5).y),
        ((area.rect.max.x - area.rect.min.x).min(area.rect.max.y - area.rect.min.y)) * 0.5,
    );
    scene.draw(
        circle,
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: VIZ_GRID,
            width: 0.01,
        }),
    );

    // Correlation bar from -1 to +1 below trace inside plot bottom band.
    let bar_left = area.rect.min.x + (area.rect.max.x - area.rect.min.x) * 0.06;
    let bar_right = area.rect.max.x - (area.rect.max.x - area.rect.min.x) * 0.06;
    let bar_top = area.rect.min.y + (area.rect.max.y - area.rect.min.y) * 0.1;
    let bar_h = (area.rect.max.y - area.rect.min.y) * 0.045;
    let segments = 24_usize;
    for i in 0..segments {
        let t = i as f32 / (segments - 1) as f32;
        let value = -1.0 + 2.0 * t;
        let color = if value < -0.2 {
            VIZ_RED
        } else if value < 0.2 {
            VIZ_AMBER
        } else {
            VIZ_GREEN
        };
        let x0 = bar_left + (bar_right - bar_left) * (i as f32 / segments as f32);
        let x1 = bar_left + (bar_right - bar_left) * ((i + 1) as f32 / segments as f32);
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(x0, bar_top),
                VectorPoint::new(x1, bar_top + bar_h),
            ),
            color,
        );
    }
    let marker_x = bar_left + (bar_right - bar_left) * ((correlation + 1.0) * 0.5).clamp(0.0, 1.0);
    draw_viz_line(
        scene,
        marker_x,
        bar_top - bar_h * 0.4,
        marker_x,
        bar_top + bar_h * 1.4,
        VIZ_TEXT,
        0.025,
    );
    let label = format!("L/R corr {correlation:+.2}");
    TextRun {
        origin: VectorPoint::new(bar_left, bar_top + bar_h * 1.6),
        color: if correlation < -0.1 {
            VIZ_RED
        } else {
            VIZ_TEXT
        },
        style: TextStyle {
            font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.075,
            line_height: 0.1,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
    }
    .draw(font, scene, &label);
    PhasePanelSummary {
        correlation,
        points_drawn,
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::audio::{FmPatch, FmSynth, OfflineAudioRenderer};
    use crate::graphics::vector::{Camera2, Scene};

    const SR: u32 = 48_000;

    fn synth_stereo(seconds: f32) -> (Vec<f32>, Vec<f32>) {
        let frames = (SR as f32 * seconds) as usize;
        let mut synth = FmSynth::new(6, SR);
        let _ = synth.note_on(FmPatch::electric_piano(), 220.0, 0.6);
        let _ = synth.note_on(FmPatch::lead(), 440.0, 0.3);
        let mut renderer = OfflineAudioRenderer::new(SR, 512);
        let audio = renderer.render_synth(&mut synth, frames);
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        for frame in audio.samples.chunks(2) {
            left.push(frame[0]);
            right.push(frame[1]);
        }
        (left, right)
    }

    fn test_scene_and_rect() -> (Scene, UiRect) {
        let camera = Camera2 {
            center: VectorPoint::new(0.0, 0.0),
            viewport: VectorPoint::new(1280.0, 800.0),
            world_height: 8.0,
        };
        let scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let rect = UiRect::new(VectorPoint::new(-7.0, -3.6), VectorPoint::new(7.0, 3.6));
        (scene, rect)
    }

    fn assert_scene_valid(scene: &Scene, max_commands: usize) {
        assert!(
            scene.commands.len() < max_commands,
            "commands={}",
            scene.commands.len()
        );
        let mesh = scene.tessellate().expect("scene tessellates");
        assert!(!mesh.indices.is_empty());
        for vertex in &mesh.vertices {
            assert!(vertex.position.iter().all(|v| v.is_finite()));
            assert!(vertex.color.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn waveform_and_envelope_panels_draw_defect_markers_and_bounded_geometry() {
        let (mut left, _right) = synth_stereo(1.0);
        let peak = left.iter().fold(0.0_f32, |a, s| a.max(s.abs())).max(1e-6);
        for s in &mut left {
            *s *= 0.4 / peak;
        }
        let mut damaged = left.clone();
        damaged[10_000] = 0.9;
        damaged[10_001] = -0.9;
        for sample in &mut damaged[20_000..20_200] {
            *sample = (*sample * 8.0).clamp(-1.0, 1.0);
        }

        let font = VectorFont::neurocast().unwrap();
        let window = AudioGraphWindow::from_mono(&damaged, SR, 0.0);
        let (mut scene, rect) = test_scene_and_rect();
        let summary = draw_waveform_panel(
            &font,
            &mut scene,
            rect,
            &window,
            SR,
            &WaveformPanelOptions::default(),
        );
        assert!(summary.click_markers >= 1, "{summary:?}");
        assert!(summary.clip_ranges >= 1, "{summary:?}");
        assert!(summary.samples_shown <= 2048);
        assert_scene_valid(&scene, 3_000);

        let (mut env_scene, _) = test_scene_and_rect();
        let env = draw_envelope_panel(
            &font,
            &mut env_scene,
            rect,
            &window,
            SR,
            &EnvelopePanelOptions::default(),
        );
        assert!(env.points > 50);
        assert!(env.peak_linear >= 0.98);
        assert!(env.clipping);
        assert!(env.current_rms_db <= 0.0);
        assert_scene_valid(&env_scene, 1_000);

        // Clean sine-free quiet signal has no false clipping.
        let clean_window = AudioGraphWindow::from_mono(&left, SR, 0.0);
        let (mut clean_scene, _) = test_scene_and_rect();
        let clean_env = draw_envelope_panel(
            &font,
            &mut clean_scene,
            rect,
            &clean_window,
            SR,
            &EnvelopePanelOptions::default(),
        );
        assert!(!clean_env.clipping);
    }

    #[test]
    fn spectrum_panel_finds_tone_frequency_on_linear_and_log_axes() {
        let sr = SR;
        let tone: Vec<f32> = (0..16_384)
            .map(|i| (TAU * 1_000.0 * i as f32 / sr as f32).sin() * 0.5)
            .collect();
        let window = AudioGraphWindow::from_mono(&tone, sr, 0.0);
        let font = VectorFont::neurocast().unwrap();

        for scale in [
            SpectrogramFrequencyScale::Linear,
            SpectrogramFrequencyScale::Logarithmic,
        ] {
            let (mut scene, rect) = test_scene_and_rect();
            let options = SpectrumPanelOptions {
                scale,
                ..SpectrumPanelOptions::default()
            };
            let summary = draw_spectrum_panel(&font, &mut scene, rect, &window, sr, &options);
            assert!(
                (summary.peak_frequency_hz - 1_000.0).abs() < 30.0,
                "{summary:?}"
            );
            assert!(
                summary
                    .peak_labels_hz
                    .iter()
                    .any(|f| (*f - 1_000.0).abs() < 50.0),
                "{summary:?}"
            );
            assert!(summary.points_drawn > 100);
            assert_scene_valid(&scene, 2_000);
        }
    }

    #[test]
    fn spectrum_tick_labels_keep_right_edge_and_do_not_overlap() {
        let font = VectorFont::neurocast().unwrap();
        let frame = UiRect::new(VectorPoint::new(0.0, 0.0), VectorPoint::new(4.0, 2.0));
        let area = PlotArea {
            rect: frame,
            x_min: 0.0,
            x_max: 1.0,
            y_min: 0.0,
            y_max: 1.0,
        };
        let config = SpectrogramConfig {
            sample_rate: 48_000,
            scale: SpectrogramFrequencyScale::Logarithmic,
            min_freq_hz: 30.0,
            max_freq_hz: 24_000.0,
            ..SpectrogramConfig::default()
        };
        let style = TextStyle {
            font_size: 0.2,
            line_height: 0.27,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        };
        let labels = layout_frequency_tick_labels(
            &font,
            &[30.0, 100.0, 1_000.0, 10_000.0, 20_000.0],
            |freq| config.position_for_freq(freq),
            area,
            frame,
            style,
        );
        assert!(labels.iter().any(|label| label.text == "20kHz"));
        assert!(!labels.iter().any(|label| label.text == "10kHz"));
        for label in &labels {
            assert!(label.origin_x >= frame.min.x);
            assert!(label.origin_x + label.width <= frame.max.x);
        }
        for pair in labels.windows(2) {
            assert!(pair[0].origin_x + pair[0].width < pair[1].origin_x);
        }
    }

    #[test]
    fn phase_panel_correlation_tracks_in_phase_and_anti_phase_stereo() {
        let n = 8_192;
        let mono: Vec<f32> = (0..n)
            .map(|i| (TAU * 330.0 * i as f32 / SR as f32).sin() * 0.5)
            .collect();
        let inverted: Vec<f32> = mono.iter().map(|s| -*s).collect();
        let font = VectorFont::neurocast().unwrap();

        let in_phase = AudioGraphWindow {
            left: &mono,
            right: &mono,
            start_seconds: 0.0,
            duration_seconds: n as f32 / SR as f32,
        };
        let (mut scene, rect) = test_scene_and_rect();
        let a = draw_phase_panel(
            &font,
            &mut scene,
            rect,
            &in_phase,
            &PhasePanelOptions::default(),
        );
        assert!(a.correlation > 0.99, "{a:?}");
        assert!(a.points_drawn <= 512);
        assert_scene_valid(&scene, 2_000);

        let anti = AudioGraphWindow {
            left: &mono,
            right: &inverted,
            start_seconds: 0.0,
            duration_seconds: n as f32 / SR as f32,
        };
        let (mut scene_b, _) = test_scene_and_rect();
        let b = draw_phase_panel(
            &font,
            &mut scene_b,
            rect,
            &anti,
            &PhasePanelOptions::default(),
        );
        assert!(b.correlation < -0.99, "{b:?}");
        assert_scene_valid(&scene_b, 2_000);
    }

    #[test]
    fn live_and_recording_modes_share_drawing_code_on_same_window() {
        let (left, right) = synth_stereo(2.0);
        let mut buffer = LiveAudioBuffer::new(SR, 3.0);
        for chunk in left.chunks(1_024).zip(right.chunks(1_024)) {
            buffer.push_stereo(chunk.0, chunk.1);
        }
        assert_eq!(buffer.stored_samples(), left.len());

        let live_window = buffer.window(GraphViewMode::Live {
            window_seconds: 0.2,
        });
        assert_eq!(live_window.left.len(), 9_600);
        let live_offset = live_window.start_seconds;

        let cursor = RecordingCursor {
            start_seconds: live_offset,
            window_seconds: 0.2,
        };
        let recording_window = buffer.window(GraphViewMode::Recording { cursor });
        assert_eq!(recording_window.left, live_window.left);
        assert!((recording_window.start_seconds - live_window.start_seconds).abs() < 1e-4);

        let font = VectorFont::neurocast().unwrap();
        let mut scene_a = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1000.0, 600.0),
                world_height: 10.0,
            },
        );
        let mut scene_b = scene_a.clone();
        let rect = UiRect::new(VectorPoint::new(-4.0, -2.5), VectorPoint::new(4.0, 2.5));
        draw_waveform_panel(
            &font,
            &mut scene_a,
            rect,
            &live_window,
            SR,
            &WaveformPanelOptions::default(),
        );
        draw_waveform_panel(
            &font,
            &mut scene_b,
            rect,
            &recording_window,
            SR,
            &WaveformPanelOptions::default(),
        );
        assert_eq!(
            scene_a.tessellate().unwrap().indices.len(),
            scene_b.tessellate().unwrap().indices.len()
        );

        let mut cursor2 = RecordingCursor {
            start_seconds: 0.4,
            window_seconds: 0.4,
        };
        let before_zoom = buffer.window(GraphViewMode::Recording { cursor: cursor2 });
        cursor2.zoom(2.0);
        assert!((cursor2.window_seconds - 0.2).abs() < 1e-5);
        let zoomed = buffer.window(GraphViewMode::Recording { cursor: cursor2 });
        assert!(zoomed.left.len() < before_zoom.left.len());

        // Ring buffer overflow drops oldest samples and clamps cursor inside retained data.
        for _ in 0..20 {
            buffer.push_mono(&[0.2_f32; 4096]);
        }
        assert!(buffer.stored_samples() <= (SR as usize * 3) + 4096);
        let late = buffer.window(GraphViewMode::Recording {
            cursor: RecordingCursor {
                start_seconds: 0.0,
                window_seconds: 0.2,
            },
        });
        assert!(late.left.len() <= 9_600);
    }
}
