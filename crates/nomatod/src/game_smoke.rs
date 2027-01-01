use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::input::InputSnapshot;
use syringa_p::time::{FixedClockConfig, Tick};

#[derive(Default)]
struct SmokeStats {
    stage: u8,
    renders: u32,
    updates: u64,
    paused_updates: u64,
    resumed_updates: u64,
    paused_renders: u32,
    resume_renders: u32,
    pause_observed: bool,
    paused: bool,
    restore_requested: bool,
    resume_rendered: bool,
    no_catch_up: bool,
    interpolation_invalid: bool,
    update_during_pause: bool,
}

struct SmokeGame {
    stats: Rc<RefCell<SmokeStats>>,
}

impl Game for SmokeGame {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let mut stats = self.stats.borrow_mut();
        if stats.paused {
            stats.update_during_pause = true;
        }
        stats.updates += 1;
        WindowAction::Continue
    }

    fn render(&mut self, interpolation: f32, _frame: &mut Frame) -> WindowAction {
        let mut stats = self.stats.borrow_mut();
        if !interpolation.is_finite() || !(0.0..1.0).contains(&interpolation) {
            stats.interpolation_invalid = true;
        }
        stats.renders += 1;
        if stats.renders >= 600 {
            return WindowAction::Exit;
        }
        match stats.stage {
            0 if stats.renders >= 3 => {
                stats.stage = 1;
                WindowAction::SetMinimized(true)
            }
            2 => {
                stats.paused_renders += 1;
                if stats.paused_renders >= 5 && !stats.restore_requested {
                    stats.restore_requested = true;
                    WindowAction::SetMinimized(false)
                } else {
                    WindowAction::Continue
                }
            }
            3 => {
                if !stats.resume_rendered {
                    stats.resume_rendered = true;
                    stats.no_catch_up = stats.updates - stats.resumed_updates <= 1;
                }
                stats.resume_renders += 1;
                if stats.no_catch_up
                    && stats.updates > stats.resumed_updates
                    && stats.resume_renders >= 3
                {
                    WindowAction::Exit
                } else {
                    WindowAction::Continue
                }
            }
            _ => WindowAction::Continue,
        }
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        let mut stats = self.stats.borrow_mut();
        match event {
            PlatformEvent::FocusChanged(false) if stats.stage == 1 => {
                stats.stage = 2;
                stats.paused = true;
                stats.pause_observed = true;
                stats.paused_updates = stats.updates;
            }
            PlatformEvent::FocusChanged(true) if stats.stage == 2 && stats.restore_requested => {
                stats.stage = 3;
                stats.paused = false;
                stats.resumed_updates = stats.updates;
            }
            PlatformEvent::Resized(size)
                if stats.stage == 2
                    && stats.restore_requested
                    && size.width > 0
                    && size.height > 0 =>
            {
                return WindowAction::FocusWindow;
            }
            _ => {}
        }
        WindowAction::Continue
    }
}

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let game = SmokeGame {
        stats: Rc::clone(&stats),
    };
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod game smoke".to_owned(),
            ..WindowConfig::default()
        },
        clock: FixedClockConfig {
            fixed_step: Duration::from_millis(20),
            max_frame_time: Duration::from_millis(20),
            max_steps_per_frame: 2,
        },
        screenshot_directory: None,
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    let passed = stats.pause_observed
        && stats.resume_rendered
        && stats.no_catch_up
        && !stats.interpolation_invalid
        && !stats.update_during_pause
        && stats.updates > stats.paused_updates
        && stats.paused_updates == stats.resumed_updates;
    match result {
        Ok(()) if passed => {
            println!(
                "Game smoke passed: {} fixed ticks, pause/resume without catch-up",
                stats.updates
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!(
                "Game smoke invariant failed at stage {}: updates={}, paused_updates={}",
                stats.stage, stats.updates, stats.paused_updates
            );
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
