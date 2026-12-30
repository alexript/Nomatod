use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, Transform2, VectorPoint};
use syringa_p::input::InputSnapshot;

use crate::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use crate::content::{GaitStyle, Id};
use crate::enemy_visual::{EnemyDebugDraw, draw_enemy};
use crate::hud::HudPresenter;
use crate::hud_visual::draw_hud;
use crate::level1_visual::draw_level1_environment;
use crate::localization::Localizer;
use crate::vertical_slice::{VerticalSliceEvent, VerticalSliceRoom};

#[derive(Debug, Clone)]
pub struct GameplayRenderer {
    character: CharacterAnimation,
    hud: HudPresenter,
}

impl GameplayRenderer {
    pub fn new(gait: GaitStyle) -> Self {
        Self {
            character: CharacterAnimation::new(OperatorAnimationProfile::for_gait(gait)),
            hud: HudPresenter::default(),
        }
    }

    pub fn render(
        &mut self,
        scene: &mut Scene,
        room: &mut VerticalSliceRoom,
        font: &VectorFont<'_>,
        localizer: &Localizer,
        input: &InputSnapshot,
    ) -> Result<(), String> {
        draw_level1_environment(scene, room.level(), &room.compiled().interactions);
        let body = room.player_body();
        let center = VectorPoint::new(
            (body.min.x + body.max.x) * 0.5,
            (body.min.y + body.max.y) * 0.5,
        );
        scene.camera.center = VectorPoint::new(center.x.clamp(6.0, 18.0), 5.0);
        self.character.update(CharacterVisualState {
            speed: room.session().movement.character.velocity.x,
            grounded: room.session().movement.character.grounded,
            attacking: room.events().iter().any(|event| {
                matches!(
                    event,
                    VerticalSliceEvent::ShotFired | VerticalSliceEvent::SpecialUsed(_)
                )
            }),
            hit: room
                .events()
                .iter()
                .any(|event| matches!(event, VerticalSliceEvent::PlayerDamaged(_))),
        });
        self.character.step();
        self.character.draw(
            scene,
            Transform2 {
                translation: VectorPoint::new(body.min.x, body.min.y),
                scale: VectorPoint::new(1.0, 1.45),
                ..Transform2::IDENTITY
            },
        );
        if room.level().order == 1 {
            draw_enemy(scene, room.enemy(), EnemyDebugDraw::default());
        }
        if let Some(encounter) = room.biome1_mut() {
            encounter.draw(scene);
        }
        if let Some(encounter) = room.biome2_mut() {
            encounter.draw(scene);
        }
        if let Some(encounter) = room.biome3_mut() {
            encounter.draw(scene);
        }
        if let Some(encounter) = room.biome4_mut() {
            encounter.draw(scene);
        }
        if let Some(encounter) = room.biome5_mut() {
            encounter.draw(scene);
        }
        self.sync_boss(room);
        let model = self.hud.sync(room, input);
        let mut ui = Scene::new(
            scene.clear,
            Camera2 {
                center: VectorPoint::default(),
                viewport: scene.camera.viewport,
                world_height: scene.camera.world_height,
            },
        );
        draw_hud(&mut ui, font, localizer, &model)?;
        for mut command in ui.commands {
            command.transform.translation.x += scene.camera.center.x;
            command.transform.translation.y += scene.camera.center.y;
            scene.commands.push(command);
        }
        Ok(())
    }

    fn sync_boss(&mut self, room: &VerticalSliceRoom) {
        if let Some(boss) = room.biome2().and_then(|encounter| encounter.boss()) {
            if boss.active() {
                self.hud.set_boss(
                    Id("enemy.boss_relay_warden".to_owned()),
                    boss.actor().ai().health().current,
                    boss.actor().ai().health().maximum,
                );
                return;
            }
        }
        if let Some(boss) = room.biome4().and_then(|encounter| encounter.boss()) {
            if boss.active() {
                self.hud.set_boss(
                    Id("enemy.boss_forge_colossus".to_owned()),
                    boss.actor().ai().health().current,
                    boss.actor().ai().health().maximum,
                );
                return;
            }
        }
        self.hud.clear_boss();
    }
}
