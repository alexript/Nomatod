use std::error::Error;
use std::fmt;

use syringa_p::input::{ButtonState, InputSnapshot};

use crate::campaign_flow::{CampaignFlow, FlowCommand, FlowError};
use crate::content::{Id, TextKey};
use crate::controls::{Action, ControlSettings};
use crate::health::{DeathCause, PlayerLife};
use crate::inventory::BrigadeInventory;
use crate::ui_navigation::{MenuItem, MenuList};
use crate::vertical_slice::{VerticalSliceError, VerticalSliceRoom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    Death(DeathCause),
    Evacuation,
    CampaignComplete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultModel {
    pub kind: ResultKind,
    pub title: TextKey,
    pub detail: TextKey,
    pub attempt: u32,
    pub operator: Id,
    pub artifacts: Vec<Id>,
}

impl ResultModel {
    pub fn from_room(room: &VerticalSliceRoom, campaign_complete: bool) -> Option<Self> {
        let kind = match (room.session().life, room.evacuated(), campaign_complete) {
            (PlayerLife::Dead(cause), _, _) => ResultKind::Death(cause),
            (PlayerLife::Alive, true, true) => ResultKind::CampaignComplete,
            (PlayerLife::Alive, true, false) => ResultKind::Evacuation,
            _ => return None,
        };
        let (title, detail) = match kind {
            ResultKind::Death(DeathCause::Damage) => {
                ("ui.death.title".to_owned(), "ui.death.damage".to_owned())
            }
            ResultKind::Death(DeathCause::Fall) => {
                ("ui.death.title".to_owned(), "ui.death.fall".to_owned())
            }
            ResultKind::Evacuation => (
                "ui.results.title".to_owned(),
                "ui.results.evacuated".to_owned(),
            ),
            ResultKind::CampaignComplete => (
                "ui.campaign_complete.title".to_owned(),
                "ui.results.campaign_complete_detail".to_owned(),
            ),
        };
        Some(Self {
            kind,
            title,
            detail,
            attempt: room.session().attempts,
            operator: room.operator().id.clone(),
            artifacts: room
                .session()
                .runtime
                .collected_artifacts
                .iter()
                .cloned()
                .collect(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultAction {
    Retry,
    Continue,
    Return,
}

#[derive(Debug)]
pub enum ResultError {
    Flow(FlowError),
    Room(VerticalSliceError),
}

impl fmt::Display for ResultError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flow(error) => write!(formatter, "{error}"),
            Self::Room(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ResultError {}

impl From<FlowError> for ResultError {
    fn from(error: FlowError) -> Self {
        Self::Flow(error)
    }
}

impl From<VerticalSliceError> for ResultError {
    fn from(error: VerticalSliceError) -> Self {
        Self::Room(error)
    }
}

#[derive(Debug, Clone)]
pub struct ResultScreen {
    model: ResultModel,
    menu: MenuList,
}

impl ResultScreen {
    pub fn new(model: ResultModel) -> Self {
        let ids: &[&str] = match model.kind {
            ResultKind::Death(_) => &["retry", "return"],
            ResultKind::Evacuation | ResultKind::CampaignComplete => &["continue", "retry"],
        };
        Self {
            model,
            menu: MenuList::new(ids.iter().map(|id| MenuItem::new(id)).collect(), 2),
        }
    }

    pub fn model(&self) -> &ResultModel {
        &self.model
    }

    pub fn focused_item(&self) -> &str {
        self.menu
            .focused_item()
            .map(|item| item.id.as_str())
            .unwrap_or("")
    }

    pub fn choose_action(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
    ) -> Option<ResultAction> {
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        if pressed(Action::Up) || pressed(Action::Left) {
            self.menu.move_previous();
        }
        if pressed(Action::Down) || pressed(Action::Right) {
            self.menu.move_next();
        }
        if pressed(Action::Restart) {
            return Some(ResultAction::Retry);
        }
        if pressed(Action::Cancel) {
            return Some(ResultAction::Return);
        }
        if !pressed(Action::Confirm) {
            return None;
        }
        match (self.model.kind, self.focused_item()) {
            (_, "retry") => Some(ResultAction::Retry),
            (ResultKind::Death(_), _) => Some(ResultAction::Return),
            _ => Some(ResultAction::Continue),
        }
    }

    pub fn handle_input(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
        flow: &mut CampaignFlow,
        inventory: &mut BrigadeInventory,
        room: &mut VerticalSliceRoom,
    ) -> Result<Option<ResultAction>, ResultError> {
        let Some(action) = self.choose_action(settings, input) else {
            return Ok(None);
        };
        match action {
            ResultAction::Retry => {
                self.retry(flow, inventory, room)?;
            }
            ResultAction::Return => {
                let command = if self.model.kind == ResultKind::CampaignComplete {
                    FlowCommand::Confirm
                } else {
                    FlowCommand::Cancel
                };
                flow.command(command, inventory)?;
            }
            ResultAction::Continue => flow.command(FlowCommand::Confirm, inventory)?,
        }
        Ok(Some(action))
    }

    fn retry(
        &self,
        flow: &mut CampaignFlow,
        inventory: &mut BrigadeInventory,
        room: &mut VerticalSliceRoom,
    ) -> Result<ResultAction, ResultError> {
        flow.command(FlowCommand::Restart, inventory)?;
        room.restart_attempt()?;
        Ok(ResultAction::Retry)
    }
}

#[cfg(test)]
mod tests {
    use syringa_p::input::{GamepadId, Input};
    use syringa_p::physics::{Aabb, Vec2};

    use crate::campaign_flow::CampaignState;
    use crate::content::{
        ContentBundle, DamageType, GaitStyle, MovementProfile, Operator, OperatorRole,
        VectorAppearance,
    };
    use crate::health::ContactDamage;
    use crate::inventory::InventoryError;
    use crate::vertical_slice::VerticalSliceInput;

    use super::*;

    #[derive(Clone, Copy)]
    enum Source {
        Keyboard,
        Gamepad(GamepadId),
    }

    fn flow_and_inventory() -> (CampaignFlow, BrigadeInventory) {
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
        let mut inventory = BrigadeInventory::from_content(&ContentBundle {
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
        .unwrap();
        let mut flow = CampaignFlow::new(
            vec![Id("level.one".to_owned())],
            vec![Id("operator.op0".to_owned()), Id("operator.op1".to_owned())],
        )
        .unwrap();
        for _ in 0..4 {
            flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        }
        (flow, inventory)
    }

    fn tap(source: Source, input: &mut Input, settings: &ControlSettings, action: Action) {
        let binding = &settings.bindings[&action];
        match source {
            Source::Keyboard => input.set_key(binding.keyboard[0], true),
            Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], true),
        }
    }

    fn release(source: Source, input: &mut Input, settings: &ControlSettings, action: Action) {
        let binding = &settings.bindings[&action];
        match source {
            Source::Keyboard => input.set_key(binding.keyboard[0], false),
            Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
        }
        input.snapshot();
    }

    fn collect_artifact(room: &mut VerticalSliceRoom) {
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(9.1, 1.0), Vec2::new(9.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
    }

    #[test]
    fn death_results_include_real_artifacts_and_retry_preserves_operator() {
        for source in [Source::Keyboard, Source::Gamepad(GamepadId(3))] {
            let mut room = VerticalSliceRoom::load_embedded().unwrap();
            collect_artifact(&mut room);
            room.session_mut().apply_contact_damage(
                ContactDamage {
                    amount: 100,
                    knockback: Vec2::ZERO,
                },
                0.0,
            );
            let model = ResultModel::from_room(&room, false).unwrap();
            assert_eq!(model.kind, ResultKind::Death(DeathCause::Damage));
            assert_eq!(model.artifacts[0].0, "artifact.stabilizer");
            let mut screen = ResultScreen::new(model);
            let (mut flow, mut inventory) = flow_and_inventory();
            flow.command(FlowCommand::Died, &mut inventory).unwrap();
            let settings = ControlSettings::default();
            let mut input = Input::new();
            tap(source, &mut input, &settings, Action::Confirm);
            assert_eq!(
                screen
                    .handle_input(
                        &settings,
                        &input.snapshot(),
                        &mut flow,
                        &mut inventory,
                        &mut room,
                    )
                    .unwrap(),
                Some(ResultAction::Retry)
            );
            release(source, &mut input, &settings, Action::Confirm);
            assert_eq!(room.session().attempts, 2);
            assert!(room.session().runtime.collected_artifacts.is_empty());
            assert_eq!(flow.state(), CampaignState::Playing);
            assert_eq!(
                inventory.select_operator(&Id("operator.op1".to_owned())),
                Err(InventoryError::OperatorLockedDuringLevel)
            );
        }
    }

    #[test]
    fn evacuation_can_continue_or_retry_with_the_same_actual_items() {
        let mut room = VerticalSliceRoom::load_embedded().unwrap();
        collect_artifact(&mut room);
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(21.1, 1.0), Vec2::new(21.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        let model = ResultModel::from_room(&room, false).unwrap();
        assert_eq!(model.kind, ResultKind::Evacuation);
        assert_eq!(model.artifacts, [Id("artifact.stabilizer".to_owned())]);
        let mut screen = ResultScreen::new(model);
        let (mut flow, mut inventory) = flow_and_inventory();
        flow.command(FlowCommand::Evacuated, &mut inventory)
            .unwrap();
        let settings = ControlSettings::default();
        let mut input = Input::new();
        tap(Source::Keyboard, &mut input, &settings, Action::Confirm);
        assert_eq!(
            screen
                .handle_input(
                    &settings,
                    &input.snapshot(),
                    &mut flow,
                    &mut inventory,
                    &mut room,
                )
                .unwrap(),
            Some(ResultAction::Continue)
        );
        release(Source::Keyboard, &mut input, &settings, Action::Confirm);
        assert_eq!(flow.state(), CampaignState::CampaignComplete);
    }

    #[test]
    fn final_screen_uses_campaign_state_and_allows_return_to_levels() {
        let mut room = VerticalSliceRoom::load_embedded().unwrap();
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(21.1, 1.0), Vec2::new(21.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        let model = ResultModel::from_room(&room, true).unwrap();
        assert_eq!(model.kind, ResultKind::CampaignComplete);
        assert!(model.artifacts.is_empty());
        let mut screen = ResultScreen::new(model);
        let (mut flow, mut inventory) = flow_and_inventory();
        flow.command(FlowCommand::Evacuated, &mut inventory)
            .unwrap();
        flow.command(FlowCommand::Confirm, &mut inventory).unwrap();
        let settings = ControlSettings::default();
        let mut input = Input::new();
        input.set_gamepad_button(GamepadId(5), syringa_p::input::GamepadButton::South, true);
        assert_eq!(
            screen
                .handle_input(
                    &settings,
                    &input.snapshot(),
                    &mut flow,
                    &mut inventory,
                    &mut room,
                )
                .unwrap(),
            Some(ResultAction::Continue)
        );
        assert_eq!(flow.state(), CampaignState::LevelSelect);
    }
}
