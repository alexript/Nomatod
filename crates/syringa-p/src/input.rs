//! Keyboard, mouse, and gamepad state with explicit one-snapshot transitions.
//!
//! [`Input`] accepts native events or deterministic synthetic state changes. Call
//! [`Input::snapshot`] once per simulation tick: the returned [`InputSnapshot`]
//! preserves `JustPressed` and `JustReleased` for that tick, then those transitions
//! are cleared from the live state.
//!
//! ```
//! use syringa_p::input::{ButtonState, Input, Key};
//!
//! let mut input = Input::new();
//! input.set_key(Key::Space, true);
//! assert_eq!(input.snapshot().key(Key::Space), ButtonState::JustPressed);
//! assert_eq!(input.snapshot().key(Key::Space), ButtonState::Pressed);
//! ```

use std::collections::{BTreeMap, BTreeSet};

use gilrs::{Axis as GilrsAxis, Button as GilrsButton, EventType as GilrsEventType};
use serde::{Deserialize, Serialize};
use winit::event::ElementState;
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::physics::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// Physical keyboard keys supported by the engine's platform-independent mapping.
pub enum Key {
    W,
    A,
    S,
    D,
    Q,
    E,
    R,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    O,
    P,
    T,
    U,
    Y,
    Z,
    X,
    C,
    V,
    B,
    N,
    M,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Space,
    Enter,
    Escape,
    Backspace,
    Tab,
    ShiftLeft,
    ControlLeft,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    F3,
    F4,
    F12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
/// Engine-local identifier of a connected gamepad.
pub struct GamepadId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// Platform-independent gamepad buttons using conventional face-button names.
pub enum GamepadButton {
    South,
    East,
    West,
    North,
    Start,
    Select,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    LeftShoulder,
    RightShoulder,
    LeftThumb,
    RightThumb,
    LeftTrigger,
    RightTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// Analog gamepad axes normalized to the range `-1.0..=1.0`.
pub enum GamepadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// Mouse buttons accepted by the platform-independent input state.
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// Button level and edge transition observed in one input snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonState {
    /// The button is up and did not change in this snapshot.
    #[default]
    Released,
    /// The button remains down after an earlier snapshot.
    Pressed,
    /// The button changed from up to down in this snapshot.
    JustPressed,
    /// The button changed from down to up in this snapshot.
    JustReleased,
}

impl ButtonState {
    /// Reports whether the button is held down, including its initial press tick.
    pub const fn is_down(self) -> bool {
        matches!(self, Self::Pressed | Self::JustPressed)
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Buttons<K> {
    pressed: BTreeSet<K>,
    just_pressed: BTreeSet<K>,
    just_released: BTreeSet<K>,
}

impl<K> Default for Buttons<K> {
    fn default() -> Self {
        Self {
            pressed: BTreeSet::new(),
            just_pressed: BTreeSet::new(),
            just_released: BTreeSet::new(),
        }
    }
}

impl<K: Ord + Copy> Buttons<K> {
    fn set(&mut self, key: K, down: bool) {
        if down {
            if self.pressed.insert(key) {
                self.just_pressed.insert(key);
                self.just_released.remove(&key);
            }
        } else if self.pressed.remove(&key) {
            self.just_released.insert(key);
        }
    }

    fn state(&self, key: K) -> ButtonState {
        if self.just_pressed.contains(&key) {
            ButtonState::JustPressed
        } else if self.pressed.contains(&key) {
            ButtonState::Pressed
        } else if self.just_released.contains(&key) {
            ButtonState::JustReleased
        } else {
            ButtonState::Released
        }
    }

    fn clear_transitions(&mut self) {
        self.just_released
            .retain(|key| self.just_pressed.contains(key));
        self.just_pressed.clear();
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn release_all(&mut self) {
        let pressed: Vec<K> = self.pressed.iter().copied().collect();
        for key in pressed {
            self.set(key, false);
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct GamepadState {
    connected: bool,
    buttons: Buttons<GamepadButton>,
    axes: BTreeMap<GamepadAxis, f32>,
}

/// Immutable input state captured for one simulation tick.
#[derive(Clone, Default, PartialEq)]
pub struct InputSnapshot {
    keyboard: Buttons<Key>,
    mouse: Buttons<MouseButton>,
    gamepads: BTreeMap<GamepadId, GamepadState>,
    cursor_position: Vec2,
    cursor_inside: bool,
    wheel_delta: Vec2,
}

impl InputSnapshot {
    /// Returns the state of a physical keyboard key.
    pub fn key(&self, key: Key) -> ButtonState {
        self.keyboard.state(key)
    }

    /// Returns the state of a mouse button.
    pub fn mouse_button(&self, button: MouseButton) -> ButtonState {
        self.mouse.state(button)
    }

    /// Cursor position in logical window coordinates; valid while the cursor is inside.
    pub fn cursor_position(&self) -> Vec2 {
        self.cursor_position
    }

    pub fn cursor_inside(&self) -> bool {
        self.cursor_inside
    }

    /// Accumulated wheel movement since the previous snapshot, in lines or logical pixels.
    pub fn wheel_delta(&self) -> Vec2 {
        self.wheel_delta
    }

    /// Returns a button state for one gamepad, or `Released` when it is absent.
    pub fn gamepad_button(&self, id: GamepadId, button: GamepadButton) -> ButtonState {
        self.gamepads
            .get(&id)
            .map_or(ButtonState::Released, |gamepad| {
                gamepad.buttons.state(button)
            })
    }

    /// Combines a button across gamepads, prioritizing press over release edges.
    pub fn any_gamepad_button(&self, button: GamepadButton) -> ButtonState {
        let states = self
            .gamepads
            .values()
            .map(|gamepad| gamepad.buttons.state(button));
        let mut saw_press = false;
        let mut saw_release = false;
        for state in states {
            match state {
                ButtonState::JustPressed => return ButtonState::JustPressed,
                ButtonState::Pressed => saw_press = true,
                ButtonState::JustReleased => saw_release = true,
                ButtonState::Released => {}
            }
        }
        if saw_press {
            ButtonState::Pressed
        } else if saw_release {
            ButtonState::JustReleased
        } else {
            ButtonState::Released
        }
    }

    /// Returns an axis value for a connected gamepad, or zero when unavailable.
    pub fn axis(&self, id: GamepadId, axis: GamepadAxis) -> f32 {
        self.gamepads
            .get(&id)
            .filter(|gamepad| gamepad.connected)
            .and_then(|gamepad| gamepad.axes.get(&axis))
            .copied()
            .unwrap_or(0.0)
    }

    /// Returns the connected-gamepad axis value with the largest magnitude.
    pub fn any_axis(&self, axis: GamepadAxis) -> f32 {
        self.gamepad_ids()
            .map(|id| self.axis(id, axis))
            .fold(0.0, |current, value| {
                if value.abs() > current.abs() {
                    value
                } else {
                    current
                }
            })
    }

    /// Iterates over currently connected gamepad identifiers in stable order.
    pub fn gamepad_ids(&self) -> impl Iterator<Item = GamepadId> + '_ {
        self.gamepads
            .iter()
            .filter(|(_, gamepad)| gamepad.connected)
            .map(|(id, _)| *id)
    }

    /// Reports whether the specified gamepad is connected.
    pub fn gamepad_connected(&self, id: GamepadId) -> bool {
        self.gamepads
            .get(&id)
            .is_some_and(|gamepad| gamepad.connected)
    }
}

/// Mutable keyboard, mouse, and gamepad state fed by native or synthetic events.
pub struct Input {
    keyboard: Buttons<Key>,
    mouse: Buttons<MouseButton>,
    gamepads: BTreeMap<GamepadId, GamepadState>,
    gilrs: Option<gilrs::Gilrs>,
    cursor_position: Vec2,
    cursor_inside: bool,
    wheel_delta: Vec2,
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

impl Input {
    /// Creates released input state and initializes gamepad support when available.
    pub fn new() -> Self {
        Self {
            keyboard: Buttons::default(),
            mouse: Buttons::default(),
            gamepads: BTreeMap::new(),
            gilrs: gilrs::Gilrs::new().ok(),
            cursor_position: Vec2::default(),
            cursor_inside: false,
            wheel_delta: Vec2::default(),
        }
    }

    /// Applies a native keyboard event and reports whether its key is supported.
    pub fn handle_key_event(&mut self, event: &winit::event::KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else {
            return false;
        };
        let Some(key) = map_key(code) else {
            return false;
        };
        self.set_key(key, event.state == ElementState::Pressed);
        true
    }

    /// Applies a native mouse event and reports whether its button is supported.
    pub fn handle_mouse_event(
        &mut self,
        state: ElementState,
        button: winit::event::MouseButton,
    ) -> bool {
        let button = match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Right => MouseButton::Right,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            _ => return false,
        };
        self.set_mouse_button(button, state == ElementState::Pressed);
        true
    }

    pub fn set_cursor_position(&mut self, position: Vec2) {
        self.cursor_position = position;
    }

    pub fn set_cursor_inside(&mut self, inside: bool) {
        self.cursor_inside = inside;
    }

    pub fn add_wheel_delta(&mut self, delta: Vec2) {
        self.wheel_delta += delta;
    }

    /// Applies a physical cursor position using the window's current scale factor.
    pub fn handle_cursor_moved(&mut self, position: winit::dpi::PhysicalPosition<f64>, scale: f64) {
        let logical = position.to_logical::<f32>(scale);
        self.set_cursor_position(Vec2::new(logical.x, logical.y));
    }

    /// Applies line or pixel scrolling, including Shift-to-horizontal conversion.
    pub fn handle_mouse_wheel(
        &mut self,
        delta: winit::event::MouseScrollDelta,
        shift_down: bool,
        scale_factor: f64,
    ) {
        let (mut x, mut y) = match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => (x, y),
            winit::event::MouseScrollDelta::PixelDelta(position) => {
                let logical = position.to_logical::<f32>(scale_factor);
                (logical.x, logical.y)
            }
        };
        if shift_down && x == 0.0 {
            x = y;
            y = 0.0;
        }
        self.add_wheel_delta(Vec2::new(x, y));
    }

    /// Drains pending native gamepad connection, button, and axis events.
    pub fn poll_gamepads(&mut self) {
        let Some(mut gilrs) = self.gilrs.take() else {
            return;
        };
        while let Some(event) = gilrs.next_event() {
            let id = map_gamepad_id(event.id);
            match event.event {
                GilrsEventType::Connected => self.connect_gamepad(id),
                GilrsEventType::Disconnected | GilrsEventType::Dropped => {
                    self.disconnect_gamepad(id);
                }
                GilrsEventType::ButtonPressed(button, _) => {
                    if let Some(button) = map_gamepad_button(button) {
                        self.set_gamepad_button(id, button, true);
                    }
                }
                GilrsEventType::ButtonReleased(button, _) => {
                    if let Some(button) = map_gamepad_button(button) {
                        self.set_gamepad_button(id, button, false);
                    }
                }
                GilrsEventType::AxisChanged(axis, value, _) => {
                    if let Some(axis) = map_gamepad_axis(axis) {
                        self.set_gamepad_axis(id, axis, value);
                    }
                }
                _ => {}
            }
        }
        self.gilrs = Some(gilrs);
    }

    /// Sets a keyboard key level, creating an edge only when the level changes.
    pub fn set_key(&mut self, key: Key, down: bool) {
        self.keyboard.set(key, down);
    }

    pub fn key_is_down(&self, key: Key) -> bool {
        self.keyboard.pressed.contains(&key)
    }

    /// Sets a mouse button level, creating an edge only when the level changes.
    pub fn set_mouse_button(&mut self, button: MouseButton, down: bool) {
        self.mouse.set(button, down);
    }

    /// Releases all held keyboard and mouse buttons while preserving release edges.
    pub fn release_keyboard_and_mouse(&mut self) {
        self.keyboard.release_all();
        self.mouse.release_all();
        self.wheel_delta = Vec2::default();
    }

    /// Marks a gamepad connected and resets its previous button and axis state.
    pub fn connect_gamepad(&mut self, id: GamepadId) {
        let gamepad = self.gamepads.entry(id).or_default();
        gamepad.reset();
        gamepad.connected = true;
    }

    /// Disconnects a gamepad, releasing held buttons and clearing all axes.
    pub fn disconnect_gamepad(&mut self, id: GamepadId) {
        if let Some(gamepad) = self.gamepads.get_mut(&id) {
            gamepad.buttons.release_all();
            gamepad.axes.clear();
            gamepad.connected = false;
        }
    }

    /// Sets a gamepad button level and connects the gamepad if necessary.
    pub fn set_gamepad_button(&mut self, id: GamepadId, button: GamepadButton, down: bool) {
        self.gamepad_mut(id).buttons.set(button, down);
    }

    /// Sets a finite axis value clamped to `-1.0..=1.0`; non-finite input becomes zero.
    pub fn set_gamepad_axis(&mut self, id: GamepadId, axis: GamepadAxis, value: f32) {
        let value = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.gamepad_mut(id).axes.insert(axis, value);
    }

    /// Captures the current state and clears edge transitions for the next tick.
    ///
    /// Disconnected gamepads remain in this snapshot to expose their final release
    /// edges and are removed from the live state afterward.
    pub fn snapshot(&mut self) -> InputSnapshot {
        let snapshot = InputSnapshot {
            keyboard: self.keyboard.clone(),
            mouse: self.mouse.clone(),
            gamepads: self.gamepads.clone(),
            cursor_position: self.cursor_position,
            cursor_inside: self.cursor_inside,
            wheel_delta: self.wheel_delta,
        };
        self.keyboard.clear_transitions();
        self.mouse.clear_transitions();
        self.wheel_delta = Vec2::default();
        for gamepad in self.gamepads.values_mut() {
            gamepad.buttons.clear_transitions();
        }
        self.gamepads.retain(|_, gamepad| gamepad.connected);
        snapshot
    }

    fn gamepad_mut(&mut self, id: GamepadId) -> &mut GamepadState {
        let gamepad = self.gamepads.entry(id).or_default();
        gamepad.connected = true;
        gamepad
    }
}

impl GamepadState {
    fn reset(&mut self) {
        self.buttons.reset();
        self.axes.clear();
    }
}

fn map_key(code: KeyCode) -> Option<Key> {
    let key = match code {
        KeyCode::KeyW => Key::W,
        KeyCode::KeyA => Key::A,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyD => Key::D,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyE => Key::E,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyF => Key::F,
        KeyCode::KeyG => Key::G,
        KeyCode::KeyH => Key::H,
        KeyCode::KeyI => Key::I,
        KeyCode::KeyJ => Key::J,
        KeyCode::KeyK => Key::K,
        KeyCode::KeyL => Key::L,
        KeyCode::KeyO => Key::O,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyT => Key::T,
        KeyCode::KeyU => Key::U,
        KeyCode::KeyY => Key::Y,
        KeyCode::KeyZ => Key::Z,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyC => Key::C,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyB => Key::B,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyM => Key::M,
        KeyCode::ArrowUp => Key::ArrowUp,
        KeyCode::ArrowDown => Key::ArrowDown,
        KeyCode::ArrowLeft => Key::ArrowLeft,
        KeyCode::ArrowRight => Key::ArrowRight,
        KeyCode::Space => Key::Space,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Tab => Key::Tab,
        KeyCode::ShiftLeft => Key::ShiftLeft,
        KeyCode::ControlLeft => Key::ControlLeft,
        KeyCode::Digit1 => Key::Digit1,
        KeyCode::Digit2 => Key::Digit2,
        KeyCode::Digit3 => Key::Digit3,
        KeyCode::Digit4 => Key::Digit4,
        KeyCode::Digit5 => Key::Digit5,
        KeyCode::Digit6 => Key::Digit6,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F12 => Key::F12,
        _ => return None,
    };
    Some(key)
}

fn map_gamepad_id(id: gilrs::GamepadId) -> GamepadId {
    let id: usize = id.into();
    GamepadId(id as u32)
}

fn map_gamepad_button(button: GilrsButton) -> Option<GamepadButton> {
    let button = match button {
        GilrsButton::South => GamepadButton::South,
        GilrsButton::East => GamepadButton::East,
        GilrsButton::West => GamepadButton::West,
        GilrsButton::North => GamepadButton::North,
        GilrsButton::Start => GamepadButton::Start,
        GilrsButton::Select => GamepadButton::Select,
        GilrsButton::DPadUp => GamepadButton::DPadUp,
        GilrsButton::DPadDown => GamepadButton::DPadDown,
        GilrsButton::DPadLeft => GamepadButton::DPadLeft,
        GilrsButton::DPadRight => GamepadButton::DPadRight,
        GilrsButton::LeftTrigger => GamepadButton::LeftShoulder,
        GilrsButton::RightTrigger => GamepadButton::RightShoulder,
        GilrsButton::LeftTrigger2 => GamepadButton::LeftTrigger,
        GilrsButton::RightTrigger2 => GamepadButton::RightTrigger,
        GilrsButton::LeftThumb => GamepadButton::LeftThumb,
        GilrsButton::RightThumb => GamepadButton::RightThumb,
        _ => return None,
    };
    Some(button)
}

fn map_gamepad_axis(axis: GilrsAxis) -> Option<GamepadAxis> {
    let axis = match axis {
        GilrsAxis::LeftStickX => GamepadAxis::LeftX,
        GilrsAxis::LeftStickY => GamepadAxis::LeftY,
        GilrsAxis::RightStickX => GamepadAxis::RightX,
        GilrsAxis::RightStickY => GamepadAxis::RightY,
        GilrsAxis::LeftZ => GamepadAxis::LeftTrigger,
        GilrsAxis::RightZ => GamepadAxis::RightTrigger,
        _ => return None,
    };
    Some(axis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_transitions_last_exactly_one_snapshot() {
        let mut input = Input::new();
        input.set_key(Key::Space, true);
        let pressed = input.snapshot();
        assert_eq!(pressed.key(Key::Space), ButtonState::JustPressed);
        let held = input.snapshot();
        assert_eq!(held.key(Key::Space), ButtonState::Pressed);
        input.set_key(Key::Space, false);
        let released = input.snapshot();
        assert_eq!(released.key(Key::Space), ButtonState::JustReleased);
        assert_eq!(input.snapshot().key(Key::Space), ButtonState::Released);
    }

    #[test]
    fn complete_tap_between_snapshots_exposes_press_then_release() {
        let mut input = Input::new();
        input.set_key(Key::Enter, true);
        input.set_key(Key::Enter, false);
        assert_eq!(input.snapshot().key(Key::Enter), ButtonState::JustPressed);
        assert_eq!(input.snapshot().key(Key::Enter), ButtonState::JustReleased);
        assert_eq!(input.snapshot().key(Key::Enter), ButtonState::Released);
    }

    #[test]
    fn repeated_press_does_not_restart_a_transition() {
        let mut input = Input::new();
        input.set_key(Key::Enter, true);
        input.set_key(Key::Enter, true);
        assert_eq!(input.snapshot().key(Key::Enter), ButtonState::JustPressed);
        input.set_key(Key::Enter, true);
        assert_eq!(input.snapshot().key(Key::Enter), ButtonState::Pressed);
    }

    #[test]
    fn keyboard_and_gamepad_are_independent_and_simultaneous() {
        let mut input = Input::new();
        let id = GamepadId(1);
        input.set_key(Key::Enter, true);
        input.connect_gamepad(id);
        input.set_gamepad_button(id, GamepadButton::South, true);
        let snapshot = input.snapshot();
        assert_eq!(snapshot.key(Key::Enter), ButtonState::JustPressed);
        assert_eq!(
            snapshot.any_gamepad_button(GamepadButton::South),
            ButtonState::JustPressed
        );
        assert!(snapshot.gamepad_connected(id));
    }

    #[test]
    fn disconnect_releases_buttons_and_removes_stale_axes() {
        let mut input = Input::new();
        let id = GamepadId(7);
        input.connect_gamepad(id);
        input.set_gamepad_button(id, GamepadButton::South, true);
        input.set_gamepad_axis(id, GamepadAxis::LeftX, 0.8);
        input.snapshot();
        input.disconnect_gamepad(id);
        let disconnected = input.snapshot();
        assert!(!disconnected.gamepad_connected(id));
        assert_eq!(
            disconnected.gamepad_button(id, GamepadButton::South),
            ButtonState::JustReleased
        );
        assert_eq!(disconnected.axis(id, GamepadAxis::LeftX), 0.0);
        let removed = input.snapshot();
        assert_eq!(removed.gamepad_ids().count(), 0);
        assert_eq!(
            removed.gamepad_button(id, GamepadButton::South),
            ButtonState::Released
        );
    }

    #[test]
    fn axes_are_finite_and_clamped() {
        let mut input = Input::new();
        let id = GamepadId(2);
        input.connect_gamepad(id);
        input.set_gamepad_axis(id, GamepadAxis::LeftX, 3.0);
        input.set_gamepad_axis(id, GamepadAxis::LeftY, f32::NAN);
        let snapshot = input.snapshot();
        assert_eq!(snapshot.axis(id, GamepadAxis::LeftX), 1.0);
        assert_eq!(snapshot.axis(id, GamepadAxis::LeftY), 0.0);
    }

    #[test]
    fn cursor_and_wheel_are_logical_accumulated_and_reset_per_snapshot() {
        let mut input = Input::new();
        input.set_key(Key::Space, true);
        input.set_cursor_inside(true);
        input.handle_cursor_moved(winit::dpi::PhysicalPosition::new(32.0, 20.0), 2.0);
        input.handle_mouse_wheel(
            winit::event::MouseScrollDelta::LineDelta(0.0, 1.0),
            true,
            2.0,
        );
        input.handle_mouse_wheel(
            winit::event::MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(8.0, 4.0)),
            false,
            2.0,
        );

        let snapshot = input.snapshot();
        assert_eq!(snapshot.cursor_position(), Vec2::new(16.0, 10.0));
        assert!(snapshot.cursor_inside());
        assert_eq!(snapshot.wheel_delta(), Vec2::new(5.0, 2.0));
        assert_eq!(snapshot.key(Key::Space), ButtonState::JustPressed);

        let next = input.snapshot();
        assert_eq!(next.wheel_delta(), Vec2::default());
        assert_eq!(next.cursor_position(), Vec2::new(16.0, 10.0));
        assert_eq!(next.key(Key::Space), ButtonState::Pressed);
        input.set_cursor_inside(false);
        assert!(!input.snapshot().cursor_inside());
    }
}
