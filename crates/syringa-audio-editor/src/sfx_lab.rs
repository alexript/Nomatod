//! SFX instruction editor model (`SfxResource`) with validation, JSON round-trip,
//! cooldown/variation math, `VoiceKind::Sfx` preview rendering and UI drawing.

use std::fs;
use std::path::{Path, PathBuf};

use syringa_p::audio::resources::{
    AUDIO_RESOURCE_SCHEMA_VERSION, PatchResource, ResourceError, SfxCategory, SfxResource,
};
use syringa_p::audio::{Adsr, FmPatch, FmSynth, Sequencer, VoiceKind};
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::Scene;
use syringa_p::graphics::vector::VectorPoint;

use crate::EditorState;
use crate::score_view::{draw_fitted_text, fill_rect, param_scroll_start, stroke_rect};

/// All variants of engine `SfxCategory` (source defines 9 variants including `Other`).
pub const ALL_SFX_CATEGORIES: [SfxCategory; 9] = [
    SfxCategory::Ui,
    SfxCategory::Movement,
    SfxCategory::Combat,
    SfxCategory::Explosion,
    SfxCategory::Pickup,
    SfxCategory::Status,
    SfxCategory::Alert,
    SfxCategory::Ambient,
    SfxCategory::Other,
];

pub const SFX_ID_TEMPLATES: [&str; 5] = [
    "editor.sfx_laser",
    "editor.sfx_hit",
    "editor.sfx_pickup",
    "editor.sfx_alarm",
    "editor.sfx_custom",
];

pub const SFX_PREVIEW_FRAMES: usize = 28_800;
pub const SFX_PREVIEW_SAMPLE_RATE: u32 = 48_000;
pub const DEFAULT_SFX_PATCH_ID: &str = "patch.bell";

const SFX_PARAM_ROWS: [SfxParam; 19] = [
    SfxParam::Id,
    SfxParam::PatchSource,
    SfxParam::PatchId,
    SfxParam::Frequency,
    SfxParam::Volume,
    SfxParam::Velocity,
    SfxParam::DurationTicks,
    SfxParam::TickRateHz,
    SfxParam::CooldownTicks,
    SfxParam::Priority,
    SfxParam::Category,
    SfxParam::PitchVariation,
    SfxParam::VelocityVariation,
    SfxParam::EnvelopeOverride,
    SfxParam::EnvAttack,
    SfxParam::EnvDecay,
    SfxParam::EnvSustain,
    SfxParam::EnvRelease,
    SfxParam::PolyphonyLimit,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxParam {
    Id,
    PatchSource,
    PatchId,
    Frequency,
    Volume,
    Velocity,
    DurationTicks,
    TickRateHz,
    CooldownTicks,
    Priority,
    Category,
    PitchVariation,
    VelocityVariation,
    EnvelopeOverride,
    EnvAttack,
    EnvDecay,
    EnvSustain,
    EnvRelease,
    PolyphonyLimit,
}

#[derive(Debug, Clone)]
pub struct SfxAuditionRender {
    pub samples: Vec<f32>,
    pub note_duration_samples: usize,
    pub frequency_hz: f32,
    pub velocity: f32,
    pub peak: f32,
    pub active_voices_at_note_off: usize,
}

#[derive(Debug, Clone)]
pub struct SfxLayeredPreview {
    pub music_only: Vec<f32>,
    pub sfx_only: Vec<f32>,
    pub mixed: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SfxEditorModel {
    pub resource: SfxResource,
    pub catalog: Vec<PatchResource>,
    pub draft_envelope: Adsr,
    pub patch_catalog_index: usize,
    pub variation_counter: u32,
    pub last_trigger_seconds: Option<f64>,
    pub sfx_roundtrip_count: u64,
}

impl Default for SfxEditorModel {
    fn default() -> Self {
        Self::new()
    }
}

impl SfxEditorModel {
    pub fn new() -> Self {
        let catalog = crate::PatchLibrary::default().catalog().to_vec();
        let patch_catalog_index = catalog
            .iter()
            .position(|entry| entry.id == DEFAULT_SFX_PATCH_ID)
            .unwrap_or(0);
        Self {
            resource: SfxResource {
                schema_version: AUDIO_RESOURCE_SCHEMA_VERSION,
                id: "editor.sfx_laser".to_owned(),
                patch_id: Some(DEFAULT_SFX_PATCH_ID.to_owned()),
                patch: None,
                envelope: None,
                frequency: 880.0,
                volume: 0.9,
                velocity: 0.85,
                duration_ticks: 18,
                cooldown_ticks: 12,
                tick_rate_hz: 60,
                priority: 5,
                category: SfxCategory::default(),
                pitch_variation_semitones: 0.0,
                velocity_variation: 0.0,
            },
            catalog,
            draft_envelope: Adsr::default(),
            patch_catalog_index,
            variation_counter: 0,
            last_trigger_seconds: None,
            sfx_roundtrip_count: 0,
        }
    }

    pub fn set_catalog(&mut self, catalog: Vec<PatchResource>) {
        self.catalog = catalog;
        self.sync_patch_catalog_index();
    }

    pub fn set_catalog_from_library(&mut self, library: &crate::PatchLibrary) {
        self.set_catalog(library.catalog().to_vec());
    }

    pub fn sync_patch_catalog_index(&mut self) {
        if let Some(id) = &self.resource.patch_id
            && let Some(index) = self.catalog.iter().position(|entry| &entry.id == id)
        {
            self.patch_catalog_index = index;
        } else {
            self.patch_catalog_index = self
                .patch_catalog_index
                .min(self.catalog.len().saturating_sub(1));
        }
    }

    pub fn param_rows(&self) -> Vec<SfxParam> {
        SFX_PARAM_ROWS.to_vec()
    }

    pub fn duration_seconds(&self) -> f32 {
        self.resource.duration_ticks as f32 / self.resource.tick_rate_hz.max(1) as f32
    }

    pub fn cooldown_seconds(&self) -> f32 {
        self.resource.cooldown_ticks as f32 / self.resource.tick_rate_hz.max(1) as f32
    }

    pub fn validation_errors(&self) -> Vec<String> {
        self.resource
            .validate(&self.catalog)
            .err()
            .map(|errs| errs.iter().map(ToString::to_string).collect())
            .unwrap_or_default()
    }

    /// Validates and returns the effective patch with envelope override and volume applied.
    pub fn effective_patch(&self) -> Result<FmPatch, String> {
        self.resource
            .validate(&self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        self.resource
            .effective_patch(&self.catalog)
            .map_err(|errs| format_resource_errors(&errs))
    }

    pub fn param_label_value(&self, param: SfxParam) -> (String, String, bool) {
        let r = &self.resource;
        let env = r.envelope.unwrap_or(self.draft_envelope);
        match param {
            SfxParam::Id => ("SFX id".to_owned(), r.id.clone(), false),
            SfxParam::PatchSource => {
                let mode = if r.patch_id.is_some() {
                    "library ref"
                } else {
                    "inline patch"
                };
                ("Patch source".to_owned(), mode.to_owned(), true)
            }
            SfxParam::PatchId => {
                if let Some(id) = &r.patch_id {
                    (
                        "Patch ref".to_owned(),
                        format!(
                            "{}/{} {}",
                            self.patch_catalog_index + 1,
                            self.catalog.len(),
                            id
                        ),
                        false,
                    )
                } else {
                    (
                        "Patch ref".to_owned(),
                        "inline (switch source)".to_owned(),
                        false,
                    )
                }
            }
            SfxParam::Frequency => (
                "Frequency Hz".to_owned(),
                format!("{:.0}", r.frequency),
                false,
            ),
            SfxParam::Volume => ("Volume".to_owned(), format!("{:.2}", r.volume), false),
            SfxParam::Velocity => ("Velocity".to_owned(), format!("{:.2}", r.velocity), false),
            SfxParam::DurationTicks => (
                "Duration ticks".to_owned(),
                format!("{}", r.duration_ticks),
                false,
            ),
            SfxParam::TickRateHz => (
                "Tick rate Hz".to_owned(),
                format!("{}", r.tick_rate_hz),
                false,
            ),
            SfxParam::CooldownTicks => (
                "Cooldown ticks".to_owned(),
                format!("{}", r.cooldown_ticks),
                false,
            ),
            SfxParam::Priority => ("Priority".to_owned(), format!("{}", r.priority), false),
            SfxParam::Category => ("Category".to_owned(), format!("{:?}", r.category), false),
            SfxParam::PitchVariation => (
                "Pitch var st".to_owned(),
                format!("{:.2}", r.pitch_variation_semitones),
                false,
            ),
            SfxParam::VelocityVariation => (
                "Velocity var".to_owned(),
                format!("{:.2}", r.velocity_variation),
                false,
            ),
            SfxParam::EnvelopeOverride => (
                "Envelope override".to_owned(),
                if r.envelope.is_some() { "ON" } else { "OFF" }.to_owned(),
                true,
            ),
            SfxParam::EnvAttack => ("Attack s".to_owned(), format!("{:.3}", env.attack), false),
            SfxParam::EnvDecay => ("Decay s".to_owned(), format!("{:.3}", env.decay), false),
            SfxParam::EnvSustain => ("Sustain".to_owned(), format!("{:.2}", env.sustain), false),
            SfxParam::EnvRelease => ("Release s".to_owned(), format!("{:.3}", env.release), false),
            SfxParam::PolyphonyLimit => (
                "Polyphony limit".to_owned(),
                "4-8 (T key)".to_owned(),
                false,
            ),
        }
    }

    pub fn apply_sfx_param(&mut self, param: SfxParam, direction: f32) -> bool {
        if !direction.is_finite() {
            return false;
        }
        let dir = if direction >= 0.0 { 1.0 } else { -1.0 };
        let dir_i = if direction >= 0.0 { 1_i64 } else { -1_i64 };
        let before = self.resource.clone();

        match param {
            SfxParam::Id => {
                let pos = SFX_ID_TEMPLATES
                    .iter()
                    .position(|tpl| *tpl == self.resource.id)
                    .unwrap_or(0) as i64;
                let next = (pos + dir_i).rem_euclid(SFX_ID_TEMPLATES.len() as i64) as usize;
                self.resource.id = SFX_ID_TEMPLATES[next].to_owned();
            }
            SfxParam::PatchSource => {
                if self.resource.patch_id.is_some() {
                    let base = self
                        .effective_patch()
                        .unwrap_or_else(|_| self.resource.patch.unwrap_or_else(FmPatch::simple));
                    self.resource.patch = Some(base);
                    self.resource.patch_id = None;
                } else {
                    if self.catalog.is_empty() {
                        return false;
                    }
                    self.patch_catalog_index = self.patch_catalog_index.min(self.catalog.len() - 1);
                    self.resource.patch_id =
                        Some(self.catalog[self.patch_catalog_index].id.clone());
                    self.resource.patch = None;
                }
            }
            SfxParam::PatchId => {
                if self.catalog.is_empty() {
                    return false;
                }
                let len = self.catalog.len() as i64;
                let next = (self.patch_catalog_index as i64 + dir_i).rem_euclid(len) as usize;
                self.patch_catalog_index = next;
                self.resource.patch_id = Some(self.catalog[next].id.clone());
                self.resource.patch = None;
            }
            SfxParam::Frequency => {
                adjust_f32(&mut self.resource.frequency, dir, 25.0, 20.0, 20_000.0)
            }
            SfxParam::Volume => adjust_f32(&mut self.resource.volume, dir, 0.05, 0.0, 1.0),
            SfxParam::Velocity => adjust_f32(&mut self.resource.velocity, dir, 0.05, 0.0, 1.0),
            SfxParam::DurationTicks => {
                let max_ticks = u64::from(self.resource.tick_rate_hz.clamp(1, 1_000)) * 60;
                let next = i64::from(self.resource.duration_ticks) + dir_i * 2;
                self.resource.duration_ticks = next.clamp(1, max_ticks as i64) as u32;
            }
            SfxParam::TickRateHz => {
                let min_rate =
                    ((self.resource.duration_ticks as f32 / 60.0).ceil() as u32).clamp(1, 1_000);
                let next = i64::from(self.resource.tick_rate_hz) + dir_i * 5;
                self.resource.tick_rate_hz = next.clamp(i64::from(min_rate), 1_000) as u32;
            }
            SfxParam::CooldownTicks => {
                let next = i64::from(self.resource.cooldown_ticks) + dir_i * 3;
                self.resource.cooldown_ticks = next.clamp(0, 60_000) as u32;
            }
            SfxParam::Priority => {
                let next = i64::from(self.resource.priority) + dir_i;
                self.resource.priority = next.clamp(0, 255) as u8;
            }
            SfxParam::Category => {
                let pos = ALL_SFX_CATEGORIES
                    .iter()
                    .position(|c| *c == self.resource.category)
                    .unwrap_or(0) as i64;
                let next = (pos + dir_i).rem_euclid(ALL_SFX_CATEGORIES.len() as i64) as usize;
                self.resource.category = ALL_SFX_CATEGORIES[next];
            }
            SfxParam::PitchVariation => adjust_f32(
                &mut self.resource.pitch_variation_semitones,
                dir,
                0.25,
                0.0,
                24.0,
            ),
            SfxParam::VelocityVariation => {
                adjust_f32(&mut self.resource.velocity_variation, dir, 0.05, 0.0, 1.0)
            }
            SfxParam::EnvelopeOverride => {
                if let Some(current) = self.resource.envelope {
                    self.draft_envelope = current;
                    self.resource.envelope = None;
                } else {
                    self.resource.envelope = Some(self.draft_envelope);
                }
            }
            SfxParam::EnvAttack
            | SfxParam::EnvDecay
            | SfxParam::EnvSustain
            | SfxParam::EnvRelease => {
                let mut env = self.resource.envelope.unwrap_or(self.draft_envelope);
                match param {
                    SfxParam::EnvAttack => adjust_f32(&mut env.attack, dir, 0.01, 0.0, 30.0),
                    SfxParam::EnvDecay => adjust_f32(&mut env.decay, dir, 0.01, 0.0, 30.0),
                    SfxParam::EnvSustain => adjust_f32(&mut env.sustain, dir, 0.05, 0.0, 1.0),
                    SfxParam::EnvRelease => adjust_f32(&mut env.release, dir, 0.01, 0.0, 30.0),
                    _ => {}
                }
                self.draft_envelope = env;
                self.resource.envelope = Some(env);
            }
            SfxParam::PolyphonyLimit => return false,
        }

        self.resource != before
    }

    pub fn use_inspector_patch_as_sfx_patch(&mut self, patch: FmPatch) -> bool {
        if patch.validate().is_err() {
            return false;
        }
        self.resource.patch = Some(patch);
        self.resource.patch_id = None;
        true
    }

    pub fn roundtrip_json(&mut self) -> Result<(), String> {
        let json = self.to_json()?;
        let parsed = SfxResource::from_json(&json, &self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        if parsed != self.resource {
            return Err("SFX resource differs after JSON roundtrip".to_owned());
        }
        self.sfx_roundtrip_count = self.sfx_roundtrip_count.saturating_add(1);
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.resource
            .validate(&self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        serde_json::to_string_pretty(&self.resource).map_err(|error| error.to_string())
    }

    pub fn from_json(&mut self, text: &str) -> Result<(), String> {
        let resource = SfxResource::from_json(text, &self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        self.resource = resource;
        if let Some(env) = self.resource.envelope {
            self.draft_envelope = env;
        }
        self.last_trigger_seconds = None;
        self.sync_patch_catalog_index();
        Ok(())
    }

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<PathBuf, String> {
        // Serialize and validate before touching the filesystem so invalid
        // resources never overwrite a previously saved valid file.
        let json = self.to_json()?;
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&path, json).map_err(|error| error.to_string())?;
        Ok(path)
    }

    pub fn load_from_file(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        self.from_json(&text)
    }

    pub fn default_sfx_json_path(&self) -> PathBuf {
        PathBuf::from("target")
            .join("audio-diagnostics")
            .join("editor")
            .join("sfx")
            .join(format!("{}.json", safe_file_stem(&self.resource.id)))
    }

    pub fn variation_params(&self, variation_index: u32, seed: u32) -> (f32, f32) {
        let r = &self.resource;
        if r.pitch_variation_semitones <= 0.0 && r.velocity_variation <= 0.0 {
            return (r.frequency, r.velocity);
        }
        let h1 =
            mix_u32(variation_index.wrapping_mul(0x9E37_79B1) ^ seed.wrapping_add(0x1234_5678));
        let h2 = mix_u32(h1 ^ 0xA5A5_5A5A ^ seed);
        let unit_pitch = (h1 as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let unit_vel = (h2 as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let semi_offset = unit_pitch * r.pitch_variation_semitones.max(0.0);
        let freq = if r.pitch_variation_semitones > 0.0 {
            (r.frequency * 2.0_f32.powf(semi_offset / 12.0)).clamp(20.0, 8_000.0)
        } else {
            r.frequency
        };
        let vel = if r.velocity_variation > 0.0 {
            (r.velocity + unit_vel * r.velocity_variation).clamp(0.05, 1.0)
        } else {
            r.velocity
        };
        (freq, vel)
    }

    pub fn can_trigger_at(&self, last_trigger: Option<f64>, now_seconds: f64) -> bool {
        let cooldown = self.cooldown_seconds() as f64;
        match last_trigger {
            None => true,
            Some(last) => now_seconds - last >= cooldown,
        }
    }

    pub fn note_triggered(&mut self, now_seconds: f64) {
        self.last_trigger_seconds = Some(now_seconds);
    }

    pub fn can_trigger_now(&self, now_seconds: f64) -> bool {
        self.can_trigger_at(self.last_trigger_seconds, now_seconds)
    }

    pub fn try_audition_sfx(&mut self, now_seconds: f64) -> Result<bool, String> {
        if !self.validation_errors().is_empty() {
            return Err(self.validation_errors().join("; "));
        }
        if !self.can_trigger_now(now_seconds) {
            return Ok(false);
        }
        self.note_triggered(now_seconds);
        Ok(true)
    }

    /// Pure offline render through `FmSynth` with role `VoiceKind::Sfx` and exact
    /// `note_off` at `duration_seconds` followed by release tail.
    pub fn render_offline_samples(
        &self,
        total_frames: usize,
        variation_index: u32,
    ) -> Result<SfxAuditionRender, String> {
        self.resource
            .validate(&self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        let patch = self
            .resource
            .effective_patch(&self.catalog)
            .map_err(|errs| format_resource_errors(&errs))?;
        let frames = total_frames.max(64);
        let (freq, vel) = self.variation_params(variation_index, 0x9E37_79B9);
        let note_duration_samples =
            (self.duration_seconds() * SFX_PREVIEW_SAMPLE_RATE as f32).round() as usize;

        let mut synth = Box::new(FmSynth::new(8, SFX_PREVIEW_SAMPLE_RATE));
        let id = synth.note_on_role(patch, freq, vel, VoiceKind::Sfx);
        let mut samples = vec![0.0_f32; frames];
        let gate = note_duration_samples.min(frames - 1).max(1);
        synth.render(&mut samples[..gate]);
        let active_voices_at_note_off = synth.active_voices();
        synth.note_off(id);
        if gate < frames {
            synth.render(&mut samples[gate..]);
        }
        let peak = samples.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
        Ok(SfxAuditionRender {
            samples,
            note_duration_samples,
            frequency_hz: freq,
            velocity: vel,
            peak,
            active_voices_at_note_off,
        })
    }
}

fn format_resource_errors(errors: &[ResourceError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Renders the project's music pattern and the SFX preview into separate mono
/// buffers and their sum so callers can compare layer contributions.
pub fn render_layered_preview(
    project: &crate::EditorProject,
    model: &SfxEditorModel,
    frames: usize,
) -> Result<SfxLayeredPreview, String> {
    let frames = frames.max(64);
    let (form, patch_slots) = project
        .build_song_form(true)
        .map_err(|errs| errs.join("; "))?;
    let mut sequencer = Box::new(
        Sequencer::from_form_with_patches(form, &patch_slots, 16, SFX_PREVIEW_SAMPLE_RATE)
            .map_err(|error| error.to_string())?,
    );
    let mut music_only = vec![0.0_f32; frames];
    sequencer.render(&mut music_only);

    let sfx_render = model.render_offline_samples(frames, model.variation_counter)?;
    let sfx_only = sfx_render.samples;
    let mixed: Vec<f32> = music_only
        .iter()
        .zip(sfx_only.iter())
        .map(|(m, s)| (m + s).clamp(-1.0, 1.0))
        .collect();
    Ok(SfxLayeredPreview {
        music_only,
        sfx_only,
        mixed,
    })
}

fn adjust_f32(value: &mut f32, dir: f32, step: f32, min: f32, max: f32) {
    let base = if value.is_finite() { *value } else { min };
    *value = (base + dir * step).clamp(min, max);
}

fn mix_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn safe_file_stem(id: &str) -> String {
    let stem: String = id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    if stem.is_empty() {
        "sfx".to_owned()
    } else {
        stem
    }
}

pub fn draw_sfx_panel(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    state: &EditorState,
    last_peak: f32,
    rect: (f32, f32, f32, f32),
) {
    let (x0, y0, x1, y1) = rect;
    let sfx = &state.sfx;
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

    let rows = sfx.param_rows();
    let selected = state.selected_row.min(rows.len().saturating_sub(1));
    let start_row = param_scroll_start(selected, rows.len(), 12);
    let end_row = (start_row + 12).min(rows.len());

    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(x0 + 0.2, y1 - 0.44),
        0.24,
        left_w - 0.35,
        Color::rgba(0.45, 0.92, 0.85, 1.0),
        &format!(
            "SFX Lab  Row {}/{} ({}-{})",
            selected + 1,
            rows.len(),
            start_row + 1,
            end_row
        ),
    );

    let errors = sfx.validation_errors();
    let (status_text, status_color) = if errors.is_empty() {
        (
            format!("SFX valid | {}", sfx.resource.id),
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
        let (label, value, _) = if *param == SfxParam::PolyphonyLimit {
            (
                "Polyphony limit".to_owned(),
                format!("{}", state.polyphony),
                true,
            )
        } else {
            sfx.param_label_value(*param)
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
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(label_x, y + 0.08),
            0.22,
            label_w.max(0.4),
            if row == selected {
                Color::rgba(0.45, 0.92, 0.85, 1.0)
            } else {
                Color::rgba(0.85, 0.88, 0.92, 1.0)
            },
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

    let rx0 = px1 + 0.25;
    let rx1 = x1;
    let rw = rx1 - rx0;
    fill_rect(scene, rx0, y0, rx1, y1, Color::rgba(0.065, 0.09, 0.14, 1.0));
    stroke_rect(
        scene,
        rx0,
        y0,
        rx1,
        y1,
        Color::rgba(0.22, 0.32, 0.44, 1.0),
        0.02,
    );

    let source_text = match (&sfx.resource.patch_id, &sfx.resource.patch) {
        (Some(id), None) => format!("Patch ref: {id}"),
        (None, Some(_)) => "Patch source: inline patch".to_owned(),
        _ => "Patch source: INVALID combination".to_owned(),
    };
    let path_text = match &state.last_sfx_json_path {
        Some(p) => format!("Last JSON path: {}", p.display()),
        None => format!("Default JSON: {}", sfx.default_sfx_json_path().display()),
    };
    let lines: Vec<(String, Color)> = vec![
        (
            "SFX resource inspector (SfxResource schema v1)".to_owned(),
            Color::rgba(0.45, 0.92, 0.85, 1.0),
        ),
        (
            format!("Id: {}", sfx.resource.id),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (source_text, Color::rgba(0.9, 0.94, 0.98, 1.0)),
        (
            format!(
                "Category: {:?}   Priority: {}",
                sfx.resource.category, sfx.resource.priority
            ),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (
            if errors.is_empty() {
                "Validation: OK".to_owned()
            } else {
                format!("Validation: {} error(s)", errors.len())
            },
            if errors.is_empty() {
                Color::rgba(0.45, 0.92, 0.55, 1.0)
            } else {
                Color::rgba(0.98, 0.45, 0.4, 1.0)
            },
        ),
        (
            errors
                .first()
                .cloned()
                .unwrap_or_else(|| "All SfxResource fields within schema ranges".to_owned()),
            if errors.is_empty() {
                Color::rgba(0.7, 0.8, 0.86, 1.0)
            } else {
                Color::rgba(0.98, 0.55, 0.5, 1.0)
            },
        ),
        (
            errors
                .get(1)
                .cloned()
                .unwrap_or_else(|| "Ready for JSON export and preview".to_owned()),
            if errors.len() > 1 {
                Color::rgba(0.98, 0.55, 0.5, 1.0)
            } else {
                Color::rgba(0.7, 0.8, 0.86, 1.0)
            },
        ),
        (
            format!(
                "Duration: {:.3} s ({} ticks @ {} Hz)",
                sfx.duration_seconds(),
                sfx.resource.duration_ticks,
                sfx.resource.tick_rate_hz
            ),
            Color::rgba(0.95, 0.82, 0.52, 1.0),
        ),
        (
            format!(
                "Cooldown: {:.3} s ({} ticks)  Last trigger: {:?}",
                sfx.cooldown_seconds(),
                sfx.resource.cooldown_ticks,
                sfx.last_trigger_seconds
            ),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (
            format!(
                "Envelope override: {} | 4 operators share ADSR",
                if sfx.resource.envelope.is_some() {
                    "ON"
                } else {
                    "OFF"
                }
            ),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (
            format!("Last audition peak: {last_peak:.3} | Role: VoiceKind::Sfx (SFX bus)"),
            Color::rgba(0.45, 0.92, 0.85, 1.0),
        ),
        (
            format!(
                "Polyphony budget field: {} | SFX volume bus: {:.2}",
                state.polyphony, state.sfx_volume
            ),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (
            format!("SFX JSON roundtrips OK: {}", sfx.sfx_roundtrip_count),
            Color::rgba(0.9, 0.94, 0.98, 1.0),
        ),
        (path_text, Color::rgba(0.72, 0.8, 0.88, 1.0)),
        (
            "Keys: J save JSON | N load JSON | Y roundtrip | B use inspector patch".to_owned(),
            Color::rgba(0.72, 0.8, 0.88, 1.0),
        ),
        (
            "Space/South audition | Arrows/WASD edit | T polyphony | M mute | Esc exit".to_owned(),
            Color::rgba(0.72, 0.8, 0.88, 1.0),
        ),
    ];
    let mut line_y = y1 - 0.55;
    for (text, color) in lines {
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(rx0 + 0.25, line_y),
            0.2,
            (rw - 0.5).max(0.5),
            color,
            &text,
        );
        line_y -= 0.49;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditorAction, EditorApp, EditorPanel};
    use syringa_p::audio::FmPreset;
    use syringa_p::audio::analysis::rms_level;
    use syringa_p::input::{GamepadButton, GamepadId, Input, Key};

    fn tap_key(app: &mut EditorApp, input: &mut Input, key: Key) {
        input.set_key(key, true);
        let snap = input.snapshot();
        app.handle_input(&snap).unwrap();
        input.set_key(key, false);
        input.snapshot();
    }

    fn render_rms(samples: &[f32]) -> f32 {
        rms_level(samples)
    }

    #[test]
    fn sfx_fields_edit_via_rows_and_actions_and_stay_valid() {
        let mut state = EditorState {
            panel: EditorPanel::SfxVoices,
            ..Default::default()
        };
        assert_eq!(state.row_count(), state.sfx.param_rows().len());
        let rows = state.sfx.param_rows();

        for param in [
            SfxParam::Frequency,
            SfxParam::Volume,
            SfxParam::Velocity,
            SfxParam::DurationTicks,
            SfxParam::TickRateHz,
            SfxParam::CooldownTicks,
            SfxParam::Priority,
            SfxParam::PitchVariation,
            SfxParam::VelocityVariation,
            SfxParam::Id,
        ] {
            state.selected_row = rows.iter().position(|p| *p == param).unwrap();
            let before = state.sfx.resource.clone();
            assert_eq!(
                state.handle_action(EditorAction::NextRow),
                crate::EditorCommand::None
            );
            assert_eq!(
                state.handle_action(EditorAction::Increase),
                crate::EditorCommand::None
            );
            assert_ne!(
                state.sfx.resource, before,
                "{param:?} unchanged via Increase"
            );
            assert!(
                state.sfx.validation_errors().is_empty(),
                "{param:?} invalid: {:?}",
                state.sfx.validation_errors()
            );
            assert_eq!(
                state.handle_action(EditorAction::Decrease),
                crate::EditorCommand::None
            );
        }

        // Category cycles through all 9 engine categories and wraps back.
        state.selected_row = rows.iter().position(|p| *p == SfxParam::Category).unwrap();
        let start_cat = state.sfx.resource.category;
        let mut seen = Vec::new();
        for _ in 0..ALL_SFX_CATEGORIES.len() {
            seen.push(state.sfx.resource.category);
            state.handle_action(EditorAction::Increase);
        }
        assert_eq!(seen.len(), 9);
        for cat in ALL_SFX_CATEGORIES {
            assert!(seen.contains(&cat));
        }
        assert_eq!(state.sfx.resource.category, start_cat);

        // Envelope override toggle and all 4 ADSR fields verified in effective_patch.
        state.selected_row = rows
            .iter()
            .position(|p| *p == SfxParam::EnvelopeOverride)
            .unwrap();
        assert!(state.sfx.resource.envelope.is_none());
        state.handle_action(EditorAction::Increase);
        assert!(state.sfx.resource.envelope.is_some());
        for param in [
            SfxParam::EnvAttack,
            SfxParam::EnvDecay,
            SfxParam::EnvSustain,
            SfxParam::EnvRelease,
        ] {
            state.selected_row = rows.iter().position(|p| *p == param).unwrap();
            let env_before = state.sfx.resource.envelope.unwrap();
            state.handle_action(EditorAction::Increase);
            assert_ne!(
                state.sfx.resource.envelope.unwrap(),
                env_before,
                "{param:?} did not change envelope"
            );
        }
        let effective = state.sfx.effective_patch().unwrap();
        let expected_env = state.sfx.resource.envelope.unwrap();
        assert!(
            effective
                .operators
                .iter()
                .all(|op| op.envelope == expected_env)
        );
        assert!(state.sfx.validation_errors().is_empty());

        // Volume scales master_level in effective_patch.
        state.sfx.resource.envelope = None;
        state.sfx.resource.volume = 0.8;
        let p_high = state.sfx.effective_patch().unwrap();
        state.sfx.resource.volume = 0.4;
        let p_low = state.sfx.effective_patch().unwrap();
        assert!(p_low.master_level < p_high.master_level);
        assert!((p_low.master_level - p_high.master_level * 0.5).abs() < 1e-5);

        // PatchSource toggle and PatchId selection remain valid.
        state.sfx.resource.patch_id = Some("patch.bell".into());
        state.sfx.resource.patch = None;
        state.sfx.sync_patch_catalog_index();
        let ref_row = rows
            .iter()
            .position(|p| *p == SfxParam::PatchSource)
            .unwrap();
        state.selected_row = ref_row;
        state.handle_action(EditorAction::Increase);
        assert!(state.sfx.resource.patch.is_some() && state.sfx.resource.patch_id.is_none());
        assert!(state.sfx.validation_errors().is_empty());
        state.handle_action(EditorAction::Increase);
        assert!(state.sfx.resource.patch_id.is_some() && state.sfx.resource.patch.is_none());
        assert!(state.sfx.validation_errors().is_empty());

        let pid_row = rows.iter().position(|p| *p == SfxParam::PatchId).unwrap();
        state.selected_row = pid_row;
        let pid_before = state.sfx.resource.patch_id.clone();
        state.handle_action(EditorAction::Increase);
        assert_ne!(state.sfx.resource.patch_id, pid_before);
        assert!(state.sfx.resource.patch.is_none());
        assert!(state.sfx.validation_errors().is_empty());

        // Polyphony row adjusts state.polyphony within 4..=8.
        state.selected_row = rows
            .iter()
            .position(|p| *p == SfxParam::PolyphonyLimit)
            .unwrap();
        let poly0 = state.polyphony;
        state.handle_action(EditorAction::Increase);
        assert!((4..=8).contains(&state.polyphony));
        if poly0 < 8 {
            assert_ne!(state.polyphony, poly0);
        }
    }

    #[test]
    fn sfx_params_affect_real_audio_render() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(4)).unwrap();
        app.state.sfx.resource.pitch_variation_semitones = 0.0;
        app.state.sfx.resource.velocity_variation = 0.0;

        let base = app.render_sfx_audition(28_800).unwrap();
        assert!(base.peak > 0.001);
        assert!(base.samples.iter().all(|s| s.is_finite()));
        assert_eq!(
            base.note_duration_samples,
            (app.state.sfx.duration_seconds() * 48_000.0).round() as usize
        );
        assert!(base.active_voices_at_note_off >= 1);

        app.state.sfx.resource.frequency *= 1.6;
        let freq_changed = app.render_sfx_audition(28_800).unwrap();
        let l2: f32 = base
            .samples
            .iter()
            .zip(freq_changed.samples.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        assert!(l2.sqrt() > 1.0);

        let vol_a = app.render_sfx_audition(28_800).unwrap();
        app.state.sfx.resource.volume *= 0.5;
        let vol_b = app.render_sfx_audition(28_800).unwrap();
        assert!(
            vol_b.peak < vol_a.peak * 0.75,
            "volume peak {} vs {}",
            vol_a.peak,
            vol_b.peak
        );

        // Long attack override reduces early 50 ms RMS substantially.
        app.state.sfx.resource.frequency = 880.0;
        app.state.sfx.resource.volume = 0.9;
        app.state.sfx.resource.envelope = Some(Adsr {
            attack: 0.002,
            decay: 0.05,
            sustain: 0.9,
            release: 0.15,
        });
        let fast_attack = app.render_sfx_audition(28_800).unwrap();
        app.state.sfx.resource.envelope = Some(Adsr {
            attack: 0.25,
            decay: 0.05,
            sustain: 0.9,
            release: 0.15,
        });
        let slow_attack = app.render_sfx_audition(28_800).unwrap();
        let rms_fast = render_rms(&fast_attack.samples[..2_400]);
        let rms_slow = render_rms(&slow_attack.samples[..2_400]);
        assert!(
            rms_slow < rms_fast * 0.4,
            "rms_slow={rms_slow} rms_fast={rms_fast}"
        );

        // SFX role directly on FmSynth produces 1 active voice and sound.
        let mut synth = Box::new(FmSynth::new(8, 48_000));
        let id = synth.note_on_role(slow_attack_patch(), 440.0, 0.8, VoiceKind::Sfx);
        let mut buf = vec![0.0_f32; 4_096];
        synth.render(&mut buf);
        assert_eq!(synth.active_voices(), 1);
        assert!(buf.iter().any(|s| *s != 0.0));
        synth.note_off(id);
    }

    fn slow_attack_patch() -> FmPatch {
        FmPreset::Bell.patch()
    }

    #[test]
    fn sfx_json_roundtrip_and_atomic_file_io() {
        let mut model = SfxEditorModel::new();
        for use_inline in [false, true] {
            model.resource.envelope = Some(Adsr {
                attack: 0.01,
                decay: 0.12,
                sustain: 0.6,
                release: 0.2,
            });
            if use_inline {
                model.use_inspector_patch_as_sfx_patch(FmPreset::Reed.patch());
            } else {
                model.resource.patch = None;
                model.resource.patch_id = Some("patch.brass".to_owned());
                model.sync_patch_catalog_index();
            }
            assert!(model.validation_errors().is_empty());
            let json = model.to_json().unwrap();
            assert!(json.contains("\"schema_version\": 1"));
            assert!(json.contains("\"id\""));
            let parsed = SfxResource::from_json(&json, &model.catalog).unwrap();
            assert_eq!(parsed, model.resource);

            let dir = std::env::temp_dir().join(format!(
                "editor_sfx_test_{}_{}",
                std::process::id(),
                if use_inline { 2 } else { 1 }
            ));
            let path = dir.join("sfx.json");
            let saved = model.save_to_file(&path).unwrap();
            assert_eq!(saved, path);
            let disk_text = fs::read_to_string(&path).unwrap();
            assert_eq!(
                SfxResource::from_json(&disk_text, &model.catalog).unwrap(),
                model.resource
            );

            let mut loaded = SfxEditorModel::new();
            loaded.load_from_file(&path).unwrap();
            assert_eq!(loaded.resource, model.resource);
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn sfx_invalid_inputs_fail_safely_and_preserve_previous_state_and_file() {
        let mut model = SfxEditorModel::new();
        let dir = std::env::temp_dir().join(format!("editor_sfx_invalid_{}", std::process::id()));
        let path = dir.join("good.json");
        model.save_to_file(&path).unwrap();
        let good_disk = fs::read_to_string(&path).unwrap();

        let mut cases: Vec<SfxResource> = Vec::new();
        let mut c1 = model.resource.clone();
        c1.schema_version = 999;
        cases.push(c1);
        let mut c2 = model.resource.clone();
        c2.patch_id = Some("missing.id".to_owned());
        cases.push(c2);
        let mut c3 = model.resource.clone();
        c3.patch = Some(FmPatch::simple());
        cases.push(c3);
        let mut c4 = model.resource.clone();
        c4.patch_id = None;
        c4.patch = None;
        cases.push(c4);
        let mut c5 = model.resource.clone();
        c5.frequency = -5.0;
        cases.push(c5);
        let mut c6 = model.resource.clone();
        c6.duration_ticks = 0;
        cases.push(c6);
        let mut c7 = model.resource.clone();
        c7.id = "!!bad id!!".to_owned();
        cases.push(c7);

        for bad in cases {
            let prev = model.resource.clone();
            model.resource = bad;
            assert!(!model.validation_errors().is_empty());
            assert!(model.to_json().is_err());
            assert!(model.save_to_file(&path).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), good_disk);
            let mut app = EditorApp::new(false).unwrap();
            app.state.sfx = model.clone();
            app.state.sync_sfx_catalog();
            assert!(app.render_sfx_audition(8_192).is_err());
            model.resource = prev;
        }

        let before = model.resource.clone();
        assert!(model.from_json("{not json").is_err());
        assert_eq!(model.resource, before);
        let mut val: serde_json::Value = serde_json::from_str(&good_disk).unwrap();
        val["schema_version"] = serde_json::json!(999);
        assert!(model.from_json(&val.to_string()).is_err());
        assert_eq!(model.resource, before);
        let _ = fs::remove_dir_all(&dir);

        // draw on invalid resource must not panic and must tessellate.
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(4)).unwrap();
        app.state.sfx.resource.frequency = -1.0;
        let font = syringa_p::graphics::text::VectorFont::neurocast().unwrap();
        let mut scene = syringa_p::graphics::vector::Scene::new(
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
    }

    #[test]
    fn sfx_layered_preview_and_audition_on_sfx_bus() {
        let mut app = EditorApp::new(false).unwrap();
        app.handle_action(EditorAction::SelectPanel(4)).unwrap();
        app.state.sfx.resource.pitch_variation_semitones = 0.0;
        app.state.sfx.resource.velocity_variation = 0.0;

        let layer_a = app.render_preview_with_sfx_layer(24_000).unwrap();
        assert_eq!(layer_a.music_only.len(), 24_000);
        assert_eq!(layer_a.sfx_only.len(), 24_000);
        assert_eq!(layer_a.mixed.len(), 24_000);
        let peak_music = layer_a
            .music_only
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        let peak_sfx = layer_a.sfx_only.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak_music > 0.01, "music peak {peak_music}");
        assert!(peak_sfx > 0.01, "sfx peak {peak_sfx}");
        let diff: f32 = layer_a
            .mixed
            .iter()
            .zip(layer_a.music_only.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(diff > 0.01, "mixed differs from music_only by {diff}");

        app.state.sfx.resource.frequency = 1_650.0;
        let layer_b = app.render_preview_with_sfx_layer(24_000).unwrap();
        assert_ne!(layer_a.sfx_only, layer_b.sfx_only);

        let count0 = app.state.audition_count;
        assert!(!app.handle_action(EditorAction::Audition).unwrap());
        assert_eq!(app.state.audition_count, count0 + 1);
        assert!(app.last_peak > 0.001);
        assert_eq!(
            app.state.current_sfx_patch(),
            app.state.sfx.effective_patch().unwrap()
        );
    }

    #[test]
    fn variations_and_cooldown_behave_deterministically() {
        let mut model = SfxEditorModel::new();
        let (f0, v0) = model.variation_params(3, 77);
        assert_eq!(
            (f0, v0),
            (model.resource.frequency, model.resource.velocity)
        );

        model.resource.pitch_variation_semitones = 3.0;
        model.resource.velocity_variation = 0.3;
        let mut freqs = Vec::new();
        let mut vels = Vec::new();
        for i in 0..8 {
            let (f, v) = model.variation_params(i, 77);
            assert!((20.0..=8_000.0).contains(&f) && f.is_finite());
            assert!((0.05..=1.0).contains(&v));
            let semis = 12.0 * (f / model.resource.frequency).log2();
            assert!(
                semis.abs() <= 3.0 + 1e-3,
                "semi offset {semis} exceeds +/-3"
            );
            if !freqs.contains(&f) {
                freqs.push(f);
            }
            if !vels.contains(&v) {
                vels.push(v);
            }
        }
        assert!(
            freqs.len() >= 3,
            "only {} distinct frequencies",
            freqs.len()
        );
        assert!(vels.len() >= 2, "only {} distinct velocities", vels.len());
        // Deterministic for same inputs.
        assert_eq!(model.variation_params(2, 77), model.variation_params(2, 77));

        let mut model = SfxEditorModel::new();
        let cd = model.cooldown_seconds() as f64;
        assert!(cd > 0.0);
        assert!(model.can_trigger_at(None, 0.0));
        model.note_triggered(0.0);
        assert!(!model.can_trigger_at(Some(0.0), cd * 0.5));
        assert!(!model.can_trigger_now(cd * 0.5));
        assert!(model.can_trigger_at(Some(0.0), cd + 0.001));
        assert!(!model.try_audition_sfx(cd * 0.2).unwrap());
        assert!(model.try_audition_sfx(cd + 0.01).unwrap());

        model.resource.cooldown_ticks = 0;
        assert!(model.can_trigger_at(Some(0.0), 0.0));
        assert!(model.can_trigger_now(0.25));
    }

    #[test]
    fn sfx_input_keyboard_actions_gamepad_and_draw_states() {
        let mut app = EditorApp::new(false).unwrap();
        let mut input = Input::new();
        tap_key(&mut app, &mut input, Key::Digit5);
        assert_eq!(app.state.panel, EditorPanel::SfxVoices);

        let freq_row = app
            .state
            .sfx
            .param_rows()
            .iter()
            .position(|p| *p == SfxParam::Frequency)
            .unwrap();
        app.state.selected_row = freq_row;
        let f0 = app.state.sfx.resource.frequency;
        tap_key(&mut app, &mut input, Key::ArrowDown);
        assert_ne!(app.state.selected_row, freq_row);
        app.state.selected_row = freq_row;
        tap_key(&mut app, &mut input, Key::ArrowRight);
        assert_ne!(app.state.sfx.resource.frequency, f0);

        let temp_dir =
            std::env::temp_dir().join(format!("editor_sfx_input_{}", std::process::id()));
        let json_path = temp_dir.join("ui_saved_sfx.json");
        app.state.last_sfx_json_path = Some(json_path.clone());

        tap_key(&mut app, &mut input, Key::J);
        assert!(json_path.exists(), "J key exported SFX JSON to temp path");
        assert!(app.state.status.contains("Saved SFX JSON"));

        // Modify resource then reload with N restores saved resource.
        let saved_res = app.state.sfx.resource.clone();
        tap_key(&mut app, &mut input, Key::ArrowRight);
        assert_ne!(app.state.sfx.resource, saved_res);
        tap_key(&mut app, &mut input, Key::N);
        assert_eq!(app.state.sfx.resource, saved_res);

        let rt0 = app.state.sfx.sfx_roundtrip_count;
        tap_key(&mut app, &mut input, Key::Y);
        assert_eq!(app.state.sfx.sfx_roundtrip_count, rt0 + 1);

        // B copies inspector patch into inline SFX patch.
        let inspector_patch = app.state.inspector.patch;
        tap_key(&mut app, &mut input, Key::B);
        assert_eq!(app.state.sfx.resource.patch, Some(inspector_patch));
        assert_eq!(app.state.sfx.resource.patch_id, None);
        assert!(app.state.sfx.validation_errors().is_empty());

        // T cycles polyphony.
        let poly0 = app.state.polyphony;
        tap_key(&mut app, &mut input, Key::T);
        assert_ne!(app.state.polyphony, poly0);

        // Gamepad South on SfxVoices plays SFX and increments audition_count by 1.
        let pad_id = GamepadId(7);
        let count0 = app.state.audition_count;
        input.set_gamepad_button(pad_id, GamepadButton::South, true);
        let south = input.snapshot();
        assert!(!app.handle_input(&south).unwrap());
        assert_eq!(app.state.audition_count, count0 + 1);
        input.set_gamepad_button(pad_id, GamepadButton::South, false);
        input.snapshot();

        // M still toggles global mute on SfxVoices.
        let muted0 = app.state.muted;
        tap_key(&mut app, &mut input, Key::M);
        assert_ne!(app.state.muted, muted0);

        // Draw across both patch sources and row positions.
        let font = syringa_p::graphics::text::VectorFont::neurocast().unwrap();
        for inline in [false, true] {
            if inline {
                assert!(
                    app.state
                        .sfx
                        .use_inspector_patch_as_sfx_patch(FmPreset::Brass.patch())
                );
            } else {
                app.state.sfx.resource.patch_id = Some(DEFAULT_SFX_PATCH_ID.to_owned());
                app.state.sfx.resource.patch = None;
            }
            let n = app.state.row_count();
            for row in [0_usize, n / 2, n - 1] {
                app.state.selected_row = row;
                let mut scene = syringa_p::graphics::vector::Scene::new(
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

        // advance_app_time expires native note timers without device (headless no-op safe).
        app.advance_app_time(1.0);
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
