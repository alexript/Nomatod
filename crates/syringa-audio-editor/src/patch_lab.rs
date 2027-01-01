//! FM patch inspector model, preset/user patch library, JSON persistence,
//! ADSR/modulation/RMS-envelope curves, and engine-drawn patch graphs.

use std::f32::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

use syringa_p::audio::analysis::rms_level;
use syringa_p::audio::resources::{
    PatchResource, builtin_patch_resources, preset_resource_id, validate_patch_catalog,
};
use syringa_p::audio::viz::{
    AudioAxesSpec, AudioLegendItem, PlotArea, VIZ_AMBER, VIZ_CYAN, VIZ_GREEN, VIZ_GRID,
    draw_audio_frame,
};
use syringa_p::audio::{Adsr, FmAlgorithm, FmPatch, FmPreset, FmSynth, VoiceKind};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::ui::UiRect;
use syringa_p::graphics::vector::{Scene, VectorPoint};

use crate::EditorState;
use crate::score_view::{draw_fitted_text, fill_rect, param_scroll_start, stroke_rect};

pub const ALGORITHMS: [FmAlgorithm; 4] = [
    FmAlgorithm::Cascade,
    FmAlgorithm::Parallel,
    FmAlgorithm::Split,
    FmAlgorithm::Matrix,
];

pub const PATCH_MOD_TIME_SECONDS: f32 = 0.8;
pub const PATCH_MOD_POINTS: usize = 200;
pub const PATCH_SIGNAL_SECONDS: f32 = 0.5;
pub const PATCH_SIGNAL_SAMPLE_RATE: u32 = 48_000;
pub const PATCH_SIGNAL_RMS_WINDOW: usize = 100;
pub const PATCH_SIGNAL_SAMPLES: usize =
    (PATCH_SIGNAL_SECONDS * PATCH_SIGNAL_SAMPLE_RATE as f32) as usize;
pub const PATCH_ADSR_MAX_POINTS: usize = 256;
pub const MAX_PATCH_PARAM_ROWS_VISIBLE: usize = 12;
pub const DEFAULT_FALLBACK_PATCH_ID: &str = "editor.custom_patch";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchInspectorScope {
    Operators,
    Matrix,
    Global,
    Library,
}

impl PatchInspectorScope {
    pub const ALL: [Self; 4] = [Self::Operators, Self::Matrix, Self::Global, Self::Library];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Operators => "Operators",
            Self::Matrix => "Matrix",
            Self::Global => "Global",
            Self::Library => "Library",
        }
    }

    pub fn step(self, direction: i32) -> Self {
        let len = Self::ALL.len() as i32;
        let current = Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        Self::ALL[(current + direction).rem_euclid(len) as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchParam {
    Scope,
    OperatorIndex,
    Ratio,
    DetuneCents,
    Level,
    Feedback,
    NoiseLevel,
    Attack,
    Decay,
    Sustain,
    Release,
    MatrixRow,
    MatrixCol,
    ModWeight,
    Carrier0,
    Carrier1,
    Carrier2,
    Carrier3,
    Algorithm,
    MasterLevel,
    VelocitySensitivity,
    Pan,
    DelaySend,
    ReverbSend,
    DistortionSend,
    LfoRateHz,
    LfoVibratoCents,
    LfoTremoloDepth,
    LfoDelaySeconds,
    PitchStartCents,
    PitchDecaySeconds,
    FrequencyHz,
    Velocity,
    LibraryIndex,
    LoadLibraryEntry,
    SaveToLibrary,
    LiveAudition,
}

impl PatchParam {
    pub const OPERATOR_FIELDS: [Self; 9] = [
        Self::Ratio,
        Self::DetuneCents,
        Self::Level,
        Self::Feedback,
        Self::NoiseLevel,
        Self::Attack,
        Self::Decay,
        Self::Sustain,
        Self::Release,
    ];
}

pub fn patch_param_scope(param: PatchParam) -> PatchInspectorScope {
    match param {
        PatchParam::OperatorIndex
        | PatchParam::Ratio
        | PatchParam::DetuneCents
        | PatchParam::Level
        | PatchParam::Feedback
        | PatchParam::NoiseLevel
        | PatchParam::Attack
        | PatchParam::Decay
        | PatchParam::Sustain
        | PatchParam::Release => PatchInspectorScope::Operators,
        PatchParam::MatrixRow
        | PatchParam::MatrixCol
        | PatchParam::ModWeight
        | PatchParam::Carrier0
        | PatchParam::Carrier1
        | PatchParam::Carrier2
        | PatchParam::Carrier3 => PatchInspectorScope::Matrix,
        PatchParam::LibraryIndex
        | PatchParam::LoadLibraryEntry
        | PatchParam::SaveToLibrary
        | PatchParam::LiveAudition => PatchInspectorScope::Library,
        _ => PatchInspectorScope::Global,
    }
}

const SCOPE_OPERATORS_ROWS: [PatchParam; 11] = [
    PatchParam::Scope,
    PatchParam::OperatorIndex,
    PatchParam::Ratio,
    PatchParam::DetuneCents,
    PatchParam::Level,
    PatchParam::Feedback,
    PatchParam::NoiseLevel,
    PatchParam::Attack,
    PatchParam::Decay,
    PatchParam::Sustain,
    PatchParam::Release,
];

const SCOPE_MATRIX_ROWS: [PatchParam; 8] = [
    PatchParam::Scope,
    PatchParam::MatrixRow,
    PatchParam::MatrixCol,
    PatchParam::ModWeight,
    PatchParam::Carrier0,
    PatchParam::Carrier1,
    PatchParam::Carrier2,
    PatchParam::Carrier3,
];

const SCOPE_GLOBAL_ROWS: [PatchParam; 16] = [
    PatchParam::Scope,
    PatchParam::Algorithm,
    PatchParam::MasterLevel,
    PatchParam::VelocitySensitivity,
    PatchParam::Pan,
    PatchParam::DelaySend,
    PatchParam::ReverbSend,
    PatchParam::DistortionSend,
    PatchParam::LfoRateHz,
    PatchParam::LfoVibratoCents,
    PatchParam::LfoTremoloDepth,
    PatchParam::LfoDelaySeconds,
    PatchParam::PitchStartCents,
    PatchParam::PitchDecaySeconds,
    PatchParam::FrequencyHz,
    PatchParam::Velocity,
];

const SCOPE_LIBRARY_ROWS: [PatchParam; 5] = [
    PatchParam::Scope,
    PatchParam::LibraryIndex,
    PatchParam::LoadLibraryEntry,
    PatchParam::SaveToLibrary,
    PatchParam::LiveAudition,
];

/// Library of built-in patch resources plus non-duplicate presets and user patches.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchLibrary {
    pub entries: Vec<PatchResource>,
    builtin_len: usize,
}

impl Default for PatchLibrary {
    fn default() -> Self {
        Self::new()
    }
}

impl PatchLibrary {
    pub fn new() -> Self {
        let mut entries: Vec<PatchResource> = builtin_patch_resources().to_vec();
        for preset in FmPreset::ALL {
            if entries.iter().any(|entry| entry.patch == preset.patch()) {
                continue;
            }
            let slug = format!("{preset:?}").to_lowercase();
            let mut id = format!("preset.{slug}");
            let mut suffix = 2;
            while entries.iter().any(|entry| entry.id == id) {
                id = format!("preset.{slug}_{suffix}");
                suffix += 1;
            }
            entries.push(PatchResource::new(id, preset.patch()));
        }
        let builtin_len = entries.len();
        Self {
            entries,
            builtin_len,
        }
    }

    pub fn entries(&self) -> &[PatchResource] {
        &self.entries
    }

    pub fn catalog(&self) -> &[PatchResource] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, index: usize) -> Option<&PatchResource> {
        self.entries.get(index)
    }

    pub fn find_by_id(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn is_builtin_id(&self, id: &str) -> bool {
        self.entries
            .iter()
            .take(self.builtin_len)
            .any(|entry| entry.id == id)
    }

    /// Upserts a user patch by `id` (existing user entry with the same `id` is
    /// replaced in place; otherwise appended). Built-in entries are read-only.
    pub fn save_custom(&mut self, id: &str, patch: FmPatch) -> Result<usize, String> {
        let resource = PatchResource::new(id, patch);
        resource
            .validate()
            .map_err(|errs| format_resource_errors(&errs))?;
        if let Some(existing) = self.entries.iter().position(|entry| entry.id == id) {
            if existing < self.builtin_len {
                return Err(format!("builtin patch '{id}' is read-only; use another id"));
            }
            self.entries[existing] = resource;
            validate_patch_catalog(&self.entries).map_err(|errs| format_resource_errors(&errs))?;
            return Ok(existing);
        }
        self.entries.push(resource);
        if let Err(errs) = validate_patch_catalog(&self.entries) {
            self.entries.pop();
            return Err(format_resource_errors(&errs));
        }
        Ok(self.entries.len() - 1)
    }

    /// Appends a new user patch with a sanitized unique `id` (adds `_2`, `_3`... on collision).
    pub fn save_patch_as(&mut self, patch: FmPatch, preferred_id: &str) -> Result<usize, String> {
        let base = sanitize_patch_id(preferred_id);
        let mut id = base.clone();
        let mut suffix = 2;
        while self.entries.iter().any(|entry| entry.id == id) {
            let candidate = format!("{base}_{suffix}");
            if candidate.len() > 128 {
                id = format!("editor.user_patch_{}", self.entries.len() + 1);
            } else {
                id = candidate;
            }
            suffix += 1;
        }
        let resource = PatchResource::new(&id, patch);
        resource
            .validate()
            .map_err(|errs| format_resource_errors(&errs))?;
        self.entries.push(resource);
        Ok(self.entries.len() - 1)
    }
}

pub fn sanitize_patch_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || matches!(lower, '.' | '_' | '-')
        {
            out.push(lower);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let trimmed = out.trim_matches(|c: char| matches!(c, '.' | '_' | '-'));
    let clean = trimmed.trim_matches(|c: char| matches!(c, '.' | '_' | '-'));
    if clean.is_empty() {
        DEFAULT_FALLBACK_PATCH_ID.to_owned()
    } else if clean.starts_with("patch.") {
        format!("editor.{clean}")
    } else {
        clean.chars().take(120).collect()
    }
}

fn format_resource_errors(errors: &[syringa_p::audio::resources::ResourceError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Editable FM patch inspector with cached curves and preview parameters.
#[derive(Debug, Clone)]
pub struct PatchInspector {
    pub patch: FmPatch,
    pub operator_index: usize,
    pub scope: PatchInspectorScope,
    pub matrix_row: usize,
    pub matrix_col: usize,
    pub library_index: usize,
    pub current_patch_id: String,
    pub live_audition: bool,
    pub auto_audition_count: u64,
    pub patch_roundtrip_count: u64,
    pub frequency_hz: f32,
    pub velocity: f32,
    pub adsr_points: Vec<(f32, f32)>,
    pub modulation_points: Vec<(f32, f32)>,
    pub signal_envelope_points: Vec<(f32, f32)>,
}

impl Default for PatchInspector {
    fn default() -> Self {
        Self::new()
    }
}

impl PatchInspector {
    pub fn new() -> Self {
        let preset = FmPreset::ALL[1];
        let mut inspector = Self {
            patch: preset.patch(),
            operator_index: 0,
            scope: PatchInspectorScope::Operators,
            matrix_row: 0,
            matrix_col: 1,
            library_index: 0,
            current_patch_id: preset_resource_id(preset).to_owned(),
            live_audition: true,
            auto_audition_count: 0,
            patch_roundtrip_count: 0,
            frequency_hz: 440.0,
            velocity: 0.7,
            adsr_points: Vec::new(),
            modulation_points: Vec::new(),
            signal_envelope_points: Vec::new(),
        };
        inspector.refresh_curves();
        inspector
    }

    pub fn param_rows(&self) -> Vec<PatchParam> {
        let slice: &[PatchParam] = match self.scope {
            PatchInspectorScope::Operators => &SCOPE_OPERATORS_ROWS,
            PatchInspectorScope::Matrix => &SCOPE_MATRIX_ROWS,
            PatchInspectorScope::Global => &SCOPE_GLOBAL_ROWS,
            PatchInspectorScope::Library => &SCOPE_LIBRARY_ROWS,
        };
        slice.to_vec()
    }

    pub fn param_label_value(&self, param: PatchParam) -> (String, String, bool) {
        let op_index = self.operator_index.min(3);
        let op = &self.patch.operators[op_index];
        match param {
            PatchParam::Scope => ("Scope".to_owned(), self.scope.title().to_owned(), false),
            PatchParam::OperatorIndex => (
                "Operator".to_owned(),
                format!("{} / 4", op_index + 1),
                false,
            ),
            PatchParam::Ratio => ("Ratio".to_owned(), format!("{:.2}", op.ratio), false),
            PatchParam::DetuneCents => (
                "Detune cents".to_owned(),
                format!("{:.0}", op.detune_cents),
                false,
            ),
            PatchParam::Level => ("Level".to_owned(), format!("{:.2}", op.level), false),
            PatchParam::Feedback => ("Feedback".to_owned(), format!("{:.2}", op.feedback), false),
            PatchParam::NoiseLevel => (
                "Noise level".to_owned(),
                format!("{:.2}", op.noise_level),
                false,
            ),
            PatchParam::Attack => (
                "Attack s".to_owned(),
                format!("{:.3}", op.envelope.attack),
                false,
            ),
            PatchParam::Decay => (
                "Decay s".to_owned(),
                format!("{:.3}", op.envelope.decay),
                false,
            ),
            PatchParam::Sustain => (
                "Sustain".to_owned(),
                format!("{:.2}", op.envelope.sustain),
                false,
            ),
            PatchParam::Release => (
                "Release s".to_owned(),
                format!("{:.3}", op.envelope.release),
                false,
            ),
            PatchParam::MatrixRow => (
                "Matrix row (dest)".to_owned(),
                format!("{}", self.matrix_row.min(3) + 1),
                false,
            ),
            PatchParam::MatrixCol => (
                "Matrix col (src)".to_owned(),
                format!("{}", self.matrix_col.min(3) + 1),
                false,
            ),
            PatchParam::ModWeight => {
                let r = self.matrix_row.min(3);
                let c = self.matrix_col.min(3);
                (
                    format!("Mod weight [{r}][{c}]"),
                    format!("{:.2}", self.patch.modulation[r][c]),
                    false,
                )
            }
            PatchParam::Carrier0 => (
                "Carrier 0".to_owned(),
                format!("{:.2}", self.patch.carriers[0]),
                false,
            ),
            PatchParam::Carrier1 => (
                "Carrier 1".to_owned(),
                format!("{:.2}", self.patch.carriers[1]),
                false,
            ),
            PatchParam::Carrier2 => (
                "Carrier 2".to_owned(),
                format!("{:.2}", self.patch.carriers[2]),
                false,
            ),
            PatchParam::Carrier3 => (
                "Carrier 3".to_owned(),
                format!("{:.2}", self.patch.carriers[3]),
                false,
            ),
            PatchParam::Algorithm => (
                "Algorithm".to_owned(),
                format!("{:?}", self.patch.algorithm),
                false,
            ),
            PatchParam::MasterLevel => (
                "Master level".to_owned(),
                format!("{:.2}", self.patch.master_level),
                false,
            ),
            PatchParam::VelocitySensitivity => (
                "Velocity sens".to_owned(),
                format!("{:.2}", self.patch.velocity_sensitivity),
                false,
            ),
            PatchParam::Pan => ("Pan".to_owned(), format!("{:.2}", self.patch.pan), false),
            PatchParam::DelaySend => (
                "Delay send".to_owned(),
                format!("{:.2}", self.patch.sends.delay),
                false,
            ),
            PatchParam::ReverbSend => (
                "Reverb send".to_owned(),
                format!("{:.2}", self.patch.sends.reverb),
                false,
            ),
            PatchParam::DistortionSend => (
                "Distortion send".to_owned(),
                format!("{:.2}", self.patch.sends.distortion),
                false,
            ),
            PatchParam::LfoRateHz => (
                "LFO rate Hz".to_owned(),
                format!("{:.1}", self.patch.lfo.rate_hz),
                false,
            ),
            PatchParam::LfoVibratoCents => (
                "Vibrato cents".to_owned(),
                format!("{:.0}", self.patch.lfo.vibrato_cents),
                false,
            ),
            PatchParam::LfoTremoloDepth => (
                "Tremolo depth".to_owned(),
                format!("{:.2}", self.patch.lfo.tremolo_depth),
                false,
            ),
            PatchParam::LfoDelaySeconds => (
                "LFO delay s".to_owned(),
                format!("{:.2}", self.patch.lfo.delay_seconds),
                false,
            ),
            PatchParam::PitchStartCents => (
                "Pitch start cents".to_owned(),
                format!("{:.0}", self.patch.pitch_envelope.start_cents),
                false,
            ),
            PatchParam::PitchDecaySeconds => (
                "Pitch decay s".to_owned(),
                format!("{:.3}", self.patch.pitch_envelope.decay_seconds),
                false,
            ),
            PatchParam::FrequencyHz => (
                "Test freq Hz".to_owned(),
                format!("{:.0}", self.frequency_hz),
                false,
            ),
            PatchParam::Velocity => (
                "Note velocity".to_owned(),
                format!("{:.2}", self.velocity),
                false,
            ),
            PatchParam::LibraryIndex => (
                "Library entry".to_owned(),
                format!("#{}", self.library_index + 1),
                false,
            ),
            PatchParam::LoadLibraryEntry => (
                "Load library entry".to_owned(),
                "Left/Right or L".to_owned(),
                true,
            ),
            PatchParam::SaveToLibrary => (
                "Save custom patch".to_owned(),
                "Left/Right or O".to_owned(),
                true,
            ),
            PatchParam::LiveAudition => (
                "Live audition".to_owned(),
                if self.live_audition { "ON" } else { "OFF" }.to_owned(),
                true,
            ),
        }
    }

    pub fn set_scope(&mut self, scope: PatchInspectorScope) {
        self.scope = scope;
    }

    pub fn set_operator_index(&mut self, index: usize) -> bool {
        let next = index % 4;
        if self.operator_index == next {
            return false;
        }
        self.operator_index = next;
        self.refresh_curves();
        true
    }

    pub fn set_modulation_weight(&mut self, row: usize, col: usize, value: f32) -> bool {
        if row >= 4 || col >= 4 || !value.is_finite() {
            return false;
        }
        let clamped = value.clamp(-8.0, 8.0);
        if (self.patch.modulation[row][col] - clamped).abs() < 1e-7 {
            return false;
        }
        self.patch.modulation[row][col] = clamped;
        self.refresh_curves();
        true
    }

    pub fn adjust_modulation_weight(&mut self, row: usize, col: usize, delta: f32) -> bool {
        if row >= 4 || col >= 4 || !delta.is_finite() {
            return false;
        }
        self.set_modulation_weight(row, col, self.patch.modulation[row][col] + delta)
    }

    pub fn apply_patch_param(&mut self, param: PatchParam, direction: f32) -> bool {
        if !direction.is_finite() {
            return false;
        }
        let dir = if direction >= 0.0 { 1.0 } else { -1.0 };
        let dir_i = if direction >= 0.0 { 1 } else { -1 };
        let op_index = self.operator_index.min(3);
        self.operator_index = op_index;

        match param {
            PatchParam::Scope => {
                let next = self.scope.step(dir_i);
                self.scope = next;
                return true;
            }
            PatchParam::OperatorIndex => {
                self.operator_index = (op_index as i64 + i64::from(dir_i)).rem_euclid(4) as usize;
                self.refresh_curves();
                return true;
            }
            PatchParam::MatrixRow => {
                let next =
                    (self.matrix_row.min(3) as i64 + i64::from(dir_i)).rem_euclid(4) as usize;
                let changed = next != self.matrix_row;
                self.matrix_row = next;
                return changed;
            }
            PatchParam::MatrixCol => {
                let next =
                    (self.matrix_col.min(3) as i64 + i64::from(dir_i)).rem_euclid(4) as usize;
                let changed = next != self.matrix_col;
                self.matrix_col = next;
                return changed;
            }
            PatchParam::LoadLibraryEntry
            | PatchParam::SaveToLibrary
            | PatchParam::LibraryIndex
            | PatchParam::LiveAudition => return false,
            _ => {}
        }

        let before_patch = self.patch;
        let before_freq = self.frequency_hz;
        let before_vel = self.velocity;
        match param {
            PatchParam::Ratio => adjust_clamped(
                &mut self.patch.operators[op_index].ratio,
                dir,
                0.1,
                0.01,
                32.0,
            ),
            PatchParam::DetuneCents => adjust_clamped(
                &mut self.patch.operators[op_index].detune_cents,
                dir,
                10.0,
                -1200.0,
                1200.0,
            ),
            PatchParam::Level => adjust_clamped(
                &mut self.patch.operators[op_index].level,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            PatchParam::Feedback => adjust_clamped(
                &mut self.patch.operators[op_index].feedback,
                dir,
                0.05,
                -4.0,
                4.0,
            ),
            PatchParam::NoiseLevel => adjust_clamped(
                &mut self.patch.operators[op_index].noise_level,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            PatchParam::Attack => adjust_clamped(
                &mut self.patch.operators[op_index].envelope.attack,
                dir,
                0.01,
                0.0,
                30.0,
            ),
            PatchParam::Decay => adjust_clamped(
                &mut self.patch.operators[op_index].envelope.decay,
                dir,
                0.01,
                0.0,
                30.0,
            ),
            PatchParam::Sustain => adjust_clamped(
                &mut self.patch.operators[op_index].envelope.sustain,
                dir,
                0.05,
                0.0,
                1.0,
            ),
            PatchParam::Release => adjust_clamped(
                &mut self.patch.operators[op_index].envelope.release,
                dir,
                0.01,
                0.0,
                30.0,
            ),
            PatchParam::ModWeight => {
                let r = self.matrix_row.min(3);
                let c = self.matrix_col.min(3);
                self.patch.modulation[r][c] =
                    (self.patch.modulation[r][c] + dir * 0.2).clamp(-8.0, 8.0);
            }
            PatchParam::Carrier0
            | PatchParam::Carrier1
            | PatchParam::Carrier2
            | PatchParam::Carrier3 => {
                let c = match param {
                    PatchParam::Carrier0 => 0,
                    PatchParam::Carrier1 => 1,
                    PatchParam::Carrier2 => 2,
                    _ => 3,
                };
                let old = self.patch.carriers[c];
                let next = (old + dir * 0.1).clamp(-2.0, 2.0);
                self.patch.carriers[c] = next;
                if self.patch.carriers.iter().all(|w| w.abs() < 1e-6) {
                    self.patch.carriers[c] = old;
                }
            }
            PatchParam::Algorithm => {
                let pos = ALGORITHMS
                    .iter()
                    .position(|algo| *algo == self.patch.algorithm)
                    .unwrap_or(0) as i64;
                let next = (pos + i64::from(dir_i)).rem_euclid(ALGORITHMS.len() as i64) as usize;
                self.patch.algorithm = ALGORITHMS[next];
            }
            PatchParam::MasterLevel => {
                adjust_clamped(&mut self.patch.master_level, dir, 0.05, 0.0, 1.0)
            }
            PatchParam::VelocitySensitivity => {
                adjust_clamped(&mut self.patch.velocity_sensitivity, dir, 0.25, 0.0, 8.0)
            }
            PatchParam::Pan => adjust_clamped(&mut self.patch.pan, dir, 0.1, -1.0, 1.0),
            PatchParam::DelaySend => {
                adjust_clamped(&mut self.patch.sends.delay, dir, 0.05, 0.0, 1.0)
            }
            PatchParam::ReverbSend => {
                adjust_clamped(&mut self.patch.sends.reverb, dir, 0.05, 0.0, 1.0)
            }
            PatchParam::DistortionSend => {
                adjust_clamped(&mut self.patch.sends.distortion, dir, 0.05, 0.0, 1.0)
            }
            PatchParam::LfoRateHz => {
                adjust_clamped(&mut self.patch.lfo.rate_hz, dir, 0.5, 0.0, 40.0)
            }
            PatchParam::LfoVibratoCents => {
                adjust_clamped(&mut self.patch.lfo.vibrato_cents, dir, 20.0, 0.0, 1200.0)
            }
            PatchParam::LfoTremoloDepth => {
                adjust_clamped(&mut self.patch.lfo.tremolo_depth, dir, 0.05, 0.0, 1.0)
            }
            PatchParam::LfoDelaySeconds => {
                adjust_clamped(&mut self.patch.lfo.delay_seconds, dir, 0.05, 0.0, 30.0)
            }
            PatchParam::PitchStartCents => {
                adjust_clamped(
                    &mut self.patch.pitch_envelope.start_cents,
                    dir,
                    50.0,
                    -4800.0,
                    4800.0,
                );
                if self.patch.pitch_envelope.start_cents != 0.0
                    && self.patch.pitch_envelope.decay_seconds <= 0.0
                {
                    self.patch.pitch_envelope.decay_seconds = 0.1;
                }
            }
            PatchParam::PitchDecaySeconds => {
                let min_decay = if self.patch.pitch_envelope.start_cents != 0.0 {
                    0.005
                } else {
                    0.0
                };
                adjust_clamped(
                    &mut self.patch.pitch_envelope.decay_seconds,
                    dir,
                    0.02,
                    min_decay,
                    30.0,
                );
            }
            PatchParam::FrequencyHz => {
                adjust_clamped(&mut self.frequency_hz, dir, 20.0, 40.0, 4000.0);
            }
            PatchParam::Velocity => {
                adjust_clamped(&mut self.velocity, dir, 0.05, 0.05, 1.0);
            }
            PatchParam::Scope
            | PatchParam::OperatorIndex
            | PatchParam::MatrixRow
            | PatchParam::MatrixCol
            | PatchParam::LibraryIndex
            | PatchParam::LoadLibraryEntry
            | PatchParam::SaveToLibrary
            | PatchParam::LiveAudition => {}
        }

        let changed = self.patch != before_patch
            || self.frequency_hz != before_freq
            || self.velocity != before_vel;
        if changed {
            self.refresh_curves();
        }
        changed
    }

    pub fn patch_validation_errors(&self) -> Vec<String> {
        self.patch
            .validate()
            .err()
            .map(|errs| errs.into_iter().map(|e| e.to_string()).collect())
            .unwrap_or_default()
    }

    pub fn refresh_curves(&mut self) {
        self.adsr_points =
            compute_adsr_points(self.patch.operators[self.operator_index.min(3)].envelope);
        self.modulation_points = compute_modulation_points(&self.patch);
        self.signal_envelope_points =
            compute_signal_envelope_points(&self.patch, self.frequency_hz, self.velocity);
    }

    pub fn patch_json(&self) -> Result<String, String> {
        let preferred = PatchResource::new(&self.current_patch_id, self.patch);
        let id = if preferred.validate().is_ok() {
            self.current_patch_id.clone()
        } else {
            DEFAULT_FALLBACK_PATCH_ID.to_owned()
        };
        let resource = PatchResource::new(id, self.patch);
        resource
            .validate()
            .map_err(|errs| format_resource_errors(&errs))?;
        serde_json::to_string_pretty(&resource).map_err(|error| error.to_string())
    }

    pub fn load_patch_from_json(&mut self, text: &str) -> Result<(), String> {
        let resource =
            PatchResource::from_json(text).map_err(|errs| format_resource_errors(&errs))?;
        self.patch = resource.patch;
        self.current_patch_id = resource.id;
        self.refresh_curves();
        Ok(())
    }

    pub fn save_patch_json_to(&self, path: impl AsRef<Path>) -> Result<PathBuf, String> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let json = self.patch_json()?;
        fs::write(&path, json).map_err(|error| error.to_string())?;
        Ok(path)
    }

    pub fn load_patch_json_from(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        self.load_patch_from_json(&text)
    }

    pub fn default_patch_json_path(&self) -> PathBuf {
        PathBuf::from("target")
            .join("audio-diagnostics")
            .join("editor")
            .join("patches")
            .join(format!("{}.json", self.current_patch_id))
    }

    pub fn apply_from_library(
        &mut self,
        library: &PatchLibrary,
        index: usize,
    ) -> Result<(), String> {
        let resource = library
            .entry(index)
            .ok_or_else(|| format!("library index {index} out of bounds"))?;
        self.patch = resource.patch;
        self.current_patch_id = resource.id.clone();
        self.library_index = index;
        self.refresh_curves();
        Ok(())
    }
}

fn adjust_clamped(value: &mut f32, dir: f32, step: f32, min: f32, max: f32) {
    let base = if value.is_finite() { *value } else { min };
    *value = (base + dir * step).clamp(min, max);
}

/// Linear `Envelope` shape from the engine: attack rises at `1/attack` per second,
/// decay falls at `1/decay` per second until sustain, release falls at `1/release`.
pub fn adsr_level_at(env: Adsr, note_off_time: f32, t: f32) -> f32 {
    let sustain = env.sustain.clamp(0.0, 1.0);
    let attack = env.attack.max(0.0);
    let decay = env.decay.max(0.0);
    let release = env.release.max(0.0);
    let value = if t < attack {
        t / attack.max(1e-6)
    } else if t < note_off_time {
        if decay > 0.0 {
            (1.0 - (t - attack) / decay).max(sustain)
        } else {
            sustain
        }
    } else if release > 0.0 && t - note_off_time <= sustain * release {
        (sustain - (t - note_off_time) / release).max(0.0)
    } else {
        0.0
    };
    value.clamp(0.0, 1.0)
}

pub fn adsr_note_off_time(env: Adsr) -> f32 {
    let sustain = env.sustain.clamp(0.0, 1.0);
    let attack = env.attack.max(0.0);
    let decay = env.decay.max(0.0);
    attack + decay * (1.0 - sustain) + 0.4
}

pub fn compute_adsr_points(env: Adsr) -> Vec<(f32, f32)> {
    let note_off = adsr_note_off_time(env);
    let release_span = env.release.max(0.0) * env.sustain.clamp(0.0, 1.0);
    let total = (note_off + release_span + 0.02).max(0.05);
    let sustain = env.sustain.clamp(0.0, 1.0);
    let attack = env.attack.max(0.0);
    let decay = env.decay.max(0.0);
    let mut times: Vec<f32> = (0..=180).map(|i| total * i as f32 / 180.0).collect();
    times.extend([
        0.0,
        attack,
        attack + decay * (1.0 - sustain),
        note_off,
        note_off + release_span,
        total,
    ]);
    times.retain(|t| t.is_finite() && *t >= 0.0);
    times.sort_by(f32::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
    times.truncate(PATCH_ADSR_MAX_POINTS);
    times
        .into_iter()
        .map(|t| (t, adsr_level_at(env, note_off, t)))
        .collect()
}

pub fn compute_modulation_points(patch: &FmPatch) -> Vec<(f32, f32)> {
    let lfo = patch.lfo;
    let pe = patch.pitch_envelope;
    (0..PATCH_MOD_POINTS)
        .map(|i| {
            let t = PATCH_MOD_TIME_SECONDS * i as f32 / (PATCH_MOD_POINTS - 1) as f32;
            let lfo_env = if lfo.rate_hz <= 0.0 || t < lfo.delay_seconds {
                0.0
            } else {
                ((t - lfo.delay_seconds) / 0.02).clamp(0.0, 1.0)
            };
            let wave = if lfo_env > 0.0 {
                (TAU * lfo.rate_hz * t).sin()
            } else {
                0.0
            };
            let pitch_cents = if pe.decay_seconds <= 0.0 || t >= pe.decay_seconds {
                0.0
            } else {
                pe.start_cents * (1.0 - t / pe.decay_seconds)
            };
            let cents = pitch_cents + lfo.vibrato_cents * lfo_env * wave;
            (t, if cents.is_finite() { cents } else { 0.0 })
        })
        .collect()
}

pub fn compute_signal_envelope_points(
    patch: &FmPatch,
    frequency_hz: f32,
    velocity: f32,
) -> Vec<(f32, f32)> {
    let mut synth = Box::new(FmSynth::new(8, PATCH_SIGNAL_SAMPLE_RATE));
    let id = synth.note_on_role(*patch, frequency_hz, velocity, VoiceKind::Music);
    let note_off_sample = (PATCH_SIGNAL_SAMPLES as f32 * 0.6) as usize;
    let mut samples = vec![0.0_f32; PATCH_SIGNAL_RMS_WINDOW];
    let windows = PATCH_SIGNAL_SAMPLES / PATCH_SIGNAL_RMS_WINDOW;
    let mut out = Vec::with_capacity(windows);
    for w in 0..windows {
        if w * PATCH_SIGNAL_RMS_WINDOW == note_off_sample {
            synth.note_off(id);
        }
        synth.render(&mut samples);
        let rms = rms_level(&samples);
        let t =
            ((w as f32 + 0.5) * PATCH_SIGNAL_RMS_WINDOW as f32) / PATCH_SIGNAL_SAMPLE_RATE as f32;
        out.push((t, if rms.is_finite() { rms } else { 0.0 }));
    }
    out
}

pub fn patch_graph_frame_rects(panel_rect: (f32, f32, f32, f32)) -> [UiRect; 3] {
    let (x0, y0, x1, y1) = panel_rect;
    let left_w = (x1 - x0) * 0.35;
    let gx0 = x0 + left_w + 0.24;
    let gx1 = x1;
    let gap = 0.14;
    let h = ((y1 - y0) - 2.0 * gap) / 3.0;
    [
        UiRect::new(VectorPoint::new(gx0, y1 - h), VectorPoint::new(gx1, y1)),
        UiRect::new(
            VectorPoint::new(gx0, y1 - 2.0 * h - gap),
            VectorPoint::new(gx1, y1 - h - gap),
        ),
        UiRect::new(VectorPoint::new(gx0, y0), VectorPoint::new(gx1, y0 + h)),
    ]
}

pub fn draw_modulation_matrix(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rect: UiRect,
    state: &EditorState,
) {
    let inspector = &state.inspector;
    fill_rect(
        scene,
        rect.min.x,
        rect.min.y,
        rect.max.x,
        rect.max.y,
        Color::rgba(0.04, 0.06, 0.1, 1.0),
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(rect.min.x + 0.18, rect.max.y - 0.34),
        0.2,
        rect.max.x - rect.min.x - 0.36,
        Color::rgba(0.45, 0.92, 0.85, 1.0),
        "Modulation matrix: click/drag sets -8..+8",
    );
    let cell_w = (rect.max.x - rect.min.x - 0.36) / 4.0;
    let cell_h = (rect.max.y - rect.min.y - 0.78) / 4.0;
    for row in 0..4 {
        for col in 0..4 {
            let x0 = rect.min.x + 0.18 + col as f32 * cell_w;
            let y1 = rect.max.y - 0.6 - row as f32 * cell_h;
            let x1 = x0 + cell_w - 0.05;
            let y0 = y1 - cell_h + 0.05;
            let weight = inspector.patch.modulation[row][col];
            let intensity = (weight.abs() / 8.0).clamp(0.05, 1.0);
            let color = if weight >= 0.0 {
                Color::rgba(0.12, 0.65 * intensity, 0.72 * intensity, 1.0)
            } else {
                Color::rgba(0.85 * intensity, 0.32 * intensity, 0.24 * intensity, 1.0)
            };
            fill_rect(scene, x0, y0, x1, y1, color);
            if (inspector.matrix_row == row && inspector.matrix_col == col)
                || state.hovered_matrix_cell == Some((row, col))
            {
                stroke_rect(
                    scene,
                    x0,
                    y0,
                    x1,
                    y1,
                    Color::rgba(0.72, 0.98, 0.9, 1.0),
                    0.025,
                );
            }
            draw_fitted_text(
                font,
                scene,
                VectorPoint::new(x0 + 0.06, y0 + cell_h * 0.4),
                0.16,
                cell_w - 0.12,
                Color::rgba(0.92, 0.95, 0.98, 1.0),
                &format!("{}/{}\n{weight:.1}", row + 1, col + 1),
            );
        }
    }
}

pub fn draw_patch_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    state: &EditorState,
    rect: (f32, f32, f32, f32),
) {
    let (x0, y0, x1, y1) = rect;
    let inspector = &state.inspector;
    let left_w = (x1 - x0) * 0.35;
    let px1 = x0 + left_w;
    fill_rect(scene, x0, y0, px1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
    stroke_rect(
        scene,
        x0,
        y0,
        px1,
        y1,
        Color::rgba(0.22, 0.32, 0.44, 1.0),
        0.02,
    );

    let rows = inspector.param_rows();
    let selected = state.selected_row.min(rows.len().saturating_sub(1));
    let start_row = param_scroll_start(selected, rows.len(), MAX_PATCH_PARAM_ROWS_VISIBLE);
    let end_row = (start_row + MAX_PATCH_PARAM_ROWS_VISIBLE).min(rows.len());

    let header = format!(
        "{}  Row {}/{} ({}-{})",
        inspector.scope.title(),
        selected + 1,
        rows.len(),
        start_row + 1,
        end_row
    );
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.2, y1 - 0.44),
        0.24,
        left_w - 0.35,
        Color::rgba(0.45, 0.92, 0.85, 1.0),
        &header,
    );

    let errors = inspector.patch_validation_errors();
    let (status_text, status_color) = if errors.is_empty() {
        (
            format!(
                "Patch valid | Op {} id {}",
                inspector.operator_index + 1,
                inspector.current_patch_id
            ),
            Color::rgba(0.45, 0.92, 0.55, 1.0),
        )
    } else {
        (
            format!("Invalid: {}", errors[0]),
            Color::rgba(0.98, 0.45, 0.4, 1.0),
        )
    };
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.2, y1 - 0.8),
        0.19,
        left_w - 0.35,
        status_color,
        &status_text,
    );

    let label_x = x0 + 0.2;
    let value_x = x0 + 3.4;
    let label_w = (value_x - label_x) - 0.25;
    let value_w = (px1 - 0.18) - value_x;
    let mut y = y1 - 1.3;
    let row_step = 0.57;
    for (offset, param) in rows[start_row..end_row].iter().enumerate() {
        let row = start_row + offset;
        let (label, value, _) = if *param == PatchParam::LibraryIndex {
            let idx = inspector
                .library_index
                .min(state.patch_library.len().saturating_sub(1));
            let id = state
                .patch_library
                .entry(idx)
                .map(|entry| entry.id.as_str())
                .unwrap_or("none");
            (
                format!(
                    "Library [{}/{}]",
                    inspector.library_index + 1,
                    state.patch_library.len()
                ),
                id.to_owned(),
                false,
            )
        } else {
            inspector.param_label_value(*param)
        };
        if row == selected || state.hovered_parameter_row == Some(row) {
            fill_rect(
                scene,
                x0 + 0.1,
                y - 0.14,
                px1 - 0.1,
                y + 0.38,
                Color::rgba(0.16, 0.24, 0.34, 1.0),
            );
        }
        let label_color = if row == selected {
            Color::rgba(0.45, 0.92, 0.85, 1.0)
        } else {
            Color::rgba(0.85, 0.88, 0.92, 1.0)
        };
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(label_x, y + 0.08),
            0.22,
            label_w.max(0.4),
            label_color,
            &label,
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(value_x, y + 0.08),
            0.22,
            value_w.max(0.4),
            Color::rgba(0.95, 0.82, 0.52, 1.0),
            &value,
        );
        y -= row_step;
    }

    let frames = patch_graph_frame_rects(rect);

    if inspector.scope == PatchInspectorScope::Matrix {
        draw_modulation_matrix(font, scene, frames[0], state);
    } else {
        let adsr_max_t = inspector
            .adsr_points
            .last()
            .map(|p| p.0)
            .unwrap_or(0.5)
            .max(0.05);
        let adsr_legend = [AudioLegendItem::new("ADSR", VIZ_CYAN)];
        let adsr_area: PlotArea = draw_audio_frame(
            font,
            scene,
            frames[0],
            AudioAxesSpec {
                title: "ADSR",
                x_range: (0.0, adsr_max_t),
                x_unit: "s",
                y_range: (0.0, 1.05),
                y_unit: "lvl",
                legend: &adsr_legend,
            },
        );
        adsr_area.draw_polyline(scene, &inspector.adsr_points, VIZ_CYAN, 0.032, 512);
    }

    let mut m_min = 0.0_f32;
    let mut m_max = 0.0_f32;
    for &(_, y) in &inspector.modulation_points {
        m_min = m_min.min(y);
        m_max = m_max.max(y);
    }
    if m_max - m_min < 4.0 {
        let mid = (m_min + m_max) * 0.5;
        m_min = mid - 2.0;
        m_max = mid + 2.0;
    } else {
        let pad = (m_max - m_min) * 0.08;
        m_min -= pad;
        m_max += pad;
    }
    let mod_legend = [AudioLegendItem::new("Pitch+LFO", VIZ_AMBER)];
    let mod_area = draw_audio_frame(
        font,
        scene,
        frames[1],
        AudioAxesSpec {
            title: "Mod cents",
            x_range: (0.0, PATCH_MOD_TIME_SECONDS),
            x_unit: "s",
            y_range: (m_min, m_max),
            y_unit: "cents",
            legend: &mod_legend,
        },
    );
    if m_min <= 0.0 && m_max >= 0.0 {
        mod_area.draw_horizontal_marker(scene, 0.0, VIZ_GRID, 0.012);
    }
    mod_area.draw_polyline(scene, &inspector.modulation_points, VIZ_AMBER, 0.03, 512);

    let rms_max = inspector
        .signal_envelope_points
        .iter()
        .fold(0.0_f32, |acc, p| acc.max(p.1));
    let sig_legend = [AudioLegendItem::new("RMS", VIZ_GREEN)];
    let sig_area = draw_audio_frame(
        font,
        scene,
        frames[2],
        AudioAxesSpec {
            title: "Patch RMS",
            x_range: (0.0, PATCH_SIGNAL_SECONDS),
            x_unit: "s",
            y_range: (0.0, (rms_max * 1.15).max(0.05)),
            y_unit: "rms",
            legend: &sig_legend,
        },
    );
    sig_area.draw_polyline(
        scene,
        &inspector.signal_envelope_points,
        VIZ_GREEN,
        0.028,
        512,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditorAction, EditorApp, EditorPanel};
    use syringa_p::audio::FmStereoMix;
    use syringa_p::audio::analysis::rms_level;
    use syringa_p::graphics::vector::{Camera2, VectorMesh};
    use syringa_p::input::Input;

    fn l2_diff(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y) * (x - y))
            .sum::<f32>()
            .sqrt()
    }

    fn render_mono(patch: FmPatch, freq: f32, vel: f32, samples: usize, off_at: usize) -> Vec<f32> {
        let mut synth = Box::new(FmSynth::new(8, 48_000));
        let id = synth.note_on_role(patch, freq, vel, VoiceKind::Music);
        let mut out = vec![0.0_f32; samples];
        let gate = off_at.min(samples.saturating_sub(1));
        synth.render(&mut out[..gate]);
        synth.note_off(id);
        synth.render(&mut out[gate..]);
        out
    }

    fn patch_differs(a: &[f32], b: &[f32]) -> bool {
        l2_diff(a, b) > 0.5
            && a.iter()
                .zip(b.iter())
                .filter(|(x, y)| (*x - *y).abs() > 1e-3)
                .count()
                > 100
    }

    #[test]
    fn operator_fields_editable_for_all_four_operators_via_rows_and_params() {
        let mut state = EditorState {
            panel: EditorPanel::Patches,
            ..Default::default()
        };
        state.inspector.scope = PatchInspectorScope::Operators;

        for op in 0..4 {
            state.inspector.operator_index = op;
            state.inspector.refresh_curves();
            let rows = state.inspector.param_rows();
            for param in PatchParam::OPERATOR_FIELDS {
                let row = rows
                    .iter()
                    .position(|p| *p == param)
                    .expect("operator param row present");
                let before = state.inspector.patch;
                state.selected_row = row;
                assert_eq!(
                    state.handle_action(EditorAction::Increase),
                    crate::EditorCommand::None
                );
                let after = state.inspector.patch;
                assert_ne!(
                    before, after,
                    "op {op} param {param:?} unchanged via UI row"
                );
                assert!(after.validate().is_ok(), "op {op} param {param:?} invalid");

                let via_param_before = state.inspector.patch;
                assert!(state.inspector.apply_patch_param(param, -1.0));
                assert_ne!(
                    state.inspector.patch, via_param_before,
                    "{param:?} via apply_patch_param"
                );
                assert!(state.inspector.patch.validate().is_ok());
            }
        }
        assert_eq!(state.inspector.patch.operators.len(), 4);
    }

    #[test]
    fn global_matrix_and_library_params_editable_and_valid() {
        let mut state = EditorState {
            panel: EditorPanel::Patches,
            ..Default::default()
        };
        state.inspector.scope = PatchInspectorScope::Global;
        state.inspector.patch = FmPatch::simple();

        let rows = state.inspector.param_rows();
        assert!(rows.contains(&PatchParam::Algorithm));
        for param in [
            PatchParam::MasterLevel,
            PatchParam::VelocitySensitivity,
            PatchParam::Pan,
            PatchParam::DelaySend,
            PatchParam::ReverbSend,
            PatchParam::DistortionSend,
            PatchParam::LfoRateHz,
            PatchParam::LfoVibratoCents,
            PatchParam::LfoTremoloDepth,
            PatchParam::LfoDelaySeconds,
            PatchParam::PitchStartCents,
            PatchParam::PitchDecaySeconds,
            PatchParam::FrequencyHz,
            PatchParam::Velocity,
        ] {
            state.selected_row = rows.iter().position(|p| *p == param).unwrap();
            let before_patch = state.inspector.patch;
            let before_freq = state.frequency_hz;
            let before_vel = state.velocity;
            state.handle_action(EditorAction::Increase);
            assert!(
                state.inspector.patch != before_patch
                    || state.frequency_hz != before_freq
                    || state.velocity != before_vel,
                "global param {param:?} did not change"
            );
            assert!(
                state.inspector.patch.validate().is_ok(),
                "{param:?} invalid"
            );
            assert!((state.frequency_hz - state.inspector.frequency_hz).abs() < 1e-4);
            assert!((state.velocity - state.inspector.velocity).abs() < 1e-4);
        }

        let mut seen_algos = Vec::new();
        for _ in 0..4 {
            seen_algos.push(state.inspector.patch.algorithm);
            state
                .inspector
                .apply_patch_param(PatchParam::Algorithm, 1.0);
        }
        assert_eq!(seen_algos.len(), 4);
        assert!(seen_algos.contains(&FmAlgorithm::Cascade));
        assert!(seen_algos.contains(&FmAlgorithm::Parallel));
        assert!(seen_algos.contains(&FmAlgorithm::Split));
        assert!(seen_algos.contains(&FmAlgorithm::Matrix));

        state.inspector.scope = PatchInspectorScope::Matrix;
        let mrows = state.inspector.param_rows();
        state.selected_row = mrows
            .iter()
            .position(|p| *p == PatchParam::MatrixRow)
            .unwrap();
        let mr0 = state.inspector.matrix_row;
        state.handle_action(EditorAction::Increase);
        assert_ne!(state.inspector.matrix_row, mr0);
        state.selected_row = mrows
            .iter()
            .position(|p| *p == PatchParam::MatrixCol)
            .unwrap();
        let mc0 = state.inspector.matrix_col;
        state.handle_action(EditorAction::Increase);
        assert_ne!(state.inspector.matrix_col, mc0);
        for r in 0..4 {
            for c in 0..4 {
                assert!(
                    state
                        .inspector
                        .set_modulation_weight(r, c, 0.5 + r as f32 * 0.1)
                );
                state.inspector.matrix_row = r;
                state.inspector.matrix_col = c;
                state.selected_row = mrows
                    .iter()
                    .position(|p| *p == PatchParam::ModWeight)
                    .unwrap();
                state.handle_action(EditorAction::Increase);
                assert!(
                    (state.inspector.patch.modulation[r][c] - (0.7 + r as f32 * 0.1)).abs() < 1e-5
                );
            }
        }
        for (idx, param) in [
            PatchParam::Carrier0,
            PatchParam::Carrier1,
            PatchParam::Carrier2,
            PatchParam::Carrier3,
        ]
        .iter()
        .enumerate()
        {
            state.selected_row = mrows.iter().position(|p| *p == *param).unwrap();
            let before = state.inspector.patch.carriers[idx];
            state.handle_action(EditorAction::Increase);
            assert_ne!(state.inspector.patch.carriers[idx], before);
        }
        assert!(state.inspector.patch.validate().is_ok());

        // Invalid external values surface validation errors without panic.
        state.inspector.patch.master_level = 5.0;
        assert!(!state.patch_validation_errors().is_empty());
        state.inspector.patch = FmPatch::simple();
    }

    #[test]
    fn patch_parameters_change_real_synth_audio_pan_and_sends() {
        let mut base = FmPreset::Lead.patch();
        base.lfo.vibrato_cents = 0.0;
        base.lfo.tremolo_depth = 0.0;

        // ratio
        let mut p = base;
        p.operators[0].ratio += 0.5;
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 8_000, 7_000),
            &render_mono(p, 330.0, 0.8, 8_000, 7_000)
        ));

        // level
        let mut p = base;
        p.operators[0].level = (base.operators[0].level * 0.5).max(0.1);
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 8_000, 7_000),
            &render_mono(p, 330.0, 0.8, 8_000, 7_000)
        ));

        // attack (early window)
        let mut slow = base;
        slow.operators[0].envelope.attack = 0.35;
        let a_fast = render_mono(base, 330.0, 0.8, 12_000, 11_000);
        let a_slow = render_mono(slow, 330.0, 0.8, 12_000, 11_000);
        assert!(patch_differs(&a_fast[..3_000], &a_slow[..3_000]));

        // release (tail window after note_off at 0.1s)
        let mut fast_rel = base;
        fast_rel.operators[0].envelope.release = 0.01;
        let mut slow_rel = base;
        slow_rel.operators[0].envelope.release = 0.4;
        let r_fast = render_mono(fast_rel, 330.0, 0.8, 16_000, 4_800);
        let r_slow = render_mono(slow_rel, 330.0, 0.8, 16_000, 4_800);
        assert!(patch_differs(&r_fast[7_000..], &r_slow[7_000..]));

        // algorithm on rich patch
        let mut alg_b = base;
        alg_b.algorithm = FmAlgorithm::Parallel;
        let mut alg_a = base;
        alg_a.algorithm = FmAlgorithm::Cascade;
        assert!(patch_differs(
            &render_mono(alg_a, 330.0, 0.8, 8_000, 7_000),
            &render_mono(alg_b, 330.0, 0.8, 8_000, 7_000)
        ));

        // matrix modulation weight with algorithm = Matrix
        let mut mx_a = base;
        mx_a.algorithm = FmAlgorithm::Matrix;
        mx_a.modulation = [[0.0; 4]; 4];
        mx_a.carriers = [1.0, 0.0, 0.0, 0.0];
        mx_a.operators[1].level = 1.0;
        mx_a.modulation[0][1] = 0.3;
        let mut mx_b = mx_a;
        mx_b.modulation[0][1] = 2.8;
        assert!(patch_differs(
            &render_mono(mx_a, 330.0, 0.8, 8_000, 7_000),
            &render_mono(mx_b, 330.0, 0.8, 8_000, 7_000)
        ));

        // feedback on modulator in Matrix algorithm
        let mut fb_a = mx_a;
        fb_a.operators[1].feedback = 0.0;
        let mut fb_b = mx_a;
        fb_b.operators[1].feedback = 2.2;
        assert!(patch_differs(
            &render_mono(fb_a, 330.0, 0.8, 8_000, 7_000),
            &render_mono(fb_b, 330.0, 0.8, 8_000, 7_000)
        ));

        // noise level
        let mut noise = base;
        noise.operators[0].noise_level = 0.85;
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 8_000, 7_000),
            &render_mono(noise, 330.0, 0.8, 8_000, 7_000)
        ));

        // detune
        let mut det = base;
        det.operators[0].detune_cents = 80.0;
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 8_000, 7_000),
            &render_mono(det, 330.0, 0.8, 8_000, 7_000)
        ));

        // pitch envelope sweep in early samples
        let mut pe = base;
        pe.pitch_envelope.start_cents = 1200.0;
        pe.pitch_envelope.decay_seconds = 0.25;
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 8_000, 7_000)[1_000..6_000],
            &render_mono(pe, 330.0, 0.8, 8_000, 7_000)[1_000..6_000]
        ));

        // vibrato in late window t > 0.25s
        let mut vib = base;
        vib.lfo.vibrato_cents = 180.0;
        vib.lfo.rate_hz = 6.0;
        vib.lfo.delay_seconds = 0.05;
        assert!(patch_differs(
            &render_mono(base, 330.0, 0.8, 21_600, 20_000)[12_000..],
            &render_mono(vib, 330.0, 0.8, 21_600, 20_000)[12_000..]
        ));

        // velocity sensitivity at velocity 0.3
        let mut vs_a = base;
        vs_a.velocity_sensitivity = 0.5;
        let mut vs_b = base;
        vs_b.velocity_sensitivity = 3.5;
        assert!(patch_differs(
            &render_mono(vs_a, 330.0, 0.3, 8_000, 7_000),
            &render_mono(vs_b, 330.0, 0.3, 8_000, 7_000)
        ));

        // pan stereo balance via render_stereo
        let mut left_patch = base;
        left_patch.pan = -0.8;
        let mut right_patch = base;
        right_patch.pan = 0.8;
        let mut synth_l = Box::new(FmSynth::new(8, 48_000));
        synth_l.note_on_role(left_patch, 330.0, 0.8, VoiceKind::Music);
        let mut l_l = vec![0.0_f32; 8_000];
        let mut r_l = vec![0.0_f32; 8_000];
        synth_l.render_stereo(&mut l_l, &mut r_l);
        assert!(rms_level(&l_l) > rms_level(&r_l) * 1.5);

        let mut synth_r = Box::new(FmSynth::new(8, 48_000));
        synth_r.note_on_role(right_patch, 330.0, 0.8, VoiceKind::Music);
        let mut l_r = vec![0.0_f32; 8_000];
        let mut r_r = vec![0.0_f32; 8_000];
        synth_r.render_stereo(&mut l_r, &mut r_r);
        assert!(rms_level(&r_r) > rms_level(&l_r) * 1.5);

        // sends via mix_stereo
        let mut low_send = base;
        low_send.sends.delay = 0.05;
        low_send.sends.reverb = 0.05;
        low_send.sends.distortion = 0.05;
        let mut high_send = base;
        high_send.sends.delay = 0.85;
        high_send.sends.reverb = 0.75;
        high_send.sends.distortion = 0.65;
        let mix = |patch: FmPatch| -> [Vec<f32>; 5] {
            let mut synth = Box::new(FmSynth::new(8, 48_000));
            synth.note_on_role(patch, 330.0, 0.8, VoiceKind::Music);
            let n = 8_000;
            let (mut l, mut r, mut d, mut rev, mut dist) = (
                vec![0.0_f32; n],
                vec![0.0_f32; n],
                vec![0.0_f32; n],
                vec![0.0_f32; n],
                vec![0.0_f32; n],
            );
            synth.mix_stereo(&mut FmStereoMix {
                left: &mut l,
                right: &mut r,
                delay: &mut d,
                reverb: &mut rev,
                distortion: &mut dist,
            });
            [l, r, d, rev, dist]
        };
        let low = mix(low_send);
        let high = mix(high_send);
        for bus in 2..5 {
            assert!(
                rms_level(&high[bus]) > rms_level(&low[bus]) * 2.0,
                "send bus {bus} energy ratio too low"
            );
            assert!(rms_level(&high[bus]) > 0.01);
        }
    }

    #[test]
    fn curves_cached_and_respond_to_patch_edits_and_engine_graphs_draw() {
        let mut inspector = PatchInspector::new();
        assert!(!inspector.adsr_points.is_empty());
        assert!(!inspector.modulation_points.is_empty());
        assert!(!inspector.signal_envelope_points.is_empty());
        for curve in [
            &inspector.adsr_points,
            &inspector.modulation_points,
            &inspector.signal_envelope_points,
        ] {
            let mut prev_t = -1.0_f32;
            for &(t, v) in curve {
                assert!(t.is_finite() && v.is_finite());
                assert!(t >= 0.0 && t >= prev_t);
                prev_t = t;
            }
        }

        let adsr0 = inspector.adsr_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::Attack, 1.0));
        assert_ne!(inspector.adsr_points, adsr0);
        let adsr1 = inspector.adsr_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::Release, 1.0));
        assert_ne!(inspector.adsr_points, adsr1);
        let adsr2 = inspector.adsr_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::Sustain, 1.0));
        assert_ne!(inspector.adsr_points, adsr2);

        inspector.patch.lfo.vibrato_cents = 0.0;
        inspector.patch.lfo.rate_hz = 5.0;
        inspector.patch.lfo.delay_seconds = 0.05;
        inspector.refresh_curves();
        let mod0 = inspector.modulation_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::LfoVibratoCents, 1.0));
        assert_ne!(inspector.modulation_points, mod0);
        let mod1 = inspector.modulation_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::LfoRateHz, 1.0));
        assert_ne!(inspector.modulation_points, mod1);

        let sig0 = inspector.signal_envelope_points.clone();
        assert!(inspector.apply_patch_param(PatchParam::Ratio, 1.0));
        assert_ne!(inspector.signal_envelope_points, sig0);

        // Engine-drawn graph frames have valid plot rects and map points inside.
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        for scope in PatchInspectorScope::ALL {
            app.state.inspector.scope = scope;
            let panel_rect = (-10.3_f32, -4.95_f32, 10.3_f32, 3.95_f32);
            let frames = patch_graph_frame_rects(panel_rect);
            let mut scene = Scene::new(
                Color::rgba(0.0, 0.0, 0.0, 1.0),
                Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(1280.0, 720.0),
                    world_height: 12.0,
                },
            );
            crate::patch_lab::draw_patch_panel(&font, &mut scene, &app.state, panel_rect);
            assert!(scene.commands.len() > 40);
            let mesh: VectorMesh = scene.tessellate().unwrap();
            assert!(mesh.vertices.len() > 500);
            assert!(
                mesh.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite()))
            );
            for fr in frames {
                let area = draw_audio_frame(
                    &font,
                    &mut Scene::new(
                        Color::rgba(0.0, 0.0, 0.0, 1.0),
                        Camera2 {
                            center: VectorPoint::default(),
                            viewport: VectorPoint::new(1280.0, 720.0),
                            world_height: 12.0,
                        },
                    ),
                    fr,
                    AudioAxesSpec {
                        title: "t",
                        x_range: (0.0, 1.0),
                        x_unit: "s",
                        y_range: (0.0, 1.0),
                        y_unit: "u",
                        legend: &[],
                    },
                );
                assert!(area.rect.min.y < area.rect.max.y);
                assert!(area.rect.min.x < area.rect.max.x);
                let p = area.map_point(0.5, 0.5);
                assert!(p.x >= area.rect.min.x && p.x <= area.rect.max.x);
                assert!(p.y >= area.rect.min.y && p.y <= area.rect.max.y);
            }
        }
    }

    #[test]
    fn library_presets_builtins_upsert_catalog_and_track_assignment() {
        let lib = PatchLibrary::new();
        assert!(validate_patch_catalog(lib.catalog()).is_ok());
        for builtin in builtin_patch_resources() {
            assert!(lib.catalog().iter().any(|e| e.id == builtin.id));
        }
        for preset in FmPreset::ALL {
            assert!(
                lib.catalog().iter().any(|e| e.patch == preset.patch()),
                "missing preset patch {preset:?}"
            );
        }

        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        // Load all 14 presets from library entries into inspector.
        for preset in FmPreset::ALL {
            let idx = app
                .state
                .patch_library
                .catalog()
                .iter()
                .position(|e| e.patch == preset.patch())
                .unwrap();
            assert!(app.state.load_library_entry(idx).unwrap());
            assert_eq!(app.state.inspector.patch, preset.patch());
            assert!(app.state.inspector.patch.validate().is_ok());
        }

        // Load via library_index row and L key / action.
        app.state.patch_library = PatchLibrary::new();
        let target_idx = app.state.patch_library.len() - 1;
        app.state.inspector.library_index = target_idx;
        assert!(!app.handle_action(EditorAction::LoadLibraryEntry).unwrap());
        assert_eq!(
            app.state.inspector.patch,
            app.state.patch_library.entry(target_idx).unwrap().patch
        );

        // save_custom upsert for user id and save_patch_as unique suffix.
        let mut custom = FmPatch::simple();
        custom.master_level = 0.5;
        let i1 = app
            .state
            .patch_library
            .save_custom("editor.user_custom", custom)
            .unwrap();
        let i2 = app
            .state
            .patch_library
            .save_custom("editor.user_custom", custom)
            .unwrap();
        assert_eq!(i1, i2);
        custom.master_level = 0.6;
        let i3 = app
            .state
            .patch_library
            .save_custom("editor.user_custom", custom)
            .unwrap();
        assert_eq!(i1, i3);
        assert_eq!(app.state.patch_library.entry(i3).unwrap().patch, custom);
        assert!(
            app.state
                .patch_library
                .save_custom("patch.bass", custom)
                .is_err()
        );

        let j1 = app
            .state
            .patch_library
            .save_patch_as(custom, "editor.dup_test")
            .unwrap();
        let j2 = app
            .state
            .patch_library
            .save_patch_as(custom, "editor.dup_test")
            .unwrap();
        assert_ne!(j1, j2);
        assert_ne!(
            app.state.patch_library.entry(j1).unwrap().id,
            app.state.patch_library.entry(j2).unwrap().id
        );
        assert!(validate_patch_catalog(app.state.patch_library.catalog()).is_ok());

        // Save/Load actions on Library scope rows.
        app.state.inspector.scope = PatchInspectorScope::Library;
        app.state.inspector.patch = custom;
        let lib_len_before = app.state.patch_library.len();
        app.state.selected_row = 3; // Save custom patch row
        app.handle_action(EditorAction::Increase).unwrap();
        assert!(app.state.patch_library.len() > lib_len_before);
        assert!(validate_patch_catalog(app.state.patch_library.catalog()).is_ok());

        // Assign to track 2 -> appears in project track and patch slots.
        app.state.inspector.patch = custom;
        assert!(app.state.assign_inspector_patch_to_track(2).unwrap());
        assert_eq!(app.state.project.tracks[2].patch, custom);
        assert!(!app.state.project.tracks[2].patch_id.is_empty());
        let slots = app.state.project.build_patch_slots();
        assert!(slots.contains(&custom));
        let score = app.state.project.build_pattern_score(0, true).unwrap();
        assert!(
            score
                .tracks
                .iter()
                .any(|t| t.channel == app.state.project.tracks[2].channel)
        );
    }

    #[test]
    fn json_roundtrip_file_io_and_invalid_json_preserves_patch() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        app.state.inspector.patch = FmPreset::Brass.patch();
        app.state.inspector.current_patch_id = "editor.roundtrip_test".to_owned();

        let json = app.state.patch_json().unwrap();
        assert!(json.contains("\"schema_version\": 1"));
        let parsed = PatchResource::from_json(&json).unwrap();
        assert_eq!(parsed.patch, app.state.inspector.patch);
        assert_eq!(parsed.id, "editor.roundtrip_test");

        let dir = std::env::temp_dir().join("syringa_editor_patch_tests");
        let path = dir.join("custom_patch.json");
        let saved = app.state.save_patch_json_to(&path).unwrap();
        assert!(saved.exists());

        app.state.inspector.patch = FmPatch::simple();
        app.state.load_patch_json_from(&path).unwrap();
        assert_eq!(app.state.inspector.patch, parsed.patch);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir_all(&dir);

        // Invalid JSON inputs leave patch untouched and return Err.
        let before = app.state.inspector.patch;
        assert!(app.state.load_patch_from_json("{bad").is_err());
        assert_eq!(app.state.inspector.patch, before);

        let mut bad_schema: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad_schema["schema_version"] = serde_json::json!(999);
        assert!(
            app.state
                .load_patch_from_json(&bad_schema.to_string())
                .is_err()
        );
        assert_eq!(app.state.inspector.patch, before);

        let mut bad_level: serde_json::Value = serde_json::from_str(&json).unwrap();
        bad_level["patch"]["master_level"] = serde_json::json!(5.0);
        assert!(
            app.state
                .load_patch_from_json(&bad_level.to_string())
                .is_err()
        );
        assert_eq!(app.state.inspector.patch, before);

        assert!(app.state.validate_and_roundtrip_current_patch().is_ok());
        assert!(app.state.status.contains("roundtrip") || app.state.status.contains("valid"));
    }

    #[test]
    fn live_audition_and_offline_preview_use_inspector_patch() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        assert_eq!(app.state.current_patch(), app.state.inspector.patch);
        assert!(app.state.inspector.live_audition);

        app.state.selected_row = 2; // Ratio row in Operators scope
        let auto0 = app.state.inspector.auto_audition_count;
        let manual0 = app.state.audition_count;
        assert!(!app.handle_action(EditorAction::Increase).unwrap());
        assert_eq!(app.state.inspector.auto_audition_count, auto0 + 1);
        assert_eq!(app.state.audition_count, manual0);
        assert!(app.last_peak > 0.001);

        // Explicit Audition increments audition_count by exactly 1, not auto counter.
        assert!(!app.handle_action(EditorAction::Audition).unwrap());
        assert_eq!(app.state.audition_count, manual0 + 1);
        assert_eq!(app.state.inspector.auto_audition_count, auto0 + 1);

        app.state.inspector.live_audition = false;
        let auto_before = app.state.inspector.auto_audition_count;
        let patch_before = app.state.inspector.patch;
        app.handle_action(EditorAction::Increase).unwrap();
        assert_ne!(app.state.inspector.patch, patch_before);
        assert_eq!(app.state.inspector.auto_audition_count, auto_before);

        app.state.inspector.live_audition = true;
        // Overview row 0 preset change also updates inspector.patch.
        app.handle_action(EditorAction::SelectPanel(0)).unwrap();
        app.state.selected_row = 0;
        let preset_before = app.state.patch_index;
        app.handle_action(EditorAction::Increase).unwrap();
        assert_ne!(app.state.patch_index, preset_before);
        assert_eq!(
            app.state.inspector.patch,
            FmPreset::ALL[app.state.patch_index].patch()
        );
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        assert_eq!(app.state.current_patch(), app.state.inspector.patch);

        let preview = app.render_offline_preview(4_096).unwrap();
        assert_eq!(preview.len(), 4_096);
        assert!(preview.iter().all(|s| s.is_finite()));
        let peak = preview.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
        assert!(peak > 0.001);

        // Input hotkeys Q/E scope, F operator, keyboard param edit via InputSnapshot.
        let mut input = Input::new();
        let send_key = |app: &mut EditorApp, input: &mut Input, key: syringa_p::input::Key| {
            input.set_key(key, true);
            let snap = input.snapshot();
            app.handle_input(&snap).unwrap();
            input.set_key(key, false);
            input.snapshot();
        };
        app.state.inspector.scope = PatchInspectorScope::Operators;
        send_key(&mut app, &mut input, syringa_p::input::Key::E);
        assert_eq!(app.state.inspector.scope, PatchInspectorScope::Matrix);
        send_key(&mut app, &mut input, syringa_p::input::Key::Q);
        assert_eq!(app.state.inspector.scope, PatchInspectorScope::Operators);
        let op0 = app.state.inspector.operator_index;
        send_key(&mut app, &mut input, syringa_p::input::Key::F);
        assert_eq!(app.state.inspector.operator_index, (op0 + 1) % 4);
    }

    #[test]
    fn patch_panel_draw_tessellates_for_all_scopes_and_extreme_rows() {
        let font = VectorFont::neurocast().unwrap();
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(1)).unwrap();
        for scope in PatchInspectorScope::ALL {
            app.state.inspector.scope = scope;
            for op in [0_usize, 1, 2, 3] {
                app.state.inspector.operator_index = op;
                app.state.inspector.refresh_curves();
                let count = app.state.row_count();
                for row in [0_usize, count.saturating_sub(1), count / 2] {
                    app.state.selected_row = row;
                    let mut scene = Scene::new(
                        Color::rgba(0.0, 0.0, 0.0, 1.0),
                        Camera2 {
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
}
