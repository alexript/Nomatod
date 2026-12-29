use std::collections::BTreeSet;

use syringa_p::physics::{Aabb, Vec2};

use crate::content::Id;
use crate::movement::{MovementParameters, OperatorMovement};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub maximum: u32,
    pub current: u32,
    pub invulnerability_duration: u32,
    invulnerability_remaining: u32,
}

impl Health {
    pub fn new(maximum: u32, invulnerability_duration: u32) -> Self {
        Self {
            maximum,
            current: maximum,
            invulnerability_duration,
            invulnerability_remaining: 0,
        }
    }

    pub fn apply_damage(&mut self, amount: u32) -> DamageOutcome {
        if amount == 0 || self.current == 0 || self.invulnerability_remaining > 0 {
            return DamageOutcome::Ignored;
        }
        self.current = self.current.saturating_sub(amount);
        self.invulnerability_remaining = self.invulnerability_duration;
        if self.current == 0 {
            DamageOutcome::Died
        } else {
            DamageOutcome::Applied {
                remaining: self.current,
            }
        }
    }

    pub fn tick(&mut self) {
        self.invulnerability_remaining = self.invulnerability_remaining.saturating_sub(1);
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invulnerability_remaining > 0
    }

    pub fn reset(&mut self) {
        self.current = self.maximum;
        self.invulnerability_remaining = 0;
    }

    fn kill(&mut self) {
        self.current = 0;
        self.invulnerability_remaining = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageOutcome {
    Ignored,
    Applied { remaining: u32 },
    Died,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContactDamage {
    pub amount: u32,
    pub knockback: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathCause {
    Damage,
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerLife {
    Alive,
    Dead(DeathCause),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Checkpoint {
    pub id: Id,
    pub spawn: Aabb,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LevelRuntime {
    pub tick: u64,
    pub collected_artifacts: BTreeSet<Id>,
    pub defeated_enemies: BTreeSet<Id>,
}

impl LevelRuntime {
    fn reset_transient(&mut self) {
        self.tick = 0;
        self.defeated_enemies.clear();
    }

    fn reset_all(&mut self) {
        self.reset_transient();
        self.collected_artifacts.clear();
    }
}

#[derive(Debug, Clone)]
pub struct LevelSession {
    pub health: Health,
    pub movement: OperatorMovement,
    pub life: PlayerLife,
    pub runtime: LevelRuntime,
    pub checkpoint: Checkpoint,
    pub attempts: u32,
    initial_spawn: Aabb,
    parameters: MovementParameters,
    kill_plane_y: f32,
}

impl LevelSession {
    pub fn new(
        spawn: Aabb,
        parameters: MovementParameters,
        maximum_health: u32,
        invulnerability_ticks: u32,
        kill_plane_y: f32,
    ) -> Self {
        Self {
            health: Health::new(maximum_health, invulnerability_ticks),
            movement: OperatorMovement::new(spawn, parameters),
            life: PlayerLife::Alive,
            runtime: LevelRuntime::default(),
            checkpoint: Checkpoint {
                id: Id("checkpoint.start".to_owned()),
                spawn,
            },
            attempts: 1,
            initial_spawn: spawn,
            parameters,
            kill_plane_y,
        }
    }

    pub fn tick(&mut self) {
        if self.life == PlayerLife::Alive {
            self.health.tick();
            self.runtime.tick += 1;
        }
    }

    pub fn apply_contact_damage(&mut self, damage: ContactDamage, source_x: f32) -> DamageOutcome {
        if self.life != PlayerLife::Alive {
            return DamageOutcome::Ignored;
        }
        let outcome = self.health.apply_damage(damage.amount);
        if outcome == DamageOutcome::Ignored {
            return outcome;
        }
        let player_x =
            (self.movement.character.body.min.x + self.movement.character.body.max.x) * 0.5;
        let direction = if source_x >= player_x { -1.0 } else { 1.0 };
        self.movement.character.velocity =
            Vec2::new(damage.knockback.x.abs() * direction, damage.knockback.y);
        self.movement.character.grounded = false;
        self.movement.character.riding = None;
        if outcome == DamageOutcome::Died {
            self.life = PlayerLife::Dead(DeathCause::Damage);
        }
        outcome
    }

    pub fn check_fall(&mut self) -> bool {
        if self.life == PlayerLife::Alive && self.movement.character.body.max.y < self.kill_plane_y
        {
            self.health.kill();
            self.life = PlayerLife::Dead(DeathCause::Fall);
            true
        } else {
            false
        }
    }

    pub fn activate_checkpoint(&mut self, checkpoint: Checkpoint) -> bool {
        if self.life != PlayerLife::Alive {
            return false;
        }
        self.checkpoint = checkpoint;
        true
    }

    pub fn respawn(&mut self) -> bool {
        if self.life == PlayerLife::Alive {
            return false;
        }
        self.reset_player(self.checkpoint.spawn);
        self.runtime.reset_transient();
        true
    }

    pub fn restart_attempt(&mut self) {
        self.attempts += 1;
        self.checkpoint = Checkpoint {
            id: Id("checkpoint.start".to_owned()),
            spawn: self.initial_spawn,
        };
        self.reset_player(self.initial_spawn);
        self.runtime.reset_all();
    }

    fn reset_player(&mut self, spawn: Aabb) {
        self.health.reset();
        self.movement = OperatorMovement::new(spawn, self.parameters);
        self.life = PlayerLife::Alive;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::MovementInput;

    fn spawn(x: f32, y: f32) -> Aabb {
        Aabb::new(Vec2::new(x, y), Vec2::new(x + 1.0, y + 2.0))
    }

    fn session() -> LevelSession {
        LevelSession::new(
            spawn(0.0, 1.0),
            MovementParameters::default(),
            100,
            3,
            -10.0,
        )
    }

    #[test]
    fn invulnerability_prevents_repeated_damage_until_ticks_expire() {
        let mut health = Health::new(100, 3);
        assert_eq!(
            health.apply_damage(20),
            DamageOutcome::Applied { remaining: 80 }
        );
        assert_eq!(health.apply_damage(20), DamageOutcome::Ignored);
        health.tick();
        health.tick();
        assert_eq!(health.apply_damage(20), DamageOutcome::Ignored);
        health.tick();
        assert_eq!(
            health.apply_damage(10),
            DamageOutcome::Applied { remaining: 70 }
        );
    }

    #[test]
    fn contact_damage_and_knockback_are_consistent_for_operator_parameters() {
        for run_speed in [6.0, 8.0, 11.0] {
            let parameters = MovementParameters {
                run_speed,
                ..MovementParameters::default()
            };
            let mut session = LevelSession::new(spawn(0.0, 1.0), parameters, 100, 60, -10.0);
            let outcome = session.apply_contact_damage(
                ContactDamage {
                    amount: 25,
                    knockback: Vec2::new(6.0, 8.0),
                },
                2.0,
            );
            assert_eq!(outcome, DamageOutcome::Applied { remaining: 75 });
            assert_eq!(session.movement.character.velocity, Vec2::new(-6.0, 8.0));
            assert!(!session.movement.character.grounded);
        }
    }

    #[test]
    fn lethal_damage_respawns_at_checkpoint_and_resets_transient_state() {
        let mut session = session();
        session.runtime.tick = 50;
        session
            .runtime
            .collected_artifacts
            .insert(Id("artifact.keep".to_owned()));
        session
            .runtime
            .defeated_enemies
            .insert(Id("enemy.reset".to_owned()));
        session.activate_checkpoint(Checkpoint {
            id: Id("checkpoint.mid".to_owned()),
            spawn: spawn(20.0, 3.0),
        });
        assert_eq!(
            session.apply_contact_damage(
                ContactDamage {
                    amount: 100,
                    knockback: Vec2::new(4.0, 6.0),
                },
                2.0
            ),
            DamageOutcome::Died
        );
        assert_eq!(session.life, PlayerLife::Dead(DeathCause::Damage));
        assert!(session.respawn());
        assert_eq!(session.health.current, 100);
        assert_eq!(session.movement.character.body, spawn(20.0, 3.0));
        assert_eq!(session.runtime.tick, 0);
        assert!(session.runtime.defeated_enemies.is_empty());
        assert!(
            session
                .runtime
                .collected_artifacts
                .contains(&Id("artifact.keep".to_owned()))
        );
    }

    #[test]
    fn falling_kills_and_respawn_does_not_restart_the_application() {
        let mut session = session();
        session.movement.character.body = spawn(0.0, -20.0);
        assert!(session.check_fall());
        assert_eq!(session.life, PlayerLife::Dead(DeathCause::Fall));
        assert_eq!(
            session.apply_contact_damage(
                ContactDamage {
                    amount: 10,
                    knockback: Vec2::ZERO,
                },
                0.0
            ),
            DamageOutcome::Ignored
        );
        assert!(session.respawn());
        assert_eq!(session.life, PlayerLife::Alive);
        assert_eq!(session.movement.character.body, spawn(0.0, 1.0));
        assert_eq!(session.attempts, 1);
    }

    #[test]
    fn full_retry_clears_level_state_and_restores_initial_checkpoint() {
        let mut session = session();
        session
            .runtime
            .collected_artifacts
            .insert(Id("artifact.reset".to_owned()));
        session
            .runtime
            .defeated_enemies
            .insert(Id("enemy.reset".to_owned()));
        session.runtime.tick = 100;
        session.activate_checkpoint(Checkpoint {
            id: Id("checkpoint.mid".to_owned()),
            spawn: spawn(10.0, 2.0),
        });
        session.restart_attempt();
        assert_eq!(session.attempts, 2);
        assert_eq!(session.checkpoint.id, Id("checkpoint.start".to_owned()));
        assert_eq!(session.movement.character.body, spawn(0.0, 1.0));
        assert_eq!(session.runtime, LevelRuntime::default());
        let step = session.movement.step(
            &syringa_p::platform::PlatformWorld::new(),
            MovementInput::default(),
            1.0 / 60.0,
        );
        assert!(!step.grounded);
    }
}
