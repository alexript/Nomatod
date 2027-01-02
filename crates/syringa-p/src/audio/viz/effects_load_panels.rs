//! Mixer/effects panels (sends/returns, delay, reverb, distortion, dry/wet) and output load.

use super::draw_fitted_text;
use super::{
    AudioAxesSpec, AudioLegendItem, PlotArea, VIZ_AMBER, VIZ_BORDER, VIZ_CYAN, VIZ_GREEN,
    VIZ_MAGENTA, VIZ_MUTED_TEXT, VIZ_PANEL_BG, VIZ_PLOT_BG, VIZ_RED, VIZ_TEXT, VIZ_VIOLET,
    draw_audio_frame, draw_viz_line, draw_viz_rect, draw_viz_rect_stroke,
};
use crate::audio::analysis::rms_level;
use crate::audio::telemetry::{EffectsSnapshot, OutputMetricsSnapshot};
use crate::audio::{DelayParameters, DistortionParameters, EffectSends, ReverbParameters};
use crate::graphics::text::{TextRun, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Scene, VectorPoint};

/// Measured RMS/peak levels of a bus PCM slice.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BusLevels {
    pub rms: f32,
    pub peak: f32,
}

impl BusLevels {
    pub fn from_pcm(samples: &[f32]) -> Self {
        let finite_peak = samples
            .iter()
            .filter(|s| s.is_finite())
            .fold(0.0_f32, |acc, s| acc.max(s.abs()));
        Self {
            rms: rms_level(samples),
            peak: finite_peak,
        }
    }
}

/// Levels of effect return signals (delay, reverb, distortion wet return).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EffectReturnLevels {
    pub delay: f32,
    pub reverb: f32,
    pub distortion: f32,
}

/// Discrete echo peaks `(time_seconds, amplitude)` of a delay model with `0 <= feedback < 1`.
pub fn delay_echo_peaks(parameters: DelayParameters, max_echoes: usize) -> Vec<(f32, f32)> {
    let delay = parameters.time_seconds.max(0.01);
    let feedback = parameters.feedback.clamp(0.0, 0.999).abs();
    let mix = parameters.mix.clamp(0.0, 1.0);
    let count = max_echoes.clamp(1, 64);
    (0..count)
        .map(|index| {
            let gain = if index == 0 {
                mix.max(0.05)
            } else {
                mix.max(0.05) * feedback.powi(index as i32)
            };
            (delay * index as f32, gain.clamp(0.0, 1.0))
        })
        .collect()
}

/// Heuristic RT60 (seconds) estimated from `room_size` and `damping` of `ReverbParameters`.
pub fn estimate_reverb_rt60(parameters: ReverbParameters) -> f32 {
    let room = if parameters.room_size.is_finite() {
        parameters.room_size.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let damping = if parameters.damping.is_finite() {
        parameters.damping.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((0.35 + room * 3.2) * (1.0 - 0.35 * damping)).max(0.05)
}

/// Transfer curve `y = f(x)` matching the engine's normalized `tanh` distortion stage.
///
/// `send` is the bus effect send amount and `mix` is `DistortionParameters::mix`, matching
/// `AudioEffects` (`wet_mix = send * mix`, `y = x + (wet - x) * wet_mix`).
pub fn distortion_transfer_curve(
    parameters: DistortionParameters,
    send: f32,
    sample_count: usize,
) -> Vec<(f32, f32)> {
    let count = sample_count.clamp(3, 256);
    let drive = parameters.drive.clamp(0.01, 32.0);
    let normalization = drive.tanh().max(0.0001);
    let wet_mix = (send * parameters.mix).clamp(0.0, 1.0);
    (0..count)
        .map(|index| {
            let x = -1.0 + 2.0 * index as f32 / (count - 1) as f32;
            let wet = (x * drive).tanh() / normalization;
            (x, x + (wet - x) * wet_mix)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectsMixerPanelOptions {
    pub curve_points: usize,
}

impl Default for EffectsMixerPanelOptions {
    fn default() -> Self {
        Self { curve_points: 96 }
    }
}

/// Borrowed inputs of the effects & mixer panel (levels, snapshot, and dry/wet PCM).
#[derive(Debug, Default)]
pub struct EffectsMixerInput<'a> {
    pub snapshot: Option<&'a EffectsSnapshot>,
    pub music_bus: BusLevels,
    pub sfx_bus: BusLevels,
    pub returns: EffectReturnLevels,
    pub music_muted: bool,
    pub sfx_muted: bool,
    pub dry: &'a [f32],
    pub wet: &'a [f32],
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectsMixerSummary {
    pub echo_peaks: Vec<(f32, f32)>,
    pub rt60_seconds: f32,
    pub distortion_points: usize,
    pub any_bypassed: bool,
    pub muted: bool,
}

#[derive(Clone, Copy)]
struct MiniPlotSpec<'a> {
    title: &'a str,
    x_range: (f32, f32),
    y_range: (f32, f32),
    show_x_ticks: bool,
}

fn mini_plot(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rect: UiRect,
    spec: MiniPlotSpec<'_>,
) -> PlotArea {
    let w = (rect.max.x - rect.min.x).abs().max(0.05);
    let h = (rect.max.y - rect.min.y).abs().max(0.05);
    draw_viz_rect(scene, rect, VIZ_PLOT_BG);
    draw_viz_rect_stroke(scene, rect, VIZ_BORDER, 0.01);
    let font_size = (h * 0.12).clamp(0.08, 0.24);
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(rect.min.x + w * 0.02, rect.max.y - font_size * 1.2),
        spec.title,
        TextStyle {
            font_size,
            line_height: font_size * 1.1,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        VIZ_TEXT,
        w * 0.96,
    );
    let area = PlotArea {
        rect: UiRect::new(
            VectorPoint::new(rect.min.x + w * 0.08, rect.min.y + h * 0.14),
            VectorPoint::new(rect.max.x - w * 0.03, rect.max.y - h * 0.22),
        ),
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
    draw_viz_line(
        scene,
        area.rect.min.x,
        area.rect.min.y,
        area.rect.max.x,
        area.rect.min.y,
        VIZ_BORDER,
        0.01,
    );
    if spec.show_x_ticks {
        let tick_style = TextStyle {
            font_size: font_size * 0.78,
            line_height: font_size,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        };
        for (value, anchor) in [(area.x_min, area.rect.min.x), (area.x_max, area.rect.max.x)] {
            let label = format!("{value:.2}");
            let label_width = font.layout(&label, tick_style).width;
            let origin_x = (anchor - label_width * 0.5).clamp(
                rect.min.x + w * 0.02,
                (rect.max.x - label_width - w * 0.02).max(rect.min.x + w * 0.02),
            );
            TextRun {
                origin: VectorPoint::new(origin_x, rect.min.y + font_size * 0.05),
                color: VIZ_MUTED_TEXT,
                style: tick_style,
            }
            .draw(font, scene, &label);
        }
    }
    area
}

/// Panel 8: bus levels, sends/returns, delay/reverb/distortion models, and dry/wet overlay.
pub fn draw_effects_mixer_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    input: &EffectsMixerInput<'_>,
    options: &EffectsMixerPanelOptions,
) -> EffectsMixerSummary {
    let default_effects = EffectsSnapshot {
        music_sends: EffectSends::default(),
        sfx_sends: EffectSends::default(),
        delay: DelayParameters::default(),
        reverb: ReverbParameters::default(),
        distortion: DistortionParameters::default(),
        music_bypass: [false; 3],
        sfx_bypass: [false; 3],
    };
    let snapshot = input.snapshot.unwrap_or(&default_effects);
    let any_bypassed =
        snapshot.music_bypass.iter().any(|b| *b) || snapshot.sfx_bypass.iter().any(|b| *b);
    let muted = input.music_muted || input.sfx_muted;

    // Outer frame and header (inner mini plots draw their own titles).
    let w = (frame_rect.max.x - frame_rect.min.x).abs();
    let h = (frame_rect.max.y - frame_rect.min.y).abs();
    draw_viz_rect(scene, frame_rect, VIZ_PANEL_BG);
    draw_viz_rect_stroke(scene, frame_rect, VIZ_BORDER, 0.015);
    let header_style = TextStyle {
        font_size: (h * 0.075).clamp(0.1, 0.26),
        line_height: h * 0.09,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            frame_rect.min.x + w * 0.02,
            frame_rect.max.y - header_style.font_size * 1.3,
        ),
        "Effects & mixer: sends/returns, responses, dry vs wet",
        header_style,
        VIZ_TEXT,
        w * 0.58,
    );

    let mut badges = Vec::new();
    if snapshot.music_bypass[0] {
        badges.push("Music D bypass");
    }
    if snapshot.music_bypass[1] {
        badges.push("Music R bypass");
    }
    if snapshot.music_bypass[2] {
        badges.push("Music V bypass");
    }
    if input.music_muted || input.sfx_muted {
        badges.push("MUTE");
    }
    if !badges.is_empty() {
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(
                frame_rect.min.x + w * 0.62,
                frame_rect.max.y - header_style.font_size * 1.3,
            ),
            &badges.join(" "),
            header_style,
            if muted { VIZ_RED } else { VIZ_AMBER },
            w * 0.36,
        );
    }

    let content = UiRect::new(
        VectorPoint::new(frame_rect.min.x + w * 0.018, frame_rect.min.y + h * 0.03),
        VectorPoint::new(frame_rect.max.x - w * 0.018, frame_rect.max.y - h * 0.12),
    );
    let cw = (content.max.x - content.min.x) / 3.0;
    let ch = (content.max.y - content.min.y) / 2.0;
    let top_y0 = content.min.y + ch + h * 0.012;
    let top_y1 = content.max.y;
    let bot_y0 = content.min.y;
    let bot_y1 = content.min.y + ch - h * 0.012;

    // Top-left: bus levels and effect return bars with send markers.
    let levels_area = mini_plot(
        font,
        scene,
        UiRect::new(
            VectorPoint::new(content.min.x, top_y0),
            VectorPoint::new(content.min.x + cw - w * 0.01, top_y1),
        ),
        MiniPlotSpec {
            title: "Bus & returns (notch = send)",
            x_range: (0.0, 5.0),
            y_range: (0.0, 1.05),
            show_x_ticks: false,
        },
    );
    let sends = snapshot.music_sends;
    let bars = [
        (input.music_bus.rms, input.music_bus.peak, false),
        (input.sfx_bus.rms, input.sfx_bus.peak, false),
        (input.returns.delay, sends.delay, snapshot.music_bypass[0]),
        (input.returns.reverb, sends.reverb, snapshot.music_bypass[1]),
        (
            input.returns.distortion,
            sends.distortion,
            snapshot.music_bypass[2],
        ),
    ];
    let bar_labels = ["M", "S", "Dly", "Rvb", "Dst"];
    for (index, (level, send, bypassed)) in bars.into_iter().enumerate() {
        let x0 = index as f32 + 0.18;
        let x1 = index as f32 + 0.82;
        let p0 = levels_area.map_point(x0, 0.0);
        let p1 = levels_area.map_point(x1, level.clamp(0.0, 1.05));
        let color = if bypassed {
            crate::graphics::Color::rgba(0.3, 0.34, 0.4, 1.0)
        } else if index >= 2 {
            VIZ_CYAN
        } else {
            VIZ_GREEN
        };
        draw_viz_rect(
            scene,
            UiRect::new(p0, VectorPoint::new(p1.x, p1.y.max(p0.y + 0.008))),
            color,
        );
        if index >= 2 {
            // Send amount notch across return bar.
            let mark_y = levels_area.map_point(0.0, send.clamp(0.0, 1.05)).y;
            let xa = levels_area.map_point(x0 - 0.05, 0.0).x;
            let xb = levels_area.map_point(x1 + 0.05, 0.0).x;
            draw_viz_line(scene, xa, mark_y, xb, mark_y, VIZ_AMBER, 0.018);
        }
        let label_p = levels_area.map_point(index as f32 + 0.5, 0.0);
        let label_style = TextStyle {
            font_size: header_style.font_size * 0.8,
            line_height: 0.1,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        };
        let label_width = font.layout(bar_labels[index], label_style).width;
        let origin_x = (label_p.x - label_width * 0.5).clamp(
            levels_area.rect.min.x,
            (levels_area.rect.max.x - label_width).max(levels_area.rect.min.x),
        );
        TextRun {
            origin: VectorPoint::new(origin_x, levels_area.rect.min.y - 0.24),
            color: VIZ_MUTED_TEXT,
            style: label_style,
        }
        .draw(font, scene, bar_labels[index]);
    }

    // Top-middle: delay echo grid (stems + decay curve).
    let delay = snapshot.delay;
    let horizon = (delay.time_seconds.max(0.01) * 4.5).max(0.05);
    let delay_area = mini_plot(
        font,
        scene,
        UiRect::new(
            VectorPoint::new(content.min.x + cw, top_y0),
            VectorPoint::new(content.min.x + cw * 2.0 - w * 0.01, top_y1),
        ),
        MiniPlotSpec {
            title: "Delay echoes (T, feedback)",
            x_range: (0.0, horizon),
            y_range: (0.0, 1.05),
            show_x_ticks: true,
        },
    );
    let echo_peaks = delay_echo_peaks(delay, 12);
    for &(t, gain) in &echo_peaks {
        if t > horizon {
            break;
        }
        let p0 = delay_area.map_point(t, 0.0);
        let p1 = delay_area.map_point(t, gain);
        draw_viz_line(scene, p0.x, p0.y, p1.x, p1.y, VIZ_AMBER, 0.03);
    }
    let delay_curve: Vec<(f32, f32)> = (0..options.curve_points)
        .map(|i| {
            let t = horizon * i as f32 / (options.curve_points - 1).max(1) as f32;
            let base = (delay.feedback.clamp(0.0, 0.999)).powf(t / delay.time_seconds.max(0.01));
            (t, base * delay.mix.clamp(0.0, 1.0).max(0.05))
        })
        .collect();
    delay_area.draw_polyline(scene, &delay_curve, VIZ_CYAN, 0.015, options.curve_points);

    // Top-right: reverb decay in dB with -60 dB line and RT60 label.
    let rt60 = estimate_reverb_rt60(snapshot.reverb);
    let rt60_horizon = rt60 * 1.25;
    let reverb_area = mini_plot(
        font,
        scene,
        UiRect::new(
            VectorPoint::new(content.min.x + cw * 2.0, top_y0),
            VectorPoint::new(content.max.x, top_y1),
        ),
        MiniPlotSpec {
            title: "Reverb tail (dB)",
            x_range: (0.0, rt60_horizon),
            y_range: (-72.0, 0.0),
            show_x_ticks: true,
        },
    );
    let reverb_curve: Vec<(f32, f32)> = (0..options.curve_points)
        .map(|i| {
            let t = rt60_horizon * i as f32 / (options.curve_points - 1).max(1) as f32;
            (t, (-60.0 * t / rt60).max(-72.0))
        })
        .collect();
    reverb_area.draw_polyline(
        scene,
        &reverb_curve,
        VIZ_VIOLET,
        0.018,
        options.curve_points,
    );
    reverb_area.draw_horizontal_marker(scene, -60.0, VIZ_RED, 0.012);
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(reverb_area.rect.min.x + 0.05, reverb_area.rect.max.y - 0.25),
        &format!("RT60 ~ {rt60:.2}s (-60dB red)"),
        TextStyle {
            font_size: header_style.font_size * 0.85,
            line_height: 0.1,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        VIZ_TEXT,
        (reverb_area.rect.max.x - reverb_area.rect.min.x) * 0.96,
    );

    // Bottom-left: distortion transfer curve y = f(x).
    let curve =
        distortion_transfer_curve(snapshot.distortion, sends.distortion, options.curve_points);
    let dist_area = mini_plot(
        font,
        scene,
        UiRect::new(
            VectorPoint::new(content.min.x, bot_y0),
            VectorPoint::new(content.min.x + cw * 1.4 - w * 0.01, bot_y1),
        ),
        MiniPlotSpec {
            title: "Distortion transfer y=f(x)",
            x_range: (-1.0, 1.0),
            y_range: (-1.2, 1.2),
            show_x_ticks: true,
        },
    );
    dist_area.draw_polyline(scene, &curve, VIZ_MAGENTA, 0.02, options.curve_points);

    // Bottom-right: dry vs wet comparison curves on one time axis.
    let wet_area = mini_plot(
        font,
        scene,
        UiRect::new(
            VectorPoint::new(content.min.x + cw * 1.4, bot_y0),
            VectorPoint::new(content.max.x, bot_y1),
        ),
        MiniPlotSpec {
            title: "Dry (amber) vs Wet (cyan)",
            x_range: (0.0, 1.0),
            y_range: (-1.0, 1.0),
            show_x_ticks: true,
        },
    );
    let span = input.dry.len().max(input.wet.len()).max(1) as f32;
    let to_norm = |samples: &[f32]| -> Vec<(f32, f32)> {
        samples
            .iter()
            .enumerate()
            .map(|(i, s)| (i as f32 / span, if s.is_finite() { *s } else { 0.0 }))
            .collect()
    };
    let dry_scaled = to_norm(input.dry);
    let wet_scaled = to_norm(input.wet);
    wet_area.draw_polyline(scene, &dry_scaled, VIZ_AMBER, 0.012, 256);
    wet_area.draw_polyline(scene, &wet_scaled, VIZ_CYAN, 0.012, 256);

    EffectsMixerSummary {
        echo_peaks,
        rt60_seconds: rt60,
        distortion_points: curve.len(),
        any_bypassed,
        muted,
    }
}

/// Borrowed inputs of the output load profile panel.
#[derive(Debug)]
pub struct OutputLoadInput<'a> {
    pub metrics: &'a OutputMetricsSnapshot,
    pub queue_fill_ratio: f32,
    pub render_ratio_history: &'a [(f32, f32)],
    pub queue_history: &'a [(f32, f32)],
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputLoadOptions {
    pub max_points: usize,
}

impl Default for OutputLoadOptions {
    fn default() -> Self {
        Self { max_points: 256 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutputLoadSummary {
    pub render_ratio: f32,
    pub budget_exceeded: bool,
    pub overruns: u64,
    pub underrun_count: u64,
    pub stream_errors: u64,
    pub queue_fill_ratio: f32,
    pub has_errors_or_underruns: bool,
}

impl OutputLoadSummary {
    pub fn overloaded(&self) -> bool {
        self.budget_exceeded || self.has_errors_or_underruns
    }
}

/// Panel 9: callback block render time vs budget, overruns/underruns, and queue fill.
pub fn draw_output_load_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    input: &OutputLoadInput<'_>,
    options: &OutputLoadOptions,
) -> OutputLoadSummary {
    let metrics = input.metrics;
    let render_ratio = if metrics.budget_ns > 0 {
        metrics.render_block_ns as f32 / metrics.budget_ns as f32
    } else {
        0.0
    };
    let max_ratio = input
        .render_ratio_history
        .iter()
        .map(|(_, r)| *r)
        .fold(render_ratio, |acc, r| acc.max(r))
        .max(1.25)
        * 1.15;
    let x_range = match (
        input.render_ratio_history.first(),
        input.render_ratio_history.last(),
    ) {
        (Some(first), Some(last)) if last.0 > first.0 => (first.0, last.0),
        _ => (0.0, 1.0),
    };
    let has_errors_or_underruns = metrics.underrun_count > 0 || metrics.stream_errors > 0;
    let budget_exceeded = render_ratio > 1.0 || metrics.budget_overruns > 0;

    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "Audio output load & queue fill",
            x_range,
            x_unit: "s",
            y_range: (0.0, max_ratio),
            y_unit: "ratio",
            legend: &[
                AudioLegendItem::new("render/budget", VIZ_CYAN),
                AudioLegendItem::new("budget", VIZ_RED),
                AudioLegendItem::new("queue", VIZ_VIOLET),
            ],
        },
    );

    let line_w = (frame_rect.max.y - frame_rect.min.y).abs() * 0.005;
    area.draw_polyline(
        scene,
        input.render_ratio_history,
        VIZ_CYAN,
        line_w,
        options.max_points,
    );
    area.draw_polyline(
        scene,
        input.queue_history,
        VIZ_VIOLET,
        line_w,
        options.max_points,
    );
    area.draw_horizontal_marker(scene, 1.0, VIZ_RED, line_w);

    // Current block bar (relative to budget) and queue fill bar inside right edge.
    let plot_w = (area.rect.max.x - area.rect.min.x).abs();
    let bar_x1 = area.rect.max.x - plot_w * 0.012;
    let bar_w = plot_w * 0.028;
    let plot_h = (area.rect.max.y - area.rect.min.y).abs();
    let render_bar_h = plot_h * (render_ratio / max_ratio).clamp(0.0, 1.0);
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(bar_x1 - bar_w * 2.2, area.rect.min.y),
            VectorPoint::new(bar_x1 - bar_w * 1.2, area.rect.min.y + render_bar_h),
        ),
        if budget_exceeded { VIZ_RED } else { VIZ_CYAN },
    );
    let queue_h = plot_h * input.queue_fill_ratio.clamp(0.0, 1.0);
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(bar_x1 - bar_w, area.rect.min.y),
            VectorPoint::new(bar_x1, area.rect.min.y + queue_h),
        ),
        VIZ_VIOLET,
    );

    let color = if has_errors_or_underruns || budget_exceeded {
        VIZ_RED
    } else {
        VIZ_TEXT
    };
    let status = format!(
        "block {:.2}ms / {:.2}ms ({:.0}%)  over {}  underrun {}  err {}  q {:.0}%",
        metrics.render_block_ns as f32 / 1e6,
        metrics.budget_ns as f32 / 1e6,
        render_ratio * 100.0,
        metrics.budget_overruns,
        metrics.underrun_count,
        metrics.stream_errors,
        input.queue_fill_ratio * 100.0,
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            area.rect.min.x,
            area.rect.max.y - (frame_rect.max.y - frame_rect.min.y).abs() * 0.08,
        ),
        &status,
        TextStyle {
            font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.062,
            line_height: 0.08,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        color,
        plot_w * 0.92,
    );

    OutputLoadSummary {
        render_ratio,
        budget_exceeded,
        overruns: metrics.budget_overruns,
        underrun_count: metrics.underrun_count,
        stream_errors: metrics.stream_errors,
        queue_fill_ratio: input.queue_fill_ratio,
        has_errors_or_underruns,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::{Camera2, Scene};

    #[test]
    fn effect_models_echo_decay_rt60_and_distortion_curve() {
        let delay = DelayParameters {
            time_seconds: 0.25,
            feedback: 0.5,
            mix: 0.8,
        };
        let peaks = delay_echo_peaks(delay, 6);
        assert_eq!(peaks.len(), 6);
        for pair in peaks.windows(2) {
            assert!((pair[1].1 - pair[0].1 * 0.5).abs() < 1e-4);
            assert!((pair[1].0 - pair[0].0 - 0.25).abs() < 1e-5);
        }

        let rt60 = estimate_reverb_rt60(ReverbParameters {
            room_size: 0.8,
            damping: 0.1,
            mix: 0.4,
        });
        assert!(rt60 > 1.0 && rt60 < 4.0);
        let small = estimate_reverb_rt60(ReverbParameters {
            room_size: 0.2,
            damping: 0.8,
            mix: 0.4,
        });
        assert!(small < rt60);

        let dist = DistortionParameters {
            drive: 4.0,
            mix: 1.0,
        };
        let curve = distortion_transfer_curve(dist, 1.0, 101);
        assert_eq!(curve.len(), 101);
        let origin = curve.iter().find(|(x, _)| x.abs() < 1e-6).unwrap();
        assert!(origin.1.abs() < 1e-5);
        for pair in curve.windows(2) {
            if pair[0].0 >= 0.0 {
                assert!(pair[1].1 > pair[0].1, "monotonic positive half: {pair:?}");
            }
        }

        let font = VectorFont::neurocast().unwrap();
        let mut scene = Scene::new(
            crate::graphics::Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: crate::graphics::vector::VectorPoint::default(),
                viewport: crate::graphics::vector::VectorPoint::new(1200.0, 800.0),
                world_height: 10.0,
            },
        );
        let rect = UiRect::new(
            crate::graphics::vector::VectorPoint::new(-5.5, -4.5),
            crate::graphics::vector::VectorPoint::new(5.5, 4.5),
        );
        let summary = draw_effects_mixer_panel(
            &font,
            &mut scene,
            rect,
            &EffectsMixerInput::default(),
            &EffectsMixerPanelOptions::default(),
        );
        assert_eq!(summary.distortion_points, 96);
        assert!(summary.echo_peaks.len() >= 4);
        assert!(scene.tessellate().is_ok());
    }
}
