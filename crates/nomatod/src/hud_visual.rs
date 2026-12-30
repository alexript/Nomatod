use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiIcon, UiRect};
use syringa_p::graphics::vector::{Scene, VectorPoint};

use crate::health::DeathCause;
use crate::hud::HudModel;
use crate::localization::Localizer;
use crate::results::{ResultKind, ResultScreen};

const TEXT: Color = Color::rgba(0.957, 0.973, 0.980, 1.0);
const MUTED: Color = Color::rgba(0.65, 0.74, 0.79, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);

pub fn draw_hud(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    model: &HudModel,
) -> Result<(), String> {
    ui::panel(
        scene,
        UiRect::new(VectorPoint::new(-7.6, 4.0), VectorPoint::new(-2.8, 5.65)),
        false,
    );
    text(
        scene,
        font,
        localizer,
        "ui.hud.health",
        VectorPoint::new(-7.35, 5.4),
        0.19,
        2.2,
        TEXT,
    )?;
    value(
        scene,
        font,
        &format!("{} / {}", model.current_health, model.maximum_health),
        VectorPoint::new(-4.85, 5.4),
        0.19,
        1.75,
        TEXT,
    );
    ui::health(
        scene,
        UiRect::new(VectorPoint::new(-7.35, 4.85), VectorPoint::new(-3.05, 5.15)),
        model.current_health as f32,
        model.maximum_health as f32,
    );
    text(
        scene,
        font,
        localizer,
        "ui.hud.energy",
        VectorPoint::new(-7.35, 4.57),
        0.17,
        1.5,
        CYAN,
    )?;
    ui::energy(
        scene,
        UiRect::new(VectorPoint::new(-5.7, 4.42), VectorPoint::new(-3.05, 4.66)),
        model.energy_fraction,
    );
    value(
        scene,
        font,
        &format!("{:.0}", model.energy),
        VectorPoint::new(-4.0, 4.57),
        0.16,
        0.8,
        TEXT,
    );
    if let Some(weapon) = &model.weapon {
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", weapon.0),
            VectorPoint::new(-7.35, 4.2),
            0.16,
            4.1,
            MUTED,
        )?;
    }
    if let Some(boss) = &model.boss {
        ui::panel(
            scene,
            UiRect::new(VectorPoint::new(-1.9, 4.35), VectorPoint::new(7.5, 5.65)),
            false,
        );
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", boss.id.0),
            VectorPoint::new(-1.6, 5.35),
            0.23,
            5.0,
            TEXT,
        )?;
        value(
            scene,
            font,
            &format!("{} / {}", boss.current_health, boss.maximum_health),
            VectorPoint::new(5.25, 5.35),
            0.19,
            1.8,
            TEXT,
        );
        ui::health(
            scene,
            UiRect::new(VectorPoint::new(-1.6, 4.72), VectorPoint::new(7.15, 5.02)),
            boss.current_health as f32,
            boss.maximum_health as f32,
        );
    }
    let mut notice_y = 3.65;
    if let Some(artifact) = &model.artifact_notice {
        ui::icon(
            scene,
            UiIcon::Friendly,
            VectorPoint::new(-7.2, notice_y - 0.1),
            0.35,
        );
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", artifact.0),
            VectorPoint::new(-6.85, notice_y),
            0.23,
            5.2,
            CYAN,
        )?;
        notice_y -= 0.55;
    }
    if let Some(checkpoint) = &model.checkpoint_notice {
        text(
            scene,
            font,
            localizer,
            "ui.checkpoint.activated",
            VectorPoint::new(-7.2, notice_y),
            0.22,
            5.5,
            CYAN,
        )?;
        value(
            scene,
            font,
            &checkpoint.0,
            VectorPoint::new(-7.2, notice_y - 0.32),
            0.15,
            4.0,
            MUTED,
        );
    }
    if let Some(prompt) = &model.context_prompt {
        ui::panel(
            scene,
            UiRect::new(VectorPoint::new(-2.5, -4.65), VectorPoint::new(3.0, -3.85)),
            false,
        );
        text(
            scene,
            font,
            localizer,
            prompt,
            VectorPoint::new(-2.2, -4.25),
            0.24,
            4.9,
            TEXT,
        )?;
    }
    if let Some(quote) = &model.operator_quote {
        text(
            scene,
            font,
            localizer,
            quote,
            VectorPoint::new(-7.2, -4.55),
            0.25,
            6.2,
            TEXT,
        )?;
    }
    if let Some(tutorial) = &model.tutorial {
        ui::panel(
            scene,
            UiRect::new(VectorPoint::new(2.0, -2.85), VectorPoint::new(7.5, -0.85)),
            false,
        );
        text(
            scene,
            font,
            localizer,
            &tutorial.message,
            VectorPoint::new(2.3, -1.25),
            0.2,
            4.9,
            TEXT,
        )?;
        text(
            scene,
            font,
            localizer,
            &tutorial.navigation_prompt,
            VectorPoint::new(2.3, -2.35),
            0.18,
            4.9,
            CYAN,
        )?;
    }
    Ok(())
}

pub fn draw_result(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screen: &ResultScreen,
) -> Result<(), String> {
    scene.commands.clear();
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
    let model = screen.model();
    text(
        scene,
        font,
        localizer,
        &model.title,
        VectorPoint::new(-6.8, 4.7),
        0.52,
        13.6,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        &model.detail,
        VectorPoint::new(-6.8, 3.95),
        0.27,
        13.6,
        CYAN,
    )?;
    text(
        scene,
        font,
        localizer,
        &format!("{}.name", model.operator.0),
        VectorPoint::new(-6.8, 3.35),
        0.23,
        6.0,
        MUTED,
    )?;
    value(
        scene,
        font,
        &format!(
            "{} {}",
            localizer
                .text("ui.results.attempt")
                .map_err(|error| error.to_string())?,
            model.attempt
        ),
        VectorPoint::new(3.8, 3.35),
        0.23,
        3.0,
        MUTED,
    );
    for (index, artifact) in model.artifacts.iter().enumerate() {
        let top = 2.45 - index as f32 * 0.72;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(-6.8, top - 0.56),
                VectorPoint::new(6.8, top),
            ),
            false,
        );
        text(
            scene,
            font,
            localizer,
            &format!("{}.name", artifact.0),
            VectorPoint::new(-6.4, top - 0.34),
            0.23,
            12.4,
            TEXT,
        )?;
    }
    let option_y = -3.75;
    let focused = screen.focused_item();
    let options: &[(&str, &str)] = match model.kind {
        ResultKind::Death(_) => &[("retry", "ui.retry"), ("return", "ui.paused.return")],
        ResultKind::Evacuation | ResultKind::CampaignComplete => {
            &[("continue", "ui.results.continue"), ("retry", "ui.retry")]
        }
    };
    for (index, (id, key)) in options.iter().enumerate() {
        let left = -6.8 + index as f32 * 7.0;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(left, option_y - 0.85),
                VectorPoint::new(left + 6.3, option_y),
            ),
            focused == *id,
        );
        text(
            scene,
            font,
            localizer,
            key,
            VectorPoint::new(left + 0.35, option_y - 0.52),
            0.23,
            5.6,
            if focused == *id { TEXT } else { MUTED },
        )?;
    }
    if model.kind == ResultKind::Death(DeathCause::Fall) {
        ui::icon(scene, UiIcon::Warning, VectorPoint::new(6.3, 4.4), 0.6);
    }
    Ok(())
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
