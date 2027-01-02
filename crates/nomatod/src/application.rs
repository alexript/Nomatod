use std::cell::RefCell;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Scene, SceneTessellationCache, VectorMesh};
use syringa_p::input::{ButtonState, InputSnapshot, Key};
use syringa_p::physics::Vec2;
use syringa_p::time::{FixedClock, FixedClockConfig, Tick};

use crate::application_audio::ApplicationAudio;
use crate::campaign_balance::balance_operators;
use crate::campaign_enemies::embedded_levels;
use crate::campaign_flow::CampaignState;
use crate::campaign_screens::CampaignScreens;
use crate::content::{ArtifactCatalog, ContentBundle, Localization, Operator};
use crate::gameplay::GameplaySession;
use crate::inventory::BrigadeInventory;
use crate::localization::Localizer;
use crate::menu::{MenuController, MenuEvent, MenuView};
use crate::menu_visual::draw_menu;
use crate::results::ResultModel;
use crate::save::{SaveData, SaveStore};
use crate::settings::{GameSettings, SettingsMenu};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationError(pub String);

impl fmt::Display for ApplicationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for ApplicationError {}

struct MenuMeshCache {
    scene: Scene,
    mesh: Rc<VectorMesh>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MenuPerformanceStats {
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub reused_frames: u64,
    pub scene_builds: u64,
    pub scene_build_total_ns: u64,
    pub tessellation_total_ns: u64,
    pub command_cache_hits: u64,
    pub command_cache_misses: u64,
    pub audio_pump_total_ns: u64,
    pub glyph_cache_hits: u64,
    pub glyph_cache_misses: u64,
}

pub struct NomatodApplication {
    menu: MenuController,
    settings: GameSettings,
    inventory: BrigadeInventory,
    operators: Vec<Operator>,
    gameplay: Option<GameplaySession>,
    audio: ApplicationAudio,
    last_input: InputSnapshot,
    localizer: Localizer,
    font: VectorFont<'static>,
    save_store: SaveStore,
    save_data: SaveData,
    failure: Rc<RefCell<Option<String>>>,
    #[cfg(debug_assertions)]
    pending_screenshot: Option<String>,
    #[cfg(debug_assertions)]
    screenshot_smoke_ticks: u8,
    #[cfg(debug_assertions)]
    screenshot_smoke_written: bool,
    menu_mesh_cache: Option<MenuMeshCache>,
    menu_tessellation_cache: SceneTessellationCache,
    menu_visual_dirty: bool,
    menu_cache_hits: u64,
    menu_cache_misses: u64,
    menu_reused_frames: u64,
    menu_scene_builds: u64,
    menu_scene_build_total_ns: u64,
    menu_tessellation_total_ns: u64,
    menu_audio_pump_total_ns: u64,
}

impl NomatodApplication {
    pub fn new() -> Result<Self, ApplicationError> {
        let store = SaveStore::platform_default()
            .map_err(|error| ApplicationError(format!("platform save root: {error}")))?;
        Self::with_save_store(store)
    }

    pub fn with_save_store(store: SaveStore) -> Result<Self, ApplicationError> {
        let report = store
            .load()
            .map_err(|error| ApplicationError(format!("save loading: {error}")))?;
        if let Some(warning) = &report.warning {
            eprintln!("{warning}");
        }
        let settings = GameSettings::from_save(&report.data);
        settings
            .validate()
            .map_err(|error| ApplicationError(format!("saved settings: {error}")))?;
        let save_data = report.data;
        let artifacts = ArtifactCatalog::load_embedded()
            .map_err(|error| ApplicationError(format!("embedded artifacts: {error}")))?;
        let localization: Localization =
            serde_json::from_str(include_str!("../content/locales/en.json"))
                .map_err(|error| ApplicationError(format!("embedded English locale: {error}")))?;
        let levels = embedded_levels();
        let operators = balance_operators();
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
        let mut inventory = BrigadeInventory::from_content(&content)
            .map_err(|error| ApplicationError(format!("initial inventory: {error}")))?;
        for artifact_id in &save_data.artifacts {
            inventory
                .unlock_artifact(artifact_id)
                .map_err(|error| ApplicationError(format!("saved artifacts: {error}")))?;
        }
        inventory
            .restore_loadouts(&save_data.loadouts, save_data.active_operator.as_ref())
            .map_err(|error| ApplicationError(format!("saved loadouts: {error}")))?;
        let unlocked_levels = if save_data.unlocked_levels.is_empty() {
            BTreeSet::from([levels[0].id.clone()])
        } else {
            save_data.unlocked_levels.clone()
        };
        let mut screens = CampaignScreens::new(levels, operators.clone(), 6)
            .map_err(|error| ApplicationError(format!("campaign screens: {error}")))?;
        screens
            .flow_mut()
            .restore_progress(
                &save_data.completed_levels,
                &unlocked_levels,
                save_data.active_operator.as_ref(),
            )
            .map_err(|error| ApplicationError(format!("saved campaign progress: {error}")))?;
        screens.sync_progress();
        let clock = FixedClock::new(FixedClockConfig::default())
            .map_err(|error| ApplicationError(format!("application clock: {error}")))?;
        let mut menu = MenuController::new(screens, clock, !save_data.completed_levels.is_empty());
        menu.set_settings_menu(SettingsMenu::new(settings.clone(), vec!["en".to_owned()]));
        let localizer = Localizer::from_json_catalog(include_str!("../content/locales/en.json"))
            .map_err(|error| ApplicationError(format!("English UI localization: {error}")))?;
        let font = VectorFont::neurocast()
            .map_err(|error| ApplicationError(format!("embedded vector font: {error}")))?;
        let mut audio = ApplicationAudio::new(&operators[0], 0, settings.clone())
            .map_err(|error| ApplicationError(format!("audio initialization: {error}")))?;
        if std::env::args().any(|argument| argument == "--audio-debug-overlay") {
            audio.set_audio_overlay_enabled(true);
        }
        Ok(Self {
            menu,
            settings,
            inventory,
            operators,
            gameplay: None,
            audio,
            last_input: InputSnapshot::default(),
            localizer,
            font,
            save_store: store,
            save_data,
            failure: Rc::new(RefCell::new(None)),
            #[cfg(debug_assertions)]
            pending_screenshot: None,
            #[cfg(debug_assertions)]
            screenshot_smoke_ticks: u8::from(
                cfg!(debug_assertions)
                    && std::env::args().any(|argument| argument == "--screenshot-smoke"),
            ),
            #[cfg(debug_assertions)]
            screenshot_smoke_written: false,
            menu_mesh_cache: None,
            menu_tessellation_cache: SceneTessellationCache::new(),
            menu_visual_dirty: true,
            menu_cache_hits: 0,
            menu_cache_misses: 0,
            menu_reused_frames: 0,
            menu_scene_builds: 0,
            menu_scene_build_total_ns: 0,
            menu_tessellation_total_ns: 0,
            menu_audio_pump_total_ns: 0,
        })
    }
}

impl NomatodApplication {
    fn reuse_menu_mesh(&mut self, scene: &Scene) -> bool {
        if self.menu_visual_dirty {
            return false;
        }
        let Some(cache) = &self.menu_mesh_cache else {
            return false;
        };
        if cache.scene.camera != scene.camera || cache.scene.effects != scene.effects {
            return false;
        }
        self.menu_cache_hits += 1;
        self.menu_reused_frames += 1;
        true
    }

    fn cached_menu_mesh(&mut self, scene: &Scene) -> Result<(Rc<VectorMesh>, bool), String> {
        if let Some(cache) = &self.menu_mesh_cache {
            if cache.scene.commands == scene.commands
                && cache.scene.camera == scene.camera
                && cache.scene.effects == scene.effects
            {
                self.menu_cache_hits += 1;
                return Ok((Rc::clone(&cache.mesh), true));
            }
        }
        self.menu_cache_misses += 1;
        let started = std::time::Instant::now();
        let mesh = Rc::new(
            self.menu_tessellation_cache
                .tessellate(scene)
                .map_err(|error| error.to_string())?,
        );
        self.menu_tessellation_total_ns += started.elapsed().as_nanos() as u64;
        self.menu_mesh_cache = Some(MenuMeshCache {
            scene: scene.clone(),
            mesh: Rc::clone(&mesh),
        });
        Ok((mesh, false))
    }

    pub fn menu_state(&self) -> CampaignState {
        self.menu.screens().flow().state()
    }

    pub fn native_audio_snapshot(
        &mut self,
    ) -> Option<crate::application_audio::NativeAudioSnapshot> {
        self.audio.refresh_native_snapshot().ok().flatten()
    }

    pub fn pump_queue_errors(&self) -> u64 {
        self.audio.pump_queue_errors()
    }

    pub fn menu_cache_stats(&self) -> (u64, u64) {
        (self.menu_cache_hits, self.menu_cache_misses)
    }

    pub fn menu_performance_stats(&self) -> MenuPerformanceStats {
        let (glyph_cache_hits, glyph_cache_misses) = self.font.glyph_cache_stats();
        let (command_cache_hits, command_cache_misses) = self.menu_tessellation_cache.cache_stats();
        MenuPerformanceStats {
            cache_hits: self.menu_cache_hits,
            cache_misses: self.menu_cache_misses,
            reused_frames: self.menu_reused_frames,
            scene_builds: self.menu_scene_builds,
            scene_build_total_ns: self.menu_scene_build_total_ns,
            tessellation_total_ns: self.menu_tessellation_total_ns,
            command_cache_hits,
            command_cache_misses,
            audio_pump_total_ns: self.menu_audio_pump_total_ns,
            glyph_cache_hits,
            glyph_cache_misses,
        }
    }

    pub fn show_result(&mut self, model: ResultModel) -> Result<(), ApplicationError> {
        self.menu_visual_dirty = true;
        self.menu
            .show_result(model, &mut self.inventory)
            .map_err(|error| ApplicationError(format!("result transition: {error}")))?;
        self.save_now()
    }

    pub fn save_now(&mut self) -> Result<(), ApplicationError> {
        let flow = self.menu.screens().flow();
        self.save_data.completed_levels = flow
            .level_ids()
            .iter()
            .take(flow.completed_levels())
            .cloned()
            .collect();
        self.save_data.unlocked_levels = flow
            .level_ids()
            .iter()
            .take(flow.unlocked_levels())
            .cloned()
            .collect();
        self.save_data.artifacts = self.inventory.arsenal().clone();
        self.save_data.loadouts = self.inventory.loadouts().cloned().collect();
        self.save_data.active_operator = Some(self.inventory.active_operator().clone());
        self.settings
            .save(&self.save_store, &mut self.save_data)
            .map_err(|error| ApplicationError(format!("save writing: {error}")))
    }

    fn update_gameplay(
        &mut self,
        input: &InputSnapshot,
        events: &[MenuEvent],
    ) -> Result<(), ApplicationError> {
        match self.menu.screens().flow().state() {
            CampaignState::Playing => {
                if self.gameplay.is_none() {
                    let operator = self.operators
                        [self.menu.screens().flow().selected_operator_index()]
                    .clone();
                    self.gameplay = Some(
                        GameplaySession::new(
                            self.menu.screens().flow().selected_level(),
                            operator.clone(),
                            self.inventory.clone(),
                        )
                        .map_err(|error| ApplicationError(format!("gameplay start: {error}")))?,
                    );
                    let level_order = self.gameplay.as_ref().unwrap().room().level().order;
                    let overlay_enabled = self.audio.audio_overlay_enabled();
                    let mut next_audio =
                        ApplicationAudio::new(&operator, level_order, self.settings.clone())
                            .map_err(|error| ApplicationError(format!("level audio: {error}")))?;
                    if overlay_enabled {
                        next_audio.set_audio_overlay_enabled(true);
                    }
                    self.audio = next_audio;
                }
                if events.contains(&MenuEvent::RestartAttempt) {
                    let session = self.gameplay.as_mut().unwrap();
                    session
                        .restart_attempt()
                        .map_err(|error| ApplicationError(format!("gameplay retry: {error}")))?;
                    self.inventory = session.inventory().clone();
                    return Ok(());
                }
                let session = self.gameplay.as_mut().unwrap();
                let result = session
                    .tick(&self.settings.controls, input)
                    .map_err(|error| ApplicationError(format!("gameplay tick: {error}")))?;
                let body = session.room().player_body();
                let position = Vec2::new(
                    (body.min.x + body.max.x) * 0.5,
                    (body.min.y + body.max.y) * 0.5,
                );
                for event in session.room().events().to_vec() {
                    self.audio
                        .handle_gameplay_event(&event, position)
                        .map_err(|error| ApplicationError(format!("gameplay audio: {error}")))?;
                }
                self.inventory = session.inventory().clone();
                if let Some(model) = result {
                    self.show_result(model)?;
                }
            }
            CampaignState::Paused => {
                if let Some(session) = self.gameplay.as_mut() {
                    session.sync_inventory(self.inventory.clone());
                }
            }
            CampaignState::MainMenu
            | CampaignState::LevelSelect
            | CampaignState::OperatorSelect
            | CampaignState::Equipment
            | CampaignState::Briefing => self.gameplay = None,
            CampaignState::Dead | CampaignState::Results | CampaignState::CampaignComplete => {}
        }
        Ok(())
    }

    fn fail(&mut self, context: &str, error: impl fmt::Display) -> WindowAction {
        *self.failure.borrow_mut() = Some(format!("{context}: {error}"));
        WindowAction::Exit
    }
}

impl Game for NomatodApplication {
    fn update(&mut self, _tick: Tick, input: &InputSnapshot) -> WindowAction {
        #[cfg(debug_assertions)]
        {
            if input.key(Key::F12) == ButtonState::JustPressed {
                let state = self.menu.screens().flow().state();
                self.pending_screenshot = Some(format!("{state:?}").to_lowercase());
            }
            if self.screenshot_smoke_ticks > 0 {
                if self.screenshot_smoke_ticks == 1 {
                    self.pending_screenshot = Some("smoke".to_owned());
                }
                self.screenshot_smoke_ticks += 1;
            }
        }
        if input.key(Key::F3) == ButtonState::JustPressed {
            self.audio.toggle_audio_overlay();
        }
        if self.audio.audio_overlay_enabled() && input.key(Key::F4) == ButtonState::JustPressed {
            self.audio.toggle_audio_overlay_mode();
        }
        if input != &self.last_input {
            self.menu_visual_dirty = true;
        }
        self.last_input = input.clone();
        let events =
            match self
                .menu
                .handle_input(&self.settings.controls, input, &mut self.inventory)
            {
                Ok(events) => events,
                Err(error) => return self.fail("menu input failed", error),
            };
        if let Some(settings_menu) = self.menu.settings_menu() {
            self.settings = settings_menu.settings().clone();
        }
        self.audio.apply_settings(self.settings.clone());
        for event in &events {
            self.audio.handle_menu_event(event);
        }
        if self.menu.exit_requested() {
            if let Err(error) = self.save_now() {
                return self.fail("save writing failed", error);
            }
            return WindowAction::Exit;
        }
        if let Err(error) = self.update_gameplay(input, &events) {
            return self.fail("gameplay update failed", error);
        }
        if self.menu.screens().flow().state() != CampaignState::Paused {
            let (speed, grounded) = self.gameplay.as_ref().map_or((0.0, true), |session| {
                (
                    session.room().session().movement.character.velocity.x,
                    session.room().session().movement.character.grounded,
                )
            });
            self.audio.step(speed, grounded);
        } else {
            self.audio.pump_audio();
        }
        if events.iter().any(|event| {
            matches!(
                event,
                MenuEvent::SettingsClosed | MenuEvent::EquipmentClosed
            )
        }) {
            if let Err(error) = self.save_now() {
                return self.fail("save writing failed", error);
            }
        }
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let audio_started = std::time::Instant::now();
        self.audio.pump_audio();
        self.menu_audio_pump_total_ns += audio_started.elapsed().as_nanos() as u64;
        let mut drew_gameplay = false;
        if self.menu.view() == MenuView::Gameplay {
            if let Some(session) = self.gameplay.as_mut() {
                if let Err(error) = session.render(
                    frame.scene_mut(),
                    &self.font,
                    &self.localizer,
                    &self.last_input,
                ) {
                    return self.fail("gameplay rendering failed", error);
                }
                drew_gameplay = true;
            }
        }
        let reused_menu = !drew_gameplay
            && !self.audio.audio_overlay_enabled()
            && self.reuse_menu_mesh(frame.scene());
        if reused_menu {
            let cache = self.menu_mesh_cache.as_ref().unwrap();
            frame.scene_mut().clear = cache.scene.clear;
            frame.use_cached_mesh(Rc::clone(&cache.mesh));
        }
        if !drew_gameplay && !reused_menu {
            let started = std::time::Instant::now();
            let result = draw_menu(
                frame.scene_mut(),
                &self.font,
                &self.localizer,
                &self.menu,
                &self.inventory,
            );
            self.menu_scene_builds += 1;
            self.menu_scene_build_total_ns += started.elapsed().as_nanos() as u64;
            if let Err(error) = result {
                return self.fail("menu rendering failed", error);
            }
        }
        self.audio.draw_audio_overlay(&self.font, frame.scene_mut());
        if !drew_gameplay && !reused_menu {
            match self.cached_menu_mesh(frame.scene()) {
                Ok((mesh, _)) => {
                    frame.use_cached_mesh(mesh);
                    self.menu_visual_dirty = false;
                }
                Err(error) => return self.fail("menu tessellation failed", error),
            }
        }
        #[cfg(debug_assertions)]
        if let Some(label) = self.pending_screenshot.take() {
            if self.screenshot_smoke_ticks > 0 {
                self.screenshot_smoke_written = true;
            }
            frame.request_screenshot(&label);
        }
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if matches!(event, PlatformEvent::Created | PlatformEvent::Resumed) {
            self.audio.window_ready();
        }
        #[cfg(debug_assertions)]
        if event == PlatformEvent::FramePresented && self.screenshot_smoke_written {
            return WindowAction::Exit;
        }
        match event {
            PlatformEvent::CloseRequested => match self.save_now() {
                Ok(()) => WindowAction::Exit,
                Err(error) => self.fail("save writing failed", error),
            },
            _ => WindowAction::Continue,
        }
    }
}

fn screenshot_directory_from_args() -> Result<Option<PathBuf>, ApplicationError> {
    if !cfg!(debug_assertions) || std::env::args().any(|argument| argument == "--no-diagnostics") {
        return Ok(None);
    }
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(index) = arguments
        .iter()
        .position(|argument| argument == "--screenshot-dir")
    {
        let directory = arguments
            .get(index + 1)
            .ok_or_else(|| ApplicationError("--screenshot-dir requires a directory".to_owned()))?;
        return Ok(Some(PathBuf::from(directory)));
    }
    Ok(Some(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots"),
    ))
}

pub fn run() -> Result<(), ApplicationError> {
    crate::content::audio_resources::validate_embedded_audio_resources().map_err(|errors| {
        ApplicationError(format!("embedded audio validation: {}", errors.join("; ")))
    })?;
    let application = NomatodApplication::new()?;
    let failure = Rc::clone(&application.failure);
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: "Nomatod".to_owned(),
                ..WindowConfig::default()
            },
            clock: FixedClockConfig {
                max_steps_per_frame: 1,
                ..FixedClockConfig::default()
            },
            screenshot_directory: screenshot_directory_from_args()?,
        },
        application,
    )
    .map_err(|error| ApplicationError(error.to_string()))?;
    if let Some(error) = failure.borrow_mut().take() {
        Err(ApplicationError(error))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use syringa_p::app::WindowSize;
    use syringa_p::graphics::Color;
    use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
    use syringa_p::input::{GamepadButton, GamepadId, Input, Key};
    use syringa_p::physics::{Aabb, Vec2 as PhysicsVec2};

    use crate::artifacts::ArtifactSlot;
    use crate::campaign_music::MusicCue;
    use crate::combat::{DamageSource, EntityId, Team};
    use crate::content::{Id, OperatorRole};
    use crate::controls::Action;
    use crate::health::{ContactDamage, DeathCause, PlayerLife};
    use crate::inventory::InventoryPhase;
    use crate::menu::MenuView;
    use crate::results::ResultKind;
    use crate::vertical_slice::VerticalSliceEvent;

    use super::*;

    fn test_application() -> NomatodApplication {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = PathBuf::from(format!("target/verification/application-save-{id}"));
        let _ = fs::remove_dir_all(&root);
        NomatodApplication::with_save_store(SaveStore::new(root)).unwrap()
    }

    fn window_state() -> WindowState {
        WindowState {
            size: WindowSize::new(1280, 720),
            focused: true,
            suspended: false,
            close_requested: false,
        }
    }

    fn update(
        application: &mut NomatodApplication,
        input: &mut Input,
        tick: &mut u64,
    ) -> WindowAction {
        *tick += 1;
        application.update(Tick(*tick), &input.snapshot())
    }

    fn tap_key(application: &mut NomatodApplication, input: &mut Input, tick: &mut u64, key: Key) {
        input.set_key(key, true);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
        input.set_key(key, false);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
    }

    fn tap_button(
        application: &mut NomatodApplication,
        input: &mut Input,
        tick: &mut u64,
        id: GamepadId,
        button: GamepadButton,
    ) {
        input.set_gamepad_button(id, button, true);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
        input.set_gamepad_button(id, button, false);
        assert_eq!(update(application, input, tick), WindowAction::Continue);
    }

    fn state(application: &NomatodApplication) -> CampaignState {
        application.menu.screens().flow().state()
    }

    fn result_model(application: &NomatodApplication, kind: ResultKind) -> ResultModel {
        let (title, detail) = match kind {
            ResultKind::Death(_) => ("ui.death.title", "ui.death.damage"),
            ResultKind::Evacuation => ("ui.results.title", "ui.results.evacuated"),
            ResultKind::CampaignComplete => (
                "ui.campaign_complete.title",
                "ui.results.campaign_complete_detail",
            ),
        };
        ResultModel {
            kind,
            title: title.to_owned(),
            detail: detail.to_owned(),
            attempt: 1,
            operator: application.inventory.active_operator().clone(),
            artifacts: Vec::new(),
        }
    }

    fn focused_artifact(application: &NomatodApplication) -> Id {
        application
            .menu
            .arsenal()
            .unwrap()
            .model(&application.inventory)
            .unwrap()
            .items
            .into_iter()
            .find(|item| item.focused)
            .unwrap()
            .id
    }

    #[test]
    fn application_starts_at_main_menu_with_embedded_campaign() {
        let application = test_application();
        assert_eq!(application.menu.view(), MenuView::MainMenu);
        assert_eq!(
            application.menu.screens().flow().state(),
            CampaignState::MainMenu
        );
        assert_eq!(application.menu.screens().visible_level_items().len(), 5);
        assert_eq!(
            application
                .menu
                .screens()
                .operator_cards(&application.inventory)
                .unwrap()
                .len(),
            6
        );
    }

    #[test]
    fn ticks_and_presented_frames_do_not_request_exit() {
        let mut application = test_application();
        assert_eq!(
            application.update(Tick(1), &InputSnapshot::default()),
            WindowAction::Continue
        );
        assert_eq!(
            application.event(PlatformEvent::FramePresented, &window_state()),
            WindowAction::Continue
        );
    }

    #[test]
    fn keyboard_input_navigates_campaign_pause_and_back() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        for _ in 0..5 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::Briefing);
        assert_eq!(application.inventory.active_operator().0, "operator.rin");
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::Playing);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Paused);
        assert_eq!(application.menu.view(), MenuView::Pause);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Playing);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(state(&application), CampaignState::MainMenu);
    }

    #[test]
    fn gamepad_input_preserves_selection_across_hotplug() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(9);
        input.connect_gamepad(first);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::DPadRight,
            );
        }
        assert_eq!(
            application.menu.screens().flow().selected_operator_index(),
            2
        );
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(10);
        input.connect_gamepad(second);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::DPadRight,
        );
        assert_eq!(
            application.menu.screens().flow().selected_operator_index(),
            3
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert_eq!(state(&application), CampaignState::Briefing);
        assert_eq!(application.inventory.active_operator().0, "operator.jae");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::Start,
        );
        assert_eq!(state(&application), CampaignState::Paused);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::Playing);
    }

    #[test]
    fn every_operator_uses_unique_combat_mechanics() {
        let roles = [
            OperatorRole::Marksman,
            OperatorRole::Mage,
            OperatorRole::Bombardier,
            OperatorRole::Fighter,
            OperatorRole::Roboticist,
            OperatorRole::General,
        ];
        for (index, role) in roles.into_iter().enumerate() {
            let mut application = test_application();
            let mut input = Input::new();
            let mut tick = 0;
            for _ in 0..2 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            for _ in 0..index {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
            }
            for _ in 0..2 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            assert_eq!(state(&application), CampaignState::Playing);
            match index {
                0 => {
                    input.set_key(Key::K, true);
                    for _ in 0..15 {
                        assert_eq!(
                            update(&mut application, &mut input, &mut tick),
                            WindowAction::Continue
                        );
                    }
                    input.set_key(Key::K, false);
                    assert_eq!(
                        update(&mut application, &mut input, &mut tick),
                        WindowAction::Continue
                    );
                }
                4 => {
                    let id = GamepadId(51);
                    input.connect_gamepad(id);
                    input.set_gamepad_button(id, GamepadButton::North, true);
                    assert_eq!(
                        update(&mut application, &mut input, &mut tick),
                        WindowAction::Continue
                    );
                }
                _ => {
                    input.set_key(Key::K, true);
                    assert_eq!(
                        update(&mut application, &mut input, &mut tick),
                        WindowAction::Continue
                    );
                }
            }
            assert!(
                application
                    .gameplay
                    .as_ref()
                    .unwrap()
                    .room()
                    .events()
                    .contains(&VerticalSliceEvent::SpecialUsed(role)),
                "operator {role:?} did not use special mechanic"
            );
            if index != 0 {
                if index == 4 {
                    input.set_gamepad_button(GamepadId(51), GamepadButton::North, false);
                } else {
                    input.set_key(Key::K, false);
                }
                assert_eq!(
                    update(&mut application, &mut input, &mut tick),
                    WindowAction::Continue
                );
            }
            if role == OperatorRole::Fighter {
                input.set_key(Key::J, true);
                assert_eq!(
                    update(&mut application, &mut input, &mut tick),
                    WindowAction::Continue
                );
                assert!(
                    application
                        .gameplay
                        .as_ref()
                        .unwrap()
                        .room()
                        .events()
                        .contains(&VerticalSliceEvent::ShotFired)
                );
            }
            assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        }
    }

    #[test]
    fn weapon_switching_changes_real_shots_with_keyboard_and_gamepad() {
        let mut application = test_application();
        application
            .inventory
            .unlock_artifact(&Id("artifact.needle_carbine".to_owned()))
            .unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        let source = DamageSource {
            entity: EntityId(1),
            team: Team::Player,
        };
        let initial = application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .inventory_mut()
            .tick_active(true, source)
            .unwrap()
            .remove(0);
        tap_key(&mut application, &mut input, &mut tick, Key::L);
        assert_eq!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .inventory()
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon]
                .0,
            "artifact.ivo_hive"
        );
        let changed = application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .inventory_mut()
            .tick_active(true, source)
            .unwrap()
            .remove(0);
        assert_ne!(initial.damage, changed.damage);
        tap_key(&mut application, &mut input, &mut tick, Key::I);
        assert_eq!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .inventory()
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon]
                .0,
            "artifact.arden_rifle"
        );
        let restored = application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .inventory_mut()
            .tick_active(true, source)
            .unwrap()
            .remove(0);
        assert_eq!(initial.damage, restored.damage);

        let id = GamepadId(41);
        input.connect_gamepad(id);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            id,
            GamepadButton::RightShoulder,
        );
        assert_eq!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .inventory()
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon]
                .0,
            "artifact.ivo_hive"
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            id,
            GamepadButton::LeftShoulder,
        );
        assert_eq!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .inventory()
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots[&ArtifactSlot::Weapon]
                .0,
            "artifact.arden_rifle"
        );
    }

    #[test]
    fn gameplay_accepts_movement_jump_fire_pause_and_evacuation_input() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        let initial = application.gameplay.as_ref().unwrap().room().player_body();
        input.set_key(Key::ArrowRight, true);
        for _ in 0..30 {
            assert_eq!(
                update(&mut application, &mut input, &mut tick),
                WindowAction::Continue
            );
        }
        input.set_key(Key::ArrowRight, false);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        assert!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .player_body()
                .min
                .x
                > initial.min.x
        );
        let ground = application
            .gameplay
            .as_ref()
            .unwrap()
            .room()
            .player_body()
            .min
            .y;
        tap_key(&mut application, &mut input, &mut tick, Key::Space);
        assert!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .player_body()
                .min
                .y
                > ground
        );
        input.set_key(Key::J, true);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        assert!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .events()
                .contains(&VerticalSliceEvent::ShotFired)
        );
        input.set_key(Key::J, false);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        let paused = application.gameplay.as_ref().unwrap().room().player_body();
        input.set_key(Key::ArrowRight, true);
        for _ in 0..5 {
            assert_eq!(
                update(&mut application, &mut input, &mut tick),
                WindowAction::Continue
            );
        }
        assert_eq!(
            application.gameplay.as_ref().unwrap().room().player_body(),
            paused
        );
        input.set_key(Key::ArrowRight, false);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(state(&application), CampaignState::Results);
        assert_eq!(
            application.menu.result().unwrap().model().kind,
            ResultKind::Evacuation
        );
        assert_eq!(application.menu.screens().flow().unlocked_levels(), 2);
    }

    #[test]
    fn gameplay_death_and_retry_use_real_session_state() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: PhysicsVec2::ZERO,
                },
                0.0,
            );
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        assert_eq!(state(&application), CampaignState::Dead);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::Playing);
        let session = application.gameplay.as_ref().unwrap().room().session();
        assert_eq!(session.attempts, 2);
        assert_eq!(session.life, PlayerLife::Alive);
    }

    #[test]
    fn level2_runs_retries_and_evacuates_through_campaign_session() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        application
            .show_result(result_model(&application, ResultKind::Evacuation))
            .unwrap();
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        for _ in 0..3 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        assert_eq!(state(&application), CampaignState::Playing);
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome2");
        assert!(room.biome2().is_some());
        for _ in 0..3 {
            assert_eq!(
                update(&mut application, &mut input, &mut tick),
                WindowAction::Continue
            );
        }
        assert!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .biome2()
                .unwrap()
                .ticks()
                > 0
        );
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: PhysicsVec2::ZERO,
                },
                0.0,
            );
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome2");
        assert_eq!(room.biome2().unwrap().ticks(), 1);
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(state(&application), CampaignState::Results);
        assert_eq!(
            application.menu.result().unwrap().model().kind,
            ResultKind::Evacuation
        );
    }

    #[test]
    fn level3_runs_retries_and_evacuates_through_campaign_session() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..3 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            for _ in 0..3 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            if level < 2 {
                application
                    .show_result(result_model(&application, ResultKind::Evacuation))
                    .unwrap();
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
        }
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome3");
        assert!(room.biome3().is_some());
        for _ in 0..3 {
            assert_eq!(
                update(&mut application, &mut input, &mut tick),
                WindowAction::Continue
            );
        }
        assert!(
            application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .biome3()
                .unwrap()
                .ticks()
                > 0
        );
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: PhysicsVec2::ZERO,
                },
                0.0,
            );
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome3");
        assert_eq!(room.biome3().unwrap().ticks(), 1);
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(state(&application), CampaignState::Results);
        assert_eq!(
            application.menu.result().unwrap().model().kind,
            ResultKind::Evacuation
        );
    }

    #[test]
    fn level4_runs_retries_and_evacuates_through_campaign_session() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..4 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            for _ in 0..3 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            if level < 3 {
                application
                    .show_result(result_model(&application, ResultKind::Evacuation))
                    .unwrap();
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
        }
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome4");
        assert!(room.biome4().is_some());
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: PhysicsVec2::ZERO,
                },
                0.0,
            );
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome4");
        assert_eq!(room.biome4().unwrap().ticks(), 1);
        assert_eq!(
            room.biome4()
                .unwrap()
                .boss()
                .unwrap()
                .actor()
                .ai()
                .health()
                .current,
            320
        );
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(state(&application), CampaignState::Results);
        assert_eq!(
            application.menu.result().unwrap().model().kind,
            ResultKind::Evacuation
        );
        assert!(
            !application
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .biome4()
                .unwrap()
                .boss()
                .unwrap()
                .defeated()
        );
    }

    #[test]
    fn level5_runs_retries_and_finishes_campaign() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..5 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            for _ in 0..3 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            if level < 4 {
                application
                    .show_result(result_model(&application, ResultKind::Evacuation))
                    .unwrap();
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
        }
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome5");
        assert!(room.biome5().is_some());
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .apply_contact_damage(
                ContactDamage {
                    amount: 1_000,
                    knockback: PhysicsVec2::ZERO,
                },
                0.0,
            );
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        let room = application.gameplay.as_ref().unwrap().room();
        assert_eq!(room.level().id.0, "level.biome5");
        assert_eq!(room.biome5().unwrap().ticks(), 1);
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(state(&application), CampaignState::Results);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::CampaignComplete);
        assert_eq!(
            application.menu.result().unwrap().model().kind,
            ResultKind::CampaignComplete
        );
    }

    #[test]
    fn gameplay_renderer_produces_valid_meshes_without_changing_simulation() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..5 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            for _ in 0..3 {
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
            for viewport in [
                VectorPoint::new(1280.0, 720.0),
                VectorPoint::new(900.0, 600.0),
            ] {
                let mut scene = Scene::new(
                    Color::rgba(0.0, 0.0, 0.0, 1.0),
                    Camera2 {
                        center: VectorPoint::default(),
                        viewport,
                        world_height: 12.0,
                    },
                );
                let before = application
                    .gameplay
                    .as_ref()
                    .unwrap()
                    .room()
                    .session()
                    .runtime
                    .tick;
                application
                    .gameplay
                    .as_mut()
                    .unwrap()
                    .render(
                        &mut scene,
                        &application.font,
                        &application.localizer,
                        &application.last_input,
                    )
                    .unwrap();
                let mesh = scene.tessellate().unwrap();
                assert!(
                    !mesh.indices.is_empty(),
                    "empty gameplay mesh on level {level}"
                );
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
                );
                assert_eq!(
                    application
                        .gameplay
                        .as_ref()
                        .unwrap()
                        .room()
                        .session()
                        .runtime
                        .tick,
                    before
                );
            }
            if level < 4 {
                application
                    .show_result(result_model(&application, ResultKind::Evacuation))
                    .unwrap();
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            }
        }
    }

    #[test]
    fn menu_audio_advances_without_gameplay() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..60 {
            assert_eq!(
                update(&mut application, &mut input, &mut tick),
                WindowAction::Continue
            );
        }
        let rendered = application.audio.music_total_samples();
        if application.audio.has_native_output() {
            assert!(
                rendered >= u64::from(application.audio.sample_rate()) / 5,
                "menu pump rendered {rendered} frames without reaching the 200 ms watermark"
            );
            assert_eq!(application.audio.pump_queue_errors(), 0);
        } else {
            assert_eq!(rendered, u64::from(application.audio.sample_rate()));
        }
    }

    #[test]
    fn gameplay_events_produce_finite_audio_and_pause_resume() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        input.set_key(Key::J, true);
        let triggered_before = application.audio.sfx_stats().triggered;
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        if application.audio.has_native_output() {
            application.audio.refresh_native_snapshot().unwrap();
        }
        assert_eq!(
            application.audio.sfx_stats().triggered,
            triggered_before + 1,
            "one shot must produce one role-specific SFX"
        );
        input.set_key(Key::J, false);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let mut samples = [0.0_f32; 4_096];
        application.audio.render_audio(&mut samples);
        assert!(samples.iter().all(|sample| sample.is_finite()));
        assert!(samples.iter().any(|sample| sample.abs() > 0.0001));
        assert_eq!(application.audio.stream_errors(), 0);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert!(application.audio.is_paused());
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert!(!application.audio.is_paused());
        application
            .gameplay
            .as_mut()
            .unwrap()
            .room_mut()
            .session_mut()
            .movement
            .character
            .body = Aabb::new(PhysicsVec2::new(21.1, 1.0), PhysicsVec2::new(21.95, 2.9));
        tap_key(&mut application, &mut input, &mut tick, Key::E);
        assert_eq!(
            application.audio.pending_music_cue(),
            Some(MusicCue::Evacuation)
        );
        assert_eq!(application.audio.stream_errors(), 0);
    }

    #[test]
    fn gameplay_renderer_keeps_operator_inside_camera_view() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1280.0, 720.0),
                world_height: 12.0,
            },
        );
        application
            .gameplay
            .as_mut()
            .unwrap()
            .render(
                &mut scene,
                &application.font,
                &application.localizer,
                &application.last_input,
            )
            .unwrap();
        let mesh = scene.tessellate().unwrap();
        let candidates: Vec<_> = mesh
            .vertices
            .iter()
            .filter(|vertex| {
                vertex.color[0] > 0.8
                    && vertex.color[1] > 0.65
                    && vertex.color[1] < 0.8
                    && vertex.color[2] < 0.5
            })
            .collect();
        let half_height = scene.camera.world_height * 0.5;
        let half_width = half_height * scene.camera.viewport.x / scene.camera.viewport.y;
        assert!(
            candidates.iter().any(|vertex| {
                (vertex.position[0] - scene.camera.center.x).abs() <= half_width
                    && (vertex.position[1] - scene.camera.center.y).abs() <= half_height
            }),
            "operator is outside the camera view: {candidates:?}"
        );
    }

    #[test]
    fn gameplay_result_depends_on_updates_not_wall_clock_tick_numbers() {
        let mut first = test_application();
        let mut second = test_application();
        let mut first_input = Input::new();
        let mut second_input = Input::new();
        let mut first_tick = 0;
        let mut second_tick = 0;
        for _ in 0..4 {
            tap_key(&mut first, &mut first_input, &mut first_tick, Key::Enter);
            tap_key(&mut second, &mut second_input, &mut second_tick, Key::Enter);
        }
        first_input.set_key(Key::ArrowRight, true);
        second_input.set_key(Key::ArrowRight, true);
        for step in 0..60 {
            assert_eq!(
                first.update(Tick(step), &first_input.snapshot()),
                WindowAction::Continue
            );
            assert_eq!(
                second.update(Tick(10_000 + step * 17), &second_input.snapshot()),
                WindowAction::Continue
            );
        }
        assert_eq!(
            first.gameplay.as_ref().unwrap().room().player_body(),
            second.gameplay.as_ref().unwrap().room().player_body()
        );
        assert_eq!(
            first
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .session()
                .runtime
                .tick,
            second
                .gameplay
                .as_ref()
                .unwrap()
                .room()
                .session()
                .runtime
                .tick
        );
    }

    #[test]
    fn gamepad_death_results_support_hotplug_retry_and_return() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(31);
        input.connect_gamepad(first);
        for _ in 0..4 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        application
            .show_result(result_model(
                &application,
                ResultKind::Death(DeathCause::Damage),
            ))
            .unwrap();
        assert_eq!(state(&application), CampaignState::Dead);
        assert_eq!(application.menu.view(), MenuView::Results);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::DPadDown,
        );
        assert_eq!(application.menu.result().unwrap().focused_item(), "return");
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(32);
        input.connect_gamepad(second);
        assert_eq!(application.menu.result().unwrap().focused_item(), "return");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::DPadUp,
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert_eq!(state(&application), CampaignState::Playing);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        application
            .show_result(result_model(
                &application,
                ResultKind::Death(DeathCause::Damage),
            ))
            .unwrap();
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        assert_eq!(application.inventory.phase(), InventoryPhase::BetweenLevels);
    }

    #[test]
    fn evacuation_results_complete_full_campaign_ui_route() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for level in 0..5 {
            if level > 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
            }
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            assert_eq!(state(&application), CampaignState::Playing);
            if level == 0 {
                tap_key(&mut application, &mut input, &mut tick, Key::Escape);
                for _ in 0..2 {
                    tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
                }
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
                assert_eq!(application.menu.view(), MenuView::Settings);
                tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
                tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
                tap_key(&mut application, &mut input, &mut tick, Key::Enter);
                assert_eq!(application.menu.view(), MenuView::Equipment);
                tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
                tap_key(&mut application, &mut input, &mut tick, Key::Escape);
            }
            application
                .show_result(result_model(&application, ResultKind::Evacuation))
                .unwrap();
            assert_eq!(application.menu.view(), MenuView::Results);
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
            if level < 4 {
                assert_eq!(state(&application), CampaignState::LevelSelect);
            } else {
                assert_eq!(state(&application), CampaignState::CampaignComplete);
                assert_eq!(
                    application.menu.result().unwrap().model().kind,
                    ResultKind::CampaignComplete
                );
            }
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(state(&application), CampaignState::LevelSelect);
        assert_eq!(application.menu.screens().flow().completed_levels(), 5);
        assert!(
            application
                .menu
                .screens()
                .visible_level_items()
                .iter()
                .all(|level| level.completed)
        );
    }

    #[test]
    fn settings_update_live_preferences_and_controls() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        let original_volume = application.settings.preferences.music_volume;
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(application.menu.view(), MenuView::Settings);
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        assert_ne!(
            application.settings.preferences.music_volume,
            original_volume
        );
        for _ in 0..17 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(
            application.menu.settings_menu().unwrap().capturing(),
            Some(Action::Confirm)
        );
        tap_key(&mut application, &mut input, &mut tick, Key::O);
        assert!(
            application.settings.controls.bindings[&Action::Confirm]
                .keyboard
                .contains(&Key::O)
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(application.menu.view(), MenuView::MainMenu);
        tap_key(&mut application, &mut input, &mut tick, Key::O);
        assert_eq!(application.menu.view(), MenuView::Settings);
    }

    #[test]
    fn gamepad_equipment_survives_hotplug_between_levels() {
        let mut application = test_application();
        application
            .inventory
            .unlock_artifact(&Id("artifact.needle_carbine".to_owned()))
            .unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        let first = GamepadId(21);
        input.connect_gamepad(first);
        for _ in 0..2 {
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                first,
                GamepadButton::South,
            );
        }
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::North,
        );
        assert_eq!(state(&application), CampaignState::Equipment);
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            first,
            GamepadButton::DPadRight,
        );
        let focused = focused_artifact(&application);
        input.disconnect_gamepad(first);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Continue
        );
        let second = GamepadId(22);
        input.connect_gamepad(second);
        assert_eq!(focused_artifact(&application), focused);
        for _ in 0..application.inventory.arsenal().len() {
            if focused_artifact(&application).0 == "artifact.needle_carbine" {
                break;
            }
            tap_button(
                &mut application,
                &mut input,
                &mut tick,
                second,
                GamepadButton::DPadDown,
            );
        }
        assert_eq!(focused_artifact(&application).0, "artifact.needle_carbine");
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::South,
        );
        assert!(
            application
                .inventory
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots
                .values()
                .any(|artifact| artifact.0 == "artifact.needle_carbine")
        );
        tap_button(
            &mut application,
            &mut input,
            &mut tick,
            second,
            GamepadButton::East,
        );
        assert_eq!(state(&application), CampaignState::OperatorSelect);
        assert!(application.menu.arsenal().is_none());
    }

    #[test]
    fn pause_equipment_changes_only_active_operator_during_attempt() {
        let mut application = test_application();
        application
            .inventory
            .unlock_artifact(&Id("artifact.needle_carbine".to_owned()))
            .unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..4 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        assert_eq!(state(&application), CampaignState::Playing);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        for _ in 0..3 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(application.menu.view(), MenuView::Equipment);
        let model = application
            .menu
            .arsenal()
            .unwrap()
            .model(&application.inventory)
            .unwrap();
        assert_eq!(model.phase, InventoryPhase::InLevel);
        assert!(model.operators.iter().all(|operator| !operator.enabled));
        tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        for _ in 0..application.inventory.arsenal().len() {
            if focused_artifact(&application).0 == "artifact.needle_carbine" {
                break;
            }
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert!(
            application
                .inventory
                .loadout(&Id("operator.arden".to_owned()))
                .unwrap()
                .slots
                .values()
                .any(|artifact| artifact.0 == "artifact.needle_carbine")
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Backspace);
        assert_eq!(application.menu.view(), MenuView::Pause);
        assert_eq!(application.inventory.phase(), InventoryPhase::InLevel);
        assert_eq!(
            application
                .menu
                .screens()
                .flow()
                .attempt_operator()
                .unwrap()
                .0,
            "operator.arden"
        );
        tap_key(&mut application, &mut input, &mut tick, Key::Escape);
        assert_eq!(state(&application), CampaignState::Playing);
    }

    #[test]
    fn quit_menu_item_requests_exit() {
        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        for _ in 0..2 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowDown);
        }
        input.set_key(Key::Enter, true);
        assert_eq!(
            update(&mut application, &mut input, &mut tick),
            WindowAction::Exit
        );
    }

    #[test]
    fn save_reopens_progress_and_recovers_corrupt_primary() {
        let root = PathBuf::from("target/verification/application-persistence");
        let _ = fs::remove_dir_all(&root);
        let store = SaveStore::new(&root);
        let mut application = NomatodApplication::with_save_store(store.clone()).unwrap();
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        for _ in 0..5 {
            tap_key(&mut application, &mut input, &mut tick, Key::ArrowRight);
        }
        for _ in 0..2 {
            tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        }
        application
            .show_result(result_model(&application, ResultKind::Evacuation))
            .unwrap();
        application.settings.preferences.music_volume = 0.25;
        application.save_now().unwrap();

        let reopened = NomatodApplication::with_save_store(store.clone()).unwrap();
        assert_eq!(reopened.menu.screens().flow().unlocked_levels(), 2);
        assert_eq!(
            reopened.save_data.active_operator.as_ref().unwrap().0,
            "operator.rin"
        );
        assert_eq!(reopened.menu.screens().flow().selected_operator_index(), 5);
        assert_eq!(reopened.inventory.active_operator().0, "operator.rin");
        assert_eq!(reopened.settings.preferences.music_volume, 0.25);
        assert_eq!(reopened.inventory.loadouts().count(), 6);
        fs::write(store.save_path(), b"corrupted").unwrap();
        let recovered = NomatodApplication::with_save_store(store.clone()).unwrap();
        assert_eq!(recovered.menu.screens().flow().unlocked_levels(), 2);
        assert_eq!(recovered.inventory.active_operator().0, "operator.rin");
        assert_eq!(recovered.settings.preferences.music_volume, 0.25);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn close_requested_exits() {
        let mut application = test_application();
        assert_eq!(
            application.event(PlatformEvent::CloseRequested, &window_state()),
            WindowAction::Exit
        );
    }

    #[test]
    fn f3_and_f4_keys_toggle_audio_overlay_and_recording_mode() {
        use syringa_p::audio::OverlayMode;

        let mut application = test_application();
        let mut input = Input::new();
        let mut tick = 0;
        assert!(!application.audio.audio_overlay_enabled());
        tap_key(&mut application, &mut input, &mut tick, Key::F3);
        assert!(application.audio.audio_overlay_enabled());
        assert_eq!(application.audio.audio_overlay_mode(), OverlayMode::Live);
        tap_key(&mut application, &mut input, &mut tick, Key::F4);
        assert_eq!(
            application.audio.audio_overlay_mode(),
            OverlayMode::Recording
        );

        for _ in 0..40 {
            update(&mut application, &mut input, &mut tick);
        }
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1280.0, 720.0),
                world_height: 12.0,
            },
        );
        let summary = application
            .audio
            .draw_audio_overlay(&application.font, &mut scene);
        assert_eq!(summary.sections_drawn, 9);
        assert!(scene.commands.len() > 1000);

        tap_key(&mut application, &mut input, &mut tick, Key::F3);
        assert!(!application.audio.audio_overlay_enabled());
    }

    #[test]
    fn operator_menu_draw_and_tessellation_cost_is_measurable() {
        fn measure(
            application: &mut NomatodApplication,
        ) -> (std::time::Duration, usize, usize, usize) {
            let started = std::time::Instant::now();
            let mut commands = 0;
            let mut vertices = 0;
            let mut cache_hits = 0;
            for _ in 0..32 {
                let mut scene = Scene::new(
                    Color::rgba(0.0, 0.0, 0.0, 1.0),
                    Camera2 {
                        center: VectorPoint::default(),
                        viewport: VectorPoint::new(1920.0, 1080.0),
                        world_height: 12.0,
                    },
                );
                draw_menu(
                    &mut scene,
                    &application.font,
                    &application.localizer,
                    &application.menu,
                    &application.inventory,
                )
                .unwrap();
                let (mesh, reused) = application.cached_menu_mesh(&scene).unwrap();
                cache_hits += usize::from(reused);
                commands = scene.commands.len();
                vertices = mesh.vertices.len();
            }
            (started.elapsed(), commands, vertices, cache_hits)
        }

        let mut application = test_application();
        let (main_time, main_commands, main_vertices, main_hits) = measure(&mut application);
        let mut input = Input::new();
        let mut tick = 0;
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        tap_key(&mut application, &mut input, &mut tick, Key::Enter);
        assert_eq!(
            application.menu.screens().flow().state(),
            CampaignState::OperatorSelect
        );
        let (operator_time, operator_commands, operator_vertices, operator_hits) =
            measure(&mut application);
        println!(
            "menu draw+tessellate: main={:?}/{} commands/{} vertices/{} hits, operators={:?}/{} commands/{} vertices/{} hits",
            main_time,
            main_commands,
            main_vertices,
            main_hits,
            operator_time,
            operator_commands,
            operator_vertices,
            operator_hits
        );
        assert!(operator_commands > 0 && operator_vertices > 0);
        assert_eq!(operator_hits, 31);
    }

    #[test]
    fn unchanged_menu_reuses_whole_frame_without_scene_or_glyph_work() {
        let mut application = test_application();
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1920.0, 1080.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        draw_menu(
            &mut scene,
            &application.font,
            &application.localizer,
            &application.menu,
            &application.inventory,
        )
        .unwrap();
        application.cached_menu_mesh(&scene).unwrap();
        application.menu_visual_dirty = false;
        let glyphs_before = application.font.glyph_cache_stats();

        let idle = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        assert!(application.reuse_menu_mesh(&idle));
        assert_eq!(application.font.glyph_cache_stats(), glyphs_before);
        assert_eq!(application.menu_reused_frames, 1);
        assert_eq!(application.menu_scene_builds, 0);

        application.menu_visual_dirty = true;
        assert!(!application.reuse_menu_mesh(&idle));
        application.menu_visual_dirty = false;
        let resized = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                viewport: VectorPoint::new(1280.0, 720.0),
                ..camera
            },
        );
        assert!(!application.reuse_menu_mesh(&resized));
    }
}
