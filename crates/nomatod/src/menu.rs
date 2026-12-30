use std::time::Duration;

use syringa_p::input::{ButtonState, InputSnapshot};
use syringa_p::time::{FixedClock, FrameTiming};

use crate::arsenal::ArsenalScreen;
use crate::campaign_flow::{CampaignState, FlowCommand, FlowError};
use crate::campaign_screens::CampaignScreens;
use crate::controls::{Action, ControlSettings};
use crate::inventory::BrigadeInventory;
use crate::results::{ResultAction, ResultKind, ResultModel, ResultScreen};
use crate::settings::SettingsMenu;
use crate::ui_navigation::{MenuItem, MenuList};

const MAIN_ITEMS: [&str; 4] = ["continue", "start", "settings", "quit"];
const PAUSE_ITEMS: [&str; 5] = ["resume", "restart", "settings", "equipment", "return"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuView {
    MainMenu,
    Campaign,
    Gameplay,
    Pause,
    Settings,
    Equipment,
    Results,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsReturn {
    MainMenu,
    Pause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEvent {
    Started,
    Continued,
    CampaignStateChanged(CampaignState),
    Paused,
    Resumed,
    RestartAttempt,
    SettingsOpened,
    SettingsClosed,
    EquipmentOpened,
    EquipmentClosed,
    ExitRequested,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntryModel {
    pub id: &'static str,
    pub enabled: bool,
    pub focused: bool,
}

#[derive(Debug, Clone)]
pub struct MenuController {
    screens: CampaignScreens,
    clock: FixedClock,
    view: MenuView,
    settings_return: SettingsReturn,
    main_menu: MenuList,
    pause_menu: MenuList,
    settings_menu: Option<SettingsMenu>,
    arsenal: Option<ArsenalScreen>,
    result: Option<ResultScreen>,
    continue_available: bool,
    exit_requested: bool,
}

impl MenuController {
    pub fn new(screens: CampaignScreens, clock: FixedClock, continue_available: bool) -> Self {
        let mut controller = Self {
            screens,
            clock,
            view: MenuView::MainMenu,
            settings_return: SettingsReturn::MainMenu,
            main_menu: MenuList::new(main_items(continue_available), 4),
            pause_menu: MenuList::new(pause_items(), 5),
            settings_menu: None,
            arsenal: None,
            result: None,
            continue_available,
            exit_requested: false,
        };
        controller.synchronize();
        controller
    }

    pub fn handle_input(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        inventory: &mut BrigadeInventory,
    ) -> Result<Vec<MenuEvent>, FlowError> {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        if self.view == MenuView::Settings {
            if let Some(menu) = self.settings_menu.as_mut() {
                let was_capturing = menu.capturing().is_some();
                menu.handle_input(input);
                let capturing = menu.capturing().is_some();
                let close = [Action::Cancel, Action::Pause].into_iter().any(|action| {
                    menu.settings().controls.action_state(action, input) == ButtonState::JustPressed
                });
                if !was_capturing && !capturing && close {
                    self.close_settings();
                    return Ok(vec![MenuEvent::SettingsClosed]);
                }
            } else if pressed(Action::Cancel) || pressed(Action::Pause) {
                self.close_settings();
                return Ok(vec![MenuEvent::SettingsClosed]);
            }
            return Ok(Vec::new());
        }
        if self.view == MenuView::Equipment {
            return self.handle_equipment(settings, input, inventory);
        }
        if self.view == MenuView::Results {
            return self.handle_results(settings, input, inventory);
        }
        if self.screens.flow().state() == CampaignState::OperatorSelect && pressed(Action::Special)
        {
            self.open_equipment(inventory)?;
            self.screens
                .flow_mut()
                .command(FlowCommand::OpenEquipment, inventory)?;
            self.synchronize();
            return Ok(vec![MenuEvent::EquipmentOpened]);
        }
        match self.screens.flow().state() {
            CampaignState::MainMenu => self.handle_main_menu(pressed, inventory),
            CampaignState::Playing if pressed(Action::Pause) => {
                self.screens
                    .flow_mut()
                    .command(FlowCommand::Pause, inventory)?;
                self.view = MenuView::Pause;
                self.pause_menu = MenuList::new(pause_items(), 5);
                self.clock.set_paused(true);
                Ok(vec![MenuEvent::Paused])
            }
            CampaignState::Playing => Ok(Vec::new()),
            CampaignState::Paused if pressed(Action::Pause) || pressed(Action::Cancel) => {
                self.resume(inventory)
            }
            CampaignState::Paused => self.handle_pause_menu(pressed, inventory),
            CampaignState::LevelSelect
            | CampaignState::OperatorSelect
            | CampaignState::Briefing => {
                let state = self.screens.handle_input(settings, input, inventory)?;
                self.synchronize();
                Ok(vec![MenuEvent::CampaignStateChanged(state)])
            }
            _ => Ok(Vec::new()),
        }
    }

    pub fn advance(&mut self, elapsed: Duration) -> FrameTiming {
        self.clock.advance(elapsed)
    }

    pub fn synchronize(&mut self) {
        self.view = match self.screens.flow().state() {
            CampaignState::MainMenu => MenuView::MainMenu,
            CampaignState::Playing => MenuView::Gameplay,
            CampaignState::Paused => MenuView::Pause,
            CampaignState::Equipment => MenuView::Equipment,
            CampaignState::Dead | CampaignState::Results | CampaignState::CampaignComplete => {
                MenuView::Results
            }
            _ => MenuView::Campaign,
        };
        self.clock
            .set_paused(self.screens.flow().state() != CampaignState::Playing);
    }

    pub fn set_continue_available(&mut self, available: bool) {
        self.continue_available = available;
        self.main_menu.replace_items(main_items(available));
    }

    pub fn main_entries(&self) -> Vec<MenuEntryModel> {
        entries(
            &self.main_menu,
            &MAIN_ITEMS,
            self.continue_available,
            Some("continue"),
        )
    }

    pub fn pause_entries(&self) -> Vec<MenuEntryModel> {
        entries(&self.pause_menu, &PAUSE_ITEMS, true, None)
    }

    pub fn screens(&self) -> &CampaignScreens {
        &self.screens
    }

    pub fn screens_mut(&mut self) -> &mut CampaignScreens {
        &mut self.screens
    }

    pub fn clock(&self) -> &FixedClock {
        &self.clock
    }

    pub fn view(&self) -> MenuView {
        self.view
    }

    pub fn settings_return(&self) -> SettingsReturn {
        self.settings_return
    }

    pub fn settings_menu(&self) -> Option<&SettingsMenu> {
        self.settings_menu.as_ref()
    }

    pub fn settings_menu_mut(&mut self) -> Option<&mut SettingsMenu> {
        self.settings_menu.as_mut()
    }

    pub fn set_settings_menu(&mut self, menu: SettingsMenu) {
        self.settings_menu = Some(menu);
    }

    pub fn arsenal(&self) -> Option<&ArsenalScreen> {
        self.arsenal.as_ref()
    }

    pub fn show_result(
        &mut self,
        model: ResultModel,
        inventory: &mut BrigadeInventory,
    ) -> Result<(), FlowError> {
        let command = match model.kind {
            ResultKind::Death(_) => Some(FlowCommand::Died),
            ResultKind::Evacuation => Some(FlowCommand::Evacuated),
            ResultKind::CampaignComplete => None,
        };
        if let Some(command) = command {
            self.screens.flow_mut().command(command, inventory)?;
        }
        self.result = Some(ResultScreen::new(model));
        self.view = MenuView::Results;
        self.clock.set_paused(true);
        Ok(())
    }

    pub fn result(&self) -> Option<&ResultScreen> {
        self.result.as_ref()
    }

    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    fn handle_main_menu(
        &mut self,
        pressed: impl Fn(Action) -> bool,
        inventory: &mut BrigadeInventory,
    ) -> Result<Vec<MenuEvent>, FlowError> {
        if pressed(Action::Up) {
            self.main_menu.move_previous();
        }
        if pressed(Action::Down) {
            self.main_menu.move_next();
        }
        if !pressed(Action::Confirm) {
            return Ok(Vec::new());
        }
        let Some(item) = self.main_menu.focused_item().map(|item| item.id.as_str()) else {
            return Ok(Vec::new());
        };
        match item {
            "continue" | "start" => {
                let continued = item == "continue";
                self.screens
                    .flow_mut()
                    .command(FlowCommand::Confirm, inventory)?;
                self.screens.sync_progress();
                self.synchronize();
                Ok(vec![if continued {
                    MenuEvent::Continued
                } else {
                    MenuEvent::Started
                }])
            }
            "settings" => {
                self.settings_return = SettingsReturn::MainMenu;
                self.view = MenuView::Settings;
                Ok(vec![MenuEvent::SettingsOpened])
            }
            "quit" => {
                self.exit_requested = true;
                Ok(vec![MenuEvent::ExitRequested])
            }
            _ => Ok(Vec::new()),
        }
    }

    fn handle_pause_menu(
        &mut self,
        pressed: impl Fn(Action) -> bool,
        inventory: &mut BrigadeInventory,
    ) -> Result<Vec<MenuEvent>, FlowError> {
        if pressed(Action::Up) {
            self.pause_menu.move_previous();
        }
        if pressed(Action::Down) {
            self.pause_menu.move_next();
        }
        if !pressed(Action::Confirm) {
            return Ok(Vec::new());
        }
        let Some(item) = self.pause_menu.focused_item().map(|item| item.id.as_str()) else {
            return Ok(Vec::new());
        };
        match item {
            "resume" => self.resume(inventory),
            "restart" => {
                self.screens
                    .flow_mut()
                    .command(FlowCommand::Restart, inventory)?;
                self.synchronize();
                Ok(vec![MenuEvent::RestartAttempt])
            }
            "settings" => {
                self.settings_return = SettingsReturn::Pause;
                self.view = MenuView::Settings;
                Ok(vec![MenuEvent::SettingsOpened])
            }
            "equipment" => {
                self.open_equipment(inventory)?;
                Ok(vec![MenuEvent::EquipmentOpened])
            }
            "return" => {
                self.screens
                    .flow_mut()
                    .command(FlowCommand::Cancel, inventory)?;
                self.synchronize();
                Ok(vec![MenuEvent::CampaignStateChanged(
                    CampaignState::OperatorSelect,
                )])
            }
            _ => Ok(Vec::new()),
        }
    }

    fn resume(&mut self, inventory: &mut BrigadeInventory) -> Result<Vec<MenuEvent>, FlowError> {
        self.screens
            .flow_mut()
            .command(FlowCommand::Pause, inventory)?;
        self.synchronize();
        Ok(vec![MenuEvent::Resumed])
    }

    fn handle_results(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        inventory: &mut BrigadeInventory,
    ) -> Result<Vec<MenuEvent>, FlowError> {
        let action = self
            .result
            .as_mut()
            .expect("results view always has a result screen")
            .choose_action(settings, input);
        let Some(action) = action else {
            return Ok(Vec::new());
        };
        if action == ResultAction::Retry {
            self.screens
                .flow_mut()
                .command(FlowCommand::Restart, inventory)?;
            self.result = None;
            self.synchronize();
            return Ok(vec![MenuEvent::RestartAttempt]);
        }
        let kind = self.result.as_ref().unwrap().model().kind;
        let command = if action == ResultAction::Return && kind != ResultKind::CampaignComplete {
            FlowCommand::Cancel
        } else {
            FlowCommand::Confirm
        };
        self.screens.flow_mut().command(command, inventory)?;
        if action == ResultAction::Continue
            && self.screens.flow().state() == CampaignState::CampaignComplete
        {
            let previous = self.result.as_ref().unwrap().model().clone();
            self.result = Some(ResultScreen::new(ResultModel {
                kind: ResultKind::CampaignComplete,
                title: "ui.campaign_complete.title".to_owned(),
                detail: "ui.results.campaign_complete_detail".to_owned(),
                attempt: previous.attempt,
                operator: previous.operator.clone(),
                artifacts: inventory.arsenal().iter().cloned().collect(),
            }));
        } else {
            self.result = None;
            self.screens.sync_progress();
            self.synchronize();
        }
        Ok(vec![MenuEvent::CampaignStateChanged(
            self.screens.flow().state(),
        )])
    }

    fn open_equipment(&mut self, inventory: &BrigadeInventory) -> Result<(), FlowError> {
        self.arsenal = Some(ArsenalScreen::new(inventory)?);
        self.view = MenuView::Equipment;
        Ok(())
    }

    fn handle_equipment(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        inventory: &mut BrigadeInventory,
    ) -> Result<Vec<MenuEvent>, FlowError> {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        if pressed(Action::Cancel) || pressed(Action::Special) {
            if self.screens.flow().state() == CampaignState::Equipment {
                self.screens
                    .flow_mut()
                    .command(FlowCommand::Cancel, inventory)?;
            }
            self.arsenal = None;
            self.synchronize();
            return Ok(vec![MenuEvent::EquipmentClosed]);
        }
        self.arsenal
            .as_mut()
            .expect("equipment view always has an arsenal")
            .handle_input(settings, input, inventory)?;
        Ok(Vec::new())
    }

    fn close_settings(&mut self) {
        self.view = match self.settings_return {
            SettingsReturn::MainMenu => MenuView::MainMenu,
            SettingsReturn::Pause => MenuView::Pause,
        };
    }
}

fn main_items(continue_available: bool) -> Vec<MenuItem> {
    MAIN_ITEMS
        .into_iter()
        .map(|id| MenuItem {
            id: id.to_owned(),
            enabled: id != "continue" || continue_available,
        })
        .collect()
}

fn pause_items() -> Vec<MenuItem> {
    PAUSE_ITEMS.into_iter().map(MenuItem::new).collect()
}

fn entries(
    menu: &MenuList,
    ids: &[&'static str],
    enabled: bool,
    disabled: Option<&str>,
) -> Vec<MenuEntryModel> {
    ids.iter()
        .map(|id| MenuEntryModel {
            id,
            enabled: enabled || disabled != Some(*id),
            focused: menu.focused_item().is_some_and(|item| item.id == *id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use syringa_p::input::{GamepadId, Input};
    use syringa_p::physics::{Aabb, Vec2 as PhysicsVec2};
    use syringa_p::time::FixedClockConfig;

    use crate::content::{
        Briefing, ContentBundle, DamageType, GaitStyle, Id, Level, MovementProfile, Operator,
        OperatorRole, Rect, TriggerZone, Vec2, VectorAppearance,
    };
    use crate::health::LevelSession;
    use crate::inventory::{InventoryError, InventoryPhase};
    use crate::movement::MovementParameters;

    use super::*;

    #[derive(Clone, Copy)]
    enum Source {
        Keyboard,
        Gamepad(GamepadId),
    }

    fn operators() -> Vec<Operator> {
        (0..6)
            .map(|index| Operator {
                id: Id(format!("operator.op{index}")),
                name: format!("operator.op{index}.name"),
                description: format!("operator.op{index}.description"),
                age: 22,
                role: OperatorRole::General,
                quotes: Vec::new(),
                movement: MovementProfile {
                    run_speed: 8.0,
                    ground_acceleration: 60.0,
                    air_control: 0.5,
                    jump_speed: 15.0,
                    gait: GaitStyle::Balanced,
                },
                damage_specialization: DamageType::Kinetic,
                starting_artifacts: Vec::new(),
                appearance: VectorAppearance { shapes: Vec::new() },
            })
            .collect()
    }

    fn levels() -> Vec<Level> {
        (0..2)
            .map(|index| Level {
                id: Id(format!("level.{index}")),
                order: index + 1,
                title: format!("level.{index}.title"),
                briefing: Briefing {
                    summary: format!("level.{index}.summary"),
                    intel: Vec::new(),
                },
                music_id: Id("music.test".to_owned()),
                bounds: Rect {
                    min: Vec2 { x: 0.0, y: 0.0 },
                    max: Vec2 { x: 20.0, y: 10.0 },
                },
                player_spawn: Vec2 { x: 1.0, y: 1.0 },
                visual_layers: Vec::new(),
                geometry: Vec::new(),
                spawns: Vec::new(),
                extraction: TriggerZone {
                    bounds: Rect {
                        min: Vec2 { x: 18.0, y: 1.0 },
                        max: Vec2 { x: 19.0, y: 3.0 },
                    },
                },
                interactives: Vec::new(),
                rewards: Vec::new(),
            })
            .collect()
    }

    fn controller(continue_available: bool) -> (MenuController, BrigadeInventory) {
        let operators = operators();
        let inventory = BrigadeInventory::from_content(&ContentBundle {
            schema_version: 1,
            operators: operators.clone(),
            weapons: Vec::new(),
            artifacts: Vec::new(),
            compatibility: Vec::new(),
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        })
        .unwrap();
        let screens = CampaignScreens::new(levels(), operators, 6).unwrap();
        let clock = FixedClock::new(FixedClockConfig {
            fixed_step: Duration::from_millis(10),
            max_frame_time: Duration::from_millis(100),
            max_steps_per_frame: 5,
        })
        .unwrap();
        (
            MenuController::new(screens, clock, continue_available),
            inventory,
        )
    }

    fn tap(
        source: Source,
        input: &mut Input,
        settings: &ControlSettings,
        controller: &mut MenuController,
        inventory: &mut BrigadeInventory,
        action: Action,
    ) -> Vec<MenuEvent> {
        let binding = &settings.bindings[&action];
        match source {
            Source::Keyboard => input.set_key(binding.keyboard[0], true),
            Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], true),
        }
        let events = controller
            .handle_input(settings, &input.snapshot(), inventory)
            .unwrap();
        match source {
            Source::Keyboard => input.set_key(binding.keyboard[0], false),
            Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
        }
        input.snapshot();
        events
    }

    fn start_playing(source: Source) -> (MenuController, BrigadeInventory, Input, ControlSettings) {
        let (mut controller, mut inventory) = controller(false);
        let settings = ControlSettings::default();
        let mut input = Input::new();
        for action in [
            Action::Confirm,
            Action::Confirm,
            Action::Confirm,
            Action::Confirm,
        ] {
            tap(
                source,
                &mut input,
                &settings,
                &mut controller,
                &mut inventory,
                action,
            );
        }
        assert_eq!(controller.view(), MenuView::Gameplay);
        (controller, inventory, input, settings)
    }

    #[test]
    fn pause_stops_clock_retry_resets_session_and_return_unlocks_operator() {
        let source = Source::Keyboard;
        let (mut controller, mut inventory, mut input, settings) = start_playing(source);
        assert_eq!(controller.advance(Duration::from_millis(35)).updates, 3);
        assert_eq!(
            tap(
                source,
                &mut input,
                &settings,
                &mut controller,
                &mut inventory,
                Action::Pause,
            ),
            [MenuEvent::Paused]
        );
        assert_eq!(controller.advance(Duration::from_secs(60)).updates, 0);
        assert_eq!(controller.clock().tick().get(), 3);
        assert_eq!(
            inventory.select_operator(&Id("operator.op1".to_owned())),
            Err(InventoryError::OperatorLockedDuringLevel)
        );
        assert_eq!(
            controller.screens().flow().attempt_operator().unwrap().0,
            "operator.op0"
        );

        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Down,
        );
        let events = tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Confirm,
        );
        assert_eq!(events, [MenuEvent::RestartAttempt]);
        assert_eq!(controller.view(), MenuView::Gameplay);
        assert_eq!(inventory.phase(), InventoryPhase::InLevel);
        let mut session = LevelSession::new(
            Aabb::new(PhysicsVec2::new(0.0, 1.0), PhysicsVec2::new(1.0, 3.0)),
            MovementParameters::default(),
            100,
            30,
            -10.0,
        );
        session.tick();
        if events.contains(&MenuEvent::RestartAttempt) {
            session.restart_attempt();
        }
        assert_eq!(session.runtime.tick, 0);
        assert_eq!(session.attempts, 2);

        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Pause,
        );
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Up,
        );
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Confirm,
        );
        assert_eq!(controller.view(), MenuView::Campaign);
        assert_eq!(inventory.phase(), InventoryPhase::BetweenLevels);
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Right,
        );
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Confirm,
        );
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Confirm,
        );
        assert_eq!(
            controller.screens().flow().attempt_operator().unwrap().0,
            "operator.op1"
        );
    }

    #[test]
    fn keyboard_and_gamepad_share_main_settings_continue_and_quit_paths() {
        for source in [Source::Keyboard, Source::Gamepad(GamepadId(4))] {
            let (mut controller, mut inventory) = controller(true);
            let settings = ControlSettings::default();
            let mut input = Input::new();
            assert!(controller.main_entries()[0].focused);
            assert_eq!(
                tap(
                    source,
                    &mut input,
                    &settings,
                    &mut controller,
                    &mut inventory,
                    Action::Confirm,
                ),
                [MenuEvent::Continued]
            );
            assert_eq!(
                controller.screens().flow().state(),
                CampaignState::LevelSelect
            );
            tap(
                source,
                &mut input,
                &settings,
                &mut controller,
                &mut inventory,
                Action::Cancel,
            );
            for _ in 0..2 {
                tap(
                    source,
                    &mut input,
                    &settings,
                    &mut controller,
                    &mut inventory,
                    Action::Down,
                );
            }
            assert_eq!(
                tap(
                    source,
                    &mut input,
                    &settings,
                    &mut controller,
                    &mut inventory,
                    Action::Confirm,
                ),
                [MenuEvent::SettingsOpened]
            );
            assert_eq!(controller.settings_return(), SettingsReturn::MainMenu);
            assert_eq!(
                tap(
                    source,
                    &mut input,
                    &settings,
                    &mut controller,
                    &mut inventory,
                    Action::Cancel,
                ),
                [MenuEvent::SettingsClosed]
            );
            tap(
                source,
                &mut input,
                &settings,
                &mut controller,
                &mut inventory,
                Action::Down,
            );
            assert_eq!(
                tap(
                    source,
                    &mut input,
                    &settings,
                    &mut controller,
                    &mut inventory,
                    Action::Confirm,
                ),
                [MenuEvent::ExitRequested]
            );
            assert!(controller.exit_requested());
        }
    }

    #[test]
    fn pause_settings_return_to_pause_without_advancing_simulation() {
        let source = Source::Gamepad(GamepadId(8));
        let (mut controller, mut inventory, mut input, settings) = start_playing(source);
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Pause,
        );
        for _ in 0..2 {
            tap(
                source,
                &mut input,
                &settings,
                &mut controller,
                &mut inventory,
                Action::Down,
            );
        }
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Confirm,
        );
        assert_eq!(controller.view(), MenuView::Settings);
        assert_eq!(controller.settings_return(), SettingsReturn::Pause);
        assert_eq!(controller.advance(Duration::from_secs(1)).updates, 0);
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Cancel,
        );
        assert_eq!(controller.view(), MenuView::Pause);
        tap(
            source,
            &mut input,
            &settings,
            &mut controller,
            &mut inventory,
            Action::Cancel,
        );
        assert_eq!(controller.view(), MenuView::Gameplay);
        assert_eq!(controller.advance(Duration::from_millis(10)).updates, 1);
    }
}
