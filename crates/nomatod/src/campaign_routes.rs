use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use crate::campaign_balance::balance_operators;
use crate::campaign_enemies::{load_enemy_definitions, validate_campaign_enemies};
use crate::content::{Id, InteractiveKind, Level, Operator, Rect};
use crate::health::PlayerLife;
use crate::level_runtime::CompiledLevel;
use crate::level1_runtime::validate_level1_content;
use crate::level2_runtime::{Level2Route, run_level2_route, validate_level2_content};
use crate::level3_runtime::{Level3Route, run_level3_route, validate_level3_content};
use crate::level4_runtime::{Level4Route, run_level4_route, validate_level4_content};
use crate::level5_runtime::{run_level5_route, validate_level5_content};
use crate::movement::MovementInput;
use crate::vertical_slice::{VerticalSliceInput, VerticalSliceRoom};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CampaignRouteError(pub String);

impl fmt::Display for CampaignRouteError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for CampaignRouteError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelRouteReport {
    pub level_id: Id,
    pub operator_id: Id,
    pub ticks: u32,
    pub boss_engaged: bool,
}

pub fn validate_campaign_routes(
    levels: &[Level],
) -> Result<Vec<LevelRouteReport>, CampaignRouteError> {
    validate_level_structures(levels)?;
    let mut reports = Vec::new();
    for level in levels {
        for operator in balance_operators() {
            reports.push(run_campaign_route(level, &operator)?);
        }
    }
    Ok(reports)
}

pub fn validate_level_structures(levels: &[Level]) -> Result<(), CampaignRouteError> {
    if levels.len() != 5
        || levels
            .iter()
            .enumerate()
            .any(|(index, level)| level.order as usize != index + 1)
    {
        return Err(CampaignRouteError(
            "route validation expects ordered levels 1 through 5".to_owned(),
        ));
    }
    validate_level1_content(&levels[0]).map_err(|error| CampaignRouteError(error.to_string()))?;
    validate_level2_content(&levels[1]).map_err(|error| CampaignRouteError(error.to_string()))?;
    validate_level3_content(&levels[2]).map_err(|error| CampaignRouteError(error.to_string()))?;
    validate_level4_content(&levels[3]).map_err(|error| CampaignRouteError(error.to_string()))?;
    validate_level5_content(&levels[4]).map_err(|error| CampaignRouteError(error.to_string()))?;
    validate_campaign_enemies(levels).map_err(|error| CampaignRouteError(error.to_string()))?;
    let enemy_ids: BTreeSet<_> = load_enemy_definitions()
        .map_err(|error| CampaignRouteError(error.to_string()))?
        .into_iter()
        .map(|enemy| enemy.id)
        .collect();
    for (index, level) in levels.iter().enumerate() {
        validate_rect(level.bounds, &format!("levels[{index}].bounds"))?;
        if !point_in_rect(level.player_spawn, level.bounds) {
            return Err(CampaignRouteError(format!(
                "levels[{index}].player_spawn is outside level bounds"
            )));
        }
        if !rect_in_rect(level.extraction.bounds, level.bounds) {
            return Err(CampaignRouteError(format!(
                "levels[{index}].extraction is outside level bounds"
            )));
        }
        let compiled = CompiledLevel::compile(level)
            .map_err(|error| CampaignRouteError(format!("levels[{index}]: {error}")))?;
        if compiled
            .platform
            .support(compiled.player_spawn, true)
            .is_none()
        {
            return Err(CampaignRouteError(format!(
                "levels[{index}].player_spawn has no supporting geometry"
            )));
        }
        if !level
            .interactives
            .iter()
            .any(|interactive| matches!(interactive.kind, InteractiveKind::Checkpoint { .. }))
        {
            return Err(CampaignRouteError(format!(
                "levels[{index}] has no checkpoint"
            )));
        }
        if level.rewards.is_empty()
            || level.rewards.iter().any(|reward| {
                !level.interactives.iter().any(|interactive| {
                    matches!(
                        &interactive.kind,
                        InteractiveKind::Pickup { artifact_id } if artifact_id == reward
                    )
                })
            })
        {
            return Err(CampaignRouteError(format!(
                "levels[{index}] has a reward without a matching pickup"
            )));
        }
        for interactive in &level.interactives {
            if !rect_in_rect(interactive.zone.bounds, level.bounds) {
                return Err(CampaignRouteError(format!(
                    "levels[{index}].interactives[{}] is outside level bounds",
                    interactive.id.0
                )));
            }
            if let InteractiveKind::BossZone { boss_id } = &interactive.kind {
                if !enemy_ids.contains(boss_id) {
                    return Err(CampaignRouteError(format!(
                        "levels[{index}].interactives[{}]: unknown boss {}",
                        interactive.id.0, boss_id.0
                    )));
                }
            }
        }
        for spawn in &level.spawns {
            if !enemy_ids.contains(&spawn.enemy_id) {
                return Err(CampaignRouteError(format!(
                    "levels[{index}].spawns: unknown enemy {}",
                    spawn.enemy_id.0
                )));
            }
            if !point_in_rect(spawn.position, level.bounds) || spawn.count == 0 {
                return Err(CampaignRouteError(format!(
                    "levels[{index}].spawns: invalid position or count for {}",
                    spawn.enemy_id.0
                )));
            }
        }
    }
    Ok(())
}

pub fn run_campaign_route(
    level: &Level,
    operator: &Operator,
) -> Result<LevelRouteReport, CampaignRouteError> {
    let (ticks, boss_engaged) = match level.order {
        1 => (run_first_level(operator)?, false),
        2 => {
            let result = run_level2_route(level, &operator.movement, Level2Route::Direct)
                .map_err(|error| CampaignRouteError(error.to_string()))?;
            (result.ticks, result.boss_engaged)
        }
        3 => (
            run_level3_route(level, &operator.movement, Level3Route::Lower)
                .map_err(|error| CampaignRouteError(error.to_string()))?
                .ticks,
            false,
        ),
        4 => {
            let result = run_level4_route(level, &operator.movement, Level4Route::BossBypass)
                .map_err(|error| CampaignRouteError(error.to_string()))?;
            (result.ticks, result.boss_engaged)
        }
        5 => (
            run_level5_route(level, &operator.movement)
                .map_err(|error| CampaignRouteError(error.to_string()))?
                .ticks,
            false,
        ),
        order => {
            return Err(CampaignRouteError(format!(
                "no reproducible route for level {order}"
            )));
        }
    };
    Ok(LevelRouteReport {
        level_id: level.id.clone(),
        operator_id: operator.id.clone(),
        ticks,
        boss_engaged,
    })
}

fn run_first_level(operator: &Operator) -> Result<u32, CampaignRouteError> {
    let mut room = VerticalSliceRoom::load_level1_with_operator(operator.clone())
        .map_err(|error| CampaignRouteError(error.to_string()))?;
    for tick in 0..2_000 {
        room.step(VerticalSliceInput {
            movement: MovementInput {
                move_x: 1.0,
                jump_pressed: tick % 50 == 0,
                jump_held: tick % 50 < 18,
                drop_pressed: false,
            },
            fire: tick % 12 == 0,
            interact_pressed: false,
            retry_pressed: false,
            ..VerticalSliceInput::default()
        })
        .map_err(|error| CampaignRouteError(error.to_string()))?;
        if room.evacuated() {
            return Ok(tick + 1);
        }
        if room.session().life != PlayerLife::Alive {
            return Err(CampaignRouteError(format!(
                "{} died on level 1 at tick {tick}",
                operator.id.0
            )));
        }
    }
    Err(CampaignRouteError(format!(
        "{} did not reach level 1 extraction",
        operator.id.0
    )))
}

fn validate_rect(rect: Rect, path: &str) -> Result<(), CampaignRouteError> {
    if !rect.min.x.is_finite()
        || !rect.min.y.is_finite()
        || !rect.max.x.is_finite()
        || !rect.max.y.is_finite()
        || rect.min.x >= rect.max.x
        || rect.min.y >= rect.max.y
    {
        return Err(CampaignRouteError(format!(
            "{path} must be finite and have positive dimensions"
        )));
    }
    Ok(())
}

fn point_in_rect(point: crate::content::Vec2, rect: Rect) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= rect.min.x
        && point.x <= rect.max.x
        && point.y >= rect.min.y
        && point.y <= rect.max.y
}

fn rect_in_rect(inner: Rect, outer: Rect) -> bool {
    point_in_rect(inner.min, outer) && point_in_rect(inner.max, outer)
}

#[cfg(test)]
mod tests {
    use crate::campaign_balance::load_campaign_levels;

    use super::*;

    #[test]
    fn every_operator_has_a_reproducible_route_on_every_level() {
        let reports = validate_campaign_routes(&load_campaign_levels()).unwrap();
        assert_eq!(reports.len(), 30);
        assert!(reports.iter().all(|report| report.ticks > 0));
        assert!(reports.iter().filter(|report| report.boss_engaged).count() == 6);
    }

    #[test]
    fn missing_checkpoint_unknown_enemy_and_blocked_geometry_are_diagnostic() {
        let mut missing = load_campaign_levels();
        missing[0]
            .interactives
            .retain(|interactive| !matches!(interactive.kind, InteractiveKind::Checkpoint { .. }));
        let error = validate_level_structures(&missing).unwrap_err();
        assert!(error.0.contains("checkpoint"), "{error}");

        let mut unknown = load_campaign_levels();
        unknown[0].spawns[0].enemy_id = Id("enemy.missing".to_owned());
        assert!(validate_level_structures(&unknown).is_err());

        let mut blocked = load_campaign_levels();
        blocked[3].geometry[2].points[2].y = 5.0;
        blocked[3].geometry[2].points[3].y = 5.0;
        let error = run_campaign_route(&blocked[3], &balance_operators()[2]).unwrap_err();
        assert!(error.0.contains("did not reach extraction"), "{error}");
    }
}
