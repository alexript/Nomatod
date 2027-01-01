use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::{self, UiRect};
use syringa_p::graphics::vector::{Scene, VectorPoint};

use crate::localization::Localizer;
use crate::results::{ResultKind, ResultScreen};

const TEXT: Color = Color::rgba(0.957, 0.973, 0.980, 1.0);
const MUTED: Color = Color::rgba(0.65, 0.74, 0.79, 1.0);
const CYAN: Color = Color::rgba(0.333, 0.867, 0.878, 1.0);

pub fn draw_results(
    scene: &mut Scene,
    font: &VectorFont<'_>,
    localizer: &Localizer,
    screen: &ResultScreen,
) -> Result<(), String> {
    scene.commands.clear();
    scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
    let model = screen.model();
    ui::panel(
        scene,
        UiRect::new(VectorPoint::new(-6.5, -5.0), VectorPoint::new(6.5, 4.8)),
        false,
    );
    text(
        scene,
        font,
        localizer,
        &model.title,
        VectorPoint::new(-5.9, 4.0),
        0.52,
        11.8,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        &model.detail,
        VectorPoint::new(-5.9, 3.15),
        0.27,
        11.8,
        CYAN,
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
        VectorPoint::new(-5.9, 2.35),
        0.24,
        4.0,
        MUTED,
    );
    text(
        scene,
        font,
        localizer,
        &format!("{}.name", model.operator.0),
        VectorPoint::new(-1.5, 2.35),
        0.24,
        7.4,
        TEXT,
    )?;
    text(
        scene,
        font,
        localizer,
        "ui.hud.artifacts",
        VectorPoint::new(-5.9, 1.55),
        0.25,
        11.8,
        TEXT,
    )?;
    if model.artifacts.is_empty() {
        text(
            scene,
            font,
            localizer,
            "ui.results.no_artifacts",
            VectorPoint::new(-5.5, 0.85),
            0.23,
            11.0,
            MUTED,
        )?;
    } else {
        for (index, artifact) in model.artifacts.iter().take(5).enumerate() {
            text(
                scene,
                font,
                localizer,
                &format!("{}.name", artifact.0),
                VectorPoint::new(-5.5, 0.85 - index as f32 * 0.55),
                0.23,
                11.0,
                TEXT,
            )?;
        }
    }
    let items: &[&str] = match model.kind {
        ResultKind::Death(_) => &["retry", "return"],
        ResultKind::Evacuation | ResultKind::CampaignComplete => &["continue", "retry"],
    };
    for (index, item) in items.iter().enumerate() {
        let top = -2.55 - index as f32 * 1.1;
        ui::panel(
            scene,
            UiRect::new(
                VectorPoint::new(-5.9, top - 0.8),
                VectorPoint::new(5.9, top),
            ),
            *item == screen.focused_item(),
        );
        text(
            scene,
            font,
            localizer,
            match *item {
                "retry" => "ui.retry",
                "continue" => "ui.results.continue",
                _ => "ui.paused.return",
            },
            VectorPoint::new(-5.5, top - 0.5),
            0.29,
            11.0,
            TEXT,
        )?;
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

#[cfg(test)]
mod tests {
    use syringa_p::graphics::vector::Camera2;

    use crate::content::Id;
    use crate::health::DeathCause;
    use crate::results::ResultModel;

    use super::*;

    #[test]
    fn all_result_kinds_tessellate() {
        let font = VectorFont::neurocast().unwrap();
        let localizer =
            Localizer::from_json_catalog(include_str!("../content/locales/en.json")).unwrap();
        for kind in [
            ResultKind::Death(DeathCause::Damage),
            ResultKind::Evacuation,
            ResultKind::CampaignComplete,
        ] {
            let screen = ResultScreen::new(ResultModel {
                kind,
                title: "ui.results.title".to_owned(),
                detail: "ui.results.evacuated".to_owned(),
                attempt: 2,
                operator: Id("operator.arden".to_owned()),
                artifacts: vec![Id("artifact.arden_rifle".to_owned())],
            });
            let mut scene = Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1280.0, 720.0),
                    world_height: 12.0,
                },
            );
            draw_results(&mut scene, &font, &localizer, &screen).unwrap();
            assert!(!scene.tessellate().unwrap().indices.is_empty());
        }
    }
}
