use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};
use syringa_p::audio::{AudioError, AudioOutput, StereoMixer};
use syringa_p::graphics::camera::GameCamera;
use syringa_p::graphics::effects::ScreenEffects;
use syringa_p::graphics::vector::Scene;
use syringa_p::input::{ButtonState, GamepadButton, InputSnapshot, Key};
use syringa_p::particles::ParticleSystem;

use crate::controls::{
    Action, BindingError, ConflictPolicy, ControlError, ControlSettings, InputControl,
};
use crate::localization::{LocalizationError, Localizer};
use crate::save::{SaveData, SaveError, SaveStore};
use crate::ui_navigation::{MenuItem, MenuList};

const KEYS: [Key; 43] = [
    Key::W,
    Key::A,
    Key::S,
    Key::D,
    Key::Q,
    Key::E,
    Key::R,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::O,
    Key::P,
    Key::T,
    Key::U,
    Key::Y,
    Key::Z,
    Key::X,
    Key::C,
    Key::V,
    Key::B,
    Key::N,
    Key::M,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Space,
    Key::Enter,
    Key::Escape,
    Key::Backspace,
    Key::Tab,
    Key::ShiftLeft,
    Key::ControlLeft,
    Key::Digit1,
    Key::Digit2,
    Key::Digit3,
    Key::Digit4,
    Key::Digit5,
    Key::Digit6,
];
const GAMEPAD_BUTTONS: [GamepadButton; 16] = [
    GamepadButton::South,
    GamepadButton::East,
    GamepadButton::West,
    GamepadButton::North,
    GamepadButton::Start,
    GamepadButton::Select,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
    GamepadButton::DPadLeft,
    GamepadButton::DPadRight,
    GamepadButton::LeftShoulder,
    GamepadButton::RightShoulder,
    GamepadButton::LeftThumb,
    GamepadButton::RightThumb,
    GamepadButton::LeftTrigger,
    GamepadButton::RightTrigger,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectQuality {
    Low,
    Medium,
    High,
}

impl EffectQuality {
    fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    fn previous(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::Medium => Self::Low,
            Self::High => Self::Medium,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub effect_quality: EffectQuality,
    pub effect_intensity: f32,
    pub camera_shake: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            music_volume: 0.7,
            sfx_volume: 0.75,
            effect_quality: EffectQuality::High,
            effect_intensity: 1.0,
            camera_shake: true,
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("music_volume", self.music_volume),
            ("sfx_volume", self.sfx_volume),
            ("effect_intensity", self.effect_intensity),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("preferences.{name} must be between 0 and 1"));
            }
        }
        Ok(())
    }

    fn screen_effects(&self) -> ScreenEffects {
        let (glow, radius, vignette) = match self.effect_quality {
            EffectQuality::Low => (0.0, 0.0, 0.0),
            EffectQuality::Medium => (0.4, 3.0, 0.15),
            EffectQuality::High => (0.75, 6.0, 0.25),
        };
        ScreenEffects {
            enabled: self.effect_quality != EffectQuality::Low && self.effect_intensity > 0.0,
            glow_intensity: glow * self.effect_intensity,
            glow_radius_pixels: radius,
            saturation: 1.0,
            vignette: vignette * self.effect_intensity,
        }
        .sanitized()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameSettings {
    pub preferences: Preferences,
    pub language: String,
    pub controls: ControlSettings,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            preferences: Preferences::default(),
            language: "en".to_owned(),
            controls: ControlSettings::default(),
        }
    }
}

#[derive(Debug)]
pub enum SettingsError {
    Invalid(String),
    Controls(Vec<ControlError>),
    Localization(LocalizationError),
    Audio(AudioError),
    Save(SaveError),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => formatter.write_str(message),
            Self::Controls(errors) => write!(formatter, "invalid controls: {errors:?}"),
            Self::Localization(error) => write!(formatter, "{error}"),
            Self::Audio(error) => write!(formatter, "{error}"),
            Self::Save(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for SettingsError {}

impl From<LocalizationError> for SettingsError {
    fn from(error: LocalizationError) -> Self {
        Self::Localization(error)
    }
}

impl From<AudioError> for SettingsError {
    fn from(error: AudioError) -> Self {
        Self::Audio(error)
    }
}

impl From<SaveError> for SettingsError {
    fn from(error: SaveError) -> Self {
        Self::Save(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsLoad {
    pub settings: GameSettings,
    pub warning: Option<String>,
}

impl GameSettings {
    pub fn from_save(data: &SaveData) -> Self {
        Self {
            preferences: data.preferences.clone(),
            language: data.language.clone(),
            controls: data.controls.clone(),
        }
    }

    pub fn load(store: &SaveStore) -> Result<SettingsLoad, SettingsError> {
        let report = store.load()?;
        let settings = Self::from_save(&report.data);
        settings.validate()?;
        Ok(SettingsLoad {
            settings,
            warning: report.warning,
        })
    }

    pub fn save(&self, store: &SaveStore, data: &mut SaveData) -> Result<(), SettingsError> {
        self.validate()?;
        data.preferences = self.preferences.clone();
        data.language = self.language.clone();
        data.controls = self.controls.clone();
        store.save(data)?;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SettingsError> {
        self.preferences
            .validate()
            .map_err(SettingsError::Invalid)?;
        if self.language.is_empty() {
            return Err(SettingsError::Invalid(
                "language cannot be empty".to_owned(),
            ));
        }
        self.controls.validate().map_err(SettingsError::Controls)
    }

    pub fn rebind(
        &mut self,
        action: Action,
        control: InputControl,
        policy: ConflictPolicy,
    ) -> Result<(), BindingError> {
        self.controls.bind(action, control, policy).map(|_| ())
    }

    pub fn apply_mixer(&self, mixer: &mut StereoMixer) {
        mixer.set_music_volume(self.preferences.music_volume);
        mixer.set_sfx_volume(self.preferences.sfx_volume);
    }

    pub fn apply_audio_output(&self, output: &mut AudioOutput) -> Result<(), SettingsError> {
        output.set_music_volume(self.preferences.music_volume)?;
        output.set_sfx_volume(self.preferences.sfx_volume)?;
        Ok(())
    }

    pub fn apply_visuals(
        &self,
        scene: &mut Scene,
        particles: &mut ParticleSystem,
        camera: &mut GameCamera,
    ) {
        scene.effects = self.preferences.screen_effects();
        particles.set_intensity(self.preferences.effect_intensity);
        particles.set_reduced_motion(self.preferences.effect_quality == EffectQuality::Low);
        camera.set_shake_enabled(self.preferences.camera_shake);
    }

    pub fn apply_localizer(&self, localizer: &mut Localizer) -> Result<(), SettingsError> {
        localizer.set_language(&self.language)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingEntry {
    MusicVolume,
    SfxVolume,
    EffectQuality,
    EffectIntensity,
    CameraShake,
    Language,
    Rebind(Action),
    ResetDefaults,
}

impl SettingEntry {
    fn id(self) -> String {
        match self {
            Self::MusicVolume => "music_volume".to_owned(),
            Self::SfxVolume => "sfx_volume".to_owned(),
            Self::EffectQuality => "effect_quality".to_owned(),
            Self::EffectIntensity => "effect_intensity".to_owned(),
            Self::CameraShake => "camera_shake".to_owned(),
            Self::Language => "language".to_owned(),
            Self::Rebind(action) => format!("rebind.{action:?}"),
            Self::ResetDefaults => "reset_defaults".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEvent {
    Changed(SettingEntry),
    CaptureStarted(Action),
    CaptureCancelled,
    BindingChanged(Action),
    BindingRejected(BindingError),
    Reset,
}

#[derive(Debug, Clone)]
pub struct SettingsMenu {
    settings: GameSettings,
    entries: Vec<SettingEntry>,
    menu: MenuList,
    languages: Vec<String>,
    capturing: Option<Action>,
    last_error: Option<BindingError>,
}

impl SettingsMenu {
    pub fn new(settings: GameSettings, languages: Vec<String>) -> Self {
        let mut entries = vec![
            SettingEntry::MusicVolume,
            SettingEntry::SfxVolume,
            SettingEntry::EffectQuality,
            SettingEntry::EffectIntensity,
            SettingEntry::CameraShake,
            SettingEntry::Language,
        ];
        entries.extend(Action::ALL.into_iter().map(SettingEntry::Rebind));
        entries.push(SettingEntry::ResetDefaults);
        let menu = MenuList::new(
            entries
                .iter()
                .map(|entry| MenuItem::new(&entry.id()))
                .collect(),
            9,
        );
        Self {
            settings,
            entries,
            menu,
            languages,
            capturing: None,
            last_error: None,
        }
    }

    pub fn handle_input(&mut self, input: &InputSnapshot) -> Vec<SettingsEvent> {
        if let Some(action) = self.capturing {
            return self.capture(action, input);
        }
        let pressed =
            |action| self.settings.controls.action_state(action, input) == ButtonState::JustPressed;
        if pressed(Action::Up) {
            self.menu.move_previous();
        }
        if pressed(Action::Down) {
            self.menu.move_next();
        }
        let entry = self.entries[self.menu.focused_index()];
        if pressed(Action::Left) {
            return self.adjust(entry, -1);
        }
        if pressed(Action::Right) {
            return self.adjust(entry, 1);
        }
        if pressed(Action::Confirm) {
            match entry {
                SettingEntry::Rebind(action) => {
                    self.capturing = Some(action);
                    self.last_error = None;
                    return vec![SettingsEvent::CaptureStarted(action)];
                }
                SettingEntry::CameraShake
                | SettingEntry::EffectQuality
                | SettingEntry::Language => {
                    return self.adjust(entry, 1);
                }
                SettingEntry::ResetDefaults => {
                    self.settings = GameSettings::default();
                    self.last_error = None;
                    return vec![SettingsEvent::Reset];
                }
                _ => {}
            }
        }
        Vec::new()
    }

    pub fn settings(&self) -> &GameSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut GameSettings {
        &mut self.settings
    }

    pub fn entries(&self) -> &[SettingEntry] {
        &self.entries
    }

    pub fn focused_index(&self) -> usize {
        self.menu.focused_index()
    }

    pub fn visible_range(&self) -> std::ops::Range<usize> {
        self.menu.visible_range()
    }

    pub fn capturing(&self) -> Option<Action> {
        self.capturing
    }

    pub fn last_error(&self) -> Option<&BindingError> {
        self.last_error.as_ref()
    }

    fn adjust(&mut self, entry: SettingEntry, direction: i32) -> Vec<SettingsEvent> {
        match entry {
            SettingEntry::MusicVolume => {
                self.settings.preferences.music_volume =
                    adjust_unit(self.settings.preferences.music_volume, direction);
            }
            SettingEntry::SfxVolume => {
                self.settings.preferences.sfx_volume =
                    adjust_unit(self.settings.preferences.sfx_volume, direction);
            }
            SettingEntry::EffectIntensity => {
                self.settings.preferences.effect_intensity =
                    adjust_unit(self.settings.preferences.effect_intensity, direction);
            }
            SettingEntry::EffectQuality => {
                self.settings.preferences.effect_quality = if direction > 0 {
                    self.settings.preferences.effect_quality.next()
                } else {
                    self.settings.preferences.effect_quality.previous()
                };
            }
            SettingEntry::CameraShake => {
                self.settings.preferences.camera_shake = !self.settings.preferences.camera_shake;
            }
            SettingEntry::Language => {
                if !self.languages.is_empty() {
                    let current = self
                        .languages
                        .iter()
                        .position(|language| *language == self.settings.language)
                        .unwrap_or(0);
                    let next = if direction > 0 {
                        (current + 1) % self.languages.len()
                    } else if current == 0 {
                        self.languages.len() - 1
                    } else {
                        current - 1
                    };
                    self.settings.language = self.languages[next].clone();
                }
            }
            SettingEntry::Rebind(_) | SettingEntry::ResetDefaults => return Vec::new(),
        }
        self.last_error = None;
        vec![SettingsEvent::Changed(entry)]
    }

    fn capture(&mut self, action: Action, input: &InputSnapshot) -> Vec<SettingsEvent> {
        if input.key(Key::Escape) == ButtonState::JustPressed {
            self.capturing = None;
            return vec![SettingsEvent::CaptureCancelled];
        }
        let control = KEYS
            .into_iter()
            .find(|key| input.key(*key) == ButtonState::JustPressed)
            .map(InputControl::Key)
            .or_else(|| {
                GAMEPAD_BUTTONS
                    .into_iter()
                    .find(|button| input.any_gamepad_button(*button) == ButtonState::JustPressed)
                    .map(InputControl::Gamepad)
            });
        let Some(control) = control else {
            return Vec::new();
        };
        match self
            .settings
            .rebind(action, control, ConflictPolicy::Reject)
        {
            Ok(()) => {
                self.capturing = None;
                self.last_error = None;
                vec![SettingsEvent::BindingChanged(action)]
            }
            Err(error) => {
                self.last_error = Some(error.clone());
                vec![SettingsEvent::BindingRejected(error)]
            }
        }
    }
}

fn adjust_unit(value: f32, direction: i32) -> f32 {
    ((value * 10.0).round() + direction as f32).clamp(0.0, 10.0) / 10.0
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::PathBuf;

    use syringa_p::audio::{VoiceKind, VoiceSpec};
    use syringa_p::graphics::Color;
    use syringa_p::graphics::camera::CameraParameters;
    use syringa_p::graphics::vector::{Camera2, VectorPoint};
    use syringa_p::input::{GamepadId, Input};
    use syringa_p::particles::ParticleBudget;
    use syringa_p::physics::{Aabb, Vec2};

    use crate::content::{Localization, PluralRule};

    use super::*;

    fn localizer() -> Localizer {
        let mut localizer =
            Localizer::from_json_catalog(include_str!("../content/locales/en.json")).unwrap();
        localizer
            .add_catalog(Localization {
                language: "ru".to_owned(),
                plural_rule: PluralRule::Slavic,
                entries: BTreeMap::new(),
            })
            .unwrap();
        localizer
    }

    fn camera() -> GameCamera {
        GameCamera::new(
            Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(100.0, 100.0)),
            Vec2::new(800.0, 600.0),
            CameraParameters::default(),
            1,
        )
    }

    #[test]
    fn preferences_apply_to_real_audio_graphics_camera_and_language() {
        let mut settings = GameSettings::default();
        settings.preferences.music_volume = 0.25;
        settings.preferences.sfx_volume = 0.5;
        settings.preferences.effect_quality = EffectQuality::High;
        settings.preferences.effect_intensity = 0.4;
        settings.preferences.camera_shake = false;
        settings.language = "ru".to_owned();
        let mut mixer = StereoMixer::new(2, 1);
        mixer.start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 1.0, 0.0));
        mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 220.0, 1.0, 0.0));
        settings.apply_mixer(&mut mixer);
        let mut music = [0.0; 4];
        let mut sfx = [0.0; 4];
        mixer.mix_buses(&mut music, &mut sfx, 2, 44_100);
        let wave = (220.0 * std::f32::consts::TAU / 44_100.0).sin() * 0.5;
        assert!((music[2] - wave * 0.25).abs() < 0.000_001);
        assert!((sfx[2] - wave * 0.5).abs() < 0.000_001);

        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        );
        let mut particles = ParticleSystem::new(1, ParticleBudget::default());
        let mut camera = camera();
        settings.apply_visuals(&mut scene, &mut particles, &mut camera);
        assert!((scene.effects.glow_intensity - 0.3).abs() < 0.000_001);
        assert!((particles.intensity() - 0.4).abs() < 0.000_001);
        assert!(!camera.shake_enabled());
        camera.add_shake(1.0);
        assert_eq!(camera.shake_strength(), 0.0);
        let mut localizer = localizer();
        settings.apply_localizer(&mut localizer).unwrap();
        assert_eq!(localizer.active_language(), "ru");
    }

    #[test]
    fn save_round_trip_restores_preferences_language_and_rebinding() {
        let root = PathBuf::from("target/verification/settings-round-trip");
        let _ = fs::remove_dir_all(&root);
        let store = SaveStore::new(&root);
        let mut settings = GameSettings::default();
        settings.preferences.music_volume = 0.3;
        settings.preferences.sfx_volume = 0.6;
        settings.preferences.effect_quality = EffectQuality::Medium;
        settings.preferences.effect_intensity = 0.7;
        settings.preferences.camera_shake = false;
        settings.language = "ru".to_owned();
        settings
            .rebind(
                Action::Fire,
                InputControl::Key(Key::F),
                ConflictPolicy::Replace,
            )
            .unwrap();
        let mut data = SaveData::default();
        settings.save(&store, &mut data).unwrap();
        let loaded = GameSettings::load(&store).unwrap();
        assert_eq!(loaded.settings, settings);
        assert_eq!(loaded.warning, None);
        fs::remove_dir_all(root).unwrap();

        data.preferences.music_volume = f32::NAN;
        assert!(data.validate().unwrap_err().contains("music_volume"));
        settings
            .controls
            .bindings
            .get_mut(&Action::Fire)
            .unwrap()
            .keyboard
            .clear();
        assert!(matches!(
            settings.validate(),
            Err(SettingsError::Controls(_))
        ));
    }

    #[test]
    fn menu_adjusts_values_and_captures_keyboard_and_gamepad_without_conflicts() {
        let mut menu = SettingsMenu::new(
            GameSettings::default(),
            vec!["en".to_owned(), "ru".to_owned()],
        );
        let mut input = Input::new();
        for _ in 0..20 {
            input.set_key(Key::ArrowLeft, true);
            menu.handle_input(&input.snapshot());
            input.set_key(Key::ArrowLeft, false);
            input.snapshot();
        }
        assert_eq!(menu.settings().preferences.music_volume, 0.0);
        input.set_key(Key::ArrowRight, true);
        menu.handle_input(&input.snapshot());
        input.set_key(Key::ArrowRight, false);
        input.snapshot();
        assert_eq!(menu.settings().preferences.music_volume, 0.1);

        for _ in 0..11 {
            input.set_key(Key::ArrowDown, true);
            menu.handle_input(&input.snapshot());
            input.set_key(Key::ArrowDown, false);
            input.snapshot();
        }
        assert_eq!(
            menu.entries()[menu.focused_index()],
            SettingEntry::Rebind(Action::Fire)
        );
        input.set_key(Key::Enter, true);
        assert_eq!(
            menu.handle_input(&input.snapshot()),
            [SettingsEvent::CaptureStarted(Action::Fire)]
        );
        input.set_key(Key::Enter, false);
        input.snapshot();
        input.set_key(Key::F, true);
        assert_eq!(
            menu.handle_input(&input.snapshot()),
            [SettingsEvent::BindingChanged(Action::Fire)]
        );
        input.set_key(Key::F, false);
        input.snapshot();
        assert!(
            menu.settings().controls.bindings[&Action::Fire]
                .keyboard
                .contains(&Key::F)
        );

        input.set_key(Key::ArrowDown, true);
        menu.handle_input(&input.snapshot());
        input.set_key(Key::ArrowDown, false);
        input.snapshot();
        input.set_key(Key::Enter, true);
        menu.handle_input(&input.snapshot());
        input.set_key(Key::Enter, false);
        input.snapshot();
        input.set_key(Key::J, true);
        assert!(matches!(
            menu.handle_input(&input.snapshot()).as_slice(),
            [SettingsEvent::BindingRejected(
                BindingError::Conflict { .. }
            )]
        ));
        input.set_key(Key::J, false);
        input.snapshot();
        input.set_key(Key::Escape, true);
        assert_eq!(
            menu.handle_input(&input.snapshot()),
            [SettingsEvent::CaptureCancelled]
        );
        input.set_key(Key::Escape, false);
        input.snapshot();

        let id = GamepadId(3);
        input.connect_gamepad(id);
        input.set_key(Key::ArrowUp, true);
        menu.handle_input(&input.snapshot());
        input.set_key(Key::ArrowUp, false);
        input.snapshot();
        input.set_key(Key::Enter, true);
        menu.handle_input(&input.snapshot());
        input.set_key(Key::Enter, false);
        input.snapshot();
        input.set_gamepad_button(id, GamepadButton::RightTrigger, true);
        assert_eq!(
            menu.handle_input(&input.snapshot()),
            [SettingsEvent::BindingChanged(Action::Fire)]
        );
    }
}
