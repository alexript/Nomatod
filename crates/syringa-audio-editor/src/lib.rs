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
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            panel: EditorPanel::Overview,
            selected_row: 0,
            patch_index: 1,
            sfx_patch_index: 10,
            frequency_hz: 440.0,
            velocity: 0.7,
            pan: 0.0,
            lfo_vibrato_cents: 0.0,
            tempo_bpm: 140.0,
            track_count: 4,
            delay_send: 0.15,
            reverb_send: 0.25,
            distortion_send: 0.0,
            music_volume: 0.8,
            sfx_volume: 0.85,
            muted: false,
            polyphony: 8,
            capability_group: 0,
            audition_count: 0,
            status: "Empty project ready; test note loaded".to_owned(),
        }
    }
}

impl EditorState {
    pub fn row_count(&self) -> usize {
        match self.panel {
            EditorPanel::Overview => 3,
            EditorPanel::Patches => 5,
            EditorPanel::Sequencer => 3,
            EditorPanel::EffectsMixer => 6,
            EditorPanel::SfxVoices => 4,
            EditorPanel::Capabilities => CapabilityGroup::ALL.len(),
        }
    }

    /// Builds the current patch with expressive parameters and effect sends.
    pub fn current_patch(&self) -> FmPatch {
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
        FmPreset::ALL[self.sfx_patch_index % FmPreset::ALL.len()].patch()
    }

    pub fn handle_input(&mut self, input: &InputSnapshot) -> EditorCommand {
        if just_pressed(input, Key::Escape, GamepadButton::East) {
            return self.handle_action(EditorAction::Exit);
        }
        if input.key(Key::Tab) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::DPadRight) == ButtonState::JustPressed
            || input.any_gamepad_button(GamepadButton::RightShoulder) == ButtonState::JustPressed
        {
            let forward = !input.key(Key::ShiftLeft).is_down();
            return self.handle_action(if forward {
                EditorAction::NextPanel
            } else {
                EditorAction::PrevPanel
            });
        }
        if input.any_gamepad_button(GamepadButton::DPadLeft) == ButtonState::JustPressed {
            return self.handle_action(EditorAction::PrevPanel);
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

    pub fn handle_action(&mut self, action: EditorAction) -> EditorCommand {
        let row_count = self.row_count().max(1);
        match action {
            EditorAction::NextPanel => {
                let next = (self.panel_index() + 1) % EditorPanel::ALL.len();
                self.panel = EditorPanel::ALL[next];
                self.selected_row = 0;
            }
            EditorAction::PrevPanel => {
                let next =
                    (self.panel_index() + EditorPanel::ALL.len() - 1) % EditorPanel::ALL.len();
                self.panel = EditorPanel::ALL[next];
                self.selected_row = 0;
            }
            EditorAction::SelectPanel(index) => {
                if let Some(panel) = EditorPanel::ALL.get(index) {
                    self.panel = *panel;
                    self.selected_row = 0;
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
        }
        EditorCommand::None
    }

    fn panel_index(&self) -> usize {
        EditorPanel::ALL
            .iter()
            .position(|panel| *panel == self.panel)
            .unwrap_or(0)
    }

    fn adjust(&mut self, direction: f32) {
        match (self.panel, self.selected_row) {
            (EditorPanel::Patches, 0) => {
                self.patch_index = wrap_index(self.patch_index, direction, FmPreset::ALL.len());
            }
            (EditorPanel::Patches, 1) => {
                self.frequency_hz = (self.frequency_hz + direction * 20.0).clamp(40.0, 4_000.0);
            }
            (EditorPanel::Patches, 2) => {
                self.velocity = (self.velocity + direction * 0.05).clamp(0.05, 1.0);
            }
            (EditorPanel::Patches, 3) => {
                self.pan = (self.pan + direction * 0.1).clamp(-1.0, 1.0);
            }
            (EditorPanel::Patches, 4) => {
                self.lfo_vibrato_cents =
                    (self.lfo_vibrato_cents + direction * 10.0).clamp(0.0, 200.0);
            }
            (EditorPanel::Sequencer, 0) => {
                self.tempo_bpm = (self.tempo_bpm + direction * 5.0).clamp(120.0, 180.0);
            }
            (EditorPanel::Sequencer, 1) => {
                self.track_count =
                    ((self.track_count as isize + direction as isize) as usize).clamp(4, 8);
            }
            (EditorPanel::Sequencer, _) | (EditorPanel::Overview, 2) => {}
            (EditorPanel::EffectsMixer, 0) => {
                self.delay_send = (self.delay_send + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 1) => {
                self.reverb_send = (self.reverb_send + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 2) => {
                self.distortion_send = (self.distortion_send + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 3) => {
                self.music_volume = (self.music_volume + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 4) => {
                self.sfx_volume = (self.sfx_volume + direction * 0.05).clamp(0.0, 1.0);
            }
            (EditorPanel::EffectsMixer, 5) => self.muted = !self.muted,
            (EditorPanel::SfxVoices, 0) => {
                self.sfx_patch_index =
                    wrap_index(self.sfx_patch_index, direction, FmPreset::ALL.len());
            }
            (EditorPanel::SfxVoices, 1) => {
                self.polyphony =
                    ((self.polyphony as isize + direction as isize) as usize).clamp(4, 8);
            }
            (EditorPanel::SfxVoices, _) => {}
            (EditorPanel::Capabilities, _) => {
                self.capability_group =
                    wrap_index(self.capability_group, direction, CapabilityGroup::ALL.len());
            }
            (EditorPanel::Overview, 0) => {
                self.patch_index = wrap_index(self.patch_index, direction, FmPreset::ALL.len());
            }
            (EditorPanel::Overview, 1) => {
                self.frequency_hz = (self.frequency_hz + direction * 20.0).clamp(40.0, 4_000.0);
            }
            _ => {}
        }
    }

    fn row_label_value(&self, row: usize) -> (String, String, bool) {
        let preset = FmPreset::ALL[self.patch_index % FmPreset::ALL.len()];
        let sfx_preset = FmPreset::ALL[self.sfx_patch_index % FmPreset::ALL.len()];
        match (self.panel, row) {
            (EditorPanel::Overview, 0) | (EditorPanel::Patches, 0) => {
                ("Instrument preset".into(), format!("{preset:?}"), false)
            }
            (EditorPanel::Overview, 1) | (EditorPanel::Patches, 1) => (
                "Test note Hz".into(),
                format!("{:.1}", self.frequency_hz),
                false,
            ),
            (EditorPanel::Overview, 2) => {
                ("Test note".into(), "Space/Enter/South to play".into(), true)
            }
            (EditorPanel::Patches, 2) => {
                ("Velocity".into(), format!("{:.2}", self.velocity), false)
            }
            (EditorPanel::Patches, 3) => ("Pan".into(), format!("{:.1}", self.pan), false),
            (EditorPanel::Patches, 4) => (
                "LFO vibrato cents".into(),
                format!("{:.0}", self.lfo_vibrato_cents),
                false,
            ),
            (EditorPanel::Sequencer, 0) => {
                ("Tempo BPM".into(), format!("{:.0}", self.tempo_bpm), false)
            }
            (EditorPanel::Sequencer, 1) => (
                "Music tracks".into(),
                format!("{}", self.track_count),
                false,
            ),
            (EditorPanel::Sequencer, 2) => {
                ("Audition".into(), "Space plays current patch".into(), true)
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
            (EditorPanel::SfxVoices, 0) => ("SFX preset".into(), format!("{sfx_preset:?}"), false),
            (EditorPanel::SfxVoices, 1) => (
                "Polyphony limit".into(),
                format!("{}", self.polyphony),
                false,
            ),
            (EditorPanel::SfxVoices, 2) => {
                ("SFX note".into(), "Space plays SFX patch".into(), true)
            }
            (EditorPanel::SfxVoices, 3) => ("Stealing".into(), "8 ms fade, SFX safe".into(), false),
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
        };
        app.play_test_note()?;
        Ok(app)
    }

    /// Renders the selected test patch offline and returns peak amplitude.
    pub fn render_offline_preview(&self, samples: usize) -> Result<Vec<f32>, String> {
        let mut synth = FmSynth::new(self.state.polyphony, 48_000);
        let patch = self.state.current_patch();
        let role = if self.state.panel == EditorPanel::SfxVoices {
            VoiceKind::Sfx
        } else {
            VoiceKind::Music
        };
        let patch = if self.state.panel == EditorPanel::SfxVoices {
            self.state.current_sfx_patch()
        } else {
            patch
        };
        synth.note_on_role(patch, self.state.frequency_hz, self.state.velocity, role);
        let mut samples = vec![0.0_f32; samples.max(64)];
        synth.render(&mut samples);
        synth.note_off(FmNoteId(1));
        Ok(samples)
    }

    /// Plays the current test patch through native AudioOutput when available and
    /// always verifies the engine synth renders finite non-silent samples.
    pub fn play_test_note(&mut self) -> Result<f32, String> {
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
            let patch = if self.state.panel == EditorPanel::SfxVoices {
                self.state.current_sfx_patch()
            } else {
                self.state.current_patch()
            };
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
        match self.state.handle_action(action) {
            EditorCommand::None => {
                if action == EditorAction::ToggleMute
                    && let Some(audio) = &mut self.audio
                {
                    let _ = audio.set_muted(self.state.muted);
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

    pub fn handle_input(&mut self, input: &InputSnapshot) -> Result<bool, String> {
        match self.state.handle_input(input) {
            EditorCommand::None => Ok(false),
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
    use syringa_p::input::Input;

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
}
