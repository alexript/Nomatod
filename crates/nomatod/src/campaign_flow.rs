use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::content::Id;
use crate::inventory::{BrigadeInventory, InventoryError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignState {
    MainMenu,
    LevelSelect,
    OperatorSelect,
    Equipment,
    Briefing,
    Playing,
    Paused,
    Dead,
    Results,
    CampaignComplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowCommand {
    Confirm,
    Cancel,
    Pause,
    Restart,
    OpenEquipment,
    Died,
    Evacuated,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FlowError {
    InvalidTransition {
        state: CampaignState,
        command: FlowCommand,
    },
    UnknownLevel(Id),
    UnknownOperator(Id),
    LevelLocked(usize),
    Inventory(InventoryError),
}

impl fmt::Display for FlowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTransition { state, command } => {
                write!(formatter, "cannot apply {command:?} in {state:?}")
            }
            Self::UnknownLevel(id) => write!(formatter, "unknown level `{}`", id.0),
            Self::UnknownOperator(id) => write!(formatter, "unknown operator `{}`", id.0),
            Self::LevelLocked(index) => write!(formatter, "level index {index} is locked"),
            Self::Inventory(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for FlowError {}

impl From<InventoryError> for FlowError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error)
    }
}

#[derive(Debug, Clone)]
pub struct CampaignFlow {
    state: CampaignState,
    levels: Vec<Id>,
    operators: Vec<Id>,
    selected_level: usize,
    selected_operator: usize,
    unlocked_levels: usize,
    completed_levels: usize,
    attempt_operator: Option<Id>,
}

impl CampaignFlow {
    pub fn new(levels: Vec<Id>, operators: Vec<Id>) -> Result<Self, FlowError> {
        if levels.is_empty() {
            return Err(FlowError::UnknownLevel(Id(String::new())));
        }
        if operators.is_empty() {
            return Err(FlowError::UnknownOperator(Id(String::new())));
        }
        Ok(Self {
            state: CampaignState::MainMenu,
            levels,
            operators,
            selected_level: 0,
            selected_operator: 0,
            unlocked_levels: 1,
            completed_levels: 0,
            attempt_operator: None,
        })
    }

    pub fn command(
        &mut self,
        command: FlowCommand,
        inventory: &mut BrigadeInventory,
    ) -> Result<(), FlowError> {
        use CampaignState as S;
        use FlowCommand as C;
        match (self.state, command) {
            (S::MainMenu, C::Confirm) => self.state = S::LevelSelect,
            (S::LevelSelect, C::Confirm) => self.state = S::OperatorSelect,
            (S::LevelSelect, C::Cancel) => self.state = S::MainMenu,
            (S::OperatorSelect, C::Confirm) => {
                let operator = self.operators[self.selected_operator].clone();
                inventory.select_operator(&operator)?;
                self.state = S::Briefing;
            }
            (S::OperatorSelect, C::OpenEquipment) => self.state = S::Equipment,
            (S::OperatorSelect, C::Cancel) => self.state = S::LevelSelect,
            (S::Equipment, C::Cancel) | (S::Equipment, C::Confirm) => {
                self.state = S::OperatorSelect
            }
            (S::Briefing, C::Confirm) => self.start_attempt(inventory)?,
            (S::Briefing, C::Cancel) => self.state = S::OperatorSelect,
            (S::Playing, C::Pause) => self.state = S::Paused,
            (S::Paused, C::Pause) | (S::Paused, C::Confirm) => self.state = S::Playing,
            (S::Paused, C::Restart) => self.start_attempt(inventory)?,
            (S::Paused, C::Cancel) => {
                inventory.finish_level();
                self.attempt_operator = None;
                self.state = S::OperatorSelect;
            }
            (S::Playing, C::Died) => self.state = S::Dead,
            (S::Dead, C::Restart) | (S::Dead, C::Confirm) => self.start_attempt(inventory)?,
            (S::Dead, C::Cancel) => {
                inventory.finish_level();
                self.attempt_operator = None;
                self.state = S::OperatorSelect;
            }
            (S::Playing, C::Evacuated) => {
                inventory.finish_level();
                self.attempt_operator = None;
                self.completed_levels = self.completed_levels.max(self.selected_level + 1);
                self.unlocked_levels = self
                    .unlocked_levels
                    .max((self.selected_level + 2).min(self.levels.len()));
                self.state = S::Results;
            }
            (S::Results, C::Confirm) => {
                self.state = if self.completed_levels == self.levels.len() {
                    S::CampaignComplete
                } else {
                    S::LevelSelect
                };
            }
            (S::Results, C::Restart) | (S::CampaignComplete, C::Restart) => {
                self.start_attempt(inventory)?
            }
            (S::Results, C::Cancel) => self.state = S::LevelSelect,
            (S::CampaignComplete, C::Confirm) => self.state = S::LevelSelect,
            _ => {
                return Err(FlowError::InvalidTransition {
                    state: self.state,
                    command,
                });
            }
        }
        Ok(())
    }

    pub fn select_level(&mut self, index: usize) -> Result<(), FlowError> {
        if self.state != CampaignState::LevelSelect {
            return Err(FlowError::InvalidTransition {
                state: self.state,
                command: FlowCommand::Confirm,
            });
        }
        if index >= self.levels.len() {
            return Err(FlowError::UnknownLevel(Id(String::new())));
        }
        if index >= self.unlocked_levels {
            return Err(FlowError::LevelLocked(index));
        }
        self.selected_level = index;
        Ok(())
    }

    pub fn select_next_operator(&mut self) -> Result<Id, FlowError> {
        let next = (self.selected_operator + 1) % self.operators.len();
        self.select_operator(next)
    }

    pub fn select_operator(&mut self, index: usize) -> Result<Id, FlowError> {
        if self.state != CampaignState::OperatorSelect || index >= self.operators.len() {
            return Err(FlowError::UnknownOperator(Id(String::new())));
        }
        self.selected_operator = index;
        Ok(self.operators[self.selected_operator].clone())
    }

    pub fn selected_operator_index(&self) -> usize {
        self.selected_operator
    }

    pub fn state(&self) -> CampaignState {
        self.state
    }

    pub fn selected_level(&self) -> &Id {
        &self.levels[self.selected_level]
    }

    pub fn attempt_operator(&self) -> Option<&Id> {
        self.attempt_operator.as_ref()
    }

    pub fn unlocked_levels(&self) -> usize {
        self.unlocked_levels
    }

    pub fn completed_levels(&self) -> usize {
        self.completed_levels
    }

    pub fn level_ids(&self) -> &[Id] {
        &self.levels
    }

    pub fn restore_progress(
        &mut self,
        completed: &BTreeSet<Id>,
        unlocked: &BTreeSet<Id>,
        active_operator: Option<&Id>,
    ) -> Result<(), FlowError> {
        if self.state != CampaignState::MainMenu
            || unlocked.is_empty()
            || unlocked.len() > self.levels.len()
        {
            return Err(FlowError::InvalidTransition {
                state: self.state,
                command: FlowCommand::Confirm,
            });
        }
        if completed.iter().any(|id| !self.levels.contains(id))
            || unlocked.iter().any(|id| !self.levels.contains(id))
            || !completed.is_subset(unlocked)
        {
            return Err(FlowError::UnknownLevel(Id(String::new())));
        }
        let contiguous = |ids: &BTreeSet<Id>| {
            self.levels
                .iter()
                .take(ids.len())
                .all(|id| ids.contains(id))
        };
        if !contiguous(completed) || !contiguous(unlocked) {
            return Err(FlowError::UnknownLevel(Id(String::new())));
        }
        let selected_operator = match active_operator {
            Some(id) => self
                .operators
                .iter()
                .position(|candidate| candidate == id)
                .ok_or_else(|| FlowError::UnknownOperator(id.clone()))?,
            None => self.selected_operator,
        };
        self.completed_levels = completed.len();
        self.unlocked_levels = unlocked.len();
        self.selected_operator = selected_operator;
        Ok(())
    }

    fn start_attempt(&mut self, inventory: &mut BrigadeInventory) -> Result<(), FlowError> {
        let selected = self.operators[self.selected_operator].clone();
        if self.attempt_operator.is_none() {
            inventory.select_operator(&selected)?;
        }
        inventory.start_level();
        self.attempt_operator = Some(selected);
        self.state = CampaignState::Playing;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{
        ContentBundle, DamageType, GaitStyle, MovementProfile, Operator, OperatorRole,
        VectorAppearance,
    };

    use super::*;

    fn inventory() -> BrigadeInventory {
        let operators = [OperatorRole::Marksman, OperatorRole::General]
            .into_iter()
            .enumerate()
            .map(|(index, role)| Operator {
                id: Id(format!("operator.op{index}")),
                name: format!("operator.op{index}.name"),
                description: format!("operator.op{index}.description"),
                age: 22,
                role,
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
            .collect();
        BrigadeInventory::from_content(&ContentBundle {
            schema_version: 1,
            operators,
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
    fn complete_flow_locks_attempt_and_unlocks_next_level() {
        let levels = vec![Id("level.one".to_owned()), Id("level.two".to_owned())];
        let operators = vec![Id("operator.op0".to_owned()), Id("operator.op1".to_owned())];
        let mut inventory = inventory();
        let mut flow = CampaignFlow::new(levels, operators).unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        assert_eq!(flow.state(), CampaignState::LevelSelect);
        assert_eq!(flow.select_level(1), Err(FlowError::LevelLocked(1)));
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        flow.command(FlowCommand::OpenEquipment, &mut inventory)
            .unwrap();
        flow.command(FlowCommand::Cancel, &mut inventory).unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        assert_eq!(flow.state(), CampaignState::Playing);
        assert_eq!(flow.attempt_operator().unwrap().0, "operator.op0");
        flow.command(FlowCommand::Pause, &mut inventory).unwrap();
        flow.command(FlowCommand::Pause, &mut inventory).unwrap();
        flow.command(FlowCommand::Died, &mut inventory).unwrap();
        flow.command(FlowCommand::Cancel, &mut inventory).unwrap();
        flow.select_next_operator().unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        assert_eq!(flow.attempt_operator().unwrap().0, "operator.op1");
        flow.command(FlowCommand::Evacuated, &mut inventory)
            .unwrap();
        assert_eq!(flow.unlocked_levels(), 2);
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        flow.select_level(1).unwrap();
        assert_eq!(flow.selected_level().0, "level.two");
    }
}
