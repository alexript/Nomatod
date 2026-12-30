use std::error::Error;
use std::fmt;

use syringa_p::physics::{Aabb, Vec2 as PhysicsVec2};
use syringa_p::platform::PlatformWorld;

use crate::content::{EnemySpawn, Level, LevelVisualLayer, SurfaceMaterial};
use crate::interactions::WorldInteractions;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelCompileError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for LevelCompileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for LevelCompileError {}

#[derive(Debug, Clone)]
pub struct CompiledLevel {
    pub platform: PlatformWorld,
    pub interactions: WorldInteractions,
    pub player_spawn: Aabb,
    pub encounter_plan: Vec<EnemySpawn>,
    pub visual_layers: Vec<LevelVisualLayer>,
}

impl CompiledLevel {
    pub fn compile(level: &Level) -> Result<Self, LevelCompileError> {
        let mut platform = PlatformWorld::new();
        for (index, polygon) in level.geometry.iter().enumerate() {
            let path = format!("geometry[{index}].points");
            let Some(first) = polygon.points.first() else {
                return Err(LevelCompileError {
                    path,
                    message: "expected at least three points".to_owned(),
                });
            };
            if polygon.points.len() < 3 {
                return Err(LevelCompileError {
                    path,
                    message: "expected at least three points".to_owned(),
                });
            }
            let mut min = PhysicsVec2::new(first.x, first.y);
            let mut max = min;
            for point in &polygon.points {
                if !point.x.is_finite() || !point.y.is_finite() {
                    return Err(LevelCompileError {
                        path,
                        message: "expected finite coordinates".to_owned(),
                    });
                }
                min.x = min.x.min(point.x);
                min.y = min.y.min(point.y);
                max.x = max.x.max(point.x);
                max.y = max.y.max(point.y);
            }
            let body = Aabb::new(min, max);
            match polygon.material {
                SurfaceMaterial::Solid => {
                    platform.collision_mut().add_solid(body);
                }
                SurfaceMaterial::OneWay => {
                    platform.add_one_way(body);
                }
                SurfaceMaterial::Hazard => {
                    platform.collision_mut().add_hazard(body);
                }
            }
        }
        let interactions = WorldInteractions::from_level(level, &mut platform);
        let player_spawn = Aabb::new(
            PhysicsVec2::new(level.player_spawn.x, level.player_spawn.y),
            PhysicsVec2::new(level.player_spawn.x + 0.85, level.player_spawn.y + 1.9),
        );
        Ok(Self {
            platform,
            interactions,
            player_spawn,
            encounter_plan: level.spawns.clone(),
            visual_layers: level.visual_layers.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::content::{Briefing, CollisionPolygon, Id, Rect, SpawnTrigger, TriggerZone, Vec2};

    use super::*;

    #[test]
    fn map_is_compiled_without_map_specific_code() {
        let level = Level {
            id: Id("level.compiled".to_owned()),
            order: 6,
            title: "level.compiled".to_owned(),
            briefing: Briefing {
                summary: "level.compiled".to_owned(),
                intel: Vec::new(),
            },
            music_id: Id("music.test".to_owned()),
            bounds: Rect {
                min: Vec2 { x: 0.0, y: 0.0 },
                max: Vec2 { x: 20.0, y: 10.0 },
            },
            player_spawn: Vec2 { x: 1.0, y: 1.0 },
            visual_layers: Vec::new(),
            geometry: vec![CollisionPolygon {
                points: vec![
                    Vec2 { x: 0.0, y: 0.0 },
                    Vec2 { x: 20.0, y: 0.0 },
                    Vec2 { x: 20.0, y: 1.0 },
                    Vec2 { x: 0.0, y: 1.0 },
                ],
                material: SurfaceMaterial::Solid,
            }],
            spawns: vec![EnemySpawn {
                enemy_id: Id("enemy.test".to_owned()),
                position: Vec2 { x: 5.0, y: 1.0 },
                count: 1,
                first_tick: 0,
                interval_ticks: 0,
                trigger: SpawnTrigger::LevelStart,
            }],
            extraction: TriggerZone {
                bounds: Rect {
                    min: Vec2 { x: 18.0, y: 1.0 },
                    max: Vec2 { x: 19.0, y: 3.0 },
                },
            },
            interactives: Vec::new(),
            rewards: Vec::new(),
        };
        let compiled = CompiledLevel::compile(&level).unwrap();
        assert_eq!(compiled.player_spawn.min, PhysicsVec2::new(1.0, 1.0));
        assert_eq!(compiled.encounter_plan.len(), 1);
        assert!(
            compiled
                .platform
                .support(compiled.player_spawn, true)
                .is_some()
        );
    }

    #[test]
    fn malformed_geometry_has_a_stable_diagnostic_path() {
        let mut level = Level {
            id: Id("level.bad".to_owned()),
            order: 1,
            title: "level.bad".to_owned(),
            briefing: Briefing {
                summary: "level.bad".to_owned(),
                intel: Vec::new(),
            },
            music_id: Id("music.test".to_owned()),
            bounds: Rect {
                min: Vec2 { x: 0.0, y: 0.0 },
                max: Vec2 { x: 10.0, y: 10.0 },
            },
            player_spawn: Vec2 { x: 1.0, y: 1.0 },
            visual_layers: Vec::new(),
            geometry: Vec::new(),
            spawns: Vec::new(),
            extraction: TriggerZone {
                bounds: Rect {
                    min: Vec2 { x: 8.0, y: 1.0 },
                    max: Vec2 { x: 9.0, y: 3.0 },
                },
            },
            interactives: Vec::new(),
            rewards: Vec::new(),
        };
        level.geometry.push(CollisionPolygon {
            points: vec![Vec2 { x: 0.0, y: 0.0 }],
            material: SurfaceMaterial::Solid,
        });
        assert_eq!(
            CompiledLevel::compile(&level).unwrap_err().path,
            "geometry[0].points"
        );
    }
}
