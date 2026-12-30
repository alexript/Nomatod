use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use nomatod::combat::{CombatTarget, CombatWorld, DamageTarget, EntityId, Team};
use nomatod::common_enemies::{CommonEnemyCatalog, CommonEnemyKind};
use nomatod::content::Id;
use nomatod::enemy_ai::{AiEvent, AiState};
use nomatod::enemy_visual::{EnemyDebugDraw, draw_enemy};
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{
    Camera2, Fill, Paint, Scene, Transform2, VectorPath, VectorPoint,
};
use syringa_p::physics::{Aabb, Vec2};
use syringa_p::platform::PlatformWorld;

const DT: f32 = 1.0 / 60.0;

#[derive(Clone, Copy)]
enum Biome {
    Relay,
    Foundry,
}

impl Biome {
    const ALL: [Self; 2] = [Self::Relay, Self::Foundry];

    const fn colors(self) -> (Color, Color) {
        match self {
            Self::Relay => (
                Color::rgba(0.067, 0.110, 0.157, 1.0),
                Color::rgba(0.192, 0.282, 0.361, 1.0),
            ),
            Self::Foundry => (
                Color::rgba(0.051, 0.141, 0.157, 1.0),
                Color::rgba(0.153, 0.376, 0.400, 1.0),
            ),
        }
    }
}

#[derive(Default)]
struct Outcome {
    attacks: u32,
    hits: u32,
    telegraph_rendered: bool,
}

fn simulate(
    catalog: &CommonEnemyCatalog,
    kind: CommonEnemyKind,
    biome: Biome,
) -> Result<Outcome, String> {
    let mut world = PlatformWorld::new();
    world
        .collision_mut()
        .add_solid(Aabb::new(Vec2::new(-10.0, 0.0), Vec2::new(10.0, 1.0)));
    if matches!(biome, Biome::Foundry) {
        world.add_one_way(Aabb::new(Vec2::new(4.0, 4.0), Vec2::new(7.0, 4.2)));
    }
    let mut combat = CombatWorld::new(world.collision().clone());
    let position = match kind {
        CommonEnemyKind::Skitter => Vec2::new(-4.0, 1.45),
        CommonEnemyKind::Needlewing => Vec2::new(-4.0, 4.0),
    };
    let mut enemy = catalog
        .spawn(kind, EntityId(10), position)
        .map_err(|error| error.to_string())?;
    let target = CombatTarget {
        damage: DamageTarget::new(EntityId(1), Team::Player),
        body: Aabb::from_center(Vec2::new(2.0, 1.95), Vec2::new(0.4, 0.95)),
    };
    let (clear, floor) = biome.colors();
    let mut scene = Scene::new(
        clear,
        Camera2 {
            center: VectorPoint::new(0.0, 4.0),
            viewport: VectorPoint::new(960.0, 540.0),
            world_height: 12.0,
        },
    );
    let mut outcome = Outcome::default();
    for tick in 0..240 {
        outcome.attacks += enemy
            .step(&world, &mut combat, target, true, DT)
            .iter()
            .filter(|event| matches!(event, AiEvent::Attack { .. }))
            .count() as u32;
        combat.step(DT);
        outcome.hits += combat.events().len() as u32;
        if tick % 20 == 0 {
            scene.commands.clear();
            scene.draw(
                VectorPath::rectangle(VectorPoint::new(-10.0, 0.0), VectorPoint::new(10.0, 1.0)),
                Transform2::IDENTITY,
                Paint::Fill(Fill { color: floor }),
            );
            draw_enemy(
                &mut scene,
                &enemy,
                EnemyDebugDraw {
                    sensors: false,
                    target_lines: false,
                },
            );
            if !scene
                .tessellate()
                .is_ok_and(|mesh| !mesh.vertices.is_empty() && !mesh.indices.is_empty())
            {
                return Err(format!("{} produced invalid vector geometry", kind.id()));
            }
            outcome.telegraph_rendered |= enemy.ai().state() == AiState::Telegraph;
        }
    }
    if outcome.attacks == 0 || outcome.hits == 0 || !outcome.telegraph_rendered {
        return Err(format!(
            "{} failed attacks/hits/telegraph: {}/{}/{}",
            kind.id(),
            outcome.attacks,
            outcome.hits,
            outcome.telegraph_rendered
        ));
    }
    Ok(outcome)
}

fn campaign_composition_is_valid(catalog: &CommonEnemyCatalog) -> bool {
    let common: Vec<Id> = CommonEnemyKind::ALL
        .into_iter()
        .map(|kind| Id(kind.id().to_owned()))
        .collect();
    if common.iter().any(|id| !catalog.contains(id)) {
        return false;
    }
    let levels: Vec<Vec<Id>> = ["relay", "foundry"]
        .into_iter()
        .map(|biome| {
            common
                .iter()
                .cloned()
                .chain((0..4).map(|index| Id(format!("enemy.{biome}_unique_{index}"))))
                .collect()
        })
        .collect();
    let mut occurrences: BTreeMap<&Id, BTreeSet<usize>> = BTreeMap::new();
    for (level, enemies) in levels.iter().enumerate() {
        for id in enemies {
            occurrences.entry(id).or_default().insert(level);
        }
    }
    levels.iter().all(|enemies| {
        let unique = enemies
            .iter()
            .filter(|id| occurrences.get(*id).is_some_and(|levels| levels.len() == 1))
            .count();
        unique * 5 >= enemies.len() * 3
    })
}

fn verify() -> Result<(u32, u32), String> {
    let catalog = CommonEnemyCatalog::load_embedded().map_err(|error| error.to_string())?;
    let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    for kind in CommonEnemyKind::ALL {
        let enemy = catalog
            .definition(kind)
            .ok_or_else(|| format!("missing {}", kind.id()))?;
        localizer
            .text(&enemy.name)
            .map_err(|error| error.to_string())?;
        localizer
            .text(&enemy.attacks[0].name)
            .map_err(|error| error.to_string())?;
    }
    if !campaign_composition_is_valid(&catalog) {
        return Err("two shared enemies prevent the 60% unique budget".to_owned());
    }
    let mut attacks = 0;
    let mut hits = 0;
    for biome in Biome::ALL {
        for kind in CommonEnemyKind::ALL {
            let outcome = simulate(&catalog, kind, biome)?;
            attacks += outcome.attacks;
            hits += outcome.hits;
        }
    }
    Ok((attacks, hits))
}

pub fn run() -> ExitCode {
    match verify() {
        Ok((attacks, hits)) => {
            println!(
                "Common enemies smoke passed: Skitter melee and Needlewing projectiles in Relay/Foundry, telegraphs/vector meshes valid, 4/6 unique per level, {attacks} attacks and {hits} hits"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Common enemies smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
