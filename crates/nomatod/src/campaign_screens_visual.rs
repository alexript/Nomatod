use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiIcon, UiRect};
use syringa_p::graphics::vector::VectorPoint;

use crate::campaign_flow::CampaignState;
use crate::campaign_screens::{CampaignScreens, OperatorCard};
use crate::content::{DamageType, OperatorRole};
use crate::inventory::BrigadeInventory;
use crate::localization::Localizer;

const TEXT: Color = Color::rgba(0.957, 0.973, 0.980, 1.0);
const MUTED: Color = Color::rgba(0.65, 0.74, 0.79, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);

pub fn draw_campaign_screens(
    scene: &mut syringa_p::graphics::vector::Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screens: &CampaignScreens,
    inventory: &BrigadeInventory,
) -> Result<(), String> {
    scene.commands.clear();
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
    match screens.flow().state() {
        CampaignState::LevelSelect => draw_levels(scene, font, localizer, screens)?,
        CampaignState::OperatorSelect => {
            draw_operators(
                scene,
                font,
                localizer,
                &screens
                    .operator_cards(inventory)
                    .map_err(|error| error.to_string())?,
            )?;
        }
        CampaignState::Briefing => draw_briefing(scene, font, localizer, screens)?,
        _ => {
            ui::panel(
                scene,
                UiRect::new(VectorPoint::new(-5.0, -2.0), VectorPoint::new(5.0, 2.0)),
                true,
            );
            text(
                scene,
                font,
                localizer,
                "ui.main_menu.start",
                VectorPoint::new(-4.4, 0.5),
                0.5,
                8.8,
                TEXT,
            )?;
        }
    }
    Ok(())
}

fn draw_levels(
    scene: &mut syringa_p::graphics::vector::Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screens: &CampaignScreens,
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.level_select.title",
        VectorPoint::new(-7.0, 5.0),
        0.48,
        14.0,
        TEXT,
    )?;
    for (row, item) in screens.visible_level_items().iter().enumerate() {
        let top = 4.0 - row as f32 * 1.35;
        let rect = UiRect::new(
            VectorPoint::new(-7.0, top - 1.05),
            VectorPoint::new(7.0, top),
        );
        ui::panel(scene, rect, item.focused);
        if item.unlocked {
            text(
                scene,
                font,
                localizer,
                &item.title,
                VectorPoint::new(-6.4, top - 0.65),
                0.3,
                9.0,
                TEXT,
            )?;
        } else {
            text(
                scene,
                font,
                localizer,
                "ui.level_select.locked",
                VectorPoint::new(-6.4, top - 0.65),
                0.3,
                9.0,
                MUTED,
            )?;
        }
        let status = if item.completed {
            localizer
                .text("ui.level_select.completed")
                .map_err(|error| error.to_string())?
                .to_owned()
        } else {
            format!("{:02}", item.order)
        };
        value(
            scene,
            font,
            &status,
            VectorPoint::new(4.5, top - 0.65),
            0.25,
            2.0,
            CYAN,
        );
    }
    Ok(())
}

fn draw_operators(
    scene: &mut syringa_p::graphics::vector::Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    cards: &[OperatorCard],
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.operator_select.title",
        VectorPoint::new(-7.2, 5.0),
        0.46,
        14.4,
        TEXT,
    )?;
    for (index, card) in cards.iter().enumerate() {
        let column = index % 3;
        let row = index / 3;
        let left = -7.2 + column as f32 * 4.9;
        let top = 4.0 - row as f32 * 4.1;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(left, top - 3.65),
                VectorPoint::new(left + 4.5, top),
            ),
            card.selected,
        );
        text(
            scene,
            font,
            localizer,
            &card.name,
            VectorPoint::new(left + 0.25, top - 0.55),
            0.31,
            4.0,
            TEXT,
        )?;
        text(
            scene,
            font,
            localizer,
            role_key(card.role),
            VectorPoint::new(left + 0.25, top - 1.0),
            0.2,
            2.5,
            CYAN,
        )?;
        value(
            scene,
            font,
            &format!(
                "{} {}",
                localizer
                    .text("ui.operator.age")
                    .map_err(|error| error.to_string())?,
                card.age
            ),
            VectorPoint::new(left + 2.8, top - 1.0),
            0.2,
            1.4,
            MUTED,
        );
        text(
            scene,
            font,
            localizer,
            &card.description,
            VectorPoint::new(left + 0.25, top - 1.35),
            0.19,
            4.0,
            MUTED,
        )?;
        text(
            scene,
            font,
            localizer,
            damage_key(card.specialization),
            VectorPoint::new(left + 0.25, top - 2.15),
            0.2,
            2.0,
            CYAN,
        )?;
        let stats = format!(
            "{} {}  {} {:.1}  {} {:.1}",
            localizer
                .text("ui.operator.health")
                .map_err(|error| error.to_string())?,
            card.maximum_health,
            localizer
                .text("ui.operator.run")
                .map_err(|error| error.to_string())?,
            card.run_speed,
            localizer
                .text("ui.operator.jump")
                .map_err(|error| error.to_string())?,
            card.jump_speed
        );
        value(
            scene,
            font,
            &stats,
            VectorPoint::new(left + 0.25, top - 2.52),
            0.18,
            4.0,
            TEXT,
        );
        if let Some(equipment) = card.equipment.first() {
            text(
                scene,
                font,
                localizer,
                &format!("{}.name", equipment.0),
                VectorPoint::new(left + 0.25, top - 2.9),
                0.18,
                4.0,
                MUTED,
            )?;
        }
        if let Some(quote) = &card.quote {
            text(
                scene,
                font,
                localizer,
                quote,
                VectorPoint::new(left + 0.25, top - 3.35),
                0.18,
                4.0,
                TEXT,
            )?;
        }
    }
    text(
        scene,
        font,
        localizer,
        "ui.operator.equipment_hint",
        VectorPoint::new(-7.2, -5.25),
        0.2,
        14.4,
        MUTED,
    )?;
    Ok(())
}

fn draw_briefing(
    scene: &mut syringa_p::graphics::vector::Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screens: &CampaignScreens,
) -> Result<(), String> {
    let briefing = screens.briefing();
    ui::panel(
        scene,
        UiRect::new(VectorPoint::new(-7.0, -4.8), VectorPoint::new(7.0, 4.8)),
        false,
    );
    text(
        scene,
        font,
        localizer,
        &briefing.title,
        VectorPoint::new(-6.4, 3.9),
        0.48,
        12.8,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.briefing.title",
        VectorPoint::new(-6.4, 3.1),
        0.28,
        12.8,
        CYAN,
    )?;
    text(
        scene,
        font,
        localizer,
        &briefing.summary,
        VectorPoint::new(-6.4, 2.35),
        0.26,
        12.8,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        &format!("{}.name", briefing.operator_id.0),
        VectorPoint::new(-6.4, 1.65),
        0.24,
        12.8,
        MUTED,
    )?;
    for (index, intel) in briefing.intel.iter().enumerate() {
        text(
            scene,
            font,
            localizer,
            intel,
            VectorPoint::new(-6.0, 0.75 - index as f32 * 0.7),
            0.23,
            11.5,
            TEXT,
        )?;
    }
    for (index, unknown) in briefing.unknown.iter().enumerate() {
        let y = -1.0 - index as f32 * 1.1;
        ui::icon(scene, UiIcon::Warning, VectorPoint::new(-5.8, y - 0.2), 0.4);
        text(
            scene,
            font,
            localizer,
            unknown,
            VectorPoint::new(-5.3, y),
            0.23,
            10.5,
            MUTED,
        )?;
    }
    text(
        scene,
        font,
        localizer,
        "ui.briefing.start",
        VectorPoint::new(-6.4, -4.1),
        0.26,
        12.8,
        CYAN,
    )?;
    Ok(())
}

fn role_key(role: OperatorRole) -> &'static str {
    match role {
        OperatorRole::Marksman => "operator.role.marksman",
        OperatorRole::Mage => "operator.role.mage",
        OperatorRole::Bombardier => "operator.role.bombardier",
        OperatorRole::Fighter => "operator.role.fighter",
        OperatorRole::Roboticist => "operator.role.roboticist",
        OperatorRole::General => "operator.role.general",
    }
}

fn damage_key(damage: DamageType) -> &'static str {
    match damage {
        DamageType::Kinetic => "damage.kinetic",
        DamageType::Arcane => "damage.arcane",
        DamageType::Explosive => "damage.explosive",
        DamageType::Electric => "damage.electric",
        DamageType::Energy => "damage.energy",
    }
}

#[allow(clippy::too_many_arguments)]
fn text(
    scene: &mut syringa_p::graphics::vector::Scene,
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
    scene: &mut syringa_p::graphics::vector::Scene,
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
