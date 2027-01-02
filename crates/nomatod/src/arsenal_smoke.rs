use std::collections::BTreeMap;
use std::process::ExitCode;

use nomatod::arsenal::{ArsenalEvent, ArsenalFocus, ArsenalModel, ArsenalScreen};
use nomatod::arsenal_visual::draw_arsenal;
use nomatod::artifacts::{ArtifactSlot, CompatibilityFeedback};
use nomatod::content::{
    ArtifactCatalog, ArtifactEffect, Compatibility, ContentBundle, DamageType, GaitStyle, Id,
    Localization, MovementProfile, OPERATOR_IDS, Operator, OperatorRole, PluralRule,
    VectorAppearance,
};
use nomatod::controls::{Action, ControlSettings};
use nomatod::inventory::{BrigadeInventory, InventoryError, InventoryPhase};
use nomatod::localization::Localizer;
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextStyle, VectorFont};
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{GamepadId, Input};

const ALTERNATIVES: [&str; 6] = [
    "artifact.needle_carbine",
    "artifact.arc_prism",
    "artifact.cluster_launcher",
    "artifact.chain_blade",
    "artifact.arc_welder",
    "artifact.multi_tool",
];

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct Signature {
    brigade_loadouts: Vec<String>,
    low_efficiency_stats: [f32; 8],
    explanations: Vec<String>,
    lock_message: String,
    in_level_weapon: String,
    inactive_lock: bool,
    rendered: u32,
}

struct Harness {
    source: Source,
    settings: ControlSettings,
    input: Input,
    inventory: BrigadeInventory,
    screen: ArsenalScreen,
    font: VectorFont<'static>,
    localizer: Localizer,
    scene: Scene,
    rendered: u32,
}

fn elongated_localizer(artifact_ids: &[Id]) -> Result<Localizer, String> {
    let mut localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    let mut entries = BTreeMap::from([
        (
            "ui.arsenal.phase.between_levels".to_owned(),
            "Между операциями: настройте экипировку всех доступных операторов бригады".to_owned(),
        ),
        (
            "ui.arsenal.available".to_owned(),
            "Доступен для экипировки".to_owned(),
        ),
        (
            "ui.arsenal.active".to_owned(),
            "Активный оператор".to_owned(),
        ),
        (
            "ui.arsenal.controls".to_owned(),
            "Влево / вправо: раздел; вверх / вниз: выбор; подтверждение: экипировать".to_owned(),
        ),
    ]);
    let id = artifact_ids
        .iter()
        .find(|id| id.0 == "artifact.arden_rifle")
        .ok_or_else(|| "long-text artifact fixture is missing".to_owned())?;
    entries.insert(
        format!("{}.name", id.0),
        "Калиброванный инструмент дальнего боя с усиленным модулем точности".to_owned(),
    );
    entries.insert(
        format!("{}.description", id.0),
        "Открывает дополнительную тактическую возможность, изменяя совместимость оружия и итоговые параметры оператора без блокировки альтернативных маршрутов.".to_owned(),
    );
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

fn verify_elongated_layout(
    font: &VectorFont<'_>,
    localizer: &Localizer,
    artifact_id: &Id,
) -> Result<(), String> {
    for (key, font_size, max_width, maximum_lines) in [
        (format!("{}.name", artifact_id.0), 0.2, 4.0, 2),
        (format!("{}.name", artifact_id.0), 0.27, 8.9, 2),
        (format!("{}.description", artifact_id.0), 0.21, 8.9, 3),
        ("ui.arsenal.controls".to_owned(), 0.2, 8.9, 2),
    ] {
        let localized = localizer.text(&key).map_err(|error| error.to_string())?;
        let layout = font.layout(
            localized,
            TextStyle {
                font_size,
                line_height: font_size * 1.35,
                max_width: Some(max_width),
                ..TextStyle::default()
            },
        );
        let minimum_lines = if key == "ui.arsenal.controls" { 1 } else { 2 };
        if layout.lines.len() < minimum_lines
            || layout.lines.len() > maximum_lines
            || layout.lines.iter().any(|line| line.width > max_width)
        {
            return Err(format!("elongated localization does not fit {key}"));
        }
    }
    Ok(())
}

impl Harness {
    fn new(source: Source) -> Result<Self, String> {
        let content = content()?;
        let artifact_ids: Vec<Id> = content
            .artifacts
            .iter()
            .map(|artifact| artifact.id.clone())
            .collect();
        let mut inventory =
            BrigadeInventory::from_content(&content).map_err(|error| error.to_string())?;
        for id in &artifact_ids {
            inventory
                .unlock_artifact(id)
                .map_err(|error| error.to_string())?;
        }
        let screen = ArsenalScreen::new(&inventory).map_err(|error| error.to_string())?;
        let mut input = Input::new();
        if let Source::Gamepad(id) = source {
            input.connect_gamepad(id);
        }
        let localizer = elongated_localizer(&artifact_ids)?;
        let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
        let artifact_id = artifact_ids
            .iter()
            .find(|id| id.0 == "artifact.arden_rifle")
            .ok_or_else(|| "long-text artifact fixture is missing".to_owned())?;
        verify_elongated_layout(&font, &localizer, artifact_id)?;
        Ok(Self {
            source,
            settings: ControlSettings::default(),
            input,
            inventory,
            screen,
            font,
            localizer,
            scene: Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1920.0, 1080.0),
                    world_height: 12.0,
                },
            ),
            rendered: 0,
        })
    }

    fn model(&self) -> Result<ArsenalModel, String> {
        self.screen
            .model(&self.inventory)
            .map_err(|error| error.to_string())
    }

    fn render(&mut self) -> Result<(), String> {
        for viewport in [
            VectorPoint::new(1920.0, 1080.0),
            VectorPoint::new(900.0, 600.0),
        ] {
            self.scene.camera.viewport = viewport;
            draw_arsenal(
                &mut self.scene,
                &self.font,
                &self.localizer,
                &self.screen,
                &self.inventory,
            )?;
            let mesh = self
                .scene
                .tessellate()
                .map_err(|error| format!("arsenal tessellation: {error}"))?;
            if mesh.indices.is_empty()
                || mesh
                    .vertices
                    .iter()
                    .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
            {
                return Err("arsenal produced invalid vector geometry".to_owned());
            }
            self.rendered += 1;
        }
        Ok(())
    }

    fn tap(&mut self, action: Action) -> Result<Option<ArsenalEvent>, String> {
        let binding = &self.settings.bindings[&action];
        let keyboard = binding.keyboard[0];
        let gamepad = binding.gamepad[0];
        match self.source {
            Source::Keyboard => self.input.set_key(keyboard, true),
            Source::Gamepad(id) => self.input.set_gamepad_button(id, gamepad, true),
        }
        let event = self
            .screen
            .handle_input(&self.settings, &self.input.snapshot(), &mut self.inventory)
            .map_err(|error| error.to_string())?;
        match self.source {
            Source::Keyboard => self.input.set_key(keyboard, false),
            Source::Gamepad(id) => self.input.set_gamepad_button(id, gamepad, false),
        }
        self.input.snapshot();
        Ok(event)
    }

    fn ensure_focus(&mut self, focus: ArsenalFocus) -> Result<(), String> {
        if self.model()?.focus != focus {
            self.tap(Action::Right)?;
        }
        if self.model()?.focus != focus {
            return Err("focus did not switch to the requested arsenal section".to_owned());
        }
        Ok(())
    }

    fn focus_operator(&mut self, id: &str) -> Result<(), String> {
        self.ensure_focus(ArsenalFocus::Operators)?;
        for _ in 0..OPERATOR_IDS.len() {
            if self.model()?.inspected_operator.0 == id {
                return Ok(());
            }
            self.tap(Action::Down)?;
        }
        Err(format!("operator {id} cannot be focused"))
    }

    fn focus_artifact(&mut self, id: &str) -> Result<(), String> {
        self.ensure_focus(ArsenalFocus::Artifacts)?;
        for _ in 0..self.inventory.arsenal().len() {
            if self
                .model()?
                .items
                .iter()
                .any(|item| item.focused && item.id.0 == id)
            {
                return Ok(());
            }
            self.tap(Action::Down)?;
        }
        Err(format!("artifact {id} cannot be focused"))
    }

    fn confirm_equipped(&mut self, id: &str) -> Result<(), String> {
        if self.tap(Action::Confirm)? != Some(ArsenalEvent::Equipped(Id(id.to_owned()))) {
            return Err(format!(
                "artifact {id} was not equipped through screen input"
            ));
        }
        self.render()?;
        Ok(())
    }
}

fn content() -> Result<ContentBundle, String> {
    let mut catalog = ArtifactCatalog::load_embedded().map_err(|error| error.to_string())?;
    catalog.compatibility.push(Compatibility {
        operator_id: Id("operator.arden".to_owned()),
        artifact_id: Id("artifact.arc_prism".to_owned()),
        efficiency: 0.0,
    });
    catalog.compatibility.push(Compatibility {
        operator_id: Id("operator.arden".to_owned()),
        artifact_id: Id("artifact.echo_coil".to_owned()),
        efficiency: 0.5,
    });
    let inert = catalog
        .artifacts
        .iter_mut()
        .find(|artifact| artifact.id.0 == "artifact.adaptive_core")
        .ok_or_else(|| "adaptive core is missing".to_owned())?;
    inert.effect = ArtifactEffect::Upgrade {
        modifiers: Vec::new(),
    };
    let roles = [
        OperatorRole::Marksman,
        OperatorRole::Mage,
        OperatorRole::Bombardier,
        OperatorRole::Fighter,
        OperatorRole::Roboticist,
        OperatorRole::General,
    ];
    let damage = [
        DamageType::Kinetic,
        DamageType::Arcane,
        DamageType::Explosive,
        DamageType::Kinetic,
        DamageType::Electric,
        DamageType::Energy,
    ];
    let starting = [
        "artifact.arden_rifle",
        "artifact.mira_staff",
        "artifact.tessa_mortar",
        "artifact.jae_gauntlets",
        "artifact.ivo_hive",
        "artifact.rin_carbine",
    ];
    let operators = OPERATOR_IDS
        .into_iter()
        .enumerate()
        .map(|(index, id)| Operator {
            id: Id(id.to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            age: 22,
            role: roles[index],
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 12.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: damage[index],
            starting_artifacts: vec![Id(starting[index].to_owned())],
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect();
    Ok(ContentBundle {
        schema_version: 1,
        operators,
        weapons: catalog.weapons,
        artifacts: catalog.artifacts,
        compatibility: catalog.compatibility,
        enemies: Vec::new(),
        levels: Vec::new(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
}

fn run_source(source: Source) -> Result<Signature, String> {
    let mut harness = Harness::new(source)?;
    harness.render()?;
    let initial = harness.model()?;
    if initial.phase != InventoryPhase::BetweenLevels
        || initial.operators.len() != 6
        || initial.operators.iter().any(|operator| !operator.enabled)
    {
        return Err("between-level brigade permissions are incorrect".to_owned());
    }

    let mut brigade_loadouts = Vec::new();
    for (operator, alternative) in OPERATOR_IDS.into_iter().zip(ALTERNATIVES) {
        harness.focus_operator(operator)?;
        if harness.tap(Action::Confirm)?
            != Some(ArsenalEvent::OperatorSelected(Id(operator.to_owned())))
        {
            return Err(format!("{operator} was not selected through screen input"));
        }
        harness.focus_artifact(alternative)?;
        harness.confirm_equipped(alternative)?;
        let equipped = harness
            .inventory
            .loadout(&Id(operator.to_owned()))
            .map_err(|error| error.to_string())?
            .slots[&ArtifactSlot::Weapon]
            .0
            .clone();
        if equipped != alternative {
            return Err(format!("{operator} has an incorrect loadout"));
        }
        brigade_loadouts.push(format!("{operator}={equipped}"));
    }

    harness.focus_operator("operator.arden")?;
    harness.tap(Action::Confirm)?;
    harness.focus_artifact("artifact.echo_coil")?;
    let low = harness.model()?;
    let echo = low
        .items
        .iter()
        .find(|item| item.id.0 == "artifact.echo_coil")
        .ok_or_else(|| "echo coil is missing".to_owned())?;
    if echo.feedback != CompatibilityFeedback::LowEfficiency || echo.disabled_reason.is_some() {
        return Err("low-efficiency artifact was not explained and allowed".to_owned());
    }
    harness.confirm_equipped("artifact.echo_coil")?;
    let stats = harness.model()?.stats;
    let low_efficiency_stats = [
        stats.maximum_health,
        stats.maximum_energy,
        stats.run_speed,
        stats.jump_speed,
        stats.damage_multiplier,
        stats.fire_rate_multiplier,
        stats.energy_recovery,
        stats.damage_resistance,
    ];
    let explained = harness.model()?;
    let incompatible = explained
        .items
        .iter()
        .find(|item| item.id.0 == "artifact.arc_prism")
        .ok_or_else(|| "incompatible artifact is missing".to_owned())?;
    let inert = explained
        .items
        .iter()
        .find(|item| item.id.0 == "artifact.adaptive_core")
        .ok_or_else(|| "inert artifact is missing".to_owned())?;
    if incompatible.feedback != CompatibilityFeedback::Incompatible
        || incompatible.disabled_reason != Some("artifact.feedback.incompatible")
        || inert.feedback != CompatibilityFeedback::NoEffect
        || inert.disabled_reason != Some("artifact.feedback.no_effect")
    {
        return Err("incompatible or ineffective artifact lacks an explanation".to_owned());
    }
    let explanations = vec![
        incompatible.disabled_reason.unwrap().to_owned(),
        inert.disabled_reason.unwrap().to_owned(),
        echo.feedback.localization_key().to_owned(),
    ];
    for key in &explanations {
        harness
            .localizer
            .text(key)
            .map_err(|error| error.to_string())?;
    }
    harness.render()?;

    harness.inventory.start_level();
    harness
        .screen
        .refresh(&harness.inventory)
        .map_err(|error| error.to_string())?;
    harness.render()?;
    let locked = harness.model()?;
    if locked.phase != InventoryPhase::InLevel
        || locked.inspected_operator != locked.active_operator
        || locked.operators.iter().any(|operator| operator.enabled)
    {
        return Err("in-level arsenal does not isolate the active operator".to_owned());
    }
    harness.ensure_focus(ArsenalFocus::Operators)?;
    harness.tap(Action::Down)?;
    let rejection = harness.tap(Action::Confirm)?;
    harness.render()?;
    let lock_message = harness
        .model()?
        .message
        .ok_or_else(|| "operator lock has no visible explanation".to_owned())?;
    if rejection != Some(ArsenalEvent::Rejected("inventory.operator.locked"))
        || lock_message != "inventory.operator.locked"
        || harness.inventory.active_operator().0 != "operator.arden"
        || harness
            .inventory
            .select_operator(&Id("operator.mira".to_owned()))
            != Err(InventoryError::OperatorLockedDuringLevel)
    {
        return Err("screen input bypassed the in-level operator lock".to_owned());
    }
    let inactive_lock = harness.inventory.equip(
        &Id("operator.mira".to_owned()),
        &Id("artifact.arc_prism".to_owned()),
    ) == Err(InventoryError::EquipmentLockedForOperator(Id(
        "operator.mira".to_owned(),
    )));
    if !inactive_lock {
        return Err("inactive operator equipment was allowed during a level".to_owned());
    }
    harness.focus_artifact("artifact.needle_carbine")?;
    harness.confirm_equipped("artifact.needle_carbine")?;
    let in_level_weapon = harness
        .inventory
        .active_weapon_artifact()
        .ok_or_else(|| "active weapon is missing".to_owned())?
        .0
        .clone();
    if in_level_weapon != "artifact.needle_carbine" {
        return Err("active operator could not change equipment during a level".to_owned());
    }
    Ok(Signature {
        brigade_loadouts,
        low_efficiency_stats,
        explanations,
        lock_message,
        in_level_weapon,
        inactive_lock,
        rendered: harness.rendered,
    })
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard),
        run_source(Source::Gamepad(GamepadId(37))),
    ) {
        (Ok(keyboard), Ok(gamepad)) if keyboard == gamepad => {
            println!(
                "Arsenal smoke passed: keyboard/gamepad equipped six operators between levels, active-only level equipment, compatibility/lock explanations, {} tessellated scenes",
                keyboard.rendered
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("Arsenal smoke failed: keyboard and gamepad outcomes differ");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("Arsenal smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
