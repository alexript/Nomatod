//! 1:1 UI bindings for every entry of `ENGINE_CAPABILITY_REGISTRY` and headless
//! verification that each binding changes model, sound and engine graph panels.

use std::hash::{Hash, Hasher};

use syringa_p::audio::viz::{
    AudioGraphWindow, SpectrumPanelOptions, VoicePanelOptions, WaveformPanelOptions,
    draw_spectrum_panel, draw_voice_polyphony_panel, draw_waveform_panel,
};
use syringa_p::audio::{FmAlgorithm, FmPatch, FmStereoMix, FmSynth, VoiceKind, VoiceSnapshot};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::ui::UiRect;
use syringa_p::graphics::vector::{Scene, VectorPoint};

use crate::ENGINE_CAPABILITY_REGISTRY;
use crate::mixer_fx::{FxMixerParam, MixerFxSettings};
use crate::patch_lab::{PatchParam, patch_param_scope};
use crate::sfx_lab::SfxParam;
use crate::{EditorAction, EditorApp, EditorPanel, EditorState, LiveAudioCore, SequencerFocus};

pub const CAPABILITY_COUNT: usize = ENGINE_CAPABILITY_REGISTRY.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityProbeKind {
    LiveMono,
    LiveLeftMono,
    SfxVolumeLiveMono,
    PatchMixMono,
    PatchMixLeft,
    PatchStereoLeft,
    SfxModelMono,
    LiveAppMono,
    BusSplitLeftMono,
    BusSplitMusicMono,
    DemoPcm,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapabilityBinding {
    pub panel: EditorPanel,
    pub control_label: &'static str,
    pub prepare_steps: &'static [EditorAction],
    pub steps: &'static [EditorAction],
    pub probe: CapabilityProbeKind,
    pub probe_frames: usize,
}

pub const CAPABILITY_BINDINGS: [CapabilityBinding; CAPABILITY_COUNT] = [
    // 0 FmPatch: ratio
    b(
        EditorPanel::Patches,
        "Ratio",
        &[],
        &[f(PatchParam::Ratio), EditorAction::Increase],
        P::PatchMixMono,
        8_192,
    ),
    // 1 detune cents
    b(
        EditorPanel::Patches,
        "Detune cents",
        &[],
        &[
            f(PatchParam::DetuneCents),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 2 level
    b(
        EditorPanel::Patches,
        "Level",
        &[],
        &[
            f(PatchParam::Level),
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 3 ADSR
    b(
        EditorPanel::Patches,
        "Attack s",
        &[],
        &[
            f(PatchParam::Attack),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 4 Modulation algorithm & matrix
    b(
        EditorPanel::Patches,
        "Mod weight [0][1]",
        &[
            EditorAction::LoadPresetIntoInspector(2),
            EditorAction::SetPatchAlgorithm(FmAlgorithm::Matrix),
            EditorAction::SetMatrixWeight(0, 1, 0.0),
        ],
        &[
            f(PatchParam::ModWeight),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 5 Feedback
    b(
        EditorPanel::Patches,
        "Feedback",
        &[EditorAction::LoadPresetIntoInspector(2)],
        &[
            EditorAction::SelectOperator(1),
            f(PatchParam::Feedback),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 6 Velocity sensitivity
    b(
        EditorPanel::Patches,
        "Velocity sens",
        &[],
        &[f(PatchParam::VelocitySensitivity), EditorAction::Increase],
        P::PatchMixMono,
        8_192,
    ),
    // 7 LFO vibrato/rate/delay
    b(
        EditorPanel::Patches,
        "Vibrato cents",
        &[f(PatchParam::LfoRateHz), EditorAction::Increase],
        &[
            f(PatchParam::LfoVibratoCents),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        12_288,
    ),
    // 8 Pitch envelope
    b(
        EditorPanel::Patches,
        "Pitch start cents",
        &[],
        &[
            f(PatchParam::PitchStartCents),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 9 Voice stereo pan
    b(
        EditorPanel::Patches,
        "Pan",
        &[],
        &[
            f(PatchParam::Pan),
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::PatchMixLeft,
        8_192,
    ),
    // 10 Per-voice effect sends
    b(
        EditorPanel::Patches,
        "Delay send",
        &[],
        &[
            f(PatchParam::DelaySend),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 11 Operator noise mix
    b(
        EditorPanel::Patches,
        "Noise level",
        &[],
        &[
            f(PatchParam::NoiseLevel),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 12 Patch validation & JSON schema
    b(
        EditorPanel::Patches,
        "Level",
        &[],
        &[
            f(PatchParam::Level),
            EditorAction::Decrease,
            EditorAction::ValidatePatchRoundtrip,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 13 Effects: Delay time/fb/mix -> Delay mix
    b(
        EditorPanel::EffectsMixer,
        "Delay mix",
        &[],
        &[
            fx(FxMixerParam::DelayMix),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::LiveMono,
        36_864,
    ),
    // 14 Delay feedback limit 0..=0.85
    b(
        EditorPanel::EffectsMixer,
        "Delay feedback",
        &[],
        &[
            fx(FxMixerParam::DelayFeedback),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::LiveMono,
        57_600,
    ),
    // 15 Reverb room size/damping/mix -> Reverb mix
    b(
        EditorPanel::EffectsMixer,
        "Reverb mix",
        &[],
        &[
            fx(FxMixerParam::ReverbMix),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::LiveMono,
        32_768,
    ),
    // 16 Distortion drive/mix -> Dist mix
    b(
        EditorPanel::EffectsMixer,
        "Dist mix",
        &[],
        &[
            fx(FxMixerParam::DistMix),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::LiveMono,
        32_768,
    ),
    // 17 Music and SFX bus sends
    b(
        EditorPanel::EffectsMixer,
        "Bus delay send",
        &[],
        &[
            fx(FxMixerParam::BusDelaySend),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::LiveMono,
        32_768,
    ),
    // 18 Effect bypass switches
    b(
        EditorPanel::EffectsMixer,
        "Delay bypass",
        &[],
        &[fx(FxMixerParam::DelayBypass), EditorAction::Increase],
        P::LiveMono,
        32_768,
    ),
    // 19 Per-voice send mixing via FmSynth::mix_stereo (per-voice reverb send)
    b(
        EditorPanel::Patches,
        "Reverb send",
        &[],
        &[
            f(PatchParam::ReverbSend),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchMixMono,
        8_192,
    ),
    // 20 Mixer: Music bus volume
    b(
        EditorPanel::EffectsMixer,
        "Music volume",
        &[],
        &[
            fx(FxMixerParam::MusicVolume),
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::LiveMono,
        16_384,
    ),
    // 21 SFX bus volume
    b(
        EditorPanel::EffectsMixer,
        "SFX volume",
        &[],
        &[
            fx(FxMixerParam::SfxVolume),
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::SfxVolumeLiveMono,
        16_384,
    ),
    // 22 Master mute and bounded output
    b(
        EditorPanel::EffectsMixer,
        "Master mute",
        &[],
        &[fx(FxMixerParam::MasterMute), EditorAction::Increase],
        P::LiveMono,
        16_384,
    ),
    // 23 Per-voice linear/equal-power pan via VoiceSpec.pan
    b(
        EditorPanel::EffectsMixer,
        "Voice pan",
        &[],
        &[
            fx(FxMixerParam::VoicePan),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::BusSplitLeftMono,
        6_144,
    ),
    // 24 Separate Music and SFX buses via StereoMixer::mix_buses
    b(
        EditorPanel::EffectsMixer,
        "Bus mix level",
        &[],
        &[
            fx(FxMixerParam::BusMixLevel),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::BusSplitMusicMono,
        6_144,
    ),
    // 25 Configurable polyphony limit
    b(
        EditorPanel::EffectsMixer,
        "Polyphony limit",
        &[],
        &[
            fx(FxMixerParam::PolyphonyLimit),
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::LiveMono,
        16_384,
    ),
    // 26 Smooth 8 ms fade voice stealing
    b(
        EditorPanel::EffectsMixer,
        "Voice stress: steal",
        &[],
        &[fx(FxMixerParam::StealDemo), EditorAction::Increase],
        P::DemoPcm,
        4_096,
    ),
    // 27 Releasing voices stolen first
    b(
        EditorPanel::EffectsMixer,
        "Voice stress: release 1st",
        &[],
        &[fx(FxMixerParam::ReleaseStealDemo), EditorAction::Increase],
        P::DemoPcm,
        4_096,
    ),
    // 28 SFX protected from music stealing
    b(
        EditorPanel::EffectsMixer,
        "Voice stress: SFX guard",
        &[],
        &[fx(FxMixerParam::SfxProtectDemo), EditorAction::Increase],
        P::DemoPcm,
        4_096,
    ),
    // 29 Independent tracks and channels
    b(
        EditorPanel::Sequencer,
        "Music tracks",
        &[],
        &[sq(1), EditorAction::Decrease],
        P::LiveMono,
        14_336,
    ),
    // 30 Tempo & energetic band
    b(
        EditorPanel::Sequencer,
        "Tempo BPM",
        &[],
        &[sq(0), EditorAction::Increase],
        P::LiveMono,
        32_768,
    ),
    // 31 Notes and integer tick durations
    b(
        EditorPanel::Sequencer,
        "Grid note duration",
        &[],
        &[
            EditorAction::SetGridCursor(0, 0),
            EditorAction::NextNoteDuration,
        ],
        P::LiveMono,
        14_336,
    ),
    // 32 Note velocity
    b(
        EditorPanel::Sequencer,
        "Grid note velocity",
        &[],
        &[
            EditorAction::SetGridCursor(0, 0),
            EditorAction::VelocityUp,
            EditorAction::VelocityUp,
        ],
        P::LiveMono,
        14_336,
    ),
    // 33 Triplets, syncopation, dotted ticks
    b(
        EditorPanel::Sequencer,
        "Rhythmic duration (ticks_for_beats)",
        &[],
        &[
            EditorAction::SetGridCursor(0, 0),
            EditorAction::CycleRhythmicDuration,
        ],
        P::LiveMono,
        14_336,
    ),
    // 34 Loops and loop-boundary switches
    b(
        EditorPanel::Overview,
        "Loop fragment",
        &[EditorAction::SetGridCursor(0, 0)],
        &[ov(4), EditorAction::Increase],
        P::LiveMono,
        96_000,
    ),
    // 35 Sections, repeats, variations, form loop
    b(
        EditorPanel::Sequencer,
        "Section pattern",
        &[],
        &[sq(5), EditorAction::Increase],
        P::LiveMono,
        14_336,
    ),
    // 36 Section jump and form transitions
    b(
        EditorPanel::Overview,
        "Section jump",
        &[
            EditorAction::TransportPlay,
            EditorAction::SetTempoBpmValue(400.0),
        ],
        &[ov(14), EditorAction::Increase],
        P::LiveAppMono,
        90_000,
    ),
    // 37 Polyphonic lanes and chords
    b(
        EditorPanel::Sequencer,
        "Grid chord note",
        &[],
        &[
            EditorAction::SetGridCursor(0, 0),
            EditorAction::AddChordNoteAtCursor,
        ],
        P::LiveMono,
        14_336,
    ),
    // 38 Custom patch slots (ProgramSlot)
    b(
        EditorPanel::Sequencer,
        "Track patch",
        &[EditorAction::SetGridCursor(0, 0)],
        &[sq(13), EditorAction::Increase],
        P::LiveMono,
        14_336,
    ),
    // 39 Polyphony: simultaneous 4-8 FM voices budget
    b(
        EditorPanel::SfxVoices,
        "Polyphony limit",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::PolyphonyLimit),
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::LiveMono,
        16_384,
    ),
    // 40 8-track simultaneous sequencing
    b(
        EditorPanel::Sequencer,
        "Music tracks",
        &[
            sq(1),
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        &[sq(1), EditorAction::Increase],
        P::LiveMono,
        36_864,
    ),
    // 41 Stereo multi-voice rendering via FmSynth::render_stereo
    b(
        EditorPanel::Patches,
        "Pan",
        &[],
        &[
            f(PatchParam::Pan),
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::PatchStereoLeft,
        12_288,
    ),
    // 42 SFX generator patch instructions
    b(
        EditorPanel::SfxVoices,
        "Patch ref",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::PatchId),
            EditorAction::Increase,
        ],
        P::SfxModelMono,
        28_800,
    ),
    // 43 SFX ADSR envelope override
    b(
        EditorPanel::SfxVoices,
        "Envelope override",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::EnvelopeOverride),
            EditorAction::Increase,
            EditorAction::FocusSfxParam(SfxParam::EnvSustain),
            EditorAction::Decrease,
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::SfxModelMono,
        28_800,
    ),
    // 44 SFX duration, cooldown, priority metadata
    b(
        EditorPanel::SfxVoices,
        "Duration ticks",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::DurationTicks),
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
            EditorAction::Increase,
        ],
        P::SfxModelMono,
        28_800,
    ),
    // 45 SFX category, volume, velocity, variations
    b(
        EditorPanel::SfxVoices,
        "Volume",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::Volume),
            EditorAction::Decrease,
            EditorAction::Decrease,
        ],
        P::SfxModelMono,
        28_800,
    ),
    // 46 SFX role playback on FmSynth / AudioOutput (Audition on SfxVoices into live SFX synth)
    b(
        EditorPanel::SfxVoices,
        "SFX role audition",
        &[EditorAction::TransportPlay],
        &[EditorAction::SelectPanel(4), EditorAction::Audition],
        P::LiveAppMono,
        24_576,
    ),
    // 47 SFX JSON validation and round-trip
    b(
        EditorPanel::SfxVoices,
        "Frequency Hz",
        &[],
        &[
            EditorAction::FocusSfxParam(SfxParam::Frequency),
            EditorAction::Increase,
            EditorAction::SfxJsonRoundtrip,
        ],
        P::SfxModelMono,
        28_800,
    ),
];

use CapabilityProbeKind as P;

const fn b(
    panel: EditorPanel,
    control_label: &'static str,
    prepare_steps: &'static [EditorAction],
    steps: &'static [EditorAction],
    probe: CapabilityProbeKind,
    probe_frames: usize,
) -> CapabilityBinding {
    CapabilityBinding {
        panel,
        control_label,
        prepare_steps,
        steps,
        probe,
        probe_frames,
    }
}

const fn f(param: PatchParam) -> EditorAction {
    EditorAction::FocusPatchParam(param)
}

const fn fx(param: FxMixerParam) -> EditorAction {
    EditorAction::FocusFxParam(param)
}

const fn sq(row: usize) -> EditorAction {
    EditorAction::FocusSequencerRow(row)
}

const fn ov(row: usize) -> EditorAction {
    EditorAction::FocusOverviewRow(row)
}

pub fn capability_binding(index: usize) -> Option<CapabilityBinding> {
    CAPABILITY_BINDINGS.get(index).copied()
}

pub fn capability_indices_for_group(group_index: usize) -> Vec<usize> {
    let group = crate::CapabilityGroup::ALL[group_index % crate::CapabilityGroup::ALL.len()];
    ENGINE_CAPABILITY_REGISTRY
        .iter()
        .enumerate()
        .filter(|(_, cap)| cap.group == group)
        .map(|(index, _)| index)
        .collect()
}

pub fn capability_group_item_count(group_index: usize) -> usize {
    capability_indices_for_group(group_index).len()
}

pub fn capability_index_at(group_index: usize, row: usize) -> usize {
    let indices = capability_indices_for_group(group_index);
    if indices.is_empty() {
        return 0;
    }
    indices[row % indices.len()]
}

pub fn capability_value_text(state: &EditorState, index: usize) -> String {
    let patch = &state.inspector.patch;
    let op = &patch.operators[state.inspector.operator_index.min(3)];
    match index {
        0 => format!("ratio {:.2}", op.ratio),
        1 => format!("{:.0} cents", op.detune_cents),
        2 => format!("level {:.2}", op.level),
        3 => format!("atk {:.3}s", op.envelope.attack),
        4 => format!("{:?} w {:.2}", patch.algorithm, patch.modulation[0][1]),
        5 => format!("fb {:.2}", op.feedback),
        6 => format!("vel sens {:.2}", patch.velocity_sensitivity),
        7 => format!(
            "vib {:.0}c @{:.1}Hz",
            patch.lfo.vibrato_cents, patch.lfo.rate_hz
        ),
        8 => format!(
            "{:.0}c / {:.2}s",
            patch.pitch_envelope.start_cents, patch.pitch_envelope.decay_seconds
        ),
        9 => format!("pan {:.2}", patch.pan),
        10 => format!("dly {:.2} rvb {:.2}", patch.sends.delay, patch.sends.reverb),
        11 => format!("noise {:.2}", op.noise_level),
        12 => format!("OK ({})", state.inspector.patch_roundtrip_count),
        13 => format!(
            "mix {:.2} t {:.2}s",
            state.fx_settings.music_fx.delay.mix, state.fx_settings.music_fx.delay.time_seconds
        ),
        14 => format!("fb {:.2}/0.85", state.fx_settings.music_fx.delay.feedback),
        15 => format!(
            "mix {:.2} size {:.2}",
            state.fx_settings.music_fx.reverb.mix, state.fx_settings.music_fx.reverb.room_size
        ),
        16 => format!(
            "mix {:.2} drv {:.1}",
            state.fx_settings.music_fx.distortion.mix, state.fx_settings.music_fx.distortion.drive
        ),
        17 => format!("send d {:.2}", state.fx_settings.music_fx.sends.delay),
        18 => format!("bypass {}", state.fx_settings.music_fx.delay_bypass),
        19 => format!("rvb send {:.2}", patch.sends.reverb),
        20 => format!("{:.2}", state.music_volume),
        21 => format!("{:.2}", state.sfx_volume),
        22 => format!("muted {}", state.muted),
        23 => format!("pan {:.2}", state.fx_settings.voice_pan),
        24 => format!("lvl {:.2}", state.fx_settings.bus_mix_level),
        25 | 39 => format!("limit {}", state.polyphony),
        26..=28 => state
            .live_demo_summary
            .clone()
            .unwrap_or_else(|| "ready (run)".to_owned()),
        29 | 40 => format!("{} tracks", state.track_count),
        30 => format!("{:.0} BPM", state.tempo_bpm),
        31 | 33 => state
            .project
            .track_notes(state.cursor_track)
            .first()
            .map(|n| format!("dur {}t", n.duration_ticks))
            .unwrap_or_else(|| "n/a".to_owned()),
        32 => state
            .project
            .track_notes(state.cursor_track)
            .first()
            .map(|n| format!("vel {:.2}", n.velocity))
            .unwrap_or_else(|| "n/a".to_owned()),
        34 => state
            .loop_fragment_range
            .map(|(s, e)| format!("{s}..{e}"))
            .unwrap_or_else(|| "full loop".to_owned()),
        35 => format!(
            "sec pat {}",
            state.project.current_section_ref().pattern_index
        ),
        36 => format!("jump next (sec {})", state.project.sections.len()),
        37 => format!(
            "lanes {}",
            state.project.tracks[state.cursor_track.min(7)].lanes
        ),
        38 => state
            .project
            .tracks
            .get(state.cursor_track.min(7))
            .map(|t| t.patch_label.clone())
            .unwrap_or_else(|| "n/a".to_owned()),
        41 => format!("pan {:.2} L/R", patch.pan),
        42 => state
            .sfx
            .resource
            .patch_id
            .clone()
            .unwrap_or_else(|| "inline".to_owned()),
        43 => format!("override {}", state.sfx.resource.envelope.is_some()),
        44 => format!(
            "{}t @ {}Hz",
            state.sfx.resource.duration_ticks, state.sfx.resource.tick_rate_hz
        ),
        45 => format!("vol {:.2}", state.sfx.resource.volume),
        46 => format!("auditions {}", state.audition_count),
        47 => format!("roundtrips {}", state.sfx.sfx_roundtrip_count),
        _ => state.status.chars().take(24).collect(),
    }
}

pub fn panel_key_hints(panel: EditorPanel, grid_focus: bool) -> &'static str {
    match panel {
        EditorPanel::Overview => {
            "Tab/1-6 panel  Up/Down row  L/R edit  P play  H stop  C metro  F4 Live/Rec  X export  Space play  Esc exit"
        }
        EditorPanel::Patches => {
            "Tab/1-6 panel  Q/E scope  F op  Arrows edit  Space play  L load  O save  B track  J/N JSON  Y check  Esc"
        }
        EditorPanel::Sequencer if grid_focus => {
            "G params  Arrows/WASD cursor  R note  Q/E pitch  F dur  U vel  Backspace del  P play  Ctrl+Z/Y  Esc"
        }
        EditorPanel::Sequencer => {
            "Tab/1-6 panel  G grid  Arrows rows  L/R edit  P play  C metro  Space audition  Ctrl+Z/Y  Esc exit"
        }
        EditorPanel::EffectsMixer => {
            "Tab/1-6 panel  Arrows rows  L/R edit  Space audition  P play  C metro  M mute  Esc exit"
        }
        EditorPanel::SfxVoices => {
            "Tab/1-6 panel  Arrows edit  Space SFX  J save  N load  Y roundtrip  B insp  T poly  P play  Esc"
        }
        EditorPanel::Capabilities => {
            "Q/E group  Up/Down item  Left/Right apply bound control  Tab/1-6 panel  Esc exit"
        }
    }
}

#[derive(Debug)]
pub struct CapabilityProbeOutput {
    pub pcm: Vec<f32>,
    pub music_voices: Option<VoiceSnapshot>,
    pub sfx_voices: Option<VoiceSnapshot>,
}

pub fn capability_graph_scene_hash(
    pcm: &[f32],
    sample_rate: u32,
    music_voices: Option<&VoiceSnapshot>,
    sfx_voices: Option<&VoiceSnapshot>,
    font: &VectorFont<'_>,
) -> u64 {
    let mut scene = Scene::new(
        Color::rgba(0.02, 0.03, 0.05, 1.0),
        syringa_p::graphics::vector::Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 500.0),
            world_height: 12.0,
        },
    );
    let window = AudioGraphWindow::from_mono(pcm, sample_rate, 0.0);
    let wave_rect = UiRect::new(VectorPoint::new(-5.5, 0.3), VectorPoint::new(5.5, 5.5));
    let spec_rect = UiRect::new(VectorPoint::new(-5.5, -5.5), VectorPoint::new(5.5, -0.3));
    let wave = draw_waveform_panel(
        font,
        &mut scene,
        wave_rect,
        &window,
        sample_rate,
        &WaveformPanelOptions {
            max_points: 256,
            ..Default::default()
        },
    );
    let spec = draw_spectrum_panel(
        font,
        &mut scene,
        spec_rect,
        &window,
        sample_rate,
        &SpectrumPanelOptions {
            fft_size: 1024,
            ..Default::default()
        },
    );
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    wave.samples_shown.hash(&mut hasher);
    wave.trigger_index.hash(&mut hasher);
    wave.peak.to_bits().hash(&mut hasher);
    spec.peak_frequency_hz.to_bits().hash(&mut hasher);
    spec.peak_db.to_bits().hash(&mut hasher);
    spec.points_drawn.hash(&mut hasher);

    if let (Some(music), Some(sfx)) = (music_voices, sfx_voices) {
        let mut vscene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), scene.camera);
        let vsum = draw_voice_polyphony_panel(
            font,
            &mut vscene,
            UiRect::new(VectorPoint::new(-5.5, -5.0), VectorPoint::new(5.5, 5.0)),
            Some(music),
            Some(sfx),
            &[],
            &VoicePanelOptions::default(),
        );
        vsum.active_music.hash(&mut hasher);
        vsum.limit_music.hash(&mut hasher);
        vsum.active_sfx.hash(&mut hasher);
        vsum.total_steals.hash(&mut hasher);
        vsum.utilization_ratio.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

pub fn spectrogram_levels_hash(pcm: &[f32], sample_rate: u32) -> u64 {
    let mut analyzer = syringa_p::audio::spectrogram::SpectrogramAnalyzer::new();
    let cfg = syringa_p::audio::spectrogram::SpectrogramConfig {
        sample_rate: sample_rate.max(1),
        fft_size: 1024,
        hop_size: 4096,
        ..Default::default()
    };
    let spec = analyzer.from_samples(pcm, &cfg);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    spec.matrix.levels_db.len().hash(&mut hasher);
    for &lvl in &spec.matrix.levels_db {
        lvl.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

impl EditorApp {
    pub fn current_capability_index(&self) -> usize {
        capability_index_at(self.state.capability_group, self.state.selected_row)
    }

    pub fn capability_model_signature(&self) -> String {
        let base = serde_json::to_string(&(
            &self.state.project,
            &self.state.fx_settings,
            &self.state.sfx.resource,
            &self.state.inspector.patch,
            &self.state.transport,
            &self.state.loop_fragment_range,
            self.state.audition_count,
            self.state.polyphony,
        ))
        .unwrap_or_default();
        format!(
            "{base}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}",
            self.live.transport,
            self.live_sequencer_snapshot(),
            self.live_music_voice_snapshot(),
            self.live_sfx_voice_snapshot(),
            self.live.last_steal_demo,
            self.live_aux_music_voice_snapshot(),
            self.state.inspector.patch_roundtrip_count,
            self.state.sfx.sfx_roundtrip_count,
        )
    }

    pub fn apply_capability_prepare(&mut self, index: usize) -> Result<(), String> {
        let binding = capability_binding(index)
            .ok_or_else(|| format!("capability index {index} out of range"))?;
        for step in binding.prepare_steps {
            self.handle_action(*step)?;
        }
        Ok(())
    }

    pub fn apply_capability_change(&mut self, index: usize) -> Result<(), String> {
        let binding = capability_binding(index)
            .ok_or_else(|| format!("capability index {index} out of range"))?;
        let before = self.capability_model_signature();
        for step in binding.steps {
            self.handle_action(*step)?;
        }
        self.sync_live_from_state()?;
        let after = self.capability_model_signature();
        if after != before {
            self.state.capability_activation_count =
                self.state.capability_activation_count.saturating_add(1);
        }
        Ok(())
    }

    pub fn apply_capability(&mut self, index: usize) -> Result<(), String> {
        self.apply_capability_prepare(index)?;
        self.apply_capability_change(index)
    }

    pub fn apply_capability_with_direction(
        &mut self,
        index: usize,
        _direction: f32,
    ) -> Result<(), String> {
        // Canonical bound direction encoded in binding.steps avoids clamp ceilings.
        self.apply_capability(index)
    }

    pub fn render_patch_mix_probe(
        &self,
        frames: usize,
        velocity_override: Option<f32>,
    ) -> (Vec<f32>, Vec<f32>) {
        let patch = self.state.inspector.patch;
        let freq = self.state.inspector.frequency_hz;
        let vel = velocity_override.unwrap_or(self.state.inspector.velocity);
        let mut synth = Box::new(FmSynth::new(4, 48_000));
        let id = synth.note_on_role(patch, freq, vel, VoiceKind::Music);
        let n = frames.max(64);
        let gate = (n * 3 / 4).clamp(1, n - 1);
        let mut l = vec![0.0_f32; n];
        let mut r = vec![0.0_f32; n];
        let mut d = vec![0.0_f32; n];
        let mut rv = vec![0.0_f32; n];
        let mut ds = vec![0.0_f32; n];
        synth.mix_stereo(&mut FmStereoMix {
            left: &mut l[..gate],
            right: &mut r[..gate],
            delay: &mut d[..gate],
            reverb: &mut rv[..gate],
            distortion: &mut ds[..gate],
        });
        synth.note_off(id);
        synth.mix_stereo(&mut FmStereoMix {
            left: &mut l[gate..],
            right: &mut r[gate..],
            delay: &mut d[gate..],
            reverb: &mut rv[gate..],
            distortion: &mut ds[gate..],
        });
        for i in 0..n {
            // Monitor hears dry stereo plus per-voice send returns from mix_stereo.
            l[i] += d[i] * 0.7 + rv[i] * 0.6 + ds[i] * 0.5;
            r[i] += d[i] * 0.7 + rv[i] * 0.6 + ds[i] * 0.5;
        }
        (l, r)
    }

    /// Stereo split-bus output through engine `StereoMixer::mix_buses`:
    /// returns `(music_bus_interleaved_stereo, sfx_bus_interleaved_stereo)`.
    pub fn render_bus_split_probe(&self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        use syringa_p::audio::{StereoMixer, VoiceSpec};
        let n = frames.max(64);
        let mut mixer = Box::new(StereoMixer::new(16, 16));
        mixer.set_music_volume(self.state.fx_settings.music_volume);
        mixer.set_sfx_volume(self.state.fx_settings.sfx_volume);
        mixer.set_muted(self.state.fx_settings.muted);
        mixer.start_voice(VoiceSpec::new(
            VoiceKind::Music,
            330.0,
            self.state.fx_settings.bus_mix_level,
            self.state.fx_settings.voice_pan,
        ));
        mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.25, 0.0));
        let mut music = vec![0.0_f32; n * 2];
        let mut sfx = vec![0.0_f32; n * 2];
        mixer.mix_buses(&mut music, &mut sfx, 2, 48_000);
        (music, sfx)
    }

    pub fn capability_audio_probe(&mut self, index: usize) -> Vec<f32> {
        self.run_capability_probe(index).pcm
    }

    pub fn run_capability_probe(&mut self, index: usize) -> CapabilityProbeOutput {
        let binding = capability_binding(index).unwrap_or(CAPABILITY_BINDINGS[0]);
        let sr = self.live.sample_rate.max(8_000);
        match binding.probe {
            P::LiveMono | P::LiveLeftMono => {
                let mut core = self.fresh_probe_core(sr);
                core.play();
                let mut pcm = Vec::with_capacity(binding.probe_frames);
                let mut left = Vec::with_capacity(binding.probe_frames);
                let mut done = 0;
                while done < binding.probe_frames {
                    let step = (binding.probe_frames - done).min(512);
                    let chunk = core.advance_frames(step);
                    pcm.extend_from_slice(&chunk.mono);
                    left.extend_from_slice(&chunk.left);
                    done += step;
                }
                let use_left = binding.probe == P::LiveLeftMono;
                CapabilityProbeOutput {
                    pcm: if use_left { left } else { pcm },
                    music_voices: Some(core.music_voice_snapshot()),
                    sfx_voices: Some(core.sfx_voice_snapshot()),
                }
            }
            P::SfxVolumeLiveMono => {
                let mut settings = self.state.fx_settings.clone();
                settings.music_volume = 0.0;
                settings.muted = false;
                let mut core =
                    LiveAudioCore::new(&self.state.project, &self.state.sfx, settings, sr).unwrap();
                core.play();
                let _ = core.trigger_sfx_model_at(&self.state.sfx, 0.0);
                let mut pcm = Vec::new();
                let mut done = 0;
                while done < binding.probe_frames {
                    let step = (binding.probe_frames - done).min(512);
                    pcm.extend_from_slice(&core.advance_frames(step).mono);
                    done += step;
                }
                CapabilityProbeOutput {
                    pcm,
                    music_voices: Some(core.music_voice_snapshot()),
                    sfx_voices: Some(core.sfx_voice_snapshot()),
                }
            }
            P::PatchMixMono | P::PatchMixLeft => {
                let vel = if index == 6 { Some(0.3) } else { None };
                let (l, r) = self.render_patch_mix_probe(binding.probe_frames, vel);
                let pcm: Vec<f32> = if binding.probe == P::PatchMixLeft {
                    l
                } else {
                    l.iter().zip(r.iter()).map(|(a, b)| 0.5 * (a + b)).collect()
                };
                CapabilityProbeOutput {
                    pcm,
                    music_voices: None,
                    sfx_voices: None,
                }
            }
            P::PatchStereoLeft => {
                let patch = self.state.inspector.patch;
                let mut synth = Box::new(FmSynth::new(4, 48_000));
                synth.note_on_role(patch, 330.0, 0.8, VoiceKind::Music);
                synth.note_on_role(patch, 495.0, 0.7, VoiceKind::Music);
                let n = binding.probe_frames;
                let mut l = vec![0.0_f32; n];
                let mut r = vec![0.0_f32; n];
                synth.render_stereo(&mut l, &mut r);
                CapabilityProbeOutput {
                    pcm: l,
                    music_voices: Some(synth.voice_snapshot()),
                    sfx_voices: None,
                }
            }
            P::SfxModelMono => {
                let mut sfx = self.state.sfx.clone();
                sfx.set_catalog_from_library(&self.state.patch_library);
                let pcm = sfx
                    .render_offline_samples(binding.probe_frames, 0)
                    .map(|render| render.samples)
                    .unwrap_or_else(|_| vec![0.0; binding.probe_frames]);
                CapabilityProbeOutput {
                    pcm,
                    music_voices: None,
                    sfx_voices: None,
                }
            }
            P::LiveAppMono => {
                let mut pcm = Vec::with_capacity(binding.probe_frames);
                let mut done = 0;
                while done < binding.probe_frames {
                    let step = (binding.probe_frames - done).min(512);
                    pcm.extend_from_slice(&self.live.advance_frames(step).mono);
                    done += step;
                }
                CapabilityProbeOutput {
                    pcm,
                    music_voices: Some(self.live.music_voice_snapshot()),
                    sfx_voices: Some(self.live.sfx_voice_snapshot()),
                }
            }
            P::BusSplitLeftMono | P::BusSplitMusicMono => {
                let (music, _sfx) = self.render_bus_split_probe(binding.probe_frames);
                let pcm: Vec<f32> = if binding.probe == P::BusSplitLeftMono {
                    music.chunks_exact(2).map(|c| c[0]).collect()
                } else {
                    music.chunks_exact(2).map(|c| 0.5 * (c[0] + c[1])).collect()
                };
                CapabilityProbeOutput {
                    pcm,
                    music_voices: None,
                    sfx_voices: None,
                }
            }
            P::DemoPcm => CapabilityProbeOutput {
                pcm: self.live.last_demo_pcm.clone(),
                music_voices: Some(self.live.music_voice_snapshot()),
                sfx_voices: Some(self.live.sfx_voice_snapshot()),
            },
        }
    }

    fn fresh_probe_core(&self, sr: u32) -> LiveAudioCore {
        let mut settings: MixerFxSettings = self.state.fx_settings.clone();
        settings.muted = self.state.muted && settings.muted;
        let mut sfx = self.state.sfx.clone();
        sfx.set_catalog_from_library(&self.state.patch_library);
        let mut core = LiveAudioCore::new(&self.state.project, &sfx, settings, sr)
            .expect("probe project must build LiveAudioCore");
        if let Some(frag) = self.live.loop_fragment().or(self.state.loop_fragment_range) {
            let _ = core.set_loop_fragment(&self.state.project, Some(frag));
        }
        core
    }

    pub fn run_app_command(&mut self, kind: crate::AppCommandKind) -> Result<(), String> {
        match kind {
            crate::AppCommandKind::ApplyCapability => {
                let index = self.current_capability_index();
                self.apply_capability(index)?;
                self.state.status = format!(
                    "Applied capability: {}",
                    ENGINE_CAPABILITY_REGISTRY[index].feature
                );
            }
            crate::AppCommandKind::StealDemo => {
                if let Some(native) = &mut self.native_live {
                    native.send(crate::native_live::NativeLiveCommand::RunStealDemo)?;
                    self.state.status = "Steal demo queued on audio worker".to_owned();
                } else {
                    let report = self.live.run_steal_demo();
                    self.state.live_demo_summary = Some(format!(
                        "steals {} active {}",
                        report.steals_after, report.active_voices_after
                    ));
                    self.state.status =
                        format!("Steal demo: {} steals (8 ms fade)", report.steals_after);
                }
                self.state.demo_counter = self.state.demo_counter.saturating_add(1);
            }
            crate::AppCommandKind::ReleaseStealDemo => {
                if let Some(native) = &mut self.native_live {
                    native.send(crate::native_live::NativeLiveCommand::RunReleaseStealDemo)?;
                    self.state.status = "Release-first demo queued on audio worker".to_owned();
                } else {
                    let report = self.live.run_release_steal_demo();
                    self.state.live_demo_summary = Some(format!(
                        "release1st={} steals {}",
                        report.victim_releasing_stolen, report.steals_after
                    ));
                    self.state.status = format!(
                        "Release-first demo: victim_stolen={} steals={}",
                        report.victim_releasing_stolen, report.steals_after
                    );
                }
                self.state.demo_counter = self.state.demo_counter.saturating_add(1);
            }
            crate::AppCommandKind::SfxProtectDemo => {
                let sfx_patch = self
                    .state
                    .sfx
                    .effective_patch()
                    .unwrap_or_else(|_| FmPatch::bell());
                let freq = self.state.sfx.resource.frequency;
                let dur = self.state.sfx.duration_seconds();
                if let Some(native) = &mut self.native_live {
                    native.send(crate::native_live::NativeLiveCommand::RunSfxProtectDemo {
                        patch: sfx_patch,
                        frequency: freq,
                        duration_seconds: dur,
                    })?;
                    self.state.status = "SFX guard demo queued on audio worker".to_owned();
                } else {
                    let report = self.live.run_sfx_protect_demo(sfx_patch, freq, dur);
                    self.state.live_demo_summary = Some(format!(
                        "sfx_alive={} steals {}",
                        report.sfx_survived, report.steals_after
                    ));
                    self.state.status = format!(
                        "SFX guard demo: sfx_survived={} music_steals={}",
                        report.sfx_survived, report.steals_after
                    );
                }
                self.state.demo_counter = self.state.demo_counter.saturating_add(1);
            }
            crate::AppCommandKind::JumpSection => {
                let len = self.state.project.sections.len();
                let current = self.live.section_index().min(len.saturating_sub(1));
                let target = if len >= 3 {
                    (current + 2) % len
                } else {
                    (current + 1) % len.max(1)
                };
                self.live
                    .sequencer
                    .switch_section_at_boundary(target)
                    .map_err(|error| error.to_string())?;
                if let Some(native) = &mut self.native_live {
                    native.send(
                        crate::native_live::NativeLiveCommand::SwitchSectionAtBoundary(target),
                    )?;
                }
                self.state.status = format!("Section jump queued to section {target}");
            }
            crate::AppCommandKind::ExportWav => {
                self.handle_action(EditorAction::ExportWavAndGraphs)?;
            }
            crate::AppCommandKind::OpenSelectedResource => {
                self.open_selected_resource();
            }
            crate::AppCommandKind::SaveActiveResource => {
                let _ = self.save_active_resource();
            }
            crate::AppCommandKind::RevertActiveResource => {
                let _ = self.revert_active_resource();
            }
        }
        Ok(())
    }
}

pub fn apply_row_focus(state: &mut EditorState, kind: crate::FocusKind) {
    match kind {
        crate::FocusKind::PatchParam(param) => {
            state.panel = EditorPanel::Patches;
            state.sequencer_focus = SequencerFocus::Params;
            state.inspector.set_scope(patch_param_scope(param));
            let rows = state.inspector.param_rows();
            state.selected_row = rows.iter().position(|row| *row == param).unwrap_or(0);
        }
        crate::FocusKind::SfxParam(param) => {
            state.panel = EditorPanel::SfxVoices;
            state.sequencer_focus = SequencerFocus::Params;
            let rows = state.sfx.param_rows();
            state.selected_row = rows.iter().position(|row| *row == param).unwrap_or(0);
        }
        crate::FocusKind::FxParam(param) => {
            state.panel = EditorPanel::EffectsMixer;
            state.sequencer_focus = SequencerFocus::Params;
            let rows = state.fx_settings.param_rows();
            state.selected_row = rows.iter().position(|row| *row == param).unwrap_or(0);
        }
        crate::FocusKind::SequencerRow(row) => {
            state.panel = EditorPanel::Sequencer;
            state.sequencer_focus = SequencerFocus::Params;
            state.selected_row = row % crate::SEQUENCER_PARAM_ROWS;
        }
        crate::FocusKind::OverviewRow(row) => {
            state.panel = EditorPanel::Overview;
            state.selected_row = row % crate::OVERVIEW_ROW_COUNT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_capability_binding_changes_model_audio_and_engine_graph() {
        assert_eq!(ENGINE_CAPABILITY_REGISTRY.len(), CAPABILITY_BINDINGS.len());
        assert_eq!(CAPABILITY_COUNT, ENGINE_CAPABILITY_REGISTRY.len());
        for i in 0..ENGINE_CAPABILITY_REGISTRY.len() {
            let b = capability_binding(i).expect("binding present");
            assert!(EditorPanel::ALL.contains(&b.panel), "panel invalid at {i}");
            assert!(!b.control_label.is_empty());
            assert!(!b.steps.is_empty(), "steps empty at {i}");
            assert!(capability_value_text(&EditorState::default(), i).len() < 64);
        }
        assert!(capability_binding(CAPABILITY_COUNT).is_none());

        // Determinism sanity: identical unedited cores render identical PCM.
        let mut d1 = EditorApp::new(false).unwrap();
        let mut d2 = EditorApp::new(false).unwrap();
        let p1 = d1.capability_audio_probe(0);
        let p2 = d2.capability_audio_probe(0);
        assert_eq!(p1, p2, "control renders are deterministic");

        let font = VectorFont::neurocast().unwrap();
        let mut failures = Vec::new();
        for (index, cap) in ENGINE_CAPABILITY_REGISTRY
            .iter()
            .enumerate()
            .take(CAPABILITY_COUNT)
        {
            let mut control = EditorApp::new(false).unwrap();
            let mut target = EditorApp::new(false).unwrap();
            if let Err(e) = control.apply_capability_prepare(index) {
                failures.push(format!("{index} {} prepare err: {e}", cap.feature));
                continue;
            }
            if let Err(e) = target.apply_capability_prepare(index) {
                failures.push(format!("{index} {} target prepare err: {e}", cap.feature));
                continue;
            }
            assert_eq!(
                control.capability_model_signature(),
                target.capability_model_signature(),
                "pre-change model mismatch at {index} {}",
                cap.feature
            );
            let b_before = target.capability_model_signature();
            let act_before = target.state.capability_activation_count;
            if let Err(e) = target.apply_capability_change(index) {
                failures.push(format!("{index} {} change err: {e}", cap.feature));
                continue;
            }
            let b_after = target.capability_model_signature();
            let a_after = control.capability_model_signature();
            let model_changed = b_after != b_before && b_after != a_after;
            let activated = target.state.capability_activation_count > act_before;

            let a_out = control.run_capability_probe(index);
            let b_out = target.run_capability_probe(index);
            let n = a_out.pcm.len().min(b_out.pcm.len());
            let mut max_diff = 0.0_f32;
            let mut sum_sq = 0.0_f32;
            for i in 0..n {
                let d = (a_out.pcm[i] - b_out.pcm[i]).abs();
                max_diff = max_diff.max(d);
                sum_sq += d * d;
            }
            let rms_diff = (sum_sq / n.max(1) as f32).sqrt();
            let audio_changed = max_diff > 0.002 || rms_diff > 0.0005;

            let ha = capability_graph_scene_hash(
                &a_out.pcm,
                48_000,
                a_out.music_voices.as_ref(),
                a_out.sfx_voices.as_ref(),
                &font,
            );
            let hb = capability_graph_scene_hash(
                &b_out.pcm,
                48_000,
                b_out.music_voices.as_ref(),
                b_out.sfx_voices.as_ref(),
                &font,
            );
            let graph_changed = if ha != hb {
                true
            } else {
                spectrogram_levels_hash(&a_out.pcm, 48_000)
                    != spectrogram_levels_hash(&b_out.pcm, 48_000)
            };
            if !(model_changed && audio_changed && graph_changed && activated) {
                failures.push(format!(
                    "{index} {} [{}] model={model_changed} audio={audio_changed} (max={max_diff:.5} rms={rms_diff:.6}) graph={graph_changed} activated={activated}",
                    cap.feature,
                    binding_panel_name(index)
                ));
            }

            // Extra domain invariants for stealing/SFX validation items.
            if index == 27 {
                assert!(
                    target
                        .live
                        .last_steal_demo
                        .as_ref()
                        .is_some_and(|r| r.victim_releasing_stolen),
                    "releasing voice was not stolen first"
                );
            }
            if index == 28 {
                assert!(
                    target
                        .live
                        .last_steal_demo
                        .as_ref()
                        .is_some_and(|r| r.sfx_survived),
                    "SFX voice did not survive music steal stress"
                );
            }
            if index == 12 {
                assert_eq!(target.state.inspector.patch_roundtrip_count, 1);
            }
            if index == 47 {
                assert_eq!(target.state.sfx.sfx_roundtrip_count, 1);
            }
            if index == 22 {
                assert!(
                    b_out.pcm.iter().all(|s| s.abs() < 1e-7),
                    "master mute not silent"
                );
                assert!(
                    b_out.pcm.iter().all(|s| s.abs() <= 1.0),
                    "bounded output violated"
                );
            }
        }
        assert!(
            failures.is_empty(),
            "capability binding failures ({}):\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    fn binding_panel_name(index: usize) -> &'static str {
        CAPABILITY_BINDINGS[index].panel.title()
    }

    #[test]
    fn capabilities_tab_q_e_group_navigation_and_apply_via_handle_action() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(5)).unwrap();
        assert_eq!(app.state.panel, EditorPanel::Capabilities);
        let count0 = app.state.row_count();
        assert!((3..=13).contains(&count0));
        assert_eq!(
            app.state.row_label_value(0).0,
            ENGINE_CAPABILITY_REGISTRY[0].feature
        );

        app.handle_action(EditorAction::NextRow).unwrap();
        assert_eq!(app.state.selected_row, 1);
        let idx = app.current_capability_index();
        let before = app.state.capability_activation_count;
        app.handle_action(EditorAction::Increase).unwrap();
        assert!(
            app.state.capability_activation_count > before,
            "index {idx} not activated"
        );
    }

    #[test]
    fn input_snapshot_keyboard_workflow_and_gamepad_coverage() {
        use syringa_p::input::{ButtonState, GamepadButton, GamepadId, Input, Key};

        let mut app = EditorApp::new(false).unwrap();
        let mut input = Input::new();
        let press_key = |app: &mut EditorApp, input: &mut Input, key: Key| -> bool {
            input.set_key(key, true);
            let snap = input.snapshot();
            assert_eq!(snap.key(key), ButtonState::JustPressed);
            let exit = app.handle_input(&snap).unwrap();
            input.set_key(key, false);
            input.snapshot();
            exit
        };
        let pad_id = GamepadId(7);
        let press_pad = |app: &mut EditorApp, input: &mut Input, btn: GamepadButton| -> bool {
            input.set_gamepad_button(pad_id, btn, true);
            let snap = input.snapshot();
            let exit = app.handle_input(&snap).unwrap();
            input.set_gamepad_button(pad_id, btn, false);
            input.snapshot();
            exit
        };

        // Keyboard: Sequencer grid edit, Patches, transport, FX, SFX, Overview Live/Rec.
        press_key(&mut app, &mut input, Key::Digit3);
        assert_eq!(app.state.panel, EditorPanel::Sequencer);
        press_key(&mut app, &mut input, Key::G);
        assert!(app.state.is_grid_focus());
        press_key(&mut app, &mut input, Key::ArrowRight);
        assert_eq!(app.state.cursor_tick, 24);
        press_key(&mut app, &mut input, Key::R);
        press_key(&mut app, &mut input, Key::Q);
        press_key(&mut app, &mut input, Key::F);
        press_key(&mut app, &mut input, Key::G);
        assert!(!app.state.is_grid_focus());

        press_key(&mut app, &mut input, Key::Digit2);
        assert_eq!(app.state.panel, EditorPanel::Patches);
        app.state.selected_row = app
            .state
            .inspector
            .param_rows()
            .iter()
            .position(|param| *param == PatchParam::Ratio)
            .unwrap();
        let p0 = app.state.inspector.patch;
        press_key(&mut app, &mut input, Key::ArrowRight);
        assert_ne!(app.state.inspector.patch, p0);
        let aud0 = app.state.audition_count;
        press_key(&mut app, &mut input, Key::Space);
        assert_eq!(app.state.audition_count, aud0 + 1);

        press_key(&mut app, &mut input, Key::P);
        assert_eq!(app.live.transport, crate::TransportStatus::Playing);
        app.advance_live(0.1);

        press_key(&mut app, &mut input, Key::Digit4);
        assert_eq!(app.state.panel, EditorPanel::EffectsMixer);
        press_key(&mut app, &mut input, Key::ArrowDown);
        press_key(&mut app, &mut input, Key::ArrowRight);

        press_key(&mut app, &mut input, Key::Digit5);
        assert_eq!(app.state.panel, EditorPanel::SfxVoices);
        app.state.selected_row = app
            .state
            .sfx
            .param_rows()
            .iter()
            .position(|p| *p == SfxParam::Frequency)
            .unwrap();
        let sf0 = app.state.sfx.resource.frequency;
        press_key(&mut app, &mut input, Key::ArrowRight);
        assert_ne!(app.state.sfx.resource.frequency, sf0);
        press_key(&mut app, &mut input, Key::Space);
        assert_eq!(app.live.transport, crate::TransportStatus::Playing);
        app.advance_live(0.05);

        press_key(&mut app, &mut input, Key::F4);
        assert!(app.state.graph_view.is_recording());
        press_key(&mut app, &mut input, Key::F4);
        assert!(!app.state.graph_view.is_recording());

        // Capabilities keyboard Q/E group switch and item apply via ArrowRight.
        press_key(&mut app, &mut input, Key::Digit6);
        assert_eq!(app.state.panel, EditorPanel::Capabilities);
        press_key(&mut app, &mut input, Key::E);
        assert_eq!(app.state.capability_group, 1);
        press_key(&mut app, &mut input, Key::ArrowDown);
        assert_eq!(app.state.selected_row, 1);
        let act0 = app.state.capability_activation_count;
        press_key(&mut app, &mut input, Key::ArrowRight);
        assert!(app.state.capability_activation_count > act0);

        // Gamepad navigation, audition, mute, play/pause, stop.
        let tab_before = app.state.panel;
        press_pad(&mut app, &mut input, GamepadButton::RightShoulder);
        assert_ne!(app.state.panel, tab_before);
        let aud_pad = app.state.audition_count;
        press_pad(&mut app, &mut input, GamepadButton::South);
        assert_eq!(app.state.audition_count, aud_pad + 1);
        let mute_pad = app.state.muted;
        press_pad(&mut app, &mut input, GamepadButton::North);
        assert_ne!(app.state.muted, mute_pad);
        press_pad(&mut app, &mut input, GamepadButton::North);
        press_pad(&mut app, &mut input, GamepadButton::LeftShoulder);
        press_pad(&mut app, &mut input, GamepadButton::Select);
        assert_eq!(app.live.transport, crate::TransportStatus::Playing);
        press_pad(&mut app, &mut input, GamepadButton::LeftShoulder);
        assert_eq!(app.live.transport, crate::TransportStatus::Stopped);

        // Gamepad export via Overview Export row (row 13) + RightTrigger is tested
        // in the GPU integration test to avoid GPU in unit tests.

        assert!(press_pad(&mut app, &mut input, GamepadButton::East));
    }

    #[test]
    fn capabilities_draw_all_groups_hints_and_gamepad_row_commands() {
        use syringa_p::input::{GamepadButton, GamepadId, Input};
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(5)).unwrap();
        for group in 0..crate::CapabilityGroup::ALL.len() {
            app.state.capability_group = group;
            let n = app.state.row_count();
            for row in [0_usize, n / 2, n - 1] {
                app.state.selected_row = row;
                let (label, value, _) = app.state.row_label_value(row);
                assert!(!label.is_empty() && !value.is_empty());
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
        for panel in EditorPanel::ALL {
            assert!(!panel_key_hints(panel, false).is_empty());
            assert!(!panel_key_hints(panel, true).is_empty());
        }

        // Overview row 14 Section jump via pure gamepad DPad + RightTrigger executes on live (CPU only).
        app.state.handle_action(EditorAction::SelectPanel(0));
        app.state.transport = crate::TransportStatus::Playing;
        app.transport_play_pause();
        if app.live.transport != crate::TransportStatus::Playing {
            app.transport_play_pause();
        }
        app.state.handle_action(EditorAction::SelectPanel(0));
        // Move selected_row via gamepad DPadUp/Down from row 0 to row 14.
        let mut input = Input::new();
        let pad = GamepadId(9);
        for _ in 0..14 {
            input.set_gamepad_button(pad, GamepadButton::DPadDown, true);
            let s = input.snapshot();
            app.handle_input(&s).unwrap();
            input.set_gamepad_button(pad, GamepadButton::DPadDown, false);
            input.snapshot();
        }
        assert_eq!(app.state.selected_row, 14);
        input.set_gamepad_button(pad, GamepadButton::RightTrigger, true);
        let s = input.snapshot();
        assert!(!app.handle_input(&s).unwrap());
        input.set_gamepad_button(pad, GamepadButton::RightTrigger, false);
        input.snapshot();
        assert!(
            app.state.status.contains("Section jump queued"),
            "status={}",
            app.state.status
        );

        // Overview row 13 Export row emits RunAppCommand(ExportWav) at state/input level
        // without executing GPU here (GPU export is tested in tests/export_smoke.rs and CLI).
        app.state.selected_row = 13;
        input.set_gamepad_button(pad, GamepadButton::RightTrigger, true);
        let s = input.snapshot();
        let cmd = app.state.handle_input(&s);
        assert_eq!(
            cmd,
            crate::EditorCommand::RunAppCommand(crate::AppCommandKind::ExportWav)
        );
    }
}
