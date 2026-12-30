use syringa_p::input::{ButtonState, InputSnapshot};

use crate::bombardier::TessaProfile;
use crate::campaign_flow::{CampaignFlow, CampaignState, FlowCommand, FlowError};
use crate::content::{DamageType, Id, Level, Operator, OperatorRole, TextKey};
use crate::controls::{Action, ControlSettings};
use crate::fighter::JaeProfile;
use crate::generalist::RinProfile;
use crate::inventory::BrigadeInventory;
use crate::mage::MiraProfile;
use crate::marksman::ArdenProfile;
use crate::roboticist::IvoProfile;
use crate::ui_navigation::{MenuItem, MenuList};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelSelectItem {
    pub id: Id,
    pub title: TextKey,
    pub order: u32,
    pub unlocked: bool,
    pub completed: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperatorCard {
    pub id: Id,
    pub name: TextKey,
    pub description: TextKey,
    pub quote: Option<TextKey>,
    pub age: u8,
    pub role: OperatorRole,
    pub specialization: DamageType,
    pub maximum_health: u32,
    pub run_speed: f32,
    pub jump_speed: f32,
    pub equipment: Vec<Id>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BriefingModel {
    pub level_id: Id,
    pub operator_id: Id,
    pub title: TextKey,
    pub summary: TextKey,
    pub intel: Vec<TextKey>,
    pub unknown: Vec<TextKey>,
}

#[derive(Debug, Clone)]
pub struct CampaignScreens {
    flow: CampaignFlow,
    levels: Vec<Level>,
    operators: Vec<Operator>,
    level_menu: MenuList,
    operator_menu: MenuList,
}

impl CampaignScreens {
    pub fn new(
        levels: Vec<Level>,
        operators: Vec<Operator>,
        visible_levels: usize,
    ) -> Result<Self, FlowError> {
        if operators.len() != 6
            || operators
                .iter()
                .any(|operator| !(18..=24).contains(&operator.age))
        {
            return Err(FlowError::UnknownOperator(Id(String::new())));
        }
        let flow = CampaignFlow::new(
            levels.iter().map(|level| level.id.clone()).collect(),
            operators
                .iter()
                .map(|operator| operator.id.clone())
                .collect(),
        )?;
        let level_menu =
            MenuList::new(level_items(&levels, flow.unlocked_levels()), visible_levels);
        let operator_menu = MenuList::new(
            operators
                .iter()
                .map(|operator| MenuItem::new(&operator.id.0))
                .collect(),
            6,
        );
        Ok(Self {
            flow,
            levels,
            operators,
            level_menu,
            operator_menu,
        })
    }

    pub fn handle_input(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        inventory: &mut BrigadeInventory,
    ) -> Result<CampaignState, FlowError> {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        match self.flow.state() {
            CampaignState::MainMenu if pressed(Action::Confirm) => {
                self.flow.command(FlowCommand::Confirm, inventory)?;
                self.sync_progress();
            }
            CampaignState::LevelSelect => {
                if pressed(Action::Up) {
                    self.level_menu.move_previous();
                    self.flow.select_level(self.level_menu.focused_index())?;
                }
                if pressed(Action::Down) {
                    self.level_menu.move_next();
                    self.flow.select_level(self.level_menu.focused_index())?;
                }
                if pressed(Action::Confirm) {
                    self.flow.select_level(self.level_menu.focused_index())?;
                    self.flow.command(FlowCommand::Confirm, inventory)?;
                    self.operator_menu = MenuList::new(
                        self.operators
                            .iter()
                            .map(|operator| MenuItem::new(&operator.id.0))
                            .collect(),
                        6,
                    );
                } else if pressed(Action::Cancel) {
                    self.flow.command(FlowCommand::Cancel, inventory)?;
                }
            }
            CampaignState::OperatorSelect => {
                if pressed(Action::Up) || pressed(Action::Left) {
                    self.operator_menu.move_previous();
                    self.flow
                        .select_operator(self.operator_menu.focused_index())?;
                }
                if pressed(Action::Down) || pressed(Action::Right) {
                    self.operator_menu.move_next();
                    self.flow
                        .select_operator(self.operator_menu.focused_index())?;
                }
                if pressed(Action::Confirm) {
                    self.flow
                        .select_operator(self.operator_menu.focused_index())?;
                    self.flow.command(FlowCommand::Confirm, inventory)?;
                } else if pressed(Action::Cancel) {
                    self.flow.command(FlowCommand::Cancel, inventory)?;
                }
            }
            CampaignState::Briefing => {
                if pressed(Action::Confirm) {
                    self.flow.command(FlowCommand::Confirm, inventory)?;
                } else if pressed(Action::Cancel) {
                    self.flow.command(FlowCommand::Cancel, inventory)?;
                }
            }
            _ => {}
        }
        Ok(self.flow.state())
    }

    pub fn visible_level_items(&self) -> Vec<LevelSelectItem> {
        self.level_menu
            .visible_range()
            .map(|index| {
                let level = &self.levels[index];
                LevelSelectItem {
                    id: level.id.clone(),
                    title: level.title.clone(),
                    order: level.order,
                    unlocked: index < self.flow.unlocked_levels(),
                    completed: index < self.flow.completed_levels(),
                    focused: index == self.level_menu.focused_index(),
                }
            })
            .collect()
    }

    pub fn operator_cards(
        &self,
        inventory: &BrigadeInventory,
    ) -> Result<Vec<OperatorCard>, FlowError> {
        self.operators
            .iter()
            .enumerate()
            .map(|(index, operator)| {
                let equipment = inventory
                    .loadout(&operator.id)?
                    .slots
                    .values()
                    .cloned()
                    .collect();
                Ok(OperatorCard {
                    id: operator.id.clone(),
                    name: operator.name.clone(),
                    description: operator.description.clone(),
                    quote: operator.quotes.first().cloned(),
                    age: operator.age,
                    role: operator.role,
                    specialization: operator.damage_specialization,
                    maximum_health: maximum_health(&operator.id),
                    run_speed: operator.movement.run_speed,
                    jump_speed: operator.movement.jump_speed,
                    equipment,
                    selected: index == self.operator_menu.focused_index(),
                })
            })
            .collect()
    }

    pub fn briefing(&self) -> BriefingModel {
        let level = &self.levels[self.level_menu.focused_index()];
        let operator = &self.operators[self.flow.selected_operator_index()];
        BriefingModel {
            level_id: level.id.clone(),
            operator_id: operator.id.clone(),
            title: level.title.clone(),
            summary: level.briefing.summary.clone(),
            intel: level.briefing.intel.clone(),
            unknown: vec![
                "ui.briefing.unknown".to_owned(),
                "ui.briefing.unknown".to_owned(),
            ],
        }
    }

    pub fn sync_progress(&mut self) {
        let items = level_items(&self.levels, self.flow.unlocked_levels());
        self.level_menu.replace_items(items);
    }

    pub fn flow(&self) -> &CampaignFlow {
        &self.flow
    }

    pub fn flow_mut(&mut self) -> &mut CampaignFlow {
        &mut self.flow
    }

    pub fn level_scroll(&self) -> usize {
        self.level_menu.scroll()
    }

    pub fn level_focus(&self) -> usize {
        self.level_menu.focused_index()
    }
}

fn level_items(levels: &[Level], unlocked: usize) -> Vec<MenuItem> {
    levels
        .iter()
        .enumerate()
        .map(|(index, level)| MenuItem {
            id: level.id.0.clone(),
            enabled: index < unlocked,
        })
        .collect()
}

fn maximum_health(id: &Id) -> u32 {
    match id.0.as_str() {
        "operator.arden" => ArdenProfile::MAXIMUM_HEALTH,
        "operator.mira" => MiraProfile::MAXIMUM_HEALTH,
        "operator.tessa" => TessaProfile::MAXIMUM_HEALTH,
        "operator.jae" => JaeProfile::MAXIMUM_HEALTH,
        "operator.ivo" => IvoProfile::MAXIMUM_HEALTH,
        "operator.rin" => RinProfile::MAXIMUM_HEALTH,
        _ => 100,
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{
        Briefing, ContentBundle, GaitStyle, MovementProfile, Rect, TriggerZone, Vec2,
    };
    use crate::inventory::BrigadeInventory;

    use super::*;

    fn operators() -> Vec<Operator> {
        [
            ("arden", 22, OperatorRole::Marksman, DamageType::Kinetic),
            ("mira", 20, OperatorRole::Mage, DamageType::Arcane),
            ("tessa", 23, OperatorRole::Bombardier, DamageType::Explosive),
            ("jae", 21, OperatorRole::Fighter, DamageType::Kinetic),
            ("ivo", 24, OperatorRole::Roboticist, DamageType::Electric),
            ("rin", 19, OperatorRole::General, DamageType::Energy),
        ]
        .into_iter()
        .map(|(id, age, role, specialization)| Operator {
            id: Id(format!("operator.{id}")),
            name: format!("operator.{id}.name"),
            description: format!("operator.{id}.description"),
            age,
            role,
            quotes: vec![format!("operator.{id}.quote.1")],
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 12.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: specialization,
            starting_artifacts: Vec::new(),
            appearance: crate::content::VectorAppearance { shapes: Vec::new() },
        })
        .collect()
    }

    fn levels(count: usize) -> Vec<Level> {
        (0..count)
            .map(|index| Level {
                id: Id(format!("level.map{index}")),
                order: index as u32 + 1,
                title: format!("level.{index}.title"),
                briefing: Briefing {
                    summary: format!("level.{index}.summary"),
                    intel: vec![format!("level.{index}.intel")],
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

    fn inventory(operators: &[Operator]) -> BrigadeInventory {
        BrigadeInventory::from_content(&ContentBundle {
            schema_version: 1,
            operators: operators.to_vec(),
            weapons: Vec::new(),
            artifacts: Vec::new(),
            compatibility: Vec::new(),
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        })
        .unwrap()
    }

    #[test]
    fn level_menu_scrolls_thirty_plus_entries_and_preserves_unlocks() {
        let operators = operators();
        let mut inventory = inventory(&operators);
        let mut screens = CampaignScreens::new(levels(32), operators, 6).unwrap();
        screens
            .flow
            .command(FlowCommand::Confirm, &mut inventory)
            .unwrap();
        for level in 0..12 {
            screens.flow.select_level(level).unwrap();
            for _ in 0..3 {
                screens
                    .flow
                    .command(FlowCommand::Confirm, &mut inventory)
                    .unwrap();
            }
            screens
                .flow
                .command(FlowCommand::Evacuated, &mut inventory)
                .unwrap();
            screens
                .flow
                .command(FlowCommand::Confirm, &mut inventory)
                .unwrap();
            screens.sync_progress();
        }
        for _ in 0..12 {
            screens.level_menu.move_next();
            screens
                .flow
                .select_level(screens.level_menu.focused_index())
                .unwrap();
        }
        assert_eq!(screens.level_focus(), 12);
        assert!(screens.level_scroll() > 0);
        assert_eq!(screens.visible_level_items().len(), 6);
        assert!(
            screens
                .visible_level_items()
                .iter()
                .all(|item| item.unlocked)
        );
    }

    #[test]
    fn cards_use_operator_profiles_and_briefing_contains_only_reconnaissance() {
        let operators = operators();
        let mut inventory = inventory(&operators);
        let mut screens = CampaignScreens::new(levels(2), operators, 6).unwrap();
        screens
            .flow
            .command(FlowCommand::Confirm, &mut inventory)
            .unwrap();
        screens
            .flow
            .command(FlowCommand::Confirm, &mut inventory)
            .unwrap();
        screens.flow.select_operator(2).unwrap();
        screens.operator_menu.move_next();
        screens.operator_menu.move_next();
        let cards = screens.operator_cards(&inventory).unwrap();
        assert_eq!(cards.len(), 6);
        assert_eq!(cards[0].age, 22);
        assert_eq!(cards[0].maximum_health, 90);
        assert_eq!(cards[5].age, 19);
        assert!(cards[2].selected);
        screens
            .flow
            .command(FlowCommand::Confirm, &mut inventory)
            .unwrap();
        let briefing = screens.briefing();
        assert_eq!(briefing.operator_id.0, "operator.tessa");
        assert_eq!(briefing.summary, "level.0.summary");
        assert_eq!(briefing.intel, ["level.0.intel"]);
        assert_eq!(briefing.unknown.len(), 2);
    }
}
