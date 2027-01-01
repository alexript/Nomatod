//! Overlay of expected vs actual audio graphics, difference heatmap, and issue highlighting.
//!
//! Pure vector geometry (`Scene`) plus per-window issue classification shared by diagnostics,
//! tests, and the standalone editor. Computed on the caller thread, never in the audio callback.

use serde::{Deserialize, Serialize};

use super::analysis::{EnvelopeSeries, SpectrumAnalyzer, WindowFunction, rms_level};
use super::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramFrequencyScale,
    spectrogram_color,
};
use super::viz::{
    AudioLegendItem, PlotArea, VIZ_AMBER, VIZ_BORDER, VIZ_CYAN, VIZ_GREEN, VIZ_MAGENTA,
    VIZ_MUTED_TEXT, VIZ_PANEL_BG, VIZ_PLOT_BG, VIZ_RED, VIZ_TEXT, VIZ_VIOLET, draw_fitted_text,
    draw_viz_line, draw_viz_rect, draw_viz_rect_stroke,
};
use crate::graphics::Color;
use crate::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};

/// Category of a detected difference between actual and expected audio in a time window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayIssueKind {
    LayeredTrack,
    VolumeDrop,
    Click,
    ReverbTail,
    Clipping,
    SpectralMismatch,
}

impl OverlayIssueKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::LayeredTrack => "2nd track",
            Self::VolumeDrop => "level drop",
            Self::Click => "click",
            Self::ReverbTail => "reverb tail",
            Self::Clipping => "clipping",
            Self::SpectralMismatch => "spectral diff",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            Self::LayeredTrack => VIZ_MAGENTA,
            Self::VolumeDrop => VIZ_VIOLET,
            Self::Click => VIZ_AMBER,
            Self::ReverbTail => VIZ_CYAN,
            Self::Clipping => VIZ_RED,
            Self::SpectralMismatch => VIZ_TEXT,
        }
    }
}

/// One merged time interval where actual audio diverged from expected audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayIssue {
    pub kind: OverlayIssueKind,
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub detail: String,
}

impl OverlayIssue {
    pub fn overlaps_range(&self, start_seconds: f32, end_seconds: f32) -> bool {
        self.end_seconds > start_seconds && self.start_seconds < end_seconds
    }
}

/// Returns all issues of a specific kind.
pub fn issues_of_kind(issues: &[OverlayIssue], kind: OverlayIssueKind) -> Vec<&OverlayIssue> {
    issues.iter().filter(|issue| issue.kind == kind).collect()
}

/// True if at least one issue of `kind` overlaps `[start_seconds, end_seconds]`.
pub fn has_issue_overlapping(
    issues: &[OverlayIssue],
    kind: OverlayIssueKind,
    start_seconds: f32,
    end_seconds: f32,
) -> bool {
    issues
        .iter()
        .any(|issue| issue.kind == kind && issue.overlaps_range(start_seconds, end_seconds))
}

/// Thresholds for per-window issue classification in `analyze_overlay_issues`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OverlayIssueTolerances {
    pub window_seconds: f32,
    pub fft_size: usize,
    /// Actual RMS drops below this fraction of expected window RMS to count as a drop.
    pub drop_ratio: f32,
    /// Expected quiet-window RMS below which leftover actual sound is a tail.
    pub tail_expected_max_rms: f32,
    /// Minimum actual RMS for residual sound in an expected-quiet window to count as tail.
    pub tail_active_min_rms: f32,
    /// Per-band dB excess above expected required to detect a foreign track/tone band.
    pub foreign_band_excess_db: f32,
    pub min_foreign_bands: usize,
    /// Actual/expected RMS ratio above which added energy is classified as layered/extra track.
    pub extra_level_ratio: f32,
    pub click_jump_threshold: f32,
    pub clip_level: f32,
    pub min_clip_samples_per_window: usize,
    pub spectral_mismatch_db: f32,
}

impl Default for OverlayIssueTolerances {
    fn default() -> Self {
        Self {
            window_seconds: 0.05,
            fft_size: 2048,
            drop_ratio: 0.3,
            tail_expected_max_rms: 0.005,
            tail_active_min_rms: 0.01,
            foreign_band_excess_db: 12.0,
            min_foreign_bands: 2,
            extra_level_ratio: 1.5,
            click_jump_threshold: 0.45,
            clip_level: 0.98,
            min_clip_samples_per_window: 8,
            spectral_mismatch_db: 18.0,
        }
    }
}

/// Analyzes `actual` vs `expected` in fixed time windows and merges adjacent windows of one kind.
///
/// Per-window priority: clipping, click/jump, leftover tail where expected is quiet, level drop
/// where actual becomes much quieter than expected, layered second track (new spectral bands or
/// strong energy excess while expected plays), then spectral mismatch.
pub fn analyze_overlay_issues(
    actual: &[f32],
    expected: &[f32],
    sample_rate: u32,
    tolerances: &OverlayIssueTolerances,
) -> Vec<OverlayIssue> {
    let sr = sample_rate.max(1);
    let window_samples = ((tolerances.window_seconds.max(0.005)) * sr as f32)
        .round()
        .max(32.0) as usize;
    let total_len = actual.len().max(expected.len());
    if total_len == 0 {
        return Vec::new();
    }
    let window_count = total_len.div_ceil(window_samples);
    let mut analyzer = SpectrumAnalyzer::new(tolerances.fft_size, WindowFunction::Hann, sr, -120.0);
    let edges = foreign_band_edges(sr);
    let mut levels_a: Vec<f32> = Vec::new();
    let mut levels_e: Vec<f32> = Vec::new();

    let mut kinds: Vec<Option<OverlayIssueKind>> = Vec::with_capacity(window_count);
    let mut magnitudes: Vec<f32> = Vec::with_capacity(window_count);

    for window in 0..window_count {
        let s0 = window * window_samples;
        let s1 = ((window + 1) * window_samples).min(total_len);
        let a_chunk = slice_finite(actual, s0, s1);
        let e_chunk = slice_finite(expected, s0, s1);
        let a_rms = rms_level(&a_chunk);
        let e_rms = rms_level(&e_chunk);
        let clip_count = a_chunk
            .iter()
            .filter(|s| s.abs() >= tolerances.clip_level)
            .count();

        let mut jumps = 0_usize;
        let first_jump = s0.max(1);
        for abs_index in first_jump..s1 {
            let current = sample_finite(actual, abs_index);
            let previous = sample_finite(actual, abs_index - 1);
            if (current - previous).abs() > tolerances.click_jump_threshold.abs() {
                jumps += 1;
            }
        }

        let (foreign_count, mean_band_diff, max_excess) =
            if clip_count == 0 && jumps == 0 && e_rms >= tolerances.tail_expected_max_rms {
                levels_a.clear();
                levels_a.extend_from_slice(&analyzer.spectrum_db(&a_chunk).magnitudes_db);
                levels_e.clear();
                levels_e.extend_from_slice(&analyzer.spectrum_db(&e_chunk).magnitudes_db);
                band_comparison_db(&levels_a, &levels_e, analyzer.bin_hz(), &edges)
            } else {
                (0, 0.0, 0.0)
            };
        let qualifying_foreign = if max_excess > tolerances.foreign_band_excess_db {
            foreign_count
        } else {
            0
        };

        let (kind, magnitude) = if clip_count >= tolerances.min_clip_samples_per_window {
            (Some(OverlayIssueKind::Clipping), clip_count as f32)
        } else if jumps > 0 {
            (Some(OverlayIssueKind::Click), jumps as f32)
        } else if e_rms < tolerances.tail_expected_max_rms && a_rms > tolerances.tail_active_min_rms
        {
            (Some(OverlayIssueKind::ReverbTail), a_rms)
        } else if e_rms >= tolerances.tail_expected_max_rms && a_rms < e_rms * tolerances.drop_ratio
        {
            (Some(OverlayIssueKind::VolumeDrop), a_rms / e_rms.max(1e-6))
        } else if e_rms >= tolerances.tail_expected_max_rms
            && clip_count == 0
            && a_rms > e_rms * 1.05
            && (qualifying_foreign >= tolerances.min_foreign_bands
                || a_rms > e_rms * tolerances.extra_level_ratio)
        {
            (Some(OverlayIssueKind::LayeredTrack), max_excess)
        } else if mean_band_diff > tolerances.spectral_mismatch_db {
            (Some(OverlayIssueKind::SpectralMismatch), mean_band_diff)
        } else {
            (None, 0.0)
        };
        kinds.push(kind);
        magnitudes.push(magnitude);
    }

    let mut issues: Vec<OverlayIssue> = Vec::new();
    let mut index = 0_usize;
    while index < window_count {
        let Some(kind) = kinds[index] else {
            index += 1;
            continue;
        };
        let start_window = index;
        let mut magnitude = magnitudes[index];
        index += 1;
        while index < window_count && kinds[index] == Some(kind) {
            magnitude = magnitude.max(magnitudes[index]);
            index += 1;
        }
        issues.push(make_issue(
            kind,
            start_window,
            index,
            window_samples,
            sr,
            magnitude,
        ));
    }
    issues
}

fn make_issue(
    kind: OverlayIssueKind,
    start_window: usize,
    end_window_exclusive: usize,
    window_samples: usize,
    sample_rate: u32,
    magnitude: f32,
) -> OverlayIssue {
    let start = (start_window * window_samples) as f32 / sample_rate as f32;
    let end = (end_window_exclusive * window_samples) as f32 / sample_rate as f32;
    let detail = match kind {
        OverlayIssueKind::LayeredTrack => format!("foreign band excess {magnitude:.1} dB"),
        OverlayIssueKind::VolumeDrop => format!("RMS ratio {magnitude:.3}"),
        OverlayIssueKind::Click => format!("~{magnitude:.0} jumps in burst"),
        OverlayIssueKind::ReverbTail => format!("residual RMS {magnitude:.3}"),
        OverlayIssueKind::Clipping => format!("{magnitude:.0} clipped samples"),
        OverlayIssueKind::SpectralMismatch => format!("band diff {magnitude:.1} dB"),
    };
    OverlayIssue {
        kind,
        start_seconds: start,
        end_seconds: end,
        detail,
    }
}

fn sample_finite(samples: &[f32], index: usize) -> f32 {
    samples
        .get(index)
        .copied()
        .filter(|s| s.is_finite())
        .unwrap_or(0.0)
}

fn slice_finite(samples: &[f32], start: usize, end: usize) -> Vec<f32> {
    let len = end.saturating_sub(start);
    (0..len)
        .map(|i| sample_finite(samples, start + i))
        .collect()
}

fn foreign_band_edges(sample_rate: u32) -> Vec<f32> {
    const COUNT: usize = 40;
    let low = 50.0_f32;
    let high = (sample_rate.max(1) as f32 * 0.5).clamp(500.0, 20_000.0);
    (0..=COUNT)
        .map(|i| low * (high / low).powf(i as f32 / COUNT as f32))
        .collect()
}

fn band_comparison_db(
    levels_a_db: &[f32],
    levels_e_db: &[f32],
    bin_hz: f32,
    edges: &[f32],
) -> (usize, f32, f32) {
    let mut foreign_count = 0_usize;
    let mut abs_sum = 0.0_f32;
    let mut max_excess = 0.0_f32;
    let mut bands = 0_usize;
    for pair in edges.windows(2) {
        let (low, high) = (pair[0], pair[1]);
        let mut max_a = -140.0_f32;
        let mut max_e = -140.0_f32;
        for bin in 0..levels_a_db.len().min(levels_e_db.len()) {
            let freq = bin as f32 * bin_hz;
            if freq >= low && freq <= high {
                max_a = max_a.max(levels_a_db[bin]);
                max_e = max_e.max(levels_e_db[bin]);
            }
        }
        if max_e < -139.0 && max_a < -139.0 {
            continue;
        }
        let diff = max_a - max_e;
        abs_sum += diff.abs();
        max_excess = max_excess.max(diff);
        if diff > 10.0 {
            foreign_count += 1;
        }
        bands += 1;
    }
    let mean = if bands == 0 {
        0.0
    } else {
        abs_sum / bands as f32
    };
    (foreign_count, mean, max_excess)
}

/// Diverging color ramp for dB difference: blue (negative) -> dark (0) -> orange/red (positive).
pub fn difference_color(diff_db: f32, max_abs_db: f32) -> Color {
    let span = max_abs_db.abs().max(1.0);
    let value = if diff_db.is_finite() { diff_db } else { 0.0 };
    let t = (value / span).clamp(-1.0, 1.0);
    let neutral = Color::rgba(0.09, 0.09, 0.13, 1.0);
    if t < 0.0 {
        let local = -t;
        let target = Color::rgba(0.18, 0.42, 0.98, 1.0);
        return Color::rgba(
            neutral.r + (target.r - neutral.r) * local,
            neutral.g + (target.g - neutral.g) * local,
            neutral.b + (target.b - neutral.b) * local,
            1.0,
        );
    }
    if t <= 0.66 {
        let local = t / 0.66;
        let target = Color::rgba(0.98, 0.62, 0.14, 1.0);
        return Color::rgba(
            neutral.r + (target.r - neutral.r) * local,
            neutral.g + (target.g - neutral.g) * local,
            neutral.b + (target.b - neutral.b) * local,
            1.0,
        );
    }
    let blend = ((t - 0.66) / 0.34).clamp(0.0, 1.0);
    let mid = Color::rgba(0.98, 0.62, 0.14, 1.0);
    let edge = Color::rgba(0.98, 0.2, 0.16, 1.0);
    Color::rgba(
        mid.r + (edge.r - mid.r) * blend,
        mid.g + (edge.g - mid.g) * blend,
        mid.b + (edge.b - mid.b) * blend,
        1.0,
    )
}

/// Summary returned by comparison overlay drawing functions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayPanelSummary {
    pub curves_points: usize,
    pub heatmap_cells: usize,
    pub highlighted_windows: usize,
    pub max_diff_value: f32,
    pub mean_diff_value: f32,
}

/// Options for spectrogram overlay and difference map panels.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrogramCompareOptions {
    pub config: SpectrogramConfig,
    pub contour_level_db: f32,
    pub columns: usize,
    pub rows: usize,
}

impl Default for SpectrogramCompareOptions {
    fn default() -> Self {
        Self {
            config: SpectrogramConfig::default(),
            contour_level_db: -45.0,
            columns: 120,
            rows: 40,
        }
    }
}

struct FrameSpec<'a> {
    title: &'a str,
    x_range: (f32, f32),
    y_range: (f32, f32),
    x_unit: &'a str,
    y_unit: &'a str,
    x_ticks: Vec<(f32, String)>,
    y_ticks: Vec<(f32, String)>,
    legend: Vec<AudioLegendItem>,
    reserve_colorbar: bool,
}

fn draw_comparison_frame(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    spec: FrameSpec<'_>,
) -> PlotArea {
    let w = (frame_rect.max.x - frame_rect.min.x).abs().max(0.1);
    let h = (frame_rect.max.y - frame_rect.min.y).abs().max(0.1);
    draw_viz_rect(scene, frame_rect, VIZ_PANEL_BG);
    draw_viz_rect_stroke(scene, frame_rect, VIZ_BORDER, h * 0.004);
    let font_size = (h * 0.075).clamp(0.09, 0.32);
    let label_style = TextStyle {
        font_size: font_size * 0.85,
        line_height: font_size,
        max_width: None,
        align: TextAlign::Left,
    };
    let left_pad = w * 0.12;
    let right_pad = if spec.reserve_colorbar {
        w * 0.16
    } else {
        w * 0.03
    };
    let top_pad = h * 0.2;
    let bottom_pad = h * 0.18;
    let plot_rect = UiRect::new(
        VectorPoint::new(frame_rect.min.x + left_pad, frame_rect.min.y + bottom_pad),
        VectorPoint::new(
            (frame_rect.max.x - right_pad).max(frame_rect.min.x + left_pad + w * 0.2),
            frame_rect.max.y - top_pad,
        ),
    );
    draw_viz_rect(scene, plot_rect, VIZ_PLOT_BG);
    let area = PlotArea {
        rect: plot_rect,
        x_min: spec.x_range.0.min(spec.x_range.1),
        x_max: spec
            .x_range
            .0
            .max(spec.x_range.1)
            .max(spec.x_range.0 + 1e-6),
        y_min: spec.y_range.0.min(spec.y_range.1),
        y_max: spec
            .y_range
            .0
            .max(spec.y_range.1)
            .max(spec.y_range.0 + 1e-6),
    };

    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            frame_rect.min.x + w * 0.015,
            frame_rect.max.y - font_size * 1.5,
        ),
        spec.title,
        TextStyle {
            font_size,
            line_height: font_size * 1.2,
            max_width: None,
            align: TextAlign::Left,
        },
        VIZ_TEXT,
        w * 0.42,
    );

    let mut legend_x = frame_rect.min.x + w * 0.47;
    let legend_y = frame_rect.max.y - font_size * 1.5;
    for item in &spec.legend {
        let swatch = font_size * 0.6;
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(legend_x, legend_y + font_size * 0.1),
                VectorPoint::new(legend_x + swatch, legend_y + font_size * 0.7),
            ),
            item.color,
        );
        legend_x += swatch + font_size * 0.25;
        let item_w = font.layout(&item.label, label_style).width;
        if legend_x + item_w > frame_rect.max.x - w * 0.01 {
            break;
        }
        TextRun {
            origin: VectorPoint::new(legend_x, legend_y),
            color: VIZ_TEXT,
            style: label_style,
        }
        .draw(font, scene, &item.label);
        legend_x += item_w + font_size * 0.9;
    }

    for (value, label) in &spec.y_ticks {
        let p = area.map_point(area.x_min, *value);
        draw_viz_line(
            scene,
            plot_rect.min.x,
            p.y,
            plot_rect.max.x,
            p.y,
            Color::rgba(0.18, 0.24, 0.32, 0.9),
            h * 0.0025,
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(frame_rect.min.x + w * 0.01, p.y - font_size * 0.32),
            label,
            label_style,
            VIZ_MUTED_TEXT,
            left_pad * 0.85,
        );
    }
    for (value, label) in &spec.x_ticks {
        let p = area.map_point(*value, area.y_min);
        draw_viz_line(
            scene,
            p.x,
            plot_rect.min.y,
            p.x,
            plot_rect.max.y,
            Color::rgba(0.18, 0.24, 0.32, 0.9),
            h * 0.0025,
        );
        let lw = font.layout(label, label_style).width.min(w * 0.18);
        let origin_x = (p.x - lw * 0.5).clamp(
            frame_rect.min.x + w * 0.005,
            (frame_rect.max.x - lw - w * 0.005).max(frame_rect.min.x + w * 0.005),
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(origin_x, frame_rect.min.y + font_size * 0.15),
            label,
            label_style,
            VIZ_MUTED_TEXT,
            w * 0.2,
        );
    }
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            plot_rect.max.x - w * 0.12,
            frame_rect.min.y + font_size * 1.2,
        ),
        spec.x_unit,
        label_style,
        VIZ_TEXT,
        w * 0.14,
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            frame_rect.min.x + w * 0.01,
            plot_rect.max.y + font_size * 0.25,
        ),
        spec.y_unit,
        label_style,
        VIZ_TEXT,
        left_pad * 0.9,
    );
    area
}

/// Draws translucent vertical bands for `issues` and non-overlapping labels above them.
pub fn draw_issue_highlights(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    area: &PlotArea,
    issues: &[OverlayIssue],
    time_range: (f32, f32),
    max_labels: usize,
) -> usize {
    let span = (time_range.1 - time_range.0).max(1e-4);
    let width = (area.rect.max.x - area.rect.min.x).abs();
    let height = (area.rect.max.y - area.rect.min.y).abs();
    let font_size = (height * 0.06).clamp(0.08, 0.24);
    let style = TextStyle {
        font_size,
        line_height: font_size * 1.1,
        max_width: None,
        align: TextAlign::Left,
    };
    let mut bands = 0_usize;
    let mut labels = 0_usize;
    let mut next_free_x = area.rect.min.x;
    for issue in issues {
        if !issue.overlaps_range(time_range.0, time_range.1) || bands >= 64 {
            continue;
        }
        let t0 = issue.start_seconds.clamp(time_range.0, time_range.1);
        let t1 = issue.end_seconds.clamp(time_range.0, time_range.1).max(t0);
        let x0 = area.rect.min.x + ((t0 - time_range.0) / span) * width;
        let x1 = (area.rect.min.x + ((t1 - time_range.0) / span) * width).max(x0 + width * 0.004);
        let color = issue.kind.color();
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(x0, area.rect.min.y),
                VectorPoint::new(x1, area.rect.max.y),
            ),
            Color { a: 0.24, ..color },
        );
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(x0, area.rect.max.y - height * 0.025),
                VectorPoint::new(x1, area.rect.max.y),
            ),
            Color { a: 0.85, ..color },
        );
        bands += 1;
        if labels < max_labels && x0 + font_size * 0.8 >= next_free_x {
            let label_w = (x1 - x0).max(font_size * issue.kind.label().len() as f32 * 0.62);
            draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x0 + font_size * 0.2, area.rect.max.y - font_size * 2.4),
                issue.kind.label(),
                style,
                color,
                label_w.max(font_size * 3.5),
            );
            next_free_x = x0 + label_w.max(font_size * 4.5) + font_size * 0.8;
            labels += 1;
        }
    }
    bands
}

fn sample_at_linear(samples: &[f32], index: usize) -> f32 {
    samples
        .get(index)
        .copied()
        .filter(|s| s.is_finite())
        .unwrap_or(0.0)
}

/// Panel: waveform curves of actual and expected on one time axis with issue bands.
pub fn draw_waveform_overlay_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    actual: &[f32],
    expected: &[f32],
    sample_rate: u32,
    issues: &[OverlayIssue],
) -> OverlayPanelSummary {
    let sr = sample_rate.max(1);
    let total = actual.len().max(expected.len()).max(2);
    let duration = total as f32 / sr as f32;
    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title: "Waveform: expected vs actual",
            x_range: (0.0, duration),
            y_range: (-1.05, 1.05),
            x_unit: "s",
            y_unit: "amp",
            x_ticks: (0..5)
                .map(|i| {
                    let t = duration * i as f32 / 4.0;
                    (t, format!("{t:.2}s"))
                })
                .collect(),
            y_ticks: vec![
                (-1.0, "-1.0".into()),
                (0.0, "0.0".into()),
                (1.0, "+1.0".into()),
            ],
            legend: vec![
                AudioLegendItem::new("expected", VIZ_GREEN),
                AudioLegendItem::new("actual", VIZ_CYAN),
                AudioLegendItem::new("issue", VIZ_MAGENTA),
            ],
            reserve_colorbar: false,
        },
    );
    let time_range = (0.0, duration);
    let highlighted = draw_issue_highlights(font, scene, &area, issues, time_range, 6);

    let points_cap = 1024_usize;
    let stride = total.div_ceil(points_cap).max(1);
    let expected_pts: Vec<(f32, f32)> = (0..total)
        .step_by(stride)
        .map(|i| (i as f32 / sr as f32, sample_at_linear(expected, i)))
        .collect();
    let actual_pts: Vec<(f32, f32)> = (0..total)
        .step_by(stride)
        .map(|i| (i as f32 / sr as f32, sample_at_linear(actual, i)))
        .collect();
    let width = (frame_rect.max.y - frame_rect.min.y).abs() * 0.005;
    area.draw_polyline(scene, &expected_pts, VIZ_GREEN, width, 2048);
    area.draw_polyline(
        scene,
        &actual_pts,
        Color {
            a: 0.88,
            ..VIZ_CYAN
        },
        width * 1.3,
        2048,
    );

    let mut max_err = 0.0_f32;
    let mut sum_err = 0.0_f32;
    for i in 0..total {
        let err = (sample_at_linear(actual, i) - sample_at_linear(expected, i)).abs();
        max_err = max_err.max(err);
        sum_err += err;
    }
    OverlayPanelSummary {
        curves_points: expected_pts.len() + actual_pts.len(),
        heatmap_cells: 0,
        highlighted_windows: highlighted,
        max_diff_value: max_err,
        mean_diff_value: sum_err / total as f32,
    }
}

/// Panel: RMS and peak envelopes of actual vs expected with issue bands.
pub fn draw_envelope_overlay_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    actual: &[f32],
    expected: &[f32],
    sample_rate: u32,
    issues: &[OverlayIssue],
) -> OverlayPanelSummary {
    let sr = sample_rate.max(1);
    let window_frames = (sr as usize / 100).max(32);
    let hop_frames = (sr as usize / 200).max(16);
    let series_a = EnvelopeSeries::from_samples(actual, sr, window_frames, hop_frames);
    let series_e = EnvelopeSeries::from_samples(expected, sr, window_frames, hop_frames);
    let duration = (actual.len().max(expected.len()).max(2)) as f32 / sr as f32;
    let peak = series_a
        .points
        .iter()
        .map(|p| p.peak)
        .chain(series_e.points.iter().map(|p| p.peak))
        .fold(1.0_f32, f32::max)
        * 1.08;

    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title: "Envelope RMS/peak: expected vs actual",
            x_range: (0.0, duration),
            y_range: (0.0, peak),
            x_unit: "s",
            y_unit: "amp",
            x_ticks: (0..5)
                .map(|i| {
                    let t = duration * i as f32 / 4.0;
                    (t, format!("{t:.2}s"))
                })
                .collect(),
            y_ticks: vec![
                (0.0, "0".into()),
                (peak * 0.5, format!("{:.2}", peak * 0.5)),
                (peak * 0.9, format!("{:.2}", peak * 0.9)),
            ],
            legend: vec![
                AudioLegendItem::new("exp RMS", VIZ_GREEN),
                AudioLegendItem::new("act RMS", VIZ_CYAN),
                AudioLegendItem::new("act peak", VIZ_AMBER),
            ],
            reserve_colorbar: false,
        },
    );
    let highlighted = draw_issue_highlights(font, scene, &area, issues, (0.0, duration), 6);

    let exp_rms: Vec<(f32, f32)> = series_e
        .points
        .iter()
        .map(|p| (p.time_seconds, p.rms))
        .collect();
    let act_rms: Vec<(f32, f32)> = series_a
        .points
        .iter()
        .map(|p| (p.time_seconds, p.rms))
        .collect();
    let act_peak: Vec<(f32, f32)> = series_a
        .points
        .iter()
        .map(|p| (p.time_seconds, p.peak))
        .collect();
    let w = (frame_rect.max.y - frame_rect.min.y).abs() * 0.006;
    area.draw_polyline(scene, &exp_rms, VIZ_GREEN, w, 1024);
    area.draw_polyline(scene, &act_rms, VIZ_CYAN, w, 1024);
    area.draw_polyline(scene, &act_peak, VIZ_AMBER, w * 0.8, 1024);

    let count = series_a.points.len().min(series_e.points.len());
    let mean_diff = if count == 0 {
        0.0
    } else {
        series_a
            .points
            .iter()
            .take(count)
            .zip(series_e.points.iter())
            .map(|(a, e)| (a.rms - e.rms).abs())
            .sum::<f32>()
            / count as f32
    };
    OverlayPanelSummary {
        curves_points: exp_rms.len() + act_rms.len() + act_peak.len(),
        heatmap_cells: 0,
        highlighted_windows: highlighted,
        max_diff_value: (act_rms.len() as f32 - exp_rms.len() as f32).abs(),
        mean_diff_value: mean_diff,
    }
}

fn freq_label(freq: f32) -> String {
    if freq >= 1000.0 {
        if (freq / 1000.0 - (freq / 1000.0).round()).abs() < 0.05 {
            format!("{:.0}k", freq / 1000.0)
        } else {
            format!("{:.1}k", freq / 1000.0)
        }
    } else {
        format!("{freq:.0}")
    }
}

fn log_freq_ticks(
    freq_low: f32,
    freq_high: f32,
    position: impl Fn(f32) -> f32,
) -> Vec<(f32, String)> {
    [
        50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
    ]
    .into_iter()
    .filter(|f| *f >= freq_low * 1.02 && *f <= freq_high * 0.98)
    .map(|f| (position(f), freq_label(f)))
    .collect()
}

/// Options for spectrum overlay curves.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumOverlayOptions {
    pub sample_rate: u32,
    pub scale: SpectrogramFrequencyScale,
    pub fft_size: usize,
    pub min_db: f32,
    pub max_db: f32,
}

impl Default for SpectrumOverlayOptions {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            scale: SpectrogramFrequencyScale::Logarithmic,
            fft_size: 2048,
            min_db: -100.0,
            max_db: 0.0,
        }
    }
}

/// Panel: two FFT curves (expected and actual) on linear or logarithmic frequency axis.
pub fn draw_spectrum_overlay_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    actual: &[f32],
    expected: &[f32],
    options: &SpectrumOverlayOptions,
    issues: &[OverlayIssue],
) -> OverlayPanelSummary {
    let scale = options.scale;
    let sr = options.sample_rate.max(1);
    let nyquist = sr as f32 * 0.5;
    let mut a_spec =
        SpectrumAnalyzer::new(options.fft_size, WindowFunction::Hann, sr, options.min_db);
    let a_curve = a_spec.spectrum_db(actual);
    let a_levels = a_curve.magnitudes_db.clone();
    let a_bin_hz = a_curve.bin_hz;
    let mut e_spec =
        SpectrumAnalyzer::new(options.fft_size, WindowFunction::Hann, sr, options.min_db);
    let e_curve = e_spec.spectrum_db(expected);
    let e_levels = e_curve.magnitudes_db.clone();

    let freq_low = if scale == SpectrogramFrequencyScale::Linear {
        0.0
    } else {
        40.0
    };
    let pos_for = |freq: f32| -> f32 {
        if scale == SpectrogramFrequencyScale::Linear {
            (freq / nyquist.max(1.0)).clamp(0.0, 1.0)
        } else {
            let base = freq_low;
            let ratio = (freq.max(base) / base).ln() / (nyquist / base).ln();
            if ratio.is_finite() {
                ratio.clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
    };
    let x_ticks = match scale {
        SpectrogramFrequencyScale::Linear => (0..5)
            .map(|i| {
                let f = nyquist * i as f32 / 4.0;
                (f, freq_label(f))
            })
            .collect(),
        SpectrogramFrequencyScale::Logarithmic => log_freq_ticks(freq_low, nyquist, pos_for),
    };
    let x_range = match scale {
        SpectrogramFrequencyScale::Linear => (0.0, nyquist),
        SpectrogramFrequencyScale::Logarithmic => (0.0, 1.0),
    };
    let title = match scale {
        SpectrogramFrequencyScale::Linear => "FFT spectrum overlay (linear Hz)",
        SpectrogramFrequencyScale::Logarithmic => "FFT spectrum overlay (log Hz)",
    };
    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title,
            x_range,
            y_range: (options.min_db, options.max_db),
            x_unit: "Hz",
            y_unit: "dB",
            x_ticks,
            y_ticks: vec![
                (options.min_db, format!("{:.0}", options.min_db)),
                (
                    (options.min_db + options.max_db) * 0.5,
                    format!("{:.0}", (options.min_db + options.max_db) * 0.5),
                ),
                (options.max_db - 5.0, format!("{:.0}", options.max_db - 5.0)),
            ],
            legend: vec![
                AudioLegendItem::new("expected", VIZ_GREEN),
                AudioLegendItem::new("actual", VIZ_CYAN),
            ],
            reserve_colorbar: false,
        },
    );

    let bins = a_levels.len().min(e_levels.len()).max(1);
    let to_points = |levels: &[f32]| -> Vec<(f32, f32)> {
        (0..bins)
            .filter(|bin| {
                let f = *bin as f32 * a_bin_hz;
                f >= freq_low && f <= nyquist
            })
            .map(|bin| {
                let f = bin as f32 * a_bin_hz;
                let x = match scale {
                    SpectrogramFrequencyScale::Linear => f,
                    SpectrogramFrequencyScale::Logarithmic => pos_for(f),
                };
                (x, levels[bin])
            })
            .collect()
    };
    let e_pts = to_points(&e_levels);
    let a_pts = to_points(&a_levels);
    let w = (frame_rect.max.y - frame_rect.min.y).abs() * 0.006;
    area.draw_polyline(scene, &e_pts, VIZ_GREEN, w, 2048);
    area.draw_polyline(scene, &a_pts, VIZ_CYAN, w, 2048);
    let mean_diff = a_levels
        .iter()
        .take(bins)
        .zip(e_levels.iter())
        .map(|(a, e)| (a - e).abs())
        .sum::<f32>()
        / bins as f32;
    // Time-domain issues shown as compact badges at top of spectrum plot (x axis here is Hz, not time).
    let mut drawn_badges = 0_usize;
    let mut badge_x = area.rect.min.x + 0.05;
    for issue in issues.iter().take(4) {
        let bw = ((area.rect.max.x - area.rect.min.x) * 0.2).max(0.2);
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(badge_x, area.rect.max.y - height_of(&area) * 0.04),
                VectorPoint::new(badge_x + bw, area.rect.max.y),
            ),
            Color {
                a: 0.75,
                ..issue.kind.color()
            },
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(badge_x + 0.04, area.rect.max.y - height_of(&area) * 0.05),
            issue.kind.label(),
            TextStyle {
                font_size: (height_of(&area) * 0.04).clamp(0.07, 0.2),
                line_height: 0.1,
                max_width: None,
                align: TextAlign::Left,
            },
            VIZ_TEXT,
            bw - 0.06,
        );
        badge_x += bw + 0.06;
        drawn_badges += 1;
    }
    OverlayPanelSummary {
        curves_points: e_pts.len() + a_pts.len(),
        heatmap_cells: 0,
        highlighted_windows: drawn_badges,
        max_diff_value: 0.0,
        mean_diff_value: mean_diff,
    }
}

fn height_of(area: &PlotArea) -> f32 {
    (area.rect.max.y - area.rect.min.y).abs()
}

type TickLabels = Vec<(f32, String)>;

fn view_ticks(config: &SpectrogramConfig, duration: f32) -> (TickLabels, TickLabels) {
    let x_ticks = (0..5)
        .map(|i| {
            let t = duration * i as f32 / 4.0;
            (t, format!("{t:.2}s"))
        })
        .collect();
    let (low, high) = config.frequency_range_hz();
    let y_ticks = match config.scale {
        SpectrogramFrequencyScale::Linear => (0..5)
            .map(|i| {
                let pos = i as f32 / 4.0;
                let f = config.freq_at_position(pos);
                (pos, freq_label(f))
            })
            .collect(),
        SpectrogramFrequencyScale::Logarithmic => {
            let mut ticks = log_freq_ticks(low, high, |f| config.position_for_freq(f));
            if ticks.len() < 3 {
                ticks = (0..4)
                    .map(|i| {
                        let pos = i as f32 / 3.0;
                        (pos, freq_label(config.freq_at_position(pos)))
                    })
                    .collect();
            }
            ticks
        }
    };
    (x_ticks, y_ticks)
}

fn draw_heatmap_rect(
    scene: &mut Scene,
    area: &PlotArea,
    view: &Spectrogram,
    columns: usize,
    rows: usize,
) -> usize {
    let cols = columns.max(1);
    let rows = rows.max(1);
    let width = (area.rect.max.x - area.rect.min.x).abs();
    let height = (area.rect.max.y - area.rect.min.y).abs();
    let duration = view.duration_seconds().max(1e-4);
    for col in 0..cols {
        let frac_t = (col as f32 + 0.5) / cols as f32;
        let time_sec = view.duration_seconds() * frac_t;
        let time_bin = ((time_sec / duration) * view.matrix.time_bins as f32)
            .floor()
            .clamp(0.0, view.matrix.time_bins.saturating_sub(1) as f32)
            as usize;
        let x0 = area.rect.min.x + width * col as f32 / cols as f32;
        let x1 = area.rect.min.x + width * (col + 1) as f32 / cols as f32;
        for row in 0..rows {
            let pos = (row as f32 + 0.5) / rows as f32;
            let freq = view.config.freq_at_position(pos);
            let level = if view.matrix.time_bins == 0 {
                view.config.min_db
            } else {
                view.level_db_at(time_bin, freq)
            };
            let y0 = area.rect.min.y + height * row as f32 / rows as f32;
            let y1 = area.rect.min.y + height * (row + 1) as f32 / rows as f32;
            draw_viz_rect(
                scene,
                UiRect::new(
                    VectorPoint::new(x0, y0),
                    VectorPoint::new(x1 + width / cols as f32 * 0.05, y1),
                ),
                spectrogram_color(level, view.config.min_db, view.config.max_db),
            );
        }
    }
    cols * rows
}

/// Compact heatmap panel of a precomputed `Spectrogram` (reusable in sync report stacks).
pub fn draw_spectrogram_heatmap_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    view: &Spectrogram,
) -> OverlayPanelSummary {
    let duration = view.duration_seconds().max(1e-3);
    let (x_ticks, y_ticks) = view_ticks(&view.config, duration);
    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title: "Spectrogram (frequency vs time)",
            x_range: (0.0, duration),
            y_range: (0.0, 1.0),
            x_unit: "s",
            y_unit: "Hz",
            x_ticks,
            y_ticks,
            legend: vec![AudioLegendItem::new("dB level", VIZ_AMBER)],
            reserve_colorbar: false,
        },
    );
    let cells = draw_heatmap_rect(scene, &area, view, 120, 40);
    OverlayPanelSummary {
        heatmap_cells: cells,
        ..OverlayPanelSummary::default()
    }
}

/// Panel: actual spectrogram heatmap with expected spectral contour overlaid.
pub fn draw_spectrogram_with_expected_contour(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    actual: &[f32],
    expected: &[f32],
    options: &SpectrogramCompareOptions,
    issues: &[OverlayIssue],
) -> OverlayPanelSummary {
    let mut cfg = options.config.clone();
    cfg.min_db = cfg.min_db.min(cfg.max_db - 10.0);
    let mut analyzer = SpectrogramAnalyzer::new();
    let actual_view = analyzer.from_samples(actual, &cfg);
    let expected_view = analyzer.from_samples(expected, &cfg);
    let duration = actual_view.duration_seconds().max(1e-3);
    let (x_ticks, y_ticks) = view_ticks(&cfg, duration);
    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title: "Spectrogram (actual heatmap) + expected contour",
            x_range: (0.0, duration),
            y_range: (0.0, 1.0),
            x_unit: "s",
            y_unit: "Hz",
            x_ticks,
            y_ticks,
            legend: vec![
                AudioLegendItem::new("actual", VIZ_VIOLET),
                AudioLegendItem::new("exp contour", VIZ_GREEN),
            ],
            reserve_colorbar: false,
        },
    );
    let cols = options.columns.clamp(8, 200);
    let rows = options.rows.clamp(8, 96);
    let cells = draw_heatmap_rect(scene, &area, &actual_view, cols, rows);
    let highlighted = draw_issue_highlights(font, scene, &area, issues, (0.0, duration), 6);

    let height = (area.rect.max.y - area.rect.min.y).abs();
    let width = (area.rect.max.x - area.rect.min.x).abs();
    let mut segments = 0_usize;
    let mut path_points = Vec::new();
    let threshold = options.contour_level_db;
    for col in 0..cols {
        for row in 0..rows.saturating_sub(1) {
            let p0 = (row as f32 + 0.5) / rows as f32;
            let p1 = (row as f32 + 1.5) / rows as f32;
            let f0 = cfg.freq_at_position(p0);
            let f1 = cfg.freq_at_position(p1);
            let time = duration * (col as f32 + 0.5) / cols as f32;
            let tb = (time / duration * expected_view.matrix.time_bins.max(1) as f32)
                .floor()
                .clamp(0.0, expected_view.matrix.time_bins.saturating_sub(1) as f32)
                as usize;
            let l0 = expected_view.level_db_at(tb, f0);
            let l1 = expected_view.level_db_at(tb, f1);
            if (l0 >= threshold) != (l1 >= threshold) {
                let denom = (l0 - l1).abs().max(1e-3);
                let blend = ((l0 - threshold) / denom).clamp(0.0, 1.0);
                let pos = p0 + (p1 - p0) * blend;
                let x = area.rect.min.x + width * (col as f32 + 0.5) / cols as f32;
                let y = area.rect.min.y + height * pos;
                let half = (width / cols as f32 * 0.8).max(0.02);
                let mut path = VectorPath::new(VectorPoint::new(x - half, y));
                path.line_to(VectorPoint::new(x + half, y));
                scene.draw(
                    path,
                    Transform2::IDENTITY,
                    Paint::Stroke(Stroke {
                        color: VIZ_GREEN,
                        width: (height * 0.006).max(0.01),
                    }),
                );
                segments += 1;
                path_points.push((x, y));
            }
        }
    }
    OverlayPanelSummary {
        curves_points: segments * 2,
        heatmap_cells: cells,
        highlighted_windows: highlighted,
        max_diff_value: segments as f32,
        mean_diff_value: path_points.len() as f32,
    }
}

/// Panel: difference heatmap (`actual - expected` in dB) with diverging palette and colorbar.
pub fn draw_spectrogram_difference_map(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    actual: &[f32],
    expected: &[f32],
    options: &SpectrogramCompareOptions,
    issues: &[OverlayIssue],
) -> OverlayPanelSummary {
    let mut cfg = options.config.clone();
    cfg.min_db = cfg.min_db.min(-100.0);
    let mut analyzer = SpectrogramAnalyzer::new();
    let actual_view = analyzer.from_samples(actual, &cfg);
    let expected_view = analyzer.from_samples(expected, &cfg);
    let duration = actual_view.duration_seconds().max(1e-3);
    let (x_ticks, y_ticks) = view_ticks(&cfg, duration);
    let area = draw_comparison_frame(
        font,
        scene,
        frame_rect,
        FrameSpec {
            title: "Difference map (actual - expected, dB)",
            x_range: (0.0, duration),
            y_range: (0.0, 1.0),
            x_unit: "s",
            y_unit: "Hz",
            x_ticks,
            y_ticks,
            legend: vec![AudioLegendItem::new("diff dB", VIZ_AMBER)],
            reserve_colorbar: true,
        },
    );

    let cols = options.columns.clamp(8, 200);
    let rows = options.rows.clamp(8, 96);
    let span_db = 30.0_f32;
    let width = (area.rect.max.x - area.rect.min.x).abs();
    let height = (area.rect.max.y - area.rect.min.y).abs();
    let mut max_abs = 0.0_f32;
    let mut sum_abs = 0.0_f32;
    for col in 0..cols {
        let pos_t = (col as f32 + 0.5) / cols as f32;
        for row in 0..rows {
            let pos_f = (row as f32 + 0.5) / rows as f32;
            let freq = cfg.freq_at_position(pos_f);
            let a_db = actual_view.level_db_at(
                (pos_t * actual_view.matrix.time_bins as f32)
                    .floor()
                    .min(actual_view.matrix.time_bins.saturating_sub(1) as f32)
                    as usize,
                freq,
            );
            let e_db = expected_view.level_db_at(
                (pos_t * expected_view.matrix.time_bins as f32)
                    .floor()
                    .min(expected_view.matrix.time_bins.saturating_sub(1) as f32)
                    as usize,
                freq,
            );
            let diff = a_db - e_db;
            max_abs = max_abs.max(diff.abs());
            sum_abs += diff.abs();
            let x0 = area.rect.min.x + width * col as f32 / cols as f32;
            let x1 = area.rect.min.x + width * (col + 1) as f32 / cols as f32;
            let y0 = area.rect.min.y + height * row as f32 / rows as f32;
            let y1 = area.rect.min.y + height * (row + 1) as f32 / rows as f32;
            draw_viz_rect(
                scene,
                UiRect::new(VectorPoint::new(x0, y0), VectorPoint::new(x1 + 0.01, y1)),
                difference_color(diff, span_db),
            );
        }
    }

    // Colorbar in reserved right margin of frame_rect.
    let fw = (frame_rect.max.x - frame_rect.min.x).abs();
    let cb_x0 = frame_rect.max.x - fw * 0.1;
    let cb_x1 = cb_x0 + fw * 0.025;
    let cb_top = area.rect.max.y;
    let cb_bottom = area.rect.min.y;
    let steps = 24_usize;
    for i in 0..steps {
        let frac = i as f32 / (steps - 1) as f32;
        let level = span_db - 2.0 * span_db * frac;
        let y1 = cb_top - (cb_top - cb_bottom) * (i as f32 / steps as f32);
        let y0 = cb_top - (cb_top - cb_bottom) * ((i + 1) as f32 / steps as f32);
        draw_viz_rect(
            scene,
            UiRect::new(
                VectorPoint::new(cb_x0, y0),
                VectorPoint::new(cb_x1, y1 + 0.005),
            ),
            difference_color(level, span_db),
        );
    }
    draw_viz_rect_stroke(
        scene,
        UiRect::new(
            VectorPoint::new(cb_x0, cb_bottom),
            VectorPoint::new(cb_x1, cb_top),
        ),
        VIZ_BORDER,
        0.008,
    );
    let cb_style = TextStyle {
        font_size: (height * 0.065).clamp(0.07, 0.2),
        line_height: 0.1,
        max_width: None,
        align: TextAlign::Left,
    };
    for (label, y) in [
        ("+dB", cb_top),
        ("0", (cb_top + cb_bottom) * 0.5),
        ("-dB", cb_bottom),
    ] {
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(cb_x1 + fw * 0.005, y - cb_style.font_size * 0.5),
            label,
            cb_style,
            VIZ_TEXT,
            fw * 0.05,
        );
    }

    let highlighted = draw_issue_highlights(font, scene, &area, issues, (0.0, duration), 6);
    OverlayPanelSummary {
        curves_points: 0,
        heatmap_cells: cols * rows,
        highlighted_windows: highlighted,
        max_diff_value: max_abs,
        mean_diff_value: sum_abs / (cols * rows) as f32,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::audio::{FmPatch, FmSynth, OfflineAudioRenderer};
    use crate::graphics::OffscreenSceneRenderer;
    use crate::graphics::offscreen::offscreen_test_lock;
    use crate::graphics::vector::{Camera2, assert_valid_svg_xml, scene_to_svg};

    const SR: u32 = 48_000;

    fn base_signal(seconds: f32) -> Vec<f32> {
        let frames = (SR as f32 * seconds) as usize;
        let mut synth = FmSynth::new(4, SR);
        let _ = synth.note_on(FmPatch::lead(), 220.0, 0.55);
        let _ = synth.note_on(FmPatch::electric_piano(), 329.63, 0.4);
        let mut renderer = OfflineAudioRenderer::new(SR, 512);
        let audio = renderer.render_synth(&mut synth, frames);
        let mut mono = Vec::with_capacity(frames);
        for frame in audio.samples.chunks(2) {
            mono.push((frame[0] + frame[1]) * 0.5);
        }
        let peak = mono
            .iter()
            .fold(0.0_f32, |acc, s| acc.max(s.abs()))
            .max(1e-6);
        mono.into_iter().map(|s| s * (0.32 / peak)).collect()
    }

    struct DefectCase {
        slug: &'static str,
        kind: OverlayIssueKind,
        window: (f32, f32),
        expected_override: Option<Vec<f32>>,
        actual: Vec<f32>,
    }

    fn defect_cases() -> Vec<DefectCase> {
        let base = base_signal(6.0);

        let mut dropout = base.clone();
        for s in &mut dropout[(SR as f32 * 1.0) as usize..(SR as f32 * 1.4) as usize] {
            *s = 0.0;
        }

        let mut second_track = base.clone();
        let tone_start = (SR as f32 * 2.0) as usize;
        let tone_end = (SR as f32 * 2.8) as usize;
        for (offset, sample) in second_track[tone_start..tone_end].iter_mut().enumerate() {
            let t = (tone_start + offset) as f32 / SR as f32;
            *sample += 0.24 * (std::f32::consts::TAU * 1_396.91 * t).sin();
        }

        let mut clicked = base.clone();
        for k in 0..6_usize {
            let at = (SR as f32 * 3.5) as usize + k * 480;
            clicked[at] = 0.85;
            clicked[at + 1] = -0.85;
        }

        let mut tail = base.clone();
        let mut expected_with_silence = base.clone();
        let tail_start = (SR as f32 * 4.0) as usize;
        let tail_end = (SR as f32 * 4.8) as usize;
        for i in tail_start..tail_end {
            let elapsed = (i - tail_start) as f32 / SR as f32;
            tail[i] *= (-1.5 * elapsed).exp();
            expected_with_silence[i] = 0.0;
        }

        let mut clipped = base.clone();
        for s in &mut clipped[(SR as f32 * 5.0) as usize..(SR as f32 * 5.4) as usize] {
            *s = (*s * 6.0).clamp(-1.0, 1.0);
        }

        vec![
            DefectCase {
                slug: "dropout",
                kind: OverlayIssueKind::VolumeDrop,
                window: (1.0, 1.4),
                expected_override: None,
                actual: dropout,
            },
            DefectCase {
                slug: "second-track",
                kind: OverlayIssueKind::LayeredTrack,
                window: (2.0, 2.8),
                expected_override: None,
                actual: second_track,
            },
            DefectCase {
                slug: "click",
                kind: OverlayIssueKind::Click,
                window: (3.4, 3.65),
                expected_override: None,
                actual: clicked,
            },
            DefectCase {
                slug: "reverb-tail",
                kind: OverlayIssueKind::ReverbTail,
                window: (4.0, 4.8),
                expected_override: Some(expected_with_silence),
                actual: tail,
            },
            DefectCase {
                slug: "clipping",
                kind: OverlayIssueKind::Clipping,
                window: (5.0, 5.4),
                expected_override: None,
                actual: clipped,
            },
        ]
    }

    #[test]
    fn clean_and_defect_signals_classify_by_kind_and_time_window() {
        let base = base_signal(6.0);
        let tolerances = OverlayIssueTolerances::default();
        assert!(analyze_overlay_issues(&base, &base, SR, &tolerances).is_empty());
        let second_run = base_signal(6.0);
        assert!(analyze_overlay_issues(&second_run, &base, SR, &tolerances).is_empty());

        for case in defect_cases() {
            let expected = case.expected_override.as_deref().unwrap_or(&base);
            let issues = analyze_overlay_issues(&case.actual, expected, SR, &tolerances);
            assert!(
                has_issue_overlapping(issues.as_slice(), case.kind, case.window.0, case.window.1),
                "case {} missed {:?} in {:?}: issues={issues:?}",
                case.slug,
                case.kind,
                case.window
            );
            let of_kind = issues_of_kind(&issues, case.kind);
            for issue in &of_kind {
                assert!(
                    issue.end_seconds >= case.window.0 - 0.12
                        && issue.start_seconds <= case.window.1 + 0.12,
                    "case {} {:?} spread outside window: issue={:?}",
                    case.slug,
                    case.kind,
                    issue
                );
            }
        }
    }

    #[test]
    fn difference_palette_and_spectrogram_panels_build_valid_scene_and_exports() {
        let _guard = offscreen_test_lock();
        assert_ne!(difference_color(-20.0, 30.0), difference_color(20.0, 30.0));

        let base = base_signal(6.0);
        let mut renderer = OffscreenSceneRenderer::new(1400, 950).expect("offscreen renderer");
        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/comparison");
        std::fs::create_dir_all(&out_dir).unwrap();
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1400.0, 950.0),
            world_height: 20.0,
        };
        let cfg = SpectrogramConfig {
            fft_size: 1024,
            hop_size: 256,
            ..SpectrogramConfig::default()
        };
        let comp_options = SpectrogramCompareOptions {
            config: cfg.clone(),
            ..SpectrogramCompareOptions::default()
        };
        let font = VectorFont::neurocast().unwrap();

        for case in defect_cases() {
            let expected = case.expected_override.as_deref().unwrap_or(&base);
            let issues = analyze_overlay_issues(
                &case.actual,
                expected,
                SR,
                &OverlayIssueTolerances::default(),
            );
            let mut scene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
            // Two stacked comparison panels inside top half and bottom-left, diff map bottom-right.
            let top_rect = UiRect::new(VectorPoint::new(-9.6, 2.4), VectorPoint::new(-0.2, 9.4));
            let mid_rect = UiRect::new(VectorPoint::new(0.2, 2.4), VectorPoint::new(9.6, 9.4));
            let bot_left = UiRect::new(VectorPoint::new(-9.6, -9.4), VectorPoint::new(-0.2, 2.0));
            let bot_right = UiRect::new(VectorPoint::new(0.2, -9.4), VectorPoint::new(9.6, 2.0));

            let contour = draw_spectrogram_with_expected_contour(
                &font,
                &mut scene,
                top_rect,
                &case.actual,
                expected,
                &comp_options,
                &issues,
            );
            assert!(contour.heatmap_cells > 1000 && contour.curves_points > 10);
            let wf = draw_waveform_overlay_panel(
                &font,
                &mut scene,
                mid_rect,
                &case.actual,
                expected,
                SR,
                &issues,
            );
            assert!(wf.curves_points > 100);
            let spec = draw_spectrum_overlay_panel(
                &font,
                &mut scene,
                bot_left,
                &case.actual,
                expected,
                &SpectrumOverlayOptions {
                    sample_rate: SR,
                    scale: SpectrogramFrequencyScale::Logarithmic,
                    ..SpectrumOverlayOptions::default()
                },
                &issues,
            );
            assert!(spec.curves_points > 50);
            let diff = draw_spectrogram_difference_map(
                &font,
                &mut scene,
                bot_right,
                &case.actual,
                expected,
                &comp_options,
                &issues,
            );
            assert!(diff.heatmap_cells > 1000);

            // Also verify envelope overlay on a separate quick scene.
            let mut env_scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
            let env_sum = draw_envelope_overlay_panel(
                &font,
                &mut env_scene,
                UiRect::new(VectorPoint::new(-9.6, -9.0), VectorPoint::new(9.6, 9.0)),
                &case.actual,
                expected,
                SR,
                &issues,
            );
            assert!(env_sum.curves_points > 100);

            let mesh = scene.tessellate().expect("comparison scene tessellates");
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite()))
            );

            let svg = scene_to_svg(&scene, 1400, 950);
            assert_valid_svg_xml(&svg);
            let png_bytes = renderer.render_scene_png(&scene).expect("PNG render");
            let decoder = png::Decoder::new(std::io::Cursor::new(&png_bytes));
            let mut reader = decoder.read_info().unwrap();
            let mut buf = vec![0_u8; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut buf).unwrap();
            assert_eq!((info.width, info.height), (1400, 950));
            let distinct: std::collections::BTreeSet<(u8, u8, u8)> = buf
                .chunks_exact(4)
                .step_by(97)
                .map(|px| (px[0], px[1], px[2]))
                .collect();
            assert!(
                distinct.len() > 15,
                "rich non-uniform PNG expected for {}",
                case.slug
            );

            std::fs::write(out_dir.join(format!("overlay-{}.svg", case.slug)), &svg).unwrap();
            std::fs::write(
                out_dir.join(format!("overlay-{}.png", case.slug)),
                &png_bytes,
            )
            .unwrap();
        }

        // Also save a standalone compact heatmap panel and difference map PNG for visual check.
        let analysis_view = SpectrogramAnalyzer::new().from_samples(&base, &cfg);
        let mut heat_scene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
        draw_spectrogram_heatmap_panel(
            &font,
            &mut heat_scene,
            UiRect::new(VectorPoint::new(-9.5, -9.0), VectorPoint::new(9.5, 9.0)),
            &analysis_view,
        );
        let _ = heat_scene.tessellate().unwrap();
    }
}
