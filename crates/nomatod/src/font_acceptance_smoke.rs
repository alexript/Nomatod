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
    results: Vec<ResultKind>,
    last_state: Option<CampaignState>,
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
            2 | 3 | 6 | 7 | 10 | 11 | 14 | 15 | 20 | 21 | 26 | 27 | 30 | 31 | 34 | 35 | 46 | 47
            | 54 | 55 | 64 | 65 | 82 | 83 => Key::F12,
            4 | 5 | 8 | 9 | 18 | 19 | 22 | 23 | 42 | 43 | 56 | 57 | 66 | 67 | 68 | 69 | 70 | 71
            | 72 | 73 | 74 | 75 => Key::Enter,
            12 | 13 => Key::K,
            16 | 17 => Key::Backspace,
            28 | 29 | 48 | 49 | 50 | 51 => Key::Escape,
            32 | 33 | 36 | 37 => Key::F3,
            38..=41 => Key::ArrowDown,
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
        let result = match self.updates {
            52 => Some((
                ResultKind::Death(DeathCause::Damage),
                "ui.death.title",
                "ui.death.damage",
            )),
            60 => Some((
                ResultKind::Evacuation,
                "ui.results.title",
                "ui.results.evacuated",
            )),
            78 => Some((
                ResultKind::CampaignComplete,
                "ui.campaign_complete.title",
                "ui.results.campaign_complete_detail",
            )),
            _ => None,
        };
        if let Some((kind, title, detail)) = result {
            let model = ResultModel {
                kind,
                title: title.to_owned(),
                detail: detail.to_owned(),
                attempt: 1,
                operator: Id("operator.arden".to_owned()),
                artifacts: Vec::new(),
            };
            if self.application.menu_state() != CampaignState::Playing {
                eprintln!(
                    "Font acceptance result requires Playing, got {:?} at {}",
                    self.application.menu_state(),
                    self.updates
                );
                self.status.borrow_mut().failed = true;
                return WindowAction::Exit;
            }
            if let Err(error) = self.application.show_result(model) {
                eprintln!("Font acceptance result transition failed: {error}");
                self.status.borrow_mut().failed = true;
                return WindowAction::Exit;
            }
            self.status.borrow_mut().results.push(kind);
        }
        let state = self.application.menu_state();
        let mut status = self.status.borrow_mut();
        if !status.states.contains(&state) {
            status.states.push(state);
        }
        if status.last_state != Some(state) {
            println!("Font acceptance state: {} -> {state:?}", self.updates);
            status.last_state = Some(state);
        }
        if self.updates >= 98 || action == WindowAction::Exit {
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
    if let Some(size) = std::env::var_os("NOMATOD_FONT_ACCEPTANCE_SIZE") {
        let size = size.to_string_lossy();
        let Some((width, height)) = size.split_once('x').and_then(|(width, height)| {
            Some((width.parse::<u32>().ok()?, height.parse::<u32>().ok()?))
        }) else {
            eprintln!("Invalid font acceptance size: {size}");
            return ExitCode::FAILURE;
        };
        return run_size(width, height);
    }
    for (width, height) in [(1280, 720), (1920, 1080)] {
        let result = std::env::current_exe().and_then(|executable| {
            std::process::Command::new(executable)
                .arg("--font-acceptance-smoke")
                .env("NOMATOD_FONT_ACCEPTANCE_SIZE", format!("{width}x{height}"))
                .status()
                .map(|status| status.success())
        });
        if !matches!(result, Ok(true)) {
            eprintln!("Font acceptance child failed at {width}x{height}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn run_size(width: u32, height: u32) -> ExitCode {
    let save_root = std::path::PathBuf::from(format!(
        "target/verification/font-acceptance-save-{width}x{height}"
    ));
    let _ = std::fs::remove_dir_all(&save_root);
    let screenshot_directory = std::path::PathBuf::from(format!(
        "target/visual-diagnostics/font-screens/{width}x{height}"
    ));
    let _ = std::fs::remove_dir_all(&screenshot_directory);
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
            title: format!("Nomatod Neurocast acceptance {width}x{height}"),
            size: syringa_p::app::WindowSize::new(width, height),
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
        CampaignState::LevelSelect,
        CampaignState::OperatorSelect,
        CampaignState::Equipment,
        CampaignState::Briefing,
        CampaignState::Playing,
        CampaignState::Paused,
        CampaignState::Dead,
        CampaignState::Results,
    ];
    let missing: Vec<CampaignState> = required
        .into_iter()
        .filter(|state| !status.states.contains(state))
        .collect();
    let missing_results: Vec<ResultKind> = [
        ResultKind::Death(DeathCause::Damage),
        ResultKind::Evacuation,
        ResultKind::CampaignComplete,
    ]
    .into_iter()
    .filter(|result| !status.results.contains(result))
    .collect();
    if status.failed || !missing.is_empty() || !missing_results.is_empty() || status.presented < 40
    {
        eprintln!(
            "Font acceptance smoke failed: missing={missing:?}, missing_results={missing_results:?}, presented={}, failed={}",
            status.presented, status.failed
        );
        return ExitCode::FAILURE;
    }
    println!(
        "Font acceptance smoke passed: all game text states, {} frames, screenshots in {}",
        status.presented,
        screenshot_directory.display()
    );
    ExitCode::SUCCESS
}
