//! Text resource schemas and validation for FM patches, music forms, and SFX.
//!
//! Canonical resource layout:
//! - shared engine patches: `crates/syringa-p/assets/patches/*.json`
//! - host game resources: `crates/<game>/content/{patches,music,sfx}/*.json`
//!
//! Resources are UTF-8 JSON files with `schema_version` and stable string `id`s.
//! Production binaries embed them at compile time with `include_str!` or
//! `include_bytes!` and parse from memory; runtime disk reads are not required.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
    Adsr, AudioBus, AudioEffects, AudioOutput, DelayParameters, DistortionParameters, EffectKind,
    EffectSends, FmPatch, FmPreset, FormSection, MAX_PATCH_SLOTS, MAX_TRACK_LANES,
    MusicInstruction, Note, ReverbParameters, Score, Sequencer, SequencerError, SongForm,
    TimedInstruction, Track,
};

/// Current schema version for all audio resource files.
pub const AUDIO_RESOURCE_SCHEMA_VERSION: u32 = 1;
/// Maximum tracks in one resource music pattern (supports the 4–8 track budget).
pub const MAX_RESOURCE_TRACKS: usize = 8;
/// Minimum polyphony budget expressed by a music resource.
pub const MIN_RESOURCE_POLYPHONY: u8 = 4;
/// Maximum polyphony budget expressed by a music resource.
pub const MAX_RESOURCE_POLYPHONY: u8 = 8;

/// Validation or parse diagnostic with a JSON-like field path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceError {
    pub path: String,
    pub message: String,
}

impl ResourceError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ResourceError {}

fn from_json_str<T: DeserializeOwned>(text: &str) -> Result<T, Vec<ResourceError>> {
    serde_json::from_str(text).map_err(|error| {
        vec![ResourceError::new(
            format!("line {} column {}", error.line(), error.column()),
            error.to_string(),
        )]
    })
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.contains("..")
        && id.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id.as_bytes()[id.len() - 1].is_ascii_alphanumeric()
}

fn check_id(errors: &mut Vec<ResourceError>, path: &str, id: &str) {
    if !is_valid_id(id) {
        errors.push(ResourceError::new(
            path,
            "expected lowercase ASCII id of 1..=128 chars using letters, digits, '.', '_' or '-'",
        ));
    }
}

fn check_schema_version(errors: &mut Vec<ResourceError>, version: u32) {
    if version != AUDIO_RESOURCE_SCHEMA_VERSION {
        errors.push(ResourceError::new(
            "schema_version",
            format!("expected schema version {AUDIO_RESOURCE_SCHEMA_VERSION}, got {version}"),
        ));
    }
}

fn check_range(errors: &mut Vec<ResourceError>, path: &str, value: f32, min: f32, max: f32) {
    if !value.is_finite() || !(min..=max).contains(&value) {
        errors.push(ResourceError::new(
            path,
            format!("expected finite value in {min}..={max}, got {value}"),
        ));
    }
}

fn validate_adsr(errors: &mut Vec<ResourceError>, path: &str, envelope: &Adsr) {
    check_range(
        errors,
        &format!("{path}.attack"),
        envelope.attack,
        0.0,
        30.0,
    );
    check_range(errors, &format!("{path}.decay"), envelope.decay, 0.0, 30.0);
    check_range(
        errors,
        &format!("{path}.sustain"),
        envelope.sustain,
        0.0,
        1.0,
    );
    check_range(
        errors,
        &format!("{path}.release"),
        envelope.release,
        0.0,
        30.0,
    );
}

/// FM timbre resource stored at `patches/<name>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchResource {
    pub schema_version: u32,
    pub id: String,
    pub patch: FmPatch,
}

impl PatchResource {
    pub fn new(id: impl Into<String>, patch: FmPatch) -> Self {
        Self {
            schema_version: AUDIO_RESOURCE_SCHEMA_VERSION,
            id: id.into(),
            patch,
        }
    }

    pub fn validate(&self) -> Result<(), Vec<ResourceError>> {
        let mut errors = Vec::new();
        check_schema_version(&mut errors, self.schema_version);
        check_id(&mut errors, "id", &self.id);
        if let Err(patch_errors) = self.patch.validate() {
            for error in patch_errors {
                errors.push(ResourceError::new(
                    format!("patch.{}", error.path),
                    error.message,
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn from_json(text: &str) -> Result<Self, Vec<ResourceError>> {
        let resource: Self = from_json_str(text)?;
        resource.validate()?;
        Ok(resource)
    }
}

/// Validates a patch catalog for standalone validity and unique IDs.
pub fn validate_patch_catalog(patches: &[PatchResource]) -> Result<(), Vec<ResourceError>> {
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for (index, resource) in patches.iter().enumerate() {
        if let Err(resource_errors) = resource.validate() {
            for error in resource_errors {
                errors.push(ResourceError::new(
                    format!("patches[{index}].{}", error.path),
                    error.message,
                ));
            }
        }
        if !ids.insert(resource.id.as_str()) {
            errors.push(ResourceError::new(
                format!("patches[{index}].id"),
                format!("duplicate patch ID '{}'", resource.id),
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

const PRESET_RESOURCES: [(FmPreset, &str); 14] = [
    (FmPreset::Bass, "patch.bass"),
    (FmPreset::Bell, "patch.bell"),
    (FmPreset::Lead, "patch.lead"),
    (FmPreset::PunchBass, "patch.punch_bass"),
    (FmPreset::SynthBass, "patch.synth_bass"),
    (FmPreset::Brass, "patch.brass"),
    (FmPreset::Reed, "patch.reed"),
    (FmPreset::ElectricPiano, "patch.electric_piano"),
    (FmPreset::Pad, "patch.pad"),
    (FmPreset::Pluck, "patch.pluck"),
    (FmPreset::Kick, "patch.kick"),
    (FmPreset::Hat, "patch.hat"),
    (FmPreset::Snare, "patch.snare"),
    (FmPreset::Tom, "patch.tom"),
];

/// Resolves a built-in preset resource ID (`patch.*`) back to its `FmPreset`.
pub fn preset_from_resource_id(id: &str) -> Option<FmPreset> {
    PRESET_RESOURCES
        .iter()
        .find(|(_, candidate)| *candidate == id)
        .map(|(preset, _)| *preset)
}

/// Returns the stable resource ID of a built-in preset (`patch.*`).
pub fn preset_resource_id(preset: FmPreset) -> &'static str {
    PRESET_RESOURCES
        .iter()
        .find(|(candidate, _)| *candidate == preset)
        .map(|(_, id)| *id)
        .unwrap_or("patch.lead")
}

fn builtin_patch_sources() -> [(&'static str, &'static str); 14] {
    [
        ("patch.bass", include_str!("../../assets/patches/bass.json")),
        ("patch.bell", include_str!("../../assets/patches/bell.json")),
        ("patch.lead", include_str!("../../assets/patches/lead.json")),
        (
            "patch.punch_bass",
            include_str!("../../assets/patches/punch_bass.json"),
        ),
        (
            "patch.synth_bass",
            include_str!("../../assets/patches/synth_bass.json"),
        ),
        (
            "patch.brass",
            include_str!("../../assets/patches/brass.json"),
        ),
        ("patch.reed", include_str!("../../assets/patches/reed.json")),
        (
            "patch.electric_piano",
            include_str!("../../assets/patches/electric_piano.json"),
        ),
        ("patch.pad", include_str!("../../assets/patches/pad.json")),
        (
            "patch.pluck",
            include_str!("../../assets/patches/pluck.json"),
        ),
        ("patch.kick", include_str!("../../assets/patches/kick.json")),
        ("patch.hat", include_str!("../../assets/patches/hat.json")),
        (
            "patch.snare",
            include_str!("../../assets/patches/snare.json"),
        ),
        ("patch.tom", include_str!("../../assets/patches/tom.json")),
    ]
}

/// Built-in FM patch library loaded once from compile-time embedded JSON resources.
pub fn builtin_patch_resources() -> &'static [PatchResource] {
    static BUILTIN: OnceLock<Vec<PatchResource>> = OnceLock::new();
    BUILTIN
        .get_or_init(|| {
            builtin_patch_sources()
                .into_iter()
                .map(|(expected_id, source)| {
                    let resource = PatchResource::from_json(source)
                        .expect("embedded patch resource must be valid");
                    assert_eq!(resource.id, expected_id, "embedded patch ID mismatch");
                    resource
                })
                .collect()
        })
        .as_slice()
}

/// Bus-level effect parameters, sends, and bypass switches stored in a music resource.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MusicEffectsResource {
    pub sends: EffectSends,
    pub delay: DelayParameters,
    pub reverb: ReverbParameters,
    pub distortion: DistortionParameters,
    pub delay_bypass: bool,
    pub reverb_bypass: bool,
    pub distortion_bypass: bool,
}

impl MusicEffectsResource {
    pub fn validate(&self, path: &str) -> Result<(), Vec<ResourceError>> {
        let mut errors = Vec::new();
        check_range(
            &mut errors,
            &format!("{path}.sends.delay"),
            self.sends.delay,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.sends.reverb"),
            self.sends.reverb,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.sends.distortion"),
            self.sends.distortion,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.delay.time_seconds"),
            self.delay.time_seconds,
            0.001,
            1.5,
        );
        check_range(
            &mut errors,
            &format!("{path}.delay.feedback"),
            self.delay.feedback,
            0.0,
            0.85,
        );
        check_range(
            &mut errors,
            &format!("{path}.delay.mix"),
            self.delay.mix,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.reverb.room_size"),
            self.reverb.room_size,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.reverb.damping"),
            self.reverb.damping,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.reverb.mix"),
            self.reverb.mix,
            0.0,
            1.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.distortion.drive"),
            self.distortion.drive,
            0.01,
            32.0,
        );
        check_range(
            &mut errors,
            &format!("{path}.distortion.mix"),
            self.distortion.mix,
            0.0,
            1.0,
        );
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn apply(&self, effects: &mut AudioEffects, bus: AudioBus) {
        effects.set_delay_parameters(bus, self.delay);
        effects.set_reverb_parameters(bus, self.reverb);
        effects.set_distortion_parameters(bus, self.distortion);
        effects.set_send(bus, EffectKind::Delay, self.sends.delay);
        effects.set_send(bus, EffectKind::Reverb, self.sends.reverb);
        effects.set_send(bus, EffectKind::Distortion, self.sends.distortion);
        effects.set_bypass(bus, EffectKind::Delay, self.delay_bypass);
        effects.set_bypass(bus, EffectKind::Reverb, self.reverb_bypass);
        effects.set_bypass(bus, EffectKind::Distortion, self.distortion_bypass);
    }

    pub fn apply_to_output(
        &self,
        bus: AudioBus,
        output: &mut AudioOutput,
    ) -> Result<(), super::AudioError> {
        output.set_delay_parameters(bus, self.delay)?;
        output.set_reverb_parameters(bus, self.reverb)?;
        output.set_distortion_parameters(bus, self.distortion)?;
        output.set_effect_send(bus, EffectKind::Delay, self.sends.delay)?;
        output.set_effect_send(bus, EffectKind::Reverb, self.sends.reverb)?;
        output.set_effect_send(bus, EffectKind::Distortion, self.sends.distortion)?;
        output.set_effect_bypass(bus, EffectKind::Delay, self.delay_bypass)?;
        output.set_effect_bypass(bus, EffectKind::Reverb, self.reverb_bypass)?;
        output.set_effect_bypass(bus, EffectKind::Distortion, self.distortion_bypass)?;
        Ok(())
    }
}

/// Musical event boundary at which a track/score transition is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionBoundary {
    #[default]
    LoopBoundary,
    SectionBoundary,
    Immediate,
}

/// Transition settings for cue changes between tracks or sections.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MusicTransitionsResource {
    pub boundary: TransitionBoundary,
    pub crossfade_seconds: f32,
    pub preserve_timing: bool,
}

impl Default for MusicTransitionsResource {
    fn default() -> Self {
        Self {
            boundary: TransitionBoundary::LoopBoundary,
            crossfade_seconds: 0.0,
            preserve_timing: true,
        }
    }
}

impl MusicTransitionsResource {
    pub fn validate(&self) -> Result<(), Vec<ResourceError>> {
        let mut errors = Vec::new();
        check_range(
            &mut errors,
            "transitions.crossfade_seconds",
            self.crossfade_seconds,
            0.0,
            5.0,
        );
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicMarker {
    pub tick: u32,
    pub value: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicTrackResource {
    pub channel: u8,
    pub patch_id: String,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicPatternResource {
    pub id: String,
    pub loop_ticks: u32,
    pub tracks: Vec<MusicTrackResource>,
    #[serde(default)]
    pub markers: Vec<MusicMarker>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicSectionResource {
    pub name: String,
    pub pattern_id: String,
    pub repeats: u32,
    #[serde(default)]
    pub variation_pattern_id: Option<String>,
}

/// Musical composition resource supporting up to 8 tracks, sections, transitions,
/// custom patch references, and delay/reverb/distortion effect settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicResource {
    pub schema_version: u32,
    pub id: String,
    pub tempo_bpm: f32,
    pub ticks_per_beat: u32,
    #[serde(default = "default_polyphony")]
    pub polyphony: u8,
    pub patterns: Vec<MusicPatternResource>,
    pub sections: Vec<MusicSectionResource>,
    #[serde(default = "default_true")]
    pub loop_form: bool,
    #[serde(default)]
    pub transitions: MusicTransitionsResource,
    #[serde(default)]
    pub effects: MusicEffectsResource,
    #[serde(default)]
    pub patches: Vec<PatchResource>,
}

fn default_polyphony() -> u8 {
    MAX_RESOURCE_POLYPHONY
}

fn default_true() -> bool {
    true
}

fn default_velocity() -> f32 {
    1.0
}

fn default_tick_rate() -> u32 {
    60
}

impl MusicResource {
    pub fn validate(&self, catalog: &[PatchResource]) -> Result<(), Vec<ResourceError>> {
        self.compile(catalog).map(|_| ())
    }

    pub fn from_json(text: &str, catalog: &[PatchResource]) -> Result<Self, Vec<ResourceError>> {
        let resource: Self = from_json_str(text)?;
        resource.validate(catalog)?;
        Ok(resource)
    }

    pub fn compile(&self, catalog: &[PatchResource]) -> Result<CompiledMusic, Vec<ResourceError>> {
        let mut errors = Vec::new();
        check_schema_version(&mut errors, self.schema_version);
        check_id(&mut errors, "id", &self.id);
        if !self.tempo_bpm.is_finite() || !(1.0..=400.0).contains(&self.tempo_bpm) {
            errors.push(ResourceError::new(
                "tempo_bpm",
                format!(
                    "expected finite tempo in 1..=400 BPM (0 or negative tempo is invalid), got {}",
                    self.tempo_bpm
                ),
            ));
        }
        if self.ticks_per_beat == 0 || self.ticks_per_beat > 65_536 {
            errors.push(ResourceError::new(
                "ticks_per_beat",
                "expected integer ticks per beat in 1..=65536",
            ));
        }
        if !(MIN_RESOURCE_POLYPHONY..=MAX_RESOURCE_POLYPHONY).contains(&self.polyphony) {
            errors.push(ResourceError::new(
                "polyphony",
                format!("expected polyphony budget in {MIN_RESOURCE_POLYPHONY}..={MAX_RESOURCE_POLYPHONY}, got {}", self.polyphony),
            ));
        }
        if let Err(transition_errors) = self.transitions.validate() {
            errors.extend(transition_errors);
        }
        if let Err(effect_errors) = self.effects.validate("effects") {
            errors.extend(effect_errors);
        }
        if let Err(catalog_errors) = validate_patch_catalog(&self.patches) {
            for error in catalog_errors {
                errors.push(ResourceError::new(
                    format!("patches.{}", error.path),
                    error.message,
                ));
            }
        }

        let mut pattern_ids = BTreeSet::new();
        if self.patterns.is_empty() {
            errors.push(ResourceError::new(
                "patterns",
                "expected at least one pattern",
            ));
        }
        for (p_index, pattern) in self.patterns.iter().enumerate() {
            let base = format!("patterns[{p_index}]");
            check_id(&mut errors, &format!("{base}.id"), &pattern.id);
            if !pattern_ids.insert(pattern.id.as_str()) {
                errors.push(ResourceError::new(
                    format!("{base}.id"),
                    format!("duplicate pattern ID '{}'", pattern.id),
                ));
            }
            if pattern.loop_ticks == 0 {
                errors.push(ResourceError::new(
                    format!("{base}.loop_ticks"),
                    "expected positive loop_ticks",
                ));
            }
            if pattern.tracks.is_empty() || pattern.tracks.len() > MAX_RESOURCE_TRACKS {
                errors.push(ResourceError::new(
                    format!("{base}.tracks"),
                    format!(
                        "expected 1..={MAX_RESOURCE_TRACKS} tracks, found {}",
                        pattern.tracks.len()
                    ),
                ));
            }
            let mut channels = BTreeSet::new();
            for (t_index, track) in pattern.tracks.iter().enumerate() {
                let t_base = format!("{base}.tracks[{t_index}]");
                if !channels.insert(track.channel) {
                    errors.push(ResourceError::new(
                        format!("{t_base}.channel"),
                        format!("duplicate channel {} in pattern", track.channel),
                    ));
                }
                if track.notes.is_empty() {
                    errors.push(ResourceError::new(
                        format!("{t_base}.notes"),
                        "empty track: expected at least one note",
                    ));
                }
                check_id(&mut errors, &format!("{t_base}.patch_id"), &track.patch_id);
                if !track.patch_id.is_empty() && self.find_patch(&track.patch_id, catalog).is_none()
                {
                    errors.push(ResourceError::new(
                        format!("{t_base}.patch_id"),
                        format!("unknown patch ID '{}'", track.patch_id),
                    ));
                }
            }
        }

        if self.sections.is_empty() {
            errors.push(ResourceError::new(
                "sections",
                "expected at least one section",
            ));
        }
        for (s_index, section) in self.sections.iter().enumerate() {
            let base = format!("sections[{s_index}]");
            if section.name.trim().is_empty() {
                errors.push(ResourceError::new(
                    format!("{base}.name"),
                    "section name must not be empty",
                ));
            }
            if !pattern_ids.contains(section.pattern_id.as_str()) {
                errors.push(ResourceError::new(
                    format!("{base}.pattern_id"),
                    format!("unknown pattern ID '{}'", section.pattern_id),
                ));
            }
            if section.repeats == 0 {
                errors.push(ResourceError::new(
                    format!("{base}.repeats"),
                    "expected repeats >= 1",
                ));
            }
            if let Some(variation) = &section.variation_pattern_id
                && !pattern_ids.contains(variation.as_str())
            {
                errors.push(ResourceError::new(
                    format!("{base}.variation_pattern_id"),
                    format!("unknown pattern ID '{variation}'"),
                ));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }

        let mut patch_ids = Vec::new();
        let mut patch_slots = Vec::new();
        for pattern in &self.patterns {
            for track in &pattern.tracks {
                if patch_ids.iter().any(|id| id == &track.patch_id) {
                    continue;
                }
                let patch = self
                    .find_patch(&track.patch_id, catalog)
                    .expect("validated patch");
                patch_ids.push(track.patch_id.clone());
                patch_slots.push(patch.patch);
            }
        }
        if patch_slots.len() > MAX_PATCH_SLOTS {
            return Err(vec![ResourceError::new(
                "patterns",
                format!(
                    "uses {} distinct patches, maximum {MAX_PATCH_SLOTS} slots",
                    patch_slots.len()
                ),
            )]);
        }

        let mut scores = Vec::with_capacity(self.patterns.len());
        let mut pattern_lookup = std::collections::BTreeMap::new();
        for (p_index, pattern) in self.patterns.iter().enumerate() {
            pattern_lookup.insert(pattern.id.as_str(), p_index);
            let mut tracks = Vec::with_capacity(pattern.tracks.len());
            for track in &pattern.tracks {
                let slot = patch_ids
                    .iter()
                    .position(|id| id == &track.patch_id)
                    .unwrap() as u8;
                let compiled_track = Track::from_patch_slot(
                    track.channel,
                    slot,
                    &track.notes,
                    MAX_TRACK_LANES as u8,
                )
                .map_err(|error| {
                    vec![ResourceError::new(
                        format!("patterns[{p_index}].tracks.{}", error.path),
                        error.message,
                    )]
                })?;
                tracks.push(compiled_track);
            }
            if !pattern.markers.is_empty() {
                let first = &mut tracks[0].instructions;
                for marker in &pattern.markers {
                    first.push(TimedInstruction {
                        tick: marker.tick,
                        instruction: MusicInstruction::Marker(marker.value),
                    });
                }
                first.sort_by(|left, right| {
                    left.tick
                        .cmp(&right.tick)
                        .then_with(|| left.instruction.order().cmp(&right.instruction.order()))
                });
            }
            let score = Score {
                tempo_bpm: self.tempo_bpm,
                ticks_per_beat: self.ticks_per_beat,
                loop_ticks: pattern.loop_ticks,
                tracks,
            };
            if let Err(score_errors) = score.validate() {
                return Err(score_errors
                    .into_iter()
                    .map(|error| {
                        ResourceError::new(
                            format!("patterns[{p_index}].{}", error.path),
                            error.message,
                        )
                    })
                    .collect());
            }
            scores.push(score);
        }

        let sections = self
            .sections
            .iter()
            .map(|source| {
                let index = pattern_lookup[source.pattern_id.as_str()];
                let mut section = FormSection::new(source.name.clone(), index, source.repeats);
                section.variation_pattern_index = source
                    .variation_pattern_id
                    .as_ref()
                    .map(|id| pattern_lookup[id.as_str()]);
                section
            })
            .collect();

        Ok(CompiledMusic {
            form: SongForm {
                tempo_bpm: self.tempo_bpm,
                ticks_per_beat: self.ticks_per_beat,
                patterns: scores,
                sections,
                loop_form: self.loop_form,
            },
            patch_slots,
            polyphony_limit: self.polyphony,
            effects: self.effects,
            transitions: self.transitions,
        })
    }

    /// Converts a validated single-pattern preset-based resource into a standalone `Score`.
    ///
    /// Every track `patch_id` must be a built-in `patch.*` preset ID so the resulting
    /// score carries `ProgramChange` instructions and needs no patch-slot table.
    pub fn to_score(&self, catalog: &[PatchResource]) -> Result<Score, Vec<ResourceError>> {
        if self.patterns.len() != 1 {
            return Err(vec![ResourceError::new(
                "patterns",
                "to_score expects exactly one pattern; use to_song_form for multi-section forms",
            )]);
        }
        let mut form = self.to_song_form(catalog)?;
        Ok(form.patterns.remove(0))
    }

    /// Compiles all patterns and sections into a `SongForm` using preset `ProgramChange`
    /// tracks, so it plays in `Sequencer::from_form` without a patch-slot table.
    pub fn to_song_form(&self, catalog: &[PatchResource]) -> Result<SongForm, Vec<ResourceError>> {
        self.validate(catalog)?;
        let mut scores = Vec::with_capacity(self.patterns.len());
        let mut pattern_lookup = std::collections::BTreeMap::new();
        for (p_index, pattern) in self.patterns.iter().enumerate() {
            pattern_lookup.insert(pattern.id.as_str(), p_index);
            let mut tracks = Vec::with_capacity(pattern.tracks.len());
            for (index, track) in pattern.tracks.iter().enumerate() {
                let preset = preset_from_resource_id(&track.patch_id).ok_or_else(|| {
                    vec![ResourceError::new(
                        format!("patterns[{p_index}].tracks[{index}].patch_id"),
                        "preset-based form requires a built-in patch_id; use compile() for custom patches",
                    )]
                })?;
                tracks.push(Track::from_notes(track.channel, preset, &track.notes));
            }
            if !pattern.markers.is_empty() {
                let first = &mut tracks[0].instructions;
                for marker in &pattern.markers {
                    first.push(TimedInstruction {
                        tick: marker.tick,
                        instruction: MusicInstruction::Marker(marker.value),
                    });
                }
                first.sort_by(|left, right| {
                    left.tick
                        .cmp(&right.tick)
                        .then_with(|| left.instruction.order().cmp(&right.instruction.order()))
                });
            }
            let score = Score {
                tempo_bpm: self.tempo_bpm,
                ticks_per_beat: self.ticks_per_beat,
                loop_ticks: pattern.loop_ticks,
                tracks,
            };
            if let Err(errors) = score.validate() {
                return Err(errors
                    .into_iter()
                    .map(|error| {
                        ResourceError::new(
                            format!("patterns[{p_index}].{}", error.path),
                            error.message,
                        )
                    })
                    .collect());
            }
            scores.push(score);
        }
        let sections = self
            .sections
            .iter()
            .map(|source| {
                let index = pattern_lookup[source.pattern_id.as_str()];
                let mut section = FormSection::new(source.name.clone(), index, source.repeats);
                section.variation_pattern_index = source
                    .variation_pattern_id
                    .as_ref()
                    .map(|id| pattern_lookup[id.as_str()]);
                section
            })
            .collect();
        let form = SongForm {
            tempo_bpm: self.tempo_bpm,
            ticks_per_beat: self.ticks_per_beat,
            patterns: scores,
            sections,
            loop_form: self.loop_form,
        };
        form.validate().map_err(|errors| {
            errors
                .into_iter()
                .map(|error| ResourceError::new(error.path, error.message))
                .collect::<Vec<_>>()
        })?;
        Ok(form)
    }

    fn find_patch<'a>(
        &'a self,
        patch_id: &str,
        catalog: &'a [PatchResource],
    ) -> Option<&'a PatchResource> {
        self.patches
            .iter()
            .find(|resource| resource.id == patch_id)
            .or_else(|| catalog.iter().find(|resource| resource.id == patch_id))
    }
}

/// Engine-ready score/form plus resolved patch table and bus effect configuration.
#[derive(Debug, Clone)]
pub struct CompiledMusic {
    pub form: SongForm,
    pub patch_slots: Vec<FmPatch>,
    pub polyphony_limit: u8,
    pub effects: MusicEffectsResource,
    pub transitions: MusicTransitionsResource,
}

impl CompiledMusic {
    pub fn into_sequencer(self, sample_rate: u32) -> Result<Sequencer, SequencerError> {
        Sequencer::from_form_with_patches(
            self.form,
            &self.patch_slots,
            usize::from(self.polyphony_limit),
            sample_rate,
        )
    }
}

/// SFX category used by mixers, editors, and sound directors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SfxCategory {
    Ui,
    Movement,
    Combat,
    Explosion,
    Pickup,
    Status,
    Alert,
    Ambient,
    #[default]
    Other,
}

/// SFX generator resource stored at `sfx/<name>.json`.
///
/// Specify either `patch_id` (resolved against catalog) or an inline `patch`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SfxResource {
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub patch_id: Option<String>,
    #[serde(default)]
    pub patch: Option<FmPatch>,
    #[serde(default)]
    pub envelope: Option<Adsr>,
    pub frequency: f32,
    pub volume: f32,
    #[serde(default = "default_velocity")]
    pub velocity: f32,
    pub duration_ticks: u32,
    #[serde(default)]
    pub cooldown_ticks: u32,
    #[serde(default = "default_tick_rate")]
    pub tick_rate_hz: u32,
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub category: SfxCategory,
    #[serde(default)]
    pub pitch_variation_semitones: f32,
    #[serde(default)]
    pub velocity_variation: f32,
}

impl SfxResource {
    pub fn validate(&self, catalog: &[PatchResource]) -> Result<(), Vec<ResourceError>> {
        let mut errors = Vec::new();
        check_schema_version(&mut errors, self.schema_version);
        check_id(&mut errors, "id", &self.id);
        match (&self.patch_id, &self.patch) {
            (Some(id), None) => {
                check_id(&mut errors, "patch_id", id);
                if !id.is_empty() && !catalog.iter().any(|resource| &resource.id == id) {
                    errors.push(ResourceError::new(
                        "patch_id",
                        format!("unknown patch ID '{id}'"),
                    ));
                }
            }
            (None, Some(patch)) => {
                if let Err(patch_errors) = patch.validate() {
                    for error in patch_errors {
                        errors.push(ResourceError::new(
                            format!("patch.{}", error.path),
                            error.message,
                        ));
                    }
                }
            }
            _ => {
                errors.push(ResourceError::new(
                    "patch",
                    "expected exactly one of patch_id or inline patch",
                ));
            }
        }
        if let Some(envelope) = &self.envelope {
            validate_adsr(&mut errors, "envelope", envelope);
        }
        check_range(&mut errors, "frequency", self.frequency, 20.0, 20_000.0);
        check_range(&mut errors, "volume", self.volume, 0.0, 1.0);
        check_range(&mut errors, "velocity", self.velocity, 0.0, 1.0);
        if self.duration_ticks == 0 {
            errors.push(ResourceError::new(
                "duration_ticks",
                "expected duration_ticks >= 1",
            ));
        }
        if !(1..=1_000).contains(&self.tick_rate_hz) {
            errors.push(ResourceError::new(
                "tick_rate_hz",
                "expected tick rate in 1..=1000 Hz",
            ));
        } else {
            let seconds = self.duration_ticks as f32 / self.tick_rate_hz as f32;
            if seconds > 60.0 {
                errors.push(ResourceError::new(
                    "duration_ticks",
                    "SFX duration must not exceed 60 seconds",
                ));
            }
        }
        check_range(
            &mut errors,
            "pitch_variation_semitones",
            self.pitch_variation_semitones,
            0.0,
            24.0,
        );
        check_range(
            &mut errors,
            "velocity_variation",
            self.velocity_variation,
            0.0,
            1.0,
        );
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn from_json(text: &str, catalog: &[PatchResource]) -> Result<Self, Vec<ResourceError>> {
        let resource: Self = from_json_str(text)?;
        resource.validate(catalog)?;
        Ok(resource)
    }

    /// Returns the validated generator patch with envelope override and volume applied.
    pub fn effective_patch(
        &self,
        catalog: &[PatchResource],
    ) -> Result<FmPatch, Vec<ResourceError>> {
        self.validate(catalog)?;
        let mut patch = match (&self.patch_id, &self.patch) {
            (Some(id), None) => catalog
                .iter()
                .find(|resource| &resource.id == id)
                .map(|resource| resource.patch)
                .expect("validated patch reference"),
            (None, Some(patch)) => *patch,
            _ => unreachable!("validated patch source"),
        };
        if let Some(envelope) = self.envelope {
            for operator in &mut patch.operators {
                operator.envelope = envelope;
            }
        }
        patch.master_level = (patch.master_level * self.volume).clamp(0.0, 1.0);
        Ok(patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AudioBus, AudioEffects, SongForm};

    fn sample_music() -> MusicResource {
        let mut tracks = Vec::new();
        for channel in 0..8_u8 {
            let patch_id = if channel == 3 {
                "patch.custom_shine"
            } else {
                preset_resource_id(FmPreset::ALL[channel as usize])
            };
            let mut notes = vec![Note {
                start_tick: (channel as u32 % 4) * 2,
                duration_ticks: 4,
                frequency: 110.0 + channel as f32 * 55.0,
                velocity: 0.7,
            }];
            if channel == 2 {
                notes.push(Note {
                    start_tick: 0,
                    duration_ticks: 4,
                    frequency: 440.0,
                    velocity: 0.6,
                });
            }
            tracks.push(MusicTrackResource {
                channel,
                patch_id: patch_id.to_owned(),
                notes,
            });
        }
        let mut custom_patch = FmPatch::lead();
        custom_patch.pan = 0.25;
        MusicResource {
            schema_version: AUDIO_RESOURCE_SCHEMA_VERSION,
            id: "music.test_form".to_owned(),
            tempo_bpm: 140.0,
            ticks_per_beat: 8,
            polyphony: 8,
            patterns: vec![
                MusicPatternResource {
                    id: "main".to_owned(),
                    loop_ticks: 32,
                    tracks,
                    markers: vec![MusicMarker { tick: 0, value: 7 }],
                },
                MusicPatternResource {
                    id: "variation".to_owned(),
                    loop_ticks: 32,
                    tracks: vec![MusicTrackResource {
                        channel: 0,
                        patch_id: "patch.punch_bass".to_owned(),
                        notes: vec![Note {
                            start_tick: 0,
                            duration_ticks: 16,
                            frequency: 65.41,
                            velocity: 0.8,
                        }],
                    }],
                    markers: Vec::new(),
                },
            ],
            sections: vec![
                MusicSectionResource {
                    name: "intro".to_owned(),
                    pattern_id: "main".to_owned(),
                    repeats: 1,
                    variation_pattern_id: None,
                },
                MusicSectionResource {
                    name: "main".to_owned(),
                    pattern_id: "main".to_owned(),
                    repeats: 2,
                    variation_pattern_id: Some("variation".to_owned()),
                },
            ],
            loop_form: true,
            transitions: MusicTransitionsResource {
                boundary: TransitionBoundary::LoopBoundary,
                crossfade_seconds: 0.05,
                preserve_timing: true,
            },
            effects: MusicEffectsResource {
                sends: EffectSends {
                    delay: 0.2,
                    reverb: 0.3,
                    distortion: 0.05,
                },
                delay: DelayParameters {
                    time_seconds: 0.3,
                    feedback: 0.4,
                    mix: 0.5,
                },
                reverb: ReverbParameters {
                    room_size: 0.6,
                    damping: 0.4,
                    mix: 0.3,
                },
                distortion: DistortionParameters {
                    drive: 3.0,
                    mix: 0.2,
                },
                delay_bypass: false,
                reverb_bypass: false,
                distortion_bypass: true,
            },
            patches: vec![PatchResource::new("patch.custom_shine", custom_patch)],
        }
    }

    fn messages(errors: Vec<ResourceError>) -> String {
        errors
            .iter()
            .map(|error| error.to_string())
            .collect::<Vec<_>>()
            .join(" | ")
    }

    #[test]
    fn builtin_embedded_patches_validate_and_match_presets() {
        let patches = builtin_patch_resources();
        assert_eq!(patches.len(), 14);
        validate_patch_catalog(patches).unwrap();
        for (preset, resource) in FmPreset::ALL.into_iter().zip(patches.iter()) {
            assert_eq!(resource.id, preset_resource_id(preset));
            assert_eq!(resource.patch, preset.patch());
        }
    }

    #[test]
    fn eight_track_music_with_effects_compiles_and_plays_from_json() {
        let resource = sample_music();
        let json = serde_json::to_string_pretty(&resource).unwrap();
        let parsed = MusicResource::from_json(&json, builtin_patch_resources()).unwrap();
        let compiled = parsed.compile(builtin_patch_resources()).unwrap();
        let mut audio_effects = AudioEffects::new(48_000);
        compiled.effects.apply(&mut audio_effects, AudioBus::Music);
        assert_eq!(
            audio_effects.sends(AudioBus::Music).reverb,
            parsed.effects.sends.reverb
        );
        assert!(audio_effects.bypassed(AudioBus::Music, EffectKind::Distortion));
        assert_eq!(
            audio_effects.reverb_parameters(AudioBus::Music).room_size,
            0.6
        );

        let mut sequencer = compiled.into_sequencer(48_000).unwrap();
        assert_eq!(sequencer.active_voices(), 0);
        let mut samples = vec![0.0; 300_000];
        for chunk in samples.chunks_mut(997) {
            sequencer.render(chunk);
        }
        assert!(
            sequencer.notes_started() >= 19,
            "notes started {}",
            sequencer.notes_started()
        );
        assert!(sequencer.form_loop_count() >= 1 || sequencer.loop_count() >= 3);
        assert!(samples.iter().any(|sample| sample.abs() > 0.01));
        assert!(
            samples
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        );
    }

    #[test]
    fn music_validator_rejects_references_unknown_fields_ranges_and_empty_tracks() {
        let catalog = builtin_patch_resources();
        let base = sample_music();

        let mut broken_patch = base.clone();
        broken_patch.patterns[0].tracks[0].patch_id = "patch.does_not_exist".to_owned();
        let text = messages(broken_patch.validate(catalog).unwrap_err());
        assert!(
            text.contains("unknown patch ID 'patch.does_not_exist'"),
            "{text}"
        );

        let mut bad_section = base.clone();
        bad_section.sections[0].pattern_id = "missing_pattern".to_owned();
        let text = messages(bad_section.validate(catalog).unwrap_err());
        assert!(
            text.contains("unknown pattern ID 'missing_pattern'"),
            "{text}"
        );

        let mut zero_tempo = base.clone();
        zero_tempo.tempo_bpm = 0.0;
        assert!(messages(zero_tempo.validate(catalog).unwrap_err()).contains("tempo_bpm"));

        let mut bad_ranges = base.clone();
        bad_ranges.effects.delay.feedback = 0.99;
        bad_ranges.effects.reverb.room_size = 4.0;
        bad_ranges.transitions.crossfade_seconds = -1.0;
        bad_ranges.polyphony = 2;
        let text = messages(bad_ranges.validate(catalog).unwrap_err());
        assert!(text.contains("effects.delay.feedback"), "{text}");
        assert!(text.contains("effects.reverb.room_size"), "{text}");
        assert!(text.contains("transitions.crossfade_seconds"), "{text}");
        assert!(text.contains("polyphony"), "{text}");

        let mut no_tracks = base.clone();
        no_tracks.patterns[0].tracks.clear();
        assert!(
            messages(no_tracks.validate(catalog).unwrap_err()).contains("expected 1..=8 tracks")
        );

        let mut empty_notes = base.clone();
        empty_notes.patterns[0].tracks[0].notes.clear();
        assert!(messages(empty_notes.validate(catalog).unwrap_err()).contains("empty track"));

        let mut nine_tracks = base.clone();
        let mut extra = nine_tracks.patterns[0].tracks[0].clone();
        extra.channel = 9;
        nine_tracks.patterns[0].tracks.push(extra);
        assert!(nine_tracks.validate(catalog).is_err());

        let mut bad_version = base.clone();
        bad_version.schema_version = 99;
        assert!(messages(bad_version.validate(catalog).unwrap_err()).contains("schema_version"));

        let mut value = serde_json::to_value(&base).unwrap();
        value["unexpected_field"] = serde_json::json!(true);
        let err = MusicResource::from_json(&value.to_string(), catalog).unwrap_err();
        assert!(messages(err).contains("unknown field"));

        let mut full = serde_json::to_value(&base).unwrap();
        full["patterns"][0]["tracks"][0]["notes"][0]["velocity"] = serde_json::json!(3.0);
        let text = messages(MusicResource::from_json(&full.to_string(), catalog).unwrap_err());
        assert!(text.contains("velocity"), "{text}");
    }

    #[test]
    fn sfx_resource_supports_inline_and_referenced_patches_and_validates() {
        let catalog = builtin_patch_resources();
        let inline = SfxResource {
            schema_version: AUDIO_RESOURCE_SCHEMA_VERSION,
            id: "sfx.blast".to_owned(),
            patch_id: None,
            patch: Some(FmPatch::snare()),
            envelope: Some(Adsr {
                attack: 0.001,
                decay: 0.12,
                sustain: 0.0,
                release: 0.08,
            }),
            frequency: 160.0,
            volume: 0.5,
            velocity: 0.9,
            duration_ticks: 20,
            cooldown_ticks: 5,
            tick_rate_hz: 60,
            priority: 3,
            category: SfxCategory::Explosion,
            pitch_variation_semitones: 0.5,
            velocity_variation: 0.1,
        };
        let json = serde_json::to_string(&inline).unwrap();
        let loaded = SfxResource::from_json(&json, catalog).unwrap();
        let patch = loaded.effective_patch(catalog).unwrap();
        assert!((patch.master_level - inline.patch.unwrap().master_level * 0.5).abs() < 1e-6);
        assert_eq!(patch.operators[0].envelope.decay, 0.12);

        let referenced = SfxResource {
            patch_id: Some("patch.hat".to_owned()),
            patch: None,
            ..inline.clone()
        };
        assert!(referenced.effective_patch(catalog).is_ok());

        let mut both = inline.clone();
        both.patch_id = Some("patch.hat".to_owned());
        assert!(messages(both.validate(catalog).unwrap_err()).contains("exactly one"));

        let mut missing_ref = referenced.clone();
        missing_ref.patch_id = Some("patch.unknown".to_owned());
        assert!(messages(missing_ref.validate(catalog).unwrap_err()).contains("unknown patch ID"));

        let mut out_of_range = inline;
        out_of_range.volume = 1.5;
        out_of_range.frequency = 5.0;
        out_of_range.duration_ticks = 0;
        out_of_range.velocity = -0.2;
        let text = messages(out_of_range.validate(catalog).unwrap_err());
        assert!(text.contains("volume") && text.contains("frequency"));
        assert!(text.contains("duration_ticks") && text.contains("velocity"));

        let mut value = serde_json::to_value(&referenced).unwrap();
        value["mystery"] = serde_json::json!(1);
        let errors = SfxResource::from_json(&value.to_string(), catalog).unwrap_err();
        assert!(messages(errors).contains("unknown field"));
    }

    #[test]
    fn program_slot_and_velocity_sensitivity_behave_in_sequencer() {
        let track = Track::from_patch_slot(
            0,
            0,
            &[Note {
                start_tick: 0,
                duration_ticks: 8,
                frequency: 220.0,
                velocity: 0.8,
            }],
            1,
        )
        .unwrap();
        let score = Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 16,
            tracks: vec![track],
        };
        let missing =
            Sequencer::from_form_with_patches(SongForm::from_score(score.clone()), &[], 4, 48_000);
        assert!(matches!(missing, Err(SequencerError::MissingPatchSlot(0))));

        let mut patch = FmPatch::simple();
        patch.velocity_sensitivity = 0.0;
        let mut with_table =
            Sequencer::from_form_with_patches(SongForm::from_score(score), &[patch], 4, 48_000)
                .unwrap();
        let mut out = [0.0; 4096];
        with_table.render(&mut out);
        assert!(out.iter().all(|s| s.is_finite()));
        assert!(with_table.notes_started() >= 1);
    }
}
