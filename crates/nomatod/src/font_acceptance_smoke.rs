use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::application::NomatodApplication;
use nomatod::campaign_flow::CampaignState;
use nomatod::content::Id;
use nomatod::health::DeathCause;
use nomatod::results::{ResultKind, ResultModel};
use nomatod::save::SaveStore;
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowState, run_game,
};
use syringa_p::input::{Input, Key};
use syringa_p::time::{FixedClockConfig, Tick};

#[derive(Default)]
struct Status {
    presented: u32,
    states: Vec<CampaignState>,
    failed: bool,
}

struct FontAcceptanceSmoke {
    application: NomatodApplication,
    updates: u32,
    status: Rc<RefCell<Status>>,
}

impl FontAcceptanceSmoke {
    fn scripted_key(update: u32) -> Option<(Key, bool)> {
        let key = match update {
            2 | 3 | 10 | 11 | 22 | 23 | 28 | 29 | 34 | 35 | 42 | 43 => Key::F12,
            4..=7 | 12..=17 => Key::Enter,
            24 | 25 | 36 | 37 => Key::Escape,
            30 | 31 | 38 | 39 => Key::F3,
            _ => return None,
        };
        Some((key, update % 2 == 0))
    }
}

impl Game for FontAcceptanceSmoke {
    fn update(&mut self, _tick: Tick, _input: &syringa_p::input::InputSnapshot) -> WindowAction {
        self.updates += 1;
        let mut input = Input::new();
        if let Some((key, down)) = Self::scripted_key(self.updates) {
            input.set_key(key, down);
        }
        let action = self.application.update(Tick(0), &input.snapshot());
        if self.updates == 38 {
            let model = ResultModel {
                kind: ResultKind::Death(DeathCause::Damage),
                title: "ui.death.title".to_owned(),
                detail: "ui.death.damage".to_owned(),
                attempt: 1,
                operator: Id("operator.arden".to_owned()),
                artifacts: Vec::new(),
            };
            if let Err(error) = self.application.show_result(model) {
                eprintln!("Font acceptance result transition failed: {error}");
                self.status.borrow_mut().failed = true;
                return WindowAction::Exit;
            }
        }
        let state = self.application.menu_state();
        let mut status = self.status.borrow_mut();
        if !status.states.contains(&state) {
            status.states.push(state);
        }
        if self.updates >= 60 || action == WindowAction::Exit {
            return WindowAction::Exit;
        }
        action
    }

    fn render(&mut self, interpolation: f32, frame: &mut Frame) -> WindowAction {
        self.application.render(interpolation, frame)
    }

    fn event(&mut self, event: PlatformEvent, state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            self.status.borrow_mut().presented += 1;
        }
        let action = self.application.event(event, state);
        if matches!(event, PlatformEvent::Created | PlatformEvent::Resumed) {
            return WindowAction::FocusWindow;
        }
        action
    }
}

pub fn run() -> ExitCode {
    let save_root = std::path::PathBuf::from("target/verification/font-acceptance-save");
    let _ = std::fs::remove_dir_all(&save_root);
    let screenshot_directory =
        std::path::PathBuf::from("target/visual-diagnostics/fonts/game-states");
    let application = match NomatodApplication::with_save_store(SaveStore::new(save_root)) {
        Ok(application) => application,
        Err(error) => {
            eprintln!("Font acceptance init failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let status = Rc::new(RefCell::new(Status::default()));
    let game = FontAcceptanceSmoke {
        application,
        updates: 0,
        status: Rc::clone(&status),
    };
    let config = EngineConfig {
        window: syringa_p::app::WindowConfig {
            title: "Nomatod Neurocast acceptance".to_owned(),
            size: syringa_p::app::WindowSize::new(1920, 1080),
            ..Default::default()
        },
        clock: FixedClockConfig {
            max_steps_per_frame: 1,
            ..Default::default()
        },
        screenshot_directory: Some(screenshot_directory.clone()),
    };
    if let Err(error) = run_game(config, game) {
        eprintln!("Font acceptance smoke failed: {error}");
        return ExitCode::FAILURE;
    }
    let status = status.borrow();
    let required = [
        CampaignState::MainMenu,
        CampaignState::OperatorSelect,
        CampaignState::Playing,
        CampaignState::Paused,
        CampaignState::Dead,
    ];
    let missing: Vec<CampaignState> = required
        .into_iter()
        .filter(|state| !status.states.contains(state))
        .collect();
    if status.failed || !missing.is_empty() || status.presented < 20 {
        eprintln!(
            "Font acceptance smoke failed: missing={missing:?}, presented={}, failed={}",
            status.presented, status.failed
        );
        return ExitCode::FAILURE;
    }
    println!(
        "Font acceptance smoke passed: menu/operator/HUD/pause/F3/results, {} frames, screenshots in {}",
        status.presented,
        screenshot_directory.display()
    );
    ExitCode::SUCCESS
}
