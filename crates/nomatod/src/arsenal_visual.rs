use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiIcon, UiRect};
use syringa_p::graphics::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};

use crate::arsenal::{ArsenalFocus, ArsenalModel, ArsenalScreen};
use crate::artifacts::{ArtifactSlot, CompatibilityFeedback};
use crate::inventory::BrigadeInventory;
use crate::localization::Localizer;

const TEXT: Color = Color::rgba(0.957, 0.973, 0.980, 1.0);
const MUTED: Color = Color::rgba(0.65, 0.74, 0.79, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);
const AMBER: Color = Color::rgba(1.0, 0.710, 0.278, 1.0);
const RED: Color = Color::rgba(0.980, 0.420, 0.420, 1.0);
const VISIBLE_ARTIFACTS: usize = 7;

pub fn draw_arsenal(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screen: &ArsenalScreen,
    inventory: &BrigadeInventory,
) -> Result<(), String> {
    let model = screen.model(inventory).map_err(|error| error.to_string())?;
    scene.commands.clear();
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
    text(
        scene,
        font,
        localizer,
        "ui.arsenal.title",
        VectorPoint::new(-7.6, 5.2),
        0.44,
        8.0,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        match model.phase {
            crate::inventory::InventoryPhase::BetweenLevels => "ui.arsenal.phase.between_levels",
            crate::inventory::InventoryPhase::InLevel => "ui.arsenal.phase.in_level",
        },
        VectorPoint::new(-7.55, 4.68),
        0.21,
        14.8,
        CYAN,
    )?;
    draw_operators(scene, font, localizer, &model)?;
    draw_artifacts(scene, font, localizer, &model)?;
    draw_stats(scene, font, localizer, &model)?;
    draw_details(scene, font, localizer, &model)?;
    Ok(())
}

fn draw_operators(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    model: &ArsenalModel,
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.arsenal.operators",
        VectorPoint::new(-7.55, 4.16),
        0.25,
        3.4,
        TEXT,
    )?;
    for (index, operator) in model.operators.iter().enumerate() {
        let top = 3.78 - index as f32 * 0.72;
        let rect = UiRect::new(
            VectorPoint::new(-7.6, top - 0.64),
            VectorPoint::new(-3.95, top),
        );
        let focused =
            model.focus == ArsenalFocus::Operators && operator.id == model.inspected_operator;
        ui::panel(scene, rect, focused);
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", operator.id.0),
            VectorPoint::new(-7.35, top - 0.27),
            0.22,
            3.0,
            if operator.enabled { TEXT } else { MUTED },
        )?;
        let status = if !operator.enabled {
            "inventory.operator.locked"
        } else if operator.selected {
            "ui.arsenal.active"
        } else {
            "ui.arsenal.available"
        };
        text(
            scene,
            font,
            localizer,
            status,
            VectorPoint::new(-7.35, top - 0.51),
            0.13,
            3.0,
            if operator.enabled { CYAN } else { MUTED },
        )?;
    }
    Ok(())
}

fn draw_artifacts(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    model: &ArsenalModel,
) -> Result<(), String> {
    text(
        scene,
        font,
        localizer,
        "ui.arsenal.artifacts",
        VectorPoint::new(-3.65, 4.16),
        0.25,
        5.3,
        TEXT,
    )?;
    let focused = model.items.iter().position(|item| item.focused);
    let start = focused
        .map(|index| index.saturating_add(1).saturating_sub(VISIBLE_ARTIFACTS))
        .unwrap_or(0);
    for (row, item) in model
        .items
        .iter()
        .skip(start)
        .take(VISIBLE_ARTIFACTS)
        .enumerate()
    {
        let top = 3.78 - row as f32 * 0.64;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(-3.7, top - 0.57),
                VectorPoint::new(2.0, top),
            ),
            item.focused,
        );
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", item.id.0),
            VectorPoint::new(-3.43, top - 0.24),
            0.20,
            4.0,
            if item.enabled { TEXT } else { MUTED },
        )?;
        let quality = format!(
            "{} {}  ·  {:.0}%",
            localizer
                .text("ui.arsenal.quality_short")
                .map_err(|error| error.to_string())?,
            item.quality,
            item.efficiency * 100.0
        );
        value(
            scene,
            font,
            &quality,
            VectorPoint::new(-3.43, top - 0.47),
            0.14,
            1.65,
            feedback_color(item.feedback),
        );
        let status = item
            .disabled_reason
            .unwrap_or(item.feedback.localization_key());
        text(
            scene,
            font,
            localizer,
            status,
            VectorPoint::new(-1.65, top - 0.47),
            0.13,
            3.4,
            if item.enabled {
                feedback_color(item.feedback)
            } else {
                RED
            },
        )?;
        if item.equipped {
            value(
                scene,
                font,
                "◆",
                VectorPoint::new(1.62, top - 0.25),
                0.18,
                0.25,
                CYAN,
            );
        }
    }
    Ok(())
}

fn draw_stats(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    model: &ArsenalModel,
) -> Result<(), String> {
    ui::panel(
        scene,
        UiRect::new(VectorPoint::new(2.25, -0.64), VectorPoint::new(7.6, 4.3)),
        false,
    );
    text(
        scene,
        font,
        localizer,
        &format!("{}.name", model.inspected_operator.0),
        VectorPoint::new(2.55, 3.88),
        0.29,
        4.7,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.arsenal.stats",
        VectorPoint::new(2.55, 3.42),
        0.22,
        4.7,
        CYAN,
    )?;
    let stats = model.stats;
    let rows = [
        ("ui.arsenal.stat.health", stats.maximum_health),
        ("ui.arsenal.stat.energy", stats.maximum_energy),
        ("ui.arsenal.stat.run", stats.run_speed),
        ("ui.arsenal.stat.jump", stats.jump_speed),
        ("ui.arsenal.stat.damage", stats.damage_multiplier),
        ("ui.arsenal.stat.fire_rate", stats.fire_rate_multiplier),
        ("ui.arsenal.stat.recovery", stats.energy_recovery),
        (
            "ui.arsenal.stat.resistance",
            stats.damage_resistance * 100.0,
        ),
    ];
    for (index, (label, stat)) in rows.into_iter().enumerate() {
        let y = 2.9 - index as f32 * 0.43;
        text(
            scene,
            font,
            localizer,
            label,
            VectorPoint::new(2.55, y),
            0.18,
            2.8,
            MUTED,
        )?;
        value(
            scene,
            font,
            &format!("{stat:.2}"),
            VectorPoint::new(5.85, y),
            0.20,
            1.35,
            TEXT,
        );
    }
    Ok(())
}

fn draw_details(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    model: &ArsenalModel,
) -> Result<(), String> {
    ui::panel(
        scene,
        UiRect::new(VectorPoint::new(-7.6, -4.95), VectorPoint::new(2.0, -0.9)),
        false,
    );
    let selected = model
        .items
        .iter()
        .find(|item| item.focused)
        .or_else(|| model.items.iter().find(|item| item.equipped))
        .or_else(|| model.items.first());
    if let Some(item) = selected {
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", item.id.0),
            VectorPoint::new(-7.3, -1.32),
            0.27,
            8.9,
            TEXT,
        )?;
        text(
            scene,
            font,
            localizer,
            "ui.arsenal.quality",
            VectorPoint::new(-7.3, -1.83),
            0.18,
            1.3,
            MUTED,
        )?;
        draw_quality(scene, item.quality);
        text(
            scene,
            font,
            localizer,
            slot_key(item.slot),
            VectorPoint::new(-4.45, -1.83),
            0.18,
            2.6,
            CYAN,
        )?;
        if item.equipped {
            text(
                scene,
                font,
                localizer,
                "ui.arsenal.equipped",
                VectorPoint::new(-1.5, -1.83),
                0.18,
                3.1,
                CYAN,
            )?;
        }
        text(
            scene,
            font,
            localizer,
            &format!("{}.description", item.id.0),
            VectorPoint::new(-7.3, -2.34),
            0.21,
            8.9,
            TEXT,
        )?;
        let efficiency = format!(
            "{} {:.0}%",
            localizer
                .text("ui.arsenal.efficiency")
                .map_err(|error| error.to_string())?,
            item.efficiency * 100.0
        );
        value(
            scene,
            font,
            &efficiency,
            VectorPoint::new(-7.3, -3.25),
            0.19,
            2.6,
            feedback_color(item.feedback),
        );
        text(
            scene,
            font,
            localizer,
            item.feedback.localization_key(),
            VectorPoint::new(-4.45, -3.25),
            0.19,
            6.1,
            feedback_color(item.feedback),
        )?;
        if let Some(reason) = item.disabled_reason {
            ui::icon(scene, UiIcon::Warning, VectorPoint::new(-7.12, -3.78), 0.3);
            text(
                scene,
                font,
                localizer,
                reason,
                VectorPoint::new(-6.83, -3.73),
                0.19,
                8.4,
                RED,
            )?;
        }
    }
    if let Some(message) = &model.message {
        text(
            scene,
            font,
            localizer,
            message,
            VectorPoint::new(-7.3, -4.48),
            0.21,
            8.9,
            AMBER,
        )?;
    } else {
        text(
            scene,
            font,
            localizer,
            "ui.arsenal.controls",
            VectorPoint::new(-7.3, -4.48),
            0.18,
            8.9,
            MUTED,
        )?;
    }
    Ok(())
}

fn draw_quality(scene: &mut Scene, quality: u8) {
    for index in 0..5 {
        let x = -5.85 + index as f32 * 0.25;
        scene.draw(
            VectorPath::rectangle(
                VectorPoint::new(x, -1.94),
                VectorPoint::new(x + 0.17, -1.76),
            ),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: if index < usize::from(quality) {
                    CYAN
                } else {
                    MUTED
                },
            }),
        );
    }
}

fn feedback_color(feedback: CompatibilityFeedback) -> Color {
    match feedback {
        CompatibilityFeedback::Specialized | CompatibilityFeedback::Optimal => CYAN,
        CompatibilityFeedback::Compatible => TEXT,
        CompatibilityFeedback::LowEfficiency => AMBER,
        CompatibilityFeedback::Incompatible | CompatibilityFeedback::NoEffect => RED,
    }
}

fn slot_key(slot: ArtifactSlot) -> &'static str {
    match slot {
        ArtifactSlot::Weapon => "ui.arsenal.slot.weapon",
        ArtifactSlot::Offense => "ui.arsenal.slot.offense",
        ArtifactSlot::Defense => "ui.arsenal.slot.defense",
        ArtifactSlot::Mobility => "ui.arsenal.slot.mobility",
        ArtifactSlot::Utility => "ui.arsenal.slot.utility",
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
