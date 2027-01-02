use std::collections::BTreeMap;
use std::process::ExitCode;

use nomatod::bombardier::TessaProfile;
use nomatod::campaign_flow::{CampaignState, FlowCommand};
use nomatod::campaign_screens::CampaignScreens;
use nomatod::campaign_screens_visual::draw_campaign_screens;
use nomatod::content::*;
use nomatod::controls::{Action, ControlSettings};
use nomatod::fighter::JaeProfile;
use nomatod::generalist::RinProfile;
use nomatod::inventory::BrigadeInventory;
use nomatod::localization::Localizer;
use nomatod::mage::MiraProfile;
use nomatod::marksman::ArdenProfile;
use nomatod::roboticist::IvoProfile;
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextStyle, VectorFont};
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{GamepadId, Input};

type OperatorProfile = (
    &'static str,
    u8,
    OperatorRole,
    DamageType,
    fn() -> MovementProfile,
    &'static str,
);

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct Signature {
    visited: Vec<CampaignState>,
    unlocked: usize,
    maximum_scroll: usize,
    rendered: u32,
    replayed: bool,
    operator: String,
}

fn operators() -> Vec<Operator> {
    let profiles: [OperatorProfile; 6] = [
        (
            "arden",
            22,
            OperatorRole::Marksman,
            DamageType::Kinetic,
            ArdenProfile::movement_profile,
            "artifact.arden_rifle",
        ),
        (
            "mira",
            20,
            OperatorRole::Mage,
            DamageType::Arcane,
            MiraProfile::movement_profile,
            "artifact.mira_staff",
        ),
        (
            "tessa",
            23,
            OperatorRole::Bombardier,
            DamageType::Explosive,
            TessaProfile::movement_profile,
            "artifact.tessa_mortar",
        ),
        (
            "jae",
            21,
            OperatorRole::Fighter,
            DamageType::Kinetic,
            JaeProfile::movement_profile,
            "artifact.jae_gauntlets",
        ),
        (
            "ivo",
            24,
            OperatorRole::Roboticist,
            DamageType::Electric,
            IvoProfile::movement_profile,
            "artifact.ivo_hive",
        ),
        (
            "rin",
            19,
            OperatorRole::General,
            DamageType::Energy,
            RinProfile::movement_profile,
            "artifact.rin_carbine",
        ),
    ];
    profiles
        .into_iter()
        .map(|(id, age, role, damage, movement, starting)| Operator {
            id: Id(format!("operator.{id}")),
            name: format!("operator.{id}.name"),
            description: format!("operator.{id}.description"),
            age,
            role,
            quotes: vec![format!("operator.{id}.quote.1")],
            movement: movement(),
            damage_specialization: damage,
            starting_artifacts: vec![Id(starting.to_owned())],
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect()
}

fn levels() -> Vec<Level> {
    (0..32)
        .map(|index| Level {
            id: Id(format!("level.map{index}")),
            order: index + 1,
            title: "level.vertical_slice.title".to_owned(),
            briefing: Briefing {
                summary: "level.vertical_slice.summary".to_owned(),
                intel: vec!["level.vertical_slice.intel".to_owned()],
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
                    Vec2 { x: 99.0, y: 99.0 },
                    Vec2 { x: 100.0, y: 99.0 },
                    Vec2 { x: 100.0, y: 100.0 },
                ],
                material: SurfaceMaterial::Solid,
            }],
            spawns: vec![EnemySpawn {
                enemy_id: Id("enemy.secret".to_owned()),
                position: Vec2 { x: 99.0, y: 99.0 },
                count: 99,
                first_tick: 99,
                interval_ticks: 99,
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
        })
        .collect()
}

fn elongated_localizer() -> Result<Localizer, String> {
    let mut localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    let mut entries = BTreeMap::from([
        (
            "ui.level_select.title".to_owned(),
            "Выбор операции с неполными разведданными".to_owned(),
        ),
        (
            "level.vertical_slice.title".to_owned(),
            "Комната калибровки ретранслятора с неполными данными разведки".to_owned(),
        ),
        (
            "level.vertical_slice.summary".to_owned(),
            "Проверьте перемещение, бой, совместимость артефактов и эвакуацию, сохраняя возможность выбрать безопасный маршрут при неполной развединформации.".to_owned(),
        ),
        (
            "level.vertical_slice.intel".to_owned(),
            "Обнаружен неизвестный противник; сведения о маршрутах, количестве противников и безопасных точках эвакуации остаются неполными.".to_owned(),
        ),
        (
            "ui.operator.equipment_hint".to_owned(),
            "Экипировка: K / кнопка North; назад: Backspace / кнопка East".to_owned(),
        ),
    ]);
    for id in ["arden", "mira", "tessa", "jae", "ivo", "rin"] {
        entries.insert(
            format!("operator.{id}.description"),
            "Специалист контролирует длинные коридоры, выбирает безопасную позицию и меняет маршрут после получения новой развединформации.".to_owned(),
        );
    }
    localizer
        .add_catalog(Localization {
            language: "ru".to_owned(),
            plural_rule: PluralRule::Slavic,
            entries,
        })
        .map_err(|error| error.to_string())?;
    localizer
        .set_language("ru")
        .map_err(|error| error.to_string())?;
    Ok(localizer)
}

fn verify_elongated_layout(font: &VectorFont<'_>, localizer: &Localizer) -> Result<(), String> {
    for (key, font_size, max_width, max_lines) in [
        ("level.vertical_slice.title", 0.3, 9.0, 2),
        ("operator.arden.description", 0.2, 4.0, 4),
        ("level.vertical_slice.summary", 0.26, 12.8, 2),
        ("level.vertical_slice.intel", 0.23, 11.5, 2),
    ] {
        let localized = localizer.text(key).map_err(|error| error.to_string())?;
        let layout = font.layout(
            localized,
            TextStyle {
                font_size,
                line_height: font_size * 1.35,
                max_width: Some(max_width),
                ..TextStyle::default()
            },
        );
        if layout.lines.len() < 2
            || layout.lines.len() > max_lines
            || layout.lines.iter().any(|line| line.width > max_width)
        {
            return Err(format!("elongated localization does not fit {key}"));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn tap(
    input: &mut Input,
    settings: &ControlSettings,
    source: Source,
    action: Action,
    screens: &mut CampaignScreens,
    inventory: &mut BrigadeInventory,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    scene: &mut Scene,
    visited: &mut Vec<CampaignState>,
    rendered: &mut u32,
) -> Result<(), String> {
    let binding = &settings.bindings[&action];
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], true),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], true),
    }
    screens
        .handle_input(settings, &input.snapshot(), inventory)
        .map_err(|error| error.to_string())?;
    visited.push(screens.flow().state());
    for viewport in [
        VectorPoint::new(1920.0, 1080.0),
        VectorPoint::new(900.0, 600.0),
    ] {
        scene.camera.viewport = viewport;
        draw_campaign_screens(scene, font, localizer, screens, inventory)?;
        if !scene
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty())
        {
            return Err(format!("invalid {:?} scene", screens.flow().state()));
        }
        *rendered += 1;
    }
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], false),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], false),
    }
    input.snapshot();
    Ok(())
}

fn complete(
    screens: &mut CampaignScreens,
    inventory: &mut BrigadeInventory,
    level: usize,
) -> Result<(), String> {
    screens
        .flow_mut()
        .select_level(level)
        .map_err(|error| error.to_string())?;
    for _ in 0..3 {
        screens
            .flow_mut()
            .command(FlowCommand::Confirm, inventory)
            .map_err(|error| error.to_string())?;
    }
    screens
        .flow_mut()
        .command(FlowCommand::Evacuated, inventory)
        .map_err(|error| error.to_string())?;
    screens
        .flow_mut()
        .command(FlowCommand::Confirm, inventory)
        .map_err(|error| error.to_string())?;
    screens.sync_progress();
    Ok(())
}

fn run_source(source: Source) -> Result<Signature, String> {
    let operators = operators();
    let levels = levels();
    let artifacts = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    let localization: Localization =
        serde_json::from_str(include_str!("../content/locales/en.json"))
            .map_err(|error| error.to_string())?;
    let content = ContentBundle {
        schema_version: 1,
        operators: operators.clone(),
        weapons: artifacts.weapons,
        artifacts: artifacts.artifacts,
        compatibility: artifacts.compatibility,
        enemies: Vec::new(),
        levels: levels.clone(),
        localizations: vec![localization],
        music: Vec::new(),
    };
    let mut inventory =
        BrigadeInventory::from_content(&content).map_err(|error| error.to_string())?;
    let mut screens =
        CampaignScreens::new(levels, operators, 6).map_err(|error| error.to_string())?;
    let localizer = elongated_localizer()?;
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    verify_elongated_layout(&font, &localizer)?;
    let mut scene = Scene::new(
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1920.0, 1080.0),
            world_height: 12.0,
        },
    );
    let settings = ControlSettings::default();
    let mut input = Input::new();
    let mut visited = vec![screens.flow().state()];
    let mut rendered = 0;
    let mut maximum_scroll = 0;
    let mut tap_action = |action,
                          input: &mut Input,
                          screens: &mut CampaignScreens,
                          inventory: &mut BrigadeInventory,
                          visited: &mut Vec<CampaignState>,
                          rendered: &mut u32| {
        tap(
            &mut *input,
            &settings,
            source,
            action,
            screens,
            inventory,
            &font,
            &localizer,
            &mut scene,
            visited,
            rendered,
        )
    };
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    let cards = screens
        .operator_cards(&inventory)
        .map_err(|error| error.to_string())?;
    if cards.len() != 6
        || cards.iter().map(|card| card.age).collect::<Vec<_>>() != [22, 20, 23, 21, 24, 19]
    {
        return Err("operator cards do not match profiles".to_owned());
    }
    for card in &cards {
        localizer
            .text(&card.description)
            .map_err(|error| error.to_string())?;
        if card.equipment.len() != 1 {
            return Err(format!("{} has incorrect starting equipment", card.id.0));
        }
        localizer
            .text(&format!("{}.name", card.equipment[0].0))
            .map_err(|error| error.to_string())?;
    }
    for _ in 0..5 {
        tap_action(
            Action::Right,
            &mut input,
            &mut screens,
            &mut inventory,
            &mut visited,
            &mut rendered,
        )?;
    }
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    let briefing = screens.briefing();
    if briefing.operator_id.0 != "operator.rin"
        || briefing.intel != ["level.vertical_slice.intel"]
        || briefing.unknown.len() != 2
        || format!("{briefing:?}").contains("secret")
    {
        return Err("briefing revealed incorrect data".to_owned());
    }
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    screens
        .flow_mut()
        .command(FlowCommand::Evacuated, &mut inventory)
        .map_err(|error| error.to_string())?;
    screens
        .flow_mut()
        .command(FlowCommand::Confirm, &mut inventory)
        .map_err(|error| error.to_string())?;
    screens.sync_progress();
    for level in 1..13 {
        complete(&mut screens, &mut inventory, level)?;
    }
    for _ in 0..12 {
        tap_action(
            Action::Down,
            &mut input,
            &mut screens,
            &mut inventory,
            &mut visited,
            &mut rendered,
        )?;
        maximum_scroll = maximum_scroll.max(screens.level_scroll());
    }
    if screens.level_focus() != 12 || maximum_scroll == 0 || screens.visible_level_items().len() > 6
    {
        return Err("32-level scrolling failed".to_owned());
    }
    for _ in 0..12 {
        tap_action(
            Action::Up,
            &mut input,
            &mut screens,
            &mut inventory,
            &mut visited,
            &mut rendered,
        )?;
    }
    if !screens
        .visible_level_items()
        .iter()
        .any(|item| item.focused && item.completed && item.id.0 == "level.map0")
    {
        return Err("completed level cannot be selected again".to_owned());
    }
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    let replayed = screens.flow().state() == CampaignState::OperatorSelect;
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    tap_action(
        Action::Confirm,
        &mut input,
        &mut screens,
        &mut inventory,
        &mut visited,
        &mut rendered,
    )?;
    Ok(Signature {
        visited,
        unlocked: screens.flow().unlocked_levels(),
        maximum_scroll,
        rendered,
        replayed: replayed && screens.flow().state() == CampaignState::Playing,
        operator: inventory.active_operator().0.clone(),
    })
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard),
        run_source(Source::Gamepad(GamepadId(23))),
    ) {
        (Ok(keyboard), Ok(gamepad)) if keyboard == gamepad && keyboard.replayed => {
            println!(
                "Campaign screens smoke passed: keyboard/gamepad LevelSelect→OperatorSelect→Briefing→Playing, six profiles/equipment, 32-level scroll, completed-level replay, {} vector scenes",
                keyboard.rendered
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("Campaign screens smoke failed: input outcomes differ or replay failed");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("Campaign screens smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
