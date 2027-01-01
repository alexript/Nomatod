//! Instrument-state panels: polyphony/voices, sequencer note timeline, and SFX events.

use std::collections::BTreeMap;

use super::draw_fitted_text;
use super::{
    AudioAxesSpec, AudioLegendItem, PlotArea, VIZ_AMBER, VIZ_BORDER, VIZ_CYAN, VIZ_GREEN,
    VIZ_MAGENTA, VIZ_MUTED_TEXT, VIZ_RED, VIZ_TEXT, VIZ_VIOLET, draw_audio_frame, draw_viz_line,
    draw_viz_rect, draw_viz_rect_stroke,
};
use crate::audio::VoiceKind;
use crate::audio::analysis::TimelineLanes;
use crate::audio::telemetry::{
    NoteEventKind, SequencerNoteEvent, SequencerSnapshot, SfxEngineSnapshot, VoiceSnapshot,
};
use crate::graphics::Color;
use crate::graphics::text::{TextRun, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Scene, VectorPoint};

/// Bounded point of active-voice and stealing history on the caller thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceHistorySample {
    pub time_seconds: f32,
    pub active: u32,
    pub limit: u32,
    pub steals: u64,
}

/// Fixed-capacity history buffer for active voice curves (no growth beyond `capacity`).
#[derive(Debug, Clone)]
pub struct VoiceHistory {
    capacity: usize,
    samples: Vec<VoiceHistorySample>,
}

impl VoiceHistory {
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.clamp(8, 16_384);
        Self {
            capacity,
            samples: Vec::with_capacity(capacity),
        }
    }

    pub fn record(&mut self, time_seconds: f32, snapshot: &VoiceSnapshot) {
        if !time_seconds.is_finite() {
            return;
        }
        if self.samples.len() >= self.capacity {
            let excess = self.samples.len() + 1 - self.capacity;
            self.samples.drain(..excess);
        }
        self.samples.push(VoiceHistorySample {
            time_seconds,
            active: snapshot.active_voices,
            limit: snapshot.polyphony_limit,
            steals: snapshot.voice_stealing_count,
        });
    }

    pub fn samples(&self) -> &[VoiceHistorySample] {
        &self.samples
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoicePanelOptions {
    pub max_curve_points: usize,
}

impl Default for VoicePanelOptions {
    fn default() -> Self {
        Self {
            max_curve_points: 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoicePanelSummary {
    pub active_music: u32,
    pub limit_music: u32,
    pub active_sfx: u32,
    pub limit_sfx: u32,
    pub utilization_ratio: f32,
    pub total_steals: u64,
    pub steal_events_shown: usize,
    pub slot_cells_drawn: usize,
}

/// Panel 5: slot occupancy by voice kind/state, polyphony limit utilization, and steal markers.
pub fn draw_voice_polyphony_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    music: Option<&VoiceSnapshot>,
    sfx: Option<&VoiceSnapshot>,
    history: &[VoiceHistorySample],
    options: &VoicePanelOptions,
) -> VoicePanelSummary {
    let active_music = music.map(|v| v.active_voices).unwrap_or(0);
    let limit_music = music.map(|v| v.polyphony_limit).unwrap_or(0);
    let active_sfx = sfx.map(|v| v.active_voices).unwrap_or(0);
    let limit_sfx = sfx.map(|v| v.polyphony_limit).unwrap_or(0);
    let total_steals = music.map(|v| v.voice_stealing_count).unwrap_or(0)
        + sfx.map(|v| v.voice_stealing_count).unwrap_or(0);
    let max_limit = history
        .iter()
        .map(|s| s.limit)
        .max()
        .unwrap_or(limit_music)
        .max(limit_music)
        .max(8);
    let x_range = match (history.first(), history.last()) {
        (Some(first), Some(last)) if last.time_seconds > first.time_seconds => {
            (first.time_seconds, last.time_seconds)
        }
        _ => (0.0, 1.0),
    };
    let utilization_ratio = if limit_music == 0 {
        0.0
    } else {
        active_music as f32 / limit_music as f32
    };

    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "Voices & polyphony (slots, limit, steals)",
            x_range,
            x_unit: "s",
            y_range: (0.0, max_limit as f32 * 1.15),
            y_unit: "voices",
            legend: &[
                AudioLegendItem::new("active", VIZ_CYAN),
                AudioLegendItem::new("limit", VIZ_RED),
                AudioLegendItem::new("release", VIZ_AMBER),
                AudioLegendItem::new("steal", VIZ_RED),
            ],
        },
    );

    let plot_h = (area.rect.max.y - area.rect.min.y).max(0.1);
    let curve_area = PlotArea {
        rect: UiRect::new(
            area.rect.min,
            VectorPoint::new(area.rect.max.x, area.rect.min.y + plot_h * 0.66),
        ),
        ..area
    };

    let limit_points: Vec<(f32, f32)> = history
        .iter()
        .map(|s| (s.time_seconds, s.limit as f32))
        .collect();
    let active_points: Vec<(f32, f32)> = history
        .iter()
        .map(|s| (s.time_seconds, s.active as f32))
        .collect();
    let line_w = (frame_rect.max.y - frame_rect.min.y).abs() * 0.005;
    curve_area.draw_polyline(
        scene,
        &active_points,
        VIZ_CYAN,
        line_w,
        options.max_curve_points,
    );
    curve_area.draw_polyline(
        scene,
        &limit_points,
        VIZ_RED,
        line_w,
        options.max_curve_points,
    );

    let mut steal_events_shown = 0_usize;
    for pair in history.windows(2) {
        if pair[1].steals > pair[0].steals && steal_events_shown < 32 {
            curve_area.draw_vertical_marker(scene, pair[1].time_seconds, VIZ_RED, line_w * 1.2);
            steal_events_shown += 1;
        }
    }

    // Slot strips in lower third of plot area: music row and optional SFX row.
    let mut slot_cells_drawn = 0_usize;
    let label_style = TextStyle {
        font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.055,
        line_height: 0.08,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    let band_bottom = area.rect.min.y + plot_h * 0.05;
    let band_height = plot_h * 0.24;
    for (row, snapshot) in [(0_usize, music), (1_usize, sfx)].into_iter() {
        let Some(snapshot) = snapshot else {
            continue;
        };
        if snapshot.slot_count == 0 {
            continue;
        }
        let base_y = band_bottom + row as f32 * (band_height + plot_h * 0.035);
        let tag = if snapshot.kind == VoiceKind::Sfx {
            "S"
        } else {
            "M"
        };
        TextRun {
            origin: VectorPoint::new(area.rect.min.x + 0.02, base_y),
            color: VIZ_TEXT,
            style: label_style,
        }
        .draw(font, scene, tag);
        let count = usize::from(snapshot.slot_count).min(32);
        let slots_left = area.rect.min.x + plot_w(&area) * 0.05;
        let slots_w = plot_w(&area) * 0.94;
        let gap = (slots_w / count as f32) * 0.12;
        let cell_w = ((slots_w - gap * (count - 1) as f32) / count as f32).max(0.005);
        for (slot_index, &slot) in snapshot.slots.iter().take(count).enumerate() {
            let x0 = slots_left + slot_index as f32 * (cell_w + gap);
            let full_rect = UiRect::new(
                VectorPoint::new(x0, base_y),
                VectorPoint::new(x0 + cell_w, base_y + band_height),
            );
            draw_viz_rect(
                scene,
                full_rect,
                crate::graphics::Color::rgba(0.08, 0.1, 0.15, 1.0),
            );
            if slot.active {
                let priority_scale = 0.45 + 0.55 * (f32::from(slot.priority) / 255.0);
                let fill_top = base_y + band_height * priority_scale;
                let color = if slot.releasing {
                    VIZ_AMBER
                } else if slot.kind == VoiceKind::Sfx {
                    VIZ_VIOLET
                } else {
                    VIZ_CYAN
                };
                draw_viz_rect(
                    scene,
                    UiRect::new(
                        VectorPoint::new(x0, base_y),
                        VectorPoint::new(x0 + cell_w, fill_top),
                    ),
                    color,
                );
            }
            draw_viz_rect_stroke(scene, full_rect, VIZ_BORDER, 0.008);
            slot_cells_drawn += 1;
        }
    }

    let status = format!(
        "M {active_music}/{limit_music}  S {active_sfx}/{limit_sfx}  steals {total_steals}  util {:.0}%",
        utilization_ratio * 100.0
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            area.rect.min.x,
            area.rect.max.y - (frame_rect.max.y - frame_rect.min.y).abs() * 0.075,
        ),
        &status,
        TextStyle {
            font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.062,
            line_height: 0.08,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        if utilization_ratio > 0.98 {
            VIZ_AMBER
        } else {
            VIZ_TEXT
        },
        plot_w(&area),
    );

    VoicePanelSummary {
        active_music,
        limit_music,
        active_sfx,
        limit_sfx,
        utilization_ratio,
        total_steals,
        steal_events_shown,
        slot_cells_drawn,
    }
}

fn plot_w(area: &PlotArea) -> f32 {
    (area.rect.max.x - area.rect.min.x).abs()
}

/// Closed or open note interval on a lane with a source/track tag (`track_tag` separates musical tracks).
#[derive(Debug, Clone, PartialEq)]
pub struct NoteSpan {
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub lane: usize,
    pub closed: bool,
    pub label: String,
    pub frequency_hz: f32,
    pub track_tag: u32,
}

impl NoteSpan {
    pub fn duration(&self) -> f32 {
        (self.end_seconds - self.start_seconds).max(0.0)
    }
}

/// Pairs note-on/note-off events per `(channel, frequency)`; unclosed NoteOn stays `closed = false`.
pub fn note_spans_from_events(
    events: &[SequencerNoteEvent],
    window_end_seconds: f32,
    sample_rate: u32,
) -> Vec<NoteSpan> {
    let rate = sample_rate.max(1) as f32;
    let mut open: BTreeMap<(u8, u32), usize> = BTreeMap::new();
    let mut spans: Vec<NoteSpan> = Vec::new();
    for event in events {
        let time = event.sample_time as f32 / rate;
        let key = (event.channel, event.frequency.to_bits());
        match event.kind {
            NoteEventKind::NoteOn => {
                let index = spans.len();
                spans.push(NoteSpan {
                    start_seconds: time,
                    end_seconds: time.max(window_end_seconds),
                    lane: usize::from(event.channel),
                    closed: false,
                    label: format!("{:.1} Hz", event.frequency),
                    frequency_hz: event.frequency,
                    track_tag: 0,
                });
                open.insert(key, index);
            }
            NoteEventKind::NoteOff => {
                if let Some(index) = open.remove(&key) {
                    spans[index].end_seconds = time.max(spans[index].start_seconds);
                    spans[index].closed = true;
                }
            }
        }
    }
    for index in open.into_values() {
        let start = spans[index].start_seconds;
        spans[index].end_seconds = window_end_seconds.max(start + 0.01).max(start);
    }
    spans
}

/// Converts closed intervals of an existing `TimelineLanes` model into `NoteSpan` values.
pub fn note_spans_from_timeline(timeline: &TimelineLanes) -> Vec<NoteSpan> {
    timeline
        .events
        .iter()
        .map(|event| NoteSpan {
            start_seconds: event.start_seconds,
            end_seconds: event.end_seconds.max(event.start_seconds),
            lane: event.lane,
            closed: !event.label.contains("(open)"),
            label: event.label.clone(),
            frequency_hz: event.value,
            track_tag: 0,
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoteTimelineAnomalies {
    pub overlap_count: usize,
    pub stuck_count: usize,
    pub missing_off_count: usize,
}

/// Detects cross-track/same-lane overlaps, stuck unclosed notes, and missing note-offs.
pub fn inspect_note_anomalies(
    spans: &[NoteSpan],
    window_start_seconds: f32,
    window_end_seconds: f32,
    stuck_note_seconds: f32,
) -> NoteTimelineAnomalies {
    let mut result = NoteTimelineAnomalies::default();
    let mut relevant: Vec<usize> = spans
        .iter()
        .enumerate()
        .filter(|(_, span)| {
            span.end_seconds > window_start_seconds
                && span.start_seconds < window_end_seconds
                && span.end_seconds > span.start_seconds
        })
        .map(|(index, _)| index)
        .collect();
    relevant.sort_by(|a, b| spans[*a].start_seconds.total_cmp(&spans[*b].start_seconds));

    let stuck_limit = stuck_note_seconds.max(0.05);
    for &index in &relevant {
        let span = &spans[index];
        if !span.closed {
            result.missing_off_count += 1;
            if span.end_seconds - span.start_seconds >= stuck_limit {
                result.stuck_count += 1;
            }
        }
    }

    for (position, &a_index) in relevant.iter().enumerate() {
        let a = &spans[a_index];
        for &b_index in &relevant[position + 1..] {
            let b = &spans[b_index];
            if b.start_seconds >= a.end_seconds {
                break;
            }
            if a.end_seconds > b.start_seconds
                && b.end_seconds > a.start_seconds
                && (a.track_tag != b.track_tag || a.lane == b.lane)
            {
                result.overlap_count += 1;
            }
        }
    }
    result
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteTimelineOptions {
    pub time_range: (f32, f32),
    pub stuck_note_seconds: f32,
    pub max_drawn_spans: usize,
    pub max_lanes_drawn: usize,
}

impl Default for NoteTimelineOptions {
    fn default() -> Self {
        Self {
            time_range: (0.0, 2.0),
            stuck_note_seconds: 2.5,
            max_drawn_spans: 512,
            max_lanes_drawn: 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteTimelinePanelSummary {
    pub anomalies: NoteTimelineAnomalies,
    pub spans_drawn: usize,
    pub current_cue: Option<u32>,
    pub pending_cue: Option<u32>,
}

const NOTE_LANE_PALETTE: [Color; 6] = [
    VIZ_CYAN,
    VIZ_GREEN,
    VIZ_VIOLET,
    VIZ_AMBER,
    VIZ_MAGENTA,
    VIZ_TEXT,
];

/// Panel 6: lane piano-roll/timeline with cue/loop/section state and overlap/stuck highlighting.
pub fn draw_note_timeline_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    timeline: &TimelineLanes,
    spans: Option<&[NoteSpan]>,
    snapshot: Option<&SequencerSnapshot>,
    options: &NoteTimelineOptions,
) -> NoteTimelinePanelSummary {
    let owned_spans;
    let span_slice: &[NoteSpan] = match spans {
        Some(slice) => slice,
        None => {
            owned_spans = note_spans_from_timeline(timeline);
            &owned_spans
        }
    };
    let anomalies = inspect_note_anomalies(
        span_slice,
        options.time_range.0,
        options.time_range.1,
        options.stuck_note_seconds,
    );
    let x_range = (
        options.time_range.0.min(options.time_range.1),
        options
            .time_range
            .0
            .max(options.time_range.1)
            .max(options.time_range.0 + 1e-3),
    );
    let max_lane = span_slice
        .iter()
        .map(|span| span.lane)
        .max()
        .unwrap_or(0)
        .max(timeline.lanes.len().saturating_sub(1));
    let y_max = (max_lane + 1).min(options.max_lanes_drawn.max(1)) as f32;

    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "Sequencer note map & lane timeline",
            x_range,
            x_unit: "s",
            y_range: (0.0, y_max),
            y_unit: "lanes",
            legend: &[
                AudioLegendItem::new("note", VIZ_CYAN),
                AudioLegendItem::new("overlap", VIZ_RED),
                AudioLegendItem::new("open/stuck", VIZ_MAGENTA),
                AudioLegendItem::new("cue switch", VIZ_AMBER),
            ],
        },
    );

    // Top info strip inside plot area (free of span bars which occupy lower 80%).
    let span_area = PlotArea {
        rect: UiRect::new(
            VectorPoint::new(area.rect.min.x, area.rect.min.y),
            VectorPoint::new(
                area.rect.max.x,
                area.rect.min.y + (area.rect.max.y - area.rect.min.y) * 0.82,
            ),
        ),
        x_min: x_range.0,
        x_max: x_range.1,
        y_min: 0.0,
        y_max,
    };
    let lane_count = span_slice
        .iter()
        .map(|s| s.lane + 1)
        .max()
        .unwrap_or(1)
        .min(options.max_lanes_drawn.max(1));

    for lane in 0..lane_count {
        if lane % 2 == 0 {
            let y1 = span_area.y_max - lane as f32;
            let y0 = y1 - 1.0;
            let p_top = span_area.map_point(span_area.x_min, y1);
            let p_bottom = span_area.map_point(span_area.x_min, y0);
            draw_viz_rect(
                scene,
                UiRect::new(p_bottom, VectorPoint::new(span_area.rect.max.x, p_top.y)),
                Color::rgba(0.06, 0.08, 0.12, 0.9),
            );
        }
        let label = timeline
            .lanes
            .get(lane)
            .map(|l| l.label.as_str())
            .unwrap_or("lane");
        let short: String = label.chars().take(8).collect();
        let p = span_area.map_point(x_range.0, y_center(y_max, lane));
        TextRun {
            origin: VectorPoint::new(p.x + 0.02, p.y + 0.02),
            color: VIZ_MUTED_TEXT,
            style: TextStyle {
                font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.05,
                line_height: 0.08,
                max_width: None,
                align: crate::graphics::text::TextAlign::Left,
            },
        }
        .draw(font, scene, &short);
    }

    // Draw overlapping lanes from back to front: normal spans first, anomalies on top.
    let mut visible: Vec<&NoteSpan> = span_slice
        .iter()
        .filter(|span| {
            span.end_seconds > x_range.0
                && span.start_seconds < x_range.1
                && span.lane < options.max_lanes_drawn.max(1)
        })
        .take(options.max_drawn_spans)
        .collect();
    visible.sort_by_key(|span| {
        let flagged = !span.closed
            || span.duration() >= options.stuck_note_seconds
            || is_overlapping_span(span, span_slice);
        if flagged { 1_u8 } else { 0_u8 }
    });

    let mut spans_drawn = 0_usize;
    for span in &visible {
        let lane_row = lane_count.saturating_sub(1).saturating_sub(span.lane);
        let y1 = span_area.y_max - lane_row as f32;
        let y0 = y1 - 1.0;
        let bar_top_y = y1 - 0.2;
        let bar_bottom_y = y0 + 0.2;
        let x0 = span.start_seconds.clamp(x_range.0, x_range.1);
        let x1 = span.end_seconds.clamp(x_range.0, x_range.1).max(x0);
        let p0 = span_area.map_point(x0, bar_bottom_y);
        let p1 = span_area.map_point(x1, bar_top_y);
        let rect = UiRect::new(
            p0,
            VectorPoint::new(p1.x.max(p0.x + 0.012), p1.y.max(p0.y + 0.01)),
        );
        let base_color = NOTE_LANE_PALETTE[span.track_tag as usize % NOTE_LANE_PALETTE.len()];
        draw_viz_rect(scene, rect, base_color);

        let overlap = is_overlapping_span(span, span_slice);
        let stuck = !span.closed && span.duration() >= options.stuck_note_seconds;
        let border_color = if overlap {
            Some(VIZ_RED)
        } else if !span.closed || stuck {
            Some(VIZ_MAGENTA)
        } else {
            None
        };
        if let Some(color) = border_color {
            draw_viz_rect_stroke(
                scene,
                rect,
                color,
                (frame_rect.max.y - frame_rect.min.y).abs() * 0.009,
            );
        }
        spans_drawn += 1;
    }

    let status_style = TextStyle {
        font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.06,
        line_height: 0.08,
        max_width: None,
        align: crate::graphics::text::TextAlign::Left,
    };
    let status_text = if let Some(snapshot) = snapshot {
        let current_cue = snapshot
            .current_cue
            .map(|id| id.to_string())
            .unwrap_or_else(|| "-".to_owned());
        let pending_cue = snapshot
            .pending_cue
            .map(|id| id.to_string())
            .unwrap_or_else(|| "-".to_owned());
        if snapshot.pending_cue.is_some() || snapshot.pending_switch {
            let marker = span_area.map_unit(0.97, 0.0);
            draw_viz_line(
                scene,
                marker.x,
                span_area.rect.min.y,
                marker.x,
                span_area.rect.max.y,
                VIZ_AMBER,
                (frame_rect.max.y - frame_rect.min.y).abs() * 0.011,
            );
        }
        format!(
            "cue {current_cue} -> {pending_cue}  sec {}  loop {}  tracks {}  {}",
            snapshot.section_index,
            snapshot.loop_count,
            snapshot.active_tracks,
            if snapshot.playing { "PLAY" } else { "STOP" }
        )
    } else {
        format!(
            "overlaps {} stuck {} open {}  {} events",
            anomalies.overlap_count,
            anomalies.stuck_count,
            anomalies.missing_off_count,
            span_slice.len()
        )
    };
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            area.rect.min.x + 0.03,
            span_area.rect.max.y + (area.rect.max.y - span_area.rect.max.y) * 0.25,
        ),
        &status_text,
        status_style,
        if snapshot.is_some_and(|s| s.pending_cue.is_some() || s.pending_switch) {
            VIZ_AMBER
        } else {
            VIZ_TEXT
        },
        plot_w(&span_area),
    );

    NoteTimelinePanelSummary {
        anomalies,
        spans_drawn,
        current_cue: snapshot.and_then(|s| s.current_cue),
        pending_cue: snapshot.and_then(|s| s.pending_cue),
    }
}

fn y_center(y_max: f32, lane_from_bottom: usize) -> f32 {
    // Lane 0 drawn at top of the span area (conventional piano-roll track order).
    y_max - lane_from_bottom as f32 - 0.5
}

fn is_overlapping_span(target: &NoteSpan, spans: &[NoteSpan]) -> bool {
    spans.iter().any(|other| {
        !std::ptr::eq(target, other)
            && other.end_seconds > target.start_seconds
            && target.end_seconds > other.start_seconds
            && (other.track_tag != target.track_tag || other.lane == target.lane)
    })
}

/// Outcome of one SFX request in the diagnostic event stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxEventOutcome {
    Played,
    CooldownSuppressed,
    RateLimited,
    Dropped,
}

/// Neutral SFX event record (no game-specific types required).
#[derive(Debug, Clone, PartialEq)]
pub struct SfxEventRecord {
    pub time_seconds: f32,
    pub category: u16,
    pub label: String,
    pub outcome: SfxEventOutcome,
    pub active_instances: u32,
}

impl SfxEventRecord {
    pub fn outcome_color(&self) -> Color {
        match self.outcome {
            SfxEventOutcome::Played => VIZ_CYAN,
            SfxEventOutcome::CooldownSuppressed => VIZ_AMBER,
            SfxEventOutcome::RateLimited => VIZ_MAGENTA,
            SfxEventOutcome::Dropped => VIZ_RED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SfxPanelOptions {
    pub time_range: (f32, f32),
    pub category_rows: usize,
    pub max_drawn_events: usize,
}

impl Default for SfxPanelOptions {
    fn default() -> Self {
        Self {
            time_range: (0.0, 2.0),
            category_rows: 8,
            max_drawn_events: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SfxPanelSummary {
    pub played_drawn: usize,
    pub cooldown_drawn: usize,
    pub rate_limited_drawn: usize,
    pub dropped_drawn: usize,
    pub parallel_now: u32,
    pub max_instances: u32,
    pub suppressed_total: u64,
    pub rate_limited_total: u64,
}

/// Panel 7: SFX triggers per category with outcomes and engine snapshot counters/parallelism.
pub fn draw_sfx_events_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    snapshot: Option<&SfxEngineSnapshot>,
    events: &[SfxEventRecord],
    options: &SfxPanelOptions,
) -> SfxPanelSummary {
    let x_range = (
        options.time_range.0.min(options.time_range.1),
        options
            .time_range
            .0
            .max(options.time_range.1)
            .max(options.time_range.0 + 1e-3),
    );
    let rows = options.category_rows.clamp(1, 24) as f32;
    let area = draw_audio_frame(
        font,
        scene,
        frame_rect,
        AudioAxesSpec {
            title: "SFX events, cooldown/rate-limit & parallelism",
            x_range,
            x_unit: "s",
            y_range: (0.0, rows + 1.2),
            y_unit: "cat",
            legend: &[
                AudioLegendItem::new("played", VIZ_CYAN),
                AudioLegendItem::new("cooldown", VIZ_AMBER),
                AudioLegendItem::new("rate", VIZ_MAGENTA),
                AudioLegendItem::new("drop", VIZ_RED),
            ],
        },
    );

    let lane_area = PlotArea {
        rect: UiRect::new(
            area.rect.min,
            VectorPoint::new(
                area.rect.max.x,
                area.rect.min.y + (area.rect.max.y - area.rect.min.y) * 0.8,
            ),
        ),
        x_min: x_range.0,
        x_max: x_range.1,
        y_min: 0.0,
        y_max: rows,
    };

    let default_snapshot = SfxEngineSnapshot::default();
    let snapshot = snapshot.unwrap_or(&default_snapshot);
    let max_instances = snapshot.max_instances.max(1);
    let parallel_ratio = (snapshot.active_instances as f32 / max_instances as f32).clamp(0.0, 1.2);

    // Parallelism bar and counters in top strip.
    let top_bar_bottom = area.rect.min.y + (area.rect.max.y - area.rect.min.y) * 0.83;
    let top_bar_h = (area.rect.max.y - area.rect.min.y) * 0.06;
    draw_viz_rect_stroke(
        scene,
        UiRect::new(
            VectorPoint::new(area.rect.min.x, top_bar_bottom),
            VectorPoint::new(area.rect.max.x, top_bar_bottom + top_bar_h),
        ),
        VIZ_BORDER,
        0.01,
    );
    draw_viz_rect(
        scene,
        UiRect::new(
            VectorPoint::new(area.rect.min.x, top_bar_bottom),
            VectorPoint::new(
                area.rect.min.x + plot_w(&area) * parallel_ratio.min(1.0),
                top_bar_bottom + top_bar_h,
            ),
        ),
        if parallel_ratio >= 0.99 {
            VIZ_AMBER
        } else {
            VIZ_GREEN
        },
    );
    let status = format!(
        "par {}/{} cd {} rate {} sup {} drop {} vol {:.2}",
        snapshot.active_instances,
        snapshot.max_instances,
        snapshot.cooldown_active,
        snapshot.rate_limited_events,
        snapshot.suppressed_events,
        snapshot.dropped_events,
        snapshot.volume
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(
            area.rect.min.x,
            top_bar_bottom + top_bar_h + (frame_rect.max.y - frame_rect.min.y).abs() * 0.015,
        ),
        &status,
        TextStyle {
            font_size: (frame_rect.max.y - frame_rect.min.y).abs() * 0.055,
            line_height: 0.08,
            max_width: None,
            align: crate::graphics::text::TextAlign::Left,
        },
        VIZ_TEXT,
        plot_w(&area),
    );

    let mut summary = SfxPanelSummary {
        played_drawn: 0,
        cooldown_drawn: 0,
        rate_limited_drawn: 0,
        dropped_drawn: 0,
        parallel_now: snapshot.active_instances,
        max_instances: snapshot.max_instances,
        suppressed_total: snapshot.suppressed_events,
        rate_limited_total: snapshot.rate_limited_events,
    };

    let visible: Vec<&SfxEventRecord> = events
        .iter()
        .filter(|event| event.time_seconds >= x_range.0 && event.time_seconds <= x_range.1)
        .skip(events.len().saturating_sub(options.max_drawn_events.max(1)))
        .collect();

    for event in visible {
        if !event.time_seconds.is_finite() {
            continue;
        }
        let category = f32::from(event.category % options.category_rows.clamp(1, 24) as u16);
        let center_y = category + 0.5;
        let top = lane_area.map_point(event.time_seconds, center_y + 0.36);
        let bottom = lane_area.map_point(event.time_seconds, center_y - 0.36);
        let color = event.outcome_color();
        draw_viz_line(
            scene,
            top.x,
            bottom.y,
            top.x,
            top.y,
            color,
            (frame_rect.max.x - frame_rect.min.x).abs() * 0.006 + 0.03,
        );
        match event.outcome {
            SfxEventOutcome::Played => summary.played_drawn += 1,
            SfxEventOutcome::CooldownSuppressed => summary.cooldown_drawn += 1,
            SfxEventOutcome::RateLimited => summary.rate_limited_drawn += 1,
            SfxEventOutcome::Dropped => summary.dropped_drawn += 1,
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{
        EngineTelemetry, FmPatch, FmPreset, FmSynth, FormSection, Note, Score, Sequencer, SongForm,
        Track, note_event_ring, note_events_to_timeline,
    };
    use crate::graphics::vector::Camera2;

    fn make_test_scene() -> Scene {
        Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1400.0, 800.0),
                world_height: 8.0,
            },
        )
    }

    fn assert_valid(scene: &Scene, max_commands: usize) {
        assert!(
            scene.commands.len() < max_commands,
            "commands={}",
            scene.commands.len()
        );
        let mesh = scene.tessellate().expect("tessellates");
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.position.iter().all(|c| c.is_finite()))
        );
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.color.iter().all(|c| c.is_finite()))
        );
    }

    #[test]
    fn voice_panel_shows_stealing_and_slots_from_real_fm_synth() {
        let mut synth = FmSynth::new(8, 48_000);
        synth.set_polyphony_limit(4);
        for note in 0..12 {
            let _ = synth.note_on(FmPatch::bell(), 220.0 * (1.0 + note as f32 * 0.1), 0.8);
        }
        assert!(synth.voice_stealing_count() > 0);
        let music_snapshot = synth.voice_snapshot();
        assert!(music_snapshot.voice_stealing_count > 0);
        assert_eq!(music_snapshot.polyphony_limit, 4);

        let mut history = VoiceHistory::new(64);
        history.record(
            0.0,
            &VoiceSnapshot {
                active_voices: 1,
                voice_stealing_count: 0,
                ..music_snapshot
            },
        );
        history.record(0.05, &music_snapshot);

        let font = VectorFont::neurocast().unwrap();
        let mut scene = make_test_scene();
        let rect = UiRect::new(VectorPoint::new(-6.0, -3.0), VectorPoint::new(6.0, 3.0));
        let summary = draw_voice_polyphony_panel(
            &font,
            &mut scene,
            rect,
            Some(&music_snapshot),
            Some(&music_snapshot),
            history.samples(),
            &VoicePanelOptions::default(),
        );
        assert_eq!(summary.limit_music, 4);
        assert!(summary.utilization_ratio >= 1.0);
        assert_eq!(summary.steal_events_shown, 1);
        assert!(summary.slot_cells_drawn >= 16);
        assert_valid(&scene, 3_000);
    }

    #[test]
    fn note_timeline_from_real_sequencer_and_anomalies() {
        let track = Track::from_notes(
            0,
            FmPreset::Lead,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 8,
                    frequency: 220.0,
                    velocity: 0.7,
                },
                Note {
                    start_tick: 16,
                    duration_ticks: 8,
                    frequency: 330.0,
                    velocity: 0.7,
                },
            ],
        );
        let pattern = Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 32,
            tracks: vec![track],
        };
        let form = SongForm {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            patterns: vec![pattern],
            sections: vec![FormSection::new("main", 0, 2)],
            loop_form: true,
        };
        let mut sequencer = Sequencer::from_form(form, 8, 48_000).unwrap();
        let (producer, mut consumer) = note_event_ring(256);
        sequencer.set_note_event_tap(producer);
        sequencer.set_cue_ids(Some(7), Some(9));
        for _ in 0..40 {
            let mut block = [0.0_f32; 256];
            sequencer.render(&mut block);
        }
        let mut events = Vec::new();
        consumer.drain(&mut events);
        assert!(!events.is_empty());
        let spans = note_spans_from_events(&events, 0.2, 48_000);
        assert!(!spans.is_empty());
        let timeline = note_events_to_timeline(&events, 2, 48_000);
        assert!(!timeline.events.is_empty());
        let seq_snapshot = sequencer.snapshot();
        assert_eq!(seq_snapshot.pending_cue, Some(9));

        let manual_spans = vec![
            NoteSpan {
                start_seconds: 0.05,
                end_seconds: 0.45,
                lane: 0,
                closed: true,
                label: "220Hz".into(),
                frequency_hz: 220.0,
                track_tag: 1,
            },
            NoteSpan {
                start_seconds: 0.10,
                end_seconds: 0.50,
                lane: 1,
                closed: true,
                label: "440Hz".into(),
                frequency_hz: 440.0,
                track_tag: 2,
            },
            NoteSpan {
                start_seconds: 0.0,
                end_seconds: 5.0,
                lane: 2,
                closed: false,
                label: "stuck".into(),
                frequency_hz: 110.0,
                track_tag: 0,
            },
            NoteSpan {
                start_seconds: 1.0,
                end_seconds: 1.4,
                lane: 3,
                closed: false,
                label: "open".into(),
                frequency_hz: 550.0,
                track_tag: 0,
            },
        ];
        let anomalies = inspect_note_anomalies(&manual_spans, 0.0, 5.0, 2.5);
        assert_eq!(anomalies.overlap_count, 3, "{anomalies:?}");
        assert_eq!(anomalies.stuck_count, 1);
        let isolated_pair = [
            NoteSpan {
                start_seconds: 0.05,
                end_seconds: 0.45,
                lane: 0,
                closed: true,
                label: "a".into(),
                frequency_hz: 220.0,
                track_tag: 1,
            },
            NoteSpan {
                start_seconds: 0.10,
                end_seconds: 0.50,
                lane: 1,
                closed: true,
                label: "b".into(),
                frequency_hz: 440.0,
                track_tag: 2,
            },
        ];
        assert_eq!(
            inspect_note_anomalies(&isolated_pair, 0.0, 5.0, 2.5).overlap_count,
            1
        );
        assert_eq!(anomalies.missing_off_count, 2);

        let font = VectorFont::neurocast().unwrap();
        let mut scene = make_test_scene();
        let rect = UiRect::new(VectorPoint::new(-6.0, -3.0), VectorPoint::new(6.0, 3.0));
        let summary = draw_note_timeline_panel(
            &font,
            &mut scene,
            rect,
            &timeline,
            Some(&manual_spans),
            Some(&seq_snapshot),
            &NoteTimelineOptions {
                time_range: (0.0, 5.0),
                stuck_note_seconds: 2.5,
                ..NoteTimelineOptions::default()
            },
        );
        assert!(
            summary.anomalies.overlap_count >= 3,
            "{:?}",
            summary.anomalies
        );
        assert_eq!(summary.pending_cue, Some(9));
        assert!(summary.spans_drawn >= 4);
        assert_valid(&scene, 3_000);
    }

    #[test]
    fn sfx_events_panel_draws_outcomes_and_snapshot_counters() {
        let snapshot = SfxEngineSnapshot {
            active_instances: 7,
            max_instances: 8,
            cooldown_active: 3,
            rate_limited_events: 11,
            suppressed_events: 14,
            dropped_events: 2,
            volume: 0.85,
        };
        let events = vec![
            SfxEventRecord {
                time_seconds: 0.1,
                category: 0,
                label: "shot".into(),
                outcome: SfxEventOutcome::Played,
                active_instances: 2,
            },
            SfxEventRecord {
                time_seconds: 0.2,
                category: 1,
                label: "hit".into(),
                outcome: SfxEventOutcome::CooldownSuppressed,
                active_instances: 3,
            },
            SfxEventRecord {
                time_seconds: 0.3,
                category: 2,
                label: "boom".into(),
                outcome: SfxEventOutcome::RateLimited,
                active_instances: 6,
            },
            SfxEventRecord {
                time_seconds: 0.4,
                category: 3,
                label: "ui".into(),
                outcome: SfxEventOutcome::Dropped,
                active_instances: 7,
            },
        ];
        let font = VectorFont::neurocast().unwrap();
        let mut scene = make_test_scene();
        let rect = UiRect::new(VectorPoint::new(-6.0, -3.0), VectorPoint::new(6.0, 3.0));
        let summary = draw_sfx_events_panel(
            &font,
            &mut scene,
            rect,
            Some(&snapshot),
            &events,
            &SfxPanelOptions {
                time_range: (0.0, 1.0),
                ..SfxPanelOptions::default()
            },
        );
        assert_eq!(summary.played_drawn, 1);
        assert_eq!(summary.cooldown_drawn, 1);
        assert_eq!(summary.rate_limited_drawn, 1);
        assert_eq!(summary.dropped_drawn, 1);
        assert_eq!(summary.parallel_now, 7);
        assert_eq!(summary.suppressed_total, 14);
        assert_valid(&scene, 2_000);

        // Also verify real telemetry SFX store feed path compiles and reads.
        let telemetry = EngineTelemetry::new(64);
        telemetry.sfx.publish(&snapshot);
        assert_eq!(telemetry.sfx.read().active_instances, 7);
    }
}
