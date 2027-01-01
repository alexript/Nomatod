use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::application::NomatodApplication;
use nomatod::campaign_flow::CampaignState;
use nomatod::save::SaveStore;
use syringa_p::app::{Frame, Game, PlatformEvent, WindowAction, WindowState, run_game};
use syringa_p::input::{Input, InputSnapshot, Key};
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStatus {
    presented: u32,
    selected: bool,
    failed: bool,
    update_total_ns: u64,
    update_max_ns: u64,
    render_total_ns: u64,
    render_max_ns: u64,
    first_underrun_update: Option<u32>,
}

struct OperatorMenuSmoke {
    application: NomatodApplication,
    updates: u32,
    status: Rc<RefCell<SmokeStatus>>,
}

impl Game for OperatorMenuSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        self.updates += 1;
        let mut input = Input::new();
        if self.updates <= 4 {
            input.set_key(Key::Enter, self.updates % 2 == 1);
        } else if self.updates <= 20 {
            input.set_key(Key::ArrowRight, self.updates % 2 == 0);
        }
        let started = std::time::Instant::now();
        let action = self.application.update(Tick(0), &input.snapshot());
        let mut status = self.status.borrow_mut();
        status.update_total_ns += started.elapsed().as_nanos() as u64;
        status.update_max_ns = status
            .update_max_ns
            .max(started.elapsed().as_nanos() as u64);
        if self.application.menu_state() == CampaignState::OperatorSelect {
            status.selected = true;
        }
        if status.first_underrun_update.is_none()
            && let Some(output) = self.application.native_output()
        {
            let underruns = output.callback_block_stats().pcm_underrun_samples;
            if underruns > 0 {
                status.first_underrun_update = Some(self.updates);
                println!(
                    "First underrun: update={}, state={:?}, samples={}, queued={}",
                    self.updates,
                    self.application.menu_state(),
                    underruns,
                    output.queued_samples()
                );
            }
        }
        action
    }

    fn render(&mut self, interpolation: f32, frame: &mut Frame) -> WindowAction {
        let started = std::time::Instant::now();
        let action = self.application.render(interpolation, frame);
        let mut status = self.status.borrow_mut();
        let elapsed = started.elapsed().as_nanos() as u64;
        status.render_total_ns += elapsed;
        status.render_max_ns = status.render_max_ns.max(elapsed);
        action
    }

    fn event(&mut self, event: PlatformEvent, state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            self.status.borrow_mut().presented += 1;
        }
        if self.status.borrow().presented >= 120 {
            let Some(output) = self.application.native_output() else {
                self.status.borrow_mut().failed = true;
                return WindowAction::Exit;
            };
            let stats = output.callback_block_stats();
            println!(
                "Operator menu native: underrun samples={}, rebuffer={}, budget overruns={}, stream errors={}, pump errors={}",
                stats.pcm_underrun_samples,
                stats.pcm_rebuffer_count,
                output.callback_budget_overruns(),
                output.stream_errors(),
                self.application.pump_queue_errors()
            );
            let status = self.status.borrow();
            println!(
                "Operator menu CPU: update mean/max={:.2}/{:.2} ms, render mean/max={:.2}/{:.2} ms",
                status.update_total_ns as f64 / self.updates.max(1) as f64 / 1.0e6,
                status.update_max_ns as f64 / 1.0e6,
                status.render_total_ns as f64 / status.presented.max(1) as f64 / 1.0e6,
                status.render_max_ns as f64 / 1.0e6
            );
            drop(status);
            let (cache_hits, cache_misses) = self.application.menu_cache_stats();
            println!(
                "Operator menu mesh cache: hits={cache_hits}, misses={cache_misses}, updates={}",
                self.updates
            );
            self.status.borrow_mut().failed |= stats.pcm_underrun_samples != 0
                || output.stream_errors() != 0
                || self.application.pump_queue_errors() != 0;
            return WindowAction::Exit;
        }
        let action = self.application.event(event, state);
        if matches!(event, PlatformEvent::Created | PlatformEvent::Resumed) {
            return WindowAction::FocusWindow;
        }
        action
    }
}

pub fn run() -> ExitCode {
    let save_root = std::path::PathBuf::from("target/verification/operator-menu-smoke-save");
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
