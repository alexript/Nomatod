use std::collections::BTreeMap;
use std::process::ExitCode;

use nomatod::campaign_flow::{CampaignFlow, CampaignState, FlowCommand};
use nomatod::content::{
    ContentBundle, DamageType, GaitStyle, Id, Localization, MovementProfile, Operator,
    OperatorRole, PluralRule, VectorAppearance,
};
use nomatod::controls::{Action, ControlSettings};
use nomatod::health::ContactDamage;
use nomatod::hud::HudPresenter;
use nomatod::hud_visual::{draw_hud, draw_result};
use nomatod::inventory::BrigadeInventory;
use nomatod::localization::Localizer;
use nomatod::results::{ResultAction, ResultModel, ResultScreen};
use nomatod::vertical_slice::{VerticalSliceEvent, VerticalSliceInput, VerticalSliceRoom};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextStyle, VectorFont};
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{GamepadId, Input};
use syringa_p::physics::{Aabb, Vec2};

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct Signature {
    moved: bool,
    shots: usize,
    artifact: String,
    checkpoint: String,
    boss_health: u32,
    retry_attempt: u32,
    result_items: Vec<String>,
    final_state: CampaignState,
    rendered: u32,
}

struct Renderer {
    font: VectorFont<'static>,
    localizer: Localizer,
    scene: Scene,
    rendered: u32,
}

fn elongated_localizer() -> Result<Localizer, String> {
    let mut localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
        .map_err(|error| error.to_string())?;
    localizer
        .add_catalog(Localization {
            language: "ru".to_owned(),
            plural_rule: PluralRule::Slavic,
            entries: BTreeMap::from([
                (
                    "ui.hud.health".to_owned(),
                    "Целостность корпуса".to_owned(),
                ),
                ("ui.hud.energy".to_owned(), "Запас энергии".to_owned()),
                (
                    "ui.tutorial.movement".to_owned(),
                    "Обучение перемещению: продолжайте операцию; подсказки не приостанавливают симуляцию и не блокируют управление оператором".to_owned(),
                ),
                (
                    "artifact.stabilizer.name".to_owned(),
                    "Стабилизатор с усиленным модулем точности".to_owned(),
                ),
                (
                    "ui.paused.return".to_owned(),
                    "Вернуться к выбору оператора после неудачной попытки".to_owned(),
                ),
                (
                    "ui.results.continue".to_owned(),
                    "Продолжить кампанию и перейти к следующей операции".to_owned(),
                ),
                (
                    "ui.death.damage".to_owned(),
                    "Оператор выведен из строя; собранные артефакты и текущая попытка показаны в итогах, доступен повторный запуск без смены оператора и экипировки".to_owned(),
                ),
            ]),
        })
        .map_err(|error| error.to_string())?;
    localizer
        .set_language("ru")
        .map_err(|error| error.to_string())?;
    Ok(localizer)
}

fn verify_elongated_layout(font: &VectorFont<'_>, localizer: &Localizer) -> Result<(), String> {
    for (key, font_size, max_width, maximum_lines) in [
        ("ui.tutorial.movement", 0.2, 4.9, 4),
        ("ui.paused.return", 0.23, 5.6, 2),
        ("artifact.stabilizer.name", 0.23, 5.2, 2),
        ("ui.death.damage", 0.27, 13.6, 2),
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
            || layout.lines.len() > maximum_lines
            || layout.lines.iter().any(|line| line.width > max_width)
        {
            return Err(format!("elongated localization does not fit {key}"));
        }
    }
    Ok(())
}

impl Renderer {
    fn new() -> Result<Self, String> {
        let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
        let localizer = elongated_localizer()?;
        verify_elongated_layout(&font, &localizer)?;
        Ok(Self {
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

    fn tessellate(&mut self) -> Result<(), String> {
        let mesh = self
            .scene
            .tessellate()
            .map_err(|error| format!("HUD tessellation: {error}"))?;
        if mesh.indices.is_empty()
            || mesh
                .vertices
                .iter()
                .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("HUD produced invalid vector geometry".to_owned());
        }
        self.rendered += 1;
        Ok(())
    }

    fn hud(&mut self, model: &nomatod::hud::HudModel) -> Result<(), String> {
        for viewport in [
            VectorPoint::new(1920.0, 1080.0),
            VectorPoint::new(900.0, 600.0),
        ] {
            self.scene.camera.viewport = viewport;
            self.scene.commands.clear();
            draw_hud(&mut self.scene, &self.font, &self.localizer, model)?;
            self.tessellate()?;
        }
        Ok(())
    }

    fn result(&mut self, screen: &ResultScreen) -> Result<(), String> {
        for viewport in [
            VectorPoint::new(1920.0, 1080.0),
            VectorPoint::new(900.0, 600.0),
        ] {
            self.scene.camera.viewport = viewport;
            draw_result(&mut self.scene, &self.font, &self.localizer, screen)?;
            self.tessellate()?;
        }
        Ok(())
    }
}

fn flow_and_inventory() -> Result<(CampaignFlow, BrigadeInventory), String> {
    let operators = [OperatorRole::Marksman, OperatorRole::General]
        .into_iter()
        .enumerate()
        .map(|(index, role)| Operator {
            id: Id(format!("operator.op{index}")),
            name: "operator.arden.name".to_owned(),
            description: "operator.arden.description".to_owned(),
            age: 22,
            role,
            quotes: Vec::new(),
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 15.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: DamageType::Kinetic,
            starting_artifacts: Vec::new(),
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect();
    let mut inventory = BrigadeInventory::from_content(&ContentBundle {
        schema_version: 1,
        operators,
        weapons: Vec::new(),
        artifacts: Vec::new(),
        compatibility: Vec::new(),
        enemies: Vec::new(),
        levels: Vec::new(),
        localizations: Vec::new(),
        music: Vec::new(),
    })
    .map_err(|error| error.to_string())?;
    let mut flow = CampaignFlow::new(
        vec![Id("level.one".to_owned())],
        vec![Id("operator.op0".to_owned()), Id("operator.op1".to_owned())],
    )
    .map_err(|error| error.to_string())?;
    for _ in 0..4 {
        flow.command(FlowCommand::Confirm, &mut inventory)
            .map_err(|error| error.to_string())?;
    }
    Ok((flow, inventory))
}

fn set_action(
    source: Source,
    input: &mut Input,
    settings: &ControlSettings,
    action: Action,
    down: bool,
) {
    let binding = &settings.bindings[&action];
    match source {
        Source::Keyboard => input.set_key(binding.keyboard[0], down),
        Source::Gamepad(id) => input.set_gamepad_button(id, binding.gamepad[0], down),
    }
}

fn collect_artifact(room: &mut VerticalSliceRoom) -> Result<(), String> {
    room.session_mut().movement.character.body =
        Aabb::new(Vec2::new(9.1, 1.0), Vec2::new(9.95, 2.9));
    room.step(VerticalSliceInput::default())
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn run_source(source: Source) -> Result<Signature, String> {
    let mut room = VerticalSliceRoom::load_embedded().map_err(|error| error.to_string())?;
    let mut presenter = HudPresenter::default();
    let mut renderer = Renderer::new()?;
    let settings = ControlSettings::default();
    let mut input = Input::new();
    if let Source::Gamepad(id) = source {
        input.connect_gamepad(id);
    }
    let start_x = room.player_body().min.x;
    let mut shots = 0;
    for action in [Action::Right, Action::Fire] {
        set_action(source, &mut input, &settings, action, true);
        let snapshot = input.snapshot();
        room.step(VerticalSliceInput::from_controls(&settings, &snapshot))
            .map_err(|error| error.to_string())?;
        shots += usize::from(room.events().contains(&VerticalSliceEvent::ShotFired));
        let model = presenter.sync(&room, &input.snapshot());
        if model.tutorial.is_none() {
            return Err("tutorial disappeared during initial input".to_owned());
        }
        renderer.hud(&model)?;
        set_action(source, &mut input, &settings, action, false);
        input.snapshot();
    }
    if room.player_body().min.x <= start_x || shots == 0 {
        return Err("tutorial blocked real movement or fire input".to_owned());
    }

    collect_artifact(&mut room)?;
    let model = presenter.sync(&room, &input.snapshot());
    let artifact = model
        .artifact_notice
        .as_ref()
        .ok_or_else(|| "artifact notice missing".to_owned())?
        .0
        .clone();
    renderer.hud(&model)?;
    room.session_mut().movement.character.body =
        Aabb::new(Vec2::new(14.1, 1.0), Vec2::new(14.95, 2.9));
    room.step(VerticalSliceInput::default())
        .map_err(|error| error.to_string())?;
    presenter.set_boss(Id("enemy.skitter".to_owned()), 60, 100);
    let model = presenter.sync(&room, &input.snapshot());
    let checkpoint = model
        .checkpoint_notice
        .as_ref()
        .ok_or_else(|| "checkpoint notice missing".to_owned())?
        .0
        .clone();
    let boss_health = model.boss.as_ref().unwrap().current_health;
    renderer.hud(&model)?;

    room.session_mut().apply_contact_damage(
        ContactDamage {
            amount: 100,
            knockback: Vec2::ZERO,
        },
        0.0,
    );
    let (mut flow, mut inventory) = flow_and_inventory()?;
    flow.command(FlowCommand::Died, &mut inventory)
        .map_err(|error| error.to_string())?;
    let mut death = ResultScreen::new(
        ResultModel::from_room(&room, false).ok_or_else(|| "death result missing".to_owned())?,
    );
    renderer.result(&death)?;
    set_action(source, &mut input, &settings, Action::Confirm, true);
    if death
        .handle_input(
            &settings,
            &input.snapshot(),
            &mut flow,
            &mut inventory,
            &mut room,
        )
        .map_err(|error| error.to_string())?
        != Some(ResultAction::Retry)
    {
        return Err("death retry was not activated".to_owned());
    }
    set_action(source, &mut input, &settings, Action::Confirm, false);
    input.snapshot();
    if room.session().attempts != 2 || flow.state() != CampaignState::Playing {
        return Err("death retry did not reset the attempt".to_owned());
    }

    collect_artifact(&mut room)?;
    room.session_mut().movement.character.body =
        Aabb::new(Vec2::new(21.1, 1.0), Vec2::new(21.95, 2.9));
    room.step(VerticalSliceInput::default())
        .map_err(|error| error.to_string())?;
    flow.command(FlowCommand::Evacuated, &mut inventory)
        .map_err(|error| error.to_string())?;
    let mut evacuation = ResultScreen::new(
        ResultModel::from_room(&room, false)
            .ok_or_else(|| "evacuation result missing".to_owned())?,
    );
    let result_items = evacuation
        .model()
        .artifacts
        .iter()
        .map(|id| id.0.clone())
        .collect::<Vec<_>>();
    if result_items != ["artifact.stabilizer"] {
        return Err("result items do not match the actual attempt".to_owned());
    }
    renderer.result(&evacuation)?;
    set_action(source, &mut input, &settings, Action::Confirm, true);
    if evacuation
        .handle_input(
            &settings,
            &input.snapshot(),
            &mut flow,
            &mut inventory,
            &mut room,
        )
        .map_err(|error| error.to_string())?
        != Some(ResultAction::Continue)
    {
        return Err("evacuation continue was not activated".to_owned());
    }
    set_action(source, &mut input, &settings, Action::Confirm, false);
    input.snapshot();
    let mut final_screen = ResultScreen::new(
        ResultModel::from_room(&room, true).ok_or_else(|| "final result missing".to_owned())?,
    );
    renderer.result(&final_screen)?;
    set_action(source, &mut input, &settings, Action::Confirm, true);
    final_screen
        .handle_input(
            &settings,
            &input.snapshot(),
            &mut flow,
            &mut inventory,
            &mut room,
        )
        .map_err(|error| error.to_string())?;
    set_action(source, &mut input, &settings, Action::Confirm, false);
    input.snapshot();
    Ok(Signature {
        moved: room.player_body().min.x > start_x,
        shots,
        artifact,
        checkpoint,
        boss_health,
        retry_attempt: room.session().attempts,
        result_items,
        final_state: flow.state(),
        rendered: renderer.rendered,
    })
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard),
        run_source(Source::Gamepad(GamepadId(17))),
    ) {
        (Ok(keyboard), Ok(gamepad))
            if keyboard == gamepad && keyboard.final_state == CampaignState::LevelSelect =>
        {
            println!(
                "HUD smoke passed: real movement/fire, artifact/checkpoint/boss, nonblocking tutorial, keyboard/gamepad death retry, evacuation/final results, {} tessellated scenes",
                keyboard.rendered
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("HUD smoke failed: input outcomes differ or final state is incorrect");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("HUD smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
