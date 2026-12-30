use syringa_p::physics::{Aabb, Vec2};

use crate::bombardier::{BombardierCombat, BombardierEvent, BombardierInput};
use crate::combat::{CombatWorld, DamageSource};
use crate::content::OperatorRole;
use crate::fighter::{FighterCombat, FighterEvent, FighterInput};
use crate::generalist::{GeneralistCombat, GeneralistInput};
use crate::mage::{MageCombat, MageEvent, MageInput};
use crate::marksman::{MarksmanCombat, MarksmanInput, MarksmanShotKind};
use crate::roboticist::{DroneEvent, RoboticistCombat, RoboticistInput};

#[derive(Debug, Clone)]
pub enum OperatorCombat {
    Marksman(MarksmanCombat),
    Mage(MageCombat),
    Bombardier(BombardierCombat),
    Fighter(FighterCombat),
    Roboticist(RoboticistCombat),
    Generalist(GeneralistCombat),
}

#[derive(Debug, Clone, Copy)]
pub struct OperatorCombatInput {
    pub body: Aabb,
    pub facing: f32,
    pub fire: bool,
    pub special: bool,
    pub special_pressed: bool,
    pub target: Option<Vec2>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OperatorCombatOutcome {
    pub primary_fired: bool,
    pub special_used: bool,
}

impl OperatorCombat {
    pub fn new(role: OperatorRole) -> Self {
        match role {
            OperatorRole::Marksman => Self::Marksman(MarksmanCombat::new()),
            OperatorRole::Mage => Self::Mage(MageCombat::new()),
            OperatorRole::Bombardier => Self::Bombardier(BombardierCombat::new()),
            OperatorRole::Fighter => Self::Fighter(FighterCombat::new()),
            OperatorRole::Roboticist => Self::Roboticist(RoboticistCombat::new()),
            OperatorRole::General => Self::Generalist(GeneralistCombat::new()),
        }
    }

    pub fn tick(
        &mut self,
        combat: &mut CombatWorld,
        input: OperatorCombatInput,
        source: DamageSource,
    ) -> OperatorCombatOutcome {
        let origin = Vec2::new(
            (input.body.min.x + input.body.max.x) * 0.5 + input.facing * 0.5,
            (input.body.min.y + input.body.max.y) * 0.5,
        );
        let forward_target = origin + Vec2::new(input.facing * 6.0, 0.0);
        match self {
            Self::Marksman(combat_system) => {
                let shots = combat_system.tick(
                    MarksmanInput {
                        fire: false,
                        special: input.special,
                    },
                    source,
                );
                let special_used = shots
                    .iter()
                    .any(|shot| shot.kind == MarksmanShotKind::ChargedPiercing);
                for shot in shots {
                    shot.spawn(combat, origin, Vec2::new(input.facing, 0.0), false);
                }
                OperatorCombatOutcome {
                    special_used,
                    ..OperatorCombatOutcome::default()
                }
            }
            Self::Mage(combat_system) => {
                let events = combat_system.tick(
                    combat,
                    origin,
                    input.target.unwrap_or(forward_target),
                    MageInput {
                        fire_pressed: false,
                        special_pressed: input.special_pressed,
                    },
                    source,
                );
                OperatorCombatOutcome {
                    special_used: events
                        .iter()
                        .any(|event| matches!(event, MageEvent::AreaTelegraphed { .. })),
                    ..OperatorCombatOutcome::default()
                }
            }
            Self::Bombardier(combat_system) => {
                let events = combat_system.tick(
                    combat,
                    origin,
                    BombardierInput {
                        fire: false,
                        special_pressed: input.special_pressed,
                    },
                    source,
                );
                OperatorCombatOutcome {
                    special_used: events
                        .iter()
                        .any(|event| matches!(event, BombardierEvent::ClusterLaunched)),
                    ..OperatorCombatOutcome::default()
                }
            }
            Self::Fighter(combat_system) => {
                let events = combat_system.tick(
                    combat,
                    input.body,
                    input.facing,
                    FighterInput {
                        attack_pressed: input.fire,
                        guard_pressed: input.special_pressed,
                    },
                    source,
                );
                OperatorCombatOutcome {
                    primary_fired: events
                        .iter()
                        .any(|event| matches!(event, FighterEvent::Started(_))),
                    special_used: events
                        .iter()
                        .any(|event| matches!(event, FighterEvent::GuardStarted)),
                }
            }
            Self::Roboticist(combat_system) => {
                let events = combat_system.tick(
                    combat,
                    origin,
                    input.target,
                    RoboticistInput {
                        deploy_pressed: input.special_pressed,
                        recall_pressed: false,
                    },
                    source,
                );
                OperatorCombatOutcome {
                    special_used: events
                        .iter()
                        .any(|event| matches!(event, DroneEvent::Deployed(_))),
                    ..OperatorCombatOutcome::default()
                }
            }
            Self::Generalist(combat_system) => {
                let previous_cooldown = combat_system.special_cooldown();
                combat_system.tick(
                    combat,
                    origin,
                    input.target.unwrap_or(forward_target),
                    GeneralistInput {
                        fire: false,
                        special_pressed: input.special_pressed,
                    },
                    source,
                );
                OperatorCombatOutcome {
                    special_used: previous_cooldown == 0 && combat_system.special_cooldown() > 0,
                    ..OperatorCombatOutcome::default()
                }
            }
        }
    }

    pub fn damage_multiplier(&self) -> f32 {
        match self {
            Self::Fighter(combat) => combat.damage_multiplier(),
            _ => 1.0,
        }
    }
}
