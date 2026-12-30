use std::cell::RefCell;
use std::error::Error;
use std::fmt;
use std::rc::Rc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::text::VectorFont;
use syringa_p::input::InputSnapshot;
use syringa_p::time::{FixedClock, FixedClockConfig, Tick};

use crate::bombardier::TessaProfile;
use crate::campaign_enemies::embedded_levels;
use crate::campaign_screens::CampaignScreens;
use crate::content::{
    ArtifactCatalog, ContentBundle, DamageType, Id, Localization, MovementProfile, Operator,
    OperatorRole, VectorAppearance,
};
use crate::fighter::JaeProfile;
use crate::generalist::RinProfile;
use crate::inventory::BrigadeInventory;
use crate::localization::Localizer;
use crate::mage::MiraProfile;
use crate::marksman::ArdenProfile;
use crate::menu::MenuController;
use crate::menu_visual::draw_menu;
use crate::results::ResultModel;
use crate::roboticist::IvoProfile;
use crate::settings::{GameSettings, SettingsMenu};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationError(pub String);

impl fmt::Display for ApplicationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ApplicationError {}

pub struct NomatodApplication {
    menu: MenuController,
    settings: GameSettings,
    inventory: BrigadeInventory,
    localizer: Localizer,
    font: VectorFont<'static>,
    failure: Rc<RefCell<Option<String>>>,
}

impl NomatodApplication {
    pub fn new() -> Result<Self, ApplicationError> {
        let artifacts = ArtifactCatalog::load_embedded()
            .map_err(|error| ApplicationError(format!("embedded artifacts: {error}")))?;
        let localization: Localization =
            serde_json::from_str(include_str!("../content/locales/en.json"))
                .map_err(|error| ApplicationError(format!("embedded English locale: {error}")))?;
        let levels = embedded_levels();
        let operators = embedded_operators();
        let content = ContentBundle {
            schema_version: 1,
            operators: operators.clone(),
            weapons: artifacts.weapons,
            artifacts: artifacts.artifacts,
            compatibility: artifacts.compatibility,
            enemies: Vec::new(),
            levels: levels.clone(),
            localizations: vec![localization],
            music: Vec::new(),
        };
        let inventory = BrigadeInventory::from_content(&content)
            .map_err(|error| ApplicationError(format!("initial inventory: {error}")))?;
        let screens = CampaignScreens::new(levels, operators, 6)
            .map_err(|error| ApplicationError(format!("campaign screens: {error}")))?;
        let clock = FixedClock::new(FixedClockConfig::default())
            .map_err(|error| ApplicationError(format!("application clock: {error}")))?;
        let mut menu = MenuController::new(screens, clock, false);
        let settings = GameSettings::default();
        menu.set_settings_menu(SettingsMenu::new(settings.clone(), vec!["en".to_owned()]));
        let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
            .map_err(|error| ApplicationError(format!("English UI localization: {error}")))?;
        let font = VectorFont::roboto()
            .map_err(|error| ApplicationError(format!("embedded vector font: {error}")))?;
        Ok(Self {
            menu,
            settings,
            inventory,
            localizer,
            font,
            failure: Rc::new(RefCell::new(None)),
        })
    }
}

impl NomatodApplication {
    pub fn show_result(&mut self, model: ResultModel) -> Result<(), ApplicationError> {
        self.menu
            .show_result(model, &mut self.inventory)
            .map_err(|error| ApplicationError(format!("result transition: {error}")))
    }

    fn fail(&mut self, context: &str, error: impl fmt::Display) -> WindowAction {
        *self.failure.borrow_mut() = Some(format!("{context}: {error}"));
        WindowAction::Exit
    }
}

impl Game for NomatodApplication {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        if let Err(error) =
            self.menu
                .handle_input(&self.settings.controls, input, &mut self.inventory)
        {
            return self.fail("menu input failed", error);
        }
        if let Some(settings_menu) = self.menu.settings_menu() {
            self.settings = settings_menu.settings().clone();
        }
        if self.menu.exit_requested() {
            WindowAction::Exit
        } else {
            WindowAction::Continue
        }
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        if let Err(error) = draw_menu(
            frame.scene_mut(),
            &self.font,
            &self.localizer,
            &self.menu,
            &self.inventory,
        ) {
            return self.fail("menu rendering failed", error);
        }
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            _ => WindowAction::Continue,
        }
    }
}

pub fn run() -> Result<(), ApplicationError> {
    let application = NomatodApplication::new()?;
    let failure = Rc::clone(&application.failure);
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod".to_owned(),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        application,
    )
    .map_err(|error| ApplicationError(error.to_string()))?;
    if let Some(error) = failure.borrow_mut().take() {
        Err(ApplicationError(error))
    } else {
        Ok(())
    }
}

fn embedded_operators() -> Vec<Operator> {
    vec![
        operator(
            "arden",
            22,
            OperatorRole::Marksman,
            DamageType::Kinetic,
            ArdenProfile::movement_profile(),
            "artifact.arden_rifle",
        ),
        operator(
            "mira",
            20,
            OperatorRole::Mage,
            DamageType::Arcane,
            MiraProfile::movement_profile(),
            "artifact.mira_staff",
        ),
        operator(
            "tessa",
            23,
            OperatorRole::Bombardier,
            DamageType::Explosive,
            TessaProfile::movement_profile(),
            "artifact.tessa_mortar",
        ),
        operator(
            "jae",
            21,
            OperatorRole::Fighter,
            DamageType::Kinetic,
            JaeProfile::movement_profile(),
            "artifact.jae_gauntlets",
        ),
        operator(
            "ivo",
            24,
            OperatorRole::Roboticist,
            DamageType::Electric,
            IvoProfile::movement_profile(),
            "artifact.ivo_hive",
        ),
        operator(
            "rin",
            19,
            OperatorRole::General,
            DamageType::Energy,
            RinProfile::movement_profile(),
            "artifact.rin_carbine",
        ),
    ]
}

fn operator(
    id: &str,
    age: u8,
    role: OperatorRole,
    specialization: DamageType,
    movement: MovementProfile,
    starting_artifact: &str,
) -> Operator {
    Operator {
        id: Id(format!("operator.{id}")),
        name: format!("operator.{id}.name"),
        description: format!("operator.{id}.description"),
        age,
        role,
        quotes: vec![format!("operator.{id}.quote.1")],
        movement,
        damage_specialization: specialization,
        starting_artifacts: vec![Id(starting_artifact.to_owned())],
        appearance: VectorAppearance { shapes: Vec::new() },
    }
}

#[cfg(test)]
mod tests {
    use syringa_p::app::WindowSize;
    use syringa_p::input::{GamepadButton, GamepadId, Input, Key};

    use crate::campaign_flow::CampaignState;
    use crate::controls::Action;
    use crate::health::DeathCause;
    use crate::inventory::InventoryPhase;
    use crate::menu::MenuView;
    use crate::results::ResultKind;

    use super::*;

    fn window_state() -> WindowState {
        WindowState {
            size: WindowSize::new(1280, 720),
            focused: true,
            suspended: false,
            close_requested: false,
        }
    }

    fn update(
        application: &mut NomatodApplication,
        input: &mut Input,
        tick: &mut u64,
    ) -> WindowAction {
        *tick += 1;
        application.update(Tick(*tick), &input.snapshot())
    }

    fn tap_key(application: &mut NomatodApplication, input: &mut Input, tick: &mut u64, key: Key) {
        input.set_key(key, true);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
        input.set_key(key, false);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
    }

    fn tap_button(
        application: &mut NomatodApplication,
        input: &mut Input,
        tick: &mut u64,
        id: GamepadId,
        button: GamepadButton,
    ) {
        input.set_gamepad_button(id, button, true);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
        input.set_gamepad_button(id, button, false);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
    }

    fn state(application: &NomatodApplication) -> CampaignState {
        application.menu.screens().flow().state()
    }

    fn result_model(application: &NomatodApplication, kind: ResultKind) -> ResultModel {
        let (title, detail) = match kind {
            ResultKind::Death(_) => ("ui.death.title", "ui.death.damage"),
            ResultKind::Evacuation => ("ui.results.title", "ui.results.evacuated"),
            ResultKind::CampaignComplete => (
                "ui.campaign_complete.title",
                "ui.results.campaign_complete_detail",
            ),
        };
        ResultModel {
            kind,
            title: title.to_owned(),
            detail: detail.to_owned(),
            attempt: 1,
            operator: application.inventory.active_operator().clone(),
            artifacts: Vec::new(),
        }
    }

    fn focused_artifact(application: &NomatodApplication) -> Id {
        application
            .menu
            .arsenal()
            .unwrap()
            .model(&application.inventory)
            .unwrap()
            .items
            .into_iter()
            .find(|item| item.focused)
            .unwrap()
            .id
    }

    #[test]
    fn application_starts_at_main_menu_with_embedded_campaign() {
        let application = NomatodApplication::new().unwrap();
        assert_eq!(application.menu.view(), MenuView::MainMenu);
        assert_eq!(
            application.menu.screens().flow().state(),
            CampaignState::MainMenu
        );
        assert_eq!(application.menu.screens().visible_level_items().len(), 5);
        assert_eq!(
            application
                .menu
                .screens()
                .operator_cards(&application.inventory)
                .unwrap()
                .len(),
            6
        );
    }

    #[test]
    fn ticks_and_presented_frames_do_not_request_exit() {
        let mut application = NomatodApplication::new().unwrap();
        assert_eq!(
            application.update(Tick(1), &InputSnapshot::default()),
            WindowAction::Continue
        );
        assert_eq!(
            application.event(PlatformEvent::FramePresented, &window_state()),
            WindowAction::Continue
        );
    }

    #[test]
    fn keyboard_input_navigates_campaign_pause_and_back() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        for _ in 0..5 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::Briefing);
        assert_eq!(application.inventory.active_operator().0, "operator.rin");
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::Playing);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Paused);
        assert_eq!(application.menu.view(), MenuView::Pause);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Playing);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(state(&application), CampaignState::MainMenu);
    }

    #[test]
    fn gamepad_input_preserves_selection_across_hotplug() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(9);
        input.connect_gamepad(first);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::DPadRight,
            );
        }
        assert_eq!(
            application.menu.screens().flow().selected_operator_index(),
            2
        );
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(10);
        input.connect_gamepad(second);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::DPadRight,
        );
        assert_eq!(
            application.menu.screens().flow().selected_operator_index(),
            3
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert_eq!(state(&application), CampaignState::Briefing);
        assert_eq!(application.inventory.active_operator().0, "operator.jae");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::Start,
        );
        assert_eq!(state(&application), CampaignState::Paused);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::Playing);
    }

    #[test]
    fn gamepad_death_results_support_hotplug_retry_and_return() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(31);
        input.connect_gamepad(first);
        for _ in 0..4 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        application
            .show_result(result_model(
                &application,
                ResultKind::Death(DeathCause::Damage),
            ))
            .unwrap();
        assert_eq!(state(&application), CampaignState::Dead);
        assert_eq!(application.menu.view(), MenuView::Results);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::DPadDown,
        );
        assert_eq!(application.menu.result().unwrap().focused_item(), "return");
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(32);
        input.connect_gamepad(second);
        assert_eq!(application.menu.result().unwrap().focused_item(), "return");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::DPadUp,
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert_eq!(state(&application), CampaignState::Playing);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        application
            .show_result(result_model(
                &application,
                ResultKind::Death(DeathCause::Damage),
            ))
            .unwrap();
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        assert_eq!(application.inventory.phase(), InventoryPhase::BetweenLevels);
    }

    #[test]
    fn evacuation_results_complete_full_campaign_ui_route() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..5 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            assert_eq!(state(&application), CampaignState::Playing);
            if level == 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::Escape);
                for _ in 0..2 {
                    tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
                }
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
                assert_eq!(application.menu.view(), MenuView::Settings);
                tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
                assert_eq!(application.menu.view(), MenuView::Equipment);
                tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
                tap_key(&mut application, &mut input, &mut tick, Key::Escape);
            }
            application
                .show_result(result_model(&application, ResultKind::Evacuation))
                .unwrap();
            assert_eq!(application.menu.view(), MenuView::Results);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            if level < 4 {
                assert_eq!(state(&application), CampaignState::LevelSelect);
            } else {
                assert_eq!(state(&application), CampaignState::CampaignComplete);
                assert_eq!(
                    application.menu.result().unwrap().model().kind,
                    ResultKind::CampaignComplete
                );
            }
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        assert_eq!(application.menu.screens().flow().completed_levels(), 5);
        assert!(
            application
                .menu
                .screens()
                .visible_level_items()
                .iter()
                .all(|level| level.completed)
        );
    }

    #[test]
    fn settings_update_live_preferences_and_controls() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        let original_volume = application.settings.preferences.music_volume;
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(application.menu.view(), MenuView::Settings);
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        assert_ne!(
            application.settings.preferences.music_volume,
            original_volume
        );
        for _ in 0..17 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(
            application.menu.settings_menu().unwrap().capturing(),
            Some(Action::Confirm)
        );
        tap_key(&mut application, &mut input, &mut tick, Key::O);
        assert!(
            application.settings.controls.bindings[&Action::Confirm]
                .keyboard
                .contains(&Key::O)
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(application.menu.view(), MenuView::MainMenu);
        tap_key(&mut application, &mut input, &mut tick, Key::O);
        assert_eq!(application.menu.view(), MenuView::Settings);
    }

    #[test]
    fn gamepad_equipment_survives_hotplug_between_levels() {
        let mut application = NomatodApplication::new().unwrap();
        application
            .inventory
            .unlock_artifact(&Id("artifact.needle_carbine".to_owned()))
            .unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(21);
        input.connect_gamepad(first);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::North,
        );
        assert_eq!(state(&application), CampaignState::Equipment);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::DPadRight,
        );
        let focused = focused_artifact(&application);
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(22);
        input.connect_gamepad(second);
        assert_eq!(focused_artifact(&application), focused);
        for _ in 0..application.inventory.arsenal().len() {
            if focused_artifact(&application).0 == "artifact.needle_carbine" {
                break;
            }
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                second,
                GamepadButton::DPadDown,
            );
        }
        assert_eq!(focused_artifact(&application).0, "artifact.needle_carbine");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert!(
            application
                .inventory
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots
                .values()
                .any(|artifact| artifact.0 == "artifact.needle_carbine")
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        assert!(application.menu.arsenal().is_none());
    }

    #[test]
    fn pause_equipment_changes_only_active_operator_during_attempt() {
        let mut application = NomatodApplication::new().unwrap();
        application
            .inventory
            .unlock_artifact(&Id("artifact.needle_carbine".to_owned()))
            .unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        assert_eq!(state(&application), CampaignState::Playing);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        for _ in 0..3 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(application.menu.view(), MenuView::Equipment);
        let model = application
            .menu
            .arsenal()
            .unwrap()
            .model(&application.inventory)
            .unwrap();
        assert_eq!(model.phase, InventoryPhase::InLevel);
        assert!(model.operators.iter().all(|operator| !operator.enabled));
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        for _ in 0..application.inventory.arsenal().len() {
            if focused_artifact(&application).0 == "artifact.needle_carbine" {
                break;
            }
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert!(
            application
                .inventory
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots
                .values()
                .any(|artifact| artifact.0 == "artifact.needle_carbine")
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(application.menu.view(), MenuView::Pause);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        assert_eq!(
            application
                .menu
                .screens()
                .flow()
                .attempt_operator()
                .unwrap()
                .0,
            "operator.arden"
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Playing);
    }

    #[test]
    fn quit_menu_item_requests_exit() {
        let mut application = NomatodApplication::new().unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..2 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        input.set_key(Key::Enter, true);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Exit
        );
    }

    #[test]
    fn close_requested_exits() {
        let mut application = NomatodApplication::new().unwrap();
        assert_eq!(
            application.event(PlatformEvent::CloseRequested, &window_state()),
            WindowAction::Exit
        );
    }
}
