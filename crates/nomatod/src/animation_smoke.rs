use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::character_animation::{
    CharacterAnimation, CharacterVisualState, OperatorAnimationProfile,
};
use nomatod::content::GaitStyle;
use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowState, run_game,
};
use syringa_p::graphics::vector::{Transform2, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    events: usize,
    meshes_valid: bool,
}

struct AnimationSmoke {
    animations: Vec<CharacterAnimation>,
    tick: u64,
    stats: Rc<RefCell<SmokeStats>>,
}

impl Game for AnimationSmoke {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        let visual = match self.tick {
            0..=29 => CharacterVisualState {
                speed: 1.0,
                ..CharacterVisualState::default()
            },
            30..=59 => CharacterVisualState {
                grounded: false,
                ..CharacterVisualState::default()
            },
            60..=89 => CharacterVisualState {
                attacking: true,
                ..CharacterVisualState::default()
            },
            90..=119 => CharacterVisualState {
                hit: true,
                ..CharacterVisualState::default()
            },
            _ => CharacterVisualState::default(),
        };
        self.tick += 1;
        for animation in &mut self.animations {
            animation.update(visual);
            self.stats.borrow_mut().events += animation.step().len();
        }
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        for (index, animation) in self.animations.iter().enumerate() {
            animation.draw(
                frame.scene_mut(),
                Transform2 {
                    translation: VectorPoint::new(-6.0 + index as f32 * 2.0, -1.0),
                    ..Transform2::IDENTITY
                },
            );
        }
        self.stats.borrow_mut().meshes_valid = frame
            .scene()
            .tessellate()
            .is_ok_and(|mesh| !mesh.indices.is_empty());
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        if event == PlatformEvent::FramePresented {
            let mut stats = self.stats.borrow_mut();
            stats.presented += 1;
            if stats.presented >= 60 {
                return WindowAction::Exit;
            }
        }
        WindowAction::Continue
    }
}

pub fn run() -> ExitCode {
    let stats = Rc::new(RefCell::new(SmokeStats::default()));
    let animations = [
        GaitStyle::Precise,
        GaitStyle::Graceful,
        GaitStyle::Heavy,
        GaitStyle::Aggressive,
        GaitStyle::Mechanical,
        GaitStyle::Balanced,
    ]
    .into_iter()
    .map(|gait| CharacterAnimation::new(OperatorAnimationProfile::for_gait(gait)))
    .collect();
    let game = AnimationSmoke {
        animations,
        tick: 0,
        stats: Rc::clone(&stats),
    };
    let config = EngineConfig {
        window: WindowConfig {
            title: "Nomatod animation smoke".to_owned(),
            ..WindowConfig::default()
        },
        ..EngineConfig::default()
    };
    let result = run_game(config, game);
    let stats = stats.borrow();
    match result {
        Ok(()) if stats.meshes_valid && stats.events > 0 && stats.presented >= 60 => {
            println!(
                "Animation smoke passed: six vector rigs, run/jump/attack/hit, {} events",
                stats.events
            );
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!("Animation smoke invariant failed");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
