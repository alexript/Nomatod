use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use syringa_p::input::{ButtonState, GamepadButton, InputSnapshot, Key, MouseButton};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Jump,
    Fire,
    Special,
    Interact,
    WeaponNext,
    WeaponPrevious,
    Pause,
    Confirm,
    Cancel,
    Restart,
}

impl Action {
    pub const ALL: [Self; 14] = [
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Jump,
        Self::Fire,
        Self::Special,
        Self::Interact,
        Self::WeaponNext,
        Self::WeaponPrevious,
        Self::Pause,
        Self::Confirm,
        Self::Cancel,
        Self::Restart,
    ];

    pub const fn context(self) -> ActionContext {
        match self {
            Self::Up | Self::Down | Self::Left | Self::Right => ActionContext::Shared,
            Self::Jump
            | Self::Fire
            | Self::Special
            | Self::Interact
            | Self::WeaponNext
            | Self::WeaponPrevious => ActionContext::Gameplay,
            Self::Pause => ActionContext::Global,
            Self::Confirm | Self::Cancel | Self::Restart => ActionContext::Menu,
        }
    }

    pub const fn supports_mouse(self) -> bool {
        matches!(
            self,
            Self::Up | Self::Down | Self::Left | Self::Right | Self::Confirm | Self::Cancel
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActionContext {
    Shared,
    Gameplay,
    Menu,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputControl {
    Key(Key),
    Gamepad(GamepadButton),
    Mouse(MouseButton),
}

impl InputControl {
    pub const fn source(self) -> ControlSource {
        match self {
            Self::Key(_) => ControlSource::Keyboard,
            Self::Gamepad(_) => ControlSource::Gamepad,
            Self::Mouse(_) => ControlSource::Mouse,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSource {
    Keyboard,
    Gamepad,
    Mouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    Reject,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub keyboard: Vec<Key>,
    pub gamepad: Vec<GamepadButton>,
    #[serde(default)]
    pub mouse: Vec<MouseButton>,
}

impl Binding {
    fn contains(&self, control: InputControl) -> bool {
        match control {
            InputControl::Key(key) => self.keyboard.contains(&key),
            InputControl::Gamepad(button) => self.gamepad.contains(&button),
            InputControl::Mouse(button) => self.mouse.contains(&button),
        }
    }

    fn add(&mut self, control: InputControl) {
        match control {
            InputControl::Key(key) => self.keyboard.push(key),
            InputControl::Gamepad(button) => self.gamepad.push(button),
            InputControl::Mouse(button) => self.mouse.push(button),
        }
    }

    fn remove(&mut self, control: InputControl) {
        match control {
            InputControl::Key(key) => self.keyboard.retain(|candidate| *candidate != key),
            InputControl::Gamepad(button) => {
                self.gamepad.retain(|candidate| *candidate != button);
            }
            InputControl::Mouse(button) => self.mouse.retain(|candidate| *candidate != button),
        }
    }

    fn source_len(&self, source: ControlSource) -> usize {
        match source {
            ControlSource::Keyboard => self.keyboard.len(),
            ControlSource::Gamepad => self.gamepad.len(),
            ControlSource::Mouse => self.mouse.len(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingChange {
    pub replaced_actions: Vec<Action>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindingError {
    MouseNotNavigational {
        action: Action,
    },
    Conflict {
        action: Action,
        existing_action: Action,
        control: InputControl,
    },
    LastSourceBinding {
        action: Action,
        source: ControlSource,
    },
}

impl fmt::Display for BindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MouseNotNavigational { action } => {
                write!(
                    formatter,
                    "mouse cannot be bound to gameplay action {action:?}"
                )
            }
            Self::Conflict {
                action,
                existing_action,
                control,
            } => write!(
                formatter,
                "control {control:?} for {action:?} conflicts with {existing_action:?}"
            ),
            Self::LastSourceBinding { action, source } => {
                write!(
                    formatter,
                    "rebinding would remove the last {source:?} binding for {action:?}"
                )
            }
        }
    }
}

impl Error for BindingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlError {
    pub path: String,
    pub message: String,
}

#[derive(Debug)]
pub enum ControlSettingsError {
    Read {
        path: PathBuf,
        source: io::Error,
    },
    Write {
        path: PathBuf,
        source: io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    Validation(Vec<ControlError>),
}

impl fmt::Display for ControlSettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(formatter, "failed to read {}: {source}", path.display())
            }
            Self::Write { path, source } => {
                write!(formatter, "failed to write {}: {source}", path.display())
            }
            Self::Json { path, source } => {
                write!(
                    formatter,
                    "invalid controls JSON in {}: {source}",
                    path.display()
                )
            }
            Self::Validation(errors) => {
                writeln!(formatter, "invalid controls settings:")?;
                for error in errors {
                    writeln!(formatter, "{}: {}", error.path, error.message)?;
                }
                Ok(())
            }
        }
    }
}

impl Error for ControlSettingsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Validation(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSettings {
    pub version: u32,
    pub bindings: BTreeMap<Action, Binding>,
}

impl Default for ControlSettings {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        let mut add = |action, keyboard, gamepad| {
            bindings.insert(
                action,
                Binding {
                    keyboard,
                    gamepad,
                    mouse: Vec::new(),
                },
            );
        };
        add(
            Action::Up,
            vec![Key::ArrowUp, Key::W],
            vec![GamepadButton::DPadUp],
        );
        add(
            Action::Down,
            vec![Key::ArrowDown, Key::S],
            vec![GamepadButton::DPadDown],
        );
        add(
            Action::Left,
            vec![Key::ArrowLeft, Key::A],
            vec![GamepadButton::DPadLeft],
        );
        add(
            Action::Right,
            vec![Key::ArrowRight, Key::D],
            vec![GamepadButton::DPadRight],
        );
        add(
            Action::Jump,
            vec![Key::Space, Key::Z],
            vec![GamepadButton::South],
        );
        add(Action::Fire, vec![Key::J], vec![GamepadButton::West]);
        add(Action::Special, vec![Key::K], vec![GamepadButton::North]);
        add(Action::Interact, vec![Key::E], vec![GamepadButton::East]);
        add(
            Action::WeaponNext,
            vec![Key::L],
            vec![GamepadButton::RightShoulder],
        );
        add(
            Action::WeaponPrevious,
            vec![Key::I],
            vec![GamepadButton::LeftShoulder],
        );
        add(
            Action::Pause,
            vec![Key::Escape, Key::P],
            vec![GamepadButton::Start],
        );
        add(
            Action::Confirm,
            vec![Key::Enter],
            vec![GamepadButton::South],
        );
        add(
            Action::Cancel,
            vec![Key::Backspace],
            vec![GamepadButton::East],
        );
        add(Action::Restart, vec![Key::R], vec![GamepadButton::Select]);
        Self {
            version: 1,
            bindings,
        }
    }
}

impl ControlSettings {
    pub fn action_state(&self, action: Action, input: &InputSnapshot) -> ButtonState {
        let Some(binding) = self.bindings.get(&action) else {
            return ButtonState::Released;
        };
        let states = binding
            .keyboard
            .iter()
            .map(|key| input.key(*key))
            .chain(
                binding
                    .gamepad
                    .iter()
                    .map(|button| input.any_gamepad_button(*button)),
            )
            .chain(
                binding
                    .mouse
                    .iter()
                    .map(|button| input.mouse_button(*button)),
            );
        combine_states(states)
    }

    pub fn bind(
        &mut self,
        action: Action,
        control: InputControl,
        policy: ConflictPolicy,
    ) -> Result<BindingChange, BindingError> {
        if matches!(control, InputControl::Mouse(_)) && !action.supports_mouse() {
            return Err(BindingError::MouseNotNavigational { action });
        }
        if self
            .bindings
            .get(&action)
            .is_some_and(|binding| binding.contains(control))
        {
            return Ok(BindingChange {
                replaced_actions: Vec::new(),
            });
        }
        let conflicts: Vec<Action> = self
            .bindings
            .iter()
            .filter(|(candidate, binding)| {
                **candidate != action
                    && candidate.context() == action.context()
                    && binding.contains(control)
            })
            .map(|(candidate, _)| *candidate)
            .collect();
        if let Some(existing_action) = conflicts.first().copied() {
            if policy == ConflictPolicy::Reject {
                return Err(BindingError::Conflict {
                    action,
                    existing_action,
                    control,
                });
            }
            for conflicting in &conflicts {
                if self
                    .bindings
                    .get(conflicting)
                    .is_some_and(|binding| binding.source_len(control.source()) <= 1)
                {
                    return Err(BindingError::LastSourceBinding {
                        action: *conflicting,
                        source: control.source(),
                    });
                }
            }
        }
        for conflicting in &conflicts {
            if let Some(binding) = self.bindings.get_mut(conflicting) {
                binding.remove(control);
            }
        }
        self.bindings
            .entry(action)
            .or_insert_with(|| Binding {
                keyboard: Vec::new(),
                gamepad: Vec::new(),
                mouse: Vec::new(),
            })
            .add(control);
        Ok(BindingChange {
            replaced_actions: conflicts,
        })
    }

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn validate(&self) -> Result<(), Vec<ControlError>> {
        let mut errors = Vec::new();
        if self.version != 1 {
            errors.push(ControlError {
                path: "version".to_owned(),
                message: format!("unsupported version {}; expected 1", self.version),
            });
        }
        for action in Action::ALL {
            let path = format!("bindings.{action:?}");
            let Some(binding) = self.bindings.get(&action) else {
                errors.push(ControlError {
                    path,
                    message: "missing action binding".to_owned(),
                });
                continue;
            };
            if binding.keyboard.is_empty() {
                errors.push(ControlError {
                    path: format!("{path}.keyboard"),
                    message: "at least one keyboard binding is required".to_owned(),
                });
            }
            if binding.gamepad.is_empty() {
                errors.push(ControlError {
                    path: format!("{path}.gamepad"),
                    message: "at least one gamepad binding is required".to_owned(),
                });
            }
            if !action.supports_mouse() && !binding.mouse.is_empty() {
                errors.push(ControlError {
                    path: format!("{path}.mouse"),
                    message: "mouse is allowed only for navigation actions".to_owned(),
                });
            }
        }
        let mut controls = BTreeMap::new();
        for (action, binding) in &self.bindings {
            let all_controls = binding
                .keyboard
                .iter()
                .map(|key| InputControl::Key(*key))
                .chain(
                    binding
                        .gamepad
                        .iter()
                        .map(|button| InputControl::Gamepad(*button)),
                )
                .chain(
                    binding
                        .mouse
                        .iter()
                        .map(|button| InputControl::Mouse(*button)),
                );
            for control in all_controls {
                let key = (action.context(), control);
                if let Some(previous) = controls.insert(key, *action) {
                    errors.push(ControlError {
                        path: format!("bindings.{action:?}"),
                        message: format!("control {control:?} is also bound to {previous:?}"),
                    });
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn to_json_string(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json_str(input: &str) -> Result<Self, ControlSettingsError> {
        let settings: Self =
            serde_json::from_str(input).map_err(|source| ControlSettingsError::Json {
                path: PathBuf::from("<memory>"),
                source,
            })?;
        settings
            .validate()
            .map_err(ControlSettingsError::Validation)?;
        Ok(settings)
    }

    pub fn load_json(path: impl AsRef<Path>) -> Result<Self, ControlSettingsError> {
        let path = path.as_ref();
        let input = fs::read_to_string(path).map_err(|source| ControlSettingsError::Read {
            path: path.to_owned(),
            source,
        })?;
        let settings: Self =
            serde_json::from_str(&input).map_err(|source| ControlSettingsError::Json {
                path: path.to_owned(),
                source,
            })?;
        settings
            .validate()
            .map_err(ControlSettingsError::Validation)?;
        Ok(settings)
    }

    pub fn save_json(&self, path: impl AsRef<Path>) -> Result<(), ControlSettingsError> {
        self.validate().map_err(ControlSettingsError::Validation)?;
        let path = path.as_ref();
        let json =
            serde_json::to_string_pretty(self).map_err(|source| ControlSettingsError::Json {
                path: path.to_owned(),
                source,
            })?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent).map_err(|source| ControlSettingsError::Write {
                path: parent.to_owned(),
                source,
            })?;
        }
        fs::write(path, json).map_err(|source| ControlSettingsError::Write {
            path: path.to_owned(),
            source,
        })
    }
}

fn combine_states(states: impl IntoIterator<Item = ButtonState>) -> ButtonState {
    let mut pressed = false;
    let mut released = false;
    for state in states {
        match state {
            ButtonState::JustPressed => return ButtonState::JustPressed,
            ButtonState::Pressed => pressed = true,
            ButtonState::JustReleased => released = true,
            ButtonState::Released => {}
        }
    }
    if pressed {
        ButtonState::Pressed
    } else if released {
        ButtonState::JustReleased
    } else {
        ButtonState::Released
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syringa_p::input::{GamepadId, Input};

    #[test]
    fn defaults_cover_every_action_on_keyboard_and_gamepad() {
        let settings = ControlSettings::default();
        settings.validate().unwrap();
        for action in Action::ALL {
            let binding = &settings.bindings[&action];
            assert!(!binding.keyboard.is_empty());
            assert!(!binding.gamepad.is_empty());
        }
    }

    #[test]
    fn action_combines_keyboard_and_gamepad_without_conflicting_contexts() {
        let settings = ControlSettings::default();
        let mut input = Input::new();
        let id = GamepadId(1);
        input.connect_gamepad(id);
        input.set_key(Key::Enter, true);
        input.set_gamepad_button(id, GamepadButton::South, true);
        let snapshot = input.snapshot();
        assert_eq!(
            settings.action_state(Action::Confirm, &snapshot),
            ButtonState::JustPressed
        );
        assert_eq!(
            settings.action_state(Action::Jump, &snapshot),
            ButtonState::JustPressed
        );
    }

    #[test]
    fn conflicts_can_be_rejected_or_replaced_safely() {
        let mut settings = ControlSettings::default();
        let error = settings
            .bind(
                Action::Fire,
                InputControl::Key(Key::Space),
                ConflictPolicy::Reject,
            )
            .unwrap_err();
        assert!(matches!(error, BindingError::Conflict { .. }));
        let change = settings
            .bind(
                Action::Fire,
                InputControl::Key(Key::Space),
                ConflictPolicy::Replace,
            )
            .unwrap();
        assert_eq!(change.replaced_actions, [Action::Jump]);
        assert!(
            !settings.bindings[&Action::Jump]
                .keyboard
                .contains(&Key::Space)
        );
        assert!(settings.bindings[&Action::Jump].keyboard.contains(&Key::Z));
        settings.validate().unwrap();
        let error = settings
            .bind(
                Action::Fire,
                InputControl::Key(Key::J),
                ConflictPolicy::Replace,
            )
            .unwrap();
        assert!(error.replaced_actions.is_empty());
    }

    #[test]
    fn mouse_is_limited_to_navigation() {
        let mut settings = ControlSettings::default();
        let error = settings
            .bind(
                Action::Fire,
                InputControl::Mouse(MouseButton::Left),
                ConflictPolicy::Replace,
            )
            .unwrap_err();
        assert_eq!(
            error,
            BindingError::MouseNotNavigational {
                action: Action::Fire
            }
        );
        settings
            .bind(
                Action::Confirm,
                InputControl::Mouse(MouseButton::Left),
                ConflictPolicy::Replace,
            )
            .unwrap();
        settings.validate().unwrap();
    }

    #[test]
    fn json_round_trip_and_reset_preserve_valid_settings() {
        let mut settings = ControlSettings::default();
        settings
            .bind(
                Action::Fire,
                InputControl::Key(Key::F),
                ConflictPolicy::Replace,
            )
            .unwrap();
        let json = settings.to_json_string().unwrap();
        let loaded = ControlSettings::from_json_str(&json).unwrap();
        assert_eq!(loaded, settings);
        assert!(loaded.bindings[&Action::Fire].keyboard.contains(&Key::F));
        settings.reset_defaults();
        assert_eq!(settings, ControlSettings::default());
    }

    #[test]
    fn missing_required_action_is_rejected() {
        let mut settings = ControlSettings::default();
        settings.bindings.remove(&Action::Confirm);
        let json = settings.to_json_string().unwrap();
        let error = ControlSettings::from_json_str(&json).unwrap_err();
        assert!(matches!(error, ControlSettingsError::Validation(_)));
    }
}
