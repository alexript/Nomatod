//! Standalone music and SFX editor built only on the `syringa-p` engine crate.
//!
//! UI approach: native window and fixed-tick loop via `syringa_p::app::run_game`,
//! vector geometry through `Scene`/`VectorPath` tessellated by the engine's wgpu
//! renderer, text outlines through `VectorFont::neurocast()`/`TextRun`, and full
//! keyboard and gamepad navigation via `InputSnapshot` (mouse optional).

use syringa_p::audio::spectrogram::{Spectrogram, SpectrogramAnalyzer, SpectrogramConfig};
use syringa_p::audio::telemetry::{EffectsSnapshot, OutputMetricsSnapshot};
use syringa_p::audio::viz::{
    AudioGraphWindow, BusLevels, EffectReturnLevels, LiveAudioBuffer, VoiceHistorySample,
    VoicePanelOptions, draw_voice_polyphony_panel, note_spans_from_events,
};
use syringa_p::audio::{
    AudioOutput, FmNoteId, FmPatch, FmPreset, FmSynth, SequencerNoteEvent, SequencerSnapshot,
    VoiceKind, VoiceSnapshot,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::ui::UiRect;
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};
use syringa_p::input::{ButtonState, GamepadButton, InputSnapshot, Key};
use syringa_p::physics::Vec2;

pub mod acceptance;
pub mod capabilities;
pub mod cli;
pub mod export;
pub mod live_engine;
pub mod mixer_fx;
pub mod native_live;
pub mod patch_lab;
pub mod pointer;
pub mod pointer_smoke;
pub mod project;
pub mod resource_e2e;
pub mod resource_smoke;
pub mod resource_store;
pub mod score_view;
pub mod sfx_lab;
pub mod visualization;

#[cfg(test)]
mod pointer_ui_tests;
#[cfg(test)]
mod resource_ui_tests;

use std::path::{Path, PathBuf};
use std::time::Instant;
use syringa_p::audio::resources::{PatchResource, preset_resource_id};

pub use acceptance::{AcceptanceReport, run_editor_acceptance_scenario};
pub use capabilities::{
    CAPABILITY_BINDINGS, CAPABILITY_COUNT, CapabilityBinding, capability_binding, panel_key_hints,
};
pub use cli::{EDITOR_CLI_USAGE, EditorCliOptions, EditorRunMode, parse_editor_cli};
pub use export::{EditorExportOptions, EditorExportPaths, ExportRenderResult};
pub use live_engine::{
    BarPosition, LiveAudioCore, LiveRenderChunk, StealDemoKind, StealDemoResult, TransportStatus,
};
pub use mixer_fx::{BusFxParams, FxMixerParam, MixerFxSettings};
pub use native_live::{NativeLiveAudio, NativeLiveSnapshot};
pub use patch_lab::{PatchInspector, PatchInspectorScope, PatchLibrary, PatchParam};
pub use pointer::{PointerDispatcher, PointerEvent, PointerTarget};
use project::semitone_shift as shift_semitones;
pub use project::{
    EditorPattern, EditorProject, EditorSection, EditorTrack, is_energetic_tempo, pitch_label,
    semitone_shift,
};
pub use resource_e2e::{
    ResourceE2eOptions, ResourceE2eReport, WavComparison, compare_wav_samples,
    run_resource_e2e_verification,
};
pub use resource_smoke::{
    ResourceSmokeReport, fnv1a_hash_u64, run_resource_smoke, sample_music_resource_for_smoke,
};
pub use resource_store::{
    ResourceDocument, ResourceKind, ResourceValue, ResourceWorkspace, atomic_write_bytes,
};
pub use sfx_lab::{SfxAuditionRender, SfxEditorModel, SfxLayeredPreview, SfxParam};
pub use visualization::{GraphViewState, OverviewGraphPage};

/// Group of engine capabilities tracked by the editor coverage checklist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityGroup {
    FmPatch,
    Effects,
    Mixer,
    VoiceLimitAndStealing,
    Sequencer,
    Polyphony,
    SfxInstructions,
}

impl CapabilityGroup {
    pub const ALL: [Self; 7] = [
        Self::FmPatch,
        Self::Effects,
        Self::Mixer,
        Self::VoiceLimitAndStealing,
        Self::Sequencer,
        Self::Polyphony,
        Self::SfxInstructions,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::FmPatch => "FM patches",
            Self::Effects => "Effects",
            Self::Mixer => "Mixer",
            Self::VoiceLimitAndStealing => "Voice limit / stealing",
            Self::Sequencer => "Sequencer",
            Self::Polyphony => "4-8 simultaneous voices",
            Self::SfxInstructions => "SFX instructions",
        }
    }
}

/// One engine API capability the editor must expose in its creative tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineCapability {
    pub group: CapabilityGroup,
    pub feature: &'static str,
    pub engine_api: &'static str,
}

/// Explicit checklist of syringa-p audio capabilities covered by the editor.
pub const ENGINE_CAPABILITY_REGISTRY: &[EngineCapability] = &[
    cap(
        CapabilityGroup::FmPatch,
        "Operator frequency ratios",
        "FmOperator::ratio",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Operator detune in cents",
        "FmOperator::detune_cents",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Operator output levels",
        "FmOperator::level",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Operator ADSR envelopes",
        "Adsr / Envelope",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Modulation algorithms and matrix",
        "FmAlgorithm / FmPatch::modulation",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Self-modulation feedback",
        "FmOperator::feedback",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Velocity and velocity sensitivity",
        "FmPatch::velocity_sensitivity",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "LFO vibrato, tremolo, rate, delay",
        "LfoSettings",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Pitch envelope and glissando",
        "PitchEnvelope",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Voice stereo pan",
        "FmPatch::pan / FmSynth::set_note_pan",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Per-voice effect sends",
        "FmPatch::sends / EffectSends",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Operator noise mix",
        "FmOperator::noise_level",
    ),
    cap(
        CapabilityGroup::FmPatch,
        "Patch validation and JSON schema",
        "FmPatch::validate / PatchResource",
    ),
    cap(
        CapabilityGroup::Effects,
        "Delay time, feedback, mix",
        "DelayParameters",
    ),
    cap(
        CapabilityGroup::Effects,
        "Delay feedback limit 0..=0.85",
        "AudioEffects::set_delay_parameters",
    ),
    cap(
        CapabilityGroup::Effects,
        "Reverb room size, damping, mix",
        "ReverbParameters",
    ),
    cap(
        CapabilityGroup::Effects,
        "Distortion drive and mix",
        "DistortionParameters",
    ),
    cap(
        CapabilityGroup::Effects,
        "Music and SFX bus sends",
        "AudioEffects::set_send",
    ),
    cap(
        CapabilityGroup::Effects,
        "Effect bypass switches",
        "AudioEffects::set_bypass",
    ),
    cap(
        CapabilityGroup::Effects,
        "Per-voice send mixing",
        "FmSynth::mix_stereo",
    ),
    cap(
        CapabilityGroup::Mixer,
        "Music bus volume",
        "AudioOutput::set_music_volume",
    ),
    cap(
        CapabilityGroup::Mixer,
        "SFX bus volume",
        "AudioOutput::set_sfx_volume",
    ),
    cap(
        CapabilityGroup::Mixer,
        "Master mute and bounded output",
        "AudioOutput::set_muted",
    ),
    cap(
        CapabilityGroup::Mixer,
        "Per-voice linear/equal-power pan",
        "VoiceSpec::pan / FmVoice::set_pan",
    ),
    cap(
        CapabilityGroup::Mixer,
        "Separate Music and SFX buses",
        "StereoMixer::mix_buses",
    ),
    cap(
        CapabilityGroup::VoiceLimitAndStealing,
        "Configurable polyphony limit",
        "FmSynth::set_polyphony_limit",
    ),
    cap(
        CapabilityGroup::VoiceLimitAndStealing,
        "Smooth 8 ms fade voice stealing",
        "FmVoice::fade_out / FmSynth::note_on",
    ),
    cap(
        CapabilityGroup::VoiceLimitAndStealing,
        "Releasing voices stolen first",
        "FmVoice::is_releasing",
    ),
    cap(
        CapabilityGroup::VoiceLimitAndStealing,
        "SFX protected from music stealing",
        "FmSynth::note_on_role / VoiceKind",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Independent tracks and channels",
        "Score::tracks / Track::channel",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Tempo and energetic 120-180 BPM band",
        "Score::tempo_bpm / is_energetic_tempo",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Notes and integer tick durations",
        "Note::start_tick / duration_ticks",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Note velocity",
        "Note::velocity",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Triplets, syncopation, dotted ticks",
        "Score::ticks_for_beats",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Loops and loop-boundary switches",
        "Score::loop_ticks / Sequencer::switch_at_loop",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Sections, repeats, variations, form loop",
        "SongForm / FormSection",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Section jump and form transitions",
        "Sequencer::switch_section_at_boundary",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Polyphonic lanes and chords",
        "Track::from_polyphonic_notes / NoteOnLane",
    ),
    cap(
        CapabilityGroup::Sequencer,
        "Custom patch slots",
        "ProgramSlot / from_form_with_patches",
    ),
    cap(
        CapabilityGroup::Polyphony,
        "Simultaneous 4-8 FM voices budget",
        "FmSynth with polyphony_limit 4..=8",
    ),
    cap(
        CapabilityGroup::Polyphony,
        "8-track simultaneous sequencing",
        "Sequencer::from_form 8 tracks",
    ),
    cap(
        CapabilityGroup::Polyphony,
        "Stereo multi-voice rendering",
        "FmSynth::render_stereo / mix_stereo",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX generator patch instructions",
        "SfxResource::patch / FmPatch",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX ADSR envelope override",
        "SfxResource::envelope",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX duration, cooldown, priority metadata",
        "SfxResource duration/cooldown/priority",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX category, volume, velocity, variations",
        "SfxResource category/volume/variation",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX role playback on FmSynth and AudioOutput",
        "FmSynth::note_on_role / start_fm_patch",
    ),
    cap(
        CapabilityGroup::SfxInstructions,
        "SFX JSON validation and round-trip",
        "SfxResource::from_json / effective_patch",
    ),
];

const fn cap(
    group: CapabilityGroup,
    feature: &'static str,
    engine_api: &'static str,
) -> EngineCapability {
    EngineCapability {
        group,
        feature,
        engine_api,
    }
}

/// Top-level editor panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPanel {
    Overview,
    Patches,
    Sequencer,
    EffectsMixer,
    SfxVoices,
    Capabilities,
}

impl EditorPanel {
    pub const ALL: [Self; 6] = [
        Self::Overview,
        Self::Patches,
        Self::Sequencer,
        Self::EffectsMixer,
        Self::SfxVoices,
        Self::Capabilities,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Patches => "FM Patch",
            Self::Sequencer => "Sequencer",
            Self::EffectsMixer => "FX & Mixer",
            Self::SfxVoices => "SFX & Voices",
            Self::Capabilities => "API Checklist",
        }
    }
}

/// User-level action from keyboard, gamepad, or future mouse controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EditorAction {
    NextPanel,
    PrevPanel,
    SelectPanel(usize),
    NextRow,
    PrevRow,
    Increase,
    Decrease,
    Audition,
    ToggleMute,
    Exit,
    ToggleGridFocus,
    CursorUp,
    CursorDown,
    CursorLeft,
    CursorRight,
    ToggleNoteAtCursor,
    DeleteNoteAtCursor,
    PitchUp,
    PitchDown,
    NextNoteDuration,
    PrevNoteDuration,
    VelocityUp,
    VelocityDown,
    Undo,
    Redo,
    NextPatchScope,
    PrevPatchScope,
    NextOperator,
    NextLibraryEntry,
    PrevLibraryEntry,
    LoadLibraryEntry,
    SaveToLibrary,
    AssignToTrack,
    ExportPatchJson,
    ImportPatchJson,
    ValidatePatchRoundtrip,
    ToggleLiveAudition,
    SaveSfxJson,
    LoadSfxJson,
    SfxJsonRoundtrip,
    UseInspectorPatchForSfx,
    TransportPlayPause,
    TransportStop,
    TransportPlay,
    TransportPause,
    ToggleLoopFragment,
    ToggleMetronome,
    ExportWavAndGraphs,
    ToggleGraphMode,
    NextGraphPage,
    FocusPatchParam(PatchParam),
    FocusSfxParam(SfxParam),
    FocusFxParam(FxMixerParam),
    FocusSequencerRow(usize),
    FocusOverviewRow(usize),
    SetGridCursor(usize, u32),
    SetPatchAlgorithm(syringa_p::audio::FmAlgorithm),
    SelectOperator(usize),
    LoadPresetIntoInspector(usize),
    SetMatrixWeight(usize, usize, f32),
    SetTempoBpmValue(f32),
    CycleRhythmicDuration,
    AddChordNoteAtCursor,
    PrevCapabilityGroup,
    NextCapabilityGroup,
    ToggleResourceBrowser,
}

/// Focus mode inside the Sequencer panel: parameter rows or score grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequencerFocus {
    Params,
    Grid,
}

/// Side effect requested from UI state to host audio layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    None,
    Audition,
    Exit,
    RunAppCommand(AppCommandKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppCommandKind {
    ApplyCapability,
    StealDemo,
    ReleaseStealDemo,
    SfxProtectDemo,
    JumpSection,
    ExportWav,
    OpenSelectedResource,
    SaveActiveResource,
    RevertActiveResource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceBrowserItem {
    pub kind: ResourceKind,
    pub file_name: String,
    pub id: String,
    pub dirty: bool,
    pub validation_errors: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusKind {
    PatchParam(PatchParam),
    SfxParam(SfxParam),
    FxParam(FxMixerParam),
    SequencerRow(usize),
    OverviewRow(usize),
}

/// Pure, headless-testable editor state and panel parameters.
#[derive(Debug, Clone)]
pub struct EditorState {
    pub panel: EditorPanel,
    pub selected_row: usize,
    pub patch_index: usize,
    pub sfx_patch_index: usize,
    pub frequency_hz: f32,
    pub velocity: f32,
    pub pan: f32,
    pub lfo_vibrato_cents: f32,
    pub tempo_bpm: f32,
    pub track_count: usize,
    pub delay_send: f32,
    pub reverb_send: f32,
    pub distortion_send: f32,
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub muted: bool,
    pub polyphony: usize,
    pub capability_group: usize,
    pub audition_count: u64,
    pub status: String,
    pub project: EditorProject,
    pub sequencer_focus: SequencerFocus,
    pub cursor_track: usize,
    pub cursor_tick: u32,
    pub cursor_pitch_hz: f32,
    pub selected_note: Option<usize>,
    pub grid_visible_steps: usize,
    pub hovered_parameter_row: Option<usize>,
    pub hovered_matrix_cell: Option<(usize, usize)>,
    pub playhead_tick: u32,
    pub inspector: PatchInspector,
    pub patch_library: PatchLibrary,
    pub last_patch_json_path: Option<PathBuf>,
    pub sfx: SfxEditorModel,
    pub last_sfx_json_path: Option<PathBuf>,
    pub fx_settings: MixerFxSettings,
    pub transport: TransportStatus,
    pub loop_fragment_range: Option<(u32, u32)>,
    pub metronome_enabled: bool,
    pub graph_view: GraphViewState,
    pub capability_activation_count: u64,
    pub demo_counter: u64,
    pub live_demo_summary: Option<String>,
    pub resource_browser: bool,
    pub resource_browser_workspace_loaded: bool,
    pub resource_browser_items: Vec<ResourceBrowserItem>,
    pub resource_load_errors: Vec<String>,
    pub active_resource_id: Option<String>,
    pub active_resource_dirty: bool,
    pub last_resource_errors: Vec<String>,
}

impl Default for EditorState {
    fn default() -> Self {
        let project = EditorProject::default_project();
        let tempo_bpm = project.tempo_bpm;
        let track_count = project.active_track_count;
        let mut state = Self {
            panel: EditorPanel::Overview,
            selected_row: 0,
            patch_index: 1,
            sfx_patch_index: 10,
            frequency_hz: 440.0,
            velocity: 0.7,
            pan: 0.0,
            lfo_vibrato_cents: 0.0,
            tempo_bpm,
            track_count,
            delay_send: 0.15,
            reverb_send: 0.25,
            distortion_send: 0.0,
            music_volume: 0.8,
            sfx_volume: 0.85,
            muted: false,
            polyphony: 8,
            capability_group: 0,
            audition_count: 0,
            status: "Project loaded; G in Sequencer toggles grid".to_owned(),
            project,
            sequencer_focus: SequencerFocus::Params,
            cursor_track: 0,
            cursor_tick: 0,
            cursor_pitch_hz: 261.63,
            selected_note: Some(0),
            grid_visible_steps: score_view::VISIBLE_GRID_STEPS,
            hovered_parameter_row: None,
            hovered_matrix_cell: None,
            playhead_tick: 0,
            inspector: PatchInspector::new(),
            patch_library: PatchLibrary::new(),
            last_patch_json_path: None,
            sfx: SfxEditorModel::new(),
            last_sfx_json_path: None,
            fx_settings: MixerFxSettings::default(),
            transport: TransportStatus::Stopped,
            loop_fragment_range: None,
            metronome_enabled: false,
            graph_view: GraphViewState::new(),
            capability_activation_count: 0,
            demo_counter: 0,
            live_demo_summary: None,
            resource_browser: false,
            resource_browser_workspace_loaded: false,
            resource_browser_items: Vec::new(),
            resource_load_errors: Vec::new(),
            active_resource_id: None,
            active_resource_dirty: false,
            last_resource_errors: Vec::new(),
        };
        state.sync_fields_from_inspector();
        state
    }
}

pub const SEQUENCER_PARAM_ROWS: usize = 16;
pub const OVERVIEW_ROW_COUNT: usize = 16;
pub const RESOURCE_BROWSER_ACTION_ROWS: usize = 3;
pub const RESOURCE_BROWSER_SAVE_ACTION_OFFSET: usize = 0;
pub const RESOURCE_BROWSER_REVERT_ACTION_OFFSET: usize = 1;
pub const RESOURCE_BROWSER_CLOSE_ACTION_OFFSET: usize = 2;

impl EditorState {
    pub fn row_count(&self) -> usize {
        match self.panel {
            EditorPanel::Overview if self.resource_browser => {
                self.resource_browser_items.len() + RESOURCE_BROWSER_ACTION_ROWS
            }
            EditorPanel::Overview => OVERVIEW_ROW_COUNT,
            EditorPanel::Patches => self.inspector.param_rows().len(),
            EditorPanel::Sequencer => SEQUENCER_PARAM_ROWS,
            EditorPanel::EffectsMixer => self.fx_settings.param_rows().len(),
            EditorPanel::SfxVoices => self.sfx.param_rows().len(),
            EditorPanel::Capabilities => {
                capabilities::capability_group_item_count(self.capability_group)
            }
        }
    }

    /// Builds the current patch with expressive parameters and effect sends.
    pub fn current_patch(&self) -> FmPatch {
        if self.panel == EditorPanel::Patches {
            return self.inspector.patch;
        }
        let mut patch = FmPreset::ALL[self.patch_index % FmPreset::ALL.len()].patch();
        patch.pan = self.pan.clamp(-1.0, 1.0);
        patch.sends.delay = self.delay_send.clamp(0.0, 1.0);
        patch.sends.reverb = self.reverb_send.clamp(0.0, 1.0);
        patch.sends.distortion = self.distortion_send.clamp(0.0, 1.0);
        if self.lfo_vibrato_cents > 0.0 {
            patch.lfo.rate_hz = 5.0;
            patch.lfo.vibrato_cents = self.lfo_vibrato_cents;
            patch.lfo.delay_seconds = 0.05;
        }
        patch
    }

    pub fn current_sfx_patch(&self) -> FmPatch {
        self.sfx
            .effective_patch()
            .unwrap_or_else(|_| FmPreset::ALL[self.sfx_patch_index % FmPreset::ALL.len()].patch())
    }

    pub fn handle_input(&mut self, input: &InputSnapshot) -> EditorCommand {
        if just_pressed(input, Key::Escape, GamepadButton::East) {
            return self.handle_action(EditorAction::Exit);
        }
        let ctrl = input.key(Key::ControlLeft).is_down();
        if ctrl
            && (input.key(Key::S) == ButtonState::JustPressed
                || input.key(Key::R) == ButtonState::JustPressed)
        {
            return EditorCommand::None;
        }
        if ctrl && input.key(Key::Z) == ButtonState::JustPressed {
            let action = if input.key(Key::ShiftLeft).is_down() {
                EditorAction::Redo
            } else {
                EditorAction::Undo
            };
            return self.handle_action(action);
        }
        if ctrl && input.key(Key::Y) == ButtonState::JustPressed {
            return self.handle_action(EditorAction::Redo);
        }
        if input.key(Key::P) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::Select) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::TransportPlayPause);
        }
        if input.key(Key::H) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::LeftShoulder) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::TransportStop);
        }
        if input.key(Key::C) == ButtonState::JustPressed {
            return self.handle_action(EditorAction::ToggleMetronome);
        }
        if input.key(Key::F4) == ButtonState::JustPressed {
            return self.handle_action(EditorAction::ToggleGraphMode);
        }
        if input.key(Key::G) == ButtonState::JustPressed && self.panel == EditorPanel::Sequencer {
            return self.handle_action(EditorAction::ToggleGridFocus);
        }
        if self.panel == EditorPanel::Overview
            && !ctrl
            && input.key(Key::O) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::ToggleResourceBrowser);
        }
        if self.panel == EditorPanel::Overview
            && self.resource_browser
            && input.key(Key::Backspace) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::ToggleResourceBrowser);
        }

        let grid_active = self.is_grid_focus();
        if input.key(Key::Tab) == ButtonState::JustPressed
            || (!grid_active
                && input.any_gamepad_button(GamepadButton::DPadRight) == ButtonState::JustPressed)
            || input.any_gamepad_button(GamepadButton::RightShoulder) == ButtonState::JustPressed
        {
            let forward = !input.key(Key::ShiftLeft).is_down();
            return self.handle_action(if forward {
                EditorAction::NextPanel
            } else {
                EditorAction::PrevPanel
            });
        }
        for digit in 0..6 {
            let key = match digit {
                0 => Key::Digit1,
                1 => Key::Digit2,
                2 => Key::Digit3,
                3 => Key::Digit4,
                4 => Key::Digit5,
                _ => Key::Digit6,
            };
            if input.key(key) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::SelectPanel(digit));
            }
        }

        if grid_active {
            let left = input.key(Key::ArrowLeft) == ButtonState::JustPressed
                || input.key(Key::A) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::DPadLeft) == ButtonState::JustPressed;
            if left {
                return self.handle_action(EditorAction::CursorLeft);
            }
            let right = input.key(Key::ArrowRight) == ButtonState::JustPressed
                || input.key(Key::D) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::DPadRight) == ButtonState::JustPressed;
            if right {
                return self.handle_action(EditorAction::CursorRight);
            }
            let up = input.key(Key::ArrowUp) == ButtonState::JustPressed
                || input.key(Key::W) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::DPadUp) == ButtonState::JustPressed;
            if up {
                return self.handle_action(EditorAction::CursorUp);
            }
            let down = input.key(Key::ArrowDown) == ButtonState::JustPressed
                || input.key(Key::S) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::DPadDown) == ButtonState::JustPressed;
            if down {
                return self.handle_action(EditorAction::CursorDown);
            }
            if just_pressed(input, Key::R, GamepadButton::West) {
                return self.handle_action(EditorAction::ToggleNoteAtCursor);
            }
            if input.key(Key::Backspace) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::DeleteNoteAtCursor);
            }
            if input.key(Key::Q) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::PitchUp);
            }
            if input.key(Key::E) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::PitchDown);
            }
            if input.key(Key::F) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::RightTrigger) == ButtonState::JustPressed
                || input.any_gamepad_button(GamepadButton::North) == ButtonState::JustPressed
            {
                return self.handle_action(EditorAction::NextNoteDuration);
            }
            if input.any_gamepad_button(GamepadButton::LeftTrigger) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::PrevNoteDuration);
            }
            if input.key(Key::U) == ButtonState::JustPressed {
                let action = if input.key(Key::ShiftLeft).is_down() {
                    EditorAction::VelocityDown
                } else {
                    EditorAction::VelocityUp
                };
                return self.handle_action(action);
            }
        }

        if self.panel == EditorPanel::Patches {
            let patch_key_actions = [
                (Key::Q, EditorAction::PrevPatchScope),
                (Key::E, EditorAction::NextPatchScope),
                (Key::F, EditorAction::NextOperator),
                (Key::L, EditorAction::LoadLibraryEntry),
                (Key::O, EditorAction::SaveToLibrary),
                (Key::B, EditorAction::AssignToTrack),
                (Key::J, EditorAction::ExportPatchJson),
                (Key::N, EditorAction::ImportPatchJson),
                (Key::Y, EditorAction::ValidatePatchRoundtrip),
                (Key::V, EditorAction::ToggleLiveAudition),
            ];
            for (key, action) in patch_key_actions {
                if input.key(key) == ButtonState::JustPressed {
                    return self.handle_action(action);
                }
            }
        }

        if self.panel == EditorPanel::Capabilities {
            if input.key(Key::Q) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::PrevCapabilityGroup);
            }
            if input.key(Key::E) == ButtonState::JustPressed {
                return self.handle_action(EditorAction::NextCapabilityGroup);
            }
        }

        if self.panel == EditorPanel::SfxVoices {
            let sfx_key_actions = [
                (Key::J, EditorAction::SaveSfxJson),
                (Key::N, EditorAction::LoadSfxJson),
                (Key::Y, EditorAction::SfxJsonRoundtrip),
                (Key::B, EditorAction::UseInspectorPatchForSfx),
            ];
            for (key, action) in sfx_key_actions {
                if input.key(key) == ButtonState::JustPressed {
                    return self.handle_action(action);
                }
            }
            if input.key(Key::T) == ButtonState::JustPressed {
                self.polyphony = if self.polyphony >= 8 {
                    4
                } else {
                    (self.polyphony + 1).max(4)
                };
                self.status = format!("Polyphony limit set to {}", self.polyphony);
                return EditorCommand::None;
            }
        }

        if !grid_active
            && input.any_gamepad_button(GamepadButton::DPadLeft) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::PrevPanel);
        }
        if input.key(Key::ArrowDown) == ButtonState::JustPressed
            || input.key(Key::S) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::DPadDown) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::NextRow);
        }
        if input.key(Key::ArrowUp) == ButtonState::JustPressed
            || input.key(Key::W) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::DPadUp) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::PrevRow);
        }
        if input.key(Key::ArrowRight) == ButtonState::JustPressed
            || input.key(Key::D) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::RightTrigger) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::Increase);
        }
        if input.key(Key::ArrowLeft) == ButtonState::JustPressed
            || input.key(Key::A) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::LeftTrigger) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::Decrease);
        }
        if input.key(Key::Space) == ButtonState::JustPressed
            || input.key(Key::Enter) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::South) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::Start) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::Audition);
        }
        if input.key(Key::M) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::North) == ButtonState::JustPressed
        {
            return self.handle_action(EditorAction::ToggleMute);
        }
        EditorCommand::None
    }

    pub fn is_grid_focus(&self) -> bool {
        self.panel == EditorPanel::Sequencer && self.sequencer_focus == SequencerFocus::Grid
    }

    pub fn is_energetic_tempo(&self) -> bool {
        self.project.is_energetic_tempo()
    }

    pub fn toggle_note_at_cursor(&mut self) -> bool {
        let duration = self.project.step_ticks.max(1);
        let changed = self.project.toggle_note_at(
            self.cursor_track,
            self.cursor_tick,
            self.cursor_pitch_hz,
            duration,
            self.velocity,
        );
        self.sync_after_project_change();
        changed
    }

    pub fn delete_note_at_cursor(&mut self) -> bool {
        let changed = match self
            .project
            .find_note_at(self.cursor_track, self.cursor_tick)
        {
            Some(index) => self.project.remove_note(self.cursor_track, index),
            None => false,
        };
        self.sync_after_project_change();
        changed
    }

    pub fn handle_action(&mut self, action: EditorAction) -> EditorCommand {
        let row_count = self.row_count().max(1);
        match action {
            EditorAction::NextPanel => {
                let next = (self.panel_index() + 1) % EditorPanel::ALL.len();
                self.panel = EditorPanel::ALL[next];
                self.selected_row = 0;
                self.sequencer_focus = SequencerFocus::Params;
                self.resource_browser = false;
            }
            EditorAction::PrevPanel => {
                let next =
                    (self.panel_index() + EditorPanel::ALL.len() - 1) % EditorPanel::ALL.len();
                self.panel = EditorPanel::ALL[next];
                self.selected_row = 0;
                self.sequencer_focus = SequencerFocus::Params;
                self.resource_browser = false;
            }
            EditorAction::SelectPanel(index) => {
                if let Some(panel) = EditorPanel::ALL.get(index) {
                    self.panel = *panel;
                    self.selected_row = 0;
                    self.sequencer_focus = SequencerFocus::Params;
                    self.resource_browser = false;
                }
            }
            EditorAction::NextRow => self.selected_row = (self.selected_row + 1) % row_count,
            EditorAction::PrevRow => {
                self.selected_row = (self.selected_row + row_count - 1) % row_count;
            }
            EditorAction::Increase | EditorAction::Decrease => {
                if let Some(kind) = self.app_command_for_row() {
                    return EditorCommand::RunAppCommand(kind);
                }
                self.adjust(if action == EditorAction::Increase {
                    1.0
                } else {
                    -1.0
                });
            }
            EditorAction::Audition => {
                self.audition_count += 1;
                return EditorCommand::Audition;
            }
            EditorAction::ToggleMute => {
                self.muted = !self.muted;
                self.fx_settings.muted = self.muted;
            }
            EditorAction::Exit => return EditorCommand::Exit,
            EditorAction::ToggleGridFocus => {
                self.sequencer_focus = match self.sequencer_focus {
                    SequencerFocus::Params => SequencerFocus::Grid,
                    SequencerFocus::Grid => SequencerFocus::Params,
                };
            }
            EditorAction::ToggleResourceBrowser => {
                self.resource_browser = !self.resource_browser;
                self.selected_row = 0;
                if self.resource_browser {
                    self.status = if self.resource_browser_workspace_loaded {
                        "Resource browser: Right opens file, Save/Revert rows act on active resource"
                            .to_owned()
                    } else {
                        "Load resources with --project <dir>".to_owned()
                    };
                }
            }
            EditorAction::CursorUp => self.move_cursor_steps(-1, 0),
            EditorAction::CursorDown => self.move_cursor_steps(1, 0),
            EditorAction::CursorLeft => self.move_cursor_steps(0, -1),
            EditorAction::CursorRight => self.move_cursor_steps(0, 1),
            EditorAction::ToggleNoteAtCursor => {
                self.toggle_note_at_cursor();
            }
            EditorAction::DeleteNoteAtCursor => {
                self.delete_note_at_cursor();
            }
            EditorAction::PitchUp => self.adjust_cursor_pitch(1),
            EditorAction::PitchDown => self.adjust_cursor_pitch(-1),
            EditorAction::NextNoteDuration | EditorAction::PrevNoteDuration => {
                if let Some(index) = self
                    .project
                    .find_note_at(self.cursor_track, self.cursor_tick)
                {
                    let direction = if action == EditorAction::NextNoteDuration {
                        1
                    } else {
                        -1
                    };
                    self.project
                        .step_note_duration(self.cursor_track, index, direction);
                }
                self.sync_after_project_change();
            }
            EditorAction::VelocityUp | EditorAction::VelocityDown => {
                let delta = if action == EditorAction::VelocityUp {
                    0.1
                } else {
                    -0.1
                };
                if let Some(index) = self
                    .project
                    .find_note_at(self.cursor_track, self.cursor_tick)
                {
                    self.project.nudge_velocity(self.cursor_track, index, delta);
                } else {
                    self.velocity = (self.velocity + delta).clamp(0.05, 1.0);
                }
                self.sync_after_project_change();
            }
            EditorAction::Undo => {
                if self.project.undo() {
                    self.status = "Undo applied".to_owned();
                } else {
                    self.status = "Nothing to undo".to_owned();
                }
                self.sync_after_project_change();
            }
            EditorAction::Redo => {
                if self.project.redo() {
                    self.status = "Redo applied".to_owned();
                } else {
                    self.status = "Nothing to redo".to_owned();
                }
                self.sync_after_project_change();
            }
            EditorAction::NextPatchScope | EditorAction::PrevPatchScope => {
                let step = if action == EditorAction::NextPatchScope {
                    1
                } else {
                    -1
                };
                self.inspector.scope = self.inspector.scope.step(step);
            }
            EditorAction::NextOperator => {
                let next = (self.inspector.operator_index + 1) % 4;
                self.inspector.set_operator_index(next);
            }
            EditorAction::NextLibraryEntry | EditorAction::PrevLibraryEntry => {
                let len = self.patch_library.len();
                if len > 0 {
                    let step = if action == EditorAction::NextLibraryEntry {
                        1_i64
                    } else {
                        -1_i64
                    };
                    self.inspector.library_index = (self.inspector.library_index as i64 + step)
                        .rem_euclid(len as i64)
                        as usize;
                }
            }
            EditorAction::LoadLibraryEntry => {
                let _ = self.load_selected_library_entry();
            }
            EditorAction::SaveToLibrary => {
                let _ = self.save_inspector_to_library();
            }
            EditorAction::AssignToTrack => {
                let track = self
                    .cursor_track
                    .min(self.project.tracks.len().saturating_sub(1));
                if let Err(error) = self.assign_inspector_patch_to_track(track) {
                    self.status = format!("Assign failed: {error}");
                }
            }
            EditorAction::ExportPatchJson => {
                let path = self.inspector.default_patch_json_path();
                match self.save_patch_json_to(&path) {
                    Ok(saved) => {
                        self.last_patch_json_path = Some(saved.clone());
                        self.status = format!("Saved patch JSON to {}", saved.display());
                    }
                    Err(error) => self.status = format!("JSON export failed: {error}"),
                }
            }
            EditorAction::ImportPatchJson => {
                let path = self
                    .last_patch_json_path
                    .clone()
                    .unwrap_or_else(|| self.inspector.default_patch_json_path());
                if let Err(error) = self.load_patch_json_from(&path) {
                    self.status = format!("JSON import failed: {error}");
                }
            }
            EditorAction::ValidatePatchRoundtrip => {
                let _ = self.validate_and_roundtrip_current_patch();
            }
            EditorAction::ToggleLiveAudition => {
                self.inspector.live_audition = !self.inspector.live_audition;
            }
            EditorAction::SaveSfxJson => {
                self.sync_sfx_catalog();
                let path = self
                    .last_sfx_json_path
                    .clone()
                    .unwrap_or_else(|| self.sfx.default_sfx_json_path());
                match self.sfx.save_to_file(&path) {
                    Ok(saved) => {
                        self.last_sfx_json_path = Some(saved.clone());
                        self.status = format!("Saved SFX JSON: {}", saved.display());
                    }
                    Err(error) => self.status = format!("SFX JSON save failed: {error}"),
                }
            }
            EditorAction::LoadSfxJson => {
                self.sync_sfx_catalog();
                let path = self
                    .last_sfx_json_path
                    .clone()
                    .unwrap_or_else(|| self.sfx.default_sfx_json_path());
                match self.sfx.load_from_file(&path) {
                    Ok(()) => {
                        self.last_sfx_json_path = Some(path.clone());
                        self.status = format!("Loaded SFX JSON: {}", path.display());
                    }
                    Err(error) => self.status = format!("SFX JSON load failed: {error}"),
                }
            }
            EditorAction::SfxJsonRoundtrip => {
                self.sync_sfx_catalog();
                match self.sfx.roundtrip_json() {
                    Ok(()) => {
                        self.status =
                            format!("SFX JSON roundtrip OK (#{})", self.sfx.sfx_roundtrip_count)
                    }
                    Err(error) => self.status = format!("SFX roundtrip failed: {error}"),
                }
            }
            EditorAction::UseInspectorPatchForSfx => {
                self.sync_sfx_catalog();
                if self
                    .sfx
                    .use_inspector_patch_as_sfx_patch(self.inspector.patch)
                {
                    self.status = "Inspector patch applied to SFX inline patch".to_owned();
                } else {
                    self.status = "Inspector patch is invalid; SFX patch unchanged".to_owned();
                }
            }
            EditorAction::TransportPlayPause => {
                self.transport = match self.transport {
                    TransportStatus::Playing => TransportStatus::Paused,
                    TransportStatus::Paused | TransportStatus::Stopped => TransportStatus::Playing,
                };
            }
            EditorAction::TransportPlay => self.transport = TransportStatus::Playing,
            EditorAction::TransportPause => self.transport = TransportStatus::Paused,
            EditorAction::TransportStop => self.transport = TransportStatus::Stopped,
            EditorAction::ToggleLoopFragment => {
                self.loop_fragment_range = if self.loop_fragment_range.is_some() {
                    None
                } else {
                    self.fragment_range_from_cursor()
                };
            }
            EditorAction::ToggleMetronome => {
                self.metronome_enabled = !self.metronome_enabled;
            }
            EditorAction::ToggleGraphMode => {
                self.graph_view.toggle_mode();
            }
            EditorAction::NextGraphPage => {
                self.graph_view.next_page();
            }
            EditorAction::FocusPatchParam(param) => {
                capabilities::apply_row_focus(self, FocusKind::PatchParam(param));
            }
            EditorAction::FocusSfxParam(param) => {
                capabilities::apply_row_focus(self, FocusKind::SfxParam(param));
            }
            EditorAction::FocusFxParam(param) => {
                capabilities::apply_row_focus(self, FocusKind::FxParam(param));
            }
            EditorAction::FocusSequencerRow(row) => {
                capabilities::apply_row_focus(self, FocusKind::SequencerRow(row));
            }
            EditorAction::FocusOverviewRow(row) => {
                capabilities::apply_row_focus(self, FocusKind::OverviewRow(row));
            }
            EditorAction::SetGridCursor(track, tick) => {
                self.cursor_track = track.min(self.project.tracks.len().saturating_sub(1));
                let loop_ticks = self.project.current_pattern_ref().loop_ticks.max(1);
                self.cursor_tick = tick.min(loop_ticks - 1);
                self.selected_note = self
                    .project
                    .find_note_at(self.cursor_track, self.cursor_tick);
            }
            EditorAction::SetPatchAlgorithm(algorithm) => {
                self.inspector.patch.algorithm = algorithm;
                self.inspector.refresh_curves();
            }
            EditorAction::SelectOperator(index) => {
                self.inspector.set_operator_index(index % 4);
            }
            EditorAction::LoadPresetIntoInspector(index) => {
                let preset = FmPreset::ALL[index % FmPreset::ALL.len()];
                self.panel = EditorPanel::Patches;
                self.inspector.patch = preset.patch();
                self.inspector.current_patch_id = preset_resource_id(preset).to_owned();
                self.inspector.refresh_curves();
                self.sync_fields_from_inspector();
            }
            EditorAction::SetMatrixWeight(row, col, value) => {
                if row < 4 && col < 4 {
                    self.inspector.matrix_row = row;
                    self.inspector.matrix_col = col;
                    self.inspector.set_modulation_weight(row, col, value);
                }
            }
            EditorAction::SetTempoBpmValue(tempo) => {
                self.project.set_tempo_bpm(tempo);
                self.tempo_bpm = self.project.tempo_bpm;
            }
            EditorAction::CycleRhythmicDuration => {
                self.cycle_rhythmic_duration_at_cursor();
            }
            EditorAction::AddChordNoteAtCursor => {
                self.add_chord_note_at_cursor();
            }
            EditorAction::PrevCapabilityGroup | EditorAction::NextCapabilityGroup => {
                let dir = if action == EditorAction::NextCapabilityGroup {
                    1_i64
                } else {
                    -1_i64
                };
                let len = CapabilityGroup::ALL.len() as i64;
                self.capability_group =
                    (self.capability_group as i64 + dir).rem_euclid(len) as usize;
                let count = self.row_count().max(1);
                self.selected_row %= count;
            }
            EditorAction::ExportWavAndGraphs => {
                self.status = "Export runs in EditorApp".to_owned();
            }
        }
        self.tempo_bpm = self.project.tempo_bpm;
        self.track_count = self.project.active_track_count;
        if self.panel == EditorPanel::Patches {
            self.selected_row = self.selected_row.min(self.row_count().saturating_sub(1));
        }
        EditorCommand::None
    }

    pub fn move_cursor_steps(&mut self, dtrack: i32, dsteps: i32) {
        let track_len = self.project.tracks.len().max(1) as i64;
        self.cursor_track =
            (self.cursor_track as i64 + i64::from(dtrack)).rem_euclid(track_len) as usize;
        let loop_ticks = self.project.current_pattern_ref().loop_ticks.max(1);
        let step = self.project.step_ticks.clamp(1, loop_ticks);
        let total_steps = (loop_ticks / step).max(1) as i64;
        let current_step = (self.cursor_tick / step).min(total_steps as u32 - 1) as i64;
        let next_step = (current_step + i64::from(dsteps)).rem_euclid(total_steps) as u32;
        self.cursor_tick = next_step * step;
        self.sync_after_project_change();
    }

    fn adjust_cursor_pitch(&mut self, semitones: i32) {
        if let Some(index) = self
            .project
            .find_note_at(self.cursor_track, self.cursor_tick)
        {
            self.project
                .nudge_selected_note(self.cursor_track, index, 0, semitones);
            if let Some(note) = self.project.track_notes(self.cursor_track).get(index) {
                self.cursor_pitch_hz = note.frequency;
            }
        } else {
            self.cursor_pitch_hz = shift_semitones(self.cursor_pitch_hz, semitones);
        }
        self.sync_after_project_change();
    }

    fn sync_after_project_change(&mut self) {
        self.tempo_bpm = self.project.tempo_bpm;
        self.track_count = self.project.active_track_count;
        self.cursor_track = self
            .cursor_track
            .min(self.project.tracks.len().saturating_sub(1));
        let loop_ticks = self.project.current_pattern_ref().loop_ticks.max(1);
        let step = self.project.step_ticks.clamp(1, loop_ticks);
        let max_cursor = ((loop_ticks - 1) / step) * step;
        if self.cursor_tick > max_cursor {
            self.cursor_tick = (self.cursor_tick.min(max_cursor) / step) * step;
        }
        self.selected_note = self
            .project
            .find_note_at(self.cursor_track, self.cursor_tick);
    }

    pub fn sync_sfx_catalog(&mut self) {
        let extras: Vec<PatchResource> = self
            .sfx
            .catalog
            .iter()
            .filter(|entry| {
                !self
                    .patch_library
                    .catalog()
                    .iter()
                    .any(|lib| lib.id == entry.id)
            })
            .cloned()
            .collect();
        self.sfx.set_catalog_from_library(&self.patch_library);
        for extra in extras {
            self.sfx.catalog.push(extra);
        }
        self.sfx.sync_patch_catalog_index();
    }

    pub fn apply_sfx_param(&mut self, param: SfxParam, direction: f32) -> bool {
        self.sync_sfx_catalog();
        let changed = if param == SfxParam::PolyphonyLimit {
            let dir_i: isize = if direction >= 0.0 { 1 } else { -1 };
            let next = (self.polyphony as isize + dir_i).clamp(4, 8) as usize;
            let did_change = next != self.polyphony;
            self.polyphony = next;
            self.fx_settings.polyphony_limit = next;
            did_change
        } else {
            self.sfx.apply_sfx_param(param, direction)
        };
        if changed && param == SfxParam::PatchId {
            let patch_id = self.sfx.resource.patch_id.clone();
            if let Some(entry) = self
                .sfx
                .catalog
                .iter()
                .find(|entry| Some(&entry.id) == patch_id.as_ref())
                && let Some(preset_pos) = FmPreset::ALL
                    .iter()
                    .position(|preset| preset.patch() == entry.patch)
            {
                self.sfx_patch_index = preset_pos;
            }
        }
        if changed {
            self.selected_row = self.selected_row.min(self.row_count().saturating_sub(1));
        }
        changed
    }

    pub fn take_inspector_patch_into_sfx(&mut self) -> bool {
        self.sync_sfx_catalog();
        let ok = self
            .sfx
            .use_inspector_patch_as_sfx_patch(self.inspector.patch);
        self.status = if ok {
            "Inspector patch applied to SFX inline patch".to_owned()
        } else {
            "Inspector patch invalid; SFX unchanged".to_owned()
        };
        ok
    }

    pub fn sync_fields_from_inspector(&mut self) {
        self.frequency_hz = self.inspector.frequency_hz;
        self.velocity = self.inspector.velocity;
        self.pan = self.inspector.patch.pan;
        self.delay_send = self.inspector.patch.sends.delay;
        self.reverb_send = self.inspector.patch.sends.reverb;
        self.distortion_send = self.inspector.patch.sends.distortion;
        if let Some(pos) = FmPreset::ALL
            .iter()
            .position(|preset| preset.patch() == self.inspector.patch)
        {
            self.patch_index = pos;
        }
        if self.panel == EditorPanel::Patches {
            self.selected_row = self.selected_row.min(self.row_count().saturating_sub(1));
        }
    }

    pub fn apply_patch_param(&mut self, param: PatchParam, direction: f32) -> bool {
        let dir_i = if direction >= 0.0 { 1_i64 } else { -1_i64 };
        let changed = match param {
            PatchParam::LibraryIndex => {
                let len = self.patch_library.len();
                if len == 0 {
                    false
                } else {
                    let before = self.inspector.library_index;
                    self.inspector.library_index =
                        (before as i64 + dir_i).rem_euclid(len as i64) as usize;
                    self.inspector.library_index != before
                }
            }
            PatchParam::LoadLibraryEntry => self.load_selected_library_entry().unwrap_or(false),
            PatchParam::SaveToLibrary => self.save_inspector_to_library().is_ok(),
            PatchParam::LiveAudition => {
                self.inspector.live_audition = !self.inspector.live_audition;
                true
            }
            _ => self.inspector.apply_patch_param(param, direction),
        };
        if changed {
            self.sync_fields_from_inspector();
        }
        changed
    }

    pub fn load_library_entry(&mut self, index: usize) -> Result<bool, String> {
        let (patch, id) = match self.patch_library.entry(index) {
            Some(entry) => (entry.patch, entry.id.clone()),
            None => return Err(format!("library index {index} out of bounds")),
        };
        self.inspector.patch = patch;
        self.inspector.current_patch_id = id;
        self.inspector.library_index = index;
        self.inspector.refresh_curves();
        self.sync_fields_from_inspector();
        self.status = format!("Loaded library patch {}", self.inspector.current_patch_id);
        Ok(true)
    }

    pub fn load_selected_library_entry(&mut self) -> Result<bool, String> {
        self.load_library_entry(self.inspector.library_index)
    }

    pub fn save_current_to_library(&mut self, id: &str) -> Result<usize, String> {
        let index = self.patch_library.save_custom(id, self.inspector.patch)?;
        self.sync_sfx_catalog();
        self.inspector.current_patch_id = id.to_owned();
        self.inspector.library_index = index;
        self.status = format!("Saved library patch {id}");
        Ok(index)
    }

    pub fn save_inspector_to_library(&mut self) -> Result<usize, String> {
        let current_id = self.inspector.current_patch_id.clone();
        let valid_current = PatchResource::new(&current_id, self.inspector.patch)
            .validate()
            .is_ok();
        let result = if valid_current && !self.patch_library.is_builtin_id(&current_id) {
            self.patch_library
                .save_custom(&current_id, self.inspector.patch)
        } else {
            self.patch_library
                .save_patch_as(self.inspector.patch, "editor.user_patch")
        };
        match result {
            Ok(index) => {
                self.sync_sfx_catalog();
                if let Some(entry) = self.patch_library.entry(index) {
                    self.inspector.current_patch_id = entry.id.clone();
                    self.status = format!("Saved library patch {}", entry.id);
                }
                self.inspector.library_index = index;
                Ok(index)
            }
            Err(error) => {
                self.status = format!("Library save failed: {error}");
                Err(error)
            }
        }
    }

    pub fn assign_inspector_patch_to_track(&mut self, track_index: usize) -> Result<bool, String> {
        self.inspector.patch.validate().map_err(|errs| {
            let text = errs
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            self.status = format!("Patch invalid: {text}");
            text
        })?;
        if track_index >= self.project.tracks.len() {
            return Err(format!("track index {track_index} out of bounds"));
        }
        let changed = self
            .project
            .set_track_patch(track_index, self.inspector.patch);
        self.status = format!("Assigned inspector patch to track {}", track_index + 1);
        Ok(changed)
    }

    pub fn patch_json(&self) -> Result<String, String> {
        self.inspector.patch_json()
    }

    pub fn load_patch_from_json(&mut self, text: &str) -> Result<(), String> {
        self.inspector.load_patch_from_json(text)?;
        self.sync_fields_from_inspector();
        self.status = format!("Loaded patch JSON {}", self.inspector.current_patch_id);
        Ok(())
    }

    pub fn save_patch_json_to(&self, path: impl AsRef<Path>) -> Result<PathBuf, String> {
        self.inspector.save_patch_json_to(path)
    }

    pub fn load_patch_json_from(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        self.inspector.load_patch_json_from(path.as_ref())?;
        self.last_patch_json_path = Some(path.as_ref().to_path_buf());
        self.sync_fields_from_inspector();
        self.status = format!("Loaded patch JSON from {}", path.as_ref().display());
        Ok(())
    }

    pub fn validate_and_roundtrip_current_patch(&mut self) -> Result<(), String> {
        let result = (|| -> Result<(), String> {
            self.inspector.patch.validate().map_err(|errs| {
                errs.into_iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
            let json = self.patch_json()?;
            let parsed = PatchResource::from_json(&json).map_err(|errs| {
                errs.into_iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
            if parsed.patch != self.inspector.patch {
                return Err("roundtrip patch differs after JSON deserialization".to_owned());
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.inspector.patch_roundtrip_count =
                    self.inspector.patch_roundtrip_count.saturating_add(1);
                self.status = "Patch valid; JSON roundtrip OK".to_owned();
                Ok(())
            }
            Err(error) => {
                self.status = format!("Patch validation/roundtrip failed: {error}");
                Err(error)
            }
        }
    }

    pub fn patch_validation_errors(&self) -> Vec<String> {
        self.inspector.patch_validation_errors()
    }

    fn panel_index(&self) -> usize {
        EditorPanel::ALL
            .iter()
            .position(|panel| *panel == self.panel)
            .unwrap_or(0)
    }

    fn app_command_for_row(&self) -> Option<AppCommandKind> {
        if self.panel == EditorPanel::Overview && self.resource_browser {
            let files = self.resource_browser_items.len();
            return match self.selected_row {
                row if row < files => Some(AppCommandKind::OpenSelectedResource),
                row if row == files + RESOURCE_BROWSER_SAVE_ACTION_OFFSET => {
                    Some(AppCommandKind::SaveActiveResource)
                }
                row if row == files + RESOURCE_BROWSER_REVERT_ACTION_OFFSET => {
                    Some(AppCommandKind::RevertActiveResource)
                }
                _ => None,
            };
        }
        match self.panel {
            EditorPanel::Capabilities => Some(AppCommandKind::ApplyCapability),
            EditorPanel::EffectsMixer => {
                let param = self
                    .fx_settings
                    .param_rows()
                    .get(self.selected_row)
                    .copied()?;
                match param {
                    FxMixerParam::StealDemo => Some(AppCommandKind::StealDemo),
                    FxMixerParam::ReleaseStealDemo => Some(AppCommandKind::ReleaseStealDemo),
                    FxMixerParam::SfxProtectDemo => Some(AppCommandKind::SfxProtectDemo),
                    _ => None,
                }
            }
            EditorPanel::Overview => match self.selected_row {
                13 => Some(AppCommandKind::ExportWav),
                14 => Some(AppCommandKind::JumpSection),
                _ => None,
            },
            _ => None,
        }
    }

    fn cycle_rhythmic_duration_at_cursor(&mut self) {
        use syringa_p::audio::{Score, Track};
        let track = self
            .cursor_track
            .min(self.project.tracks.len().saturating_sub(1));
        let Some(note_index) = self.project.find_note_at(track, self.cursor_tick) else {
            return;
        };
        let loop_ticks = self.project.current_pattern_ref().loop_ticks.max(1);
        let ref_score = self
            .project
            .build_pattern_score(self.project.current_pattern, false)
            .ok()
            .unwrap_or_else(|| Score {
                tempo_bpm: self.project.tempo_bpm,
                ticks_per_beat: self.project.ticks_per_beat,
                loop_ticks,
                tracks: vec![Track::from_notes(0, FmPreset::Bass, &[])],
            });
        let ratios = [(1_u32, 3_u32), (2, 3), (3, 4), (3, 2), (1, 6)];
        let durations: Vec<u32> = ratios
            .iter()
            .map(|(n, d)| ref_score.ticks_for_beats(*n, *d).max(1))
            .collect();
        let current = ref_score.ticks_per_beat;
        let _ = current;
        let cur_dur = self.project.track_notes(track)[note_index].duration_ticks;
        let next = durations
            .iter()
            .copied()
            .find(|d| *d > cur_dur)
            .unwrap_or(durations[0]);
        self.project.set_note_duration(track, note_index, next);
        self.selected_note = self.project.find_note_at(track, self.cursor_tick);
        self.status = format!("Rhythmic duration set to {next} ticks");
    }

    fn add_chord_note_at_cursor(&mut self) {
        let track = self
            .cursor_track
            .min(self.project.tracks.len().saturating_sub(1));
        let lanes = self.project.tracks[track].lanes.max(2);
        self.project.set_track_lanes(track, lanes);
        let existing = self.project.find_note_at(track, self.cursor_tick);
        let (start, duration, base_freq) =
            match existing.and_then(|i| self.project.track_notes(track).get(i).copied()) {
                Some(note) => (note.start_tick, note.duration_ticks, note.frequency),
                None => (
                    self.cursor_tick,
                    self.project.step_ticks.max(1),
                    self.cursor_pitch_hz,
                ),
            };
        let freqs: Vec<f32> = [4.0_f32, 7.0, 12.0, 3.0]
            .iter()
            .map(|semi| semitone_shift(base_freq, *semi as i32))
            .collect();
        let chosen = freqs
            .into_iter()
            .find(|cand| {
                self.project
                    .track_notes(track)
                    .iter()
                    .filter(|n| n.start_tick == start)
                    .all(|n| (n.frequency - *cand).abs() > 0.5)
            })
            .unwrap_or(base_freq * 1.5);
        self.project.add_note(track, start, duration, chosen, 0.8);
        self.selected_note = self.project.find_note_at(track, self.cursor_tick);
        self.status = "Chord tone added on polyphonic lane".to_owned();
    }

    fn fragment_range_from_cursor(&self) -> Option<(u32, u32)> {
        let loop_ticks = self.project.current_pattern_ref().loop_ticks;
        if loop_ticks < 4 {
            return None;
        }
        let tpb = self.project.ticks_per_beat.max(1);
        let len = (tpb * 4).min(loop_ticks);
        let max_start = loop_ticks.saturating_sub(len);
        let step = self.project.step_ticks.max(1);
        let start = ((self.cursor_tick / step) * step).min(max_start);
        let end = start + len;
        if start < end {
            Some((start, end))
        } else {
            None
        }
    }

    fn adjust_overview_row(&mut self, row: usize, direction: f32) {
        if self.resource_browser {
            let files = self.resource_browser_items.len();
            if row >= files + RESOURCE_BROWSER_CLOSE_ACTION_OFFSET
                && row < files + RESOURCE_BROWSER_ACTION_ROWS
            {
                self.resource_browser = false;
                self.selected_row = 0;
            }
            return;
        }
        let dir_i = if direction >= 0.0 { 1_i64 } else { -1_i64 };
        match row {
            0 => {
                self.patch_index = wrap_index(self.patch_index, direction, FmPreset::ALL.len());
                let preset = FmPreset::ALL[self.patch_index];
                self.inspector.patch = preset.patch();
                self.inspector.current_patch_id = preset_resource_id(preset).to_owned();
                self.inspector.refresh_curves();
                self.sync_fields_from_inspector();
            }
            1 => {
                self.frequency_hz = (self.frequency_hz + direction * 20.0).clamp(40.0, 4_000.0);
                self.inspector.frequency_hz = self.frequency_hz;
                self.inspector.refresh_curves();
            }
            2 => {
                let next = (self.project.tempo_bpm + direction * 5.0).clamp(60.0, 240.0);
                self.project.set_tempo_bpm(next);
                self.tempo_bpm = self.project.tempo_bpm;
            }
            3 => {
                let states = [
                    TransportStatus::Stopped,
                    TransportStatus::Playing,
                    TransportStatus::Paused,
                ];
                let pos = states
                    .iter()
                    .position(|s| *s == self.transport)
                    .unwrap_or(0) as i64;
                self.transport = states[(pos + dir_i).rem_euclid(3) as usize];
            }
            4 => {
                self.loop_fragment_range = if self.loop_fragment_range.is_some() {
                    None
                } else {
                    self.fragment_range_from_cursor()
                };
            }
            5 => self.metronome_enabled = !self.metronome_enabled,
            6 => {
                self.project.toggle_loop_form();
            }
            7 => {
                self.project
                    .step_pattern(if direction >= 0.0 { 1 } else { -1 });
            }
            9 => {
                self.graph_view.page =
                    self.graph_view
                        .page
                        .step(if direction >= 0.0 { 1 } else { -1 });
            }
            10 => self.graph_view.toggle_mode(),
            11 => self.graph_view.pan_recording(direction * 0.1),
            12 => self
                .graph_view
                .zoom_recording(if direction >= 0.0 { 1.25 } else { 0.8 }),
            15 => {
                self.handle_action(EditorAction::ToggleResourceBrowser);
            }
            _ => {}
        }
    }

    fn apply_fx_param_row(&mut self, row: usize, direction: f32) {
        let Some(param) = self.fx_settings.param_rows().get(row).copied() else {
            return;
        };
        match param {
            FxMixerParam::TrackMute => {
                let track = self
                    .fx_settings
                    .mixer_track_index
                    .min(self.project.tracks.len().saturating_sub(1));
                self.project.toggle_track_muted(track);
            }
            FxMixerParam::TrackSolo => {
                let track = self
                    .fx_settings
                    .mixer_track_index
                    .min(self.project.tracks.len().saturating_sub(1));
                self.project.toggle_track_solo(track);
            }
            _ => {
                self.fx_settings.apply_fx_param(param, direction);
            }
        }
        self.music_volume = self.fx_settings.music_volume;
        self.sfx_volume = self.fx_settings.sfx_volume;
        self.muted = self.fx_settings.muted;
        self.polyphony = self.fx_settings.polyphony_limit;
        self.mixer_track_sync_polyphony();
    }

    fn mixer_track_sync_polyphony(&mut self) {
        self.fx_settings.polyphony_limit = self.polyphony.clamp(4, 8);
    }

    pub fn adjust(&mut self, direction: f32) {
        match (self.panel, self.selected_row) {
            (EditorPanel::Overview, row) => self.adjust_overview_row(row, direction),
            (EditorPanel::Patches, row) => {
                if let Some(param) = self.inspector.param_rows().get(row).copied() {
                    self.apply_patch_param(param, direction);
                }
            }
            (EditorPanel::Sequencer, row) => {
                self.adjust_sequencer_row(row, direction);
                self.sync_after_project_change();
            }
            (EditorPanel::EffectsMixer, row) => self.apply_fx_param_row(row, direction),
            (EditorPanel::SfxVoices, row) => {
                if let Some(param) = self.sfx.param_rows().get(row).copied() {
                    self.apply_sfx_param(param, direction);
                }
            }
            (EditorPanel::Capabilities, _) => {
                self.capability_group =
                    wrap_index(self.capability_group, direction, CapabilityGroup::ALL.len());
            }
        }
    }

    fn adjust_sequencer_row(&mut self, row: usize, direction: f32) {
        use syringa_p::audio::FmPreset as Preset;
        let dir_i = if direction >= 0.0 { 1 } else { -1 };
        let current_section = self.project.current_section;
        match row {
            0 => {
                let next = (self.project.tempo_bpm + direction * 5.0).clamp(60.0, 240.0);
                self.project.set_tempo_bpm(next);
            }
            1 => {
                let next = (self.project.active_track_count as isize + dir_i as isize).clamp(4, 8)
                    as usize;
                self.project.set_active_track_count(next);
            }
            2 => {
                self.project.step_pattern(dir_i);
            }
            3 => {
                let tpb = self.project.ticks_per_beat.max(1) as f32;
                let next = (self.project.current_pattern_ref().loop_ticks as f32 + direction * tpb)
                    .clamp(tpb, tpb * 64.0) as u32;
                self.project.set_current_loop_ticks(next);
            }
            4 => {
                self.project.step_section(dir_i);
            }
            5 => {
                self.project.cycle_section_pattern(current_section, dir_i);
            }
            6 => {
                let repeats = self.project.sections[current_section].repeats;
                let next = (repeats as i32 + dir_i).clamp(1, 16) as u32;
                self.project.set_section_repeats(current_section, next);
            }
            7 => {
                self.project.cycle_section_variation(current_section, dir_i);
            }
            8 => {
                self.project.toggle_loop_form();
            }
            9 => {
                self.project.cycle_transition_boundary(dir_i);
            }
            10 => {
                let next = self.project.transitions.crossfade_seconds + direction * 0.25;
                self.project.set_transition_crossfade(next);
            }
            11 => {
                self.project.toggle_preserve_timing();
            }
            12 => {
                let tpb = self.project.ticks_per_beat.max(1);
                let mut steps = vec![tpb / 4, tpb / 8, tpb / 3, tpb / 2];
                steps.retain(|s| *s >= 1);
                steps.sort_unstable();
                steps.dedup();
                if !steps.is_empty() {
                    let current = steps
                        .iter()
                        .position(|s| *s == self.project.step_ticks)
                        .unwrap_or(0) as i64;
                    let next = (current + i64::from(dir_i)).rem_euclid(steps.len() as i64) as usize;
                    self.project.set_step_ticks(steps[next]);
                }
            }
            13 => {
                let track = self.cursor_track.min(self.project.tracks.len() - 1);
                let current_preset = self.project.tracks[track].preset_index;
                let pos = current_preset.unwrap_or(0) as i64;
                let len = Preset::ALL.len() as i64;
                let next = if current_preset.is_some() {
                    (pos + i64::from(dir_i)).rem_euclid(len) as usize
                } else {
                    0
                };
                self.project.set_track_preset(track, Preset::ALL[next]);
            }
            14 => {
                self.project.toggle_track_muted(self.cursor_track);
            }
            15 => {
                self.project.toggle_track_solo(self.cursor_track);
            }
            _ => {}
        }
    }

    pub fn row_label_value(&self, row: usize) -> (String, String, bool) {
        if self.panel == EditorPanel::Capabilities {
            let idx = capabilities::capability_index_at(self.capability_group, row);
            if row < self.row_count() {
                return (
                    ENGINE_CAPABILITY_REGISTRY[idx].feature.to_owned(),
                    capabilities::capability_value_text(self, idx),
                    true,
                );
            }
            return (String::new(), String::new(), false);
        }
        if self.panel == EditorPanel::Overview && self.resource_browser {
            let files = self.resource_browser_items.len();
            if let Some(item) = self.resource_browser_items.get(row) {
                let dirty_mark = if item.dirty { " *" } else { "" };
                let err_mark = if item.validation_errors.is_empty() {
                    ""
                } else {
                    " !ERR"
                };
                return (
                    format!("[{}] {}", item.kind.tag(), item.file_name),
                    format!("{}{}{}", item.id, dirty_mark, err_mark),
                    true,
                );
            }
            return match row.checked_sub(files) {
                Some(RESOURCE_BROWSER_SAVE_ACTION_OFFSET) if row >= files => {
                    ("Save active resource".into(), "Ctrl+S".into(), true)
                }
                Some(RESOURCE_BROWSER_REVERT_ACTION_OFFSET) if row >= files => {
                    ("Revert unsaved changes".into(), "Ctrl+R".into(), true)
                }
                Some(RESOURCE_BROWSER_CLOSE_ACTION_OFFSET) if row >= files => (
                    "Close resource browser".into(),
                    "Back to Overview".into(),
                    true,
                ),
                _ => (String::new(), String::new(), false),
            };
        }
        if self.panel == EditorPanel::Overview {
            let preset = FmPreset::ALL[self.patch_index % FmPreset::ALL.len()];
            return match row {
                0 => ("Instrument preset".into(), format!("{preset:?}"), false),
                1 => (
                    "Test note Hz".into(),
                    format!("{:.1}", self.frequency_hz),
                    false,
                ),
                2 => ("Tempo BPM".into(), format!("{:.0}", self.tempo_bpm), false),
                3 => ("Transport".into(), self.transport.title().to_owned(), true),
                4 => {
                    let value = match self.loop_fragment_range {
                        Some((start, end)) => format!("{start}..{end}"),
                        None => "off".to_owned(),
                    };
                    ("Loop fragment".into(), value, true)
                }
                5 => (
                    "Metronome".into(),
                    if self.metronome_enabled { "ON" } else { "OFF" }.to_owned(),
                    true,
                ),
                6 => (
                    "Loop form".into(),
                    if self.project.loop_form { "ON" } else { "OFF" }.to_owned(),
                    true,
                ),
                7 => (
                    "Pattern".into(),
                    format!(
                        "{}:{}",
                        self.project.current_pattern,
                        self.project.current_pattern_ref().id
                    ),
                    false,
                ),
                9 => (
                    "Viz page".into(),
                    self.graph_view.page.title().to_owned(),
                    true,
                ),
                10 => (
                    "Graph view".into(),
                    self.graph_view.mode_title().to_owned(),
                    true,
                ),
                11 => (
                    "Rec seek s".into(),
                    format!("{:.2}", self.graph_view.cursor.start_seconds),
                    false,
                ),
                13 => ("Export WAV".into(), "WAV+SVG/PNG".into(), true),
                14 => ("Section jump".into(), "jump +2 sec".into(), true),
                15 => (
                    "Resource browser".into(),
                    if self.resource_browser_workspace_loaded {
                        format!("{} files loaded", self.resource_browser_items.len())
                    } else {
                        "O / open".to_owned()
                    },
                    true,
                ),
                12 => (
                    "Rec zoom s".into(),
                    format!("{:.2}", self.graph_view.cursor.window_seconds),
                    false,
                ),
                _ => ("Test note".into(), "Space/South plays".into(), true),
            };
        }
        if self.panel == EditorPanel::EffectsMixer {
            let rows = self.fx_settings.param_rows();
            let Some(param) = rows.get(row).copied() else {
                return (String::new(), String::new(), false);
            };
            let track = self
                .fx_settings
                .mixer_track_index
                .min(self.project.tracks.len().saturating_sub(1));
            return match param {
                FxMixerParam::TrackMute => (
                    format!("Track {} mute", track + 1),
                    if self.project.tracks[track].muted {
                        "ON"
                    } else {
                        "OFF"
                    }
                    .into(),
                    true,
                ),
                FxMixerParam::TrackSolo => (
                    format!("Track {} solo", track + 1),
                    if self.project.tracks[track].solo {
                        "ON"
                    } else {
                        "OFF"
                    }
                    .into(),
                    true,
                ),
                _ => self.fx_settings.param_label_value(param),
            };
        }
        if self.panel == EditorPanel::SfxVoices {
            let rows = self.sfx.param_rows();
            let Some(param) = rows.get(row).copied() else {
                return (String::new(), String::new(), false);
            };
            if param == SfxParam::PolyphonyLimit {
                return (
                    "Polyphony limit".to_owned(),
                    format!("{}", self.polyphony),
                    true,
                );
            }
            return self.sfx.param_label_value(param);
        }
        if self.panel == EditorPanel::Patches {
            let rows = self.inspector.param_rows();
            let Some(param) = rows.get(row).copied() else {
                return (String::new(), String::new(), false);
            };
            if param == PatchParam::LibraryIndex {
                let idx = self
                    .inspector
                    .library_index
                    .min(self.patch_library.len().saturating_sub(1));
                let id = self
                    .patch_library
                    .entry(idx)
                    .map(|entry| entry.id.as_str())
                    .unwrap_or("none");
                return (
                    format!(
                        "Library [{}/{}]",
                        self.inspector.library_index + 1,
                        self.patch_library.len()
                    ),
                    id.to_owned(),
                    false,
                );
            }
            return self.inspector.param_label_value(param);
        }
        match (self.panel, row) {
            (EditorPanel::Sequencer, 0) => {
                ("Tempo BPM".into(), format!("{:.0}", self.tempo_bpm), false)
            }
            (EditorPanel::Sequencer, 1) => (
                "Music tracks".into(),
                format!("{}", self.track_count),
                false,
            ),
            (EditorPanel::Sequencer, 2) => (
                "Pattern".into(),
                format!(
                    "{}:{}",
                    self.project.current_pattern,
                    self.project.current_pattern_ref().id
                ),
                false,
            ),
            (EditorPanel::Sequencer, 3) => (
                "Pattern loop".into(),
                format!("{}", self.project.current_pattern_ref().loop_ticks),
                false,
            ),
            (EditorPanel::Sequencer, 4) => (
                "Section".into(),
                format!(
                    "{}:{}",
                    self.project.current_section,
                    self.project.current_section_ref().name
                ),
                false,
            ),
            (EditorPanel::Sequencer, 5) => {
                let section = self.project.current_section_ref();
                (
                    "Section pattern".into(),
                    format!("{}", section.pattern_index),
                    false,
                )
            }
            (EditorPanel::Sequencer, 6) => {
                let section = self.project.current_section_ref();
                (
                    "Section repeats".into(),
                    format!("{}", section.repeats),
                    false,
                )
            }
            (EditorPanel::Sequencer, 7) => {
                let section = self.project.current_section_ref();
                let value = match section.variation_pattern_index {
                    Some(index) => format!("{index}"),
                    None => "off".to_owned(),
                };
                ("Section variation".into(), value, false)
            }
            (EditorPanel::Sequencer, 8) => (
                "Loop form".into(),
                if self.project.loop_form { "ON" } else { "OFF" }.into(),
                true,
            ),
            (EditorPanel::Sequencer, 9) => {
                use syringa_p::audio::resources::TransitionBoundary as Tb;
                let value = match self.project.transitions.boundary {
                    Tb::LoopBoundary => "Loop",
                    Tb::SectionBoundary => "Section",
                    Tb::Immediate => "Immediate",
                };
                ("Transition".into(), value.into(), false)
            }
            (EditorPanel::Sequencer, 10) => (
                "Crossfade s".into(),
                format!("{:.2}", self.project.transitions.crossfade_seconds),
                false,
            ),
            (EditorPanel::Sequencer, 11) => (
                "Preserve timing".into(),
                if self.project.transitions.preserve_timing {
                    "ON"
                } else {
                    "OFF"
                }
                .into(),
                true,
            ),
            (EditorPanel::Sequencer, 12) => (
                "Grid step".into(),
                format!("{}", self.project.step_ticks),
                false,
            ),
            (EditorPanel::Sequencer, 13) => {
                let track = self.cursor_track.min(self.project.tracks.len() - 1);
                (
                    "Track patch".into(),
                    format!("{}:{}", track + 1, self.project.tracks[track].patch_label),
                    false,
                )
            }
            (EditorPanel::Sequencer, 14) => {
                let track = self.cursor_track.min(self.project.tracks.len() - 1);
                (
                    "Track mute".into(),
                    if self.project.tracks[track].muted {
                        "ON"
                    } else {
                        "OFF"
                    }
                    .into(),
                    true,
                )
            }
            (EditorPanel::Sequencer, 15) => {
                let track = self.cursor_track.min(self.project.tracks.len() - 1);
                (
                    "Track solo".into(),
                    if self.project.tracks[track].solo {
                        "ON"
                    } else {
                        "OFF"
                    }
                    .into(),
                    true,
                )
            }

            (EditorPanel::Overview, _) => ("Status".into(), self.status.clone(), false),
            _ => (String::new(), String::new(), false),
        }
    }
}

fn wrap_index(current: usize, direction: f32, len: usize) -> usize {
    if direction >= 0.0 {
        (current + 1) % len.max(1)
    } else {
        (current + len.saturating_sub(1)) % len.max(1)
    }
}

fn just_pressed(input: &InputSnapshot, key: Key, gamepad: GamepadButton) -> bool {
    input.key(key) == ButtonState::JustPressed
        || input.any_gamepad_button(gamepad) == ButtonState::JustPressed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SequencerDragKind {
    Move,
    Duration,
    Velocity,
}

#[derive(Clone)]
struct SequencerDrag {
    kind: SequencerDragKind,
    track: usize,
    note_index: usize,
    tick: u32,
    note: syringa_p::audio::Note,
}

#[derive(Debug, Clone, Copy)]
struct SequencerGridGeometry {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    track_height: f32,
    track_count: usize,
    window_start: u32,
    window_end: u32,
    step: u32,
}

/// Host state combining pure UI state with native AudioOutput (optional) and
/// offline FmSynth validation of every audition.
pub struct EditorApp {
    pub state: EditorState,
    pub pointer: PointerDispatcher,
    pointer_viewport: Vec2,
    sequencer_drag: Option<SequencerDrag>,
    parameter_drag: Option<PointerTarget>,
    overview_drag: Option<GraphViewState>,
    native_live: Option<NativeLiveAudio>,
    native_snapshot: Option<NativeLiveSnapshot>,
    last_note: Option<FmNoteId>,
    pub last_peak: f32,
    pub native_audio_active: bool,
    pub active_sfx_notes: Vec<(FmNoteId, f32)>,
    pub live: LiveAudioCore,
    pub voice_history: Vec<VoiceHistorySample>,
    pub live_pcm_stereo: Vec<f32>,
    pub live_music_bus_mono: Vec<f32>,
    pub live_sfx_bus_mono: Vec<f32>,
    last_tick_instant: Option<Instant>,
    voice_history_accum_frames: usize,
    pub graph_buffer: LiveAudioBuffer,
    pub live_spectrogram: Option<Spectrogram>,
    pub last_music_dry_mono: Vec<f32>,
    pub last_music_wet_mono: Vec<f32>,
    pub last_render_block_ns: u64,
    pub render_ratio_history: Vec<(f32, f32)>,
    pub queue_history: Vec<(f32, f32)>,
    pub resource_workspace: Option<ResourceWorkspace>,
    pub export_dir: PathBuf,
    pub last_export: Option<EditorExportPaths>,
    spectrogram_analyzer: SpectrogramAnalyzer,
    last_spectrogram_pushed: u64,
}

impl EditorApp {
    /// Creates the editor; `use_native_audio` enables real device playback and falls
    /// back to offline synthesis verification when no device is available.
    pub fn new(use_native_audio: bool) -> Result<Self, String> {
        let audio = if use_native_audio {
            AudioOutput::new(16, 256).ok()
        } else {
            None
        };
        let native_audio_active = audio.is_some();
        let sample_rate = audio
            .as_ref()
            .map(|out| out.info().sample_rate)
            .unwrap_or(48_000);
        let state = EditorState::default();
        let live = LiveAudioCore::new(
            &state.project,
            &state.sfx,
            state.fx_settings.clone(),
            sample_rate,
        )?;
        let native_live = match audio {
            Some(output) => Some(NativeLiveAudio::new(
                &state.project,
                &state.sfx,
                state.fx_settings.clone(),
                output,
            )?),
            None => None,
        };
        let mut app = Self {
            state,
            pointer: PointerDispatcher::new(),
            pointer_viewport: Vec2::new(1280.0, 720.0),
            sequencer_drag: None,
            parameter_drag: None,
            overview_drag: None,
            native_live,
            native_snapshot: None,
            last_note: None,
            last_peak: 0.0,
            native_audio_active,
            active_sfx_notes: Vec::new(),
            live,
            voice_history: Vec::new(),
            live_pcm_stereo: Vec::new(),
            live_music_bus_mono: Vec::new(),
            live_sfx_bus_mono: Vec::new(),
            last_tick_instant: None,
            voice_history_accum_frames: 0,
            graph_buffer: LiveAudioBuffer::new(
                sample_rate,
                visualization::RECORDING_CAPACITY_SECONDS,
            ),
            live_spectrogram: None,
            last_music_dry_mono: Vec::new(),
            last_music_wet_mono: Vec::new(),
            last_render_block_ns: 0,
            render_ratio_history: Vec::new(),
            queue_history: Vec::new(),
            resource_workspace: None,
            export_dir: PathBuf::from("target/audio-diagnostics/editor/default-export"),
            last_export: None,
            spectrogram_analyzer: SpectrogramAnalyzer::new(),
            last_spectrogram_pushed: 0,
        };
        let initial_pcm = app.render_offline_preview(8_192)?;
        app.last_peak = initial_pcm
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        if !app.last_peak.is_finite() || app.last_peak <= 0.001 {
            return Err("engine FM preview produced silent or non-finite samples".to_owned());
        }
        let config = SpectrogramConfig {
            sample_rate,
            fft_size: 1024,
            hop_size: 512,
            ..Default::default()
        };
        app.live_spectrogram = Some(app.spectrogram_analyzer.from_samples(&initial_pcm, &config));
        Ok(app)
    }

    pub fn new_with_workspace(
        use_native_audio: bool,
        workspace: ResourceWorkspace,
    ) -> Result<Self, String> {
        let mut app = Self::new(use_native_audio)?;
        app.set_resource_workspace(workspace);
        Ok(app)
    }

    pub fn set_resource_workspace(&mut self, workspace: ResourceWorkspace) {
        self.state.sfx.set_catalog(workspace.patch_catalog.clone());
        self.resource_workspace = Some(workspace);
        self.state.last_resource_errors.clear();
        self.state.resource_browser = true;
        self.state.panel = EditorPanel::Overview;
        self.state.selected_row = 0;
        self.state.sequencer_focus = SequencerFocus::Params;
        self.refresh_resource_ui_cache();
        self.state.status = format!(
            "Resource workspace loaded: {} file(s), {} load warning(s)",
            self.state.resource_browser_items.len(),
            self.state.resource_load_errors.len()
        );
    }

    pub fn refresh_resource_ui_cache(&mut self) {
        let Some(ws) = self.resource_workspace.as_mut() else {
            self.state.resource_browser_workspace_loaded = false;
            self.state.resource_browser_items.clear();
            self.state.resource_load_errors.clear();
            self.state.active_resource_id = None;
            self.state.active_resource_dirty = false;
            return;
        };
        ws.sync_active_from_editor(&self.state);
        self.state.resource_browser_workspace_loaded = true;
        self.state.resource_load_errors = ws.load_errors.clone();
        let mut items = Vec::with_capacity(ws.documents.len());
        for (index, doc) in ws.documents.iter().enumerate() {
            let errors = ws.document_validation_errors(index, None);
            items.push(ResourceBrowserItem {
                kind: doc.kind,
                file_name: doc.file_name.clone(),
                id: doc.id().to_owned(),
                dirty: doc.is_dirty(),
                validation_errors: errors,
            });
        }
        self.state.active_resource_id = ws
            .active_document
            .and_then(|i| ws.document_id(i))
            .map(str::to_owned);
        self.state.active_resource_dirty = ws
            .active_document
            .and_then(|i| ws.documents.get(i))
            .is_some_and(ResourceDocument::is_dirty);
        self.state.resource_browser_items = items;
        if self.state.panel == EditorPanel::Overview && self.state.resource_browser {
            let max_row = self.state.row_count().saturating_sub(1);
            self.state.selected_row = self.state.selected_row.min(max_row);
        }
    }

    pub fn active_resource_is_dirty(&self) -> bool {
        self.state.active_resource_dirty
    }

    pub fn open_resource_document(&mut self, doc_index: usize) -> Result<(), Vec<String>> {
        let Some(ws) = self.resource_workspace.as_mut() else {
            let errors = vec!["No resource workspace loaded (pass --project <dir>)".to_owned()];
            self.state.last_resource_errors = errors.clone();
            return Err(errors);
        };
        if let Err(errors) = ws.open_document(doc_index, &mut self.state) {
            self.state.last_resource_errors = errors.clone();
            self.state.status = format!("Open resource failed: {}", errors.join(" | "));
            self.refresh_resource_ui_cache();
            return Err(errors);
        }
        self.state.resource_browser = false;
        self.state.last_resource_errors.clear();
        if let Err(error) = self.sync_live_from_state() {
            self.state.status = format!("Opened resource (live sync note: {error})");
        } else {
            let id = self
                .resource_workspace
                .as_ref()
                .and_then(|ws| ws.active_document)
                .and_then(|i| self.resource_workspace.as_ref()?.document_id(i))
                .unwrap_or("resource")
                .to_owned();
            self.state.status = format!("Opened resource {id}");
        }
        self.refresh_resource_ui_cache();
        Ok(())
    }

    pub fn open_selected_resource(&mut self) {
        if !self.state.resource_browser {
            return;
        }
        let row = self.state.selected_row;
        if row < self.state.resource_browser_items.len()
            && let Err(errors) = self.open_resource_document(row)
        {
            self.state.last_resource_errors = errors;
        }
    }

    pub fn save_active_resource(&mut self) -> Result<PathBuf, Vec<String>> {
        let result = match self.resource_workspace.as_mut() {
            None => Err(vec![
                "No resource workspace loaded (pass --project <dir>)".to_owned(),
            ]),
            Some(ws) => match ws.active_document {
                None => Err(vec![
                    "No active resource document open in editor".to_owned(),
                ]),
                Some(doc_index) => ws.save_document(doc_index, &mut self.state),
            },
        };
        match result {
            Ok(path) => {
                let id = self
                    .resource_workspace
                    .as_ref()
                    .and_then(|ws| ws.active_document)
                    .and_then(|i| self.resource_workspace.as_ref()?.document_id(i))
                    .unwrap_or("resource")
                    .to_owned();
                self.state.status = format!("Saved resource {id} to {}", path.display());
                self.state.last_resource_errors.clear();
                self.refresh_resource_ui_cache();
                Ok(path)
            }
            Err(errors) => {
                self.state.status = format!("Save failed: {}", errors.join(" | "));
                self.state.last_resource_errors = errors.clone();
                self.refresh_resource_ui_cache();
                Err(errors)
            }
        }
    }

    pub fn revert_active_resource(&mut self) -> Result<(), String> {
        let result = match self.resource_workspace.as_mut() {
            None => Err(vec![
                "No resource workspace loaded (pass --project <dir>)".to_owned(),
            ]),
            Some(ws) => match ws.active_document {
                None => Err(vec![
                    "No active resource document open in editor".to_owned(),
                ]),
                Some(doc_index) => ws
                    .revert_document(doc_index, &mut self.state)
                    .map(|()| doc_index),
            },
        };
        match result {
            Ok(doc_index) => {
                let id = self
                    .resource_workspace
                    .as_ref()
                    .and_then(|ws| ws.document_id(doc_index))
                    .unwrap_or("resource")
                    .to_owned();
                self.state.last_resource_errors.clear();
                let live_note = match self.sync_live_from_state() {
                    Ok(()) => String::new(),
                    Err(error) => format!(" (live sync note: {error})"),
                };
                self.state.status = format!("Reverted unsaved changes for {id}{live_note}");
                self.refresh_resource_ui_cache();
                Ok(())
            }
            Err(errors) => {
                let message = errors.join(" | ");
                self.state.status = format!("Revert failed: {message}");
                self.state.last_resource_errors = errors;
                self.refresh_resource_ui_cache();
                Err(message)
            }
        }
    }

    /// Renders the selected test patch offline and returns peak amplitude.
    pub fn render_offline_preview(&self, samples: usize) -> Result<Vec<f32>, String> {
        if self.state.panel == EditorPanel::SfxVoices {
            return self
                .state
                .sfx
                .render_offline_samples(samples, self.state.sfx.variation_counter)
                .map(|render| render.samples);
        }
        let patch = self.state.current_patch();
        let role = VoiceKind::Music;
        let mut synth = Box::new(FmSynth::new(self.state.polyphony, 48_000));
        let id = synth.note_on_role(patch, self.state.frequency_hz, self.state.velocity, role);
        let total = samples.max(64);
        let mut samples = vec![0.0_f32; total];
        let gate = (total * 7 / 10).clamp(1, total - 1);
        synth.render(&mut samples[..gate]);
        synth.note_off(id);
        synth.render(&mut samples[gate..]);
        Ok(samples)
    }

    fn start_native_audition(
        &mut self,
        patch: syringa_p::audio::FmPatch,
        frequency: f32,
        velocity: f32,
        duration_seconds: f32,
    ) -> Result<(), String> {
        let Some(native) = &mut self.native_live else {
            return Ok(());
        };
        for (old_id, _) in self.active_sfx_notes.drain(..) {
            native.send(native_live::NativeLiveCommand::StopAudition(old_id))?;
        }
        let id = native.start_audition(patch, frequency, velocity)?;
        self.last_note = Some(id);
        self.active_sfx_notes
            .push((id, duration_seconds.clamp(0.05, 2.0)));
        Ok(())
    }

    /// Plays the current test patch through native AudioOutput when available and
    /// always verifies the engine synth renders finite non-silent samples.
    pub fn play_test_note(&mut self) -> Result<f32, String> {
        if self.state.panel == EditorPanel::SfxVoices {
            return self.play_sfx_audition();
        }
        let preview = self.render_offline_preview(4_096)?;
        let peak = preview.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        if !peak.is_finite() || peak <= 0.001 || preview.iter().any(|s| !s.is_finite()) {
            return Err("engine FM preview produced silent or non-finite samples".to_owned());
        }
        if let Some(native) = &mut self.native_live {
            native.send(native_live::NativeLiveCommand::SetOutputSettings {
                music: self.state.music_volume,
                sfx: self.state.sfx_volume,
                muted: self.state.muted,
            })?;
            let patch = self.state.current_patch();
            self.start_native_audition(patch, self.state.frequency_hz, self.state.velocity, 0.75)?;
        }
        self.last_peak = peak;
        self.state.status = if self.native_audio_active {
            format!("Played via AudioOutput (peak {:.3})", peak)
        } else {
            format!("Played offline synth (peak {:.3})", peak)
        };
        Ok(peak)
    }

    pub fn handle_action(&mut self, action: EditorAction) -> Result<bool, String> {
        if action == EditorAction::ExportWavAndGraphs {
            let dir = self.export_dir.clone();
            match self.export_current_audio_and_graphs(&dir) {
                Ok(paths) => {
                    self.state.status = format!("Exported WAV/SVG/PNG to {}", dir.display());
                    self.last_export = Some(paths);
                }
                Err(error) => self.state.status = format!("Export failed: {error}"),
            }
            return Ok(false);
        }
        let graph_view_before = self.state.graph_view;
        let before_patch = self.state.inspector.patch;
        let before_freq = self.state.frequency_hz;
        let before_vel = self.state.velocity;
        match self.state.handle_action(action) {
            EditorCommand::None => {
                if action == EditorAction::ToggleMute
                    && let Some(native) = &mut self.native_live
                {
                    native.send(native_live::NativeLiveCommand::SetOutputSettings {
                        music: self.state.music_volume,
                        sfx: self.state.sfx_volume,
                        muted: self.state.muted,
                    })?;
                }
                let patch_changed = self.state.inspector.patch != before_patch
                    || self.state.frequency_hz != before_freq
                    || self.state.velocity != before_vel;
                if self.state.panel == EditorPanel::Patches
                    && self.state.inspector.live_audition
                    && patch_changed
                {
                    self.audition_inspector_patch();
                }
                if let Err(error) = self.sync_live_from_state() {
                    self.state.status = format!("Live sync failed: {error}");
                }
                if self.state.graph_view != graph_view_before {
                    self.refresh_visualizations();
                }
                self.refresh_resource_ui_cache();
                Ok(false)
            }
            EditorCommand::Audition => {
                self.play_test_note()?;
                Ok(false)
            }
            EditorCommand::RunAppCommand(kind) => {
                self.run_app_command(kind)?;
                self.refresh_resource_ui_cache();
                Ok(false)
            }
            EditorCommand::Exit => Ok(true),
        }
    }

    pub fn render_sfx_audition(
        &mut self,
        total_frames: usize,
    ) -> Result<SfxAuditionRender, String> {
        self.state.sync_sfx_catalog();
        let render = self
            .state
            .sfx
            .render_offline_samples(total_frames, self.state.sfx.variation_counter)?;
        self.state.sfx.variation_counter = self.state.sfx.variation_counter.wrapping_add(1);
        Ok(render)
    }

    pub fn render_preview_with_sfx_layer(
        &self,
        frames: usize,
    ) -> Result<SfxLayeredPreview, String> {
        sfx_lab::render_layered_preview(&self.state.project, &self.state.sfx, frames)
    }

    pub fn play_sfx_audition(&mut self) -> Result<f32, String> {
        self.state.sync_sfx_catalog();
        let render = self.state.sfx.render_offline_samples(
            sfx_lab::SFX_PREVIEW_FRAMES,
            self.state.sfx.variation_counter,
        )?;
        self.state.sfx.variation_counter = self.state.sfx.variation_counter.wrapping_add(1);
        if !render.peak.is_finite()
            || render.peak <= 0.001
            || render.samples.iter().any(|s| !s.is_finite())
        {
            return Err("SFX preview produced silent or non-finite samples".to_owned());
        }
        let patch = self.state.sfx.effective_patch()?;
        let duration_seconds = self.state.sfx.duration_seconds();
        if self.live.transport.is_playing() {
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::TriggerSfx(
                    self.state.sfx.clone(),
                ))?;
            } else {
                self.live.trigger_sfx_model(&self.state.sfx)?;
            }
        } else if self.native_live.is_some() {
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::SetOutputSettings {
                    music: self.state.music_volume,
                    sfx: self.state.sfx_volume,
                    muted: self.state.muted,
                })?;
            }
            self.start_native_audition(
                patch,
                render.frequency_hz,
                render.velocity,
                duration_seconds,
            )?;
        }
        self.last_peak = render.peak;
        self.state.status = if self.native_audio_active {
            format!(
                "Played SFX {} on SFX bus via AudioOutput (peak {:.3})",
                self.state.sfx.resource.id, render.peak
            )
        } else {
            format!(
                "Played SFX {} on SFX bus (peak {:.3})",
                self.state.sfx.resource.id, render.peak
            )
        };
        Ok(render.peak)
    }

    pub fn try_play_sfx_audition(&mut self, now_seconds: f64) -> Result<bool, String> {
        self.state.sync_sfx_catalog();
        if !self.state.sfx.try_audition_sfx(now_seconds)? {
            return Ok(false);
        }
        self.play_sfx_audition()?;
        Ok(true)
    }

    pub fn update_sfx_note_timers(&mut self, dt_seconds: f32) {
        let dt = if dt_seconds.is_finite() {
            dt_seconds.max(0.0)
        } else {
            0.0
        };
        let mut expired = Vec::new();
        self.active_sfx_notes.retain_mut(|(id, remaining)| {
            *remaining -= dt;
            if *remaining <= 0.0 {
                expired.push(*id);
                false
            } else {
                true
            }
        });
        if let Some(native) = &mut self.native_live {
            for id in expired {
                let _ = native.send(native_live::NativeLiveCommand::StopAudition(id));
            }
        }
    }

    pub fn advance_app_time(&mut self, dt_seconds: f32) {
        self.update_sfx_note_timers(dt_seconds);
    }

    pub fn transport_play_pause(&mut self) {
        self.state.handle_action(EditorAction::TransportPlayPause);
        let _ = self.sync_live_from_state();
    }

    pub fn transport_stop(&mut self) {
        self.state.handle_action(EditorAction::TransportStop);
        let _ = self.sync_live_from_state();
    }

    pub fn toggle_loop_fragment_at_cursor(&mut self) {
        self.state.handle_action(EditorAction::ToggleLoopFragment);
        let _ = self.sync_live_from_state();
    }

    pub fn toggle_metronome(&mut self) {
        self.state.handle_action(EditorAction::ToggleMetronome);
        let _ = self.sync_live_from_state();
    }

    pub fn sync_live_from_state(&mut self) -> Result<(), String> {
        self.state.fx_settings.muted = self.state.muted;
        self.state.fx_settings.polyphony_limit = self.state.polyphony.clamp(4, 8);
        let fx = self.state.fx_settings.clone();

        let fx_changed = self.live.fx_settings != fx;
        if fx_changed {
            self.live.apply_fx_settings(&fx);
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::ApplyFx(fx.clone()))?;
            }
        }
        let project_changed = self.live.source_project() != &self.state.project;
        let music_limit = self.live.music_voice_snapshot().polyphony_limit as usize;
        if project_changed || music_limit != fx.polyphony_limit.clamp(4, 8) {
            self.live.sync_project(&self.state.project, &fx)?;
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::SyncProject(
                    self.state.project.clone(),
                    fx.clone(),
                ))?;
            }
        }
        if self.live.loop_fragment() != self.state.loop_fragment_range {
            self.live
                .set_loop_fragment(&self.state.project, self.state.loop_fragment_range)?;
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::SetLoop(
                    self.state.project.clone(),
                    self.state.loop_fragment_range,
                ))?;
            }
        }
        if self.live.metronome_enabled != self.state.metronome_enabled {
            self.live.metronome_enabled = self.state.metronome_enabled;
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::SetMetronome(
                    self.state.metronome_enabled,
                ))?;
            }
        }

        if self.state.transport != self.live.transport {
            match self.state.transport {
                TransportStatus::Playing => self.live.play(),
                TransportStatus::Paused => self.live.pause(),
                TransportStatus::Stopped => self.live.stop(),
            }
            if let Some(native) = &mut self.native_live {
                native.send(native_live::NativeLiveCommand::SetTransport(
                    self.state.transport,
                ))?;
            }
        }
        self.state.transport = self.live.transport;
        Ok(())
    }

    pub fn advance_live(&mut self, dt_seconds: f32) {
        if self.native_live.is_some() {
            self.poll_native_live();
            return;
        }
        let sr = self.live.sample_rate.max(8_000);
        let total_frames = (dt_seconds.clamp(0.0, 0.2) * sr as f32).round() as usize;
        if total_frames == 0 {
            return;
        }
        let mut rendered = 0;
        while rendered < total_frames {
            let block = (total_frames - rendered).min(live_engine::LIVE_BLOCK_FRAMES);
            let started = Instant::now();
            let chunk = self.live.advance_frames(block);
            let render_ns = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            self.append_live_chunk(chunk, render_ns);
            rendered += block;
        }
        self.state.playhead_tick = self.live.position_ticks();
        self.refresh_visualizations_if_due();
    }

    fn append_live_chunk(&mut self, chunk: LiveRenderChunk, render_ns: u64) {
        let sr = self.live.sample_rate.max(8_000);
        let max_frames = sr as usize * 2;
        let frames = chunk.frames();
        self.last_render_block_ns = render_ns;
        let budget_ns = (frames.max(1) as f32 * 1e9 / sr as f32).max(1.0);
        let ratio = render_ns as f32 / budget_ns;
        let queue_ratio = self
            .native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.queue_fill_ratio)
            .unwrap_or(0.0);
        let t = self
            .native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.audio_clock_seconds)
            .unwrap_or_else(|| self.live.audio_clock_seconds()) as f32;
        self.render_ratio_history.push((t, ratio));
        self.queue_history.push((t, queue_ratio));
        if self.render_ratio_history.len() > 240 {
            self.render_ratio_history.remove(0);
        }
        if self.queue_history.len() > 240 {
            self.queue_history.remove(0);
        }
        if self.live.transport.is_playing() {
            self.graph_buffer.push_stereo(&chunk.left, &chunk.right);
        }
        self.last_music_dry_mono = chunk.music_dry_mono.clone();
        self.last_music_wet_mono = chunk.music_bus_mono.clone();
        self.live_pcm_stereo
            .extend_from_slice(&chunk.interleaved_stereo);
        self.live_music_bus_mono
            .extend_from_slice(&chunk.music_bus_mono);
        self.live_sfx_bus_mono
            .extend_from_slice(&chunk.sfx_bus_mono);

        if self.live_pcm_stereo.len() > max_frames * 2 {
            let excess_samples = self.live_pcm_stereo.len() - max_frames * 2;
            self.live_pcm_stereo.drain(0..excess_samples);
        }
        if self.live_music_bus_mono.len() > max_frames {
            let excess = self.live_music_bus_mono.len() - max_frames;
            self.live_music_bus_mono.drain(0..excess);
        }
        if self.live_sfx_bus_mono.len() > max_frames {
            let excess = self.live_sfx_bus_mono.len() - max_frames;
            self.live_sfx_bus_mono.drain(0..excess);
        }

        self.voice_history_accum_frames += frames;
        let history_step = (sr as usize / 50).max(1);
        while self.voice_history_accum_frames >= history_step {
            self.voice_history_accum_frames -= history_step;
            let snap = self
                .native_snapshot
                .as_ref()
                .map(|snapshot| snapshot.music_voices)
                .unwrap_or_else(|| self.live.music_voice_snapshot());
            let position_seconds = self
                .native_snapshot
                .as_ref()
                .map(|snapshot| snapshot.position.position_seconds)
                .unwrap_or_else(|| self.live.position().position_seconds);
            self.voice_history.push(VoiceHistorySample {
                time_seconds: position_seconds as f32,
                active: snap.active_voices,
                limit: snap.polyphony_limit,
                steals: snap.voice_stealing_count,
            });
            if self.voice_history.len() > 240 {
                let excess = self.voice_history.len() - 240;
                self.voice_history.drain(0..excess);
            }
        }
    }

    fn poll_native_live(&mut self) {
        let Some(native) = &mut self.native_live else {
            return;
        };
        let Some(snapshot) = native.latest_snapshot() else {
            return;
        };
        if let Some(error) = &snapshot.last_error {
            self.state.status = format!("Audio worker: {error}");
        }
        self.last_render_block_ns = snapshot.render_block_ns;
        self.state.playhead_tick = snapshot.position_ticks;
        self.live.note_events.clone_from(&snapshot.note_events);
        self.live.last_demo_pcm.clone_from(&snapshot.last_demo_pcm);
        self.live
            .last_steal_demo
            .clone_from(&snapshot.last_steal_demo);
        let chunk = snapshot.chunk.clone();
        self.native_snapshot = Some(snapshot);
        if let Some(chunk) = chunk {
            self.append_live_chunk(chunk, self.last_render_block_ns);
        }
        self.refresh_visualizations_if_due();
    }

    fn refresh_visualizations_if_due(&mut self) {
        self.state.graph_view.recording_duration_seconds =
            self.graph_buffer.total_duration_seconds();
        let min_gap_frames = (0.15 * self.live.sample_rate.max(8_000) as f32) as u64;
        if self.live_spectrogram.is_none()
            || self
                .graph_buffer
                .total_pushed_samples()
                .saturating_sub(self.last_spectrogram_pushed)
                >= min_gap_frames
        {
            self.refresh_visualizations();
        }
    }

    pub fn tick_live(&mut self) {
        let now = Instant::now();
        let dt = self
            .last_tick_instant
            .replace(now)
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(0.0, 0.1);

        if let Err(error) = self.sync_live_from_state() {
            self.state.status = format!("Live sync: {error}");
        }
        self.update_sfx_note_timers(dt);
        if self.native_live.is_some() {
            self.poll_native_live();
        } else {
            self.advance_live(dt);
        }
    }

    fn audition_inspector_patch(&mut self) {
        match self.render_offline_preview(4_096) {
            Ok(preview) => {
                let peak = preview.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
                if peak.is_finite() {
                    self.last_peak = peak;
                }
                self.state.inspector.auto_audition_count =
                    self.state.inspector.auto_audition_count.saturating_add(1);
                self.state.status = format!("Live preview peak {peak:.3}");
                if self.native_live.is_some() {
                    if let Some(native) = &mut self.native_live {
                        let _ = native.send(native_live::NativeLiveCommand::SetOutputSettings {
                            music: self.state.music_volume,
                            sfx: self.state.sfx_volume,
                            muted: self.state.muted,
                        });
                    }
                    if peak > 0.001 {
                        let _ = self.start_native_audition(
                            self.state.inspector.patch,
                            self.state.frequency_hz,
                            self.state.velocity,
                            0.75,
                        );
                    }
                }
            }
            Err(error) => self.state.status = format!("Live preview unavailable: {error}"),
        }
    }

    pub fn patch_validation_errors(&self) -> Vec<String> {
        self.state.patch_validation_errors()
    }

    pub fn assign_inspector_patch_to_track(&mut self, track_index: usize) -> Result<bool, String> {
        self.state.assign_inspector_patch_to_track(track_index)
    }

    pub fn current_graph_window(&self) -> AudioGraphWindow<'_> {
        self.graph_buffer
            .window(self.state.graph_view.effective_mode())
    }

    pub fn refresh_visualizations(&mut self) {
        self.state.graph_view.recording_duration_seconds =
            self.graph_buffer.total_duration_seconds();
        let window = self
            .graph_buffer
            .window(self.state.graph_view.effective_mode());
        if window.left.is_empty() {
            return;
        }
        let config = SpectrogramConfig {
            sample_rate: self.graph_buffer.sample_rate(),
            fft_size: 1024,
            hop_size: 512,
            ..Default::default()
        };
        let spec = self.spectrogram_analyzer.from_samples(window.left, &config);
        self.live_spectrogram = Some(spec);
        self.last_spectrogram_pushed = self.graph_buffer.total_pushed_samples();
    }

    pub fn output_load_snapshot(&self) -> (OutputMetricsSnapshot, f32) {
        let budget_ns = (live_engine::LIVE_BLOCK_FRAMES as u64 * 1_000_000_000)
            / u64::from(self.live.sample_rate.max(1));
        if let Some(snapshot) = &self.native_snapshot {
            let mut metrics = snapshot.output_metrics;
            if metrics.budget_ns == 0 {
                metrics.budget_ns = budget_ns;
            }
            if metrics.render_block_ns == 0 {
                metrics.render_block_ns = self.last_render_block_ns;
            }
            (metrics, snapshot.queue_fill_ratio)
        } else {
            (
                OutputMetricsSnapshot {
                    underrun_count: 0,
                    stream_errors: 0,
                    render_block_ns: self.last_render_block_ns,
                    budget_ns,
                    budget_overruns: 0,
                },
                0.0,
            )
        }
    }

    pub fn live_position(&self) -> BarPosition {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.position)
            .unwrap_or_else(|| self.live.position())
    }

    pub fn live_audio_clock_seconds(&self) -> f64 {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.audio_clock_seconds)
            .unwrap_or_else(|| self.live.audio_clock_seconds())
    }

    pub fn live_music_total_samples(&self) -> u64 {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.music_total_samples)
            .unwrap_or_else(|| self.live.sequencer.total_samples())
    }

    pub fn live_sequencer_snapshot(&self) -> SequencerSnapshot {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.sequencer)
            .unwrap_or_else(|| self.live.sequencer.snapshot())
    }

    pub fn live_music_voice_snapshot(&self) -> VoiceSnapshot {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.music_voices)
            .unwrap_or_else(|| self.live.music_voice_snapshot())
    }

    pub fn live_sfx_voice_snapshot(&self) -> VoiceSnapshot {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.sfx_voices)
            .unwrap_or_else(|| self.live.sfx_voice_snapshot())
    }

    pub fn live_aux_music_voice_snapshot(&self) -> VoiceSnapshot {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.aux_music_voices)
            .unwrap_or_else(|| self.live.aux_music_voice_snapshot())
    }

    pub fn live_effects_snapshot(&self) -> EffectsSnapshot {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.effects)
            .unwrap_or_else(|| EffectsSnapshot::capture(self.live.effects()))
    }

    pub fn live_note_events(&self) -> &[SequencerNoteEvent] {
        self.native_snapshot
            .as_ref()
            .map(|snapshot| snapshot.note_events.as_slice())
            .unwrap_or(&self.live.note_events)
    }

    pub fn native_live_snapshot(&self) -> Option<&NativeLiveSnapshot> {
        self.native_snapshot.as_ref()
    }

    pub fn native_worker_stats(&self) -> Option<syringa_p::audio::AudioWorkerStatsSnapshot> {
        self.native_live
            .as_ref()
            .map(NativeLiveAudio::stats_snapshot)
    }

    pub fn set_pointer_viewport(&mut self, width: u32, height: u32) {
        self.pointer_viewport = Vec2::new(width.max(1) as f32, height.max(1) as f32);
    }

    fn pointer_rect(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> pointer::LogicalRect {
        let world_height = 12.0;
        let world_width = world_height * self.pointer_viewport.x / self.pointer_viewport.y.max(1.0);
        let logical = |x: f32, y: f32| {
            Vec2::new(
                (x / world_width + 0.5) * self.pointer_viewport.x,
                (0.5 - y / world_height) * self.pointer_viewport.y,
            )
        };
        pointer::LogicalRect::new(logical(x0, y0), logical(x1, y1))
    }

    fn pointer_world(&self, position: Vec2) -> VectorPoint {
        let world_height = 12.0;
        let world_width = world_height * self.pointer_viewport.x / self.pointer_viewport.y.max(1.0);
        VectorPoint::new(
            (position.x / self.pointer_viewport.x - 0.5) * world_width,
            (0.5 - position.y / self.pointer_viewport.y) * world_height,
        )
    }

    fn sequencer_grid_geometry(&self) -> SequencerGridGeometry {
        let height = 12.0;
        let half_width = height * self.pointer_viewport.x / self.pointer_viewport.y.max(1.0) * 0.5;
        let left = -half_width + 0.35;
        let right = half_width - 0.35;
        let params_w = (right - left) * 0.32;
        let x0 = left + params_w + 0.25;
        let y0 = -height * 0.5 + 1.05;
        let y1 = height * 0.5 - 2.05;
        let width = (right - x0).max(1.0);
        let gx0 = x0 + 0.16;
        let labels_w = 2.75_f32.min(width * 0.32);
        let grid_left = gx0 + labels_w + 0.12;
        let grid_right = right - 0.2;
        let tracks_top = y1 - 1.32 - 0.06;
        let tracks_bottom = y0 + 0.66;
        let track_count = self.state.project.tracks.len().clamp(1, 8);
        let track_height = ((tracks_top - tracks_bottom) / track_count as f32).max(0.05);
        let (window_start, window_end, step) =
            score_view::grid_window(&self.state, self.state.grid_visible_steps);
        SequencerGridGeometry {
            left: grid_left,
            right: grid_right,
            top: tracks_top,
            bottom: tracks_bottom,
            track_height,
            track_count,
            window_start,
            window_end,
            step,
        }
    }

    fn sequencer_cell_at(&self, position: Vec2) -> Option<(usize, u32)> {
        let grid = self.sequencer_grid_geometry();
        let point = self.pointer_world(position);
        if point.x < grid.left
            || point.x > grid.right
            || point.y < grid.bottom
            || point.y > grid.top
        {
            return None;
        }
        let track = ((grid.top - point.y) / grid.track_height).floor().max(0.0) as usize;
        let ratio = ((point.x - grid.left) / (grid.right - grid.left).max(0.001)).clamp(0.0, 1.0);
        let steps = ((grid.window_end - grid.window_start) / grid.step.max(1)).max(1);
        let step_index = (ratio * steps as f32).floor() as u32;
        let tick = grid
            .window_start
            .saturating_add(step_index.saturating_mul(grid.step.max(1)))
            .min(grid.window_end.saturating_sub(1));
        Some((track.min(grid.track_count - 1), tick))
    }

    fn rebuild_pointer_zones(&mut self) {
        let height = 12.0;
        let half_width = height * self.pointer_viewport.x / self.pointer_viewport.y.max(1.0) * 0.5;
        let left = -half_width + 0.35;
        let right = half_width - 0.35;
        let mut zones = Vec::new();
        let tab_width = (right - left) / EditorPanel::ALL.len() as f32;
        for (index, panel) in EditorPanel::ALL.into_iter().enumerate() {
            let x0 = left + index as f32 * tab_width;
            zones.push(pointer::PointerZone::new(
                PointerTarget::Tab(index),
                self.pointer_rect(x0, height * 0.5 - 1.8, x0 + tab_width, height * 0.5 - 1.2),
                panel,
            ));
        }
        if self.state.panel == EditorPanel::Overview {
            let y1 = height * 0.5 - 2.05;
            if self.state.resource_browser {
                let rows = self.state.row_count();
                let start_row = score_view::param_scroll_start(self.state.selected_row, rows, 12);
                let end_row = (start_row + 12).min(rows);
                let px1 = left + (right - left) * 0.44;
                let mut row_y = y1 - 1.12;
                for row in start_row..end_row {
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::ResourceRow(row),
                        self.pointer_rect(left + 0.08, row_y - 0.14, px1 - 0.08, row_y + 0.36),
                        EditorPanel::Overview,
                    ));
                    row_y -= 0.54;
                }
            } else {
                let rows = self.state.row_count();
                let start_row = score_view::param_scroll_start(self.state.selected_row, rows, 11);
                let end_row = (start_row + 11).min(rows);
                let px1 = left + (right - left) * 0.31;
                let mut row_y = y1 - 1.05;
                for row in start_row..end_row {
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::OverviewRow(row),
                        self.pointer_rect(left + 0.08, row_y - 0.12, px1 - 0.08, row_y + 0.34),
                        EditorPanel::Overview,
                    ));
                    row_y -= 0.48;
                }
                if self.state.graph_view.page == OverviewGraphPage::TracksEffects {
                    let y0 = -height * 0.5 + 1.05;
                    let y1 = height * 0.5 - 2.05;
                    let px1 = left + (right - left) * 0.31;
                    let timeline = visualization::grid_2x2((px1 + 0.24, y0, right, y1))[0];
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::OverviewTimeline,
                        self.pointer_rect(
                            timeline.min.x,
                            timeline.min.y,
                            timeline.max.x,
                            timeline.max.y,
                        ),
                        EditorPanel::Overview,
                    ));
                }
            }
        } else if self.state.panel == EditorPanel::Sequencer {
            let grid = self.sequencer_grid_geometry();
            let span = (grid.window_end - grid.window_start).max(1) as f32;
            let cell_width = (grid.right - grid.left).max(0.001)
                / ((grid.window_end - grid.window_start) / grid.step.max(1)).max(1) as f32;
            for track in 0..grid.track_count {
                let row_top = grid.top - track as f32 * grid.track_height;
                let row_bottom = row_top - grid.track_height;
                for (note_index, note) in self.state.project.track_notes(track).iter().enumerate() {
                    let note_end = note.start_tick.saturating_add(note.duration_ticks);
                    if note_end <= grid.window_start || note.start_tick >= grid.window_end {
                        continue;
                    }
                    let visible_start = note.start_tick.max(grid.window_start);
                    let visible_end = note_end.min(grid.window_end).max(visible_start);
                    let nx0 = grid.left
                        + (visible_start - grid.window_start) as f32 / span
                            * (grid.right - grid.left);
                    let nx1 = (grid.left
                        + (visible_end - grid.window_start) as f32 / span
                            * (grid.right - grid.left))
                        .max(nx0 + 0.03)
                        .min(grid.right);
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::SequencerDuration {
                            track,
                            note_index,
                            tick: note.start_tick,
                        },
                        self.pointer_rect(
                            (nx1 - cell_width * 0.25).max(nx0),
                            row_bottom + 0.05,
                            nx1,
                            row_top - 0.05,
                        ),
                        EditorPanel::Sequencer,
                    ));
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::SequencerNote {
                            track,
                            note_index,
                            tick: note.start_tick,
                        },
                        self.pointer_rect(nx0, row_bottom + 0.05, nx1, row_top - 0.05),
                        EditorPanel::Sequencer,
                    ));
                }
            }
            let steps = ((grid.window_end - grid.window_start) / grid.step.max(1)).max(1);
            for track in 0..grid.track_count {
                let row_top = grid.top - track as f32 * grid.track_height;
                let row_bottom = row_top - grid.track_height;
                for step_index in 0..steps {
                    let tick = grid.window_start + step_index * grid.step.max(1);
                    let x0 = grid.left + step_index as f32 * cell_width;
                    zones.push(pointer::PointerZone::new(
                        PointerTarget::SequencerCell { track, tick },
                        self.pointer_rect(x0, row_bottom, x0 + cell_width, row_top),
                        EditorPanel::Sequencer,
                    ));
                }
            }
        } else if matches!(
            self.state.panel,
            EditorPanel::Patches
                | EditorPanel::SfxVoices
                | EditorPanel::EffectsMixer
                | EditorPanel::Capabilities
        ) {
            let panel = self.state.panel;
            let y1 = height * 0.5 - 2.05;
            let left_w = (right - left)
                * match panel {
                    EditorPanel::EffectsMixer => 0.32,
                    EditorPanel::Capabilities => 0.68,
                    _ => 0.35,
                };
            let px1 = left + left_w;
            let rows = self.state.row_count();
            let visible = if panel == EditorPanel::Capabilities {
                13
            } else {
                12
            };
            let start_row = score_view::param_scroll_start(self.state.selected_row, rows, visible);
            let end_row = (start_row + visible).min(rows);
            let (mut row_y, row_step) = match panel {
                EditorPanel::EffectsMixer => (y1 - 1.2, 0.56),
                EditorPanel::Capabilities => (y1 - 1.24, 0.51),
                _ => (y1 - 1.3, 0.57),
            };
            for row in start_row..end_row {
                zones.push(pointer::PointerZone::new(
                    PointerTarget::ParameterRow { panel, row },
                    self.pointer_rect(left + 0.1, row_y - 0.14, px1 - 0.1, row_y + 0.38),
                    panel,
                ));
                row_y -= row_step;
            }
            if panel == EditorPanel::Patches
                && self.state.inspector.scope == PatchInspectorScope::Matrix
            {
                let frame =
                    patch_lab::patch_graph_frame_rects((left, -height * 0.5 + 1.05, right, y1))[0];
                let cell_w = (frame.max.x - frame.min.x - 0.36) / 4.0;
                let cell_h = (frame.max.y - frame.min.y - 0.78) / 4.0;
                for row in 0..4 {
                    for col in 0..4 {
                        let x0 = frame.min.x + 0.18 + col as f32 * cell_w;
                        let cell_y1 = frame.max.y - 0.6 - row as f32 * cell_h;
                        zones.push(pointer::PointerZone::new(
                            PointerTarget::PatchMatrixCell { row, col },
                            self.pointer_rect(
                                x0,
                                cell_y1 - cell_h + 0.05,
                                x0 + cell_w - 0.05,
                                cell_y1,
                            ),
                            EditorPanel::Patches,
                        ));
                    }
                }
            }
        }
        self.pointer.set_zones(zones);
    }

    fn select_sequencer_cell(&mut self, track: usize, tick: u32) {
        self.state
            .handle_action(EditorAction::SetGridCursor(track, tick));
        self.state.sequencer_focus = SequencerFocus::Grid;
    }

    fn select_sequencer_note(&mut self, track: usize, tick: u32) {
        self.select_sequencer_cell(track, tick);
    }

    fn finish_sequencer_edit(&mut self) -> Result<(), String> {
        self.state.sync_after_project_change();
        self.sync_live_from_state()
    }

    fn click_sequencer_cell(&mut self, track: usize, tick: u32) -> Result<(), String> {
        self.select_sequencer_cell(track, tick);
        if self.state.project.find_note_at(track, tick).is_none() {
            self.state.project.add_note(
                track,
                tick,
                self.state.project.step_ticks.max(1),
                self.state.cursor_pitch_hz,
                self.state.velocity,
            );
            self.select_sequencer_cell(track, tick);
            self.finish_sequencer_edit()?;
        }
        Ok(())
    }

    fn remove_sequencer_target(&mut self, target: PointerTarget) -> Result<(), String> {
        let (track, note_index) = match target {
            PointerTarget::SequencerNote {
                track, note_index, ..
            }
            | PointerTarget::SequencerDuration {
                track, note_index, ..
            } => (track, note_index),
            PointerTarget::SequencerCell { track, tick } => {
                let Some(note_index) = self.state.project.find_note_at(track, tick) else {
                    return Ok(());
                };
                (track, note_index)
            }
            _ => return Ok(()),
        };
        if self.state.project.remove_note(track, note_index) {
            self.select_sequencer_cell(track, self.state.cursor_tick);
            self.finish_sequencer_edit()?;
        }
        Ok(())
    }

    fn begin_sequencer_drag(&mut self, target: PointerTarget, shift_down: bool) {
        let (kind, track, note_index, tick) = match target {
            PointerTarget::SequencerDuration {
                track,
                note_index,
                tick,
            } => (SequencerDragKind::Duration, track, note_index, tick),
            PointerTarget::SequencerNote {
                track,
                note_index,
                tick,
            } => (
                if shift_down {
                    SequencerDragKind::Velocity
                } else {
                    SequencerDragKind::Move
                },
                track,
                note_index,
                tick,
            ),
            _ => return,
        };
        let Some(note) = self
            .state
            .project
            .track_notes(track)
            .get(note_index)
            .copied()
        else {
            return;
        };
        self.select_sequencer_note(track, tick);
        self.sequencer_drag = Some(SequencerDrag {
            kind,
            track,
            note_index,
            tick,
            note,
        });
    }

    fn move_sequencer_drag(&mut self, current: Vec2) {
        let Some(drag) = &self.sequencer_drag else {
            return;
        };
        match drag.kind {
            SequencerDragKind::Move | SequencerDragKind::Duration => {
                if let Some((track, tick)) = self.sequencer_cell_at(current) {
                    let track = if drag.kind == SequencerDragKind::Move {
                        track
                    } else {
                        drag.track
                    };
                    self.select_sequencer_cell(track, tick);
                }
            }
            SequencerDragKind::Velocity => {}
        }
    }

    fn end_sequencer_drag(&mut self, origin: Vec2, current: Vec2) -> Result<(), String> {
        let Some(drag) = self.sequencer_drag.take() else {
            return Ok(());
        };
        match drag.kind {
            SequencerDragKind::Move => {
                if let Some((_track, tick)) = self.sequencer_cell_at(current) {
                    self.state.project.move_note(
                        drag.track,
                        drag.note_index,
                        tick,
                        drag.note.frequency,
                    );
                    self.select_sequencer_cell(drag.track, tick);
                }
            }
            SequencerDragKind::Duration => {
                if let Some((_track, tick)) = self.sequencer_cell_at(current) {
                    let delta = i64::from(tick) - i64::from(drag.tick);
                    let step = i64::from(self.state.project.step_ticks.max(1));
                    let duration = (i64::from(drag.note.duration_ticks) + delta).max(step);
                    self.state.project.set_note_duration(
                        drag.track,
                        drag.note_index,
                        duration.min(i64::from(u32::MAX)) as u32,
                    );
                    self.select_sequencer_cell(drag.track, drag.tick);
                }
            }
            SequencerDragKind::Velocity => {
                let velocity = drag.note.velocity + (origin.y - current.y) / 200.0;
                self.state
                    .project
                    .set_note_velocity(drag.track, drag.note_index, velocity);
                self.select_sequencer_cell(drag.track, drag.tick);
            }
        }
        self.finish_sequencer_edit()
    }

    fn handle_sequencer_wheel(&mut self, delta: Vec2, shift_down: bool) {
        if shift_down {
            let direction = if delta.y != 0.0 { delta.y } else { delta.x };
            if direction == 0.0 {
                return;
            }
            let current = self.state.grid_visible_steps.max(1);
            self.state.grid_visible_steps = if direction > 0.0 {
                (current / 2).max(1)
            } else {
                current.saturating_mul(2).min(64)
            };
            return;
        }
        if delta.y == 0.0 {
            return;
        }
        let direction = if delta.y > 0.0 { -1 } else { 1 };
        for _ in 0..(delta.y.abs().ceil() as usize).clamp(1, 64) {
            self.state.move_cursor_steps(0, direction);
        }
    }

    fn click_parameter_row(&mut self, panel: EditorPanel, row: usize) -> Result<(), String> {
        self.state.selected_row = row.min(self.state.row_count().saturating_sub(1));
        if panel == EditorPanel::Capabilities {
            return self.run_app_command(AppCommandKind::ApplyCapability);
        }
        let activate = match panel {
            EditorPanel::Patches => self
                .state
                .inspector
                .param_rows()
                .get(self.state.selected_row)
                .is_some_and(|param| {
                    matches!(
                        param,
                        PatchParam::Scope
                            | PatchParam::LoadLibraryEntry
                            | PatchParam::SaveToLibrary
                            | PatchParam::LiveAudition
                    )
                }),
            EditorPanel::EffectsMixer => self
                .state
                .fx_settings
                .param_rows()
                .get(self.state.selected_row)
                .is_some_and(|param| {
                    matches!(
                        param,
                        FxMixerParam::FxBus
                            | FxMixerParam::DelayBypass
                            | FxMixerParam::ReverbBypass
                            | FxMixerParam::DistBypass
                            | FxMixerParam::MasterMute
                            | FxMixerParam::TrackMute
                            | FxMixerParam::TrackSolo
                    )
                }),
            _ => false,
        };
        if activate {
            self.state.handle_action(EditorAction::Increase);
            self.finish_sequencer_edit()?;
        }
        Ok(())
    }

    fn apply_matrix_pointer(
        &mut self,
        row: usize,
        col: usize,
        position: Vec2,
    ) -> Result<(), String> {
        let Some(rect) = self
            .pointer
            .zone_rect(PointerTarget::PatchMatrixCell { row, col })
        else {
            return Ok(());
        };
        let ratio =
            ((position.x - rect.min.x) / (rect.max.x - rect.min.x).max(0.001)).clamp(0.0, 1.0);
        let weight = ratio * 16.0 - 8.0;
        self.state.inspector.matrix_row = row;
        self.state.inspector.matrix_col = col;
        if let Some(selected) = self
            .state
            .inspector
            .param_rows()
            .iter()
            .position(|param| *param == PatchParam::ModWeight)
        {
            self.state.selected_row = selected;
        }
        self.state.inspector.set_modulation_weight(row, col, weight);
        self.finish_sequencer_edit()
    }

    fn drag_parameter(
        &mut self,
        target: PointerTarget,
        origin: Vec2,
        current: Vec2,
    ) -> Result<(), String> {
        match target {
            PointerTarget::PatchMatrixCell { row, col } => {
                self.apply_matrix_pointer(row, col, current)?;
            }
            PointerTarget::ParameterRow { panel: _, row } => {
                self.state.selected_row = row.min(self.state.row_count().saturating_sub(1));
                let distance = (current.x - origin.x) / 48.0 + (origin.y - current.y) / 24.0;
                let steps = distance.round() as i32;
                if steps != 0 {
                    let action = if steps > 0 {
                        EditorAction::Increase
                    } else {
                        EditorAction::Decrease
                    };
                    for _ in 0..steps.unsigned_abs().min(64) {
                        self.state.handle_action(action);
                    }
                    self.finish_sequencer_edit()?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn seek_overview_timeline(&mut self, position: Vec2) {
        let Some(rect) = self.pointer.zone_rect(PointerTarget::OverviewTimeline) else {
            return;
        };
        if !self.state.graph_view.is_recording() {
            self.state
                .graph_view
                .set_mode(syringa_p::audio::viz::GraphViewMode::Recording {
                    cursor: self.state.graph_view.cursor,
                });
        }
        let ratio =
            ((position.x - rect.min.x) / (rect.max.x - rect.min.x).max(0.001)).clamp(0.0, 1.0);
        let duration = self.state.graph_view.recording_duration_seconds.max(0.05);
        let window = self.state.graph_view.cursor.window_seconds;
        self.state
            .graph_view
            .seek_recording(ratio * duration - window * 0.5);
        self.refresh_visualizations();
    }

    fn wheel_overview_timeline(&mut self, delta: Vec2, shift_down: bool) {
        if shift_down {
            let direction = if delta.y != 0.0 { delta.y } else { delta.x };
            self.state
                .graph_view
                .zoom_recording(if direction > 0.0 { 1.25 } else { 0.8 });
        } else {
            self.state.graph_view.pan_recording(delta.y * 0.1);
        }
        self.refresh_visualizations();
    }

    fn handle_pointer_input(&mut self, input: &InputSnapshot) -> Result<bool, String> {
        self.rebuild_pointer_zones();
        let events = self.pointer.process(input);
        self.state.hovered_parameter_row = match self.pointer.hovered() {
            Some(PointerTarget::ParameterRow { row, .. }) => Some(row),
            _ => None,
        };
        self.state.hovered_matrix_cell = match self.pointer.hovered() {
            Some(PointerTarget::PatchMatrixCell { row, col }) => Some((row, col)),
            _ => None,
        };
        let shift_down = input.key(Key::ShiftLeft).is_down();
        let mut consumed = false;
        for event in events {
            match event {
                PointerEvent::Focus(_) => {}
                PointerEvent::Click(PointerTarget::Tab(index)) => {
                    self.handle_action(EditorAction::SelectPanel(index))?;
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::OverviewRow(row)) => {
                    self.state.selected_row = row.min(self.state.row_count().saturating_sub(1));
                    match row {
                        13 => {
                            self.handle_action(EditorAction::ExportWavAndGraphs)?;
                        }
                        14 => self.run_app_command(AppCommandKind::JumpSection)?,
                        15 => {
                            self.handle_action(EditorAction::ToggleResourceBrowser)?;
                        }
                        _ => {}
                    }
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::ResourceRow(row)) => {
                    self.state.selected_row = row.min(self.state.row_count().saturating_sub(1));
                    let files = self.state.resource_browser_items.len();
                    match row.checked_sub(files) {
                        None => self.open_selected_resource(),
                        Some(RESOURCE_BROWSER_SAVE_ACTION_OFFSET) => {
                            let _ = self
                                .save_active_resource()
                                .map_err(|errors| errors.join(" | "))?;
                        }
                        Some(RESOURCE_BROWSER_REVERT_ACTION_OFFSET) => {
                            self.revert_active_resource()?;
                        }
                        Some(RESOURCE_BROWSER_CLOSE_ACTION_OFFSET) => {
                            self.handle_action(EditorAction::ToggleResourceBrowser)?;
                        }
                        _ => {}
                    }
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::SequencerCell { track, tick }) => {
                    self.click_sequencer_cell(track, tick)?;
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::SequencerNote { track, tick, .. })
                | PointerEvent::Click(PointerTarget::SequencerDuration { track, tick, .. }) => {
                    self.select_sequencer_note(track, tick);
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::ParameterRow { panel, row }) => {
                    self.click_parameter_row(panel, row)?;
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::PatchMatrixCell { row, col }) => {
                    self.apply_matrix_pointer(row, col, self.pointer.position())?;
                    consumed = true;
                }
                PointerEvent::Click(PointerTarget::OverviewTimeline) => {
                    self.seek_overview_timeline(self.pointer.position());
                    consumed = true;
                }
                PointerEvent::SecondaryClick(target) => {
                    self.remove_sequencer_target(target)?;
                    consumed = true;
                }
                PointerEvent::Wheel { target, delta } => {
                    if target == PointerTarget::OverviewTimeline {
                        self.wheel_overview_timeline(delta, shift_down);
                        consumed = true;
                        continue;
                    }
                    if let PointerTarget::PatchMatrixCell { row, col } = target {
                        self.state.inspector.adjust_modulation_weight(
                            row,
                            col,
                            delta.y.signum() * 0.2,
                        );
                        self.finish_sequencer_edit()?;
                        consumed = true;
                        continue;
                    }
                    if let PointerTarget::ParameterRow {
                        panel: EditorPanel::Capabilities,
                        ..
                    } = target
                    {
                        let action = if delta.y > 0.0 {
                            EditorAction::PrevRow
                        } else {
                            EditorAction::NextRow
                        };
                        self.state.handle_action(action);
                        consumed = true;
                        continue;
                    }
                    if let PointerTarget::ParameterRow { row, .. } = target {
                        self.state.selected_row = row.min(self.state.row_count().saturating_sub(1));
                        if delta.y != 0.0 {
                            let action = if delta.y > 0.0 {
                                EditorAction::Increase
                            } else {
                                EditorAction::Decrease
                            };
                            for _ in 0..(delta.y.abs().ceil() as usize).clamp(1, 64) {
                                self.state.handle_action(action);
                            }
                            self.finish_sequencer_edit()?;
                        }
                        consumed = true;
                        continue;
                    }
                    if matches!(
                        target,
                        PointerTarget::SequencerCell { .. }
                            | PointerTarget::SequencerNote { .. }
                            | PointerTarget::SequencerDuration { .. }
                    ) {
                        self.handle_sequencer_wheel(delta, shift_down);
                        consumed = true;
                        continue;
                    }
                    if delta.y == 0.0 {
                        continue;
                    }
                    let rows = match target {
                        PointerTarget::OverviewRow(_) | PointerTarget::ResourceRow(_) => {
                            self.state.row_count()
                        }
                        PointerTarget::Tab(_) => EditorPanel::ALL.len(),
                        _ => continue,
                    };
                    let steps = (delta.y.abs().ceil() as usize).clamp(1, rows.max(1));
                    let action = if delta.y > 0.0 {
                        EditorAction::PrevRow
                    } else {
                        EditorAction::NextRow
                    };
                    for _ in 0..steps {
                        self.state.handle_action(action);
                    }
                    consumed = true;
                }
                PointerEvent::DragCancel { .. } => {
                    self.sequencer_drag = None;
                    self.parameter_drag = None;
                    if let Some(graph) = self.overview_drag.take() {
                        self.state.graph_view = graph;
                        self.refresh_visualizations();
                    }
                    consumed = true;
                }
                PointerEvent::DragStart { target, .. } => match target {
                    PointerTarget::ParameterRow { .. } | PointerTarget::PatchMatrixCell { .. } => {
                        self.parameter_drag = Some(target);
                    }
                    PointerTarget::OverviewTimeline => {
                        self.overview_drag = Some(self.state.graph_view);
                    }
                    _ => self.begin_sequencer_drag(target, shift_down),
                },
                PointerEvent::DragMove { current, .. } => {
                    if self.overview_drag.is_some() {
                        self.seek_overview_timeline(current);
                    } else {
                        self.move_sequencer_drag(current);
                    }
                }
                PointerEvent::DragEnd {
                    target,
                    origin,
                    current,
                } => {
                    if self.parameter_drag.take() == Some(target) {
                        self.drag_parameter(target, origin, current)?;
                    } else if self.overview_drag.take().is_some() {
                        self.seek_overview_timeline(current);
                    } else {
                        self.end_sequencer_drag(origin, current)?;
                    }
                    consumed = true;
                }
            }
        }
        Ok(consumed)
    }

    pub fn draw_pointer_cursor(&self, scene: &mut Scene) {
        if !self.pointer.cursor_inside() {
            return;
        }
        let position = self.pointer.position();
        let camera = scene.camera;
        let world_width = camera.world_height * camera.viewport.x / camera.viewport.y.max(1.0);
        let point = VectorPoint::new(
            camera.center.x + (position.x / camera.viewport.x - 0.5) * world_width,
            camera.center.y + (0.5 - position.y / camera.viewport.y) * camera.world_height,
        );
        let mut cursor = VectorPath::new(point);
        cursor
            .line_to(VectorPoint::new(point.x + 0.07, point.y - 0.31))
            .line_to(VectorPoint::new(point.x + 0.17, point.y - 0.23))
            .line_to(VectorPoint::new(point.x + 0.29, point.y - 0.35))
            .line_to(VectorPoint::new(point.x + 0.35, point.y - 0.29))
            .line_to(VectorPoint::new(point.x + 0.23, point.y - 0.15))
            .line_to(VectorPoint::new(point.x + 0.34, point.y - 0.09))
            .close();
        scene.draw(
            cursor,
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.45, 0.92, 0.85, 1.0),
            }),
        );
        let mut seam = VectorPath::new(point);
        seam.line_to(VectorPoint::new(point.x + 0.08, point.y - 0.22))
            .line_to(VectorPoint::new(point.x + 0.22, point.y - 0.15));
        scene.draw(
            seam,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.035, 0.047, 0.075, 1.0),
                width: 0.018,
            }),
        );
    }

    pub fn handle_input(&mut self, input: &InputSnapshot) -> Result<bool, String> {
        let ctrl_down = input.key(Key::ControlLeft).is_down();
        if ctrl_down && input.key(Key::S) == ButtonState::JustPressed {
            let _ = self.save_active_resource();
            return Ok(false);
        }
        if ctrl_down && input.key(Key::R) == ButtonState::JustPressed {
            let _ = self.revert_active_resource();
            return Ok(false);
        }
        if !ctrl_down && input.key(Key::X) == ButtonState::JustPressed {
            return self.handle_action(EditorAction::ExportWavAndGraphs);
        }
        if self.handle_pointer_input(input)? {
            return Ok(false);
        }
        let graph_view_before = self.state.graph_view;
        let was_muted = self.state.muted;
        let before_patch = self.state.inspector.patch;
        let before_freq = self.state.frequency_hz;
        let before_vel = self.state.velocity;
        let command = self.state.handle_input(input);
        if self.state.muted != was_muted
            && let Some(native) = &mut self.native_live
        {
            native.send(native_live::NativeLiveCommand::SetOutputSettings {
                music: self.state.music_volume,
                sfx: self.state.sfx_volume,
                muted: self.state.muted,
            })?;
        }
        match command {
            EditorCommand::None => {
                let changed = self.state.inspector.patch != before_patch
                    || self.state.frequency_hz != before_freq
                    || self.state.velocity != before_vel;
                if self.state.panel == EditorPanel::Patches
                    && self.state.inspector.live_audition
                    && changed
                {
                    self.audition_inspector_patch();
                }
                if let Err(error) = self.sync_live_from_state() {
                    self.state.status = format!("Live sync failed: {error}");
                }
                if self.state.graph_view != graph_view_before {
                    self.refresh_visualizations();
                }
                self.refresh_resource_ui_cache();
                Ok(false)
            }
            EditorCommand::Audition => {
                self.play_test_note()?;
                Ok(false)
            }
            EditorCommand::RunAppCommand(kind) => {
                self.run_app_command(kind)?;
                self.refresh_resource_ui_cache();
                Ok(false)
            }
            EditorCommand::Exit => Ok(true),
        }
    }

    fn draw_capabilities_panel(
        &self,
        font: &VectorFont<'_>,
        scene: &mut Scene,
        rect: (f32, f32, f32, f32),
    ) {
        let (x0, y0, x1, y1) = rect;
        let lw = (x1 - x0) * 0.68;
        let px1 = x0 + lw;
        score_view::fill_rect(scene, x0, y0, px1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
        score_view::stroke_rect(
            scene,
            x0,
            y0,
            px1,
            y1,
            Color::rgba(0.22, 0.32, 0.44, 1.0),
            0.02,
        );

        let group = CapabilityGroup::ALL[self.state.capability_group % CapabilityGroup::ALL.len()];
        let indices = capabilities::capability_indices_for_group(self.state.capability_group);
        let selected = self.state.selected_row.min(indices.len().saturating_sub(1));
        let header = format!(
            "{} ({} items)  Row {}/{}",
            group.title(),
            indices.len(),
            selected + 1,
            indices.len()
        );
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.2, y1 - 0.44),
            0.23,
            lw - 0.35,
            Color::rgba(0.45, 0.92, 0.85, 1.0),
            &header,
        );
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.2, y1 - 0.8),
            0.18,
            lw - 0.35,
            Color::rgba(0.72, 0.8, 0.88, 1.0),
            &format!(
                "Bound {}/{} controls | Applied activations: {}",
                CAPABILITY_COUNT,
                ENGINE_CAPABILITY_REGISTRY.len(),
                self.state.capability_activation_count
            ),
        );

        let label_x = x0 + 0.2;
        let value_x = x0 + 8.3;
        let label_w = value_x - label_x - 0.25;
        let value_w = (px1 - 0.15) - value_x;
        let mut row_y = y1 - 1.24;
        for (offset, global_idx) in indices.iter().enumerate() {
            if offset >= 13 {
                break;
            }
            let selected_row = offset == selected;
            if selected_row || self.state.hovered_parameter_row == Some(offset) {
                score_view::fill_rect(
                    scene,
                    x0 + 0.1,
                    row_y - 0.12,
                    px1 - 0.1,
                    row_y + 0.34,
                    Color::rgba(0.16, 0.24, 0.34, 1.0),
                );
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(label_x, row_y + 0.07),
                0.2,
                label_w,
                if selected_row {
                    Color::rgba(0.45, 0.92, 0.85, 1.0)
                } else {
                    Color::rgba(0.86, 0.9, 0.95, 1.0)
                },
                ENGINE_CAPABILITY_REGISTRY[*global_idx].feature,
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(value_x, row_y + 0.07),
                0.19,
                value_w.max(0.5),
                Color::rgba(0.95, 0.82, 0.52, 1.0),
                &capabilities::capability_value_text(self.state_ref(), *global_idx),
            );
            row_y -= 0.51;
        }

        if let Some(&sel_idx) = indices.get(selected) {
            let cap = &ENGINE_CAPABILITY_REGISTRY[sel_idx];
            let binding = capability_binding(sel_idx).unwrap();
            let rx0 = px1 + 0.24;
            let rw = (x1 - rx0).max(1.0);
            score_view::fill_rect(scene, rx0, y0, x1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
            score_view::stroke_rect(
                scene,
                rx0,
                y0,
                x1,
                y1,
                Color::rgba(0.22, 0.32, 0.44, 1.0),
                0.02,
            );
            let lines = [
                format!("#{} of {}", sel_idx + 1, ENGINE_CAPABILITY_REGISTRY.len()),
                format!("API: {}", cap.engine_api),
                format!("UI control: {}", binding.control_label),
                format!("UI panel: {}", binding.panel.title()),
                format!("Bound UI steps: {}", binding.steps.len()),
                format!("Mode: {}", self.state.graph_view.mode_title()),
                format!("Status: {}", self.state.status),
            ];
            let mut ly = y1 - 0.5;
            for line in lines {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(rx0 + 0.22, ly),
                    0.2,
                    rw - 0.4,
                    Color::rgba(0.88, 0.93, 0.97, 1.0),
                    &line,
                );
                ly -= 0.52;
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(rx0 + 0.22, y0 + 0.35),
                0.18,
                rw - 0.4,
                Color::rgba(0.45, 0.92, 0.85, 1.0),
                "Left/Right applies bound control via handle_action",
            );
        }
    }

    fn state_ref(&self) -> &EditorState {
        &self.state
    }

    fn draw_resource_browser(
        &self,
        font: &VectorFont<'_>,
        scene: &mut Scene,
        rect: (f32, f32, f32, f32),
    ) {
        let (x0, y0, x1, y1) = rect;
        let left_w = (x1 - x0) * 0.44;
        let px1 = x0 + left_w;
        score_view::fill_rect(scene, x0, y0, px1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
        score_view::stroke_rect(
            scene,
            x0,
            y0,
            px1,
            y1,
            Color::rgba(0.22, 0.32, 0.44, 1.0),
            0.02,
        );

        let items = &self.state.resource_browser_items;
        let rows = self.state.row_count();
        let selected = self.state.selected_row.min(rows.saturating_sub(1));
        let start_row = score_view::param_scroll_start(selected, rows, 12);
        let end_row = (start_row + 12).min(rows);

        let title = if self.state.resource_browser_workspace_loaded {
            format!(
                "Resources ({} files)  Row {}/{} ({}-{})",
                items.len(),
                selected + 1,
                rows,
                start_row + 1,
                end_row
            )
        } else {
            "Resources  (no --project loaded)".to_owned()
        };
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.18, y1 - 0.44),
            0.23,
            left_w - 0.32,
            Color::rgba(0.45, 0.92, 0.85, 1.0),
            &title,
        );

        let label_x = x0 + 0.2;
        let value_x = x0 + 3.75;
        let mut row_y = y1 - 1.12;
        for row in start_row..end_row {
            let (label, value, _) = self.state.row_label_value(row);
            if row == selected || self.pointer.hovered() == Some(PointerTarget::ResourceRow(row)) {
                let color = if row == selected {
                    Color::rgba(0.16, 0.24, 0.34, 1.0)
                } else {
                    Color::rgba(0.10, 0.18, 0.25, 1.0)
                };
                score_view::fill_rect(
                    scene,
                    x0 + 0.08,
                    row_y - 0.14,
                    px1 - 0.08,
                    row_y + 0.36,
                    color,
                );
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(label_x, row_y + 0.06),
                0.2,
                value_x - label_x - 0.16,
                if row == selected {
                    Color::rgba(0.45, 0.92, 0.85, 1.0)
                } else {
                    Color::rgba(0.85, 0.88, 0.92, 1.0)
                },
                &label,
            );
            let value_color = match items.get(row) {
                Some(item) if !item.validation_errors.is_empty() => {
                    Color::rgba(0.98, 0.45, 0.42, 1.0)
                }
                Some(item) if item.dirty => Color::rgba(1.0, 0.76, 0.35, 1.0),
                _ => Color::rgba(0.95, 0.82, 0.52, 1.0),
            };
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(value_x, row_y + 0.06),
                0.2,
                (px1 - 0.16 - value_x).max(0.5),
                value_color,
                &value,
            );
            row_y -= 0.54;
        }

        let active_idx = self
            .resource_workspace
            .as_ref()
            .and_then(|ws| ws.active_document);
        let active_label = active_idx
            .and_then(|i| items.get(i))
            .map(|it| it.id.as_str())
            .unwrap_or("none");
        for (offset, line) in [
            (0.64, format!("Active in editor: {active_label}")),
            (0.3, "Arrows/D-Pad: select | Right: open/run".to_owned()),
        ] {
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x0 + 0.2, y0 + offset),
                0.18,
                left_w - 0.34,
                Color::rgba(0.78, 0.86, 0.94, 1.0),
                &line,
            );
        }

        let rx0 = px1 + 0.08;
        let rw = (x1 - rx0).max(1.0);
        score_view::fill_rect(scene, rx0, y0, x1, y1, Color::rgba(0.055, 0.075, 0.12, 1.0));
        score_view::stroke_rect(
            scene,
            rx0,
            y0,
            x1,
            y1,
            Color::rgba(0.22, 0.32, 0.44, 1.0),
            0.02,
        );

        let detail_item: Option<&ResourceBrowserItem> = match items.get(selected) {
            Some(item) => Some(item),
            None => active_idx.and_then(|i| items.get(i)),
        };
        let tx = rx0 + 0.2;
        let tw = rw - 0.4;
        if let Some(item) = detail_item {
            let is_selected_file = selected < items.len();
            let heading = if is_selected_file {
                "Selected resource file"
            } else {
                "Active resource file"
            };
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y1 - 0.46),
                0.24,
                tw,
                Color::rgba(0.45, 0.92, 0.85, 1.0),
                heading,
            );
            let rel_path = format!("{}/{}", item.kind.directory_name(), item.file_name);
            let in_editor = if active_idx.and_then(|i| items.get(i)) == Some(item) {
                "yes"
            } else {
                "no"
            };
            for (dy, line, color) in [
                (
                    1.08,
                    format!("File: {rel_path}"),
                    Color::rgba(0.88, 0.92, 0.96, 1.0),
                ),
                (
                    1.5,
                    format!("Resource id: {}", item.id),
                    Color::rgba(0.88, 0.92, 0.96, 1.0),
                ),
                (
                    1.92,
                    format!("Kind: {}   In editor: {in_editor}", item.kind.label()),
                    Color::rgba(0.88, 0.92, 0.96, 1.0),
                ),
            ] {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(tx, y1 - dy),
                    0.21,
                    tw,
                    color,
                    &line,
                );
            }

            if item.dirty {
                score_view::fill_rect(
                    scene,
                    tx - 0.06,
                    y1 - 2.58,
                    tx + 3.55,
                    y1 - 2.16,
                    Color::rgba(0.32, 0.21, 0.08, 1.0),
                );
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y1 - 2.44),
                0.21,
                tw,
                if item.dirty {
                    Color::rgba(1.0, 0.78, 0.32, 1.0)
                } else {
                    Color::rgba(0.42, 0.95, 0.58, 1.0)
                },
                if item.dirty {
                    "State: UNSAVED CHANGES (*)"
                } else {
                    "State: Saved"
                },
            );

            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y1 - 3.08),
                0.21,
                tw,
                if item.validation_errors.is_empty() {
                    Color::rgba(0.42, 0.95, 0.58, 1.0)
                } else {
                    Color::rgba(1.0, 0.38, 0.36, 1.0)
                },
                &if item.validation_errors.is_empty() {
                    "Validation: OK".to_owned()
                } else {
                    format!(
                        "Validation: ERR ({} issue(s))",
                        item.validation_errors.len()
                    )
                },
            );
            let mut ey = y1 - 3.54;
            for err in item.validation_errors.iter().take(6) {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(tx, ey),
                    0.2,
                    tw,
                    Color::rgba(1.0, 0.48, 0.45, 1.0),
                    err,
                );
                ey -= 0.4;
            }
        } else {
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y1 - 0.5),
                0.22,
                tw,
                Color::rgba(0.45, 0.92, 0.85, 1.0),
                "Resource browser",
            );
            for (i, line) in [
                "No resource files found.",
                "Pass --project <dir> with music/, sfx/, patches/ JSON files.",
                "O closes browser; Save/Revert rows act on active resource.",
            ]
            .iter()
            .enumerate()
            {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(tx, y1 - 1.2 - i as f32 * 0.5),
                    0.2,
                    tw,
                    Color::rgba(0.85, 0.88, 0.92, 1.0),
                    line,
                );
            }
        }

        if !self.state.last_resource_errors.is_empty() {
            score_view::draw_wrapped_text(
                font,
                scene,
                VectorPoint::new(tx, y0 + 1.95),
                0.2,
                tw,
                Color::rgba(1.0, 0.48, 0.45, 1.0),
                &format!(
                    "Last action error: {} ({} total)",
                    self.state.last_resource_errors[0],
                    self.state.last_resource_errors.len()
                ),
            );
        }

        if !self.state.resource_load_errors.is_empty() {
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y0 + 1.34),
                0.2,
                tw,
                Color::rgba(1.0, 0.76, 0.35, 1.0),
                &format!(
                    "Load warnings ({} file(s) skipped or invalid):",
                    self.state.resource_load_errors.len()
                ),
            );
            for (i, err) in self.state.resource_load_errors.iter().take(2).enumerate() {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(tx, y0 + 0.96 - i as f32 * 0.36),
                    0.18,
                    tw,
                    Color::rgba(0.96, 0.72, 0.42, 1.0),
                    err,
                );
            }
        } else {
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(tx, y0 + 0.56),
                0.19,
                tw,
                Color::rgba(0.72, 0.8, 0.88, 1.0),
                "Keys: Ctrl+S save, Ctrl+R revert, O close, Tab switch panel",
            );
        }
    }

    fn draw_overview_with_engine_graphs(
        &self,
        font: &VectorFont<'_>,
        scene: &mut Scene,
        rect: (f32, f32, f32, f32),
    ) {
        let (x0, y0, x1, y1) = rect;
        let left_w = (x1 - x0) * 0.31;
        let px1 = x0 + left_w;
        score_view::fill_rect(scene, x0, y0, px1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
        score_view::stroke_rect(
            scene,
            x0,
            y0,
            px1,
            y1,
            Color::rgba(0.22, 0.32, 0.44, 1.0),
            0.02,
        );

        let rows = self.state.row_count();
        let selected = self.state.selected_row.min(rows.saturating_sub(1));
        let start_row = score_view::param_scroll_start(selected, rows, 11);
        let end_row = (start_row + 11).min(rows);
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.18, y1 - 0.42),
            0.23,
            left_w - 0.32,
            Color::rgba(0.45, 0.92, 0.85, 1.0),
            &format!(
                "Overview  Row {}/{} ({}-{})",
                selected + 1,
                rows,
                start_row + 1,
                end_row
            ),
        );

        let label_x = x0 + 0.18;
        let value_x = x0 + 2.95;
        let mut row_y = y1 - 1.05;
        for row in start_row..end_row {
            let (label, value, _) = self.state.row_label_value(row);
            if row == selected || self.pointer.hovered() == Some(PointerTarget::OverviewRow(row)) {
                let color = if row == selected {
                    Color::rgba(0.16, 0.24, 0.34, 1.0)
                } else {
                    Color::rgba(0.10, 0.18, 0.25, 1.0)
                };
                score_view::fill_rect(
                    scene,
                    x0 + 0.08,
                    row_y - 0.12,
                    px1 - 0.08,
                    row_y + 0.34,
                    color,
                );
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(label_x, row_y + 0.07),
                0.2,
                value_x - label_x - 0.2,
                if row == selected {
                    Color::rgba(0.45, 0.92, 0.85, 1.0)
                } else {
                    Color::rgba(0.85, 0.88, 0.92, 1.0)
                },
                &label,
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(value_x, row_y + 0.07),
                0.2,
                (px1 - 0.14 - value_x).max(0.5),
                Color::rgba(0.95, 0.82, 0.52, 1.0),
                &value,
            );
            row_y -= 0.48;
        }

        let pos = self.live_position();
        let info_lines = [
            format!(
                "Transport: {}  Peak {:.3}",
                self.live.transport.title(),
                self.last_peak
            ),
            format!(
                "Bar {} Beat {} Tick {} (t={})",
                pos.bar, pos.beat, pos.tick, pos.total_ticks
            ),
            format!(
                "View: {}  Page: {}",
                self.state.graph_view.mode_title(),
                self.state.graph_view.page.title()
            ),
            "F4 Live/Rec  X export WAV+SVG/PNG".to_owned(),
            "P play/pause  H stop  C metronome  Space play".to_owned(),
        ];
        let mut info_y = row_y - 0.22;
        for line in info_lines {
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x0 + 0.18, info_y),
                0.18,
                left_w - 0.32,
                Color::rgba(0.78, 0.86, 0.94, 1.0),
                &line,
            );
            info_y -= 0.38;
        }

        let Some(spectrogram) = self.live_spectrogram.as_ref() else {
            return;
        };
        let gx0 = px1 + 0.24;
        let rects = visualization::grid_2x2((gx0, y0, x1, y1));
        let window = self.current_graph_window();
        let sr = self.live.sample_rate;

        let events = self.live_note_events();
        let seq_total_s = self.live_music_total_samples() as f32 / sr.max(1) as f32;
        let range_end = seq_total_s.max(2.0);
        let range_start = (range_end - 4.0).max(0.0);
        let spans = note_spans_from_events(events, range_end, sr);
        let timeline = syringa_p::audio::note_events_to_timeline(events, 16, sr);
        let seq_snapshot = self.live_sequencer_snapshot();

        let effects_snapshot = self.live_effects_snapshot();
        let music_levels = BusLevels::from_pcm(&self.live_music_bus_mono);
        let sfx_levels = BusLevels::from_pcm(&self.live_sfx_bus_mono);
        let sends = effects_snapshot.music_sends;
        let returns = EffectReturnLevels {
            delay: (music_levels.rms * sends.delay * effects_snapshot.delay.mix).min(1.0),
            reverb: (music_levels.rms * sends.reverb * effects_snapshot.reverb.mix).min(1.0),
            distortion: (music_levels.rms * sends.distortion * effects_snapshot.distortion.mix)
                .min(1.0),
        };
        let (metrics, queue_ratio) = self.output_load_snapshot();
        let dry_ref: &[f32] = if self.last_music_dry_mono.is_empty() {
            &self.live_music_bus_mono
        } else {
            &self.last_music_dry_mono
        };
        let wet_ref: &[f32] = if self.last_music_wet_mono.is_empty() {
            &self.live_music_bus_mono
        } else {
            &self.last_music_wet_mono
        };

        let inputs = visualization::EnginePanelInputs {
            sample_rate: sr,
            window,
            spectrogram,
            music_voices: self.live_music_voice_snapshot(),
            sfx_voices: self.live_sfx_voice_snapshot(),
            voice_history: &self.voice_history,
            timeline: &timeline,
            spans: &spans,
            sequencer: Some(&seq_snapshot),
            timeline_range_seconds: (range_start, range_end),
            effects_snapshot: &effects_snapshot,
            music_bus_levels: music_levels,
            sfx_bus_levels: sfx_levels,
            returns,
            dry: dry_ref,
            wet: wet_ref,
            music_muted: self.live.fx_settings.muted,
            sfx_muted: self.live.fx_settings.muted,
            output_metrics: &metrics,
            queue_fill_ratio: queue_ratio,
            render_ratio_history: &self.render_ratio_history,
            queue_history: &self.queue_history,
        };

        match self.state.graph_view.page {
            OverviewGraphPage::Signal => {
                visualization::draw_signal_overview_page(font, scene, &rects, &inputs)
            }
            OverviewGraphPage::TracksEffects => {
                visualization::draw_tracks_effects_page(font, scene, &rects, &inputs)
            }
        }
        let page_hint = match self.state.graph_view.page {
            OverviewGraphPage::Signal => "Waveform | FFT | Spectrogram | Voices",
            OverviewGraphPage::TracksEffects => "Note timeline | FX mixer | Output load | Envelope",
        };
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x0 + 0.1, -scene.camera.world_height * 0.5 + 0.42),
            0.2,
            (x1 - x0) - 0.2,
            Color::rgba(0.72, 0.8, 0.88, 1.0),
            &format!("{page_hint} | Rows 9-12 view | Rows 13-14 export/jump"),
        );
    }

    pub fn draw(&self, font: &VectorFont<'_>, scene: &mut Scene) {
        let height = scene.camera.world_height.max(1.0);
        let half_width =
            (height * scene.camera.viewport.x / scene.camera.viewport.y.max(1.0)) * 0.5;
        let left = -half_width + 0.35;
        let right = half_width - 0.35;
        scene.clear = Color::rgba(0.035, 0.047, 0.075, 1.0);

        draw_rect(
            scene,
            left,
            height * 0.5 - 1.1,
            right,
            height * 0.5 - 0.25,
            Color::rgba(0.08, 0.14, 0.22, 1.0),
        );
        draw_text(
            font,
            scene,
            VectorPoint::new(left + 0.25, height * 0.5 - 0.85),
            0.38,
            Color::rgba(0.93, 0.97, 1.0, 1.0),
            "syringa-p Music & SFX Editor",
        );

        let tabs = EditorPanel::ALL;
        let tab_width = (right - left) / tabs.len() as f32;
        for (index, panel) in tabs.into_iter().enumerate() {
            let x0 = left + index as f32 * tab_width;
            let active = panel == self.state.panel;
            let hovered = self.pointer.hovered() == Some(PointerTarget::Tab(index));
            draw_rect(
                scene,
                x0 + 0.03,
                height * 0.5 - 1.8,
                x0 + tab_width - 0.03,
                height * 0.5 - 1.2,
                if active {
                    Color::rgba(0.16, 0.44, 0.50, 1.0)
                } else if hovered {
                    Color::rgba(0.10, 0.20, 0.27, 1.0)
                } else {
                    Color::rgba(0.08, 0.11, 0.17, 1.0)
                },
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x0 + 0.22, height * 0.5 - 1.54),
                0.24,
                tab_width - 0.3,
                Color::rgba(0.92, 0.95, 0.98, 1.0),
                panel.title(),
            );
        }

        if self.resource_workspace.is_some() {
            let text = match self.state.active_resource_id.as_deref() {
                Some(id) => format!(
                    "Resource: {id} [{}]",
                    if self.state.active_resource_dirty {
                        "*unsaved"
                    } else {
                        "saved"
                    }
                ),
                None => format!(
                    "Resources: {} files (row 15 / O)",
                    self.state.resource_browser_items.len()
                ),
            };
            let color = if self.state.active_resource_dirty {
                Color::rgba(1.0, 0.78, 0.32, 1.0)
            } else {
                Color::rgba(0.45, 0.92, 0.85, 1.0)
            };
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(right - 6.1, height * 0.5 - 0.72),
                0.2,
                6.0,
                color,
                &text,
            );

            if self.state.panel != EditorPanel::Overview || !self.state.resource_browser {
                let status_color = if self.state.last_resource_errors.is_empty() {
                    Color::rgba(0.82, 0.88, 0.94, 1.0)
                } else {
                    Color::rgba(1.0, 0.52, 0.48, 1.0)
                };
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(left + 0.1, -height * 0.5 + 0.78),
                    0.2,
                    right - left - 0.2,
                    status_color,
                    &self.state.status,
                );
            }
        }

        if self.state.panel == EditorPanel::Sequencer {
            let params_w = (right - left) * 0.32;
            let box_top = height * 0.5 - 2.05;
            let box_bottom = -height * 0.5 + 1.05;
            score_view::draw_sequencer_params(
                font,
                scene,
                &self.state,
                (left, box_bottom, left + params_w, box_top),
            );
            score_view::draw_score_grid(
                font,
                scene,
                &self.state,
                (left + params_w + 0.25, box_bottom, right, box_top),
            );
            let footer = panel_key_hints(
                self.state.panel,
                self.state.sequencer_focus == SequencerFocus::Grid,
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
                0.2,
                right - left - 0.2,
                Color::rgba(0.72, 0.8, 0.88, 1.0),
                footer,
            );
            return;
        }

        if self.state.panel == EditorPanel::Patches {
            patch_lab::draw_patch_panel(
                font,
                scene,
                &self.state,
                (left, -height * 0.5 + 1.05, right, height * 0.5 - 2.05),
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
                0.2,
                right - left - 0.2,
                Color::rgba(0.72, 0.8, 0.88, 1.0),
                panel_key_hints(self.state.panel, false),
            );
            return;
        }

        if self.state.panel == EditorPanel::SfxVoices {
            sfx_lab::draw_sfx_panel(
                font,
                scene,
                &self.state,
                self.last_peak,
                (left, -height * 0.5 + 1.05, right, height * 0.5 - 2.05),
            );
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
                0.2,
                right - left - 0.2,
                Color::rgba(0.72, 0.8, 0.88, 1.0),
                panel_key_hints(self.state.panel, false),
            );
            return;
        }

        if self.state.panel == EditorPanel::EffectsMixer {
            let box_top = height * 0.5 - 2.05;
            let box_bottom = -height * 0.5 + 1.05;
            let left_w = (right - left) * 0.32;
            let px1 = left + left_w;
            score_view::fill_rect(
                scene,
                left,
                box_bottom,
                px1,
                box_top,
                Color::rgba(0.065, 0.09, 0.14, 1.0),
            );
            score_view::stroke_rect(
                scene,
                left,
                box_bottom,
                px1,
                box_top,
                Color::rgba(0.22, 0.32, 0.44, 1.0),
                0.02,
            );
            let rows = self.state.row_count();
            let selected = self.state.selected_row.min(rows.saturating_sub(1));
            let start_row =
                score_view::param_scroll_start(selected, rows, score_view::MAX_VISIBLE_PARAM_ROWS);
            let end_row = (start_row + score_view::MAX_VISIBLE_PARAM_ROWS).min(rows);
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(left + 0.2, box_top - 0.45),
                0.23,
                left_w - 0.35,
                Color::rgba(0.45, 0.92, 0.85, 1.0),
                &format!(
                    "FX & Mixer  Row {}/{} ({}-{})",
                    selected + 1,
                    rows,
                    start_row + 1,
                    end_row
                ),
            );
            let value_x = left + 3.2;
            let mut y = box_top - 1.2;
            for row in start_row..end_row {
                let (label, value, _) = self.state.row_label_value(row);
                if row == selected || self.state.hovered_parameter_row == Some(row) {
                    score_view::fill_rect(
                        scene,
                        left + 0.1,
                        y - 0.14,
                        px1 - 0.1,
                        y + 0.37,
                        Color::rgba(0.16, 0.24, 0.34, 1.0),
                    );
                }
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(left + 0.2, y + 0.08),
                    0.21,
                    value_x - left - 0.45,
                    if row == selected {
                        Color::rgba(0.45, 0.92, 0.85, 1.0)
                    } else {
                        Color::rgba(0.85, 0.88, 0.92, 1.0)
                    },
                    &label,
                );
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(value_x, y + 0.08),
                    0.21,
                    (px1 - 0.15 - value_x).max(0.5),
                    Color::rgba(0.95, 0.82, 0.52, 1.0),
                    &value,
                );
                y -= 0.56;
            }

            let rx0 = px1 + 0.25;
            let rw = (right - rx0).max(1.0);
            let music_snap = self.live_music_voice_snapshot();
            let sfx_snap = self.live_sfx_voice_snapshot();
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(rx0 + 0.05, box_top - 0.42),
                0.22,
                rw - 0.1,
                Color::rgba(0.45, 0.92, 0.85, 1.0),
                &format!(
                    "Voices: {} / {}  |  SFX: {}  |  Steals: {}",
                    music_snap.active_voices,
                    music_snap.polyphony_limit,
                    sfx_snap.active_voices,
                    music_snap.voice_stealing_count + sfx_snap.voice_stealing_count
                ),
            );
            let voice_top = box_top - 0.75;
            let voice_bottom = box_bottom + 1.85;
            let _ = draw_voice_polyphony_panel(
                font,
                scene,
                UiRect::new(
                    VectorPoint::new(rx0, voice_bottom),
                    VectorPoint::new(right, voice_top),
                ),
                Some(&music_snap),
                Some(&sfx_snap),
                &self.voice_history,
                &VoicePanelOptions::default(),
            );
            let bus = match self.state.fx_settings.fx_bus {
                syringa_p::audio::AudioBus::Music => "Music",
                syringa_p::audio::AudioBus::Sfx => "SFX",
            };
            let b = self.state.fx_settings.active_bus_params();
            let info_lines = [
                format!(
                    "Bus {bus}: Delay {:.2}s fb {:.2} mix {:.2} (send {:.2})",
                    b.delay.time_seconds, b.delay.feedback, b.delay.mix, b.sends.delay
                ),
                format!(
                    "Reverb mix {:.2}  Dist drive {:.1} mix {:.2} (send {:.2})",
                    b.reverb.mix, b.distortion.drive, b.distortion.mix, b.sends.distortion
                ),
                format!(
                    "Music vol {:.2}  SFX vol {:.2}  Master mute {}  Transport {}",
                    self.state.music_volume,
                    self.state.sfx_volume,
                    if self.state.muted { "ON" } else { "OFF" },
                    self.live.transport.title()
                ),
            ];
            let mut iy = voice_bottom - 0.3;
            for line in info_lines {
                score_view::draw_fitted_text(
                    font,
                    scene,
                    VectorPoint::new(rx0 + 0.05, iy),
                    0.2,
                    rw - 0.1,
                    Color::rgba(0.86, 0.9, 0.95, 1.0),
                    &line,
                );
                iy -= 0.42;
            }
            score_view::draw_fitted_text(
                font,
                scene,
                VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
                0.2,
                right - left - 0.2,
                Color::rgba(0.72, 0.8, 0.88, 1.0),
                panel_key_hints(self.state.panel, false),
            );
            return;
        }

        if self.state.panel == EditorPanel::Overview {
            if self.state.resource_browser {
                self.draw_resource_browser(
                    font,
                    scene,
                    (left, -height * 0.5 + 1.05, right, height * 0.5 - 2.05),
                );
                let footer = if self.state.last_resource_errors.is_empty() {
                    "Arrows/D-Pad select | Right/D/RightTrigger open or run | Ctrl+S save | Ctrl+R revert | O close"
                        .to_owned()
                } else {
                    format!("Error: {}", self.state.last_resource_errors.join(" | "))
                };
                score_view::draw_wrapped_text(
                    font,
                    scene,
                    VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
                    0.2,
                    right - left - 0.2,
                    if self.state.last_resource_errors.is_empty() {
                        Color::rgba(0.72, 0.8, 0.88, 1.0)
                    } else {
                        Color::rgba(1.0, 0.5, 0.46, 1.0)
                    },
                    &footer,
                );
            } else {
                self.draw_overview_with_engine_graphs(
                    font,
                    scene,
                    (left, -height * 0.5 + 1.05, right, height * 0.5 - 2.05),
                );
            }
            return;
        }

        let box_top = height * 0.5 - 2.05;
        let box_bottom = -height * 0.5 + 1.05;
        self.draw_capabilities_panel(font, scene, (left, box_bottom, right, box_top));
        score_view::draw_fitted_text(
            font,
            scene,
            VectorPoint::new(left + 0.1, -height * 0.5 + 0.42),
            0.2,
            right - left - 0.2,
            Color::rgba(0.72, 0.8, 0.88, 1.0),
            panel_key_hints(self.state.panel, self.state.is_grid_focus()),
        );
    }
}

fn draw_rect(scene: &mut Scene, x0: f32, y0: f32, x1: f32, y1: f32, color: Color) {
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(x0, y0), VectorPoint::new(x1, y1)),
        Transform2::IDENTITY,
        Paint::Fill(Fill { color }),
    );
    scene.draw(
        VectorPath::rectangle(VectorPoint::new(x0, y0), VectorPoint::new(x1, y1)),
        Transform2::IDENTITY,
        Paint::Stroke(Stroke {
            color: Color::rgba(0.22, 0.32, 0.44, 1.0),
            width: 0.02,
        }),
    );
}

fn draw_text(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    origin: VectorPoint,
    size: f32,
    color: Color,
    text: &str,
) {
    TextRun {
        origin,
        color,
        style: TextStyle {
            font_size: size,
            line_height: size * 1.3,
            max_width: None,
            align: TextAlign::Left,
        },
    }
    .draw(font, scene, text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use syringa_p::input::{GamepadId, Input};

    #[test]
    fn capability_registry_covers_all_required_groups() {
        assert!(ENGINE_CAPABILITY_REGISTRY.len() >= 40);
        for group in CapabilityGroup::ALL {
            assert!(
                ENGINE_CAPABILITY_REGISTRY
                    .iter()
                    .any(|cap| cap.group == group),
                "missing capability group {group:?}"
            );
        }
        for required in [
            "ratio",
            "envelope",
            "feedback",
            "LFO",
            "velocity",
            "Delay",
            "Reverb",
            "Distortion",
            "bypass",
            "Music bus volume",
            "SFX bus volume",
            "polyphony limit",
            "stealing",
            "Notes",
            "velocity",
            "sections",
            "SFX",
        ] {
            assert!(
                ENGINE_CAPABILITY_REGISTRY.iter().any(|cap| cap
                    .feature
                    .to_lowercase()
                    .contains(&required.to_lowercase())),
                "missing capability feature matching {required}"
            );
        }
    }

    #[test]
    fn empty_project_plays_test_note_through_engine_synth() {
        let mut app = EditorApp::new(false).unwrap();
        assert!(!app.native_audio_active);
        assert!(app.last_peak > 0.001);
        let before = app.state.audition_count;
        assert!(!app.handle_action(EditorAction::Audition).unwrap());
        assert_eq!(app.state.audition_count, before + 1);
    }

    #[test]
    fn native_audition_is_silent_at_startup_bounded_and_expires() {
        let mut app = EditorApp::new(true).unwrap();
        if !app.native_audio_active {
            return;
        }
        assert!(app.last_note.is_none());
        assert!(app.active_sfx_notes.is_empty());
        app.play_test_note().unwrap();
        app.play_test_note().unwrap();
        assert_eq!(app.active_sfx_notes.len(), 1);
        app.update_sfx_note_timers(0.5);
        assert_eq!(app.active_sfx_notes.len(), 1);
        app.update_sfx_note_timers(0.5);
        assert!(app.active_sfx_notes.is_empty());
    }

    #[test]
    fn native_transport_clock_matches_wall_time_without_underrun() {
        let mut app = EditorApp::new(true).unwrap();
        if !app.native_audio_active {
            return;
        }
        app.transport_play_pause();
        let started = Instant::now();
        while started.elapsed() < std::time::Duration::from_millis(1_200) {
            app.tick_live();
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        let elapsed = started.elapsed().as_secs_f64();
        let output = app.native_live_snapshot().unwrap();
        let stats = output.callback_stats;
        assert_eq!(stats.pcm_underrun_samples, 0);
        assert_eq!(output.output_metrics.stream_errors, 0);
        let channels = f64::from(output.output_info.channels.max(1));
        let unplayed_seconds =
            output.queued_samples as f64 / channels / f64::from(app.live.sample_rate);
        let played_seconds = app.live_audio_clock_seconds() - unplayed_seconds;
        assert!(
            (played_seconds - elapsed).abs() < 0.15,
            "played={played_seconds:.3}s wall={elapsed:.3}s pending={unplayed_seconds:.3}s"
        );
        app.transport_stop();
    }

    #[test]
    fn keyboard_and_gamepad_drive_panels_navigation_and_audition() {
        let mut app = EditorApp::new(false).unwrap();
        let mut input = Input::new();
        let gamepad_id = syringa_p::input::GamepadId(7);

        input.set_key(Key::Tab, true);
        let tab = input.snapshot();
        assert_eq!(tab.key(Key::Tab), ButtonState::JustPressed);
        assert!(!app.handle_input(&tab).unwrap());
        assert_eq!(app.state.panel, EditorPanel::Patches);
        input.set_key(Key::Tab, false);
        input.snapshot();

        input.set_key(Key::Digit4, true);
        let digit = input.snapshot();
        app.handle_input(&digit).unwrap();
        assert_eq!(app.state.panel, EditorPanel::EffectsMixer);
        input.set_key(Key::Digit4, false);
        input.snapshot();

        let before = app.state.audition_count;
        input.set_gamepad_button(gamepad_id, GamepadButton::South, true);
        let south = input.snapshot();
        assert!(!app.handle_input(&south).unwrap());
        assert_eq!(app.state.audition_count, before + 1);
        input.set_gamepad_button(gamepad_id, GamepadButton::South, false);
        input.snapshot();

        input.set_gamepad_button(gamepad_id, GamepadButton::DPadLeft, true);
        let left = input.snapshot();
        app.handle_input(&left).unwrap();
        assert_eq!(app.state.panel, EditorPanel::Sequencer);
        input.set_gamepad_button(gamepad_id, GamepadButton::DPadLeft, false);
        input.snapshot();

        input.set_key(Key::Escape, true);
        let escape = input.snapshot();
        assert!(app.handle_input(&escape).unwrap());
    }

    #[test]
    fn editor_package_has_no_game_logic_dependency() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let game = ["noma", "tod"].concat();
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
        assert!(!manifest.to_lowercase().contains(&game));
        for file in ["src/lib.rs", "src/main.rs"] {
            let source = std::fs::read_to_string(root.join(file))
                .unwrap()
                .to_lowercase();
            assert!(!source.contains(&game), "{file} references game package");
        }
    }

    #[test]
    fn vector_ui_scene_tessellates_for_every_panel() {
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        for panel in EditorPanel::ALL {
            app.state.handle_action(EditorAction::SelectPanel(
                EditorPanel::ALL.iter().position(|p| *p == panel).unwrap(),
            ));
            let mut scene = Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                syringa_p::graphics::vector::Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1280.0, 720.0),
                    world_height: 12.0,
                },
            );
            app.draw(&font, &mut scene);
            let mesh = scene.tessellate().unwrap();
            assert!(!mesh.indices.is_empty());
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite()))
            );
        }
    }

    fn tap_key(app: &mut EditorApp, input: &mut Input, key: Key) {
        input.set_key(key, true);
        let down = input.snapshot();
        assert_eq!(down.key(key), ButtonState::JustPressed);
        app.handle_input(&down).unwrap();
        input.set_key(key, false);
        input.snapshot();
    }

    fn tap_pad(app: &mut EditorApp, input: &mut Input, id: GamepadId, button: GamepadButton) {
        input.set_gamepad_button(id, button, true);
        let down = input.snapshot();
        assert_eq!(down.gamepad_button(id, button), ButtonState::JustPressed);
        app.handle_input(&down).unwrap();
        input.set_gamepad_button(id, button, false);
        input.snapshot();
    }

    #[test]
    fn sequencer_param_rows_sync_project_and_clamps() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(2)).unwrap();
        assert_eq!(app.state.panel, EditorPanel::Sequencer);
        assert_eq!(app.state.row_count(), SEQUENCER_PARAM_ROWS);

        assert_eq!(app.state.row_label_value(0).0, "Tempo BPM");
        assert_eq!(app.state.row_label_value(1).0, "Music tracks");

        app.state.selected_row = 0;
        let before_tempo = app.state.tempo_bpm;
        app.handle_action(EditorAction::Increase).unwrap();
        assert_eq!(app.state.tempo_bpm, before_tempo + 5.0);
        assert_eq!(app.state.project.tempo_bpm, app.state.tempo_bpm);

        app.state.project.tempo_bpm = 239.0;
        app.handle_action(EditorAction::Increase).unwrap();
        assert_eq!(app.state.tempo_bpm, 240.0);
        app.state.project.tempo_bpm = 61.0;
        app.handle_action(EditorAction::Decrease).unwrap();
        assert_eq!(app.state.tempo_bpm, 60.0);
        assert!(!app.state.project.is_energetic_tempo());

        app.state.selected_row = 1;
        app.state.project.active_track_count = 8;
        app.state.track_count = 8;
        app.handle_action(EditorAction::Increase).unwrap();
        assert_eq!(app.state.track_count, 8);
        app.handle_action(EditorAction::Decrease).unwrap();
        assert_eq!(app.state.track_count, 7);
        assert_eq!(app.state.project.active_track_count, 7);
        for _ in 0..10 {
            app.handle_action(EditorAction::Decrease).unwrap();
        }
        assert_eq!(app.state.track_count, 4);
        assert_eq!(app.state.project.active_track_count, 4);

        for row in 0..SEQUENCER_PARAM_ROWS {
            app.state.selected_row = row;
            app.handle_action(EditorAction::Increase).unwrap();
            app.handle_action(EditorAction::Decrease).unwrap();
            let (label, value, _) = app.state.row_label_value(row);
            assert!(!label.is_empty(), "row {row} label empty");
            assert!(!value.is_empty(), "row {row} value empty");
            assert_eq!(app.state.tempo_bpm, app.state.project.tempo_bpm);
            assert_eq!(app.state.track_count, app.state.project.active_track_count);
        }
        assert!(app.state.project.build_song_form(true).is_ok());
    }

    #[test]
    fn sequencer_grid_keyboard_and_gamepad_input() {
        use syringa_p::input::{GamepadButton as B, Key as K};

        let mut app = EditorApp::new(false).unwrap();
        let mut input = Input::new();
        let pad = GamepadId(7);

        tap_key(&mut app, &mut input, K::Digit3);
        assert_eq!(app.state.panel, EditorPanel::Sequencer);
        assert_eq!(app.state.sequencer_focus, SequencerFocus::Params);

        tap_key(&mut app, &mut input, K::G);
        assert_eq!(app.state.sequencer_focus, SequencerFocus::Grid);

        tap_key(&mut app, &mut input, K::ArrowRight);
        assert_eq!(app.state.cursor_tick, 24);
        tap_key(&mut app, &mut input, K::ArrowDown);
        assert_eq!(app.state.cursor_track, 1);
        tap_key(&mut app, &mut input, K::D);
        tap_key(&mut app, &mut input, K::S);
        assert_eq!(app.state.cursor_tick, 48);
        assert_eq!(app.state.cursor_track, 2);
        tap_key(&mut app, &mut input, K::A);
        tap_key(&mut app, &mut input, K::W);
        assert_eq!(app.state.cursor_tick, 24);
        assert_eq!(app.state.cursor_track, 1);

        let track = 3;
        while app.state.cursor_track != track {
            tap_key(&mut app, &mut input, K::ArrowDown);
        }
        let existing = app.state.project.track_notes(track).len();
        for i in (0..existing).rev() {
            assert!(app.state.project.remove_note(track, i));
        }
        app.state.cursor_tick = 96;
        app.state.handle_action(EditorAction::CursorLeft);
        app.state.handle_action(EditorAction::CursorRight);
        assert_eq!(app.state.cursor_tick, 96);
        assert_eq!(app.state.selected_note, None);

        tap_key(&mut app, &mut input, K::R);
        assert_eq!(app.state.project.track_notes(track).len(), 1);
        assert_eq!(app.state.selected_note, Some(0));
        let freq0 = app.state.project.track_notes(track)[0].frequency;
        tap_key(&mut app, &mut input, K::Q);
        let freq_up = app.state.project.track_notes(track)[0].frequency;
        assert!(
            freq_up > freq0 * 1.03,
            "Q raised pitch {freq0} -> {freq_up}"
        );
        tap_key(&mut app, &mut input, K::E);
        let freq_back = app.state.project.track_notes(track)[0].frequency;
        assert!((freq_back - freq0).abs() < 0.1);

        let dur0 = app.state.project.track_notes(track)[0].duration_ticks;
        tap_key(&mut app, &mut input, K::F);
        assert_ne!(app.state.project.track_notes(track)[0].duration_ticks, dur0);

        let vel0 = app.state.project.track_notes(track)[0].velocity;
        tap_key(&mut app, &mut input, K::U);
        assert!(app.state.project.track_notes(track)[0].velocity > vel0);

        // Undo with ControlLeft+Z held in one snapshot, then redo with ControlLeft+Y.
        input.set_key(K::ControlLeft, true);
        input.set_key(K::Z, true);
        let undo_snap = input.snapshot();
        app.handle_input(&undo_snap).unwrap();
        assert_eq!(app.state.project.track_notes(track)[0].velocity, vel0);
        input.set_key(K::ControlLeft, false);
        input.set_key(K::Z, false);
        input.snapshot();

        input.set_key(K::ControlLeft, true);
        input.set_key(K::Y, true);
        let redo_snap = input.snapshot();
        app.handle_input(&redo_snap).unwrap();
        assert!(app.state.project.track_notes(track)[0].velocity > vel0);
        input.set_key(K::ControlLeft, false);
        input.set_key(K::Y, false);
        input.snapshot();

        tap_key(&mut app, &mut input, K::Backspace);
        assert!(app.state.project.track_notes(track).is_empty());

        // Gamepad cursor and toggle in Grid.
        let cursor_before = app.state.cursor_tick;
        tap_pad(&mut app, &mut input, pad, B::DPadRight);
        assert_eq!(app.state.panel, EditorPanel::Sequencer);
        assert_ne!(app.state.cursor_tick, cursor_before);

        let tick_now = app.state.cursor_tick;
        tap_pad(&mut app, &mut input, pad, B::West);
        assert_eq!(app.state.project.track_notes(track).len(), 1);
        assert!(app.state.project.find_note_at(track, tick_now).is_some());

        let track_before = app.state.cursor_track;
        tap_pad(&mut app, &mut input, pad, B::DPadDown);
        assert_ne!(app.state.cursor_track, track_before);
        tap_pad(&mut app, &mut input, pad, B::DPadUp);
        assert_eq!(app.state.cursor_track, track_before);
        tap_pad(&mut app, &mut input, pad, B::DPadLeft);
        assert_eq!(app.state.panel, EditorPanel::Sequencer);

        let muted_before = app.state.muted;
        tap_pad(&mut app, &mut input, pad, B::North);
        assert_eq!(
            app.state.muted, muted_before,
            "North in Grid edits duration, not mute"
        );

        // Ctrl+Z works outside Grid too; North outside Grid toggles global mute.
        tap_key(&mut app, &mut input, K::G);
        assert_eq!(app.state.sequencer_focus, SequencerFocus::Params);
        let before_undo = serde_json::to_string(&app.state.project).unwrap();
        assert!(!app.handle_action(EditorAction::Undo).unwrap());
        let after_undo = serde_json::to_string(&app.state.project).unwrap();
        assert_ne!(before_undo, after_undo);
        assert!(!app.handle_action(EditorAction::Redo).unwrap());
        assert_eq!(
            serde_json::to_string(&app.state.project).unwrap(),
            before_undo
        );
        tap_pad(&mut app, &mut input, pad, B::North);
        assert_ne!(app.state.muted, muted_before);
    }

    #[test]
    fn all_panels_and_sequencer_states_tessellate_finite() {
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        let camera = syringa_p::graphics::vector::Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        };

        for panel in EditorPanel::ALL {
            app.handle_action(EditorAction::SelectPanel(
                EditorPanel::ALL.iter().position(|p| *p == panel).unwrap(),
            ))
            .unwrap();
            let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
            app.draw(&font, &mut scene);
            let mesh = scene.tessellate().unwrap();
            assert!(!mesh.indices.is_empty());
            assert!(mesh.vertices.iter().all(|v| {
                v.position.iter().all(|c| c.is_finite()) && v.color.iter().all(|c| c.is_finite())
            }));
        }

        app.handle_action(EditorAction::SelectPanel(2)).unwrap();
        let positions = [
            (0_usize, 0_u32, 0_usize, 0_u32),
            (7, 744, SEQUENCER_PARAM_ROWS - 1, 96),
            (4, 360, 11, 240),
        ];
        for focus in [SequencerFocus::Params, SequencerFocus::Grid] {
            app.state.sequencer_focus = focus;
            for (track, tick, row, playhead) in positions {
                app.state.cursor_track = track;
                app.state.cursor_tick = tick;
                app.state.selected_row = row;
                app.state.playhead_tick = playhead;
                app.state.handle_action(EditorAction::CursorRight);
                let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
                app.draw(&font, &mut scene);
                let mesh = scene.tessellate().unwrap();
                assert!(!mesh.indices.is_empty());
                assert!(mesh.vertices.iter().all(|v| {
                    v.position.iter().all(|c| c.is_finite())
                        && v.color.iter().all(|c| c.is_finite())
                }));
            }
        }

        // Large loop window scrolling with cursor near the end.
        app.state.project.patterns[0].loop_ticks = 3_072;
        app.state.cursor_track = 7;
        app.state.cursor_tick = 3_048;
        app.state.sequencer_focus = SequencerFocus::Grid;
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        app.draw(&font, &mut scene);
        assert!(scene.tessellate().is_ok());
    }
}

#[cfg(test)]
mod live_ui_tests {
    use super::*;
    use syringa_p::input::{GamepadButton, GamepadId, Input, Key};

    fn tap_key(app: &mut EditorApp, input: &mut Input, key: Key) {
        input.set_key(key, true);
        let snap = input.snapshot();
        app.handle_input(&snap).unwrap();
        input.set_key(key, false);
        input.snapshot();
    }

    #[test]
    fn editor_app_transport_actions_keys_gamepad_and_playhead() {
        let mut app = EditorApp::new(false).unwrap();
        assert_eq!(app.live.transport, TransportStatus::Stopped);

        assert!(!app.handle_action(EditorAction::TransportPlayPause).unwrap());
        assert_eq!(app.live.transport, TransportStatus::Playing);
        app.advance_live(0.1);
        assert!(app.live.position_ticks() > 0);
        assert_eq!(app.state.playhead_tick, app.live.position_ticks());
        assert!(app.live_pcm_stereo.iter().any(|s| *s != 0.0));

        assert!(!app.handle_action(EditorAction::TransportPlayPause).unwrap());
        assert_eq!(app.live.transport, TransportStatus::Paused);
        assert!(!app.handle_action(EditorAction::TransportStop).unwrap());
        assert_eq!(app.live.transport, TransportStatus::Stopped);
        assert_eq!(app.live.position_ticks(), 0);

        // Global keys work across several panels and in Sequencer Grid.
        let mut input = Input::new();
        for panel_idx in [0_usize, 2, 3, 5] {
            app.handle_action(EditorAction::SelectPanel(panel_idx))
                .unwrap();
            if panel_idx == 2 {
                app.handle_action(EditorAction::ToggleGridFocus).unwrap();
                assert!(app.state.is_grid_focus());
            }
            tap_key(&mut app, &mut input, Key::P);
            assert_eq!(app.live.transport, TransportStatus::Playing);
            tap_key(&mut app, &mut input, Key::C);
            assert!(app.live.metronome_enabled);
            app.live.metronome_enabled = false;
            app.state.metronome_enabled = false;
            tap_key(&mut app, &mut input, Key::H);
            assert_eq!(app.live.transport, TransportStatus::Stopped);
        }

        // Gamepad Select -> play/pause, LeftShoulder -> stop.
        let pad = GamepadId(11);
        input.set_gamepad_button(pad, GamepadButton::Select, true);
        let s1 = input.snapshot();
        app.handle_input(&s1).unwrap();
        assert_eq!(app.live.transport, TransportStatus::Playing);
        input.set_gamepad_button(pad, GamepadButton::Select, false);
        input.snapshot();
        input.set_gamepad_button(pad, GamepadButton::LeftShoulder, true);
        let s2 = input.snapshot();
        app.handle_input(&s2).unwrap();
        assert_eq!(app.live.transport, TransportStatus::Stopped);
        input.set_gamepad_button(pad, GamepadButton::LeftShoulder, false);
        input.snapshot();

        // Existing Audition on EffectsMixer still increments audition_count by 1.
        app.handle_action(EditorAction::SelectPanel(3)).unwrap();
        let c0 = app.state.audition_count;
        assert!(!app.handle_action(EditorAction::Audition).unwrap());
        assert_eq!(app.state.audition_count, c0 + 1);
    }

    #[test]
    fn effects_mixer_rows_drive_live_core_and_voice_history() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(3)).unwrap();
        let rows = app.state.fx_settings.param_rows();

        // Delay feedback clamps at 0.85 via rows and live AudioEffects reflects it.
        app.state.selected_row = rows
            .iter()
            .position(|p| *p == FxMixerParam::DelayFeedback)
            .unwrap();
        for _ in 0..40 {
            app.handle_action(EditorAction::Increase).unwrap();
        }
        assert!(app.state.fx_settings.music_fx.delay.feedback <= 0.85);
        assert!(
            app.live
                .effects()
                .delay_parameters(syringa_p::audio::AudioBus::Music)
                .feedback
                <= 0.85
        );

        // Volume row changes state and live fx settings.
        app.state.selected_row = rows
            .iter()
            .position(|p| *p == FxMixerParam::MusicVolume)
            .unwrap();
        app.handle_action(EditorAction::Decrease).unwrap();
        assert_eq!(app.state.music_volume, app.state.fx_settings.music_volume);
        assert_eq!(app.live.fx_settings.music_volume, app.state.music_volume);

        // Track mute via row toggles project track with undo and rebuilds live sequencer.
        app.state.selected_row = rows
            .iter()
            .position(|p| *p == FxMixerParam::MixerTrack)
            .unwrap();
        app.state.fx_settings.mixer_track_index = 3;
        app.handle_action(EditorAction::Increase).unwrap(); // MixerTrack increments to 4
        app.state.fx_settings.mixer_track_index = 3;
        app.state.selected_row = rows
            .iter()
            .position(|p| *p == FxMixerParam::TrackMute)
            .unwrap();
        app.handle_action(EditorAction::Increase).unwrap();
        assert!(app.state.project.tracks[3].muted);
        assert!(app.live.source_project().tracks[3].muted);

        // Polyphony limit row updates live music polyphony limit.
        app.state.selected_row = rows
            .iter()
            .position(|p| *p == FxMixerParam::PolyphonyLimit)
            .unwrap();
        app.state.fx_settings.polyphony_limit = 5;
        app.state.polyphony = 5;
        app.handle_action(EditorAction::Decrease).unwrap(); // 5 -> 4
        assert_eq!(app.state.polyphony, 4);
        assert_eq!(app.live.music_voice_snapshot().polyphony_limit, 4);

        // Transport play via action and advance_live fills voice history.
        app.handle_action(EditorAction::TransportPlayPause).unwrap();
        app.advance_live(0.5);
        assert!(!app.voice_history.is_empty(), "voice history populated");
        assert!(app.live_music_bus_mono.len() <= 2 * app.live.sample_rate as usize);

        // Overview transport row and loop fragment row through EditorState.
        app.handle_action(EditorAction::SelectPanel(0)).unwrap();
        app.state.selected_row = 3;
        app.handle_action(EditorAction::Increase).unwrap(); // Stopped/Playing -> next state
        assert_eq!(app.state.transport, app.live.transport);
        app.handle_action(EditorAction::ToggleLoopFragment).unwrap();
        assert!(app.live.loop_fragment().is_some());
        app.handle_action(EditorAction::ToggleLoopFragment).unwrap();
        assert!(app.live.loop_fragment().is_none());
    }

    #[test]
    fn overview_and_effects_mixer_draw_with_voice_panel_finite() {
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::TransportPlayPause).unwrap();
        app.advance_live(0.25);

        for panel in [EditorPanel::Overview, EditorPanel::EffectsMixer] {
            app.handle_action(EditorAction::SelectPanel(
                EditorPanel::ALL.iter().position(|p| *p == panel).unwrap(),
            ))
            .unwrap();
            let n = app.state.row_count();
            for row in [0_usize, n / 2, n - 1] {
                app.state.selected_row = row;
                if panel == EditorPanel::EffectsMixer {
                    app.handle_action(EditorAction::SelectPanel(3)).unwrap();
                    app.state.selected_row = row;
                }
                let mut scene = Scene::new(
                    Color::rgba(0.0, 0.0, 0.0, 1.0),
                    syringa_p::graphics::vector::Camera2 {
                        center: VectorPoint::default(),
                        viewport: VectorPoint::new(1280.0, 720.0),
                        world_height: 12.0,
                    },
                );
                app.draw(&font, &mut scene);
                let mesh = scene.tessellate().unwrap();
                assert!(!mesh.indices.is_empty());
                assert!(
                    mesh.vertices
                        .iter()
                        .all(|v| v.position.iter().all(|c| c.is_finite())
                            && v.color.iter().all(|c| c.is_finite()))
                );
            }
        }
    }
}

#[cfg(test)]
mod graph_ui_tests {
    use super::*;
    use syringa_p::audio::viz::GraphViewMode;
    use syringa_p::audio::{FmPatch, RecordedAudio};
    use syringa_p::input::{Input, Key};

    #[test]
    fn live_and_recording_share_engine_draw_path_and_seek_zoom_bounds() {
        let mut app = EditorApp::new(false).unwrap();
        app.transport_play_pause();
        app.advance_live(0.2);
        // Simulate chunks totaling ~1.5 s of recording history (advance_live caps at 0.2 s per call).
        for _ in 0..7 {
            app.advance_live(0.2);
        }
        let rec_dur = app.graph_buffer.total_duration_seconds();
        assert!(rec_dur >= 1.4, "rec_dur={rec_dur}");
        assert_eq!(app.state.graph_view.recording_duration_seconds, rec_dur);

        // Live window ignores cursor position and follows tail.
        app.state.graph_view.cursor.start_seconds = 0.0;
        let live_w1_start = {
            let live_w1 = app.current_graph_window();
            assert!(!live_w1.left.is_empty());
            assert!(live_w1.duration_seconds > 0.0);
            live_w1.start_seconds
        };
        app.advance_live(0.1);
        let live_w2 = app.current_graph_window();
        assert_ne!(live_w1_start, live_w2.start_seconds);

        // F4 via Input switches to Recording.
        let mut input = Input::new();
        input.set_key(Key::F4, true);
        let snap = input.snapshot();
        assert!(!app.handle_input(&snap).unwrap());
        input.set_key(Key::F4, false);
        input.snapshot();
        assert!(app.state.graph_view.is_recording());
        assert!(matches!(
            app.state.graph_view.mode,
            GraphViewMode::Recording { .. }
        ));

        // Row 11 Rec seek Decrease moves start_seconds backward within recording.
        app.handle_action(EditorAction::SelectPanel(0)).unwrap();
        app.state.selected_row = 11;
        let seek_start = app.current_graph_window().start_seconds;
        app.handle_action(EditorAction::Decrease).unwrap();
        let seek_back = app.current_graph_window().start_seconds;
        assert!(
            seek_back < seek_start,
            "seek_back={seek_back} seek_start={seek_start}"
        );
        assert!(seek_back >= 0.0);
        app.handle_action(EditorAction::Increase).unwrap();
        let seek_forward = app.current_graph_window().start_seconds;
        assert!(seek_forward > seek_back);

        // Row 12 Rec zoom changes window duration.
        app.state.selected_row = 12;
        let dur0 = app.current_graph_window().duration_seconds;
        app.handle_action(EditorAction::Increase).unwrap();
        let dur1 = app.current_graph_window().duration_seconds;
        assert!((dur0 - dur1).abs() > 0.005, "dur0={dur0} dur1={dur1}");

        // Shared draw path: draw Signal page in Live and Recording (2 tessellations).
        let font = VectorFont::neurocast().unwrap();
        app.state.graph_view.page = OverviewGraphPage::Signal;
        for recording in [false, true] {
            if recording {
                app.state.graph_view.set_mode(GraphViewMode::Recording {
                    cursor: app.state.graph_view.cursor,
                });
            } else {
                app.state.graph_view.set_mode(GraphViewMode::Live {
                    window_seconds: 0.5,
                });
            }
            app.refresh_visualizations();
            let mut scene = Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                syringa_p::graphics::vector::Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1280.0, 720.0),
                    world_height: 12.0,
                },
            );
            app.draw(&font, &mut scene);
            let mesh = scene.tessellate().unwrap();
            assert!(mesh.vertices.len() > 2_000);
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite()))
            );
        }

        // Page 2 (no heatmap) draws note timeline, FX mixer, output load, envelope.
        app.state.graph_view.next_page();
        assert_eq!(app.state.graph_view.page, OverviewGraphPage::TracksEffects);
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            syringa_p::graphics::vector::Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1280.0, 720.0),
                world_height: 12.0,
            },
        );
        app.draw(&font, &mut scene);
        let mesh = scene.tessellate().unwrap();
        assert!(
            mesh.vertices
                .iter()
                .all(|v| v.position.iter().all(|c| c.is_finite()))
        );
        assert!(
            app.live
                .note_events
                .iter()
                .any(|e| matches!(e.kind, syringa_p::audio::NoteEventKind::NoteOn))
        );
    }

    fn single_tone_project(freq: f32) -> EditorProject {
        let mut project = EditorProject::default_project();
        for notes in &mut project.patterns[0].notes_by_track {
            notes.clear();
        }
        let mut sine = FmPatch::simple();
        sine.master_level = 1.0;
        project.set_track_patch(0, sine);
        assert!(project.add_note(0, 0, 700, freq, 0.9));
        project.set_tempo_bpm(120.0);
        project
    }

    #[test]
    fn cached_live_spectrogram_tracks_low_and_high_tone_energy() {
        let mut app = EditorApp::new(false).unwrap();
        app.state.fx_settings.music_fx.sends = Default::default();
        app.state.fx_settings.music_fx.sends.delay = 0.0;
        app.state.fx_settings.music_fx.sends.reverb = 0.0;
        app.state.fx_settings.music_fx.sends.distortion = 0.0;
        app.state.sfx_volume = 0.0;
        app.state.fx_settings.sfx_volume = 0.0;

        let low_project = single_tone_project(110.0);
        app.state.project = low_project;
        app.sync_live_from_state().unwrap();
        app.transport_play_pause();
        for _ in 0..5 {
            app.advance_live(0.2);
        }
        app.refresh_visualizations();
        let low_spec = app.live_spectrogram.clone().unwrap();
        let bins = low_spec.matrix.time_bins;
        assert!(bins > 4);
        let mid_bin = bins / 2;
        let low_110 = low_spec.level_db_at(mid_bin, 110.0);
        let low_880 = low_spec.level_db_at(mid_bin, 880.0);
        assert!(
            low_110 > low_880 + 12.0,
            "low spec 110Hz={low_110} 880Hz={low_880}"
        );

        let high_project = single_tone_project(880.0);
        app.state.project = high_project;
        app.sync_live_from_state().unwrap();
        for _ in 0..5 {
            app.advance_live(0.2);
        }
        app.refresh_visualizations();
        let high_spec = app.live_spectrogram.clone().unwrap();
        let high_880 = high_spec.level_db_at(mid_bin, 880.0);
        let high_110 = high_spec.level_db_at(mid_bin, 110.0);
        assert!(
            high_880 > high_110 + 12.0,
            "high spec 880Hz={high_880} 110Hz={high_110}"
        );
        assert_ne!(low_spec, high_spec);
    }

    #[test]
    fn cpu_wav_and_svg_export_balanced_and_nonmutating() {
        let app_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/editor/unit-svg")
            .join(format!("p{}", std::process::id()));
        let mut app = EditorApp::new(false).unwrap();
        app.transport_play_pause();
        app.advance_live(0.1);
        let transport_before = app.live.transport;
        let pos_before = app.live.position_ticks();
        let total_samples_before = app.live.sequencer.total_samples();

        let opts = EditorExportOptions::default();
        let wav_a = app.render_export_audio(&opts).unwrap();
        assert_eq!(wav_a.channels, 2);
        assert_eq!(wav_a.sample_rate, opts.sample_rate);
        assert!(!wav_a.is_silent() && wav_a.peak() > 0.05);
        let expected_sec = 768.0 * 60.0 / (140.0 * 96.0);
        assert!(
            (wav_a.duration_seconds() - expected_sec).abs() < 0.01,
            "dur={}",
            wav_a.duration_seconds()
        );
        assert_eq!(app.live.transport, transport_before);
        assert_eq!(app.live.position_ticks(), pos_before);
        assert_eq!(app.live.sequencer.total_samples(), total_samples_before);

        // SFX overlay changes exported audio.
        let mut opts_sfx = opts.clone();
        opts_sfx.include_sfx_overlay = true;
        let wav_sfx = app.render_export_audio(&opts_sfx).unwrap();
        let diff: f32 = wav_a
            .samples
            .iter()
            .zip(wav_sfx.samples.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff > 1.0, "sfx overlay did not alter export audio");

        // Patch change on track 0 changes exported PCM.
        let mut app_patch = EditorApp::new(false).unwrap();
        app_patch.state.project.set_track_preset(0, FmPreset::Reed);
        let wav_patch = app_patch.render_export_audio(&opts).unwrap();
        assert_ne!(wav_a.samples, wav_patch.samples);

        // Fragment export shorter than full loop export.
        let mut app_frag = EditorApp::new(false).unwrap();
        let frag = (0_u32, 192_u32);
        app_frag
            .live
            .set_loop_fragment(&app_frag.state.project, Some(frag))
            .unwrap();
        app_frag.state.loop_fragment_range = Some(frag);
        let wav_frag = app_frag.render_export_audio(&opts).unwrap();
        assert!(wav_frag.frames() < wav_a.frames());
        assert!(!wav_frag.is_silent());

        // WAV + 2 SVG files written by CPU exporter, round-trip readable, balanced XML.
        let out_dir = app_dir.join("a");
        let paths = app.export_svg_files(&out_dir).unwrap();
        assert!(
            paths.wav.exists() && paths.dashboard_svg.exists() && paths.spectrogram_svg.exists()
        );
        let disk_wav = RecordedAudio::read_wav(&paths.wav).unwrap().unwrap();
        assert_eq!(disk_wav.frames(), wav_a.frames());
        assert!(!disk_wav.is_silent());
        for svg_path in [&paths.dashboard_svg, &paths.spectrogram_svg] {
            let text = std::fs::read_to_string(svg_path).unwrap();
            assert!(text.contains("<svg") && text.contains("</svg>"));
            assert!(
                export::svg_tag_balance_ok(&text),
                "unbalanced XML in {}",
                svg_path.display()
            );
            let elements = text.matches("<path").count() + text.matches("<rect").count();
            assert!(
                elements > 500,
                "only {elements} elements in {}",
                svg_path.display()
            );
        }
        assert!(export::svg_tag_balance_ok("<svg><g><rect/></g></svg>"));
        assert!(!export::svg_tag_balance_ok("<svg><g></svg>"));

        // ExportWavAndGraphs action returns Ok(false) on GPU-capable path tested in tests/export_smoke.rs;
        // here verify state action arm is non-fatal.
        assert_eq!(
            app.state.handle_action(EditorAction::ExportWavAndGraphs),
            EditorCommand::None
        );
    }
}
