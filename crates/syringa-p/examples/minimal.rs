//! Opens a vector window, generates FM audio offline, and exits after three frames.

use std::error::Error;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::audio::{FmPatch, FmSynth};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Fill, Paint, Stroke, Transform2, VectorPath, VectorPoint};
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

struct MinimalExample {
    presented: u8,
}

impl MinimalExample {
    fn new() -> Result<Self, &'static str> {
        let mut synth = FmSynth::new(4, 48_000);
        let note = synth.note_on(FmPatch::bell(), 440.0, 0.5);
        let mut samples = [0.0; 256];
        synth.render(&mut samples);
        synth.note_off(note);
        if !samples
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
            || !samples.iter().any(|sample| sample.abs() > 0.001)
        {
            return Err("FM synthesis produced invalid samples");
        }
        println!(
            "Generated {} FM samples without recorded audio",
            samples.len()
        );
        Ok(Self { presented: 0 })
    }
}

impl Game for MinimalExample {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let scene = frame.scene_mut();
        scene.clear = Color::rgba(0.043, 0.063, 0.094, 1.0);
        scene.draw(
            VectorPath::circle(VectorPoint::new(-1.5, 0.0), 1.5),
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.333, 0.867, 0.878, 1.0),
                width: 0.12,
            }),
        );
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(0.5, -1.0), VectorPoint::new(2.5, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.882, 0.725, 0.416, 1.0),
            }),
        );
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::FramePresented => {
                self.presented += 1;
                if self.presented >= 3 {
                    WindowAction::Exit
                } else {
                    WindowAction::Continue
                }
            }
            PlatformEvent::CloseRequested => WindowAction::Exit,
            _ => WindowAction::Continue,
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let example = MinimalExample::new()?;
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: "syringa-p minimal example".to_owned(),
                size: WindowSize::new(800, 450),
                ..WindowConfig::default()
            },
            ..EngineConfig::default()
        },
        example,
    )?;
    println!("Presented three vector frames");
    Ok(())
}
