use syringa_p::input::InputSnapshot;
use syringa_p::physics::{Aabb, Vec2};

use crate::content::{Id, InteractiveKind, TextKey};
use crate::ui_navigation::PromptModel;
use crate::vertical_slice::{VerticalSliceEvent, VerticalSliceRoom};

const NOTICE_TICKS: u16 = 180;
const TUTORIAL_TICKS: u16 = 300;

#[derive(Debug, Clone, PartialEq)]
pub struct BossHudModel {
    pub id: Id,
    pub current_health: u32,
    pub maximum_health: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorialModel {
    pub message: TextKey,
    pub navigation_prompt: TextKey,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HudModel {
    pub current_health: u32,
    pub maximum_health: u32,
    pub energy: f32,
    pub maximum_energy: f32,
    pub energy_fraction: f32,
    pub weapon: Option<Id>,
    pub artifact_notice: Option<Id>,
    pub checkpoint_notice: Option<Id>,
    pub boss: Option<BossHudModel>,
    pub context_prompt: Option<TextKey>,
    pub operator_quote: Option<TextKey>,
    pub tutorial: Option<TutorialModel>,
}

#[derive(Debug, Clone)]
struct Notice {
    id: Id,
    remaining: u16,
}

#[derive(Debug, Clone)]
struct Quote {
    key: TextKey,
    remaining: u16,
}

#[derive(Debug, Clone)]
pub struct HudPresenter {
    artifact: Option<Notice>,
    checkpoint: Option<Notice>,
    quote: Option<Quote>,
    boss: Option<BossHudModel>,
    tutorial_remaining: u16,
    prompts: PromptModel,
    last_event_stamp: Option<(u64, u32, usize)>,
}

impl Default for HudPresenter {
    fn default() -> Self {
        Self {
            artifact: None,
            checkpoint: None,
            quote: None,
            boss: None,
            tutorial_remaining: TUTORIAL_TICKS,
            prompts: PromptModel::default(),
            last_event_stamp: None,
        }
    }
}

impl HudPresenter {
    pub fn sync(&mut self, room: &VerticalSliceRoom, input: &InputSnapshot) -> HudModel {
        self.prompts.update(input);
        tick_notice(&mut self.artifact);
        tick_notice(&mut self.checkpoint);
        if let Some(quote) = &mut self.quote {
            quote.remaining = quote.remaining.saturating_sub(1);
            if quote.remaining == 0 {
                self.quote = None;
            }
        }
        self.tutorial_remaining = self.tutorial_remaining.saturating_sub(1);
        let stamp = (
            room.session().runtime.tick,
            room.session().attempts,
            room.events().len(),
        );
        if self.last_event_stamp != Some(stamp) {
            self.process_events(room);
            self.last_event_stamp = Some(stamp);
        }
        let session = room.session();
        let weapon = room.inventory().active_weapon();
        let tutorial = (self.tutorial_remaining > 0).then(|| TutorialModel {
            message: "ui.tutorial.movement".to_owned(),
            navigation_prompt: self.prompts.prompts().navigate.to_owned(),
        });
        HudModel {
            current_health: session.health.current,
            maximum_health: session.health.maximum,
            energy: weapon.map_or(0.0, |weapon| weapon.energy()),
            maximum_energy: room.inventory().active_stats().maximum_energy,
            energy_fraction: weapon.map_or(0.0, |weapon| weapon.energy_fraction()),
            weapon: room.inventory().active_weapon_artifact().cloned(),
            artifact_notice: self.artifact.as_ref().map(|notice| notice.id.clone()),
            checkpoint_notice: self.checkpoint.as_ref().map(|notice| notice.id.clone()),
            boss: self.boss.clone(),
            context_prompt: context_prompt(room),
            operator_quote: self.quote.as_ref().map(|quote| quote.key.clone()),
            tutorial,
        }
    }

    pub fn set_boss(&mut self, id: Id, current_health: u32, maximum_health: u32) {
        self.boss = (current_health > 0 && maximum_health > 0).then_some(BossHudModel {
            id,
            current_health: current_health.min(maximum_health),
            maximum_health,
        });
    }

    pub fn update_boss_health(&mut self, current_health: u32) {
        if let Some(boss) = &mut self.boss {
            if current_health == 0 {
                self.boss = None;
            } else {
                boss.current_health = current_health.min(boss.maximum_health);
            }
        }
    }

    pub fn clear_boss(&mut self) {
        self.boss = None;
    }

    pub fn reset_tutorial(&mut self) {
        self.tutorial_remaining = TUTORIAL_TICKS;
    }

    fn process_events(&mut self, room: &VerticalSliceRoom) {
        for event in room.events() {
            match event {
                VerticalSliceEvent::ArtifactPickedUp(id) => {
                    self.artifact = Some(Notice {
                        id: id.clone(),
                        remaining: NOTICE_TICKS,
                    });
                    self.set_quote(room, 0);
                }
                VerticalSliceEvent::CheckpointActivated(id) => {
                    self.checkpoint = Some(Notice {
                        id: id.clone(),
                        remaining: NOTICE_TICKS,
                    });
                }
                VerticalSliceEvent::PlayerDamaged(_) => self.set_quote(room, 1),
                VerticalSliceEvent::EnemyDefeated(_)
                | VerticalSliceEvent::PlayerDied(_)
                | VerticalSliceEvent::Evacuated => self.set_quote(room, 2),
                VerticalSliceEvent::AttemptRestarted(_) => {
                    self.artifact = None;
                    self.checkpoint = None;
                    self.quote = None;
                    self.boss = None;
                    self.reset_tutorial();
                }
                _ => {}
            }
        }
    }

    fn set_quote(&mut self, room: &VerticalSliceRoom, index: usize) {
        let quotes = &room.operator().quotes;
        if let Some(key) = quotes.get(index).or_else(|| quotes.first()) {
            self.quote = Some(Quote {
                key: key.clone(),
                remaining: NOTICE_TICKS,
            });
        }
    }
}

fn tick_notice(notice: &mut Option<Notice>) {
    if let Some(current) = notice {
        current.remaining = current.remaining.saturating_sub(1);
        if current.remaining == 0 {
            *notice = None;
        }
    }
}

fn context_prompt(room: &VerticalSliceRoom) -> Option<TextKey> {
    let player = room.player_body();
    if overlaps(player, room.level().extraction.bounds) {
        return Some("ui.evacuation.available".to_owned());
    }
    room.level()
        .interactives
        .iter()
        .find(|interactive| overlaps(player, interactive.zone.bounds))
        .map(|interactive| match &interactive.kind {
            InteractiveKind::Trigger { .. } | InteractiveKind::Door { .. } => {
                "ui.hud.prompt.interact".to_owned()
            }
            InteractiveKind::Pickup { .. } => "ui.hud.prompt.pickup".to_owned(),
            InteractiveKind::Checkpoint { .. } => "ui.hud.prompt.checkpoint".to_owned(),
            InteractiveKind::BossZone { .. } => "ui.hud.prompt.boss".to_owned(),
        })
}

fn overlaps(player: Aabb, bounds: crate::content::Rect) -> bool {
    player.overlaps(Aabb::new(
        Vec2::new(bounds.min.x, bounds.min.y),
        Vec2::new(bounds.max.x, bounds.max.y),
    ))
}

#[cfg(test)]
mod tests {
    use syringa_p::input::{GamepadButton, GamepadId, Input};

    use crate::movement::MovementInput;
    use crate::vertical_slice::VerticalSliceInput;

    use super::*;

    #[test]
    fn hud_reads_real_vitals_weapon_context_and_device_prompts() {
        let room = VerticalSliceRoom::load_embedded().unwrap();
        let mut presenter = HudPresenter::default();
        let mut input = Input::new();
        let model = presenter.sync(&room, &input.snapshot());
        assert_eq!(model.current_health, room.session().health.current);
        assert_eq!(model.maximum_health, room.session().health.maximum);
        assert_eq!(model.weapon.unwrap().0, "artifact.arden_rifle");
        assert_eq!(model.maximum_energy, 100.0);
        assert_eq!(
            model.tutorial.unwrap().navigation_prompt,
            "ui.prompt.keyboard.navigate"
        );

        let mut gamepad = Input::new();
        let id = GamepadId(2);
        gamepad.connect_gamepad(id);
        gamepad.set_gamepad_button(id, GamepadButton::DPadUp, true);
        let model = presenter.sync(&room, &gamepad.snapshot());
        assert_eq!(
            model.tutorial.unwrap().navigation_prompt,
            "ui.prompt.gamepad.navigate"
        );
    }

    #[test]
    fn artifact_checkpoint_quotes_and_boss_have_bounded_lifetimes() {
        let mut room = VerticalSliceRoom::load_embedded().unwrap();
        let mut input = Input::new();
        let mut presenter = HudPresenter::default();
        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(9.1, 1.0), Vec2::new(9.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        let model = presenter.sync(&room, &input.snapshot());
        assert_eq!(model.artifact_notice.unwrap().0, "artifact.stabilizer");
        assert_eq!(model.operator_quote.unwrap(), "operator.arden.quote.1");
        presenter.set_boss(Id("boss.test".to_owned()), 80, 100);
        presenter.update_boss_health(60);
        assert_eq!(presenter.boss.as_ref().unwrap().current_health, 60);
        presenter.update_boss_health(0);
        assert!(presenter.boss.is_none());

        room.session_mut().movement.character.body =
            Aabb::new(Vec2::new(14.1, 1.0), Vec2::new(14.95, 2.9));
        room.step(VerticalSliceInput::default()).unwrap();
        let model = presenter.sync(&room, &input.snapshot());
        assert_eq!(model.checkpoint_notice.unwrap().0, "checkpoint.mid");
        assert_eq!(model.context_prompt.unwrap(), "ui.hud.prompt.checkpoint");
        for _ in 0..NOTICE_TICKS - 1 {
            let model = presenter.sync(&room, &input.snapshot());
            assert_eq!(
                model.checkpoint_notice.as_ref().map(|id| id.0.as_str()),
                Some("checkpoint.mid")
            );
        }
        assert!(
            presenter
                .sync(&room, &input.snapshot())
                .checkpoint_notice
                .is_none()
        );
    }

    #[test]
    fn tutorial_does_not_change_fixed_tick_input_or_gameplay_results() {
        let mut with_hud = VerticalSliceRoom::load_embedded().unwrap();
        let mut without_hud = with_hud.clone();
        let mut presenter = HudPresenter::default();
        let mut input = Input::new();
        for frame in 0..3 {
            let step = VerticalSliceInput {
                movement: MovementInput {
                    move_x: 1.0,
                    jump_pressed: frame == 1,
                    jump_held: frame >= 1,
                    drop_pressed: false,
                },
                fire: frame == 2,
                ..VerticalSliceInput::default()
            };
            assert!(
                presenter
                    .sync(&with_hud, &input.snapshot())
                    .tutorial
                    .is_some()
            );
            with_hud.step(step).unwrap();
            without_hud.step(step).unwrap();
            assert_eq!(with_hud.player_body(), without_hud.player_body());
            assert_eq!(with_hud.events(), without_hud.events());
            assert_eq!(
                with_hud.inventory().active_weapon().unwrap().energy(),
                without_hud.inventory().active_weapon().unwrap().energy()
            );
        }
    }
}
