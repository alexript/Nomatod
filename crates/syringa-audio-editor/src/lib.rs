//! Standalone music and SFX editor built only on the `syringa-p` engine crate.
//!
//! UI approach: native window and fixed-tick loop via `syringa_p::app::run_game`,
//! vector geometry through `Scene`/`VectorPath` tessellated by the engine's wgpu
//! renderer, text outlines through `VectorFont::roboto()`/`TextRun`, and full
//! keyboard and gamepad navigation via `InputSnapshot` (mouse optional).

use syringa_p::audio::{AudioOutput, FmNoteId, FmPatch, FmPreset, FmSynth, VoiceKind};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::{TextAlign, TextRun, TextStyle, VectorFont};
use syringa_p::graphics::vector::{
    Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint,
};
use syringa_p::input::{ButtonState, GamepadButton, InputSnapshot, Key};

pub mod patch_lab;
pub mod project;
pub mod score_view;
pub mod sfx_lab;

use std::path::{Path, PathBuf};
use syringa_p::audio::resources::{PatchResource, preset_resource_id};

pub use patch_lab::{PatchInspector, PatchInspectorScope, PatchLibrary, PatchParam};
use project::semitone_shift as shift_semitones;
pub use project::{
    EditorPattern, EditorProject, EditorSection, EditorTrack, is_energetic_tempo, pitch_label,
    semitone_shift,
};
pub use sfx_lab::{SfxAuditionRender, SfxEditorModel, SfxLayeredPreview, SfxParam};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    pub playhead_tick: u32,
    pub inspector: PatchInspector,
    pub patch_library: PatchLibrary,
    pub last_patch_json_path: Option<PathBuf>,
    pub sfx: SfxEditorModel,
    pub last_sfx_json_path: Option<PathBuf>,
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
            playhead_tick: 0,
            inspector: PatchInspector::new(),
            patch_library: PatchLibrary::new(),
            last_patch_json_path: None,
            sfx: SfxEditorModel::new(),
            last_sfx_json_path: None,
        };
        state.sync_fields_from_inspector();
        state
    }
}

pub const SEQUENCER_PARAM_ROWS: usize = 16;

impl EditorState {
    pub fn row_count(&self) -> usize {
        match self.panel {
            EditorPanel::Overview => 3,
            EditorPanel::Patches => self.inspector.param_rows().len(),
            EditorPanel::Sequencer => SEQUENCER_PARAM_ROWS,
            EditorPanel::EffectsMixer => 6,
            EditorPanel::SfxVoices => self.sfx.param_rows().len(),
            EditorPanel::Capabilities => CapabilityGroup::ALL.len(),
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
        if input.key(Key::G) == ButtonState::JustPressed && self.panel == EditorPanel::Sequencer {
            return self.handle_action(EditorAction::ToggleGridFocus);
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
            }
            EditorAction::PrevPanel => {
                let next =
                    (self.panel_index() + EditorPanel::ALL.len() - 1) % EditorPanel::ALL.len();
                self.panel = EditorPanel::ALL[next];
                self.selected_row = 0;
                self.sequencer_focus = SequencerFocus::Params;
            }
            EditorAction::SelectPanel(index) => {
                if let Some(panel) = EditorPanel::ALL.get(index) {
                    self.panel = *panel;
                    self.selected_row = 0;
                    self.sequencer_focus = SequencerFocus::Params;
                }
            }
            EditorAction::NextRow => self.selected_row = (self.selected_row + 1) % row_count,
            EditorAction::PrevRow => {
                self.selected_row = (self.selected_row + row_count - 1) % row_count;
            }
            EditorAction::Increase => self.adjust(1.0),
            EditorAction::Decrease => self.adjust(-1.0),
            EditorAction::Audition => {
                self.audition_count += 1;
                return EditorCommand::Audition;
            }
            EditorAction::ToggleMute => self.muted = !self.muted,
            EditorAction::Exit => return EditorCommand::Exit,
            EditorAction::ToggleGridFocus => {
                self.sequencer_focus = match self.sequencer_focus {
                    SequencerFocus::Params => SequencerFocus::Grid,
                    SequencerFocus::Grid => SequencerFocus::Params,
                };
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
        self.sfx.set_catalog_from_library(&self.patch_library);
    }

    pub fn apply_sfx_param(&mut self, param: SfxParam, direction: f32) -> bool {
        self.sync_sfx_catalog();
        let changed = if param == SfxParam::PolyphonyLimit {
            let dir_i: isize = if direction >= 0.0 { 1 } else { -1 };
            let next = (self.polyphony as isize + dir_i).clamp(4, 8) as usize;
            let did_change = next != self.polyphony;
            self.polyphony = next;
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

    pub fn adjust(&mut self, direction: f32) {
        match (self.panel, self.selected_row) {
            (EditorPanel::Patches, row) => {
                if let Some(param) = self.inspector.param_rows().get(row).copied() {
                    self.apply_patch_param(param, direction);
                }
            }
            (EditorPanel::Sequencer, row) => {
                self.adjust_sequencer_row(row, direction);
                self.sync_after_project_change();
            }
            (EditorPanel::Overview, 2) => {}
            (EditorPanel::EffectsMixer, 0) => {
                self.delay_send = (self.delay_send + direction * 0.05).clamp(0.0, 1.0);
                self.inspector.patch.sends.delay = self.delay_send;
                self.inspector.refresh_curves();
            }
            (EditorPanel::EffectsMixer, 1) => {
                self.reverb_send = (self.reverb_send + direction * 0.05).clamp(0.0, 1.0);
                self.inspector.patch.sends.reverb = self.reverb_send;
                self.inspector.refresh_curves();
            }
            (EditorPanel::EffectsMixer, 2) => {
                self.distortion_send = (self.distortion_send + direction * 0.05).clamp(0.0, 1.0);
                self.inspector.patch.sends.distortion = self.distortion_send;
                self.inspector.refresh_curves();
            }
            (EditorPanel::EffectsMixer, 3) => {
                self.music_volume = (self.music_volume + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 4) => {
                self.sfx_volume = (self.sfx_volume + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 5) => self.muted = !self.muted,
            (EditorPanel::SfxVoices, row) => {
                if let Some(param) = self.sfx.param_rows().get(row).copied() {
                    self.apply_sfx_param(param, direction);
                }
            }
            (EditorPanel::Capabilities, _) => {
                self.capability_group =
                    wrap_index(self.capability_group, direction, CapabilityGroup::ALL.len());
            }
            (EditorPanel::Overview, 0) => {
                self.patch_index = wrap_index(self.patch_index, direction, FmPreset::ALL.len());
                let preset = FmPreset::ALL[self.patch_index];
                self.inspector.patch = preset.patch();
                self.inspector.current_patch_id = preset_resource_id(preset).to_owned();
                self.inspector.refresh_curves();
                self.sync_fields_from_inspector();
            }
            (EditorPanel::Overview, 1) => {
                self.frequency_hz = (self.frequency_hz + direction * 20.0).clamp(40.0, 4_000.0);
                self.inspector.frequency_hz = self.frequency_hz;
                self.inspector.refresh_curves();
            }
            _ => {}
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
        let preset = FmPreset::ALL[self.patch_index % FmPreset::ALL.len()];
        match (self.panel, row) {
            (EditorPanel::Overview, 0) => {
                ("Instrument preset".into(), format!("{preset:?}"), false)
            }
            (EditorPanel::Overview, 1) => (
                "Test note Hz".into(),
                format!("{:.1}", self.frequency_hz),
                false,
            ),
            (EditorPanel::Overview, 2) => {
                ("Test note".into(), "Space/Enter/South to play".into(), true)
            }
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
            (EditorPanel::EffectsMixer, 0) => (
                "Delay send".into(),
                format!("{:.2}", self.delay_send),
                false,
            ),
            (EditorPanel::EffectsMixer, 1) => (
                "Reverb send".into(),
                format!("{:.2}", self.reverb_send),
                false,
            ),
            (EditorPanel::EffectsMixer, 2) => (
                "Distortion send".into(),
                format!("{:.2}", self.distortion_send),
                false,
            ),
            (EditorPanel::EffectsMixer, 3) => (
                "Music volume".into(),
                format!("{:.2}", self.music_volume),
                false,
            ),
            (EditorPanel::EffectsMixer, 4) => (
                "SFX volume".into(),
                format!("{:.2}", self.sfx_volume),
                false,
            ),
            (EditorPanel::EffectsMixer, 5) => (
                "Mute".into(),
                if self.muted {
                    "ON".into()
                } else {
                    "OFF".into()
                },
                true,
            ),

            (EditorPanel::Capabilities, group_index) => {
                let group = CapabilityGroup::ALL[group_index];
                let count = ENGINE_CAPABILITY_REGISTRY
                    .iter()
                    .filter(|cap| cap.group == group)
                    .count();
                (group.title().into(), format!("{count} APIs"), false)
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

/// Host state combining pure UI state with native AudioOutput (optional) and
/// offline FmSynth validation of every audition.
pub struct EditorApp {
    pub state: EditorState,
    audio: Option<AudioOutput>,
    last_note: Option<FmNoteId>,
    pub last_peak: f32,
    pub native_audio_active: bool,
    pub active_sfx_notes: Vec<(FmNoteId, f32)>,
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
        let mut app = Self {
            state: EditorState::default(),
            audio,
            last_note: None,
            last_peak: 0.0,
            native_audio_active,
            active_sfx_notes: Vec::new(),
        };
        app.play_test_note()?;
        Ok(app)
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
        if let Some(audio) = &mut self.audio {
            let _ = audio.set_music_volume(self.state.music_volume);
            let _ = audio.set_sfx_volume(self.state.sfx_volume);
            audio
                .set_muted(self.state.muted)
                .map_err(|error| error.to_string())?;
            let patch = self.state.current_patch();
            let id = audio
                .start_fm_patch(patch, self.state.frequency_hz, self.state.velocity)
                .map_err(|error| error.to_string())?;
            self.last_note = Some(id);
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
        let before_patch = self.state.inspector.patch;
        let before_freq = self.state.frequency_hz;
        let before_vel = self.state.velocity;
        match self.state.handle_action(action) {
            EditorCommand::None => {
                if action == EditorAction::ToggleMute
                    && let Some(audio) = &mut self.audio
                {
                    let _ = audio.set_muted(self.state.muted);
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
                Ok(false)
            }
            EditorCommand::Audition => {
                self.play_test_note()?;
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
        if let Some(audio) = &mut self.audio {
            let _ = audio.set_music_volume(self.state.music_volume);
            let _ = audio.set_sfx_volume(self.state.sfx_volume);
            let _ = audio.set_muted(self.state.muted);
            for (old_id, _) in self.active_sfx_notes.drain(..) {
                let _ = audio.stop_fm(old_id);
            }
            let id = audio
                .start_fm_patch(patch, render.frequency_hz, render.velocity)
                .map_err(|error| error.to_string())?;
            self.active_sfx_notes.push((id, duration_seconds));
            self.last_note = Some(id);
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
        if let Some(audio) = &mut self.audio {
            self.active_sfx_notes.retain_mut(|(id, remaining)| {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    let _ = audio.stop_fm(*id);
                    false
                } else {
                    true
                }
            });
        } else {
            self.active_sfx_notes.retain_mut(|(_, remaining)| {
                *remaining -= dt;
                *remaining > 0.0
            });
        }
    }

    pub fn advance_app_time(&mut self, dt_seconds: f32) {
        self.update_sfx_note_timers(dt_seconds);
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
                if let Some(audio) = &mut self.audio {
                    let _ = audio.set_music_volume(self.state.music_volume);
                    let _ = audio.set_sfx_volume(self.state.sfx_volume);
                    let _ = audio.set_muted(self.state.muted);
                    if peak > 0.001
                        && let Ok(id) = audio.start_fm_patch(
                            self.state.inspector.patch,
                            self.state.frequency_hz,
                            self.state.velocity,
                        )
                    {
                        self.last_note = Some(id);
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

    pub fn handle_input(&mut self, input: &InputSnapshot) -> Result<bool, String> {
        let was_muted = self.state.muted;
        let before_patch = self.state.inspector.patch;
        let before_freq = self.state.frequency_hz;
        let before_vel = self.state.velocity;
        let command = self.state.handle_input(input);
        if self.state.muted != was_muted
            && let Some(audio) = &mut self.audio
        {
            let _ = audio.set_muted(self.state.muted);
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
                Ok(false)
            }
            EditorCommand::Audition => {
                self.play_test_note()?;
                Ok(false)
            }
            EditorCommand::Exit => Ok(true),
        }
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
            draw_rect(
                scene,
                x0 + 0.03,
                height * 0.5 - 1.8,
                x0 + tab_width - 0.03,
                height * 0.5 - 1.2,
                if active {
                    Color::rgba(0.16, 0.44, 0.50, 1.0)
                } else {
                    Color::rgba(0.08, 0.11, 0.17, 1.0)
                },
            );
            draw_text(
                font,
                scene,
                VectorPoint::new(x0 + 0.16, height * 0.5 - 1.55),
                0.25,
                Color::rgba(0.92, 0.95, 0.98, 1.0),
                panel.title(),
            );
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
            let footer = match self.state.sequencer_focus {
                SequencerFocus::Params => {
                    "G grid focus  Tab/1-6 panels  Arrows/DPad rows  Space audition  Ctrl+Z/Y undo  Esc exit"
                }
                SequencerFocus::Grid => {
                    "G params  Arrows/WASD/DPad cursor  R/West note  Backspace del  Q/E pitch  F dur  U vel  Ctrl+Z/Y"
                }
            };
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
                "Q/E scope  F operator  Arrows/WASD rows  Space audition  L load  O save  B track  J/N JSON  Y check  V live",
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
                "J save JSON  N load JSON  Y roundtrip  B inspector->SFX  Space audition  T polyphony  M mute  Esc exit",
            );
            return;
        }

        let split_x = left + (right - left) * 0.56;
        draw_rect(
            scene,
            left,
            -height * 0.5 + 1.05,
            split_x,
            height * 0.5 - 2.05,
            Color::rgba(0.065, 0.09, 0.14, 1.0),
        );
        let rows = self.state.row_count();
        let mut y = height * 0.5 - 2.65;
        for row in 0..rows {
            let (label, value, _) = self.state.row_label_value(row);
            if y < -height * 0.5 + 1.3 {
                break;
            }
            let selected = row == self.state.selected_row;
            if selected {
                draw_rect(
                    scene,
                    left + 0.12,
                    y - 0.14,
                    split_x - 0.12,
                    y + 0.42,
                    Color::rgba(0.16, 0.24, 0.34, 1.0),
                );
            }
            draw_text(
                font,
                scene,
                VectorPoint::new(left + 0.25, y + 0.1),
                0.25,
                if selected {
                    Color::rgba(0.45, 0.92, 0.85, 1.0)
                } else {
                    Color::rgba(0.85, 0.88, 0.92, 1.0)
                },
                &label,
            );
            draw_text(
                font,
                scene,
                VectorPoint::new(left + 3.4, y + 0.1),
                0.25,
                Color::rgba(0.95, 0.82, 0.52, 1.0),
                &value,
            );
            y -= 0.58;
        }

        let info_x = split_x + 0.25;
        draw_rect(
            scene,
            info_x,
            -height * 0.5 + 1.05,
            right,
            height * 0.5 - 2.05,
            Color::rgba(0.065, 0.09, 0.14, 1.0),
        );
        let group = CapabilityGroup::ALL[self.state.capability_group % CapabilityGroup::ALL.len()];
        draw_text(
            font,
            scene,
            VectorPoint::new(info_x + 0.25, height * 0.5 - 2.65),
            0.28,
            Color::rgba(0.45, 0.92, 0.85, 1.0),
            group.title(),
        );
        let mut line_y = height * 0.5 - 3.2;
        for capability in ENGINE_CAPABILITY_REGISTRY
            .iter()
            .filter(|cap| cap.group == group)
            .take(7)
        {
            draw_text(
                font,
                scene,
                VectorPoint::new(info_x + 0.25, line_y),
                0.2,
                Color::rgba(0.85, 0.9, 0.94, 1.0),
                capability.feature,
            );
            line_y -= 0.4;
        }
        draw_text(
            font,
            scene,
            VectorPoint::new(info_x + 0.25, line_y - 0.1),
            0.2,
            Color::rgba(0.75, 0.82, 0.88, 1.0),
            &self.state.status,
        );

        draw_text(
            font,
            scene,
            VectorPoint::new(left + 0.1, -height * 0.5 + 0.45),
            0.22,
            Color::rgba(0.72, 0.8, 0.88, 1.0),
            "Tab/1-6 panels  Arrows/WASD edit  Space/Enter/Audition  M mute  Esc exit",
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
        let font = VectorFont::roboto().unwrap();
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
        let font = VectorFont::roboto().unwrap();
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
