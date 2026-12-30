use crate::content::FireMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponConfig {
    pub mode: FireMode,
    pub cooldown_ticks: u32,
    pub energy_per_shot: f32,
    pub maximum_energy: f32,
    pub energy_recovery_per_tick: f32,
    pub burst_count: u8,
    pub burst_interval_ticks: u32,
    pub charge_ticks: u32,
    pub charge_levels: u8,
}

impl Default for WeaponConfig {
    fn default() -> Self {
        Self {
            mode: FireMode::SemiAutomatic,
            cooldown_ticks: 6,
            energy_per_shot: 1.0,
            maximum_energy: 100.0,
            energy_recovery_per_tick: 0.1,
            burst_count: 3,
            burst_interval_ticks: 2,
            charge_ticks: 60,
            charge_levels: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeaponInput {
    pub trigger_down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotCommand {
    pub sequence: u64,
    pub damage_multiplier: f32,
    pub charge_level: u8,
    pub burst_index: u8,
}

#[derive(Debug, Clone)]
pub struct WeaponRuntime {
    pub config: WeaponConfig,
    energy: f32,
    cooldown: u32,
    trigger_was_down: bool,
    charge: u32,
    burst_remaining: u8,
    burst_cooldown: u32,
    sequence: u64,
}

impl WeaponRuntime {
    pub fn new(config: WeaponConfig) -> Self {
        Self {
            energy: config.maximum_energy,
            config,
            cooldown: 0,
            trigger_was_down: false,
            charge: 0,
            burst_remaining: 0,
            burst_cooldown: 0,
            sequence: 0,
        }
    }

    pub fn tick(&mut self, input: WeaponInput) -> Vec<ShotCommand> {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.burst_cooldown = self.burst_cooldown.saturating_sub(1);
        self.energy =
            (self.energy + self.config.energy_recovery_per_tick).min(self.config.maximum_energy);
        let pressed = input.trigger_down && !self.trigger_was_down;
        let released = !input.trigger_down && self.trigger_was_down;
        let mut shots = Vec::new();
        match self.config.mode {
            FireMode::SemiAutomatic => {
                if pressed && self.cooldown == 0 {
                    if let Some(shot) = self.try_shot(1, 0) {
                        self.cooldown = self.config.cooldown_ticks;
                        shots.push(shot);
                    }
                }
            }
            FireMode::Automatic => {
                if input.trigger_down && self.cooldown == 0 {
                    if let Some(shot) = self.try_shot(1, 0) {
                        self.cooldown = self.config.cooldown_ticks;
                        shots.push(shot);
                    }
                }
            }
            FireMode::Burst => {
                if pressed && self.burst_remaining == 0 && self.cooldown == 0 {
                    self.burst_remaining = self.config.burst_count.max(1);
                }
                if self.burst_remaining > 0 && self.burst_cooldown == 0 {
                    let burst_index = self.config.burst_count - self.burst_remaining + 1;
                    if let Some(shot) = self.try_shot(1, burst_index) {
                        self.burst_remaining -= 1;
                        self.burst_cooldown = self.config.burst_interval_ticks;
                        if self.burst_remaining == 0 {
                            self.cooldown = self.config.cooldown_ticks;
                        }
                        shots.push(shot);
                    } else {
                        self.burst_remaining = 0;
                    }
                }
            }
            FireMode::Charge => {
                if input.trigger_down {
                    self.charge = (self.charge + 1).min(self.config.charge_ticks);
                }
                if released {
                    if self.cooldown == 0 {
                        let level = self.charge_level();
                        if let Some(shot) = self.try_shot(level, 0) {
                            self.cooldown = self.config.cooldown_ticks;
                            shots.push(shot);
                        }
                    }
                    self.charge = 0;
                }
            }
        }
        self.trigger_was_down = input.trigger_down;
        shots
    }

    pub fn energy(&self) -> f32 {
        self.energy
    }

    pub fn energy_fraction(&self) -> f32 {
        if self.config.maximum_energy > 0.0 {
            (self.energy / self.config.maximum_energy).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn set_energy_fraction(&mut self, fraction: f32) {
        let fraction = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.energy = self.config.maximum_energy * fraction;
    }

    pub fn cooldown(&self) -> u32 {
        self.cooldown
    }

    pub fn charge_level(&self) -> u8 {
        let levels = self.config.charge_levels.max(1);
        if self.config.charge_ticks == 0 {
            return levels;
        }
        let scaled = self.charge.saturating_mul(u32::from(levels)) / self.config.charge_ticks;
        scaled.clamp(1, u32::from(levels)) as u8
    }

    fn try_shot(&mut self, charge_level: u8, burst_index: u8) -> Option<ShotCommand> {
        if !self.config.energy_per_shot.is_finite()
            || self.config.energy_per_shot < 0.0
            || self.energy < self.config.energy_per_shot
        {
            return None;
        }
        self.energy -= self.config.energy_per_shot;
        self.sequence += 1;
        Some(ShotCommand {
            sequence: self.sequence,
            damage_multiplier: f32::from(charge_level.max(1)),
            charge_level: charge_level.max(1),
            burst_index,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use syringa_p::time::{FixedClock, FixedClockConfig};

    use super::*;

    fn config(mode: FireMode) -> WeaponConfig {
        WeaponConfig {
            mode,
            energy_recovery_per_tick: 0.0,
            ..WeaponConfig::default()
        }
    }

    #[test]
    fn semi_automatic_requires_release_and_respects_cooldown() {
        let mut weapon = WeaponRuntime::new(WeaponConfig {
            cooldown_ticks: 1,
            ..config(FireMode::SemiAutomatic)
        });
        assert_eq!(weapon.tick(WeaponInput { trigger_down: true }).len(), 1);
        assert!(weapon.tick(WeaponInput { trigger_down: true }).is_empty());
        assert!(
            weapon
                .tick(WeaponInput {
                    trigger_down: false
                })
                .is_empty()
        );
        assert_eq!(weapon.tick(WeaponInput { trigger_down: true }).len(), 1);
    }

    #[test]
    fn automatic_fire_rate_is_counted_in_ticks() {
        let mut weapon = WeaponRuntime::new(WeaponConfig {
            cooldown_ticks: 2,
            ..config(FireMode::Automatic)
        });
        let mut shots = 0;
        for _ in 0..7 {
            shots += weapon.tick(WeaponInput { trigger_down: true }).len();
        }
        assert_eq!(shots, 4);
    }

    #[test]
    fn energy_is_spent_per_shot_and_recovers_per_tick() {
        let mut weapon = WeaponRuntime::new(WeaponConfig {
            energy_per_shot: 6.0,
            maximum_energy: 10.0,
            energy_recovery_per_tick: 1.0,
            cooldown_ticks: 0,
            ..config(FireMode::Automatic)
        });
        assert_eq!(weapon.tick(WeaponInput { trigger_down: true }).len(), 1);
        assert!(weapon.tick(WeaponInput { trigger_down: true }).is_empty());
        assert_eq!(weapon.tick(WeaponInput { trigger_down: true }).len(), 1);
        assert_eq!(weapon.energy(), 0.0);
    }

    #[test]
    fn burst_emits_each_shot_once_and_waits_for_a_new_press() {
        let mut weapon = WeaponRuntime::new(WeaponConfig {
            burst_count: 3,
            burst_interval_ticks: 1,
            cooldown_ticks: 2,
            ..config(FireMode::Burst)
        });
        let mut shots = Vec::new();
        for _ in 0..3 {
            shots.extend(weapon.tick(WeaponInput { trigger_down: true }));
        }
        assert_eq!(shots.len(), 3);
        assert_eq!(
            shots
                .iter()
                .map(|shot| shot.burst_index)
                .collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert!(weapon.tick(WeaponInput { trigger_down: true }).is_empty());
        weapon.tick(WeaponInput {
            trigger_down: false,
        });
        weapon.tick(WeaponInput {
            trigger_down: false,
        });
        assert_eq!(weapon.tick(WeaponInput { trigger_down: true }).len(), 1);
    }

    #[test]
    fn charge_release_selects_a_deterministic_level() {
        let mut weapon = WeaponRuntime::new(WeaponConfig {
            charge_ticks: 6,
            charge_levels: 3,
            cooldown_ticks: 0,
            ..config(FireMode::Charge)
        });
        for _ in 0..6 {
            assert!(weapon.tick(WeaponInput { trigger_down: true }).is_empty());
        }
        let shot = weapon.tick(WeaponInput {
            trigger_down: false,
        })[0];
        assert_eq!(shot.charge_level, 3);
        assert_eq!(shot.damage_multiplier, 3.0);
        weapon.tick(WeaponInput { trigger_down: true });
        let quick = weapon.tick(WeaponInput {
            trigger_down: false,
        })[0];
        assert_eq!(quick.charge_level, 1);
    }

    #[test]
    fn fixed_tick_shots_match_at_different_render_frame_rates() {
        let mut clock_60 = FixedClock::new(FixedClockConfig {
            fixed_step: Duration::from_millis(10),
            max_frame_time: Duration::from_millis(100),
            max_steps_per_frame: 20,
        })
        .unwrap();
        let mut clock_10 = clock_60.clone();
        let mut weapon_60 = WeaponRuntime::new(WeaponConfig {
            cooldown_ticks: 5,
            ..config(FireMode::Automatic)
        });
        let mut weapon_10 = weapon_60.clone();
        let mut shots_60 = 0;
        let mut shots_10 = 0;
        for _ in 0..60 {
            let timing = clock_60.advance(Duration::from_secs_f64(1.0 / 60.0));
            for _ in 0..timing.updates {
                shots_60 += weapon_60.tick(WeaponInput { trigger_down: true }).len();
            }
        }
        for _ in 0..10 {
            let timing = clock_10.advance(Duration::from_millis(100));
            for _ in 0..timing.updates {
                shots_10 += weapon_10.tick(WeaponInput { trigger_down: true }).len();
            }
        }
        assert_eq!(shots_60, 20);
        assert_eq!(shots_10, 20);
        assert_eq!(weapon_60.sequence, weapon_10.sequence);
    }
}
