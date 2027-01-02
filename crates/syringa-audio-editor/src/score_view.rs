//! Vector drawing for the Sequencer parameter list and tracker/piano-roll grid.

use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};

use crate::project::{MAX_PROJECT_TRACKS, pitch_label};
use crate::{EditorState, SequencerFocus};

pub const MAX_VISIBLE_PARAM_ROWS: usize = 12;
pub const VISIBLE_GRID_STEPS: usize = 32;

pub const TRACK_PALETTE: [Color; 8] = [
    Color::rgba(0.25, 0.78, 0.86, 1.0),
    Color::rgba(0.96, 0.66, 0.24, 1.0),
    Color::rgba(0.86, 0.38, 0.72, 1.0),
    Color::rgba(0.42, 0.84, 0.44, 1.0),
    Color::rgba(0.94, 0.84, 0.28, 1.0),
    Color::rgba(0.40, 0.58, 0.96, 1.0),
    Color::rgba(0.96, 0.38, 0.34, 1.0),
    Color::rgba(0.64, 0.50, 0.96, 1.0),
];

pub fn track_color(track: usize) -> Color {
    TRACK_PALETTE[track % TRACK_PALETTE.len()]
}

pub fn truncate_to_width(
    font: &VectorFont<'_>,
    text: &str,
    font_size: f32,
    max_width: f32,
) -> String {
    let budget = (max_width / font_size.max(0.01)) * 0.96;
    if text.chars().map(|ch| font.advance(ch)).sum::<f32>() <= budget {
        return text.to_owned();
    }
    let ellipsis = font.advance('…');
    if ellipsis > budget {
        return String::new();
    }
    let mut used = 0.0_f32;
    let mut out = String::new();
    for ch in text.chars() {
        let adv = font.advance(ch);
        if used + adv + ellipsis > budget {
            break;
        }
        used += adv;
        out.push(ch);
    }
    out.push('…');
    out
}

pub fn draw_fitted_text(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    origin: VectorPoint,
    size: f32,
    max_width: f32,
    color: Color,
    text: &str,
) {
    let fitted = truncate_to_width(font, text, size, max_width);
    TextRun {
        origin,
        color,
        style: TextStyle {
            font_size: size,
            line_height: size * 1.25,
            max_width: None,
            align: TextAlign::Left,
        },
    }
    .draw(font, scene, &fitted);
}

pub fn draw_wrapped_text(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    origin: VectorPoint,
    size: f32,
    max_width: f32,
    color: Color,
    text: &str,
) -> usize {
    let layout = font.layout(
        text,
        TextStyle {
            font_size: size,
            line_height: size * 1.25,
            max_width: Some(max_width),
            align: TextAlign::Left,
        },
    );
    let lines = layout.lines.len();
    layout.draw(scene, origin, color);
    lines
}

pub fn fill_rect(scene: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32, color: Color) {
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(x0, y0), VectorPoint::new(x1, y1)),
        Transform2::IDENTITY,
        Paint::Fill(Fill { color }),
    );
}

pub fn stroke_rect(
    scene: &mut Scene,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
    width: f32,
) {
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(x0, y0), VectorPoint::new(x1, y1)),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke { color, width }),
    );
}

pub fn param_scroll_start(selected_row: usize, total_rows: usize, visible: usize) -> usize {
    if total_rows <= visible {
        return 0;
    }
    let half = visible / 2;
    selected_row
        .saturating_sub(half)
        .min(total_rows.saturating_sub(visible))
}

/// Returns `(window_start_tick, window_end_tick, step_ticks)` for the visible
/// tracker window containing `cursor_tick`.
pub fn grid_window(state: &EditorState, visible_steps: usize) -> (u32, u32, u32) {
    let loop_ticks = state.project.current_pattern_ref().loop_ticks.max(1);
    let step = state.project.step_ticks.clamp(1, loop_ticks.max(1));
    let total_steps = ((loop_ticks / step).max(1)).max(1);
    let visible = visible_steps.clamp(1, 64) as u32;
    if total_steps <= visible {
        return (0, loop_ticks, step);
    }
    let cursor_step = (state.cursor_tick / step).min(total_steps - 1);
    let start_step = cursor_step
        .saturating_sub(visible / 2)
        .min(total_steps - visible);
    let start_tick = start_step * step;
    let end_tick = (start_tick + visible * step).min(loop_ticks);
    (start_tick, end_tick, step)
}

fn form_summary(state: &EditorState) -> String {
    let project = &state.project;
    let mut parts = Vec::new();
    for (index, section) in project.sections.iter().enumerate() {
        let marker = if index == project.current_section {
            "*"
        } else {
            ""
        };
        let var = if section.variation_pattern_index.is_some() {
            "v"
        } else {
            ""
        };
        parts.push(format!(
            "[{}{} x{}{}{}]",
            section.name,
            marker,
            section.repeats,
            var,
            if index + 1 == project.sections.len() {
                if project.loop_form { " loop" } else { "" }
            } else {
                "->"
            }
        ));
    }
    let focus = match state.sequencer_focus {
        SequencerFocus::Params => "Params",
        SequencerFocus::Grid => "Grid",
    };
    format!(
        "Form: {} | Pat {} {} loop={} | {}",
        parts.join(" "),
        project.current_pattern,
        project.current_pattern_ref().id,
        project.current_pattern_ref().loop_ticks,
        focus
    )
}

pub fn draw_sequencer_params(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    state: &EditorState,
    rect: (f32, f32, f32, f32),
) {
    let (x0, y0, x1, y1) = rect;
    fill_rect(scene, x0, y0, x1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
    stroke_rect(
        scene,
        x0,
        y0,
        x1,
        y1,
        Color::rgba(0.22, 0.32, 0.44, 1.0),
        0.02,
    );

    let rows = state.row_count();
    let selected = state.selected_row.min(rows.saturating_sub(1));
    let start_row = param_scroll_start(selected, rows, MAX_VISIBLE_PARAM_ROWS);
    let end_row = (start_row + MAX_VISIBLE_PARAM_ROWS).min(rows);

    let header = format!(
        "Row {}/{} (view {}-{})",
        selected + 1,
        rows,
        start_row + 1,
        end_row
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.2, y1 - 0.45),
        0.24,
        (x1 - x0) - 0.4,
        Color::rgba(0.45, 0.92, 0.85, 1.0),
        &header,
    );

    let value_x = x0 + 3.3;
    let value_max_w = (x1 - 0.18) - value_x;
    let mut y = y1 - 1.18;
    let row_step = 0.54;
    for row in start_row..end_row {
        let (label, value, _actionable) = state.row_label_value(row);
        if row == selected {
            fill_rect(
                scene,
                x0 + 0.1,
                y - 0.14,
                x1 - 0.1,
                y + 0.37,
                Color::rgba(0.16, 0.24, 0.34, 1.0),
            );
        }
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.2, y + 0.08),
            0.22,
            (value_x - x0) - 0.35,
            if row == selected {
                Color::rgba(0.45, 0.92, 0.85, 1.0)
            } else {
                Color::rgba(0.85, 0.88, 0.92, 1.0)
            },
            &label,
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(value_x, y + 0.08),
            0.22,
            value_max_w.max(0.5),
            Color::rgba(0.95, 0.82, 0.52, 1.0),
            &value,
        );
        y -= row_step;
    }
}

pub fn draw_score_grid(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    state: &EditorState,
    rect: (f32, f32, f32, f32),
) {
    let (x0, y0, x1, y1) = rect;
    fill_rect(scene, x0, y0, x1, y1, Color::rgba(0.05, 0.07, 0.11, 1.0));
    stroke_rect(
        scene,
        x0,
        y0,
        x1,
        y1,
        Color::rgba(0.22, 0.32, 0.44, 1.0),
        0.02,
    );

    let project = &state.project;
    let width = (x1 - x0).max(1.0);
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.18, y1 - 0.44),
        0.2,
        width - 0.36,
        Color::rgba(0.92, 0.95, 0.98, 1.0),
        &form_summary(state),
    );

    let selected_info = match state.selected_note {
        Some(index) => project
            .track_notes(state.cursor_track)
            .get(index)
            .map(|note| {
                format!(
                    "Note sel #{index} dur={} vel={:.2}",
                    note.duration_ticks, note.velocity
                )
            })
            .unwrap_or_else(|| "No note at cursor".to_owned()),
        None => "Empty cell (R adds note)".to_owned(),
    };
    let tempo_tag = if project.is_energetic_tempo() {
        "energetic"
    } else {
        "outside 120-180"
    };
    let info_line = format!(
        "Cursor T{} tick={} {} ({:.0}Hz) | {} | Step={} | {:.0} BPM ({}) | Loop {}",
        state.cursor_track + 1,
        state.cursor_tick,
        pitch_label(state.cursor_pitch_hz),
        state.cursor_pitch_hz,
        selected_info,
        project.step_ticks,
        project.tempo_bpm,
        tempo_tag,
        project.loop_form
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.18, y1 - 0.8),
        0.17,
        width - 0.36,
        Color::rgba(0.72, 0.86, 0.94, 1.0),
        &info_line,
    );

    let gx0 = x0 + 0.16;
    let labels_w = 2.75_f32.min(width * 0.32);
    let grid_left = gx0 + labels_w + 0.12;
    let grid_right = x1 - 0.2;
    let grid_w = (grid_right - grid_left).max(0.5);

    let ruler_bottom = y1 - 1.32;
    let ruler_top = y1 - 1.12;
    let tracks_top = ruler_bottom - 0.06;
    let tracks_bottom = y0 + 0.66;
    let track_count = project.tracks.len().clamp(1, MAX_PROJECT_TRACKS);
    let track_h = ((tracks_top - tracks_bottom) / track_count as f32).max(0.05);

    let (win_start, win_end, step) = grid_window(state, state.grid_visible_steps);
    let span_ticks = (win_end - win_start).max(1) as f32;
    let tpb = project.ticks_per_beat.max(1);

    for (track, meta) in project.tracks.iter().enumerate().take(track_count) {
        let row_top = tracks_top - track as f32 * track_h;
        let row_bottom = row_top - track_h;
        let is_cursor_track = track == state.cursor_track;
        let bg = if is_cursor_track {
            Color::rgba(0.11, 0.17, 0.24, 1.0)
        } else if track % 2 == 0 {
            Color::rgba(0.075, 0.1, 0.15, 1.0)
        } else {
            Color::rgba(0.06, 0.08, 0.13, 1.0)
        };
        fill_rect(scene, gx0, row_bottom, grid_right, row_top, bg);

        let flag = if meta.muted {
            "M"
        } else if meta.solo {
            "S"
        } else {
            " "
        };
        let label = format!("{flag}{} {}:{}", track + 1, meta.name, meta.patch_label);
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(gx0 + 0.08, row_bottom + track_h * 0.36),
            0.18,
            labels_w - 0.12,
            if is_cursor_track {
                Color::rgba(0.45, 0.92, 0.85, 1.0)
            } else {
                Color::rgba(0.85, 0.88, 0.92, 1.0)
            },
            &label,
        );
        fill_rect(
            scene,
            gx0 + labels_w - 0.06,
            row_bottom + 0.08,
            gx0 + labels_w - 0.02,
            row_top - 0.08,
            track_color(track),
        );
    }

    // Grid lines and ruler labels.
    let steps_in_window = ((win_end - win_start) / step.max(1)).max(1);
    let mut step_index = 0_u32;
    loop {
        let tick = win_start + step_index * step.max(1);
        if tick > win_end {
            break;
        }
        let x = grid_left + (tick - win_start) as f32 / span_ticks * grid_w;
        let is_bar = tick % (tpb * 4) == 0;
        let is_beat = tick % tpb == 0;
        let line_color = if is_bar {
            Color::rgba(0.36, 0.5, 0.62, 1.0)
        } else if is_beat {
            Color::rgba(0.25, 0.35, 0.45, 1.0)
        } else {
            Color::rgba(0.14, 0.2, 0.28, 1.0)
        };
        let line_w = if is_bar {
            0.028
        } else if is_beat {
            0.02
        } else {
            0.012
        };
        fill_rect(
            scene,
            x - line_w * 0.5,
            tracks_bottom,
            x + line_w * 0.5,
            tracks_top,
            line_color,
        );
        if is_beat && tick < win_end {
            let beat_label = format!("{}", tick / tpb + 1);
            draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x + 0.05, ruler_top),
                0.16,
                grid_w / steps_in_window.max(1) as f32,
                Color::rgba(0.78, 0.86, 0.94, 1.0),
                &beat_label,
            );
        }
        if step_index >= steps_in_window {
            break;
        }
        step_index += 1;
    }

    // Notes in the window.
    for track in 0..track_count {
        let row_top = tracks_top - track as f32 * track_h;
        let bar_h = track_h * 0.64;
        let bar_y1 = row_top - track_h * 0.18;
        let bar_y0 = (bar_y1 - bar_h).max(row_top - track_h + 0.04);
        let bar_y1 = bar_y1.max(bar_y0 + 0.02);
        let base = track_color(track);
        let notes = project.track_notes(track);
        for (note_index, note) in notes.iter().enumerate() {
            let note_end = note.start_tick.saturating_add(note.duration_ticks);
            if note_end <= win_start || note.start_tick >= win_end {
                continue;
            }
            let vis_start = note.start_tick.max(win_start);
            let vis_end = note_end.min(win_end).max(vis_start);
            let nx0 = grid_left + (vis_start - win_start) as f32 / span_ticks * grid_w;
            let nx1 = grid_left + (vis_end - win_start) as f32 / span_ticks * grid_w;
            let nx1 = nx1.max(nx0 + 0.03).min(grid_right);
            let brightness = 0.42 + 0.58 * note.velocity.clamp(0.0, 1.0);
            let color = Color::rgba(
                base.r * brightness,
                base.g * brightness,
                base.b * brightness,
                1.0,
            );
            fill_rect(scene, nx0, bar_y0, nx1, bar_y1, color);
            let vel_h = (bar_y1 - bar_y0) * 0.22 * note.velocity.clamp(0.0, 1.0);
            fill_rect(
                scene,
                nx0,
                bar_y0,
                nx1,
                (bar_y0 + vel_h).min(bar_y1),
                Color::rgba(1.0, 1.0, 1.0, 1.0),
            );
            let is_selected =
                track == state.cursor_track && state.selected_note == Some(note_index);
            let is_under_cursor = track == state.cursor_track
                && state.cursor_tick >= note.start_tick
                && state.cursor_tick < note_end;
            if is_selected || is_under_cursor {
                stroke_rect(
                    scene,
                    nx0,
                    bar_y0,
                    nx1,
                    bar_y1,
                    Color::rgba(1.0, 1.0, 1.0, 1.0),
                    0.03,
                );
            }
            if nx1 - nx0 > 0.72 {
                draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(nx0 + 0.05, bar_y0 + (bar_y1 - bar_y0) * 0.25),
                    0.13,
                    nx1 - nx0 - 0.1,
                    Color::rgba(0.04, 0.06, 0.1, 1.0),
                    &pitch_label(note.frequency),
                );
            }
        }
    }

    // Cursor crosshair.
    let cursor_tick = state.cursor_tick.clamp(win_start, win_end);
    let cursor_x = grid_left + (cursor_tick - win_start) as f32 / span_ticks * grid_w;
    fill_rect(
        scene,
        cursor_x - 0.03,
        tracks_bottom,
        cursor_x + 0.03,
        tracks_top,
        Color::rgba(0.45, 0.95, 0.88, 1.0),
    );
    let cursor_row_top = tracks_top - state.cursor_track.min(track_count - 1) as f32 * track_h;
    stroke_rect(
        scene,
        grid_left,
        cursor_row_top - track_h,
        grid_right,
        cursor_row_top,
        Color::rgba(0.45, 0.95, 0.88, 1.0),
        0.025,
    );

    // Playhead line.
    if project.current_pattern_ref().loop_ticks > 0 {
        let playhead = state.playhead_tick % project.current_pattern_ref().loop_ticks;
        if playhead >= win_start && playhead < win_end {
            let px = grid_left + (playhead - win_start) as f32 / span_ticks * grid_w;
            fill_rect(
                scene,
                px - 0.025,
                tracks_bottom,
                px + 0.025,
                tracks_top,
                Color::rgba(1.0, 0.86, 0.3, 1.0),
            );
        }
    }

    let footer = format!(
        "Ticks {}..{} / loop {} | Arrows/DPad move  R note  Q/E pitch  F dur  U vel  Backspace del  Ctrl+Z/Y",
        win_start,
        win_end,
        project.current_pattern_ref().loop_ticks
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(gx0 + 0.05, y0 + 0.2),
        0.17,
        width - 0.3,
        Color::rgba(0.72, 0.8, 0.88, 1.0),
        &footer,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditorApp;

    #[test]
    fn grid_window_keeps_cursor_visible_and_bounded() {
        let mut app = EditorApp::new(false).unwrap();
        app.state.cursor_tick = 0;
        let (start, end, step) = grid_window(&app.state, 32);
        assert_eq!(start, 0);
        assert_eq!(end, 768);
        assert_eq!(step, 24);

        // Shrink loop and push cursor near the end with a longer loop.
        app.state.project.patterns[0].loop_ticks = 3_072;
        app.state.cursor_tick = 2_880;
        let (start, end, _) = grid_window(&app.state, 32);
        assert!(start < app.state.cursor_tick && app.state.cursor_tick <= end);
        assert!(end <= 3_072);
        assert_eq!(start % 24, 0);

        assert_eq!(param_scroll_start(0, 16, 12), 0);
        assert_eq!(param_scroll_start(15, 16, 12), 4);
        assert_eq!(param_scroll_start(5, 16, 12), 0);
        assert_eq!(param_scroll_start(8, 16, 12), 2);
    }

    #[test]
    fn fitted_text_respects_max_width() {
        let font = VectorFont::neurocast().unwrap();
        let long = "This is a very long tracker label that must not overflow the column";
        let fitted = truncate_to_width(&font, long, 0.22, 2.0);
        assert!(fitted.chars().count() < long.chars().count());
        assert!(fitted.ends_with('…'));
        let width: f32 = fitted.chars().map(|c| font.advance(c)).sum::<f32>() * 0.22;
        assert!(width <= 2.0);
        assert_eq!(truncate_to_width(&font, "short", 0.22, 2.0), "short");
    }

    #[test]
    fn wrapped_text_preserves_long_error_paths() {
        let font = VectorFont::neurocast().unwrap();
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            syringa_p::graphics::vector::Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1280.0, 720.0),
                world_height: 12.0,
            },
        );
        let text =
            "music/level_with_a_very_long_resource_name.json: tracks[0].notes[0]: invalid timing";
        let lines = draw_wrapped_text(
            &font,
            &mut scene,
            VectorPoint::new(0.0, 0.0),
            0.2,
            2.0,
            Color::rgba(1.0, 1.0, 1.0, 1.0),
            text,
        );
        assert!(lines >= 2);
        assert!(!scene.tessellate().unwrap().indices.is_empty());
    }
}
