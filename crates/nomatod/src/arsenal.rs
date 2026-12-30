use syringa_p::input::{ButtonState, InputSnapshot};

use crate::artifacts::{ArtifactSlot, CompatibilityFeedback, OperatorStats};
use crate::content::{ArtifactEffect, Id, TextKey};
use crate::controls::{Action, ControlSettings};
use crate::inventory::{BrigadeInventory, InventoryError, InventoryPhase, OperatorUiItem};
use crate::ui_navigation::{MenuItem, MenuList};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArsenalFocus {
    Operators,
    Artifacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArsenalEvent {
    FocusChanged,
    OperatorSelected(Id),
    Equipped(Id),
    Rejected(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArsenalItem {
    pub id: Id,
    pub quality: u8,
    pub slot: ArtifactSlot,
    pub effect: ArtifactEffect,
    pub efficiency: f32,
    pub feedback: CompatibilityFeedback,
    pub equipped: bool,
    pub enabled: bool,
    pub disabled_reason: Option<&'static str>,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArsenalModel {
    pub inspected_operator: Id,
    pub active_operator: Id,
    pub phase: InventoryPhase,
    pub operators: Vec<OperatorUiItem>,
    pub items: Vec<ArsenalItem>,
    pub stats: OperatorStats,
    pub focus: ArsenalFocus,
    pub message: Option<TextKey>,
}

#[derive(Debug, Clone)]
pub struct ArsenalScreen {
    inspected: usize,
    focus: ArsenalFocus,
    operators: MenuList,
    artifacts: MenuList,
    message: Option<TextKey>,
}

impl ArsenalScreen {
    pub fn new(inventory: &BrigadeInventory) -> Result<Self, InventoryError> {
        let ui = inventory.ui_model(inventory.active_operator())?;
        Ok(Self {
            inspected: 0,
            focus: ArsenalFocus::Operators,
            operators: MenuList::new(ui.operators.iter().map(operator_item).collect(), 6),
            artifacts: MenuList::new(ui.equipment.iter().map(equipment_item).collect(), 7),
            message: None,
        })
    }

    pub fn refresh(&mut self, inventory: &BrigadeInventory) -> Result<(), InventoryError> {
        if inventory.phase() == InventoryPhase::InLevel {
            let ui = inventory.ui_model(inventory.active_operator())?;
            self.inspected = ui
                .operators
                .iter()
                .position(|operator| operator.selected)
                .unwrap_or(0);
        }
        let ui = self.ui(inventory)?;
        self.operators
            .replace_items(ui.operators.iter().map(operator_item).collect());
        self.artifacts
            .replace_items(ui.equipment.iter().map(equipment_item).collect());
        Ok(())
    }

    pub fn handle_input(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        inventory: &mut BrigadeInventory,
    ) -> Result<Option<ArsenalEvent>, InventoryError> {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        if pressed(Action::Left) || pressed(Action::Right) {
            self.switch_focus();
            return Ok(Some(ArsenalEvent::FocusChanged));
        }
        if pressed(Action::Up) {
            self.move_previous(inventory)?;
            return Ok(Some(ArsenalEvent::FocusChanged));
        }
        if pressed(Action::Down) {
            self.move_next(inventory)?;
            return Ok(Some(ArsenalEvent::FocusChanged));
        }
        if pressed(Action::Confirm) {
            return self.activate(inventory).map(Some);
        }
        Ok(None)
    }

    pub fn switch_focus(&mut self) {
        self.focus = match self.focus {
            ArsenalFocus::Operators => ArsenalFocus::Artifacts,
            ArsenalFocus::Artifacts => ArsenalFocus::Operators,
        };
    }

    pub fn move_next(&mut self, inventory: &BrigadeInventory) -> Result<(), InventoryError> {
        match self.focus {
            ArsenalFocus::Operators => {
                self.operators.move_next();
                self.inspected = self.operators.focused_index();
                self.refresh(inventory)?;
            }
            ArsenalFocus::Artifacts => self.artifacts.move_next(),
        }
        Ok(())
    }

    pub fn move_previous(&mut self, inventory: &BrigadeInventory) -> Result<(), InventoryError> {
        match self.focus {
            ArsenalFocus::Operators => {
                self.operators.move_previous();
                self.inspected = self.operators.focused_index();
                self.refresh(inventory)?;
            }
            ArsenalFocus::Artifacts => self.artifacts.move_previous(),
        }
        Ok(())
    }

    pub fn activate(
        &mut self,
        inventory: &mut BrigadeInventory,
    ) -> Result<ArsenalEvent, InventoryError> {
        let ui = self.ui(inventory)?;
        let event = match self.focus {
            ArsenalFocus::Operators => {
                let item = &ui.operators[self.operators.focused_index()];
                if !item.enabled {
                    self.message = item.disabled_reason.map(str::to_owned);
                    ArsenalEvent::Rejected("inventory.operator.locked")
                } else {
                    self.inspected = self.operators.focused_index();
                    inventory.select_operator(&item.id)?;
                    ArsenalEvent::OperatorSelected(item.id.clone())
                }
            }
            ArsenalFocus::Artifacts => {
                let item = &ui.equipment[self.artifacts.focused_index()];
                if !item.enabled {
                    self.message = item.disabled_reason.map(str::to_owned);
                    ArsenalEvent::Rejected(
                        item.disabled_reason
                            .unwrap_or("artifact.feedback.incompatible"),
                    )
                } else {
                    inventory.equip(&ui.inspected_operator, &item.id)?;
                    self.message = None;
                    ArsenalEvent::Equipped(item.id.clone())
                }
            }
        };
        self.refresh(inventory)?;
        Ok(event)
    }

    pub fn model(&self, inventory: &BrigadeInventory) -> Result<ArsenalModel, InventoryError> {
        let ui = self.ui(inventory)?;
        let mut items = Vec::with_capacity(ui.equipment.len());
        for (index, item) in ui.equipment.iter().enumerate() {
            let definition = inventory.artifact_definition(&item.id)?;
            let evaluation = inventory.evaluate_artifact(&ui.inspected_operator, &item.id)?;
            items.push(ArsenalItem {
                id: item.id.clone(),
                quality: definition.quality,
                slot: definition.slot,
                effect: definition.effect,
                efficiency: evaluation.efficiency,
                feedback: evaluation.feedback,
                equipped: item.equipped,
                enabled: item.enabled,
                disabled_reason: item.disabled_reason,
                focused: self.focus == ArsenalFocus::Artifacts
                    && index == self.artifacts.focused_index(),
            });
        }
        Ok(ArsenalModel {
            inspected_operator: ui.inspected_operator.clone(),
            active_operator: inventory.active_operator().clone(),
            phase: inventory.phase(),
            operators: ui.operators,
            items,
            stats: inventory.stats_for(&ui.inspected_operator)?,
            focus: self.focus,
            message: self.message.clone(),
        })
    }

    fn ui(
        &self,
        inventory: &BrigadeInventory,
    ) -> Result<crate::inventory::InventoryUiModel, InventoryError> {
        let current = inventory.ui_model(inventory.active_operator())?;
        let id = current
            .operators
            .get(self.inspected)
            .map(|operator| operator.id.clone())
            .unwrap_or_else(|| inventory.active_operator().clone());
        inventory.ui_model(&id)
    }
}

fn operator_item(item: &OperatorUiItem) -> MenuItem {
    MenuItem {
        id: item.id.0.clone(),
        enabled: item.enabled,
    }
}

fn equipment_item(item: &crate::inventory::EquipmentUiItem) -> MenuItem {
    MenuItem {
        id: item.id.0.clone(),
        enabled: item.enabled,
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{
        ArtifactCatalog, ContentBundle, DamageType, GaitStyle, MovementProfile, OPERATOR_IDS,
        Operator, OperatorRole, VectorAppearance,
    };

    use super::*;

    fn inventory() -> BrigadeInventory {
        let artifacts = ArtifactCatalog::load_embedded().unwrap();
        let roles = [
            OperatorRole::Marksman,
            OperatorRole::Mage,
            OperatorRole::Bombardier,
            OperatorRole::Fighter,
            OperatorRole::Roboticist,
            OperatorRole::General,
        ];
        let operators = OPERATOR_IDS
            .into_iter()
            .enumerate()
            .map(|(index, id)| Operator {
                id: Id(id.to_owned()),
                name: format!("{id}.name"),
                description: format!("{id}.description"),
                age: 22,
                role: roles[index],
                quotes: Vec::new(),
                movement: MovementProfile {
                    run_speed: 8.0,
                    ground_acceleration: 60.0,
                    air_control: 0.5,
                    jump_speed: 12.0,
                    gait: GaitStyle::Balanced,
                },
                damage_specialization: DamageType::Kinetic,
                starting_artifacts: vec![
                    artifacts
                        .compatibility
                        .iter()
                        .find(|entry| entry.operator_id.0 == id)
                        .unwrap()
                        .artifact_id
                        .clone(),
                ],
                appearance: VectorAppearance { shapes: Vec::new() },
            })
            .collect();
        let mut inventory = BrigadeInventory::from_content(&ContentBundle {
            schema_version: 1,
            operators,
            weapons: artifacts.weapons,
            artifacts: artifacts.artifacts,
            compatibility: artifacts.compatibility,
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        })
        .unwrap();
        for artifact in ArtifactCatalog::load_embedded().unwrap().artifacts {
            inventory.unlock_artifact(&artifact.id).unwrap();
        }
        inventory
    }

    #[test]
    fn brigade_equipment_and_stats_use_the_real_inventory() {
        let mut inventory = inventory();
        let mut screen = ArsenalScreen::new(&inventory).unwrap();
        while screen.ui(&inventory).unwrap().inspected_operator.0 != "operator.mira" {
            screen.move_next(&inventory).unwrap();
        }
        screen.activate(&mut inventory).unwrap();
        screen.switch_focus();
        while screen.ui(&inventory).unwrap().equipment[screen.artifacts.focused_index()]
            .id
            .0
            != "artifact.arc_prism"
        {
            screen.artifacts.move_next();
        }
        assert_eq!(
            screen.activate(&mut inventory).unwrap(),
            ArsenalEvent::Equipped(Id("artifact.arc_prism".to_owned()))
        );
        assert_eq!(
            inventory
                .loadout(&Id("operator.mira".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon]
                .0,
            "artifact.arc_prism"
        );
        while screen.ui(&inventory).unwrap().equipment[screen.artifacts.focused_index()]
            .id
            .0
            != "artifact.echo_coil"
        {
            screen.artifacts.move_next();
        }
        screen.activate(&mut inventory).unwrap();
        assert!(screen.model(&inventory).unwrap().stats.energy_recovery > 1.0);
    }

    #[test]
    fn level_phase_disables_inactive_operators_and_equipment() {
        let mut inventory = inventory();
        inventory.start_level();
        let mut screen = ArsenalScreen::new(&inventory).unwrap();
        screen.refresh(&inventory).unwrap();
        let model = screen.model(&inventory).unwrap();
        assert!(model.operators.iter().all(|item| !item.enabled));
        assert!(
            !model
                .operators
                .iter()
                .find(|item| item.selected)
                .unwrap()
                .enabled
        );
        assert_eq!(
            inventory.select_operator(&Id("operator.mira".to_owned())),
            Err(InventoryError::OperatorLockedDuringLevel)
        );
        let active = model.active_operator;
        assert!(model.items.iter().all(|item| item.enabled));
        assert_eq!(model.inspected_operator, active);
    }
}
