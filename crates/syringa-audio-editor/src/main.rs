use std::cell::RefCell;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use serde::Serialize;

use syringa_audio_editor::acceptance::{default_editor_output_dir, run_editor_acceptance_scenario};
use syringa_audio_editor::pointer_smoke::PointerSmoke;
use syringa_audio_editor::{
    EDITOR_CLI_USAGE, EditorAction, EditorApp, EditorPanel, EditorRunMode, LiveRenderChunk,
    NativeLiveSnapshot, OverviewGraphPage, PatchInspectorScope, PatchParam, ResourceBrowserItem,
    ResourceE2eOptions, ResourceKind, ResourceWorkspace, parse_editor_cli,
    run_resource_e2e_verification, run_resource_smoke,
};
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::audio::{AudioWorkerStatsSnapshot, CallbackBlockStats, OutputMetricsSnapshot};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

#[derive(Default)]
struct OverviewSmokeState {
    started: Option<Instant>,
    presented_frames: u32,
    steady_started: Option<Instant>,
    steady_consumed_samples: u64,
    last_consumed_samples: u64,
    last_consumption_observed: Option<Instant>,
    last_produced_samples: u64,
    snapshot_updates: u64,
    repeated_production_frames: u64,
    latest: Option<NativeLiveSnapshot>,
    worker_stats: Option<AudioWorkerStatsSnapshot>,
}

impl OverviewSmokeState {
    fn record(&mut self, app: &EditorApp) {
        let Some(snapshot) = app.native_live_snapshot() else {
            return;
        };
        if self
            .latest
            .as_ref()
            .is_some_and(|previous| previous.sequence == snapshot.sequence)
        {
            return;
        }
        if self.started.is_none() {
            self.started = Some(Instant::now());
        }
        let consumed_samples = snapshot.callback_stats.pcm_consumed_samples;
        if consumed_samples > self.last_consumed_samples {
            let now = Instant::now();
            if self.steady_started.is_none() {
                self.steady_started = Some(now);
                self.steady_consumed_samples = consumed_samples;
            }
            self.last_consumption_observed = Some(now);
            self.last_consumed_samples = consumed_samples;
        }
        self.snapshot_updates = self.snapshot_updates.saturating_add(1);
        if snapshot.chunk.is_some()
            && self.last_produced_samples != 0
            && snapshot.music_total_samples <= self.last_produced_samples
        {
            self.repeated_production_frames = self
                .repeated_production_frames
                .saturating_add(snapshot.chunk.as_ref().map_or(0, LiveRenderChunk::frames) as u64);
        }
        self.last_produced_samples = snapshot.music_total_samples;
        self.latest = Some(snapshot.clone());
        self.worker_stats = app.native_worker_stats();
    }
}

#[derive(Debug, Serialize)]
struct OverviewAudioSmokeReport {
    presented_frames: u32,
    wall_seconds: f64,
    played_seconds: f64,
    wall_played_error_seconds: f64,
    sample_rate: u32,
    produced_frames: u64,
    consumed_frames: u64,
    queued_frames: usize,
    pcm_accounting_error_frames: u64,
    position_ticks: u32,
    position_seconds: f64,
    expected_position_seconds: f64,
    snapshot_updates: u64,
    latest_sequence: u64,
    repeated_production_frames: u64,
    snapshot_channel_capacity: usize,
    callback_stats: CallbackBlockStats,
    output_metrics: OutputMetricsSnapshot,
    worker_stats: AudioWorkerStatsSnapshot,
}

struct EditorWindow {
    app: EditorApp,
    font: VectorFont<'static>,
    frames_remaining: Option<u32>,
    smoke_updates: u32,
    overview: Option<Rc<RefCell<OverviewSmokeState>>>,
    pointer: Option<Rc<RefCell<PointerSmoke>>>,
}

impl Game for EditorWindow {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        let overview_autostart = self
            .overview
            .as_ref()
            .is_some_and(|state| state.borrow().started.is_none());
        if overview_autostart && !self.app.live.transport.is_playing() {
            self.app.transport_play_pause();
        }
        self.app.tick_live();
        if let Some(overview) = &self.overview {
            overview.borrow_mut().record(&self.app);
        }
        if let Some(pointer) = &self.pointer {
            let result = pointer.borrow_mut().update(&mut self.app);
            return match result {
                Ok(true) => WindowAction::Exit,
                Ok(false) => WindowAction::Continue,
                Err(error) => {
                    eprintln!("Pointer smoke operation failed: {error}");
                    WindowAction::Exit
                }
            };
        }
        if self.frames_remaining.is_some() && self.overview.is_none() {
            let panel_index = match self.smoke_updates {
                0..=5 => 0_usize,
                6..=11 => 2,
                12..=17 => 1,
                18..=23 => 3,
                24..=29 => 4,
                _ => 5,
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
        self.app.draw_pointer_cursor(frame.scene_mut());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, state: &WindowState) -> WindowAction {
        if matches!(
            event,
            PlatformEvent::Created | PlatformEvent::Resumed | PlatformEvent::Resized(_)
        ) {
            self.app
                .set_pointer_viewport(state.size.width, state.size.height);
        }
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            PlatformEvent::FramePresented => {
                if let Some(overview) = &self.overview {
                    overview.borrow_mut().presented_frames += 1;
                }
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

fn write_overview_report(
    state: &OverviewSmokeState,
    expected_frames: u32,
) -> Result<PathBuf, String> {
    let presented_frames = state.presented_frames;
    if presented_frames != expected_frames {
        return Err(format!(
            "Overview smoke presented {presented_frames} frames instead of {expected_frames}"
        ));
    }
    let latest = state
        .latest
        .as_ref()
        .ok_or("missing latest native snapshot")?;
    let worker_stats = state.worker_stats.ok_or("missing audio worker stats")?;
    let sample_rate = latest.output_info.sample_rate.max(1);
    let channels = f64::from(latest.output_info.channels.max(1));
    let rate = f64::from(sample_rate);
    let steady_started = state
        .steady_started
        .ok_or("native callback did not consume PCM")?;
    let last_consumption = state
        .last_consumption_observed
        .ok_or("missing last PCM consumption observation")?;
    let played_seconds =
        (state.last_consumed_samples - state.steady_consumed_samples) as f64 / channels / rate;
    let wall_seconds = last_consumption
        .duration_since(steady_started)
        .as_secs_f64();
    let expected_position_seconds = latest.music_total_samples as f64 / rate;
    let consumed_frames = latest.callback_stats.pcm_consumed_frames;
    let queued_frames = latest.queued_samples / channels as usize;
    let pcm_accounting_error_frames = latest
        .music_total_samples
        .abs_diff(consumed_frames.saturating_add(queued_frames as u64));
    let report = OverviewAudioSmokeReport {
        presented_frames,
        wall_seconds,
        played_seconds,
        wall_played_error_seconds: (played_seconds - wall_seconds).abs(),
        sample_rate,
        produced_frames: latest.music_total_samples,
        consumed_frames,
        queued_frames,
        pcm_accounting_error_frames,
        position_ticks: latest.position_ticks,
        position_seconds: latest.position.position_seconds,
        expected_position_seconds,
        snapshot_updates: state.snapshot_updates,
        latest_sequence: latest.sequence,
        repeated_production_frames: state.repeated_production_frames,
        snapshot_channel_capacity: 1,
        callback_stats: latest.callback_stats,
        output_metrics: latest.output_metrics,
        worker_stats,
    };
    let out_dir = PathBuf::from("target/audio-diagnostics/overview-worker");
    std::fs::create_dir_all(&out_dir).map_err(|error| error.to_string())?;
    let path = out_dir.join("native_overview_smoke.json");
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    if report.callback_stats.pcm_underrun_samples != 0
        || report.callback_stats.pcm_rebuffer_count != 0
        || report.output_metrics.stream_errors != 0
        || latest.pump_queue_errors != 0
        || report.repeated_production_frames != 0
        || report.pcm_accounting_error_frames > report.callback_stats.max_frames as u64
    {
        return Err(format!("Overview native audio defects: {report:?}"));
    }
    if report.wall_seconds < 1.0 {
        return Err("Overview steady-state audio interval is too short".to_owned());
    }
    if report.wall_played_error_seconds >= 0.25 {
        return Err(format!(
            "Overview audio tempo drift: played={played_seconds:.3}s wall={wall_seconds:.3}s"
        ));
    }
    if (report.position_seconds - report.expected_position_seconds).abs() > 1.0 / rate {
        return Err("Overview musical position diverged from rendered samples".to_owned());
    }
    if report.snapshot_updates == 0 || report.worker_stats.pump_calls == 0 {
        return Err("Overview worker did not publish production snapshots".to_owned());
    }
    println!(
        "Overview audio smoke passed: {presented_frames} frames, played={played_seconds:.3}s wall={wall_seconds:.3}s, underruns=0 repeats=0, snapshots={}, coalesced={}, report={}",
        report.snapshot_updates,
        report.worker_stats.snapshots_coalesced,
        path.display()
    );
    Ok(path)
}

fn run_editor(
    window_smoke: bool,
    overview_audio_smoke: bool,
    pointer_smoke: bool,
    project_dir: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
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
    let smoke_frames: u32 = if overview_audio_smoke {
        120
    } else if window_smoke {
        36
    } else {
        24
    };
    let overview =
        overview_audio_smoke.then(|| Rc::new(RefCell::new(OverviewSmokeState::default())));
    let pointer = pointer_smoke.then(|| Rc::new(RefCell::new(PointerSmoke::new(&mut app))));
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: if pointer_smoke {
                    "syringa-p audio editor (pointer smoke)".to_owned()
                } else if overview_audio_smoke {
                    "syringa-p audio editor (Overview audio smoke)".to_owned()
                } else if window_smoke {
                    "syringa-p audio editor (window smoke)".to_owned()
                } else {
                    "syringa-p Music & SFX Editor".to_owned()
                },
                size: WindowSize::new(1280, 720),
                cursor_visible: false,
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        EditorWindow {
            app,
            font,
            frames_remaining: (window_smoke || overview_audio_smoke).then_some(smoke_frames),
            smoke_updates: 0,
            overview: overview.clone(),
            pointer: pointer.clone(),
        },
    )
    .map_err(|error| error.to_string())?;
    if let Some(pointer) = pointer {
        let report = pointer.borrow().report();
        if let Some(parent) = report.report_path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(
            &report.report_path,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        if let Some(failure) = &report.failure {
            return Err(format!("Pointer smoke failed: {failure}").into());
        }
        if !report.native_audio_active {
            return Err("Pointer smoke requires native audio".into());
        }
        let stats = report.callback_stats.unwrap_or_default();
        let metrics = report.output_metrics.unwrap_or_default();
        let worker = report.worker_stats.unwrap_or_default();
        if stats.pcm_underrun_samples != 0
            || stats.pcm_rebuffer_count != 0
            || metrics.stream_errors != 0
            || worker.rejected_commands != 0
        {
            return Err(format!(
                "Pointer smoke audio errors: underrun={}, rebuffer={}, stream={}, rejected={}",
                stats.pcm_underrun_samples,
                stats.pcm_rebuffer_count,
                metrics.stream_errors,
                worker.rejected_commands
            )
            .into());
        }
        println!(
            "Pointer smoke passed: {} operations across all editor panels, report={}",
            report.operations.len(),
            report.report_path.display()
        );
    }
    if let Some(overview) = overview {
        write_overview_report(&overview.borrow(), smoke_frames)?;
    }
    if window_smoke {
        println!(
            "Editor window smoke passed: opened window, presented {smoke_frames} vector text frames across 6 panels, test note peak={peak:.3} (native_audio={native})"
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
    for (width, height) in [(1280, 720), (1920, 1080)] {
        run_ui_snapshot_size(dir, width, height)?;
    }
    Ok(())
}

fn run_ui_snapshot_size(dir: &Path, width: u32, height: u32) -> Result<(), String> {
    let out_dir = PathBuf::from(dir).join(format!("{width}x{height}"));
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&out_dir).map_err(|error| error.to_string())?;
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    let mut app = EditorApp::new(false)?;
    app.transport_play_pause();
    for _ in 0..6 {
        app.advance_live(0.1);
    }
    app.refresh_visualizations();

    let plan: [(&str, EditorPanel); 10] = [
        ("01_overview.png", EditorPanel::Overview),
        ("02_patches.png", EditorPanel::Patches),
        ("03_sequencer.png", EditorPanel::Sequencer),
        ("04_effects_mixer.png", EditorPanel::EffectsMixer),
        ("05_sfx_voices.png", EditorPanel::SfxVoices),
        ("06_capabilities.png", EditorPanel::Capabilities),
        ("07_overview_tracks_fx.png", EditorPanel::Overview),
        ("08_patches_global.png", EditorPanel::Patches),
        ("09_resource_empty.png", EditorPanel::Overview),
        ("10_resource_error.png", EditorPanel::Overview),
    ];

    let mut renderer =
        OffscreenSceneRenderer::new(width, height).map_err(|error| error.to_string())?;
    for (index, (file_name, panel)) in plan.iter().enumerate() {
        app.state.panel = *panel;
        app.state.sequencer_focus = syringa_audio_editor::SequencerFocus::Params;
        app.state.selected_row = 0;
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
            8 => {
                app.state.resource_browser = true;
                app.state.resource_browser_workspace_loaded = false;
                app.state.resource_browser_items.clear();
                app.state.status = "No resource workspace loaded".to_owned();
            }
            9 => {
                app.state.resource_browser = true;
                app.state.resource_browser_workspace_loaded = true;
                app.state.resource_browser_items = vec![ResourceBrowserItem {
                    kind: ResourceKind::Music,
                    file_name: "music/level_with_a_very_long_resource_name.json".to_owned(),
                    id: "music.long_resource_name_for_layout".to_owned(),
                    dirty: true,
                    validation_errors: vec!["tracks[0].notes[0]: invalid timing".to_owned()],
                }];
                app.state.last_resource_errors = vec![
                    "music/level_with_a_very_long_resource_name.json: tracks[0].notes[0]: invalid timing"
                        .to_owned(),
                ];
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
                viewport: VectorPoint::new(width as f32, height as f32),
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
        EditorRunMode::WindowSmoke => {
            match run_editor(true, false, false, options.project_dir.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Editor window smoke failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        EditorRunMode::PointerSmoke => {
            match run_editor(false, false, true, options.project_dir.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Pointer smoke failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        EditorRunMode::OverviewAudioSmoke => {
            match run_editor(false, true, false, options.project_dir.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Overview audio smoke failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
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
        EditorRunMode::Interactive => {
            match run_editor(false, false, false, options.project_dir.as_deref()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Editor failed: {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
