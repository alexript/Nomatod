use std::process::ExitCode;
use std::sync::Arc;

use syringa_p::app::{
    EngineConfig, Frame, Game, PlatformEvent, WindowAction, WindowConfig, WindowSize, WindowState,
    run_game,
};
use syringa_p::audio::{
    AudioBus, AudioDebugOverlay, AudioEffects, AudioPanelSummary, EffectKind, EngineTelemetry,
    FmPatch, FmPreset, FmSynth, FormSection, Note, OutputMetricsSnapshot, Score, Sequencer,
    SongForm, Track, VoiceKind, note_event_ring,
};
use syringa_p::graphics::text::VectorFont;
use syringa_p::input::InputSnapshot;
use syringa_p::time::Tick;

const SAMPLE_RATE: u32 = 48_000;

struct EngineGraph {
    telemetry: Arc<EngineTelemetry>,
    music_synth: FmSynth,
    sfx_synth: FmSynth,
    sequencer: Sequencer,
    effects: AudioEffects,
    note_consumer: syringa_p::audio::NoteEventConsumer,
    note_buffer: Vec<syringa_p::audio::SequencerNoteEvent>,
    left: Vec<f32>,
    right: Vec<f32>,
    position: usize,
}

impl EngineGraph {
    fn new() -> Self {
        let telemetry = Arc::new(EngineTelemetry::new(131_072));
        telemetry.set_enabled(true);

        let mut music_synth = FmSynth::new(8, SAMPLE_RATE);
        music_synth.set_telemetry(VoiceKind::Music, Some(Arc::clone(&telemetry)));
        let _ = music_synth.note_on(FmPatch::electric_piano(), 261.63, 0.6);
        let _ = music_synth.note_on(FmPatch::bell(), 329.63, 0.4);

        let mut sfx_synth = FmSynth::new(4, SAMPLE_RATE);
        sfx_synth.set_telemetry(VoiceKind::Sfx, Some(Arc::clone(&telemetry)));
        let _ = sfx_synth.note_on(FmPatch::kick(), 100.0, 0.8);

        let pattern = Score {
            tempo_bpm: 132.0,
            ticks_per_beat: 4,
            loop_ticks: 16,
            tracks: vec![
                Track::from_notes(
                    0,
                    FmPreset::Bass,
                    &[
                        Note {
                            start_tick: 0,
                            duration_ticks: 3,
                            frequency: 110.0,
                            velocity: 0.8,
                        },
                        Note {
                            start_tick: 4,
                            duration_ticks: 3,
                            frequency: 130.81,
                            velocity: 0.8,
                        },
                        Note {
                            start_tick: 8,
                            duration_ticks: 3,
                            frequency: 146.83,
                            velocity: 0.8,
                        },
                    ],
                ),
                Track::from_notes(
                    1,
                    FmPreset::Lead,
                    &[Note {
                        start_tick: 0,
                        duration_ticks: 6,
                        frequency: 440.0,
                        velocity: 0.6,
                    }],
                ),
            ],
        };
        let form = SongForm {
            tempo_bpm: 132.0,
            ticks_per_beat: 4,
            patterns: vec![pattern],
            sections: vec![FormSection::new("main", 0, 4)],
            loop_form: true,
        };
        let mut sequencer = Sequencer::from_form(form, 8, SAMPLE_RATE).unwrap();
        sequencer.set_telemetry(Some(Arc::clone(&telemetry)));
        sequencer.set_cue_ids(Some(1), Some(2));
        let (producer, note_consumer) = note_event_ring(1_024);
        sequencer.set_note_event_tap(producer);

        let mut effects = AudioEffects::new(SAMPLE_RATE);
        effects.set_telemetry(Some(Arc::clone(&telemetry)));
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.35);
        effects.set_send(AudioBus::Music, EffectKind::Reverb, 0.3);

        let mut graph = Self {
            telemetry,
            music_synth,
            sfx_synth,
            sequencer,
            effects,
            note_consumer,
            note_buffer: Vec::with_capacity(256),
            left: Vec::with_capacity(2_048),
            right: Vec::with_capacity(2_048),
            position: 0,
        };
        graph.advance(0);
        graph
    }

    fn advance(&mut self, blocks: usize) {
        for block in 0..blocks.max(1) {
            let mut music = [0.0_f32; 512];
            let mut sfx = [0.0_f32; 512];
            let mut master = [0.0_f32; 512];
            self.music_synth.render(&mut music);
            self.sfx_synth.render(&mut sfx);
            self.sequencer.render(&mut master);
            self.effects.process_bus(AudioBus::Music, &mut master, 1);
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::MusicBus, &music);
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::SfxBus, &sfx);
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::DelayReturn, &master);
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::EffectOutput, &master);
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::EffectsInput, &music);
            for index in 0..512 {
                let mixed = (music[index] + sfx[index] * 0.7 + master[index] * 0.4) * 0.5;
                self.left.push(mixed);
                self.right.push(mixed * (0.85 + 0.1 * (block as f32).sin()));
            }
            self.telemetry
                .taps
                .push_pcm(syringa_p::audio::SignalSource::Master, &master[..]);
            self.telemetry.metrics.publish(&OutputMetricsSnapshot {
                underrun_count: 0,
                stream_errors: 0,
                render_block_ns: 2_600_000,
                budget_ns: 10_666_666,
                budget_overruns: 0,
            });
            self.note_buffer.clear();
            self.note_consumer.drain(&mut self.note_buffer);
            self.position += 512;
        }
    }

    fn left_samples(&self) -> &[f32] {
        &self.left[self.left.len().saturating_sub(1_024)..]
    }

    fn right_samples(&self) -> &[f32] {
        &self.right[self.right.len().saturating_sub(1_024)..]
    }
}

#[derive(Default)]
struct SmokeStats {
    presented: u32,
    live_sections: usize,
    recording_sections: usize,
    last_commands: usize,
}

struct AudioGraphsSmokeGame {
    overlay: AudioDebugOverlay,
    graph: EngineGraph,
    font: VectorFont<'static>,
    stats: std::rc::Rc<std::cell::RefCell<SmokeStats>>,
}

impl Game for AudioGraphsSmokeGame {
    fn update(&mut self, _tick: Tick, _input: &InputSnapshot) -> WindowAction {
        WindowAction::Continue
    }

    fn render(&mut self, _interpolation: f32, frame: &mut Frame) -> WindowAction {
        self.graph.advance(4);
        self.overlay.update_from_telemetry(
            &self.graph.telemetry,
            self.graph.left_samples(),
            self.graph.right_samples(),
        );
        self.overlay.push_note_events(&self.graph.note_buffer);
        let summary: AudioPanelSummary = self.overlay.draw_overlay(&self.font, frame.scene_mut());
        let mut stats = self.stats.borrow_mut();
        stats.last_commands = summary.commands_added;
        if stats.presented < 10 {
            if summary.sections_drawn == 9 {
                stats.live_sections = summary.sections_drawn;
            }
        } else if summary.sections_drawn == 9 {
            stats.recording_sections = summary.sections_drawn;
        }
        WindowAction::Continue
    }

    fn event(&mut self, event: PlatformEvent, _state: &WindowState) -> WindowAction {
        match event {
            PlatformEvent::CloseRequested => WindowAction::Exit,
            PlatformEvent::FramePresented => {
                let next = {
                    let mut stats = self.stats.borrow_mut();
                    stats.presented += 1;
                    stats.presented
                };
                match next {
                    10 => {
                        self.overlay
                            .set_mode(syringa_p::audio::OverlayMode::Recording);
                        self.overlay.seek_seconds(0.25);
                        self.overlay.zoom(1.4);
                    }
                    18 => {
                        self.overlay.seek_seconds(0.6);
                        self.overlay.zoom(0.8);
                    }
                    24 => return WindowAction::Exit,
                    _ => {}
                }
                WindowAction::Continue
            }
            _ => WindowAction::Continue,
        }
    }
}

fn run_smoke() -> Result<String, String> {
    let mut graph = EngineGraph::new();
    for _ in 0..400 {
        graph.advance(1);
    }
    let mut overlay = AudioDebugOverlay::new(SAMPLE_RATE, 4.0);
    overlay.set_enabled(true);
    let chunk_len = graph.left.len().min(SAMPLE_RATE as usize * 2);
    let left_start = graph.left.len() - chunk_len;
    let right_start = graph.right.len() - chunk_len;
    overlay.update_from_telemetry(
        &graph.telemetry,
        &graph.left[left_start..],
        &graph.right[right_start..],
    );

    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    let standalone = overlay.to_scene(&font, (1600.0, 1000.0), 16.0);
    let mesh = standalone.tessellate().map_err(|error| error.to_string())?;
    if mesh.indices.is_empty() {
        return Err("standalone audio graphs panel produced empty mesh".to_owned());
    }

    let stats = std::rc::Rc::new(std::cell::RefCell::new(SmokeStats::default()));
    let game = AudioGraphsSmokeGame {
        overlay,
        graph,
        font,
        stats: std::rc::Rc::clone(&stats),
    };
    run_game(
        EngineConfig {
            window: WindowConfig {
                title: "syringa-p audio graphs renderer smoke".to_owned(),
                size: WindowSize::new(1600, 1000),
                resizable: false,
                cursor_visible: true,
            },
            ..EngineConfig::default()
        },
        game,
    )
    .map_err(|error| error.to_string())?;

    let stats = stats.borrow();
    if stats.live_sections != 9 || stats.recording_sections != 9 {
        return Err(format!(
            "mode sections incomplete: live={} recording={}",
            stats.live_sections, stats.recording_sections
        ));
    }
    Ok(format!(
        "Audio graphs Renderer smoke passed: presented={} frames, live_sections={}, recording_sections={}, last_commands={}",
        stats.presented, stats.live_sections, stats.recording_sections, stats.last_commands
    ))
}

fn main() -> ExitCode {
    match run_smoke() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio graphs Renderer smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
