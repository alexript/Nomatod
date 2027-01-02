use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use nomatod::campaign_flow::FlowCommand;
use nomatod::content::{
    Briefing, ContentBundle, DamageType, GaitStyle, Id, Level, Localization, MovementProfile,
    OPERATOR_IDS, Operator, OperatorRole, PluralRule, Rect, TriggerZone, Vec2, VectorAppearance,
};
use nomatod::controls::{Action, InputControl};
use nomatod::health::LevelSession;
use nomatod::inventory::{BrigadeInventory, InventoryError, InventoryPhase};
use nomatod::localization::Localizer;
use nomatod::menu::{MenuController, MenuEvent, MenuView};
use nomatod::menu_visual::draw_menu;
use nomatod::movement::MovementParameters;
use nomatod::save::{SaveData, SaveStore};
use nomatod::settings::{EffectQuality, GameSettings, SettingsMenu};
use syringa_p::audio::{StereoMixer, VoiceKind, VoiceSpec};
use syringa_p::graphics::Color;
use syringa_p::graphics::camera::{CameraParameters, GameCamera};
use syringa_p::graphics::text::{TextStyle, VectorFont};
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{GamepadButton, GamepadId, Input, Key};
use syringa_p::particles::{ParticleBudget, ParticleSystem};
use syringa_p::physics::{Aabb, Vec2 as PhysicsVec2};
use syringa_p::time::{FixedClock, FixedClockConfig};

#[derive(Clone, Copy)]
enum Source {
    Keyboard,
    Gamepad(GamepadId),
}

#[derive(Debug, PartialEq)]
struct Signature {
    events: Vec<MenuEvent>,
    preferences: [f32; 3],
    quality: EffectQuality,
    shake: bool,
    language: String,
    rebound: bool,
    paused_tick: u64,
    attempts: u32,
    operators: Vec<String>,
    continued: bool,
    exited: bool,
    rendered: u32,
    audio_samples: [f32; 2],
}

struct Harness {
    source: Source,
    controller: MenuController,
    inventory: BrigadeInventory,
    input: Input,
    font: VectorFont<'static>,
    localizer: Localizer,
    scene: Scene,
    particles: ParticleSystem,
    camera: GameCamera,
    mixer: StereoMixer,
    session: LevelSession,
    store: SaveStore,
    rendered: u32,
    events: Vec<MenuEvent>,
}

impl Harness {
    fn new(source: Source, root: &Path) -> Result<Self, String> {
        let operators = operators();
        let mut inventory = BrigadeInventory::from_content(&ContentBundle {
            schema_version: 1,
            operators: operators.clone(),
            weapons: Vec::new(),
            artifacts: Vec::new(),
            compatibility: Vec::new(),
            enemies: Vec::new(),
            levels: Vec::new(),
            localizations: Vec::new(),
            music: Vec::new(),
        })
        .map_err(|error| error.to_string())?;
        inventory
            .select_operator(&Id("operator.arden".to_owned()))
            .unwrap();
        let screens = nomatod::campaign_screens::CampaignScreens::new(levels(), operators, 6)
            .map_err(|error| error.to_string())?;
        let clock = FixedClock::new(FixedClockConfig {
            fixed_step: Duration::from_millis(10),
            max_frame_time: Duration::from_millis(100),
            max_steps_per_frame: 5,
        })
        .map_err(|error| error.to_string())?;
        let mut controller = MenuController::new(screens, clock, false);
        let mut localizer =
            Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
                .map_err(|error| error.to_string())?;
        localizer
            .add_catalog(Localization {
                language: "ru".to_owned(),
                plural_rule: PluralRule::Slavic,
                entries: BTreeMap::from([
                    (
                        "ui.paused.return".to_owned(),
                        "Вернуться к выбору оператора после продолжительной неудачной операции"
                            .to_owned(),
                    ),
                    (
                        "ui.main_menu.settings".to_owned(),
                        "Настройки громкости, управления, качества эффектов и языка интерфейса"
                            .to_owned(),
                    ),
                    (
                        "ui.settings.capture".to_owned(),
                        "Назначьте новую клавишу действию, затем проверьте отсутствие конфликтов"
                            .to_owned(),
                    ),
                ]),
            })
            .map_err(|error| error.to_string())?;
        let languages = localizer.available_languages().map(str::to_owned).collect();
        controller.set_settings_menu(SettingsMenu::new(GameSettings::default(), languages));
        let mut input = Input::new();
        if let Source::Gamepad(id) = source {
            input.connect_gamepad(id);
        }
        Ok(Self {
            source,
            controller,
            inventory,
            input,
            font: VectorFont::neurocast().map_err(|error| error.to_string())?,
            localizer,
            scene: Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1920.0, 1080.0),
                    world_height: 12.0,
                },
            ),
            particles: ParticleSystem::new(1, ParticleBudget::default()),
            camera: GameCamera::new(
                Aabb::new(PhysicsVec2::new(0.0, 0.0), PhysicsVec2::new(100.0, 100.0)),
                PhysicsVec2::new(1920.0, 1080.0),
                CameraParameters::default(),
                1,
            ),
            mixer: StereoMixer::new(2, 1),
            session: LevelSession::new(
                Aabb::new(PhysicsVec2::new(0.0, 1.0), PhysicsVec2::new(1.0, 3.0)),
                MovementParameters::default(),
                100,
                30,
                -10.0,
            ),
            store: SaveStore::new(root),
            rendered: 0,
            events: Vec::new(),
        })
    }

    fn settings(&self) -> GameSettings {
        self.controller
            .settings_menu()
            .expect("settings menu installed")
            .settings()
            .clone()
    }

    fn apply(&mut self) -> Result<(), String> {
        let settings = self.settings();
        settings.apply_mixer(&mut self.mixer);
        settings.apply_visuals(&mut self.scene, &mut self.particles, &mut self.camera);
        settings
            .apply_localizer(&mut self.localizer)
            .map_err(|error| error.to_string())
    }

    fn render(&mut self) -> Result<(), String> {
        self.apply()?;
        for viewport in [
            VectorPoint::new(1920.0, 1080.0),
            VectorPoint::new(900.0, 600.0),
        ] {
            self.scene.camera.viewport = viewport;
            draw_menu(
                &mut self.scene,
                &self.font,
                &self.localizer,
                &self.controller,
                &self.inventory,
            )?;
            let mesh = self
                .scene
                .tessellate()
                .map_err(|error| format!("menu tessellation: {error}"))?;
            if mesh.indices.is_empty()
                || mesh
                    .vertices
                    .iter()
                    .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
            {
                return Err("menu produced invalid vector geometry".to_owned());
            }
            self.rendered += 1;
        }
        Ok(())
    }

    fn tap(&mut self, action: Action) -> Result<(), String> {
        let settings = self.settings();
        let binding = &settings.controls.bindings[&action];
        let control = match self.source {
            Source::Keyboard => InputControl::Key(binding.keyboard[0]),
            Source::Gamepad(_) => InputControl::Gamepad(binding.gamepad[0]),
        };
        self.tap_control(control)
    }

    fn tap_control(&mut self, control: InputControl) -> Result<(), String> {
        match control {
            InputControl::Key(key) => self.input.set_key(key, true),
            InputControl::Gamepad(button) => {
                let Source::Gamepad(id) = self.source else {
                    return Err("gamepad input requested in keyboard scenario".to_owned());
                };
                self.input.set_gamepad_button(id, button, true);
            }
            InputControl::Mouse(_) => return Err("mouse is outside this smoke".to_owned()),
        }
        let settings = self.settings();
        let events = self
            .controller
            .handle_input(
                &settings.controls,
                &self.input.snapshot(),
                &mut self.inventory,
            )
            .map_err(|error| error.to_string())?;
        if events.contains(&MenuEvent::RestartAttempt) {
            self.session.restart_attempt();
        }
        self.events.extend(events);
        self.render()?;
        match control {
            InputControl::Key(key) => self.input.set_key(key, false),
            InputControl::Gamepad(button) => {
                let Source::Gamepad(id) = self.source else {
                    return Err("gamepad input requested in keyboard scenario".to_owned());
                };
                self.input.set_gamepad_button(id, button, false);
            }
            InputControl::Mouse(_) => {}
        }
        self.input.snapshot();
        Ok(())
    }

    fn advance(&mut self, elapsed: Duration) -> u64 {
        let timing = self.controller.advance(elapsed);
        for _ in 0..timing.updates {
            self.session.tick();
        }
        timing.tick.get()
    }

    fn audio_samples(&mut self) -> [f32; 2] {
        self.mixer
            .start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 1.0, 0.0));
        self.mixer
            .start_voice(VoiceSpec::new(VoiceKind::Sfx, 220.0, 1.0, 0.0));
        let mut music = [0.0; 4];
        let mut sfx = [0.0; 4];
        self.mixer.mix_buses(&mut music, &mut sfx, 2, 44_100);
        [music[2], sfx[2]]
    }
}

fn operators() -> Vec<Operator> {
    OPERATOR_IDS
        .into_iter()
        .map(|id| Operator {
            id: Id(id.to_owned()),
            name: format!("{id}.name"),
            description: format!("{id}.description"),
            age: 22,
            role: OperatorRole::General,
            quotes: vec![format!("{id}.quote.1")],
            movement: MovementProfile {
                run_speed: 8.0,
                ground_acceleration: 60.0,
                air_control: 0.5,
                jump_speed: 12.0,
                gait: GaitStyle::Balanced,
            },
            damage_specialization: DamageType::Kinetic,
            starting_artifacts: Vec::new(),
            appearance: VectorAppearance { shapes: Vec::new() },
        })
        .collect()
}

fn levels() -> Vec<Level> {
    (0..2)
        .map(|index| Level {
            id: Id(format!("level.{index}")),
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
            geometry: Vec::new(),
            spawns: Vec::new(),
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

fn run_inner(source: Source, root: &Path) -> Result<Signature, String> {
    let mut harness = Harness::new(source, root)?;
    harness
        .localizer
        .set_language("ru")
        .map_err(|error| error.to_string())?;
    let localized = harness
        .localizer
        .text("ui.paused.return")
        .map_err(|error| error.to_string())?;
    let layout = harness.font.layout(
        localized,
        TextStyle {
            font_size: 0.34,
            max_width: Some(4.0),
            ..TextStyle::default()
        },
    );
    if layout.lines.len() < 2 || layout.lines.iter().any(|line| line.width > 4.0) {
        return Err("elongated localization does not wrap within max_width".to_owned());
    }
    harness
        .localizer
        .set_language("en")
        .map_err(|error| error.to_string())?;
    harness.render()?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Confirm)?;
    if harness.controller.view() != MenuView::Settings {
        return Err("main settings did not open".to_owned());
    }
    harness.tap(Action::Left)?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Right)?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Right)?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Left)?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Confirm)?;
    harness.tap(Action::Down)?;
    harness.tap(Action::Right)?;
    let settings = harness.settings();
    let defaults = GameSettings::default().preferences;
    let expected_music = ((defaults.music_volume * 10.0).round() - 1.0) / 10.0;
    let expected_sfx = ((defaults.sfx_volume * 10.0).round() + 1.0) / 10.0;
    if settings.preferences.music_volume != expected_music
        || settings.preferences.sfx_volume != expected_sfx
        || settings.preferences.effect_quality != EffectQuality::Low
        || settings.preferences.effect_intensity != 0.9
        || settings.preferences.camera_shake
        || settings.language != "ru"
    {
        return Err(format!(
            "settings were not adjusted correctly: {settings:?}"
        ));
    }
    for _ in 0..6 {
        harness.tap(Action::Down)?;
    }
    harness.tap(Action::Confirm)?;
    match source {
        Source::Keyboard => harness.tap_control(InputControl::Key(Key::F))?,
        Source::Gamepad(_) => {
            harness.tap_control(InputControl::Gamepad(GamepadButton::RightTrigger))?
        }
    }
    let rebound = match source {
        Source::Keyboard => harness.settings().controls.bindings[&Action::Fire]
            .keyboard
            .contains(&Key::F),
        Source::Gamepad(_) => harness.settings().controls.bindings[&Action::Fire]
            .gamepad
            .contains(&GamepadButton::RightTrigger),
    };
    if !rebound {
        return Err("new input binding was not captured".to_owned());
    }
    harness.tap(Action::Cancel)?;
    harness.tap(Action::Up)?;
    harness.tap(Action::Confirm)?;
    harness.tap(Action::Confirm)?;
    harness.tap(Action::Right)?;
    harness.tap(Action::Confirm)?;
    harness.tap(Action::Confirm)?;
    if harness.controller.view() != MenuView::Gameplay {
        return Err("start path did not reach gameplay".to_owned());
    }
    let tick = harness.advance(Duration::from_millis(35));
    harness.tap(Action::Pause)?;
    let paused_tick = harness.advance(Duration::from_secs(30));
    if tick != 3 || paused_tick != tick || harness.session.runtime.tick != 3 {
        return Err("pause advanced fixed simulation".to_owned());
    }
    if harness
        .inventory
        .select_operator(&Id("operator.arden".to_owned()))
        != Err(InventoryError::OperatorLockedDuringLevel)
    {
        return Err("pause allowed an operator change".to_owned());
    }
    let first_operator = harness
        .controller
        .screens()
        .flow()
        .attempt_operator()
        .unwrap()
        .0
        .clone();
    for _ in 0..2 {
        harness.tap(Action::Down)?;
    }
    harness.tap(Action::Confirm)?;
    if harness.controller.view() != MenuView::Settings {
        return Err("pause settings did not open".to_owned());
    }
    harness.tap(Action::Cancel)?;
    harness.tap(Action::Up)?;
    harness.tap(Action::Confirm)?;
    if harness.session.attempts != 2 || harness.session.runtime.tick != 0 {
        return Err("pause retry did not reset the real session".to_owned());
    }
    harness.tap(Action::Pause)?;
    harness.tap(Action::Up)?;
    harness.tap(Action::Confirm)?;
    if harness.inventory.phase() != InventoryPhase::BetweenLevels {
        return Err("return did not finish the level inventory phase".to_owned());
    }
    harness.tap(Action::Right)?;
    harness.tap(Action::Confirm)?;
    harness.tap(Action::Confirm)?;
    let second_operator = harness
        .controller
        .screens()
        .flow()
        .attempt_operator()
        .unwrap()
        .0
        .clone();
    if first_operator != "operator.mira" || second_operator != "operator.tessa" {
        return Err(format!(
            "unexpected attempt operators: {first_operator}, {second_operator}"
        ));
    }
    harness
        .controller
        .screens_mut()
        .flow_mut()
        .command(FlowCommand::Evacuated, &mut harness.inventory)
        .map_err(|error| error.to_string())?;
    harness
        .controller
        .screens_mut()
        .flow_mut()
        .command(FlowCommand::Confirm, &mut harness.inventory)
        .map_err(|error| error.to_string())?;
    harness.controller.synchronize();
    harness.tap(Action::Cancel)?;
    harness.controller.set_continue_available(true);
    harness.tap(Action::Up)?;
    harness.tap(Action::Confirm)?;
    let continued = harness.events.contains(&MenuEvent::Continued);
    if !continued {
        return Err("continue did not enter campaign selection".to_owned());
    }
    harness.tap(Action::Cancel)?;
    for _ in 0..3 {
        harness.tap(Action::Down)?;
    }
    harness.tap(Action::Confirm)?;
    if !harness.controller.exit_requested() {
        return Err("quit did not request application exit".to_owned());
    }

    let settings = harness.settings();
    let mut data = SaveData::default();
    settings
        .save(&harness.store, &mut data)
        .map_err(|error| error.to_string())?;
    let loaded = GameSettings::load(&harness.store).map_err(|error| error.to_string())?;
    if loaded.settings != settings || loaded.warning.is_some() {
        return Err("saved settings did not survive reopening".to_owned());
    }
    let audio_samples = harness.audio_samples();
    if audio_samples[0] <= 0.0 || audio_samples[1] <= audio_samples[0] {
        return Err("music/SFX volumes were not applied to real mixer output".to_owned());
    }
    Ok(Signature {
        events: harness.events,
        preferences: [
            settings.preferences.music_volume,
            settings.preferences.sfx_volume,
            settings.preferences.effect_intensity,
        ],
        quality: settings.preferences.effect_quality,
        shake: settings.preferences.camera_shake,
        language: settings.language,
        rebound,
        paused_tick,
        attempts: harness.session.attempts,
        operators: vec![first_operator, second_operator],
        continued,
        exited: harness.controller.exit_requested(),
        rendered: harness.rendered,
        audio_samples,
    })
}

fn run_source(source: Source, directory: &str) -> Result<Signature, String> {
    let root = PathBuf::from("target/verification").join(directory);
    let _ = fs::remove_dir_all(&root);
    let result = run_inner(source, &root);
    let cleanup = fs::remove_dir_all(&root);
    match (result, cleanup) {
        (Ok(signature), Ok(())) => Ok(signature),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(error.to_string()),
    }
}

pub fn run() -> ExitCode {
    match (
        run_source(Source::Keyboard, "menu-smoke-keyboard"),
        run_source(Source::Gamepad(GamepadId(41)), "menu-smoke-gamepad"),
    ) {
        (Ok(keyboard), Ok(gamepad)) if keyboard == gamepad => {
            println!(
                "Menu smoke passed: keyboard/gamepad settings/save/rebind, start/continue/campaign/quit, pause tick lock/retry/return/operator lock, {} tessellated scenes",
                keyboard.rendered
            );
            ExitCode::SUCCESS
        }
        (Ok(_), Ok(_)) => {
            eprintln!("Menu smoke failed: keyboard and gamepad outcomes differ");
            ExitCode::FAILURE
        }
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("Menu smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
