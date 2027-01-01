use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use syringa_p::audio::FmPatch;
use syringa_p::audio::resources::{
    MusicResource, PatchResource, SfxResource, builtin_patch_resources,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{ButtonState, GamepadButton, GamepadId, Input, Key};

use crate::{
    EditorAction, EditorApp, EditorPanel, RESOURCE_BROWSER_ACTION_ROWS, SequencerFocus, SfxParam,
};

struct TempGuard(PathBuf);

impl Drop for TempGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn make_temp_dir(tag: &str) -> TempGuard {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("ed_res_ui_{}_{}_{tag}", std::process::id(), n));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    TempGuard(path)
}

fn game_content_dir() -> PathBuf {
    let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let mut matches = Vec::new();
    for entry in fs::read_dir(&crates_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.join("content/music").is_dir() && path.join("content/sfx").is_dir() {
            matches.push(path.join("content"));
        }
    }
    assert_eq!(matches.len(), 1);
    matches.remove(0)
}

fn build_test_workspace_root(tag: &str) -> TempGuard {
    let guard = make_temp_dir(tag);
    let root = &guard.0;
    let content = game_content_dir();
    for sub in ["music", "sfx", "patches"] {
        fs::create_dir_all(root.join(sub)).unwrap();
    }
    for file in ["level1.json", "boss_signal.json"] {
        fs::copy(
            content.join("music").join(file),
            root.join("music").join(file),
        )
        .unwrap();
    }
    for file in ["pickup.json", "jump.json", "hit.json"] {
        fs::copy(content.join("sfx").join(file), root.join("sfx").join(file)).unwrap();
    }
    for (idx, name) in ["custom_a", "custom_b"].iter().enumerate() {
        let mut patch = FmPatch::bell();
        patch.master_level = 0.5 + idx as f32 * 0.1;
        let pr = PatchResource::new(format!("patch.ui_test_{name}"), patch);
        let text = format!("{}\n", serde_json::to_string_pretty(&pr).unwrap());
        fs::write(root.join(format!("patches/{name}.json")), text).unwrap();
    }
    guard
}

fn tap_key(app: &mut EditorApp, input: &mut Input, key: Key) -> bool {
    input.set_key(key, true);
    let down = input.snapshot();
    let result = app.handle_input(&down);
    input.set_key(key, false);
    input.snapshot();
    result.unwrap()
}

fn tap_ctrl_key(app: &mut EditorApp, input: &mut Input, key: Key) -> bool {
    input.set_key(Key::ControlLeft, true);
    input.set_key(key, true);
    let snap = input.snapshot();
    let result = app.handle_input(&snap);
    input.set_key(key, false);
    input.set_key(Key::ControlLeft, false);
    input.snapshot();
    result.unwrap()
}

fn tap_gamepad(app: &mut EditorApp, input: &mut Input, pad: GamepadId, btn: GamepadButton) {
    input.set_gamepad_button(pad, btn, true);
    let snap = input.snapshot();
    assert!(!app.handle_input(&snap).unwrap());
    input.set_gamepad_button(pad, btn, false);
    input.snapshot();
}

fn assert_no_tmp(dir: &Path) {
    for entry in fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.contains(".tmp-"), "temp file left behind: {name}");
    }
}

fn assert_scene_finite(app: &EditorApp, font: &VectorFont<'_>) {
    let mut scene = Scene::new(
        Color::rgba(0.035, 0.047, 0.075, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        },
    );
    app.draw(font, &mut scene);
    let mesh = scene.tessellate().unwrap();
    assert!(!mesh.indices.is_empty());
    assert!(
        mesh.vertices
            .iter()
            .all(|v| v.position.iter().all(|c| c.is_finite()))
    );
}

fn sfx_freq_row(app: &EditorApp) -> usize {
    app.state
        .sfx
        .param_rows()
        .iter()
        .position(|p| *p == SfxParam::Frequency)
        .unwrap()
}

#[test]
fn browser_keyboard_open_ctrl_save_revert_and_plain_s_navigation() {
    let guard = build_test_workspace_root("kbd");
    let root = guard.0.clone();
    let ws = crate::ResourceWorkspace::open(&root).unwrap();
    assert!(ws.load_errors.is_empty());
    assert_eq!(ws.documents.len(), 7);

    let mut app = EditorApp::new(false).unwrap();
    app.set_resource_workspace(ws);
    assert_eq!(app.state.panel, EditorPanel::Overview);
    assert!(app.state.resource_browser);
    assert_eq!(app.state.row_count(), 7 + RESOURCE_BROWSER_ACTION_ROWS);

    let mut input = Input::new();
    assert!(!tap_key(&mut app, &mut input, Key::O));
    assert!(!app.state.resource_browser);
    assert_eq!(app.state.row_count(), crate::OVERVIEW_ROW_COUNT);
    assert!(!tap_key(&mut app, &mut input, Key::O));
    assert!(app.state.resource_browser);

    let sfx_doc_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.file_name == "pickup.json")
        .unwrap();
    let expected_sfx_path = root.join("sfx/pickup.json");
    let catalog = builtin_patch_resources().to_vec();
    let expected_sfx =
        SfxResource::from_json(&fs::read_to_string(&expected_sfx_path).unwrap(), &catalog).unwrap();

    app.state.selected_row = sfx_doc_idx;
    assert!(!tap_key(&mut app, &mut input, Key::ArrowDown));
    assert!(!tap_key(&mut app, &mut input, Key::ArrowUp));
    assert_eq!(app.state.selected_row, sfx_doc_idx);

    assert!(!tap_key(&mut app, &mut input, Key::ArrowRight));
    assert_eq!(app.state.panel, EditorPanel::SfxVoices);
    assert!(!app.state.resource_browser);
    assert_eq!(app.state.sfx.resource.id, expected_sfx.id);
    assert_eq!(
        app.resource_workspace.as_ref().unwrap().active_document,
        Some(sfx_doc_idx)
    );

    let freq_row = sfx_freq_row(&app);
    app.state.selected_row = freq_row;
    let orig_freq = app.state.sfx.resource.frequency;
    assert!(!app.handle_action(EditorAction::Increase).unwrap());
    let new_freq = orig_freq + 25.0;
    assert!((app.state.sfx.resource.frequency - new_freq).abs() < 1e-4);
    assert!(app.state.active_resource_dirty);
    assert!(app.active_resource_is_dirty());
    assert!(
        app.resource_workspace
            .as_ref()
            .unwrap()
            .document_is_dirty(sfx_doc_idx)
    );

    assert!(!tap_ctrl_key(&mut app, &mut input, Key::S));
    assert!(app.state.status.starts_with("Saved"));
    assert!(!app.state.active_resource_dirty);
    let disk_text = fs::read_to_string(&expected_sfx_path).unwrap();
    assert!(disk_text.ends_with('\n'));
    assert!(disk_text.contains("\n  \"schema_version\""));
    let saved_sfx = SfxResource::from_json(&disk_text, &catalog).unwrap();
    assert_eq!(saved_sfx.id, expected_sfx.id);
    assert!((saved_sfx.frequency - new_freq).abs() < 1e-4);
    assert_no_tmp(&root.join("sfx"));

    for _ in 0..3 {
        app.handle_action(EditorAction::Increase).unwrap();
    }
    assert!(app.state.active_resource_dirty);
    let before_disk = fs::read(&expected_sfx_path).unwrap();

    assert!(!tap_ctrl_key(&mut app, &mut input, Key::R));
    assert!((app.state.sfx.resource.frequency - new_freq).abs() < 1e-4);
    assert!(!app.state.active_resource_dirty);
    assert!(app.state.status.contains("Reverted"));
    assert_eq!(fs::read(&expected_sfx_path).unwrap(), before_disk);

    app.state.selected_row = freq_row;
    let row_before = app.state.selected_row;
    assert!(!tap_key(&mut app, &mut input, Key::S));
    assert_eq!(
        app.state.selected_row,
        (row_before + 1) % app.state.row_count()
    );

    app.open_resource_document(0).unwrap();
    assert_eq!(app.state.panel, EditorPanel::Sequencer);
    app.state.sequencer_focus = SequencerFocus::Grid;
    let tempo_after_open = app.state.project.tempo_bpm;
    let notes_after_open = app.state.project.patterns[0].notes_by_track.clone();
    app.state.project.set_tempo_bpm(tempo_after_open + 5.0);

    input.set_key(Key::ControlLeft, true);
    input.set_key(Key::R, true);
    let ctrl_r = input.snapshot();
    assert!(!app.handle_input(&ctrl_r).unwrap());
    input.set_key(Key::R, false);
    input.set_key(Key::ControlLeft, false);
    input.snapshot();
    assert_eq!(app.state.project.tempo_bpm, tempo_after_open);
    assert_eq!(
        app.state.project.patterns[0].notes_by_track,
        notes_after_open
    );

    let loop_ticks = app.state.project.current_pattern_ref().loop_ticks;
    let (free_track, free_tick) = (0..8_usize)
        .flat_map(|t| (0..loop_ticks).map(move |tick| (t, tick)))
        .find(|&(tr, tick)| app.state.project.find_note_at(tr, tick).is_none())
        .expect("free cell in project");
    app.state.cursor_track = free_track;
    app.state.cursor_tick = free_tick;
    app.state.sequencer_focus = SequencerFocus::Grid;
    let len_before = app.state.project.patterns[0].notes_by_track[free_track].len();
    assert!(!tap_key(&mut app, &mut input, Key::R));
    assert_eq!(
        app.state.project.patterns[0].notes_by_track[free_track].len(),
        len_before + 1
    );
}

#[test]
fn gamepad_save_revert_music_persistence_drafts_and_validation_draw() {
    let guard = build_test_workspace_root("pad");
    let root = guard.0.clone();
    fs::write(root.join("sfx/broken.json"), b"{\"id\":").unwrap();
    let ws = crate::ResourceWorkspace::open(&root).unwrap();
    assert!(!ws.load_errors.is_empty());
    assert_eq!(ws.documents.len(), 7);

    let mut app = EditorApp::new(false).unwrap();
    app.set_resource_workspace(ws);
    let font = VectorFont::neurocast().unwrap();
    let mut input = Input::new();
    let pad = GamepadId(7);

    let boss_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.file_name == "boss_signal.json")
        .unwrap();
    assert!(app.state.resource_browser);
    assert_eq!(app.state.row_count(), 7 + RESOURCE_BROWSER_ACTION_ROWS);
    assert!(!tap_key(&mut app, &mut input, Key::ArrowDown));
    assert!(!tap_key(&mut app, &mut input, Key::ArrowUp));

    app.state.selected_row = boss_idx;
    app.handle_action(EditorAction::Increase).unwrap();
    assert_eq!(app.state.panel, EditorPanel::Sequencer);
    let orig_doc = match &app.resource_workspace.as_ref().unwrap().documents[boss_idx].saved {
        crate::ResourceValue::Music(m) => m.clone(),
        _ => unreachable!(),
    };
    app.handle_action(EditorAction::FocusSequencerRow(0))
        .unwrap();
    app.handle_action(EditorAction::Increase).unwrap();
    assert_ne!(app.state.project.tempo_bpm, orig_doc.tempo_bpm);

    assert!(!tap_ctrl_key(&mut app, &mut input, Key::S));
    let boss_path = root.join("music/boss_signal.json");
    let catalog = builtin_patch_resources().to_vec();
    let saved_music =
        MusicResource::from_json(&fs::read_to_string(&boss_path).unwrap(), &catalog).unwrap();
    assert_eq!(saved_music.id, orig_doc.id);
    assert_eq!(saved_music.patterns[0].tracks.len(), 3);
    assert_eq!(
        saved_music.patterns[0].markers,
        orig_doc.patterns[0].markers
    );
    assert_no_tmp(&root.join("music"));

    let sfx_a_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.file_name == "hit.json")
        .unwrap();
    let sfx_b_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.file_name == "jump.json")
        .unwrap();
    app.open_resource_document(sfx_a_idx).unwrap();
    let freq_row = sfx_freq_row(&app);
    app.state.selected_row = freq_row;
    app.handle_action(EditorAction::Increase).unwrap();
    let draft_freq_a = app.state.sfx.resource.frequency;

    app.state.handle_action(EditorAction::SelectPanel(0));
    app.state.resource_browser = true;
    app.refresh_resource_ui_cache();
    assert!(app.state.resource_browser_items[sfx_a_idx].dirty);
    app.state.selected_row = sfx_b_idx;
    app.handle_action(EditorAction::Increase).unwrap();
    assert_eq!(app.state.panel, EditorPanel::SfxVoices);
    assert_ne!(app.state.sfx.resource.frequency, draft_freq_a);
    assert!(
        app.resource_workspace
            .as_ref()
            .unwrap()
            .is_dirty(sfx_a_idx, None)
    );

    app.open_resource_document(sfx_a_idx).unwrap();
    assert!((app.state.sfx.resource.frequency - draft_freq_a).abs() < 1e-4);
    app.revert_active_resource().unwrap();
    assert!(
        !app.resource_workspace
            .as_ref()
            .unwrap()
            .is_dirty(sfx_a_idx, None)
    );

    let pad_sfx_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.file_name == "pickup.json")
        .unwrap();
    app.state.handle_action(EditorAction::SelectPanel(0));
    app.state.resource_browser = true;
    app.refresh_resource_ui_cache();
    while app.state.selected_row < pad_sfx_idx {
        tap_gamepad(&mut app, &mut input, pad, GamepadButton::DPadDown);
    }
    while app.state.selected_row > pad_sfx_idx {
        tap_gamepad(&mut app, &mut input, pad, GamepadButton::DPadUp);
    }
    tap_gamepad(&mut app, &mut input, pad, GamepadButton::RightTrigger);
    assert_eq!(app.state.panel, EditorPanel::SfxVoices);
    let pad_freq_before = app.state.sfx.resource.frequency;
    app.state.selected_row = freq_row;
    app.handle_action(EditorAction::Increase).unwrap();
    assert!(app.state.sfx.resource.frequency > pad_freq_before);

    app.state.handle_action(EditorAction::SelectPanel(0));
    app.state.resource_browser = true;
    app.refresh_resource_ui_cache();
    let save_row = app.state.resource_browser_items.len();
    app.state.selected_row = save_row;
    tap_gamepad(&mut app, &mut input, pad, GamepadButton::RightTrigger);
    assert!(!app.state.active_resource_dirty);
    let pickup_disk = SfxResource::from_json(
        &fs::read_to_string(root.join("sfx/pickup.json")).unwrap(),
        &catalog,
    )
    .unwrap();
    assert!(pickup_disk.frequency > pad_freq_before + 10.0);

    app.handle_action(EditorAction::SelectPanel(4)).unwrap();
    app.state.selected_row = freq_row;
    app.handle_action(EditorAction::Increase).unwrap();
    app.handle_action(EditorAction::Increase).unwrap();
    assert!(app.state.active_resource_dirty);
    app.state.handle_action(EditorAction::SelectPanel(0));
    app.state.resource_browser = true;
    let revert_row = save_row + 1;
    app.state.selected_row = revert_row;
    tap_gamepad(&mut app, &mut input, pad, GamepadButton::LeftTrigger);
    assert!(!app.state.active_resource_dirty);
    let after_revert = SfxResource::from_json(
        &fs::read_to_string(root.join("sfx/pickup.json")).unwrap(),
        &catalog,
    )
    .unwrap();
    assert!((app.state.sfx.resource.frequency - after_revert.frequency).abs() < 1e-4);

    app.open_resource_document(pad_sfx_idx).unwrap();
    app.state.sfx.resource.frequency = -999.0;
    let disk_before = fs::read(root.join("sfx/pickup.json")).unwrap();
    let mut app_input = Input::new();
    assert!(!tap_ctrl_key(&mut app, &mut app_input, Key::S));
    assert!(!app.state.last_resource_errors.is_empty());
    assert!(app.state.status.contains("Save failed"));
    assert_eq!(fs::read(root.join("sfx/pickup.json")).unwrap(), disk_before);

    assert_scene_finite(&app, &font);

    let patch_idx = app
        .state
        .resource_browser_items
        .iter()
        .position(|it| it.kind == crate::ResourceKind::Patch)
        .unwrap();
    app.open_resource_document(patch_idx).unwrap();
    app.state.inspector.patch.master_level = 5.0;
    let patch_file = app
        .resource_workspace
        .as_ref()
        .unwrap()
        .documents
        .get(patch_idx)
        .unwrap()
        .file_name
        .clone();
    let patch_path = root.join("patches").join(patch_file);
    let patch_disk_before = fs::read(&patch_path).unwrap();
    assert!(!tap_ctrl_key(&mut app, &mut app_input, Key::S));
    assert_eq!(fs::read(&patch_path).unwrap(), patch_disk_before);

    app.open_resource_document(boss_idx).unwrap();
    app.state.project.tempo_bpm = -10.0;
    let music_disk_before = fs::read(&boss_path).unwrap();
    assert!(!tap_ctrl_key(&mut app, &mut app_input, Key::S));
    assert_eq!(fs::read(&boss_path).unwrap(), music_disk_before);

    app.open_resource_document(pad_sfx_idx).unwrap();
    app.state.sfx.resource.frequency = -999.0;
    assert_scene_finite(&app, &font);
    app.state.sfx.resource.frequency = 880.0;

    app.state.handle_action(EditorAction::SelectPanel(0));
    app.state.resource_browser = true;
    app.refresh_resource_ui_cache();
    let total_rows = app.state.row_count();
    for sel in [0, total_rows / 2, total_rows - 1] {
        app.state.selected_row = sel;
        assert_scene_finite(&app, &font);
    }

    let mut fresh = EditorApp::new(false).unwrap();
    assert_eq!(fresh.state.panel, EditorPanel::Overview);
    assert!(!tap_key(&mut fresh, &mut input, Key::O));
    assert!(fresh.state.resource_browser);
    assert_eq!(fresh.state.row_count(), RESOURCE_BROWSER_ACTION_ROWS);
    assert!(fresh.state.status.contains("--project"));
    assert_scene_finite(&fresh, &font);
}

#[test]
fn overview_row_15_opens_browser_and_grid_r_without_ctrl_toggles_note() {
    let mut app = EditorApp::new(false).unwrap();
    assert_eq!(app.state.panel, EditorPanel::Overview);
    app.state.selected_row = 15;
    app.handle_action(EditorAction::Increase).unwrap();
    assert!(app.state.resource_browser);
    app.handle_action(EditorAction::NextPanel).unwrap();
    assert!(!app.state.resource_browser);
    assert_eq!(app.state.panel, EditorPanel::Patches);

    let mut input = Input::new();
    app.state.panel = EditorPanel::Sequencer;
    app.state.sequencer_focus = SequencerFocus::Grid;
    let loop_ticks = app.state.project.current_pattern_ref().loop_ticks;
    let free_tick = (0..loop_ticks)
        .find(|&t| app.state.project.find_note_at(0, t).is_none())
        .unwrap();
    app.state.cursor_track = 0;
    app.state.cursor_tick = free_tick;
    let before = app.state.project.patterns[0].notes_by_track[0].len();
    input.set_key(Key::R, true);
    let snap = input.snapshot();
    assert!(!app.handle_input(&snap).unwrap());
    input.set_key(Key::R, false);
    input.snapshot();
    assert_eq!(
        app.state.project.patterns[0].notes_by_track[0].len(),
        before + 1
    );
    assert_eq!(input.snapshot().key(Key::S), ButtonState::Released);
}
