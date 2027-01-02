use syringa_p::physics::Vec2;

use crate::combat::{
    DamagePacket, DamageRejection, DamageSource, DamageTarget, EntityId, HitEvent, Team,
    calculate_hit,
};
use crate::content::{Attack, DamageType, EnemyAiBehavior};
use crate::health::{DamageOutcome, Health};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AiParameters {
    pub detection_range: f32,
    pub field_of_view_degrees: f32,
    pub attack_range: f32,
    pub memory_ticks: u16,
    pub telegraph_ticks: u16,
    pub attack_ticks: u16,
    pub recover_ticks: u16,
    pub hurt_ticks: u16,
    pub invulnerability_ticks: u32,
    pub attack_damage: f32,
    pub attack_damage_kind: DamageType,
}

impl Default for AiParameters {
    fn default() -> Self {
        Self {
            detection_range: 12.0,
            field_of_view_degrees: 140.0,
            attack_range: 2.0,
            memory_ticks: 90,
            telegraph_ticks: 18,
            attack_ticks: 3,
            recover_ticks: 30,
            hurt_ticks: 8,
            invulnerability_ticks: 4,
            attack_damage: 10.0,
            attack_damage_kind: DamageType::Kinetic,
        }
    }
}

impl AiParameters {
    pub fn from_resource(parameters: EnemyAiBehavior, attack: &Attack) -> Self {
        Self {
            detection_range: parameters.detection_range,
            field_of_view_degrees: parameters.field_of_view_degrees,
            attack_range: attack.range,
            memory_ticks: parameters.memory_ticks,
            telegraph_ticks: parameters.telegraph_ticks,
            attack_ticks: parameters.attack_ticks,
            recover_ticks: attack.cooldown_ticks as u16,
            hurt_ticks: parameters.hurt_ticks,
            invulnerability_ticks: parameters.invulnerability_ticks,
            attack_damage: attack.damage.amount,
            attack_damage_kind: attack.damage.kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiState {
    Idle,
    Pursue,
    Telegraph,
    Attack,
    Recover,
    Hurt,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetObservation {
    pub position: Vec2,
    pub alive: bool,
    pub line_of_sight: bool,
}

impl TargetObservation {
    pub fn visible(position: Vec2) -> Self {
        Self {
            position,
            alive: true,
            line_of_sight: true,
        }
    }

    pub fn hidden() -> Self {
        Self {
            position: Vec2::ZERO,
            alive: false,
            line_of_sight: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyIntent {
    pub target: Option<Vec2>,
    pub facing: f32,
    pub can_move: bool,
    pub telegraphing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AiEvent {
    StateChanged {
        from: AiState,
        to: AiState,
    },
    Detected {
        target: Vec2,
    },
    Lost,
    Attack {
        origin: Vec2,
        target: Vec2,
        damage: DamagePacket,
    },
    Damaged(HitEvent),
    Died,
}

#[derive(Debug, Clone)]
pub struct EnemyAi {
    id: EntityId,
    position: Vec2,
    facing: f32,
    parameters: AiParameters,
    health: Health,
    state: AiState,
    state_ticks: u32,
    memory_remaining: u16,
    last_known_target: Option<Vec2>,
    target_visible: bool,
    attack_target: Vec2,
    events: Vec<AiEvent>,
}

impl EnemyAi {
    pub fn new(
        id: EntityId,
        position: Vec2,
        maximum_health: u32,
        parameters: AiParameters,
    ) -> Self {
        Self {
            id,
            position,
            facing: 1.0,
            health: Health::new(maximum_health, parameters.invulnerability_ticks),
            parameters,
            state: AiState::Idle,
            state_ticks: 0,
            memory_remaining: 0,
            last_known_target: None,
            target_visible: false,
            attack_target: position,
            events: Vec::new(),
        }
    }

    pub fn step(&mut self, observation: TargetObservation) -> &[AiEvent] {
        self.events.clear();
        self.health.tick();
        if self.state == AiState::Dead {
            return &self.events;
        }

        self.target_visible = self.can_detect(observation);
        if self.target_visible {
            self.last_known_target = Some(observation.position);
            self.memory_remaining = self.parameters.memory_ticks;
            if self.state == AiState::Idle {
                self.transition(AiState::Pursue);
                self.events.push(AiEvent::Detected {
                    target: observation.position,
                });
            }
            if matches!(self.state, AiState::Pursue | AiState::Telegraph) {
                self.facing = if observation.position.x >= self.position.x {
                    1.0
                } else {
                    -1.0
                };
            }
        } else if self.last_known_target.is_some() {
            self.memory_remaining = self.memory_remaining.saturating_sub(1);
            if self.memory_remaining == 0 {
                self.last_known_target = None;
                self.events.push(AiEvent::Lost);
            }
        }

        match self.state {
            AiState::Idle => {}
            AiState::Pursue => {
                if self.last_known_target.is_none() {
                    self.transition(AiState::Idle);
                } else if self.target_visible
                    && distance(self.position, observation.position) <= self.parameters.attack_range
                {
                    self.attack_target = observation.position;
                    self.transition(AiState::Telegraph);
                }
            }
            AiState::Telegraph => {
                if self.state_ticks >= u32::from(self.parameters.telegraph_ticks) {
                    self.transition(AiState::Attack);
                    self.events.push(AiEvent::Attack {
                        origin: self.position,
                        target: self.attack_target,
                        damage: DamagePacket::new(
                            DamageSource {
                                entity: self.id,
                                team: Team::Enemy,
                            },
                            self.parameters.attack_damage_kind,
                            self.parameters.attack_damage,
                        ),
                    });
                }
            }
            AiState::Attack => {
                if self.state_ticks >= u32::from(self.parameters.attack_ticks) {
                    self.transition(AiState::Recover);
                }
            }
            AiState::Recover | AiState::Hurt => {
                let duration = if self.state == AiState::Recover {
                    self.parameters.recover_ticks
                } else {
                    self.parameters.hurt_ticks
                };
                if self.state_ticks >= u32::from(duration) {
                    let next = if self.last_known_target.is_some() {
                        AiState::Pursue
                    } else {
                        AiState::Idle
                    };
                    self.transition(next);
                }
            }
            AiState::Dead => {}
        }
        self.state_ticks = self.state_ticks.saturating_add(1);
        &self.events
    }

    pub fn apply_damage(&mut self, packet: DamagePacket) -> Result<DamageOutcome, DamageRejection> {
        let hit = calculate_hit(packet, DamageTarget::new(self.id, Team::Enemy))?;
        let outcome = hit.apply(&mut self.health);
        if outcome == DamageOutcome::Ignored {
            return Ok(outcome);
        }
        self.events.push(AiEvent::Damaged(hit));
        if outcome == DamageOutcome::Died {
            self.last_known_target = None;
            self.target_visible = false;
            self.transition(AiState::Dead);
            self.events.push(AiEvent::Died);
        } else {
            self.transition(AiState::Hurt);
        }
        Ok(outcome)
    }

    pub fn intent(&self) -> EnemyIntent {
        EnemyIntent {
            target: self.last_known_target,
            facing: self.facing,
            can_move: matches!(self.state, AiState::Idle | AiState::Pursue),
            telegraphing: self.state == AiState::Telegraph,
        }
    }

    pub fn can_detect(&self, observation: TargetObservation) -> bool {
        if !observation.alive || !observation.line_of_sight {
            return false;
        }
        let delta = observation.position - self.position;
        let distance_squared = delta.x * delta.x + delta.y * delta.y;
        if !distance_squared.is_finite()
            || distance_squared > self.parameters.detection_range.powi(2)
        {
            return false;
        }
        if self.parameters.field_of_view_degrees >= 360.0 || distance_squared == 0.0 {
            return true;
        }
        let inverse_distance = distance_squared.sqrt().recip();
        let forward_dot = delta.x * self.facing * inverse_distance;
        let threshold = (self.parameters.field_of_view_degrees.clamp(0.0, 360.0) * 0.5)
            .to_radians()
            .cos();
        forward_dot >= threshold
    }

    pub fn set_position(&mut self, position: Vec2) {
        self.position = position;
    }

    pub fn set_facing(&mut self, facing: f32) {
        self.facing = if facing < 0.0 { -1.0 } else { 1.0 };
    }

    pub fn id(&self) -> EntityId {
        self.id
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn facing(&self) -> f32 {
        self.facing
    }

    pub fn health(&self) -> Health {
        self.health
    }

    pub fn state(&self) -> AiState {
        self.state
    }

    pub fn state_ticks(&self) -> u32 {
        self.state_ticks
    }

    pub fn target_visible(&self) -> bool {
        self.target_visible
    }

    pub fn last_known_target(&self) -> Option<Vec2> {
        self.last_known_target
    }

    pub fn parameters(&self) -> AiParameters {
        self.parameters
    }

    pub fn events(&self) -> &[AiEvent] {
        &self.events
    }

    fn transition(&mut self, next: AiState) {
        if self.state == next {
            return;
        }
        let previous = self.state;
        self.state = next;
        self.state_ticks = 0;
        self.events.push(AiEvent::StateChanged {
            from: previous,
            to: next,
        });
    }
}

fn distance(first: Vec2, second: Vec2) -> f32 {
    let delta = second - first;
    (delta.x * delta.x + delta.y * delta.y).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enemy(parameters: AiParameters) -> EnemyAi {
        EnemyAi::new(EntityId(10), Vec2::ZERO, 50, parameters)
    }

    fn player_damage(amount: f32) -> DamagePacket {
        DamagePacket::new(
            DamageSource {
                entity: EntityId(1),
                team: Team::Player,
            },
            DamageType::Energy,
            amount,
        )
    }

    #[test]
    fn sensors_respect_range_facing_and_line_of_sight() {
        let mut enemy = enemy(AiParameters {
            detection_range: 5.0,
            field_of_view_degrees: 90.0,
            ..AiParameters::default()
        });
        assert!(!enemy.can_detect(TargetObservation::visible(Vec2::new(-2.0, 0.0))));
        assert!(!enemy.can_detect(TargetObservation::visible(Vec2::new(6.0, 0.0))));
        assert!(enemy.can_detect(TargetObservation::visible(Vec2::new(4.0, 0.0))));
        assert!(!enemy.can_detect(TargetObservation {
            line_of_sight: false,
            ..TargetObservation::visible(Vec2::new(4.0, 0.0))
        }));
        enemy.set_facing(-1.0);
        assert!(enemy.can_detect(TargetObservation::visible(Vec2::new(-4.0, 0.0))));
    }

    #[test]
    fn detection_memory_and_loss_are_fixed_tick_transitions() {
        let mut enemy = enemy(AiParameters {
            memory_ticks: 2,
            ..AiParameters::default()
        });
        enemy.step(TargetObservation::visible(Vec2::new(5.0, 0.0)));
        assert_eq!(enemy.state(), AiState::Pursue);
        assert_eq!(enemy.last_known_target(), Some(Vec2::new(5.0, 0.0)));
        enemy.step(TargetObservation::hidden());
        assert_eq!(enemy.state(), AiState::Pursue);
        let events = enemy.step(TargetObservation::hidden());
        assert!(events.contains(&AiEvent::Lost));
        assert_eq!(enemy.state(), AiState::Idle);
        assert_eq!(enemy.last_known_target(), None);
    }

    #[test]
    fn telegraph_precedes_one_attack_with_locked_target_and_cooldown() {
        let mut enemy = enemy(AiParameters {
            telegraph_ticks: 2,
            attack_ticks: 1,
            recover_ticks: 2,
            ..AiParameters::default()
        });
        let target = TargetObservation::visible(Vec2::new(1.0, 0.0));
        enemy.step(target);
        assert_eq!(enemy.state(), AiState::Telegraph);
        enemy.step(target);
        assert_eq!(enemy.state(), AiState::Telegraph);
        let (attack, attack_count) = {
            let events = enemy.step(TargetObservation::hidden());
            let attack = events.iter().find_map(|event| match event {
                AiEvent::Attack { target, damage, .. } => Some((*target, *damage)),
                _ => None,
            });
            let count = events
                .iter()
                .filter(|event| matches!(event, AiEvent::Attack { .. }))
                .count();
            (attack, count)
        };
        assert_eq!(enemy.state(), AiState::Attack);
        assert_eq!(attack.map(|value| value.0), Some(Vec2::new(1.0, 0.0)));
        assert_eq!(attack.map(|value| value.1.base_amount), Some(10.0));
        assert_eq!(attack_count, 1);
        enemy.step(target);
        assert_eq!(enemy.state(), AiState::Recover);
        enemy.step(target);
        enemy.step(target);
        assert_eq!(enemy.state(), AiState::Pursue);
        enemy.step(target);
        assert_eq!(enemy.state(), AiState::Telegraph);
    }

    #[test]
    fn damage_uses_shared_health_rules_and_death_is_terminal() {
        let mut enemy = enemy(AiParameters {
            invulnerability_ticks: 2,
            ..AiParameters::default()
        });
        assert_eq!(
            enemy.apply_damage(player_damage(20.0)),
            Ok(DamageOutcome::Applied { remaining: 30 })
        );
        assert_eq!(enemy.state(), AiState::Hurt);
        assert_eq!(
            enemy.apply_damage(player_damage(20.0)),
            Ok(DamageOutcome::Ignored)
        );
        enemy.step(TargetObservation::hidden());
        enemy.step(TargetObservation::hidden());
        assert_eq!(
            enemy.apply_damage(player_damage(30.0)),
            Ok(DamageOutcome::Died)
        );
        assert_eq!(enemy.state(), AiState::Dead);
        assert_eq!(enemy.health().current, 0);
        enemy.step(TargetObservation::visible(Vec2::new(1.0, 0.0)));
        assert_eq!(enemy.state(), AiState::Dead);
        assert!(enemy.events().is_empty());
    }

    #[test]
    fn identical_observation_and_damage_sequences_are_deterministic() {
        let parameters = AiParameters {
            telegraph_ticks: 2,
            attack_ticks: 1,
            recover_ticks: 1,
            ..AiParameters::default()
        };
        let mut first = enemy(parameters);
        let mut second = first.clone();
        for tick in 0..30 {
            let observation = if (5..9).contains(&tick) {
                TargetObservation::hidden()
            } else {
                TargetObservation::visible(Vec2::new(1.0, 1.0))
            };
            assert_eq!(first.step(observation), second.step(observation));
            if tick == 20 {
                assert_eq!(
                    first.apply_damage(player_damage(5.0)),
                    second.apply_damage(player_damage(5.0))
                );
            }
            assert_eq!(first.intent(), second.intent());
        }
    }
}
