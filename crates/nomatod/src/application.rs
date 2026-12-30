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
    inventory: BrigadeInventory,
    localizer: Localizer,
    font: VectorFont<'static>,
    render_error: Rc<RefCell<Option<String>>>,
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
        menu.set_settings_menu(SettingsMenu::new(
            GameSettings::default(),
            vec!["en".to_owned()],
        ));
        let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
            .map_err(|error| ApplicationError(format!("English UI localization: {error}")))?;
        let font = VectorFont::roboto()
            .map_err(|error| ApplicationError(format!("embedded vector font: {error}")))?;
        Ok(Self {
            menu,
            inventory,
            localizer,
            font,
            render_error: Rc::new(RefCell::new(None)),
        })
    }
}

impl Game for NomatodApplication {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        if let Err(error) = draw_menu(
            frame.scene_mut(),
            &self.font,
            &self.localizer,
            &self.menu,
            &self.inventory,
        ) {
            *self.render_error.borrow_mut() = Some(format!("menu rendering failed: {error}"));
            return WindowAction::Exit;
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
    let render_error = Rc::clone(&application.render_error);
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
    if let Some(error) = render_error.borrow_mut().take() {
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

    use crate::campaign_flow::CampaignState;
    use crate::menu::MenuView;

    use super::*;

    fn window_state() -> WindowState {
        WindowState {
            size: WindowSize::new(1280, 720),
            focused: true,
            suspended: false,
            close_requested: false,
        }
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
    fn close_requested_exits() {
        let mut application = NomatodApplication::new().unwrap();
        assert_eq!(
            application.event(PlatformEvent::CloseRequested, &window_state()),
            WindowAction::Exit
        );
    }
}
