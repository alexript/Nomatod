use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{Input, Key, MouseButton};
use syringa_p::physics::Vec2;

use crate::{EditorApp, EditorPanel, PointerTarget};

fn click(app: &mut EditorApp, input: &mut Input, position: Vec2) {
    input.set_cursor_inside(true);
    input.set_cursor_position(position);
    input.set_mouse_button(MouseButton::Left, true);
    assert!(!app.handle_input(&input.snapshot()).unwrap());
    input.set_mouse_button(MouseButton::Left, false);
    assert!(!app.handle_input(&input.snapshot()).unwrap());
}

#[test]
fn tabs_resource_rows_wheel_and_vector_cursor_work_without_gpu() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.rebuild_pointer_zones();
    let tab = app
        .pointer
        .zone_rect(PointerTarget::Tab(2))
        .expect("sequencer tab zone");
    click(&mut app, &mut input, (tab.min + tab.max) * 0.5);
    assert_eq!(app.state.panel, EditorPanel::Sequencer);
    assert_eq!(app.pointer.focused_panel(), EditorPanel::Sequencer);

    let mut app = EditorApp::new(false).unwrap();
    app.state.selected_row = 15;
    app.rebuild_pointer_zones();
    let resource = app
        .pointer
        .zone_rect(PointerTarget::OverviewRow(15))
        .expect("visible resource-browser row");
    click(&mut app, &mut input, (resource.min + resource.max) * 0.5);
    assert!(app.state.resource_browser);
    assert_eq!(app.state.selected_row, 0);

    app.rebuild_pointer_zones();
    let first = app
        .pointer
        .zone_rect(PointerTarget::ResourceRow(0))
        .unwrap();
    input.set_cursor_position((first.min + first.max) * 0.5);
    input.add_wheel_delta(Vec2::new(0.0, -1.0));
    assert!(!app.handle_input(&input.snapshot()).unwrap());
    assert_eq!(app.state.selected_row, 1);

    app.rebuild_pointer_zones();
    let close = app
        .pointer
        .zone_rect(PointerTarget::ResourceRow(2))
        .unwrap();
    click(&mut app, &mut input, (close.min + close.max) * 0.5);
    assert!(!app.state.resource_browser);

    input.set_cursor_inside(true);
    input.set_cursor_position(Vec2::new(120.0, 80.0));
    app.handle_input(&input.snapshot()).unwrap();
    let mut scene = Scene::new(
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        },
    );
    app.draw_pointer_cursor(&mut scene);
    let mesh = scene.tessellate().unwrap();
    assert!(!mesh.indices.is_empty());
    assert!(mesh.vertices.iter().all(|vertex| {
        vertex
            .position
            .iter()
            .all(|component| component.is_finite())
            && vertex.color.iter().all(|component| component.is_finite())
    }));
}

fn zone_center(app: &mut EditorApp, target: PointerTarget) -> Vec2 {
    app.rebuild_pointer_zones();
    let rect = app
        .pointer
        .zone_rect(target)
        .unwrap_or_else(|| panic!("missing pointer zone {target:?}"));
    (rect.min + rect.max) * 0.5
}

fn key_tap(app: &mut EditorApp, input: &mut Input, key: Key, ctrl: bool) {
    input.set_key(Key::ControlLeft, ctrl);
    input.set_key(key, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(key, false);
    input.set_key(Key::ControlLeft, false);
    app.handle_input(&input.snapshot()).unwrap();
}

#[test]
fn sequencer_cell_add_remove_wheel_zoom_and_undo_redo() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.state.handle_action(crate::EditorAction::SelectPanel(2));
    let tick = (0..32)
        .map(|step| step * app.state.project.step_ticks)
        .find(|tick| app.state.project.find_note_at(7, *tick).is_none())
        .unwrap();
    let before = serde_json::to_string(&app.state.project).unwrap();
    let notes_before = app.state.project.track_notes(7).len();
    let cell = zone_center(&mut app, PointerTarget::SequencerCell { track: 7, tick });
    click(&mut app, &mut input, cell);
    assert_eq!(app.state.project.track_notes(7).len(), notes_before + 1);
    assert_eq!(app.state.cursor_track, 7);
    assert_eq!(app.state.cursor_tick, tick);
    assert_eq!(app.state.sequencer_focus, crate::SequencerFocus::Grid);

    key_tap(&mut app, &mut input, Key::Z, true);
    assert_eq!(serde_json::to_string(&app.state.project).unwrap(), before);
    key_tap(&mut app, &mut input, Key::Y, true);
    assert_eq!(app.state.project.track_notes(7).len(), notes_before + 1);

    let note_index = app.state.project.find_note_at(7, tick).unwrap();
    let note = zone_center(
        &mut app,
        PointerTarget::SequencerNote {
            track: 7,
            note_index,
            tick,
        },
    );
    input.set_cursor_position(note);
    input.set_mouse_button(MouseButton::Right, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_mouse_button(MouseButton::Right, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.project.track_notes(7).len(), notes_before);
    key_tap(&mut app, &mut input, Key::Z, true);
    assert_eq!(app.state.project.track_notes(7).len(), notes_before + 1);

    let cursor_before = app.state.cursor_tick;
    input.add_wheel_delta(Vec2::new(0.0, -1.0));
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(
        app.state.cursor_tick,
        cursor_before + app.state.project.step_ticks
    );
    assert_eq!(app.state.grid_visible_steps, 32);
    input.set_key(Key::ShiftLeft, true);
    input.add_wheel_delta(Vec2::new(0.0, 1.0));
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.grid_visible_steps, 16);
    input.add_wheel_delta(Vec2::new(-1.0, 0.0));
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.grid_visible_steps, 32);
    input.set_key(Key::ShiftLeft, false);
    input.snapshot();
}

#[test]
fn sequencer_move_duration_velocity_drags_commit_once_and_escape_cancels() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.state.handle_action(crate::EditorAction::SelectPanel(2));
    let original = app.state.project.track_notes(0)[0];
    let current_pattern = app.state.project.current_pattern;
    app.state.project.patterns[current_pattern].notes_by_track[0] = vec![original];
    app.state.project.clear_history();
    let initial = serde_json::to_string(&app.state.project).unwrap();
    let step = app.state.project.step_ticks;
    let target_tick = original.start_tick + step * 2;
    let body = zone_center(
        &mut app,
        PointerTarget::SequencerNote {
            track: 0,
            note_index: 0,
            tick: original.start_tick,
        },
    );
    let target = zone_center(
        &mut app,
        PointerTarget::SequencerCell {
            track: 0,
            tick: target_tick,
        },
    );
    input.set_cursor_inside(true);
    input.set_cursor_position(body);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(target);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.project.track_notes(0)[0].start_tick, target_tick);
    let moved = serde_json::to_string(&app.state.project).unwrap();
    key_tap(&mut app, &mut input, Key::Z, true);
    assert_eq!(serde_json::to_string(&app.state.project).unwrap(), initial);
    key_tap(&mut app, &mut input, Key::Y, true);
    assert_eq!(serde_json::to_string(&app.state.project).unwrap(), moved);

    let note_index = app
        .state
        .project
        .find_note_at(0, target_tick)
        .expect("moved note");
    let edge = zone_center(
        &mut app,
        PointerTarget::SequencerDuration {
            track: 0,
            note_index,
            tick: target_tick,
        },
    );
    let duration_target = zone_center(
        &mut app,
        PointerTarget::SequencerCell {
            track: 0,
            tick: target_tick + step * 2,
        },
    );
    input.set_cursor_position(edge);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(duration_target);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(
        app.state.project.track_notes(0)[note_index].duration_ticks,
        original.duration_ticks + step * 2
    );

    let body = zone_center(
        &mut app,
        PointerTarget::SequencerNote {
            track: 0,
            note_index,
            tick: target_tick,
        },
    );
    let velocity_before = app.state.project.track_notes(0)[note_index].velocity;
    input.set_key(Key::ShiftLeft, true);
    input.set_cursor_position(body);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(body - Vec2::new(0.0, 40.0));
    app.handle_input(&input.snapshot()).unwrap();
    assert!(
        matches!(
            app.sequencer_drag.as_ref().map(|drag| drag.kind),
            Some(crate::SequencerDragKind::Velocity)
        ),
        "hovered={:?}",
        app.pointer.hovered()
    );
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::ShiftLeft, false);
    input.snapshot();
    let velocity_after = app.state.project.track_notes(0)[note_index].velocity;
    assert!(
        (velocity_after - (velocity_before + 0.2).clamp(0.05, 1.0)).abs() < 0.001,
        "velocity {velocity_before} -> {velocity_after}"
    );

    let before_cancel = serde_json::to_string(&app.state.project).unwrap();
    let cancel_target = zone_center(
        &mut app,
        PointerTarget::SequencerCell {
            track: 0,
            tick: target_tick + step * 4,
        },
    );
    let body = zone_center(
        &mut app,
        PointerTarget::SequencerNote {
            track: 0,
            note_index,
            tick: target_tick,
        },
    );
    input.set_cursor_position(body);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(cancel_target);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::Escape, true);
    assert!(!app.handle_input(&input.snapshot()).unwrap());
    input.set_key(Key::Escape, false);
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(
        serde_json::to_string(&app.state.project).unwrap(),
        before_cancel
    );
}

fn drag(app: &mut EditorApp, input: &mut Input, origin: Vec2, current: Vec2, shift: bool) {
    input.set_cursor_inside(true);
    input.set_key(Key::ShiftLeft, shift);
    input.set_cursor_position(origin);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(current);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::ShiftLeft, false);
    input.snapshot();
}

#[test]
fn patch_rows_matrix_and_library_accept_mouse_without_gpu() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.state.handle_action(crate::EditorAction::SelectPanel(1));
    let attack_row = app
        .state
        .inspector
        .param_rows()
        .iter()
        .position(|param| *param == crate::PatchParam::Attack)
        .unwrap();
    let origin = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::Patches,
            row: attack_row,
        },
    );
    let before = app.state.inspector.patch;
    drag(
        &mut app,
        &mut input,
        origin,
        origin + Vec2::new(48.0, 0.0),
        false,
    );
    assert_ne!(app.state.inspector.patch, before);
    assert!(app.state.inspector.patch.validate().is_ok());

    app.state.inspector.scope = crate::PatchInspectorScope::Library;
    let load_row = app
        .state
        .inspector
        .param_rows()
        .iter()
        .position(|param| *param == crate::PatchParam::LoadLibraryEntry)
        .unwrap();
    app.state.inspector.library_index = 1;
    let expected = app.state.patch_library.entry(1).unwrap().patch;
    let load = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::Patches,
            row: load_row,
        },
    );
    click(&mut app, &mut input, load);
    assert_eq!(app.state.inspector.patch, expected);

    app.state.inspector.scope = crate::PatchInspectorScope::Matrix;
    let cell = zone_center(&mut app, PointerTarget::PatchMatrixCell { row: 2, col: 1 });
    let rect = app
        .pointer
        .zone_rect(PointerTarget::PatchMatrixCell { row: 2, col: 1 })
        .unwrap();
    click(
        &mut app,
        &mut input,
        Vec2::new(rect.min.x + (rect.max.x - rect.min.x) * 0.75, cell.y),
    );
    assert_eq!(app.state.inspector.matrix_row, 2);
    assert_eq!(app.state.inspector.matrix_col, 1);
    assert!((app.state.inspector.patch.modulation[2][1] - 4.0).abs() < 0.001);

    let before_cancel = app.state.inspector.patch.modulation[2][1];
    input.set_cursor_position(cell);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(rect.min);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::Escape, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::Escape, false);
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.inspector.patch.modulation[2][1], before_cancel);

    drag(
        &mut app,
        &mut input,
        cell,
        Vec2::new(rect.min.x + (rect.max.x - rect.min.x) * 0.25, cell.y),
        false,
    );
    assert!((app.state.inspector.patch.modulation[2][1] + 4.0).abs() < 0.001);
}

#[test]
fn sfx_fx_and_overview_controls_use_existing_models() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.state.handle_action(crate::EditorAction::SelectPanel(4));
    let frequency_row = app
        .state
        .sfx
        .param_rows()
        .iter()
        .position(|param| *param == crate::SfxParam::Frequency)
        .unwrap();
    let frequency_origin = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::SfxVoices,
            row: frequency_row,
        },
    );
    let frequency_before = app.state.sfx.resource.frequency;
    drag(
        &mut app,
        &mut input,
        frequency_origin,
        frequency_origin + Vec2::new(48.0, 0.0),
        false,
    );
    assert!(app.state.sfx.resource.frequency > frequency_before);

    app.state.handle_action(crate::EditorAction::SelectPanel(3));
    let volume_row = app
        .state
        .fx_settings
        .param_rows()
        .iter()
        .position(|param| *param == crate::FxMixerParam::MusicVolume)
        .unwrap();
    app.state.selected_row = volume_row;
    let volume_origin = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::EffectsMixer,
            row: volume_row,
        },
    );
    let volume_before = app.state.fx_settings.music_volume;
    drag(
        &mut app,
        &mut input,
        volume_origin,
        volume_origin + Vec2::new(48.0, 0.0),
        false,
    );
    assert!(app.state.fx_settings.music_volume > volume_before);
    let mute_row = app
        .state
        .fx_settings
        .param_rows()
        .iter()
        .position(|param| *param == crate::FxMixerParam::MasterMute)
        .unwrap();
    let mute = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::EffectsMixer,
            row: mute_row,
        },
    );
    click(&mut app, &mut input, mute);
    assert!(app.state.muted);
    let bypass_row = app
        .state
        .fx_settings
        .param_rows()
        .iter()
        .position(|param| *param == crate::FxMixerParam::DelayBypass)
        .unwrap();
    let bypass = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::EffectsMixer,
            row: bypass_row,
        },
    );
    click(&mut app, &mut input, bypass);
    assert!(app.state.fx_settings.active_bus_params().delay_bypass);

    app.state.handle_action(crate::EditorAction::SelectPanel(5));
    let activation_before = app.state.capability_activation_count;
    let capability = zone_center(
        &mut app,
        PointerTarget::ParameterRow {
            panel: EditorPanel::Capabilities,
            row: 0,
        },
    );
    click(&mut app, &mut input, capability);
    assert!(app.state.capability_activation_count > activation_before);

    app.state.handle_action(crate::EditorAction::SelectPanel(0));
    app.state.graph_view.page = crate::OverviewGraphPage::TracksEffects;
    app.transport_play_pause();
    for _ in 0..5 {
        app.advance_live(0.2);
    }
    let timeline = zone_center(&mut app, PointerTarget::OverviewTimeline);
    let rect = app
        .pointer
        .zone_rect(PointerTarget::OverviewTimeline)
        .unwrap();
    click(
        &mut app,
        &mut input,
        Vec2::new(rect.min.x + (rect.max.x - rect.min.x) * 0.75, timeline.y),
    );
    assert!(app.state.graph_view.is_recording());
    assert!(
        app.state.graph_view.cursor.start_seconds > 0.0,
        "duration={} cursor={:?} position={:?} rect={rect:?}",
        app.state.graph_view.recording_duration_seconds,
        app.state.graph_view.cursor,
        app.pointer.position()
    );
    let before_pan = app.state.graph_view.cursor.start_seconds;
    input.add_wheel_delta(Vec2::new(0.0, -1.0));
    app.handle_input(&input.snapshot()).unwrap();
    assert!(app.state.graph_view.cursor.start_seconds < before_pan);
    input.set_key(Key::ShiftLeft, true);
    input.add_wheel_delta(Vec2::new(1.0, 0.0));
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::ShiftLeft, false);
    input.snapshot();
    assert!(app.state.graph_view.cursor.window_seconds < 0.5);

    let before_cancel = app.state.graph_view;
    input.set_cursor_position(timeline);
    input.set_mouse_button(MouseButton::Left, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_cursor_position(Vec2::new(rect.min.x, timeline.y));
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::Escape, true);
    app.handle_input(&input.snapshot()).unwrap();
    input.set_key(Key::Escape, false);
    input.set_mouse_button(MouseButton::Left, false);
    app.handle_input(&input.snapshot()).unwrap();
    assert_eq!(app.state.graph_view, before_cancel);
}
