use std::error::Error;
use std::fmt;

use syringa_p::input::{ButtonState, GamepadAxis, InputSnapshot};
use syringa_p::physics::{Aabb, Vec2};

use crate::biome1_enemies::Biome1EnemyCatalog;
use crate::biome1_runtime::Biome1Encounter;
use crate::biome2_enemies::Biome2EnemyCatalog;
use crate::biome2_runtime::Biome2Encounter;
use crate::biome3_enemies::Biome3EnemyCatalog;
use crate::biome3_runtime::Biome3Encounter;
use crate::biome4_enemies::Biome4EnemyCatalog;
use crate::biome4_runtime::Biome4Encounter;
use crate::biome5_enemies::Biome5EnemyCatalog;
use crate::biome5_runtime::Biome5Encounter;
use crate::combat::{
    CombatTarget, CombatWorld, DamagePacket, DamageSource, DamageTarget, EntityId, HitEvent, Team,
};
use crate::common_enemies::{CommonEnemyCatalog, CommonEnemyKind};
use crate::content::{
    ArtifactCatalog, ContentBundle, DamageType, GaitStyle, Id, Level, Localization,
    MovementProfile, Operator, OperatorRole, VectorAppearance,
};
use crate::controls::{Action, ControlSettings};
use crate::enemy_actor::EnemyActor;
use crate::enemy_ai::AiState;
use crate::health::{ContactDamage, DamageOutcome, DeathCause, LevelSession, PlayerLife};
use crate::interactions::InteractionEvent;
use crate::inventory::BrigadeInventory;
use crate::level_runtime::CompiledLevel;
use crate::movement::{MovementInput, MovementParameters};
use crate::operator_combat::{OperatorCombat, OperatorCombatInput};

const DT: f32 = 1.0 / 60.0;
const PLAYER_ID: EntityId = EntityId(1);
const ENEMY_ID: EntityId = EntityId(20);

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VerticalSliceInput {
    pub movement: MovementInput,
    pub fire: bool,
    pub special: bool,
    pub special_pressed: bool,
    pub interact_pressed: bool,
    pub retry_pressed: bool,
    pub weapon_next_pressed: bool,
    pub weapon_previous_pressed: bool,
}

impl VerticalSliceInput {
    pub fn from_controls(settings: &ControlSettings, input: &InputSnapshot) -> Self {
        let down = |action| settings.action_state(action, input).is_down();
        let pressed = |action| settings.action_state(action, input) == ButtonState::JustPressed;
        let right = if down(Action::Right) { 1.0 } else { 0.0 };
        let left = if down(Action::Left) { 1.0 } else { 0.0 };
        let digital = right - left;
        let analog = input.any_axis(GamepadAxis::LeftX);
        let move_x = if analog.abs() > 0.15 {
            analog.clamp(-1.0, 1.0)
        } else {
            digital
        };
        Self {
            movement: MovementInput {
                move_x,
                jump_pressed: pressed(Action::Jump),
                jump_held: down(Action::Jump),
                drop_pressed: pressed(Action::Down),
            },
            fire: down(Action::Fire),
            special: down(Action::Special),
            special_pressed: pressed(Action::Special),
            interact_pressed: pressed(Action::Interact),
            retry_pressed: pressed(Action::Restart),
            weapon_next_pressed: pressed(Action::WeaponNext),
            weapon_previous_pressed: pressed(Action::WeaponPrevious),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerticalSliceEvent {
    ShotFired,
    SpecialUsed(OperatorRole),
    WeaponChanged(Id),
    ArtifactPickedUp(Id),
    ArtifactEquipped(Id),
    CheckpointActivated(Id),
    BossEngaged(Id),
    EnemyDamaged(u32),
    EnemyDefeated(Id),
    PlayerDamaged(u32),
    PlayerDied(DeathCause),
    AttemptRestarted(u32),
    Evacuated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerticalSliceError(pub String);

impl fmt::Display for VerticalSliceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for VerticalSliceError {}

#[derive(Debug, Clone)]
pub struct VerticalSliceRoom {
    level: Level,
    content: ContentBundle,
    common_enemies: CommonEnemyCatalog,
    biome1: Option<Biome1Encounter>,
    biome2: Option<Biome2Encounter>,
    biome3: Option<Biome3Encounter>,
    biome4: Option<Biome4Encounter>,
    biome5: Option<Biome5Encounter>,
    compiled: CompiledLevel,
    inventory: BrigadeInventory,
    session: LevelSession,
    enemy: Option<EnemyActor>,
    combat: CombatWorld,
    operator_combat: OperatorCombat,
    facing: f32,
    evacuated: bool,
    events: Vec<VerticalSliceEvent>,
}

impl VerticalSliceRoom {
    pub fn load_embedded() -> Result<Self, VerticalSliceError> {
        let level: Level = serde_json::from_str(include_str!("../content/vertical_slice.json"))
            .map_err(|error| VerticalSliceError(format!("vertical slice level: {error}")))?;
        let artifacts = ArtifactCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let common_enemies = CommonEnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let localization: Localization =
            serde_json::from_str(include_str!("../content/locales/en.json"))
                .map_err(|error| VerticalSliceError(format!("vertical slice locale: {error}")))?;
        let operator = arden();
        let movement = MovementParameters::from_profile(&operator.movement);
        let content = ContentBundle {
            schema_version: 1,
            operators: vec![operator],
            weapons: artifacts.weapons,
            artifacts: artifacts.artifacts,
            compatibility: artifacts.compatibility,
            enemies: common_enemies.enemies.clone(),
            levels: vec![level.clone()],
            localizations: vec![localization],
            music: Vec::new(),
        };
        let compiled = CompiledLevel::compile(&level)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let mut inventory = BrigadeInventory::from_content(&content)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        inventory.start_level();
        let stats = inventory.active_stats();
        let session = LevelSession::new(
            compiled.player_spawn,
            movement,
            stats.maximum_health.round() as u32,
            30,
            level.bounds.min.y - 5.0,
        );
        let enemy = Some(spawn_enemy(&common_enemies, &level)?);
        let combat = CombatWorld::new(compiled.platform.collision().clone());
        Ok(Self {
            level,
            content,
            common_enemies,
            biome1: None,
            biome2: None,
            biome3: None,
            biome4: None,
            biome5: None,
            compiled,
            inventory,
            session,
            enemy,
            combat,
            operator_combat: OperatorCombat::new(OperatorRole::Marksman),
            facing: 1.0,
            evacuated: false,
            events: Vec::new(),
        })
    }

    pub fn load_level1() -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_embedded()?;
        let catalog = Biome1EnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.biome1 = Some(
            Biome1Encounter::from_level(&room.level, catalog)
                .map_err(|error| VerticalSliceError(error.to_string()))?,
        );
        Ok(room)
    }

    pub fn load_level1_with_operator(operator: Operator) -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_level1()?;
        let movement = MovementParameters::from_profile(&operator.movement);
        room.content.operators[0] = operator;
        room.operator_combat = OperatorCombat::new(room.content.operators[0].role);
        room.inventory = BrigadeInventory::from_content(&room.content)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.inventory.start_level();
        let stats = room.inventory.active_stats();
        room.session = LevelSession::new(
            room.compiled.player_spawn,
            movement,
            stats.maximum_health.round() as u32,
            30,
            room.level.bounds.min.y - 5.0,
        );
        Ok(room)
    }

    pub fn load_level2_with_operator(operator: Operator) -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_level1_with_operator(operator)?;
        let level: Level = serde_json::from_str(include_str!("../content/biome2_level.json"))
            .map_err(|error| VerticalSliceError(format!("biome 2 level: {error}")))?;
        let catalog = Biome2EnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let encounter = Biome2Encounter::from_level(&level, catalog.clone())
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.compiled = CompiledLevel::compile(&level)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.level = level.clone();
        room.content.levels = vec![level];
        room.content.enemies = catalog.enemies;
        room.biome1 = None;
        room.biome2 = Some(encounter);
        room.enemy = None;
        room.session = LevelSession::new(
            room.compiled.player_spawn,
            MovementParameters::from_profile(&room.content.operators[0].movement),
            room.inventory.active_stats().maximum_health.round() as u32,
            30,
            room.level.bounds.min.y - 5.0,
        );
        room.combat = CombatWorld::new(room.compiled.platform.collision().clone());
        room.evacuated = false;
        room.events.clear();
        Ok(room)
    }

    pub fn load_level3_with_operator(operator: Operator) -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_level1_with_operator(operator)?;
        let level: Level = serde_json::from_str(include_str!("../content/biome3_level.json"))
            .map_err(|error| VerticalSliceError(format!("biome 3 level: {error}")))?;
        let catalog = Biome3EnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let encounter = Biome3Encounter::from_level(&level, catalog.clone())
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.compiled = CompiledLevel::compile(&level)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.level = level.clone();
        room.content.levels = vec![level];
        room.content.enemies = catalog.enemies;
        room.biome1 = None;
        room.biome2 = None;
        room.biome3 = Some(encounter);
        room.enemy = None;
        room.session = LevelSession::new(
            room.compiled.player_spawn,
            MovementParameters::from_profile(&room.content.operators[0].movement),
            room.inventory.active_stats().maximum_health.round() as u32,
            30,
            room.level.bounds.min.y - 5.0,
        );
        room.combat = CombatWorld::new(room.compiled.platform.collision().clone());
        room.evacuated = false;
        room.events.clear();
        Ok(room)
    }

    pub fn load_level4_with_operator(operator: Operator) -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_level1_with_operator(operator)?;
        let level: Level = serde_json::from_str(include_str!("../content/biome4_level.json"))
            .map_err(|error| VerticalSliceError(format!("biome 4 level: {error}")))?;
        let catalog = Biome4EnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let encounter = Biome4Encounter::from_level(&level, catalog.clone())
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.compiled = CompiledLevel::compile(&level)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.level = level.clone();
        room.content.levels = vec![level];
        room.content.enemies = catalog.enemies;
        room.biome1 = None;
        room.biome2 = None;
        room.biome3 = None;
        room.biome4 = Some(encounter);
        room.enemy = None;
        room.session = LevelSession::new(
            room.compiled.player_spawn,
            MovementParameters::from_profile(&room.content.operators[0].movement),
            room.inventory.active_stats().maximum_health.round() as u32,
            30,
            room.level.bounds.min.y - 5.0,
        );
        room.combat = CombatWorld::new(room.compiled.platform.collision().clone());
        room.evacuated = false;
        room.events.clear();
        Ok(room)
    }

    pub fn load_level5_with_operator(operator: Operator) -> Result<Self, VerticalSliceError> {
        let mut room = Self::load_level1_with_operator(operator)?;
        let level: Level = serde_json::from_str(include_str!("../content/biome5_level.json"))
            .map_err(|error| VerticalSliceError(format!("biome 5 level: {error}")))?;
        let catalog = Biome5EnemyCatalog::load_embedded()
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let encounter = Biome5Encounter::from_level(&level, catalog.clone())
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.compiled = CompiledLevel::compile(&level)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        room.level = level.clone();
        room.content.levels = vec![level];
        room.content.enemies = catalog.enemies;
        room.biome1 = None;
        room.biome2 = None;
        room.biome3 = None;
        room.biome4 = None;
        room.biome5 = Some(encounter);
        room.enemy = None;
        room.session = LevelSession::new(
            room.compiled.player_spawn,
            MovementParameters::from_profile(&room.content.operators[0].movement),
            room.inventory.active_stats().maximum_health.round() as u32,
            30,
            room.level.bounds.min.y - 5.0,
        );
        room.combat = CombatWorld::new(room.compiled.platform.collision().clone());
        room.evacuated = false;
        room.events.clear();
        Ok(room)
    }

    pub fn step(
        &mut self,
        input: VerticalSliceInput,
    ) -> Result<&[VerticalSliceEvent], VerticalSliceError> {
        self.events.clear();
        if input.retry_pressed {
            self.restart_attempt()?;
            return Ok(&self.events);
        }
        if self.evacuated || self.session.life != PlayerLife::Alive {
            return Ok(&self.events);
        }

        self.session.tick();
        if input.movement.move_x != 0.0 {
            self.facing = input.movement.move_x.signum();
        }
        self.session
            .movement
            .step(&self.compiled.platform, input.movement, DT);
        if self.session.check_fall() {
            self.events
                .push(VerticalSliceEvent::PlayerDied(DeathCause::Fall));
            return Ok(&self.events);
        }
        if input.weapon_next_pressed {
            let id = self
                .inventory
                .switch_weapon_next()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
            self.events.push(VerticalSliceEvent::WeaponChanged(id));
        }
        if input.weapon_previous_pressed {
            let id = self
                .inventory
                .switch_weapon_previous()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
            self.events.push(VerticalSliceEvent::WeaponChanged(id));
        }
        if self.content.operators[0].role != OperatorRole::Fighter {
            self.fire_weapon(input.fire)?;
        }
        self.update_operator_combat(input);
        self.update_interactions(input.interact_pressed)?;
        if self.evacuated || self.session.life != PlayerLife::Alive {
            return Ok(&self.events);
        }
        self.update_enemy();
        self.update_biome1()?;
        self.update_biome2()?;
        self.update_biome3()?;
        self.update_biome4()?;
        self.update_biome5()?;
        self.combat.step(DT);
        let hits = self.combat.events().to_vec();
        for hit in hits {
            self.apply_hit(hit);
        }
        Ok(&self.events)
    }

    pub fn level(&self) -> &Level {
        &self.level
    }

    pub fn compiled(&self) -> &CompiledLevel {
        &self.compiled
    }

    pub fn inventory(&self) -> &BrigadeInventory {
        &self.inventory
    }

    pub fn inventory_mut(&mut self) -> &mut BrigadeInventory {
        &mut self.inventory
    }

    pub fn sync_inventory(&mut self, inventory: BrigadeInventory) {
        self.inventory = inventory;
        let maximum = self.inventory.active_stats().maximum_health.round() as u32;
        let previous = self.session.health.maximum;
        self.session.health.maximum = maximum;
        self.session.health.current = self
            .session
            .health
            .current
            .saturating_add(maximum.saturating_sub(previous))
            .min(maximum);
    }

    pub fn session(&self) -> &LevelSession {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut LevelSession {
        &mut self.session
    }

    pub fn operator(&self) -> &Operator {
        &self.content.operators[0]
    }

    pub fn enemy(&self) -> &EnemyActor {
        self.enemy.as_ref().expect("level 1 common enemy")
    }

    pub fn biome1(&self) -> Option<&Biome1Encounter> {
        self.biome1.as_ref()
    }

    pub fn biome1_mut(&mut self) -> Option<&mut Biome1Encounter> {
        self.biome1.as_mut()
    }

    pub fn biome2(&self) -> Option<&Biome2Encounter> {
        self.biome2.as_ref()
    }

    pub fn biome2_mut(&mut self) -> Option<&mut Biome2Encounter> {
        self.biome2.as_mut()
    }

    pub fn biome3(&self) -> Option<&Biome3Encounter> {
        self.biome3.as_ref()
    }

    pub fn biome3_mut(&mut self) -> Option<&mut Biome3Encounter> {
        self.biome3.as_mut()
    }

    pub fn biome4(&self) -> Option<&Biome4Encounter> {
        self.biome4.as_ref()
    }

    pub fn biome4_mut(&mut self) -> Option<&mut Biome4Encounter> {
        self.biome4.as_mut()
    }

    pub fn biome5(&self) -> Option<&Biome5Encounter> {
        self.biome5.as_ref()
    }

    pub fn biome5_mut(&mut self) -> Option<&mut Biome5Encounter> {
        self.biome5.as_mut()
    }

    pub fn player_body(&self) -> Aabb {
        self.session.movement.character.body
    }

    pub fn evacuated(&self) -> bool {
        self.evacuated
    }

    pub fn events(&self) -> &[VerticalSliceEvent] {
        &self.events
    }

    fn fire_weapon(&mut self, fire: bool) -> Result<(), VerticalSliceError> {
        let source = DamageSource {
            entity: PLAYER_ID,
            team: Team::Player,
        };
        let shots = self
            .inventory
            .tick_active(fire, source)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        let player = self.player_body();
        let origin = Vec2::new(
            (player.min.x + player.max.x) * 0.5 + self.facing * 0.5,
            (player.min.y + player.max.y) * 0.5,
        );
        for shot in shots {
            let projectile = shot.projectile;
            self.combat.spawn_projectile(
                Aabb::from_center(origin, Vec2::new(projectile.radius, projectile.radius)),
                Vec2::new(self.facing * projectile.speed, 0.0),
                shot.damage,
                projectile.lifetime_ticks,
                projectile.piercing,
            );
            self.events.push(VerticalSliceEvent::ShotFired);
        }
        Ok(())
    }

    fn update_operator_combat(&mut self, input: VerticalSliceInput) {
        let source = DamageSource {
            entity: PLAYER_ID,
            team: Team::Player,
        };
        let target = self.hostile_target();
        let body = self.player_body();
        let outcome = self.operator_combat.tick(
            &mut self.combat,
            OperatorCombatInput {
                body,
                facing: self.facing,
                fire: input.fire,
                special: input.special,
                special_pressed: input.special_pressed,
                target,
            },
            source,
        );
        if outcome.primary_fired {
            self.events.push(VerticalSliceEvent::ShotFired);
        }
        if outcome.special_used {
            self.events.push(VerticalSliceEvent::SpecialUsed(
                self.content.operators[0].role,
            ));
        }
    }

    fn update_interactions(&mut self, interact: bool) -> Result<(), VerticalSliceError> {
        let player = self.player_body();
        let events = self
            .compiled
            .interactions
            .step(&mut self.compiled.platform, player, true, interact)
            .to_vec();
        for event in events {
            match event {
                InteractionEvent::PickedUp { artifact_id, .. } => {
                    self.inventory
                        .unlock_artifact(&artifact_id)
                        .map_err(|error| VerticalSliceError(error.to_string()))?;
                    let operator = self.inventory.active_operator().clone();
                    self.inventory
                        .equip(&operator, &artifact_id)
                        .map_err(|error| VerticalSliceError(error.to_string()))?;
                    self.session
                        .runtime
                        .collected_artifacts
                        .insert(artifact_id.clone());
                    self.events
                        .push(VerticalSliceEvent::ArtifactPickedUp(artifact_id.clone()));
                    self.events
                        .push(VerticalSliceEvent::ArtifactEquipped(artifact_id));
                }
                InteractionEvent::CheckpointReached(checkpoint) => {
                    let id = checkpoint.id.clone();
                    self.session.activate_checkpoint(checkpoint);
                    self.events
                        .push(VerticalSliceEvent::CheckpointActivated(id));
                }
                InteractionEvent::BossEntered { boss_id, .. } => {
                    self.events.push(VerticalSliceEvent::BossEngaged(boss_id));
                }
                InteractionEvent::Evacuated(_) => {
                    self.evacuated = true;
                    self.inventory.finish_level();
                    self.events.push(VerticalSliceEvent::Evacuated);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn hostile_target(&self) -> Option<Vec2> {
        let player = self.player_body();
        let player = Vec2::new(
            (player.min.x + player.max.x) * 0.5,
            (player.min.y + player.max.y) * 0.5,
        );
        let mut nearest: Option<(f32, Vec2)> = None;
        let mut consider = |body: Aabb| {
            let position = Vec2::new(
                (body.min.x + body.max.x) * 0.5,
                (body.min.y + body.max.y) * 0.5,
            );
            let delta = position - player;
            let distance = delta.x * delta.x + delta.y * delta.y;
            if nearest.is_none_or(|(current, _)| distance < current) {
                nearest = Some((distance, position));
            }
        };
        if let Some(enemy) = &self.enemy {
            if enemy.ai().state() != AiState::Dead {
                consider(enemy.body());
            }
        }
        if let Some(encounter) = &self.biome1 {
            for enemy in encounter.enemies() {
                if enemy.actor().ai().health().current > 0 {
                    consider(enemy.actor().body());
                }
            }
        }
        if let Some(encounter) = &self.biome2 {
            for enemy in encounter.enemies() {
                if enemy.actor().ai().health().current > 0 {
                    consider(enemy.actor().body());
                }
            }
            if let Some(boss) = encounter.boss() {
                if boss.actor().ai().health().current > 0 {
                    consider(boss.actor().body());
                }
            }
        }
        if let Some(encounter) = &self.biome3 {
            for enemy in encounter.enemies() {
                if enemy.actor().ai().health().current > 0 {
                    consider(enemy.actor().body());
                }
            }
        }
        if let Some(encounter) = &self.biome4 {
            for enemy in encounter.enemies() {
                if enemy.actor().ai().health().current > 0 {
                    consider(enemy.actor().body());
                }
            }
            if let Some(boss) = encounter.boss() {
                if boss.actor().ai().health().current > 0 {
                    consider(boss.actor().body());
                }
            }
        }
        if let Some(encounter) = &self.biome5 {
            for enemy in encounter.enemies() {
                if enemy.actor().ai().health().current > 0 {
                    consider(enemy.actor().body());
                }
            }
        }
        nearest.map(|(_, position)| position)
    }

    fn update_enemy(&mut self) {
        let player_body = self.player_body();
        let Some(enemy) = &mut self.enemy else {
            return;
        };
        if enemy.ai().state() != AiState::Dead {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(ENEMY_ID, Team::Enemy),
                body: enemy.body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        enemy.step(&self.compiled.platform, &mut self.combat, target, true, DT);
    }

    fn update_biome1(&mut self) -> Result<(), VerticalSliceError> {
        let player_body = self.player_body();
        let Some(encounter) = &mut self.biome1 else {
            return Ok(());
        };
        for enemy in encounter.enemies() {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(enemy.actor().ai().id(), Team::Enemy),
                body: enemy.actor().body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        encounter
            .step_with_combat(&mut self.combat, target, true, DT)
            .map_err(|error| VerticalSliceError(error.to_string()))
    }

    fn update_biome2(&mut self) -> Result<(), VerticalSliceError> {
        let player_body = self.player_body();
        let Some(encounter) = &mut self.biome2 else {
            return Ok(());
        };
        for enemy in encounter.enemies() {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(enemy.actor().ai().id(), Team::Enemy),
                body: enemy.actor().body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        encounter
            .step_level_with_combat(&mut self.combat, target, true, DT)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        if encounter.evacuated() && !self.evacuated {
            self.evacuated = true;
            self.inventory.finish_level();
            self.events.push(VerticalSliceEvent::Evacuated);
        }
        Ok(())
    }

    fn update_biome3(&mut self) -> Result<(), VerticalSliceError> {
        let player_body = self.player_body();
        let Some(encounter) = &mut self.biome3 else {
            return Ok(());
        };
        for enemy in encounter.enemies() {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(enemy.actor().ai().id(), Team::Enemy),
                body: enemy.actor().body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        encounter
            .step_level_with_combat(&mut self.combat, target, true, DT)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        if encounter.evacuated() && !self.evacuated {
            self.evacuated = true;
            self.inventory.finish_level();
            self.events.push(VerticalSliceEvent::Evacuated);
        }
        Ok(())
    }

    fn update_biome4(&mut self) -> Result<(), VerticalSliceError> {
        let player_body = self.player_body();
        let Some(encounter) = &mut self.biome4 else {
            return Ok(());
        };
        for enemy in encounter.enemies() {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(enemy.actor().ai().id(), Team::Enemy),
                body: enemy.actor().body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        encounter
            .step_level_with_combat(&mut self.combat, target, true, DT)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        if encounter.evacuated() && !self.evacuated {
            self.evacuated = true;
            self.inventory.finish_level();
            self.events.push(VerticalSliceEvent::Evacuated);
        }
        Ok(())
    }

    fn update_biome5(&mut self) -> Result<(), VerticalSliceError> {
        let player_body = self.player_body();
        let Some(encounter) = &mut self.biome5 else {
            return Ok(());
        };
        for enemy in encounter.enemies() {
            self.combat.insert_target(CombatTarget {
                damage: DamageTarget::new(enemy.actor().ai().id(), Team::Enemy),
                body: enemy.actor().body(),
            });
        }
        let target = CombatTarget {
            damage: DamageTarget::new(PLAYER_ID, Team::Player),
            body: player_body,
        };
        encounter
            .step_level_with_combat(&mut self.combat, target, true, DT)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        if encounter.evacuated() && !self.evacuated {
            self.evacuated = true;
            self.inventory.finish_level();
            self.events.push(VerticalSliceEvent::Evacuated);
        }
        Ok(())
    }

    fn apply_hit(&mut self, hit: HitEvent) {
        if hit.target == PLAYER_ID && self.session.life == PlayerLife::Alive {
            let source_x = self.enemy.as_ref().map_or_else(
                || {
                    let body = self.player_body();
                    (body.min.x + body.max.x) * 0.5
                },
                |enemy| (enemy.body().min.x + enemy.body().max.x) * 0.5,
            );
            let outcome = self.session.apply_contact_damage(
                ContactDamage {
                    amount: (hit.final_amount as f32 * self.operator_combat.damage_multiplier())
                        .round() as u32,
                    knockback: Vec2::new(4.0, 6.0),
                },
                source_x,
            );
            match outcome {
                DamageOutcome::Applied { .. } => self
                    .events
                    .push(VerticalSliceEvent::PlayerDamaged(hit.final_amount)),
                DamageOutcome::Died => {
                    self.events
                        .push(VerticalSliceEvent::PlayerDamaged(hit.final_amount));
                    self.events
                        .push(VerticalSliceEvent::PlayerDied(DeathCause::Damage));
                }
                DamageOutcome::Ignored => {}
            }
        } else if hit.target == ENEMY_ID
            && self
                .enemy
                .as_ref()
                .is_some_and(|enemy| enemy.ai().state() != AiState::Dead)
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            let enemy = self.enemy.as_mut().unwrap();
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(CommonEnemyKind::Skitter.id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(ENEMY_ID);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(boss) = self
            .biome2
            .as_mut()
            .and_then(|encounter| encounter.boss_mut())
            .filter(|boss| boss.actor().ai().id() == hit.target)
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if boss.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id("enemy.boss_relay_warden".to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(enemy) = self
            .biome2
            .as_mut()
            .and_then(|encounter| encounter.enemy_by_entity_mut(hit.target))
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(enemy.kind().id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(enemy) = self
            .biome3
            .as_mut()
            .and_then(|encounter| encounter.enemy_by_entity_mut(hit.target))
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(enemy.kind().id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(boss) = self
            .biome4
            .as_mut()
            .and_then(|encounter| encounter.boss_mut())
            .filter(|boss| boss.actor().ai().id() == hit.target)
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if boss.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id("enemy.boss_forge_colossus".to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(enemy) = self
            .biome4
            .as_mut()
            .and_then(|encounter| encounter.enemy_by_entity_mut(hit.target))
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(enemy.kind().id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(enemy) = self
            .biome5
            .as_mut()
            .and_then(|encounter| encounter.enemy_by_entity_mut(hit.target))
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(enemy.kind().id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        } else if let Some(enemy) = self
            .biome1
            .as_mut()
            .and_then(|encounter| encounter.enemy_by_entity_mut(hit.target))
        {
            let mut packet = DamagePacket::new(hit.source, hit.kind, hit.raw_amount);
            packet.specialization_multiplier = hit.multiplier;
            if enemy.apply_damage(packet) == Ok(DamageOutcome::Died) {
                let id = Id(enemy.kind().id().to_owned());
                self.session.runtime.defeated_enemies.insert(id.clone());
                self.combat.remove_target(hit.target);
                self.events.push(VerticalSliceEvent::EnemyDefeated(id));
            } else {
                self.events
                    .push(VerticalSliceEvent::EnemyDamaged(hit.final_amount));
            }
        }
    }

    pub fn restart_attempt(&mut self) -> Result<(), VerticalSliceError> {
        let mut inventory = BrigadeInventory::from_content(&self.content)
            .map_err(|error| VerticalSliceError(error.to_string()))?;
        inventory.start_level();
        self.session.restart_attempt();
        self.compiled
            .interactions
            .restart(&mut self.compiled.platform);
        self.enemy = if self.biome2.is_some()
            || self.biome3.is_some()
            || self.biome4.is_some()
            || self.biome5.is_some()
        {
            None
        } else {
            Some(spawn_enemy(&self.common_enemies, &self.level)?)
        };
        if self.biome1.is_some() {
            let catalog = Biome1EnemyCatalog::load_embedded()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
            self.biome1 = Some(
                Biome1Encounter::from_level(&self.level, catalog)
                    .map_err(|error| VerticalSliceError(error.to_string()))?,
            );
        }
        if let Some(encounter) = self.biome2.as_mut() {
            encounter
                .retry()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
        }
        if let Some(encounter) = self.biome3.as_mut() {
            encounter
                .retry()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
        }
        if let Some(encounter) = self.biome4.as_mut() {
            encounter
                .retry()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
        }
        if let Some(encounter) = self.biome5.as_mut() {
            encounter
                .retry()
                .map_err(|error| VerticalSliceError(error.to_string()))?;
        }
        self.combat = CombatWorld::new(self.compiled.platform.collision().clone());
        self.inventory = inventory;
        self.operator_combat = OperatorCombat::new(self.content.operators[0].role);
        self.facing = 1.0;
        self.evacuated = false;
        self.events
            .push(VerticalSliceEvent::AttemptRestarted(self.session.attempts));
        Ok(())
    }
}

fn arden() -> Operator {
    Operator {
        id: Id("operator.arden".to_owned()),
        name: "operator.arden.name".to_owned(),
        description: "operator.arden.description".to_owned(),
        age: 23,
        role: OperatorRole::Marksman,
        quotes: vec![
            "operator.arden.quote.1".to_owned(),
            "operator.arden.quote.2".to_owned(),
            "operator.arden.quote.3".to_owned(),
        ],
        movement: MovementProfile {
            run_speed: 7.5,
            ground_acceleration: 60.0,
            air_control: 0.5,
            jump_speed: 15.0,
            gait: GaitStyle::Precise,
        },
        damage_specialization: DamageType::Kinetic,
        starting_artifacts: vec![Id("artifact.arden_rifle".to_owned())],
        appearance: VectorAppearance { shapes: Vec::new() },
    }
}

fn spawn_enemy(
    catalog: &CommonEnemyCatalog,
    level: &Level,
) -> Result<EnemyActor, VerticalSliceError> {
    let spawn = level
        .spawns
        .first()
        .ok_or_else(|| VerticalSliceError("vertical slice has no enemy spawn".to_owned()))?;
    if spawn.enemy_id.0 != CommonEnemyKind::Skitter.id() || spawn.count != 1 {
        return Err(VerticalSliceError(
            "vertical slice expects one Skitter spawn".to_owned(),
        ));
    }
    catalog
        .spawn(
            CommonEnemyKind::Skitter,
            ENEMY_ID,
            Vec2::new(spawn.position.x, spawn.position.y),
        )
        .map_err(|error| VerticalSliceError(error.to_string()))
}

#[cfg(test)]
mod tests {
    use crate::inventory::InventoryPhase;

    use super::*;

    #[test]
    fn embedded_room_composes_real_movement_combat_inventory_and_extraction() {
        let mut room = VerticalSliceRoom::load_embedded().unwrap();
        assert!(
            room.compiled
                .platform
                .support(room.compiled.player_spawn, true)
                .is_some()
        );
        let start_x = room.player_body().min.x;
        room.step(VerticalSliceInput {
            movement: MovementInput {
                move_x: 1.0,
                ..MovementInput::default()
            },
            ..VerticalSliceInput::default()
        })
        .unwrap();
        assert!(room.player_body().min.x > start_x);
        room.step(VerticalSliceInput {
            fire: true,
            ..VerticalSliceInput::default()
        })
        .unwrap();
        assert!(room.events().contains(&VerticalSliceEvent::ShotFired));

        room.session.movement.character.body = Aabb::new(Vec2::new(9.1, 1.0), Vec2::new(9.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        assert!(
            room.events()
                .contains(&VerticalSliceEvent::ArtifactPickedUp(Id(
                    "artifact.stabilizer".to_owned()
                )))
        );
        assert!(room.inventory.active_stats().damage_multiplier > 1.0);

        room.session.movement.character.body =
            Aabb::new(Vec2::new(21.1, 1.0), Vec2::new(21.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        assert!(room.evacuated());
        assert_eq!(room.inventory.phase(), InventoryPhase::BetweenLevels);
        assert!(room.events().contains(&VerticalSliceEvent::Evacuated));
    }

    #[test]
    fn retry_restores_the_original_enemy_and_arsenal() {
        let mut room = VerticalSliceRoom::load_embedded().unwrap();
        room.session.apply_contact_damage(
            ContactDamage {
                amount: 100,
                knockback: Vec2::ZERO,
            },
            0.0,
        );
        room.step(VerticalSliceInput {
            retry_pressed: true,
            ..VerticalSliceInput::default()
        })
        .unwrap();
        assert_eq!(room.session.attempts, 2);
        assert_eq!(room.session.life, PlayerLife::Alive);
        assert_eq!(room.enemy().ai().health().current, 36);
        assert!(
            !room
                .inventory
                .arsenal()
                .contains(&Id("artifact.stabilizer".to_owned()))
        );
        assert!(
            room.events()
                .contains(&VerticalSliceEvent::AttemptRestarted(2))
        );
    }
}
