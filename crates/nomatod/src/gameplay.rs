use syringa_p::input::InputSnapshot;

use crate::content::{Id, Operator};
use crate::controls::ControlSettings;
use crate::inventory::BrigadeInventory;
use crate::results::ResultModel;
use crate::vertical_slice::{VerticalSliceError, VerticalSliceInput, VerticalSliceRoom};

#[derive(Debug, Clone)]
pub struct GameplaySession {
    room: VerticalSliceRoom,
    initial_inventory: BrigadeInventory,
}

impl GameplaySession {
    pub fn new(
        level_id: &Id,
        operator: Operator,
        mut inventory: BrigadeInventory,
    ) -> Result<Self, VerticalSliceError> {
        inventory.start_level();
        let mut room = match level_id.0.as_str() {
            "level.vertical_slice" => VerticalSliceRoom::load_level1_with_operator(operator)?,
            "level.biome2" => VerticalSliceRoom::load_level2_with_operator(operator)?,
            "level.biome3" => VerticalSliceRoom::load_level3_with_operator(operator)?,
            "level.biome4" => VerticalSliceRoom::load_level4_with_operator(operator)?,
            "level.biome5" => VerticalSliceRoom::load_level5_with_operator(operator)?,
            _ => {
                return Err(VerticalSliceError(format!(
                    "unsupported gameplay level `{}`",
                    level_id.0
                )));
            }
        };
        room.sync_inventory(inventory.clone());
        Ok(Self {
            room,
            initial_inventory: inventory,
        })
    }

    pub fn tick(
        &mut self,
        settings: &ControlSettings,
        input: &InputSnapshot,
    ) -> Result<Option<ResultModel>, VerticalSliceError> {
        self.room
            .step(VerticalSliceInput::from_controls(settings, input))?;
        Ok(ResultModel::from_room(&self.room, false))
    }

    pub fn restart_attempt(&mut self) -> Result<(), VerticalSliceError> {
        self.room.restart_attempt()?;
        let mut inventory = self.initial_inventory.clone();
        inventory.start_level();
        self.room.sync_inventory(inventory);
        Ok(())
    }

    pub fn sync_inventory(&mut self, inventory: BrigadeInventory) {
        self.room.sync_inventory(inventory);
    }

    pub fn inventory(&self) -> &BrigadeInventory {
        self.room.inventory()
    }

    pub fn room(&self) -> &VerticalSliceRoom {
        &self.room
    }

    pub fn room_mut(&mut self) -> &mut VerticalSliceRoom {
        &mut self.room
    }
}
