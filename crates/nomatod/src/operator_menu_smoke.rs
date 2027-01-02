use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::application::NomatodApplication;
use nomatod::campaign_flow::CampaignState;
use nomatod::save::SaveStore;
use serde_json::{Map, json};
use syringa_p::app::{Frame, Game, PlatformEvent, WindowAction, WindowState, run_game};
use syringa_p::input::{Input, InputSnapshot, Key};
use syringa_p::time::Tick;

const FRAME_BUDGET_MS: f64 = 1000.0 / 60.0;

#[derive(Debug, Default, Clone, Copy)]
struct CpuTiming {
    frames: u64,
    total_ns: u64,
    max_ns: u64,
}

impl CpuTiming {
    fn record(&mut self, elapsed_ns: u64) {
        self.frames += 1;
        self.total_ns += elapsed_ns;
        self.max_ns = self.max_ns.max(elapsed_ns);
    }

    fn mean_ms(self) -> f64 {
        self.total_ns as f64 / self.frames.max(1) as f64 / 1.0e6
    }

    fn max_ms(self) -> f64 {
        self.max_ns as f64 / 1.0e6
    }

    fn json(self) -> serde_json::Value {
        json!({
            "frames": self.frames,
            "mean_ms": self.mean_ms(),
            "max_ms": self.max_ms(),
        })
    }
}

#[derive(Default)]
struct SmokeStatus {
    presented: u32,
    selected: bool,
    failed: bool,
    updates: CpuTiming,
    renders: CpuTiming,
    updates_by_state: BTreeMap<&'static str, CpuTiming>,
    renders_by_state: BTreeMap<&'static str, CpuTiming>,
    first_underrun_update: Option<u32>,
}

struct OperatorMenuSmoke {
    application: NomatodApplication,
    updates: u32,
    status: Rc<RefCell<SmokeStatus>>,
}

fn state_name(state: CampaignState) -> &'static str {
    match state {
        CampaignState::MainMenu => "main_menu",
        CampaignState::LevelSelect => "level_select",
        CampaignState::OperatorSelect => "operator_select",
        CampaignState::Equipment => "equipment",
        CampaignState::Briefing => "briefing",
        CampaignState::Playing => "playing",
        CampaignState::Paused => "paused",
        CampaignState::Dead => "dead",
        CampaignState::Results => "results",
        CampaignState::CampaignComplete => "campaign_complete",
    }
}

impl Game for OperatorMenuSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        self.updates += 1;
        let mut input = Input::new();
        if (3..=6).contains(&self.updates) {
            input.set_key(Key::Enter, self.updates % 2 == 1);
        } else if (7..=22).contains(&self.updates) {
            input.set_key(Key::ArrowRight, self.updates % 2 == 0);
        } else if (60..=76).contains(&self.updates) {
            input.set_key(Key::ArrowLeft, self.updates % 2 == 0);
        }
        let started = std::time::Instant::now();
        let action = self.application.update(Tick(0), &input.snapshot());
        let elapsed = started.elapsed().as_nanos() as u64;
        let state = self.application.menu_state();
        let mut status = self.status.borrow_mut();
        status.updates.record(elapsed);
        status
            .updates_by_state
            .entry(state_name(state))
            .or_default()
            .record(elapsed);
        if state == CampaignState::OperatorSelect {
            status.selected = true;
        }
        if status.first_underrun_update.is_none()
            && let Some(output) = self.application.native_audio_snapshot()
        {
            let underruns = output.callback_stats.pcm_underrun_samples;
            if underruns > 0 {
                status.first_underrun_update = Some(self.updates);
                println!(
                    "First underrun: update={}, state={state:?}, samples={}, queued={}",
                    self.updates, underruns, output.queued_samples
                );
            }
        }
        action
    }

    fn render(&mut self, interpolation: f32, frame: &mut Frame) -> WindowAction {
        let state = self.application.menu_state();
        let started = std::time::Instant::now();
        let action = self.application.render(interpolation, frame);
        let elapsed = started.elapsed().as_nanos() as u64;
        let mut status = self.status.borrow_mut();
        status.renders.record(elapsed);
        status
            .renders_by_state
            .entry(state_name(state))
            .or_default()
            .record(elapsed);
        action
    }

    fn event(&mut self, event: PlatformEvent, state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            self.status.borrow_mut().presented += 1;
        }
        if self.status.borrow().presented >= 120 {
            let Some(output) = self.application.native_audio_snapshot() else {
                self.status.borrow_mut().failed = true;
                return WindowAction::Exit;
            };
            let stats = output.callback_stats;
            let pump_errors = self.application.pump_queue_errors();
            println!(
                "Operator menu native: underrun samples={}, rebuffer={}, budget overruns={}, stream errors={}, pump errors={}",
                stats.pcm_underrun_samples,
                stats.pcm_rebuffer_count,
                output.callback_budget_overruns,
                output.stream_errors,
                pump_errors
            );
            let performance = self.application.menu_performance_stats();
            let operator_mean = self
                .status
                .borrow()
                .renders_by_state
                .get("operator_select")
                .copied()
                .unwrap_or_default()
                .mean_ms();
            {
                let status = self.status.borrow();
                println!(
                    "Operator menu CPU: update mean/max={:.2}/{:.2} ms, render mean/max={:.2}/{:.2} ms",
                    status.updates.mean_ms(),
                    status.updates.max_ms(),
                    status.renders.mean_ms(),
                    status.renders.max_ms()
                );
                for state in ["main_menu", "level_select", "operator_select"] {
                    if let Some(timing) = status.renders_by_state.get(state) {
                        println!(
                            "Render {state}: frames={}, mean/max={:.2}/{:.2} ms",
                            timing.frames,
                            timing.mean_ms(),
                            timing.max_ms()
                        );
                    }
                }
            }
            println!(
                "Operator menu mesh cache: hits={}, misses={}, fully reused frames={}, updates={}",
                performance.cache_hits,
                performance.cache_misses,
                performance.reused_frames,
                self.updates
            );
            println!(
                "Operator menu glyph cache: hits={}, misses={}; command cache: hits={}, misses={}; scene builds={}, tessellation mean={:.2} ms",
                performance.glyph_cache_hits,
                performance.glyph_cache_misses,
                performance.command_cache_hits,
                performance.command_cache_misses,
                performance.scene_builds,
                performance.tessellation_total_ns as f64
                    / performance.cache_misses.max(1) as f64
                    / 1.0e6
            );
            let report_path = write_report(
                &self.status.borrow(),
                self.updates,
                performance,
                stats.pcm_underrun_samples,
                stats.pcm_rebuffer_count,
                output.callback_budget_overruns,
                output.stream_errors,
                pump_errors,
            );
            if let Err(error) = report_path {
                eprintln!("Operator menu report failed: {error}");
                self.status.borrow_mut().failed = true;
            } else if let Ok(path) = report_path {
                println!("Operator menu report: {}", path.display());
            }
            let screens_covered = ["main_menu", "level_select", "operator_select"]
                .into_iter()
                .all(|state| self.status.borrow().renders_by_state.contains_key(state));
            let mut status = self.status.borrow_mut();
            status.failed |= !screens_covered
                || stats.pcm_underrun_samples != 0
                || stats.pcm_rebuffer_count != 0
                || output.callback_budget_overruns != 0
                || output.stream_errors != 0
                || pump_errors != 0
                || performance.reused_frames == 0
                || performance.glyph_cache_hits == 0
                || performance.command_cache_hits == 0
                || operator_mean > FRAME_BUDGET_MS;
            return WindowAction::Exit;
        }
        let action = self.application.event(event, state);
        if matches!(event, PlatformEvent::Created | PlatformEvent::Resumed) {
            return WindowAction::FocusWindow;
        }
        action
    }
}

#[allow(clippy::too_many_arguments)]
fn write_report(
    status: &SmokeStatus,
    updates: u32,
    performance: nomatod::application::MenuPerformanceStats,
    underrun_samples: u64,
    rebuffer_count: u64,
    budget_overruns: u64,
    stream_errors: u64,
    pump_errors: u64,
) -> Result<PathBuf, String> {
    fn timings_json(timings: &BTreeMap<&'static str, CpuTiming>) -> serde_json::Value {
        serde_json::Value::Object(
            timings
                .iter()
                .map(|(name, timing)| ((*name).to_owned(), timing.json()))
                .collect::<Map<_, _>>(),
        )
    }
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let directory = PathBuf::from("target/visual-diagnostics/operator-menu-smoke");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let path = directory.join(format!("{profile}.json"));
    let report = json!({
        "schema_version": 1,
        "profile": profile,
        "presented_frames": status.presented,
        "fixed_updates": updates,
        "update": status.updates.json(),
        "render": status.renders.json(),
        "update_by_state": timings_json(&status.updates_by_state),
        "render_by_state": timings_json(&status.renders_by_state),
        "operator_render_within_60fps": status.renders_by_state.get("operator_select").copied().unwrap_or_default().mean_ms() <= FRAME_BUDGET_MS,
        "mesh_cache": {
            "hits": performance.cache_hits,
            "misses": performance.cache_misses,
            "fully_reused_frames": performance.reused_frames,
        },
        "glyph_cache": {
            "hits": performance.glyph_cache_hits,
            "misses": performance.glyph_cache_misses,
        },
        "command_cache": {
            "hits": performance.command_cache_hits,
            "misses": performance.command_cache_misses,
        },
        "scene_builds": performance.scene_builds,
        "scene_build_mean_ms": performance.scene_build_total_ns as f64 / performance.scene_builds.max(1) as f64 / 1.0e6,
        "tessellation_mean_ms": performance.tessellation_total_ns as f64 / performance.cache_misses.max(1) as f64 / 1.0e6,
        "audio_pump_mean_ms": performance.audio_pump_total_ns as f64 / status.renders.frames.max(1) as f64 / 1.0e6,
        "audio": {
            "underrun_samples": underrun_samples,
            "rebuffer_count": rebuffer_count,
            "budget_overruns": budget_overruns,
            "stream_errors": stream_errors,
            "pump_errors": pump_errors,
        },
    });
    let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n";
    std::fs::write(&path, json).map_err(|error| error.to_string())?;
    Ok(path)
}

pub fn run() -> ExitCode {
    let save_root = PathBuf::from("target/verification/operator-menu-smoke-save");
    let _ = std::fs::remove_dir_all(&save_root);
    let application = match NomatodApplication::with_save_store(SaveStore::new(save_root)) {
        Ok(application) => application,
        Err(error) => {
            eprintln!("Operator menu smoke init failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let status = Rc::new(RefCell::new(SmokeStatus::default()));
    let game = OperatorMenuSmoke {
        application,
        updates: 0,
        status: Rc::clone(&status),
    };
    let config = syringa_p::app::EngineConfig {
        clock: syringa_p::time::FixedClockConfig {
            max_steps_per_frame: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    if let Err(error) = run_game(config, game) {
        eprintln!("Operator menu smoke failed: {error}");
        return ExitCode::FAILURE;
    }
    let status = status.borrow();
    if !status.selected || status.failed || status.presented < 120 {
        eprintln!(
            "Operator menu smoke failed: selected={}, presented={}, native_errors={}",
            status.selected, status.presented, status.failed
        );
        return ExitCode::FAILURE;
    }
    println!(
        "Operator menu smoke passed: operator selection and navigation, {} presented frames",
        status.presented
    );
    ExitCode::SUCCESS
}
