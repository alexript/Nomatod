use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use syringa_audio_editor::acceptance::{default_editor_output_dir, run_editor_acceptance_scenario};
use syringa_audio_editor::{
    EDITOR_CLI_USAGE, EditorAction, EditorApp, EditorPanel, EditorRunMode, OverviewGraphPage,
    PatchInspectorScope, PatchParam, ResourceE2eOptions, ResourceWorkspace, parse_editor_cli,
    run_resource_e2e_verification, run_resource_smoke,
};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

struct EditorWindow {
    app: EditorApp,
    font: VectorFont<'static>,
    frames_remaining: Option<u32>,
    smoke_updates: u32,
}

impl Game for EditorWindow {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        self.app.tick_live();
        if self.frames_remaining.is_some() {
            let panel_index = match self.smoke_updates {
                0..=5 => 0_usize,
                6..=11 => 2,
                12..=17 => 1,
                _ => 3,
            };
            self.app
                .state
                .handle_action(EditorAction::SelectPanel(panel_index));
            self.smoke_updates = self.smoke_updates.saturating_add(1);
        }
        match self.app.handle_input(input) {
            Ok(true) => WindowAction::Exit,
            Ok(false) => WindowAction::Continue,
            Err(error) => {
                eprintln!("Editor input handling failed: {error}");
                WindowAction::Exit
            }
        }
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        self.app.draw(&self.font, frame.scene_mut());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            PlatformEvent::FramePresented => {
                if let Some(remaining) = &mut self.frames_remaining {
                    *remaining = remaining.saturating_sub(1);
                    if *remaining == 0 {
                        return WindowAction::Exit;
                    }
                }
                WindowAction::Continue
            }
            _ => WindowAction::Continue,
        }
    }
}

fn run_editor(window_smoke: bool, project_dir: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let font = VectorFont::roboto().map_err(|error| error.to_string())?;
    let mut app = EditorApp::new(true).map_err(|error| error.to_string())?;
    if let Some(dir) = project_dir {
        let workspace = ResourceWorkspace::open(dir)
            .map_err(|error| format!("Failed to open --project {}: {error}", dir.display()))?;
        app.set_resource_workspace(workspace);
    }
    if window_smoke {
        app.transport_play_pause();
    }
    let peak = app.last_peak;
    let native = app.native_audio_active;
    let smoke_frames: u32 = 24;
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: if window_smoke {
                    "syringa-p audio editor (window smoke)".to_owned()
                } else {
                    "syringa-p Music & SFX Editor".to_owned()
                },
                size: WindowSize::new(1280, 720),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        EditorWindow {
            app,
            font,
            frames_remaining: if window_smoke {
                Some(smoke_frames)
            } else {
                None
            },
            smoke_updates: 0,
        },
    )
    .map_err(|error| error.to_string())?;
    if window_smoke {
        println!(
            "Editor window smoke passed: opened window, presented {smoke_frames} vector text frames across 4 panels, test note peak={peak:.3} (native_audio={native})"
        );
    }
    Ok(())
}

fn run_scenario_smoke() -> Result<(), String> {
    let mut app = EditorApp::new(false)?;
    let out_dir = default_editor_output_dir("scenario-smoke");
    let report = run_editor_acceptance_scenario(&mut app, &out_dir, true)?;
    if report.tracks_configured != 8 || report.distinct_track_patches < 8 {
        return Err("expected 8 tracks with 8 distinct patches".to_owned());
    }
    if !report.sfx_triggered_over_music || !report.music_continued_during_sfx {
        return Err("SFX over music checks failed".to_owned());
    }
    println!(
        "Editor scenario smoke passed: {} tracks ({} distinct patches), loop peak {:.3}, max active voices {}, spectrogram {} bins (peak {:.1} dB), SFX over music ok, WAV/SVG/PNG exported to {} (wav peak {:.3})",
        report.tracks_configured,
        report.distinct_track_patches,
        report.loop_peak,
        report.max_active_voices_observed,
        report.spectrogram_time_bins,
        report.spectrogram_peak_db,
        out_dir.display(),
        report.wav_peak,
    );
    Ok(())
}

fn run_ui_snapshot(dir: &Path) -> Result<(), String> {
    let out_dir = PathBuf::from(dir);
    std::fs::create_dir_all(&out_dir).map_err(|error| error.to_string())?;
    let font = VectorFont::roboto().map_err(|error| error.to_string())?;
    let mut app = EditorApp::new(false)?;
    app.transport_play_pause();
    for _ in 0..6 {
        app.advance_live(0.1);
    }
    app.refresh_visualizations();

    let plan: [(&str, EditorPanel); 8] = [
        ("01_overview.png", EditorPanel::Overview),
        ("02_patches.png", EditorPanel::Patches),
        ("03_sequencer.png", EditorPanel::Sequencer),
        ("04_effects_mixer.png", EditorPanel::EffectsMixer),
        ("05_sfx_voices.png", EditorPanel::SfxVoices),
        ("06_capabilities.png", EditorPanel::Capabilities),
        ("07_overview_tracks_fx.png", EditorPanel::Overview),
        ("08_patches_global.png", EditorPanel::Patches),
    ];

    let mut renderer = OffscreenSceneRenderer::new(1280, 720).map_err(|error| error.to_string())?;
    for (index, (file_name, panel)) in plan.iter().enumerate() {
        app.state.panel = *panel;
        app.state.sequencer_focus = syringa_audio_editor::SequencerFocus::Params;
        match index {
            0 => {
                app.state.graph_view.page = OverviewGraphPage::Signal;
                app.state.graph_view.mode = syringa_p::audio::viz::GraphViewMode::Live {
                    window_seconds: 0.5,
                };
                app.state.selected_row = 3;
            }
            1 => {
                app.state
                    .inspector
                    .set_scope(PatchInspectorScope::Operators);
                app.state.selected_row = 2;
            }
            2 => {
                app.state.sequencer_focus = syringa_audio_editor::SequencerFocus::Grid;
                app.state.cursor_track = 2;
                app.state.cursor_tick = 96;
                app.state.selected_row = 0;
            }
            3 => {
                app.state.selected_row = 1;
            }
            4 => {
                app.state.selected_row = 3;
            }
            5 => {
                app.state.capability_group = 0; // FmPatch: 13 items worst case
                app.state.selected_row = 4;
            }
            6 => {
                app.state.graph_view.page = OverviewGraphPage::TracksEffects;
                app.state.selected_row = 12;
            }
            _ => {
                app.state.inspector.set_scope(PatchInspectorScope::Global);
                app.state
                    .handle_action(EditorAction::FocusPatchParam(PatchParam::Velocity));
                let last = app.state.row_count().saturating_sub(1);
                app.state.selected_row = last;
            }
        }
        let mut scene = Scene::new(
            syringa_p::graphics::Color::rgba(0.035, 0.047, 0.075, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1280.0, 720.0),
                world_height: 12.0,
            },
        );
        app.draw(&font, &mut scene);
        let path = renderer
            .save_scene_png(&scene, out_dir.join(file_name))
            .map_err(|error| error.to_string())?;
        println!("Saved UI snapshot: {}", path.display());
    }
    drop(renderer);
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match parse_editor_cli(&arguments) {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };

    match options.mode {
        EditorRunMode::Help => {
            println!("{EDITOR_CLI_USAGE}");
            ExitCode::SUCCESS
        }
        EditorRunMode::Version => {
            println!(
                "syringa-audio-editor {} ({})",
                env!("CARGO_PKG_VERSION"),
                syringa_p::ENGINE_NAME
            );
            ExitCode::SUCCESS
        }
        EditorRunMode::WindowSmoke => match run_editor(true, options.project_dir.as_deref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor window smoke failed: {error}");
                ExitCode::FAILURE
            }
        },
        EditorRunMode::ScenarioSmoke => match run_scenario_smoke() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor scenario smoke failed: {error}");
                ExitCode::FAILURE
            }
        },
        EditorRunMode::UiSnapshot(dir) => match run_ui_snapshot(&dir) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor UI snapshot failed: {error}");
                ExitCode::FAILURE
            }
        },
        EditorRunMode::ResourceSmoke {
            out_dir,
            target_music_id,
            target_sfx_id,
        } => {
            match run_resource_smoke(
                options.project_dir.as_deref(),
                &out_dir,
                target_music_id.as_deref(),
                target_sfx_id.as_deref(),
            ) {
                Ok(report) => {
                    println!(
                        "Editor resource smoke passed: music={} changed={} peak={:.3} frames={}, sfx={} changed={} peak={:.3} frames={}, wav=[{}, {}], svg=[{}, {}], manifest={}",
                        report.music_id,
                        report.music_changed,
                        report.music_peak,
                        report.music_frames,
                        report.sfx_id,
                        report.sfx_changed,
                        report.sfx_peak,
                        report.sfx_frames,
                        report.music_wav.display(),
                        report.sfx_wav.display(),
                        report.music_svg.display(),
                        report.sfx_svg.display(),
                        report.manifest_path.display(),
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Editor resource smoke failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        EditorRunMode::ResourceE2eSmoke {
            out_dir,
            target_music_id,
            target_sfx_id,
        } => {
            let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let cache_target_dir = workspace_root
                .join("target")
                .join(syringa_audio_editor::resource_e2e::E2E_DEFAULT_CACHE_SUBDIR);
            let opts = ResourceE2eOptions {
                workspace_root,
                out_dir,
                cache_target_dir,
                music_id: target_music_id,
                sfx_id: target_sfx_id,
                skip_baseline_build: false,
            };
            match run_resource_e2e_verification(&opts) {
                Ok(report) => {
                    println!(
                        "Editor resource E2E smoke passed: music {} hash {}->{}, sfx {} hash {}->{}, music_max_diff_vs_saved={}, sfx_max_diff_vs_saved={}, cargo build game + --embedded-audio-smoke OK without content dir, png_exported={}, WAV and spectrograms in {}",
                        report.music_id,
                        report.baseline_music_hash,
                        report.edited_music_hash,
                        report.sfx_id,
                        report.baseline_sfx_hash,
                        report.edited_sfx_hash,
                        report.music_max_abs_diff_vs_saved,
                        report.sfx_max_abs_diff_vs_saved,
                        report.png_exported,
                        opts.out_dir.display(),
                    );
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("Editor resource E2E smoke failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        EditorRunMode::Interactive => match run_editor(false, options.project_dir.as_deref()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Editor failed: {error}");
                ExitCode::FAILURE
            }
        },
    }
}
