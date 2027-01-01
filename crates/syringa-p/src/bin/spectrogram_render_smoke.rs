use std::process::ExitCode;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::audio::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramFrequencyScale,
    SpectrogramProfile, SpectrogramSceneOptions, SpectrogramTolerances,
};
use syringa_p::audio::{FmPatch, FmSynth, OfflineAudioRenderer};
use syringa_p::graphics::text::VectorFont;
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

const SAMPLE_RATE: u32 = 48_000;

struct SpectrogramSmokeGame {
    log_view: Spectrogram,
    linear_view: Spectrogram,
    font: VectorFont<'static>,
    options: SpectrogramSceneOptions,
    presented: u32,
}

impl Game for SpectrogramSmokeGame {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        let view = if self.presented % 8 < 6 {
            &self.log_view
        } else {
            &self.linear_view
        };
        view.draw_into(&self.font, frame.scene_mut(), &self.options);
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            PlatformEvent::FramePresented => {
                self.presented += 1;
                if self.presented >= 16 {
                    WindowAction::Exit
                } else {
                    WindowAction::Continue
                }
            }
            _ => WindowAction::Continue,
        }
    }
}

fn run_smoke() -> Result<String, String> {
    let mut synth = FmSynth::new(4, SAMPLE_RATE);
    let _ = synth.note_on(FmPatch::electric_piano(), 293.66, 0.6);
    let mut renderer = OfflineAudioRenderer::new(SAMPLE_RATE, 512);
    let audio = renderer.render_synth_with(
        &mut synth,
        (SAMPLE_RATE * 3) as usize,
        512,
        |position, synth| {
            if position == (SAMPLE_RATE / 2) as u64 {
                let _ = synth.note_on(FmPatch::bell(), 440.0, 0.4);
            }
        },
    );
    let peak = audio
        .samples
        .iter()
        .fold(0.0_f32, |acc, s| acc.max(s.abs()));
    let mono: Vec<f32> = audio
        .samples
        .chunks(audio.channels as usize)
        .map(|frame| {
            let avg = frame.iter().sum::<f32>() / frame.len() as f32;
            avg * (0.45 / peak.max(1e-6))
        })
        .collect();

    let config = SpectrogramAnalyzer::new();
    let mut analyzer = config;
    let log_view = analyzer.from_samples(&mono, &SpectrogramConfig::default());
    let linear_view = analyzer.from_samples(
        &mono,
        &SpectrogramConfig {
            scale: SpectrogramFrequencyScale::Linear,
            min_freq_hz: 0.0,
            ..SpectrogramConfig::default()
        },
    );

    let profile = SpectrogramProfile::from_samples(
        &mono,
        &SpectrogramConfig::default(),
        SpectrogramTolerances::default(),
    );
    let clean = log_view.compare_with_profile(&mono, &profile);
    if !clean.passed {
        return Err(format!(
            "clean signal failed profile check: {:?}",
            clean.failures
        ));
    }

    let options = SpectrogramSceneOptions {
        width: 960.0,
        height: 600.0,
        ..SpectrogramSceneOptions::default()
    };
    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    let scene = log_view.to_scene(&font, &options);
    let mesh = scene.tessellate().map_err(|error| error.to_string())?;
    if mesh.indices.is_empty() {
        return Err("spectrogram scene produced empty mesh".to_owned());
    }
    let batch = log_view
        .to_batched_scene(&font, &options)
        .map_err(|error| error.to_string())?;
    if batch.mesh.indices.is_empty() {
        return Err("spectrogram batch produced empty mesh".to_owned());
    }

    let svg_path = log_view
        .save_to_diagnostics("spectrogram-render-smoke.svg", &options)
        .map_err(|error| error.to_string())?;
    let svg_bytes = std::fs::metadata(&svg_path)
        .map_err(|error| error.to_string())?
        .len();

    run_game(
        EngineConfig {
            window: WindowConfig {
                title: "syringa-p spectrogram renderer smoke".to_owned(),
                size: WindowSize::new(960, 600),
                resizable: false,
                cursor_visible: true,
            },
            ..EngineConfig::default()
        },
        SpectrogramSmokeGame {
            log_view,
            linear_view,
            font,
            options,
            presented: 0,
        },
    )
    .map_err(|error| error.to_string())?;

    Ok(format!(
        "Spectrogram Renderer smoke passed: presented=16 frames, scene_commands={}, batch_indices={}, svg_bytes={svg_bytes}",
        scene.commands.len(),
        batch.mesh.indices.len()
    ))
}

fn main() -> ExitCode {
    match run_smoke() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Spectrogram Renderer smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
