use syringa_p::input::{ButtonState, GamepadButton, GamepadId, InputSnapshot, Key, MouseButton};

use crate::controls::{Action, ControlSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem {
    pub id: String,
    pub enabled: bool,
}

impl MenuItem {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MenuList {
    items: Vec<MenuItem>,
    focused: usize,
    scroll: usize,
    visible_count: usize,
}

impl MenuList {
    pub fn new(items: Vec<MenuItem>, visible_count: usize) -> Self {
        let focused = items.iter().position(|item| item.enabled).unwrap_or(0);
        Self {
            items,
            focused,
            scroll: 0,
            visible_count: visible_count.max(1),
        }
    }

    pub fn move_next(&mut self) {
        self.move_focus(1);
    }

    pub fn move_previous(&mut self) {
        self.move_focus(-1);
    }

    pub fn replace_items(&mut self, items: Vec<MenuItem>) {
        let focused_id = self.focused_item().map(|item| item.id.clone());
        self.items = items;
        self.focused = focused_id
            .and_then(|id| {
                self.items
                    .iter()
                    .position(|item| item.id == id && item.enabled)
            })
            .or_else(|| self.items.iter().position(|item| item.enabled))
            .unwrap_or(0);
        self.ensure_visible();
    }

    pub fn focused_item(&self) -> Option<&MenuItem> {
        self.items.get(self.focused)
    }

    pub fn focused_index(&self) -> usize {
        self.focused
    }

    pub fn scroll(&self) -> usize {
        self.scroll
    }

    pub fn visible_range(&self) -> std::ops::Range<usize> {
        self.scroll..(self.scroll + self.visible_count).min(self.items.len())
    }

    fn move_focus(&mut self, direction: isize) {
        if self.items.is_empty() || !self.items.iter().any(|item| item.enabled) {
            self.focused = 0;
            self.scroll = 0;
            return;
        }
        let mut candidate = self.focused;
        for _ in 0..self.items.len() {
            candidate = if direction > 0 {
                (candidate + 1) % self.items.len()
            } else if candidate == 0 {
                self.items.len() - 1
            } else {
                candidate - 1
            };
            if self.items[candidate].enabled {
                self.focused = candidate;
                self.ensure_visible();
                return;
            }
        }
    }

    fn ensure_visible(&mut self) {
        if self.focused < self.scroll {
            self.scroll = self.focused;
        } else if self.focused >= self.scroll + self.visible_count {
            self.scroll = self.focused + 1 - self.visible_count;
        }
        let maximum = self.items.len().saturating_sub(self.visible_count);
        self.scroll = self.scroll.min(maximum);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    FocusChanged(usize),
    Activated(String),
    Back,
    ExitRequested,
}

#[derive(Debug, Clone)]
pub struct MenuStack {
    screens: Vec<MenuList>,
}

impl MenuStack {
    pub fn new(root: MenuList) -> Self {
        Self {
            screens: vec![root],
        }
    }

    pub fn push(&mut self, screen: MenuList) {
        self.screens.push(screen);
    }

    pub fn pop(&mut self) -> bool {
        if self.screens.len() > 1 {
            self.screens.pop();
            true
        } else {
            false
        }
    }

    pub fn current(&self) -> &MenuList {
        &self.screens[self.screens.len() - 1]
    }

    pub fn current_mut(&mut self) -> &mut MenuList {
        let index = self.screens.len() - 1;
        &mut self.screens[index]
    }

    pub fn depth(&self) -> usize {
        self.screens.len()
    }

    pub fn handle(&mut self, settings: &ControlSettings, input: &InputSnapshot) -> Vec<UiEvent> {
        let mut events = Vec::new();
        if just_pressed(settings, input, Action::Up) {
            self.current_mut().move_previous();
            events.push(UiEvent::FocusChanged(self.current().focused_index()));
        }
        if just_pressed(settings, input, Action::Down) {
            self.current_mut().move_next();
            events.push(UiEvent::FocusChanged(self.current().focused_index()));
        }
        if just_pressed(settings, input, Action::Confirm) {
            if let Some(item) = self.current().focused_item() {
                if item.enabled {
                    events.push(UiEvent::Activated(item.id.clone()));
                }
            }
        }
        if just_pressed(settings, input, Action::Cancel)
            || just_pressed(settings, input, Action::Pause)
        {
            if self.pop() {
                events.push(UiEvent::Back);
            } else {
                events.push(UiEvent::ExitRequested);
            }
        }
        events
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputDevice {
    Keyboard,
    Gamepad(GamepadId),
    Mouse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromptKeys {
    pub navigate: &'static str,
    pub confirm: &'static str,
    pub cancel: &'static str,
}

#[derive(Debug, Clone)]
pub struct PromptModel {
    pub device: InputDevice,
}

impl Default for PromptModel {
    fn default() -> Self {
        Self {
            device: InputDevice::Keyboard,
        }
    }
}

impl PromptModel {
    pub fn update(&mut self, input: &InputSnapshot) {
        const KEYS: [Key; 17] = [
            Key::Enter,
            Key::Escape,
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Space,
            Key::Backspace,
            Key::W,
            Key::A,
            Key::S,
            Key::D,
            Key::J,
            Key::K,
            Key::L,
            Key::I,
            Key::R,
        ];
        const BUTTONS: [GamepadButton; 8] = [
            GamepadButton::South,
            GamepadButton::East,
            GamepadButton::Start,
            GamepadButton::Select,
            GamepadButton::DPadUp,
            GamepadButton::DPadDown,
            GamepadButton::DPadLeft,
            GamepadButton::DPadRight,
        ];
        if KEYS
            .into_iter()
            .any(|key| input.key(key) == ButtonState::JustPressed)
        {
            self.device = InputDevice::Keyboard;
        }
        if BUTTONS
            .into_iter()
            .any(|button| input.any_gamepad_button(button) == ButtonState::JustPressed)
        {
            self.device = InputDevice::Gamepad(input.gamepad_ids().next().unwrap_or(GamepadId(0)));
        }
        if input.mouse_button(MouseButton::Left) == ButtonState::JustPressed {
            self.device = InputDevice::Mouse;
        }
        if let InputDevice::Gamepad(id) = self.device {
            if !input.gamepad_connected(id) {
                self.device = InputDevice::Keyboard;
            }
        }
    }

    pub fn prompts(&self) -> PromptKeys {
        match self.device {
            InputDevice::Keyboard => PromptKeys {
                navigate: "ui.prompt.keyboard.navigate",
                confirm: "ui.prompt.keyboard.confirm",
                cancel: "ui.prompt.keyboard.cancel",
            },
            InputDevice::Gamepad(_) => PromptKeys {
                navigate: "ui.prompt.gamepad.navigate",
                confirm: "ui.prompt.gamepad.confirm",
                cancel: "ui.prompt.gamepad.cancel",
            },
            InputDevice::Mouse => PromptKeys {
                navigate: "ui.prompt.mouse.navigate",
                confirm: "ui.prompt.mouse.confirm",
                cancel: "ui.prompt.keyboard.cancel",
            },
        }
    }
}

fn just_pressed(settings: &ControlSettings, input: &InputSnapshot, action: Action) -> bool {
    settings.action_state(action, input) == ButtonState::JustPressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use syringa_p::input::Input;

    fn items(count: usize) -> Vec<MenuItem> {
        (0..count)
            .map(|index| MenuItem::new(&format!("item.{index}")))
            .collect()
    }

    #[test]
    fn focus_wraps_skips_disabled_and_scrolls() {
        let mut list = MenuList::new(items(8), 3);
        list.items[1].enabled = false;
        list.move_next();
        assert_eq!(list.focused_index(), 2);
        assert_eq!(list.scroll(), 0);
        list.move_next();
        assert_eq!(list.focused_index(), 3);
        assert_eq!(list.scroll(), 1);
        list.move_previous();
        list.move_previous();
        assert_eq!(list.focused_index(), 0);
        list.move_previous();
        assert_eq!(list.focused_index(), 7);
        assert_eq!(list.scroll(), 5);
    }

    #[test]
    fn replacing_items_preserves_focus_by_stable_id() {
        let mut list = MenuList::new(items(4), 3);
        list.move_next();
        list.move_next();
        list.replace_items(items(6));
        assert_eq!(list.focused_item().unwrap().id, "item.2");
        list.items[2].enabled = false;
        let updated = list.items.clone();
        list.replace_items(updated);
        assert_eq!(list.focused_item().unwrap().id, "item.0");
    }

    #[test]
    fn keyboard_and_gamepad_activate_the_same_item() {
        let settings = ControlSettings::default();
        let mut input = Input::new();
        input.set_key(Key::ArrowDown, true);
        let down = input.snapshot();
        let mut menu = MenuStack::new(MenuList::new(items(3), 3));
        menu.handle(&settings, &down);
        input.set_key(Key::ArrowDown, false);
        input.snapshot();
        input.set_key(Key::Enter, true);
        let keyboard = menu.handle(&settings, &input.snapshot());
        assert_eq!(keyboard, [UiEvent::Activated("item.1".to_owned())]);
        let id = GamepadId(1);
        input.connect_gamepad(id);
        input.set_gamepad_button(id, GamepadButton::South, true);
        let gamepad = menu.handle(&settings, &input.snapshot());
        assert_eq!(gamepad, keyboard);
    }

    #[test]
    fn back_restores_parent_focus_and_scroll() {
        let mut menu = MenuStack::new(MenuList::new(items(6), 3));
        menu.current_mut().move_next();
        menu.current_mut().move_next();
        menu.push(MenuList::new(items(2), 2));
        assert_eq!(menu.current().focused_index(), 0);
        assert!(menu.pop());
        assert_eq!(menu.current().focused_index(), 2);
        assert_eq!(menu.current().scroll(), 0);
    }

    #[test]
    fn prompts_follow_device_and_hotplug_without_moving_focus() {
        let mut input = Input::new();
        let id = GamepadId(4);
        input.connect_gamepad(id);
        input.set_gamepad_button(id, GamepadButton::South, true);
        let mut prompts = PromptModel::default();
        prompts.update(&input.snapshot());
        assert_eq!(prompts.device, InputDevice::Gamepad(id));
        assert!(prompts.prompts().confirm.contains("gamepad"));
        input.disconnect_gamepad(id);
        prompts.update(&input.snapshot());
        assert_eq!(prompts.device, InputDevice::Keyboard);
    }
}
