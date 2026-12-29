use std::fs;
use std::path::Path;
use std::process::ExitCode;

use nomatod::controls::{Action, ConflictPolicy, ControlSettings, InputControl};
use syringa_p::input::{ButtonState, GamepadId, Input, InputSnapshot, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowState {
    MainMenu,
    OperatorSelect,
    Playing,
    Paused,
    Results,
    CampaignComplete,
}

struct Flow {
    state: FlowState,
    selected_operator: usize,
    visited: Vec<FlowState>,
}

impl Flow {
    fn new() -> Self {
        Self {
            state: FlowState::MainMenu,
            selected_operator: 0,
            visited: vec![FlowState::MainMenu],
        }
    }

    fn update(&mut self, settings: &ControlSettings, input: &InputSnapshot) {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        let next = match self.state {
            FlowState::MainMenu if pressed(Action::Confirm) => Some(FlowState::OperatorSelect),
            FlowState::OperatorSelect if pressed(Action::Right) => {
                self.selected_operator = (self.selected_operator + 1) % 6;
                None
            }
            FlowState::OperatorSelect if pressed(Action::Confirm) => Some(FlowState::Playing),
            FlowState::Playing if pressed(Action::Pause) => Some(FlowState::Paused),
            FlowState::Playing if pressed(Action::Confirm) => Some(FlowState::Results),
            FlowState::Paused if pressed(Action::Pause) => Some(FlowState::Playing),
            FlowState::Results if pressed(Action::Confirm) => Some(FlowState::CampaignComplete),
            FlowState::CampaignComplete if pressed(Action::Restart) => Some(FlowState::MainMenu),
            _ => None,
        };
        if let Some(next) = next {
            self.state = next;
            self.visited.push(next);
        }
    }
}

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

fn tap(
    input: &mut Input,
    settings: &ControlSettings,
    flow: &mut Flow,
    source: Source,
    action: Action,
) {
    let binding = &settings.bindings[&action];
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], true),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], true),
    }
    flow.update(settings, &input.snapshot());
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], false),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
    }
    flow.update(settings, &input.snapshot());
}

fn expect(flow: &Flow, state: FlowState) -> Result<(), String> {
    if flow.state == state {
        Ok(())
    } else {
        Err(format!("expected {state:?}, found {:?}", flow.state))
    }
}

fn run_cycle(
    input: &mut Input,
    settings: &ControlSettings,
    source: Source,
) -> Result<Flow, String> {
    let mut flow = Flow::new();
    tap(input, settings, &mut flow, source, Action::Confirm);
    expect(&flow, FlowState::OperatorSelect)?;
    tap(input, settings, &mut flow, source, Action::Right);
    expect(&flow, FlowState::OperatorSelect)?;
    tap(input, settings, &mut flow, source, Action::Confirm);
    expect(&flow, FlowState::Playing)?;
    if let Source::Gamepad(id) = source {
        input.disconnect_gamepad(id);
        flow.update(settings, &input.snapshot());
        input.snapshot();
        expect(&flow, FlowState::Playing)?;
        input.connect_gamepad(id);
    }
    tap(input, settings, &mut flow, source, Action::Pause);
    expect(&flow, FlowState::Paused)?;
    tap(input, settings, &mut flow, source, Action::Pause);
    expect(&flow, FlowState::Playing)?;
    tap(input, settings, &mut flow, source, Action::Confirm);
    expect(&flow, FlowState::Results)?;
    tap(input, settings, &mut flow, source, Action::Confirm);
    expect(&flow, FlowState::CampaignComplete)?;
    tap(input, settings, &mut flow, source, Action::Restart);
    expect(&flow, FlowState::MainMenu)?;
    if flow.selected_operator != 1 {
        return Err("operator selection did not change".to_owned());
    }
    Ok(flow)
}

fn verify() -> Result<(), String> {
    let path = Path::new("target/verification/controls.json");
    let mut settings = ControlSettings::default();
    settings
        .bind(
            Action::Fire,
            InputControl::Key(Key::F),
            ConflictPolicy::Replace,
        )
        .map_err(|error| error.to_string())?;
    settings
        .save_json(path)
        .map_err(|error| error.to_string())?;
    let settings = ControlSettings::load_json(path).map_err(|error| error.to_string())?;
    if !settings.bindings[&Action::Fire].keyboard.contains(&Key::F) {
        return Err("saved keyboard binding was not restored".to_owned());
    }

    let mut input = Input::new();
    let keyboard = run_cycle(&mut input, &settings, Source::Keyboard)?;
    let gamepad = run_cycle(&mut input, &settings, Source::Gamepad(GamepadId(77)))?;
    if keyboard.visited != gamepad.visited {
        return Err("keyboard and gamepad produced different game flows".to_owned());
    }
    fs::remove_file(path).map_err(|error| error.to_string())?;
    let _ = fs::remove_dir("target/verification");
    Ok(())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Input smoke passed: keyboard and gamepad full cycle, hot-plug, saved settings"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Input smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
