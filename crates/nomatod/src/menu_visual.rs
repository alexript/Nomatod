use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiRect};
use syringa_p::graphics::vector::{Scene, VectorPoint};

use crate::arsenal_visual::draw_arsenal;
use crate::campaign_screens_visual::draw_campaign_screens;
use crate::controls::Action;
use crate::inventory::BrigadeInventory;
use crate::localization::Localizer;
use crate::menu::{MenuController, MenuEntryModel, MenuView};
use crate::results_visual::draw_results;
use crate::settings::{EffectQuality, SettingEntry, SettingsMenu};

const TEXT: Color = Color::rgba(0.957, 0.973, 0.980, 1.0);
const MUTED: Color = Color::rgba(0.65, 0.74, 0.79, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);
const AMBER: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);

pub fn draw_menu(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    controller: &MenuController,
    inventory: &BrigadeInventory,
) -> Result<(), String> {
    match controller.view() {
        MenuView::Campaign => {
            draw_campaign_screens(scene, font, localizer, controller.screens(), inventory)
        }
        MenuView::MainMenu => {
            clear(scene);
            value(
                scene,
                font,
                "NOMATOD",
                VectorPoint::new(-5.5, 4.4),
                0.75,
                11.0,
                TEXT,
            );
            draw_entries(
                scene,
                font,
                localizer,
                &controller.main_entries(),
                &main_key,
            )?;
            draw_prompts(scene, font, localizer)?;
            Ok(())
        }
        MenuView::Pause => {
            clear(scene);
            text(
                scene,
                font,
                localizer,
                "ui.paused.title",
                VectorPoint::new(-5.5, 4.4),
                0.6,
                11.0,
                TEXT,
            )?;
            draw_entries(
                scene,
                font,
                localizer,
                &controller.pause_entries(),
                &pause_key,
            )?;
            draw_prompts(scene, font, localizer)?;
            Ok(())
        }
        MenuView::Settings => {
            clear(scene);
            if let Some(settings) = controller.settings_menu() {
                draw_settings(scene, font, localizer, settings)?;
            }
            draw_prompts(scene, font, localizer)?;
            Ok(())
        }
        MenuView::Equipment => {
            let arsenal = controller
                .arsenal()
                .ok_or_else(|| "equipment view has no arsenal screen".to_owned())?;
            draw_arsenal(scene, font, localizer, arsenal, inventory)
        }
        MenuView::Results => {
            let result = controller
                .result()
                .ok_or_else(|| "results view has no result screen".to_owned())?;
            draw_results(scene, font, localizer, result)
        }
        MenuView::Gameplay => {
            clear(scene);
            text(
                scene,
                font,
                localizer,
                "ui.playing.extraction",
                VectorPoint::new(-5.5, 3.8),
                0.42,
                11.0,
                TEXT,
            )?;
            text(
                scene,
                font,
                localizer,
                "ui.paused.hint",
                VectorPoint::new(-5.5, 3.1),
                0.23,
                11.0,
                CYAN,
            )
        }
    }
}

fn clear(scene: &mut Scene) {
    scene.commands.clear();
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
}

fn draw_entries(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    entries: &[MenuEntryModel],
    key: &dyn Fn(&str) -> &'static str,
) -> Result<(), String> {
    for (index, entry) in entries.iter().enumerate() {
        let top = 2.9 - index as f32 * 1.25;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(-5.5, top - 0.9),
                VectorPoint::new(5.5, top),
            ),
            entry.focused,
        );
        text(
            scene,
            font,
            localizer,
            key(entry.id),
            VectorPoint::new(-4.9, top - 0.56),
            0.34,
            9.8,
            if entry.enabled { TEXT } else { MUTED },
        )?;
    }
    Ok(())
}

fn draw_settings(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    settings: &SettingsMenu,
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.main_menu.settings",
        VectorPoint::new(-7.2, 5.1),
        0.48,
        14.4,
        TEXT,
    )?;
    for index in settings.visible_range() {
        let row = index - settings.visible_range().start;
        let entry = settings.entries()[index];
        let top = 4.25 - row as f32 * 0.9;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(-7.2, top - 0.72),
                VectorPoint::new(7.2, top),
            ),
            index == settings.focused_index(),
        );
        text(
            scene,
            font,
            localizer,
            setting_key(entry),
            VectorPoint::new(-6.8, top - 0.44),
            0.25,
            6.0,
            TEXT,
        )?;
        let display_value = setting_value(localizer, settings, entry)?;
        value(
            scene,
            font,
            &display_value,
            VectorPoint::new(0.2, top - 0.44),
            0.22,
            6.5,
            if matches!(entry, SettingEntry::Rebind(_)) {
                CYAN
            } else {
                TEXT
            },
        );
    }
    if settings.capturing().is_some() {
        text(
            scene,
            font,
            localizer,
            "ui.settings.capture",
            VectorPoint::new(-7.0, -4.25),
            0.23,
            14.0,
            AMBER,
        )?;
    } else if settings.last_error().is_some() {
        text(
            scene,
            font,
            localizer,
            "ui.settings.binding_conflict",
            VectorPoint::new(-7.0, -4.25),
            0.23,
            14.0,
            AMBER,
        )?;
    }
    Ok(())
}

fn setting_value(
    localizer: &Localizer,
    settings: &SettingsMenu,
    entry: SettingEntry,
) -> Result<String, String> {
    let game = settings.settings();
    match entry {
        SettingEntry::MusicVolume => Ok(format!("{:.0}%", game.preferences.music_volume * 100.0)),
        SettingEntry::SfxVolume => Ok(format!("{:.0}%", game.preferences.sfx_volume * 100.0)),
        SettingEntry::EffectIntensity => {
            Ok(format!("{:.0}%", game.preferences.effect_intensity * 100.0))
        }
        SettingEntry::EffectQuality => localizer
            .text(match game.preferences.effect_quality {
                EffectQuality::Low => "ui.settings.quality.low",
                EffectQuality::Medium => "ui.settings.quality.medium",
                EffectQuality::High => "ui.settings.quality.high",
            })
            .map(str::to_owned)
            .map_err(|error| error.to_string()),
        SettingEntry::CameraShake => localizer
            .text(if game.preferences.camera_shake {
                "ui.settings.enabled"
            } else {
                "ui.settings.disabled"
            })
            .map(str::to_owned)
            .map_err(|error| error.to_string()),
        SettingEntry::Language => Ok(game.language.clone()),
        SettingEntry::Rebind(action) => {
            if settings.capturing() == Some(action) {
                return localizer
                    .text("ui.settings.waiting")
                    .map(str::to_owned)
                    .map_err(|error| error.to_string());
            }
            let binding = &game.controls.bindings[&action];
            match (binding.keyboard.first(), binding.gamepad.first()) {
                (Some(keyboard), Some(gamepad)) => Ok(format!("{keyboard:?} / {gamepad:?}")),
                _ => Ok(localizer
                    .text("ui.settings.unbound")
                    .map_err(|error| error.to_string())?
                    .to_owned()),
            }
        }
        SettingEntry::ResetDefaults => Ok(String::new()),
    }
}

fn draw_prompts(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.prompt.keyboard.navigate",
        VectorPoint::new(-7.0, -5.05),
        0.18,
        6.5,
        MUTED,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.prompt.gamepad.navigate",
        VectorPoint::new(0.3, -5.05),
        0.18,
        6.5,
        MUTED,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.prompt.keyboard.confirm",
        VectorPoint::new(-7.0, -5.43),
        0.18,
        6.5,
        MUTED,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.prompt.gamepad.confirm",
        VectorPoint::new(0.3, -5.43),
        0.18,
        6.5,
        MUTED,
    )
}

fn main_key(id: &str) -> &'static str {
    match id {
        "continue" => "ui.main_menu.continue",
        "start" => "ui.main_menu.start",
        "settings" => "ui.main_menu.settings",
        _ => "ui.main_menu.quit",
    }
}

fn pause_key(id: &str) -> &'static str {
    match id {
        "resume" => "ui.paused.resume",
        "restart" => "ui.paused.restart",
        "settings" => "ui.main_menu.settings",
        "equipment" => "ui.operator.equipment",
        _ => "ui.paused.return",
    }
}

fn setting_key(entry: SettingEntry) -> &'static str {
    match entry {
        SettingEntry::MusicVolume => "ui.settings.music_volume",
        SettingEntry::SfxVolume => "ui.settings.sfx_volume",
        SettingEntry::EffectQuality => "ui.settings.effect_quality",
        SettingEntry::EffectIntensity => "ui.settings.effect_intensity",
        SettingEntry::CameraShake => "ui.settings.camera_shake",
        SettingEntry::Language => "ui.settings.language",
        SettingEntry::ResetDefaults => "ui.settings.reset",
        SettingEntry::Rebind(action) => action_key(action),
    }
}

fn action_key(action: Action) -> &'static str {
    match action {
        Action::Up => "ui.action.up",
        Action::Down => "ui.action.down",
        Action::Left => "ui.action.left",
        Action::Right => "ui.action.right",
        Action::Jump => "ui.action.jump",
        Action::Fire => "ui.action.fire",
        Action::Special => "ui.action.special",
        Action::Interact => "ui.action.interact",
        Action::WeaponNext => "ui.action.weapon_next",
        Action::WeaponPrevious => "ui.action.weapon_previous",
        Action::Pause => "ui.action.pause",
        Action::Confirm => "ui.action.confirm",
        Action::Cancel => "ui.action.cancel",
        Action::Restart => "ui.action.restart",
    }
}

#[allow(clippy::too_many_arguments)]
fn text(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    key: &str,
    origin: VectorPoint,
    font_size: f32,
    max_width: f32,
    color: Color,
) -> Result<(), String> {
    let localized = localizer.text(key).map_err(|error| error.to_string())?;
    value(scene, font, localized, origin, font_size, max_width, color);
    Ok(())
}

fn value(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    value: &str,
    origin: VectorPoint,
    font_size: f32,
    max_width: f32,
    color: Color,
) {
    TextRun {
        origin,
        color,
        style: TextStyle {
            font_size,
            line_height: font_size * 1.35,
            max_width: Some(max_width),
            align: TextAlign::Left,
        },
    }
    .draw(font, scene, value);
}
