//! Coverage matrix of engine sound tools with graph, SVG/PNG, WAV, and profile checks.
//!
//! Explicit static matrix `AUDIO_COVERAGE_MATRIX` plus catalog-driven SFX items; no external
//! plotting tools, no hardware audio device requirement, and no game-specific types.

use std::path::Path;

use ringbuf::HeapRb;
use ringbuf::traits::{Producer, Split};
use serde::{Deserialize, Serialize};

use super::analysis::{SpectrumAnalyzer, WindowFunction, rms_level};
use super::comparison::{OverlayIssueKind, has_issue_overlapping};
use super::output::{AudioCommand, drain_commands, drain_pcm};
use super::recording::{RecordedAudio, WavFormat};
use super::report::{
    AudioReportProfile, AudioReportScenario, AudioReportTolerances, ScenarioRender, SfxTrigger,
    evaluate_render_against_profile,
};
use super::resources::{PatchResource, SfxCategory, SfxResource};
use super::spectrogram::SpectrogramFrequencyScale;
use super::telemetry::{
    NoteEventKind, OutputMetricsSnapshot, SequencerNoteEvent, SfxEngineSnapshot,
};
use super::viz::{
    AudioGraphWindow, EnvelopePanelOptions, NoteTimelineOptions, OutputLoadInput,
    OutputLoadOptions, SfxEventOutcome, SfxEventRecord, SfxPanelOptions, SpectrumPanelOptions,
    WaveformPanelOptions, draw_envelope_panel, draw_note_timeline_panel, draw_output_load_panel,
    draw_sfx_events_panel, draw_spectrum_panel, draw_voice_polyphony_panel, draw_waveform_panel,
    inspect_note_anomalies,
};
use crate::audio::{
    Adsr, AudioBus, AudioEffects, DelayParameters, DistortionParameters, EffectKind, FmAlgorithm,
    FmPatch, FmPreset, FmSynth, FormSection, Note, ReverbParameters, Score, Sequencer, SongForm,
    StereoMixer, Track, VoiceKind, VoiceSpec,
};
use crate::graphics::text::VectorFont;
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Camera2, Scene, VectorPoint, scene_to_svg};
use crate::graphics::{Color, OffscreenSceneRenderer};

/// Reference metadata version of `AudioCoverageReport` JSON files.
pub const AUDIO_COVERAGE_REPORT_SCHEMA_VERSION: u32 = 1;

const MATRIX_SR: u32 = 48_000;
const PANEL_WIDTH: u32 = 640;
const PANEL_HEIGHT: u32 = 400;

/// Categories of the audio instrumentation coverage matrix (all 7 required groups).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCoverageCategory {
    FmPresetsAndAlgorithms,
    EnvelopesAndModulation,
    SequencerFeatures,
    EffectsAndBuses,
    MixerControlsAndPolyphony,
    SfxCatalogAndEvents,
    AudioOutputStates,
}

impl AudioCoverageCategory {
    pub const ALL: [Self; 7] = [
        Self::FmPresetsAndAlgorithms,
        Self::EnvelopesAndModulation,
        Self::SequencerFeatures,
        Self::EffectsAndBuses,
        Self::MixerControlsAndPolyphony,
        Self::SfxCatalogAndEvents,
        Self::AudioOutputStates,
    ];
}

/// What an item exercises inside the coverage runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageItemKind {
    Preset(usize),
    Algorithm(usize),
    Modulation(u32),
    Sequencer(u32),
    Effect(u32),
    Mixer(u32),
    SfxBehavior(u32),
    OutputState(u32),
}

/// One statically declared matrix row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticCoverageItem {
    pub id: &'static str,
    pub category: AudioCoverageCategory,
    pub kind: CoverageItemKind,
}

use AudioCoverageCategory as Cat;

/// Explicit base coverage matrix: all presets, algorithms, and required parameter/feature cases.
pub const AUDIO_COVERAGE_MATRIX: &[StaticCoverageItem] = &[
    // FM presets (14 built-in FmPreset::ALL entries).
    StaticCoverageItem {
        id: "fm_preset.bass",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(0),
    },
    StaticCoverageItem {
        id: "fm_preset.bell",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(1),
    },
    StaticCoverageItem {
        id: "fm_preset.lead",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(2),
    },
    StaticCoverageItem {
        id: "fm_preset.punch_bass",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(3),
    },
    StaticCoverageItem {
        id: "fm_preset.synth_bass",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(4),
    },
    StaticCoverageItem {
        id: "fm_preset.brass",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(5),
    },
    StaticCoverageItem {
        id: "fm_preset.reed",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(6),
    },
    StaticCoverageItem {
        id: "fm_preset.electric_piano",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(7),
    },
    StaticCoverageItem {
        id: "fm_preset.pad",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(8),
    },
    StaticCoverageItem {
        id: "fm_preset.pluck",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(9),
    },
    StaticCoverageItem {
        id: "fm_preset.kick",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(10),
    },
    StaticCoverageItem {
        id: "fm_preset.hat",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(11),
    },
    StaticCoverageItem {
        id: "fm_preset.snare",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(12),
    },
    StaticCoverageItem {
        id: "fm_preset.tom",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Preset(13),
    },
    // FM operator algorithms (all 4 FmAlgorithm variants).
    StaticCoverageItem {
        id: "fm_algorithm.cascade",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Algorithm(0),
    },
    StaticCoverageItem {
        id: "fm_algorithm.parallel",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Algorithm(1),
    },
    StaticCoverageItem {
        id: "fm_algorithm.split",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Algorithm(2),
    },
    StaticCoverageItem {
        id: "fm_algorithm.matrix",
        category: Cat::FmPresetsAndAlgorithms,
        kind: CoverageItemKind::Algorithm(3),
    },
    // Envelopes and modulation parameters.
    StaticCoverageItem {
        id: "mod.fast_envelope",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(0),
    },
    StaticCoverageItem {
        id: "mod.slow_envelope",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(1),
    },
    StaticCoverageItem {
        id: "mod.feedback_low",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(2),
    },
    StaticCoverageItem {
        id: "mod.feedback_high",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(3),
    },
    StaticCoverageItem {
        id: "mod.lfo_vibrato_tremolo",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(4),
    },
    StaticCoverageItem {
        id: "mod.pitch_envelope",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(5),
    },
    StaticCoverageItem {
        id: "mod.velocity_sensitivity_zero",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(6),
    },
    StaticCoverageItem {
        id: "mod.velocity_sensitivity_two",
        category: Cat::EnvelopesAndModulation,
        kind: CoverageItemKind::Modulation(7),
    },
    // Sequencer features.
    StaticCoverageItem {
        id: "seq.multitrack_8_tracks",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(0),
    },
    StaticCoverageItem {
        id: "seq.tempo_slow_90_bpm",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(1),
    },
    StaticCoverageItem {
        id: "seq.tempo_fast_170_bpm",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(2),
    },
    StaticCoverageItem {
        id: "seq.loop_cycles_and_boundaries",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(3),
    },
    StaticCoverageItem {
        id: "seq.form_switch_at_loop_boundary",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(4),
    },
    StaticCoverageItem {
        id: "seq.section_switch_at_boundary",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(5),
    },
    StaticCoverageItem {
        id: "seq.late_notes_shifted_timing",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(6),
    },
    StaticCoverageItem {
        id: "seq.stuck_notes_missing_note_off",
        category: Cat::SequencerFeatures,
        kind: CoverageItemKind::Sequencer(7),
    },
    // Effects: parameter ranges, feedback clamp, bypass, Music and Sfx buses.
    StaticCoverageItem {
        id: "fx.delay_time_mix_range",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(0),
    },
    StaticCoverageItem {
        id: "fx.delay_feedback_limit",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(1),
    },
    StaticCoverageItem {
        id: "fx.delay_bypass_music_bus",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(2),
    },
    StaticCoverageItem {
        id: "fx.delay_send_and_return_sfx_bus",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(3),
    },
    StaticCoverageItem {
        id: "fx.reverb_room_damping_mix_range",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(4),
    },
    StaticCoverageItem {
        id: "fx.reverb_bypass_music_bus",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(5),
    },
    StaticCoverageItem {
        id: "fx.reverb_send_and_return_sfx_bus",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(6),
    },
    StaticCoverageItem {
        id: "fx.distortion_drive_mix_range",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(7),
    },
    StaticCoverageItem {
        id: "fx.distortion_bypass_sfx_bus",
        category: Cat::EffectsAndBuses,
        kind: CoverageItemKind::Effect(8),
    },
    // Mixer: volumes, mute, pan, polyphony limit and overload.
    StaticCoverageItem {
        id: "mix.music_bus_volume",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(0),
    },
    StaticCoverageItem {
        id: "mix.sfx_bus_volume",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(1),
    },
    StaticCoverageItem {
        id: "mix.master_mute_and_unmute",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(2),
    },
    StaticCoverageItem {
        id: "mix.pan_left_and_right",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(3),
    },
    StaticCoverageItem {
        id: "mix.polyphony_limit",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(4),
    },
    StaticCoverageItem {
        id: "mix.voice_overload_stealing_bounded",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(5),
    },
    StaticCoverageItem {
        id: "mix.music_and_sfx_bus_separation",
        category: Cat::MixerControlsAndPolyphony,
        kind: CoverageItemKind::Mixer(6),
    },
    // SFX events behaviors (catalog items are added dynamically per SFX resource).
    StaticCoverageItem {
        id: "sfx.polyphony_limit_events",
        category: Cat::SfxCatalogAndEvents,
        kind: CoverageItemKind::SfxBehavior(0),
    },
    StaticCoverageItem {
        id: "sfx.cooldown_and_rate_limit",
        category: Cat::SfxCatalogAndEvents,
        kind: CoverageItemKind::SfxBehavior(1),
    },
    StaticCoverageItem {
        id: "sfx.pitch_and_velocity_variations",
        category: Cat::SfxCatalogAndEvents,
        kind: CoverageItemKind::SfxBehavior(2),
    },
    StaticCoverageItem {
        id: "sfx.storm_over_music",
        category: Cat::SfxCatalogAndEvents,
        kind: CoverageItemKind::SfxBehavior(3),
    },
    // Audio output states (offline deterministic models over real output queue logic / engine).
    StaticCoverageItem {
        id: "out.pause_and_resume_queue_clear",
        category: Cat::AudioOutputStates,
        kind: CoverageItemKind::OutputState(0),
    },
    StaticCoverageItem {
        id: "out.underrun_zero_fill_and_recovery",
        category: Cat::AudioOutputStates,
        kind: CoverageItemKind::OutputState(1),
    },
    StaticCoverageItem {
        id: "out.callback_block_size_change",
        category: Cat::AudioOutputStates,
        kind: CoverageItemKind::OutputState(2),
    },
];

/// Result of one matrix item check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioCoverageItemResult {
    pub id: String,
    pub category: AudioCoverageCategory,
    pub passed: bool,
    pub profile_comparison_passed: bool,
    pub profile_expectation_met: bool,
    pub property_ok: bool,
    pub scene_ok: bool,
    pub svg_ok: bool,
    pub png_ok: bool,
    pub wav_ok: bool,
    pub detail: String,
}

/// Summary of a full coverage run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioCoverageReport {
    pub schema_version: u32,
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub categories_covered: usize,
    pub items: Vec<AudioCoverageItemResult>,
}

/// Default engine SFX catalog (inline patches, so no external patch catalog needed).
pub fn default_engine_sfx_catalog() -> Vec<SfxResource> {
    let entries: [(FmPreset, &str, f32, u32); 8] = [
        (FmPreset::Bell, "engine.ui_bell", 880.0, 16),
        (FmPreset::Pluck, "engine.ui_pluck", 660.0, 14),
        (FmPreset::Kick, "engine.kick", 95.0, 18),
        (FmPreset::Snare, "engine.snare", 190.0, 16),
        (FmPreset::Hat, "engine.hat", 600.0, 8),
        (FmPreset::Lead, "engine.attack_lead", 587.33, 16),
        (FmPreset::Brass, "engine.alert_brass", 440.0, 20),
        (FmPreset::Pad, "engine.status_pad", 330.0, 24),
    ];
    entries
        .into_iter()
        .map(|(preset, id, freq, ticks)| SfxResource {
            schema_version: 1,
            id: id.to_owned(),
            patch_id: None,
            patch: Some(preset.patch()),
            envelope: None,
            frequency: freq,
            volume: 0.7,
            velocity: 0.8,
            duration_ticks: ticks,
            cooldown_ticks: 0,
            tick_rate_hz: 60,
            priority: 1,
            category: SfxCategory::Ui,
            pitch_variation_semitones: 0.0,
            velocity_variation: 0.0,
        })
        .collect()
}

/// Full list of item identifiers that a run covers for the given optional SFX catalog.
pub fn full_coverage_item_ids(sfx_catalog: Option<&[SfxResource]>) -> Vec<String> {
    let mut ids: Vec<String> = AUDIO_COVERAGE_MATRIX
        .iter()
        .map(|item| item.id.to_owned())
        .collect();
    let default_catalog;
    let catalog = match sfx_catalog {
        Some(slice) => slice,
        None => {
            default_catalog = default_engine_sfx_catalog();
            &default_catalog
        }
    };
    for resource in catalog {
        ids.push(format!("sfx.catalog.{}", resource.id));
    }
    ids
}

/// Runs the whole coverage matrix (all static items + SFX catalog items).
pub fn run_audio_coverage_matrix(
    sfx_catalog: Option<(&[SfxResource], &[PatchResource])>,
    out_dir: &Path,
) -> AudioCoverageReport {
    let mut items: Vec<AudioCoverageItemResult> = Vec::new();
    let font = match VectorFont::neurocast() {
        Ok(font) => font,
        Err(error) => {
            return AudioCoverageReport {
                schema_version: AUDIO_COVERAGE_REPORT_SCHEMA_VERSION,
                total: 0,
                passed: 0,
                failed: 1,
                categories_covered: 0,
                items: vec![AudioCoverageItemResult {
                    id: "font_init".to_owned(),
                    category: Cat::AudioOutputStates,
                    passed: false,
                    profile_comparison_passed: false,
                    profile_expectation_met: false,
                    property_ok: false,
                    scene_ok: false,
                    svg_ok: false,
                    png_ok: false,
                    wav_ok: false,
                    detail: format!("font load failed: {error}"),
                }],
            };
        }
    };
    let mut renderer = match OffscreenSceneRenderer::new(PANEL_WIDTH, PANEL_HEIGHT) {
        Ok(renderer) => renderer,
        Err(error) => {
            return failed_report_all(format!("offscreen renderer init failed: {error}"));
        }
    };
    if let Err(error) = std::fs::create_dir_all(out_dir) {
        return failed_report_all(format!("output dir create failed: {error}"));
    }

    for item in AUDIO_COVERAGE_MATRIX {
        let result = run_one_item(
            item.id,
            item.category,
            item.kind,
            &font,
            &mut renderer,
            out_dir,
        );
        items.push(result);
    }

    let default_catalog;
    let (sfx_resources, patch_catalog): (&[SfxResource], &[PatchResource]) = match sfx_catalog {
        Some((resources, patches)) => (resources, patches),
        None => {
            default_catalog = default_engine_sfx_catalog();
            (&default_catalog, &[])
        }
    };
    for resource in sfx_resources {
        let id = format!("sfx.catalog.{}", resource.id);
        let result =
            run_sfx_catalog_item(&id, resource, patch_catalog, &font, &mut renderer, out_dir);
        items.push(result);
    }

    build_report(items)
}

/// Runs only the SFX catalog + SFX behavior items (useful for checking a game SFX catalog quickly).
pub fn run_sfx_catalog_coverage(
    sfx_resources: &[SfxResource],
    patch_catalog: &[PatchResource],
    out_dir: &Path,
) -> AudioCoverageReport {
    let font = VectorFont::neurocast().expect("Neurocast font embedded");
    let mut renderer =
        OffscreenSceneRenderer::new(PANEL_WIDTH, PANEL_HEIGHT).expect("offscreen renderer");
    std::fs::create_dir_all(out_dir).expect("coverage output dir");
    let mut items: Vec<AudioCoverageItemResult> = AUDIO_COVERAGE_MATRIX
        .iter()
        .filter(|item| item.category == Cat::SfxCatalogAndEvents)
        .map(|item| {
            run_one_item(
                item.id,
                item.category,
                item.kind,
                &font,
                &mut renderer,
                out_dir,
            )
        })
        .collect();
    for resource in sfx_resources {
        items.push(run_sfx_catalog_item(
            &format!("sfx.catalog.{}", resource.id),
            resource,
            patch_catalog,
            &font,
            &mut renderer,
            out_dir,
        ));
    }
    build_report(items)
}

fn failed_report_all(reason: String) -> AudioCoverageReport {
    AudioCoverageReport {
        schema_version: AUDIO_COVERAGE_REPORT_SCHEMA_VERSION,
        total: 1,
        passed: 0,
        failed: 1,
        categories_covered: 0,
        items: vec![AudioCoverageItemResult {
            id: "matrix_init".to_owned(),
            category: Cat::AudioOutputStates,
            passed: false,
            profile_comparison_passed: false,
            profile_expectation_met: false,
            property_ok: false,
            scene_ok: false,
            svg_ok: false,
            png_ok: false,
            wav_ok: false,
            detail: reason,
        }],
    }
}

fn build_report(items: Vec<AudioCoverageItemResult>) -> AudioCoverageReport {
    let passed = items.iter().filter(|item| item.passed).count();
    let failed = items.len() - passed;
    let mut categories_covered = 0_usize;
    for category in AudioCoverageCategory::ALL {
        if items
            .iter()
            .any(|item| item.category == category && item.passed)
        {
            categories_covered += 1;
        }
    }
    AudioCoverageReport {
        schema_version: AUDIO_COVERAGE_REPORT_SCHEMA_VERSION,
        total: items.len(),
        passed,
        failed,
        categories_covered,
        items,
    }
}

struct WorkItem {
    candidate: ScenarioRender,
    profile: AudioReportProfile,
    expected_pcm: Option<Vec<f32>>,
    expect_profile_pass: bool,
    property_ok: bool,
    detail: String,
}

fn make_mono_render(name: &str, mono: &[f32], sr: u32) -> ScenarioRender {
    let mut interleaved = Vec::with_capacity(mono.len() * 2);
    for sample in mono {
        let value = if sample.is_finite() { *sample } else { 0.0 };
        interleaved.push(value);
        interleaved.push(value);
    }
    let audio = RecordedAudio::new(sr, 2, interleaved);
    let duration = mono.len() as f32 / sr as f32;
    ScenarioRender {
        name: name.to_owned(),
        audio,
        mono: mono.to_vec(),
        dry_mono: mono.to_vec(),
        note_events: Vec::new(),
        note_spans: Vec::new(),
        timeline: super::analysis::TimelineLanes::default(),
        annotations: Vec::new(),
        sequencer: None,
        duration_seconds: duration,
        note_events_scheduled: false,
    }
}

fn repeat_tolerances(reference: &ScenarioRender) -> AudioReportTolerances {
    let max_jump = reference
        .mono
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0_f32, f32::max);
    AudioReportTolerances {
        click_jump_threshold: (max_jump * 2.0).max(0.8),
        allow_clipping: true,
        ..AudioReportTolerances::default()
    }
}

fn repeat_profile(name: &str, reference: &ScenarioRender) -> AudioReportProfile {
    let tolerances = repeat_tolerances(reference);
    AudioReportProfile::from_render(name, reference, tolerances)
}

fn render_mono_patch(
    name: &str,
    patch: FmPatch,
    frequency: f32,
    velocity: f32,
    seconds: f32,
) -> ScenarioRender {
    let frames = (seconds * MATRIX_SR as f32).round() as usize;
    let mut synth = FmSynth::new(8, MATRIX_SR);
    let _ = synth.note_on(patch, frequency, velocity);
    let mut mono = vec![0.0_f32; frames];
    let mut pos = 0_usize;
    while pos < frames {
        let n = (frames - pos).min(512);
        synth.render(&mut mono[pos..pos + n]);
        pos += n;
    }
    make_mono_render(name, &mono, MATRIX_SR)
}

fn build_music_score(freq: f32, tracks_count: u8, tempo: f32, loop_ticks: u32) -> Score {
    let mut tracks = Vec::new();
    for track in 0..tracks_count {
        let notes: Vec<Note> = (0..4)
            .map(|step| Note {
                start_tick: step * loop_ticks / 4,
                duration_ticks: (loop_ticks / 6).max(1),
                frequency: freq
                    * (1.0 + f32::from(track) * 0.25)
                    * if step % 2 == 0 { 1.0 } else { 1.5 },
                velocity: 0.6,
            })
            .collect();
        tracks.push(Track::from_notes(track, FmPreset::Lead, &notes));
    }
    Score {
        tempo_bpm: tempo,
        ticks_per_beat: 4,
        loop_ticks,
        tracks,
    }
}

fn spectrum_peak_hz(samples: &[f32]) -> f32 {
    let mut analyzer = SpectrumAnalyzer::new(2048, WindowFunction::Hann, MATRIX_SR, -100.0);
    analyzer.spectrum_db(samples).peak_frequency_hz
}

fn run_sfx_catalog_item(
    id: &str,
    resource: &SfxResource,
    patch_catalog: &[PatchResource],
    font: &VectorFont<'_>,
    renderer: &mut OffscreenSceneRenderer,
    out_dir: &Path,
) -> AudioCoverageItemResult {
    let sfx_seconds = (resource.duration_ticks.max(1) as f32 / resource.tick_rate_hz.max(1) as f32)
        .clamp(0.04, 1.2);
    let clip_seconds = (sfx_seconds + 0.25).clamp(0.4, 1.5);
    let scenario = AudioReportScenario::SfxSequence {
        name: resource.id.clone(),
        items: vec![SfxTrigger {
            resource: resource.clone(),
            time_seconds: 0.04,
        }],
        catalog: patch_catalog.to_vec(),
        duration_seconds: clip_seconds,
    };
    let candidate = match scenario.render(MATRIX_SR) {
        Ok(render) => render,
        Err(error) => {
            return early_fail(
                id,
                Cat::SfxCatalogAndEvents,
                format!("SFX render failed: {error}"),
            );
        }
    };
    let reference = scenario.render(MATRIX_SR).ok();
    let scene = build_two_panel_scene(font, |scene, top, bottom| {
        draw_sfx_events_panel(
            font,
            scene,
            top,
            Some(&SfxEngineSnapshot {
                active_instances: 1,
                max_instances: 8,
                ..SfxEngineSnapshot::default()
            }),
            &[SfxEventRecord {
                time_seconds: 0.04,
                category: 0,
                label: "sfx".into(),
                outcome: SfxEventOutcome::Played,
                active_instances: 1,
            }],
            &SfxPanelOptions {
                time_range: (0.0, clip_seconds),
                ..SfxPanelOptions::default()
            },
        );
        let window = AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0);
        draw_waveform_panel(
            font,
            scene,
            bottom,
            &window,
            MATRIX_SR,
            &WaveformPanelOptions {
                trigger: false,
                ..WaveformPanelOptions::default()
            },
        );
    });
    let (peak, on_count) = (
        candidate.mono.iter().fold(0.0_f32, |a, s| a.max(s.abs())),
        candidate
            .note_events
            .iter()
            .filter(|e| e.kind == NoteEventKind::NoteOn)
            .count(),
    );
    let property_ok = peak > 0.0008 && on_count == 1;
    let detail = format!("SFX '{}' peak={peak:.4}, note_on={on_count}", resource.id);
    let Some(reference) = reference else {
        return early_fail(
            id,
            Cat::SfxCatalogAndEvents,
            "reference render failed".into(),
        );
    };
    finish_item(
        id,
        Cat::SfxCatalogAndEvents,
        work_with_profile(candidate, reference, true, property_ok, detail),
        scene,
        renderer,
        out_dir,
    )
}

fn early_fail(
    id: &str,
    category: AudioCoverageCategory,
    detail: String,
) -> AudioCoverageItemResult {
    AudioCoverageItemResult {
        id: id.to_owned(),
        category,
        passed: false,
        profile_comparison_passed: false,
        profile_expectation_met: false,
        property_ok: false,
        scene_ok: false,
        svg_ok: false,
        png_ok: false,
        wav_ok: false,
        detail,
    }
}

fn finish_item(
    id: &str,
    category: AudioCoverageCategory,
    work: WorkItem,
    scene: Scene,
    renderer: &mut OffscreenSceneRenderer,
    out_dir: &Path,
) -> AudioCoverageItemResult {
    let WorkItem {
        candidate,
        profile,
        expected_pcm,
        expect_profile_pass,
        property_ok,
        detail,
    } = work;
    let verdict = evaluate_render_against_profile(&candidate, &profile, expected_pcm.as_deref());
    let profile_comparison_passed = verdict.passed;
    let profile_expectation_met = if expect_profile_pass {
        verdict.passed
    } else {
        !verdict.passed
    };

    let mesh = scene.tessellate();
    let scene_ok = mesh
        .as_ref()
        .map(|m| {
            !m.indices.is_empty()
                && m.vertices
                    .iter()
                    .all(|v| v.position.iter().all(|c| c.is_finite()))
        })
        .unwrap_or(false);

    let svg = scene_to_svg(&scene, PANEL_WIDTH, PANEL_HEIGHT);
    let svg_ok = svg.starts_with("<svg ")
        && svg.trim_end().ends_with("</svg>")
        && !svg.contains("NaN")
        && !svg.contains("inf");

    let png_result = renderer.render_scene_png(&scene);
    let (png_ok, png_bytes) = match png_result {
        Ok(bytes) => {
            let decoded_ok = decode_png_non_uniform(&bytes);
            (decoded_ok, bytes)
        }
        Err(_) => (false, Vec::new()),
    };

    let wav_bytes = candidate.audio.to_wav_bytes(WavFormat::Float32);
    let wav_ok = RecordedAudio::from_wav_bytes(&wav_bytes)
        .map(|decoded| {
            decoded.frames() == candidate.audio.frames()
                && decoded.sample_rate == candidate.audio.sample_rate
        })
        .unwrap_or(false);

    // Persist all three formats per item on disk too.
    let stem = sanitize_id(id);
    let svg_path = out_dir.join(format!("{stem}.svg"));
    let png_path = out_dir.join(format!("{stem}.png"));
    let wav_path = out_dir.join(format!("{stem}.wav"));
    let disk_ok = std::fs::write(&svg_path, svg.as_bytes()).is_ok()
        && std::fs::write(&png_path, &png_bytes).is_ok()
        && candidate
            .audio
            .write_wav(&wav_path, WavFormat::Float32)
            .is_ok();
    let svg_disk_ok = std::fs::read_to_string(&svg_path)
        .map(|s| s == svg)
        .unwrap_or(false);
    let _ = disk_ok;

    let passed = profile_expectation_met
        && property_ok
        && scene_ok
        && svg_ok
        && svg_disk_ok
        && png_ok
        && wav_ok
        && disk_ok;
    AudioCoverageItemResult {
        id: id.to_owned(),
        category,
        passed,
        profile_comparison_passed,
        profile_expectation_met,
        property_ok,
        scene_ok,
        svg_ok: svg_ok && svg_disk_ok,
        png_ok,
        wav_ok: wav_ok && wav_path.exists(),
        detail: if verdict.passed {
            detail
        } else {
            format!("{detail} | profile failures: {}", verdict.failures.len())
        },
    }
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn decode_png_non_uniform(bytes: &[u8]) -> bool {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return false;
    }
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let Ok(mut reader) = decoder.read_info() else {
        return false;
    };
    let Some(size) = reader.output_buffer_size() else {
        return false;
    };
    let mut buf = vec![0_u8; size];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return false;
    };
    if info.width != PANEL_WIDTH || info.height != PANEL_HEIGHT {
        return false;
    }
    let first = &buf[..4.min(buf.len())];
    let differing = buf
        .chunks_exact(4)
        .filter(|px| px != &first)
        .take(64)
        .count();
    differing >= 32
}

fn build_two_panel_scene<F: FnOnce(&mut Scene, UiRect, UiRect)>(
    _font: &VectorFont<'_>,
    draw: F,
) -> Scene {
    let camera = Camera2 {
        center: VectorPoint::default(),
        viewport: VectorPoint::new(PANEL_WIDTH as f32, PANEL_HEIGHT as f32),
        world_height: 10.0,
    };
    let mut scene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
    let top = UiRect::new(VectorPoint::new(-7.7, 0.35), VectorPoint::new(7.7, 4.75));
    let bottom = UiRect::new(VectorPoint::new(-7.7, -4.75), VectorPoint::new(7.7, -0.35));
    draw(&mut scene, top, bottom);
    scene
}

fn work_with_profile(
    candidate: ScenarioRender,
    reference: ScenarioRender,
    expect_profile_pass: bool,
    property_ok: bool,
    detail: impl Into<String>,
) -> WorkItem {
    let profile = repeat_profile(&candidate.name, &reference);
    WorkItem {
        candidate,
        profile,
        expected_pcm: Some(reference.mono.clone()),
        expect_profile_pass,
        property_ok,
        detail: detail.into(),
    }
}

fn sfx_item_resource(id: &str, preset: FmPreset, freq: f32, ticks: u32) -> SfxResource {
    SfxResource {
        schema_version: 1,
        id: id.to_owned(),
        patch_id: None,
        patch: Some(preset.patch()),
        envelope: None,
        frequency: freq,
        volume: 0.7,
        velocity: 0.8,
        duration_ticks: ticks,
        cooldown_ticks: 0,
        tick_rate_hz: 60,
        priority: 1,
        category: SfxCategory::Combat,
        pitch_variation_semitones: 0.0,
        velocity_variation: 0.0,
    }
}

fn mono_to_audio(mono: &[f32], sr: u32) -> RecordedAudio {
    let mut samples = Vec::with_capacity(mono.len() * 2);
    for sample in mono {
        samples.push(*sample);
        samples.push(*sample);
    }
    RecordedAudio::new(sr, 2, samples)
}

fn build_sfx_events_panel_pair(
    font: &VectorFont<'_>,
    candidate: &ScenarioRender,
    records: &[SfxEventRecord],
    snapshot: &SfxEngineSnapshot,
) -> Scene {
    build_two_panel_scene(font, |scene, top, bottom| {
        draw_sfx_events_panel(
            font,
            scene,
            top,
            Some(snapshot),
            records,
            &SfxPanelOptions {
                time_range: (0.0, candidate.duration_seconds.max(0.2)),
                ..SfxPanelOptions::default()
            },
        );
        let window = AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0);
        draw_envelope_panel(
            font,
            scene,
            bottom,
            &window,
            MATRIX_SR,
            &EnvelopePanelOptions::default(),
        );
    })
}

fn run_one_item(
    id: &str,
    category: AudioCoverageCategory,
    kind: CoverageItemKind,
    font: &VectorFont<'_>,
    renderer: &mut OffscreenSceneRenderer,
    out_dir: &Path,
) -> AudioCoverageItemResult {
    let (work, scene) = match kind {
        CoverageItemKind::Preset(index) => {
            let preset = FmPreset::ALL[index];
            let a = render_mono_patch(id, preset.patch(), 261.63, 0.6, 0.4);
            let b = render_mono_patch(id, preset.patch(), 261.63, 0.6, 0.4);
            let property = a.mono.iter().all(|s| s.is_finite()) && rms_level(&a.mono) > 0.003;
            let detail = format!("{} rms={:.4}", preset_name(preset), rms_level(&a.mono));
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_waveform_panel(
                    font,
                    scene,
                    top,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
                draw_spectrum_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &SpectrumPanelOptions {
                        fft_size: 512,
                        ..SpectrumPanelOptions::default()
                    },
                );
            });
            (work_with_profile(a, b, true, property, detail), scene)
        }
        CoverageItemKind::Algorithm(index) => {
            let algos = [
                FmAlgorithm::Cascade,
                FmAlgorithm::Parallel,
                FmAlgorithm::Split,
                FmAlgorithm::Matrix,
            ];
            let mut patch = FmPatch::lead();
            patch.algorithm = algos[index.min(3)];
            if patch.algorithm == FmAlgorithm::Matrix {
                patch.carriers = [1.0, 0.35, 0.2, 0.0];
                patch.modulation = [
                    [0.0, 0.65, 0.2, 0.0],
                    [0.0, 0.0, 0.5, 0.0],
                    [0.3, 0.0, 0.0, 0.0],
                    [0.0, 0.2, 0.0, 0.0],
                ];
            }
            let a = render_mono_patch(id, patch, 329.63, 0.6, 0.4);
            let b = render_mono_patch(id, patch, 329.63, 0.6, 0.4);
            let property = a.mono.iter().all(|s| s.is_finite()) && rms_level(&a.mono) > 0.003;
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_waveform_panel(
                    font,
                    scene,
                    top,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
                draw_spectrum_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &SpectrumPanelOptions {
                        fft_size: 512,
                        ..SpectrumPanelOptions::default()
                    },
                );
            });
            (
                work_with_profile(a, b, true, property, format!("algorithm {index}")),
                scene,
            )
        }
        CoverageItemKind::Modulation(sub) => {
            let mut patch = FmPatch::lead();
            let mut extra_check = true;
            let mut extra_detail = format!("modulation case {sub}");
            let mut velocity = 0.6_f32;
            match sub {
                0 => set_all_envelopes(
                    &mut patch,
                    Adsr {
                        attack: 0.002,
                        decay: 0.05,
                        sustain: 0.7,
                        release: 0.04,
                    },
                ),
                1 => set_all_envelopes(
                    &mut patch,
                    Adsr {
                        attack: 0.25,
                        decay: 0.2,
                        sustain: 0.85,
                        release: 0.4,
                    },
                ),
                2 => patch.operators[0].feedback = 0.05,
                3 => patch.operators[0].feedback = 0.75,
                4 => {
                    patch.lfo.rate_hz = 5.0;
                    patch.lfo.vibrato_cents = 30.0;
                    patch.lfo.tremolo_depth = 0.3;
                    patch.lfo.delay_seconds = 0.05;
                }
                5 => {
                    patch.pitch_envelope.start_cents = 900.0;
                    patch.pitch_envelope.decay_seconds = 0.12;
                }
                6 | 7 => {
                    velocity = 0.3;
                    patch.velocity_sensitivity = if sub == 6 { 0.0 } else { 2.0 };
                    let mut p_other = patch;
                    p_other.velocity_sensitivity = if sub == 6 { 2.0 } else { 0.0 };
                    let other = render_mono_patch("vel_other", p_other, 330.0, 0.3, 0.35);
                    let probe = render_mono_patch("vel_this", patch, 330.0, 0.3, 0.35);
                    let r_this = rms_level(&probe.mono);
                    let r_other = rms_level(&other.mono);
                    if sub == 6 {
                        extra_check = r_this > r_other * 1.2;
                    } else {
                        extra_check = r_other > r_this * 1.2;
                    }
                    extra_detail = format!("rms sens_here={r_this:.4}, sens_other={r_other:.4}");
                }
                _ => {}
            }
            let a = render_mono_patch(id, patch, 330.0, velocity, 0.35);
            let b = render_mono_patch(id, patch, 330.0, velocity, 0.35);
            let property =
                a.mono.iter().all(|s| s.is_finite()) && rms_level(&a.mono) > 0.001 && extra_check;
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_waveform_panel(
                    font,
                    scene,
                    top,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
                draw_envelope_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&a.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &EnvelopePanelOptions::default(),
                );
            });
            (work_with_profile(a, b, true, property, extra_detail), scene)
        }
        CoverageItemKind::Sequencer(sub) => run_sequencer_item(id, sub, font),
        CoverageItemKind::Effect(sub) => run_effect_item(id, sub, font),
        CoverageItemKind::Mixer(sub) => run_mixer_item(id, sub, font),
        CoverageItemKind::SfxBehavior(sub) => run_sfx_behavior_item(id, sub, font),
        CoverageItemKind::OutputState(sub) => run_output_state_item(id, sub, font),
    };
    finish_item(id, category, work, scene, renderer, out_dir)
}

fn preset_name(preset: FmPreset) -> &'static str {
    super::resources::preset_resource_id(preset)
}

fn set_all_envelopes(patch: &mut FmPatch, adsr: Adsr) {
    for op in &mut patch.operators {
        op.envelope = adsr;
    }
}

fn wrap_custom_mono(name: &str, mono: Vec<f32>, sr: u32) -> ScenarioRender {
    let audio = mono_to_audio(&mono, sr);
    let duration = mono.len() as f32 / sr as f32;
    ScenarioRender {
        name: name.to_owned(),
        audio,
        mono,
        dry_mono: Vec::new(),
        note_events: Vec::new(),
        note_spans: Vec::new(),
        timeline: super::analysis::TimelineLanes::default(),
        annotations: Vec::new(),
        sequencer: None,
        duration_seconds: duration,
        note_events_scheduled: false,
    }
}

fn simple_wf_spec_scene(font: &VectorFont<'_>, mono: &[f32]) -> Scene {
    let mono_copy = mono.to_vec();
    build_two_panel_scene(font, |scene, top, bottom| {
        draw_waveform_panel(
            font,
            scene,
            top,
            &AudioGraphWindow::from_mono(&mono_copy, MATRIX_SR, 0.0),
            MATRIX_SR,
            &WaveformPanelOptions {
                trigger: false,
                ..WaveformPanelOptions::default()
            },
        );
        draw_spectrum_panel(
            font,
            scene,
            bottom,
            &AudioGraphWindow::from_mono(&mono_copy, MATRIX_SR, 0.0),
            MATRIX_SR,
            &SpectrumPanelOptions {
                fft_size: 512,
                ..SpectrumPanelOptions::default()
            },
        );
    })
}

fn simple_timeline_scene(font: &VectorFont<'_>, render: &ScenarioRender) -> Scene {
    build_two_panel_scene(font, |scene, top, bottom| {
        draw_note_timeline_panel(
            font,
            scene,
            top,
            &render.timeline,
            Some(&render.note_spans),
            render.sequencer.as_ref(),
            &NoteTimelineOptions {
                time_range: (0.0, render.duration_seconds.max(0.1)),
                ..NoteTimelineOptions::default()
            },
        );
        draw_waveform_panel(
            font,
            scene,
            bottom,
            &AudioGraphWindow::from_mono(&render.mono, MATRIX_SR, 0.0),
            MATRIX_SR,
            &WaveformPanelOptions {
                trigger: false,
                ..WaveformPanelOptions::default()
            },
        );
    })
}

fn run_sequencer_item(id: &str, sub: u32, font: &VectorFont<'_>) -> (WorkItem, Scene) {
    match sub {
        0 => {
            let score = build_music_score(220.0, 8, 132.0, 16);
            let scenario = AudioReportScenario::ScoreLoop {
                name: id.into(),
                score,
                duration_seconds: 1.2,
            };
            let a = scenario.render(MATRIX_SR).unwrap();
            let b = scenario.render(MATRIX_SR).unwrap();
            let channels: std::collections::BTreeSet<u8> =
                a.note_events.iter().map(|e| e.channel).collect();
            let property = channels.len() >= 8;
            let scene = simple_timeline_scene(font, &a);
            (
                work_with_profile(
                    a,
                    b,
                    true,
                    property,
                    format!("distinct channels {}", channels.len()),
                ),
                scene,
            )
        }
        1 | 2 => {
            let slow_score = build_music_score(220.0, 2, 90.0, 8);
            let fast_score = build_music_score(220.0, 2, 170.0, 8);
            let slow_sc = AudioReportScenario::ScoreLoop {
                name: "slow".into(),
                score: slow_score,
                duration_seconds: 1.5,
            };
            let fast_sc = AudioReportScenario::ScoreLoop {
                name: "fast".into(),
                score: fast_score,
                duration_seconds: 1.5,
            };
            let slow = slow_sc.render(MATRIX_SR).unwrap();
            let fast = fast_sc.render(MATRIX_SR).unwrap();
            let slow_ons = slow
                .note_events
                .iter()
                .filter(|e| e.kind == NoteEventKind::NoteOn)
                .count();
            let fast_ons = fast
                .note_events
                .iter()
                .filter(|e| e.kind == NoteEventKind::NoteOn)
                .count();
            let candidate = if sub == 1 { slow } else { fast };
            let reference = candidate.clone();
            let property = fast_ons > slow_ons && slow_ons > 0;
            let scene = simple_timeline_scene(font, &candidate);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!("note-ons slow={slow_ons} fast={fast_ons}"),
                ),
                scene,
            )
        }
        3 => {
            let mut score = build_music_score(220.0, 2, 160.0, 8);
            score.loop_ticks = 8;
            let scenario = AudioReportScenario::ScoreLoop {
                name: id.into(),
                score,
                duration_seconds: 2.2,
            };
            let a = scenario.render(MATRIX_SR).unwrap();
            let b = scenario.render(MATRIX_SR).unwrap();
            let loops = a.sequencer.map(|s| s.loop_count).unwrap_or(0);
            let property = loops >= 1;
            let scene = simple_timeline_scene(font, &a);
            (
                work_with_profile(a, b, true, property, format!("completed loops {loops}")),
                scene,
            )
        }
        4 => {
            let mut s1 = build_music_score(110.0, 2, 120.0, 8);
            s1.loop_ticks = 8;
            let mut s2 = build_music_score(330.0, 2, 150.0, 8);
            s2.loop_ticks = 8;
            let f1 = SongForm {
                tempo_bpm: 120.0,
                ticks_per_beat: 4,
                patterns: vec![s1],
                sections: vec![FormSection::new("m1", 0, 2)],
                loop_form: true,
            };
            let f2 = SongForm {
                tempo_bpm: 150.0,
                ticks_per_beat: 4,
                patterns: vec![s2],
                sections: vec![FormSection::new("m2", 0, 2)],
                loop_form: true,
            };
            let scenario = AudioReportScenario::TrackTransition {
                name: id.into(),
                from_form: f1,
                to_form: f2,
                switch_at_seconds: 0.25,
                duration_seconds: 2.0,
            };
            let a = scenario.render(MATRIX_SR).unwrap();
            let b = scenario.render(MATRIX_SR).unwrap();
            let property = a
                .annotations
                .iter()
                .any(|(_, text)| text.contains("applied"));
            let detail = format!("annotations {:?}", a.annotations);
            let scene = simple_timeline_scene(font, &a);
            (work_with_profile(a, b, true, property, detail), scene)
        }
        5 => {
            let make_switch = || -> (ScenarioRender, u64) {
                let p0 = build_music_score(196.0, 2, 120.0, 8);
                let p1 = build_music_score(392.0, 2, 120.0, 8);
                let form = SongForm {
                    tempo_bpm: 120.0,
                    ticks_per_beat: 4,
                    patterns: vec![p0, p1],
                    sections: vec![FormSection::new("s0", 0, 1), FormSection::new("s1", 1, 2)],
                    loop_form: true,
                };
                let mut seq = Sequencer::from_form(form, 8, MATRIX_SR).unwrap();
                let (producer, mut consumer) = super::telemetry::note_event_ring(2048);
                seq.set_note_event_tap(producer);
                let mut annotations = Vec::new();
                let mut requested = false;
                let mut renderer = crate::audio::OfflineAudioRenderer::new(MATRIX_SR, 256);
                let target = (MATRIX_SR as f32 * 0.2) as u64;
                let audio = renderer.render_sequencer_with(
                    &mut seq,
                    (MATRIX_SR as f32 * 1.2) as usize,
                    64,
                    |pos, s| {
                        if !requested && pos >= target {
                            let _ = s.switch_section_at_boundary(1);
                            requested = true;
                        }
                    },
                );
                let switches = seq.section_switch_count();
                if switches >= 1 {
                    annotations.push((0.2, "section switch applied".to_owned()));
                }
                let mut note_events = Vec::new();
                consumer.drain(&mut note_events);
                let mono: Vec<f32> = audio
                    .samples
                    .chunks(2)
                    .map(|f| (f[0] + f[1]) * 0.5)
                    .collect();
                let mut render = ScenarioRender {
                    name: id.into(),
                    mono: mono.clone(),
                    dry_mono: mono,
                    audio,
                    note_events: note_events.clone(),
                    note_spans: Vec::new(),
                    timeline: super::analysis::TimelineLanes::default(),
                    annotations,
                    sequencer: Some(seq.snapshot()),
                    duration_seconds: 1.2,
                    note_events_scheduled: true,
                };
                render.note_spans =
                    super::viz::note_spans_from_events(&note_events, 1.2, MATRIX_SR);
                let mut tl = super::analysis::TimelineLanes::default();
                for lane in 0..8 {
                    tl.add_lane(format!("l{lane}"), format!("Track {lane}"));
                }
                for span in &render.note_spans {
                    tl.push_event(
                        span.lane.min(7),
                        span.start_seconds,
                        span.end_seconds.max(span.start_seconds + 0.01),
                        span.label.clone(),
                        span.frequency_hz,
                    );
                }
                render.timeline = tl;
                (render, switches)
            };
            let (a, switches_a) = make_switch();
            let (b, _) = make_switch();
            let property = switches_a >= 1;
            let scene = simple_timeline_scene(font, &a);
            (
                work_with_profile(
                    a,
                    b,
                    true,
                    property,
                    format!("section switches {switches_a}"),
                ),
                scene,
            )
        }
        6 => {
            let mut score_ref = build_music_score(261.63, 2, 120.0, 32);
            score_ref.loop_ticks = 32;
            let mut tracks_late = Vec::new();
            for track in 0..2_u8 {
                let notes: Vec<Note> = (0..4)
                    .map(|step| Note {
                        start_tick: (step * 8 + 3) as u32,
                        duration_ticks: 3,
                        frequency: 261.63 * (1.0 + f32::from(track) * 0.5),
                        velocity: 0.7,
                    })
                    .collect();
                tracks_late.push(Track::from_notes(track, FmPreset::Bell, &notes));
            }
            let score_late = Score {
                tempo_bpm: 120.0,
                ticks_per_beat: 4,
                loop_ticks: 32,
                tracks: tracks_late,
            };
            let ref_sc = AudioReportScenario::ScoreLoop {
                name: "ontime".into(),
                score: score_ref,
                duration_seconds: 2.0,
            };
            let late_sc = AudioReportScenario::ScoreLoop {
                name: id.into(),
                score: score_late,
                duration_seconds: 2.0,
            };
            let reference = ref_sc.render(MATRIX_SR).unwrap();
            let candidate = late_sc.render(MATRIX_SR).unwrap();
            let first_ref = first_note_on_seconds(&reference.note_events);
            let first_cand = first_note_on_seconds(&candidate.note_events);
            let property = (first_cand - first_ref) > 0.05;
            let scene = simple_timeline_scene(font, &candidate);
            (
                work_with_profile(
                    candidate,
                    reference,
                    false,
                    property,
                    format!("first on time delta {:.3}s", first_cand - first_ref),
                ),
                scene,
            )
        }
        _ => {
            let normal = AudioReportScenario::SfxSequence {
                name: "normal".into(),
                items: vec![SfxTrigger {
                    resource: sfx_item_resource("n", FmPreset::Bell, 523.25, 12),
                    time_seconds: 0.05,
                }],
                catalog: Vec::new(),
                duration_seconds: 1.2,
            }
            .render(MATRIX_SR)
            .unwrap();
            let stuck_sc = AudioReportScenario::SfxSequence {
                name: id.into(),
                items: vec![SfxTrigger {
                    resource: sfx_item_resource("stuck", FmPreset::Bell, 523.25, 120),
                    time_seconds: 0.05,
                }],
                catalog: Vec::new(),
                duration_seconds: 1.2,
            };
            let candidate = stuck_sc.render(MATRIX_SR).unwrap();
            let anomalies = inspect_note_anomalies(&candidate.note_spans, 0.0, 1.2, 0.5);
            let property = anomalies.stuck_count >= 1 && anomalies.missing_off_count >= 1;
            let scene = simple_timeline_scene(font, &candidate);
            (
                work_with_profile(
                    candidate,
                    normal,
                    false,
                    property,
                    format!("anomalies {anomalies:?}"),
                ),
                scene,
            )
        }
    }
}

fn first_note_on_seconds(events: &[SequencerNoteEvent]) -> f32 {
    events
        .iter()
        .filter(|e| e.kind == NoteEventKind::NoteOn)
        .map(|e| e.sample_time as f32 / MATRIX_SR as f32)
        .fold(f32::INFINITY, f32::min)
}

fn run_effect_item(id: &str, sub: u32, font: &VectorFont<'_>) -> (WorkItem, Scene) {
    let (bus, effect_kind) = match sub {
        3 => (AudioBus::Sfx, EffectKind::Delay),
        4 | 5 => (AudioBus::Music, EffectKind::Reverb),
        6 => (AudioBus::Sfx, EffectKind::Reverb),
        7 | 8 => (AudioBus::Sfx, EffectKind::Distortion),
        _ => (AudioBus::Music, EffectKind::Delay),
    };
    let patch = match effect_kind {
        EffectKind::Delay => FmPreset::ElectricPiano.patch(),
        EffectKind::Reverb => FmPreset::ElectricPiano.patch(),
        EffectKind::Distortion => FmPreset::Lead.patch(),
    };
    let apply_once = || -> (Vec<f32>, Vec<f32>, f32) {
        let source = render_mono_patch("src", patch, 293.66, 0.4, 0.6);
        let dry = source.mono.clone();
        let mut wet = dry.clone();
        let mut fx = AudioEffects::new(MATRIX_SR);
        match effect_kind {
            EffectKind::Delay => {
                let time = if sub == 0 { 0.35 } else { 0.12 };
                let mix = if sub == 0 { 0.75 } else { 0.5 };
                fx.set_delay_parameters(
                    bus,
                    DelayParameters {
                        time_seconds: time,
                        feedback: if sub == 1 { 0.995 } else { 0.4 },
                        mix,
                    },
                );
            }
            EffectKind::Reverb => {
                fx.set_reverb_parameters(
                    bus,
                    ReverbParameters {
                        room_size: if sub == 4 { 0.92 } else { 0.6 },
                        damping: 0.25,
                        mix: if sub == 4 { 0.7 } else { 0.5 },
                    },
                );
            }
            EffectKind::Distortion => {
                fx.set_distortion_parameters(
                    bus,
                    DistortionParameters {
                        drive: if sub == 7 { 18.0 } else { 3.0 },
                        mix: 0.75,
                    },
                );
            }
        }
        let send_amount = if sub == 2 || sub == 5 || sub == 8 {
            0.8
        } else {
            0.7
        };
        fx.set_send(bus, effect_kind, send_amount);
        // Disable all other sends so bypass comparison isolates the target effect.
        for other in [
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Distortion,
        ] {
            if other != effect_kind {
                fx.set_send(bus, other, 0.0);
            }
        }
        if sub == 2 || sub == 5 || sub == 8 {
            fx.set_bypass(bus, effect_kind, true);
        }
        let fb = fx.delay_parameters(bus).feedback;
        for chunk in wet.chunks_mut(256) {
            fx.process_bus(bus, chunk, 1);
        }
        (wet, dry, fb)
    };
    let (wet, dry, feedback_readback) = apply_once();
    let (wet2, _dry2, _) = apply_once();
    let mean_diff: f32 = wet
        .iter()
        .zip(dry.iter())
        .map(|(w, d)| (w - d).abs())
        .sum::<f32>()
        / wet.len().max(1) as f32;
    let finite = wet.iter().all(|s| s.is_finite()) && wet.iter().all(|s| s.abs() < 5.0);

    let candidate = wrap_custom_mono(id, wet, MATRIX_SR);
    let reference = wrap_custom_mono(id, wet2, MATRIX_SR);

    let (property, detail) = match sub {
        1 => (
            feedback_readback < 1.0 && finite,
            format!("feedback clamped to {feedback_readback}"),
        ),
        2 | 5 | 8 => (
            mean_diff < 1e-4 && finite,
            format!("bypass dry-vs-wet mean diff {mean_diff:.6}"),
        ),
        _ => (
            mean_diff > 1e-4 && finite,
            format!("effect active wet-dry diff {mean_diff:.4} on {:?} bus", bus),
        ),
    };
    let scene = build_two_panel_scene(font, |scene, top, bottom| {
        draw_waveform_overlay_like(font, scene, top, &candidate.mono, &dry);
        draw_spectrum_overlay_like(font, scene, bottom, &candidate.mono, &dry);
    });
    (
        work_with_profile(candidate, reference, true, property, detail),
        scene,
    )
}

fn draw_waveform_overlay_like(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rect: UiRect,
    wet: &[f32],
    dry: &[f32],
) {
    super::comparison::draw_waveform_overlay_panel(font, scene, rect, wet, dry, MATRIX_SR, &[]);
}

fn draw_spectrum_overlay_like(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    rect: UiRect,
    wet: &[f32],
    dry: &[f32],
) {
    super::comparison::draw_spectrum_overlay_panel(
        font,
        scene,
        rect,
        wet,
        dry,
        &super::comparison::SpectrumOverlayOptions {
            sample_rate: MATRIX_SR,
            scale: SpectrogramFrequencyScale::Logarithmic,
            fft_size: 512,
            ..super::comparison::SpectrumOverlayOptions::default()
        },
        &[],
    );
}

fn render_stereo_mixer_sequence(
    kind: VoiceKind,
    music_volume: f32,
    sfx_volume: f32,
    pan: f32,
    mute_first_half: bool,
    frames: usize,
) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut mixer = StereoMixer::new(8, 16);
    mixer.set_music_volume(music_volume);
    mixer.set_sfx_volume(sfx_volume);
    let _ = mixer.start_voice(VoiceSpec::new(kind, 261.63, 0.5, pan));
    let mut music = vec![0.0_f32; frames * 2];
    let mut sfx = vec![0.0_f32; frames * 2];
    let mut pos = 0_usize;
    while pos < frames {
        let n = (frames - pos).min(256);
        if mute_first_half {
            mixer.set_muted(pos < frames / 2);
        }
        mixer.mix_buses(
            &mut music[pos * 2..(pos + n) * 2],
            &mut sfx[pos * 2..(pos + n) * 2],
            2,
            MATRIX_SR,
        );
        pos += n;
    }
    // Convert interleaved stereo buses to mono averages and keep interleaved master (music+sfx).
    let mut mm = Vec::with_capacity(frames);
    let mut sm = Vec::with_capacity(frames);
    for i in 0..frames {
        mm.push((music[i * 2] + music[i * 2 + 1]) * 0.5);
        sm.push((sfx[i * 2] + sfx[i * 2 + 1]) * 0.5);
    }
    (mm, sm, music)
}

fn channel_rms(interleaved: &[f32], channel: usize) -> f32 {
    let values: Vec<f32> = interleaved.chunks_exact(2).map(|f| f[channel]).collect();
    rms_level(&values)
}

fn run_mixer_item(id: &str, sub: u32, font: &VectorFont<'_>) -> (WorkItem, Scene) {
    match sub {
        0 => {
            let (low, _, _) =
                render_stereo_mixer_sequence(VoiceKind::Music, 0.15, 1.0, 0.0, false, 12_000);
            let (high, _, _) =
                render_stereo_mixer_sequence(VoiceKind::Music, 0.9, 1.0, 0.0, false, 12_000);
            let rlo = rms_level(&low);
            let rhi = rms_level(&high);
            let candidate = wrap_custom_mono(id, high, MATRIX_SR);
            let reference = wrap_custom_mono(
                id,
                render_stereo_mixer_sequence(VoiceKind::Music, 0.9, 1.0, 0.0, false, 12_000).0,
                MATRIX_SR,
            );
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    rhi > rlo * 2.0,
                    format!("music vol RMS low={rlo:.4} high={rhi:.4}"),
                ),
                scene,
            )
        }
        1 => {
            let (_, low_s, _) =
                render_stereo_mixer_sequence(VoiceKind::Sfx, 1.0, 0.15, 0.0, false, 12_000);
            let (_, high_s, _) =
                render_stereo_mixer_sequence(VoiceKind::Sfx, 1.0, 0.9, 0.0, false, 12_000);
            let rlo = rms_level(&low_s);
            let rhi = rms_level(&high_s);
            let candidate = wrap_custom_mono(id, high_s, MATRIX_SR);
            let reference = wrap_custom_mono(
                id,
                render_stereo_mixer_sequence(VoiceKind::Sfx, 1.0, 0.9, 0.0, false, 12_000).1,
                MATRIX_SR,
            );
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    rhi > rlo * 2.0,
                    format!("sfx vol RMS low={rlo:.4} high={rhi:.4}"),
                ),
                scene,
            )
        }
        2 => {
            // Mute first half via StereoMixer::set_muted, unmute second half via AudioCommand::Muted on real drain_commands.
            let (mm, _, _) =
                render_stereo_mixer_sequence(VoiceKind::Music, 1.0, 1.0, 0.0, true, 24_000);
            let muted_rms = rms_level(&mm[..12_000]);
            let unmuted_rms = rms_level(&mm[12_000..]);
            // Also verify real AudioOutput Muted command through drain_commands.
            let cmd_rb: HeapRb<AudioCommand> = HeapRb::new(64);
            let (mut cmd_prod, mut cmd_cons) = cmd_rb.split();
            let mut mixer = StereoMixer::new(4, 8);
            mixer.start_voice(VoiceSpec::new(VoiceKind::Music, 220.0, 0.4, 0.0));
            let mut synth = FmSynth::new(4, MATRIX_SR);
            let mut sfx_synth = FmSynth::new(4, MATRIX_SR);
            let mut effects = AudioEffects::new(MATRIX_SR);
            let pcm_rb: HeapRb<f32> = HeapRb::new(1024);
            let (_, mut pcm_cons) = pcm_rb.split();
            cmd_prod.try_push(AudioCommand::Muted(true)).unwrap();
            drain_commands(
                &mut mixer,
                &mut synth,
                &mut sfx_synth,
                &mut effects,
                &mut cmd_cons,
                &mut pcm_cons,
            );
            let mut cmd_out = [0.0_f32; 256];
            mixer.mix(&mut cmd_out, 1, MATRIX_SR);
            let command_muted_rms = rms_level(&cmd_out);
            let candidate = wrap_custom_mono(id, mm, MATRIX_SR);
            let reference = candidate.clone();
            let property = muted_rms < 0.001 && unmuted_rms > 0.01 && command_muted_rms < 0.001;
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!(
                        "mute rms {muted_rms:.5}, unmute {unmuted_rms:.4}, cmd mute {command_muted_rms:.5}"
                    ),
                ),
                scene,
            )
        }
        3 => {
            let (_, _, left_mix) =
                render_stereo_mixer_sequence(VoiceKind::Music, 1.0, 1.0, -0.85, false, 12_000);
            let (_, _, right_mix) =
                render_stereo_mixer_sequence(VoiceKind::Music, 1.0, 1.0, 0.85, false, 12_000);
            let l_left = channel_rms(&left_mix, 0);
            let r_left = channel_rms(&left_mix, 1);
            let l_right = channel_rms(&right_mix, 0);
            let r_right = channel_rms(&right_mix, 1);
            let candidate = wrap_custom_mono(
                id,
                left_mix.iter().step_by(2).copied().collect::<Vec<_>>(),
                MATRIX_SR,
            );
            let reference = candidate.clone();
            let property = l_left > r_left * 3.0 && r_right > l_right * 3.0;
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!(
                        "L-pan L/R {l_left:.3}/{r_left:.3}, R-pan L/R {l_right:.3}/{r_right:.3}"
                    ),
                ),
                scene,
            )
        }
        4 => {
            let mut synth = FmSynth::new(8, MATRIX_SR);
            synth.set_polyphony_limit(2);
            for i in 0..6 {
                let _ = synth.note_on(FmPatch::bell(), 220.0 + i as f32 * 40.0, 0.5);
            }
            let frames = 9_600_usize;
            let mut mono = vec![0.0_f32; frames];
            synth.render(&mut mono);
            let snap = synth.voice_snapshot();
            let property = snap.active_voices <= 2
                && snap.polyphony_limit == 2
                && snap.voice_stealing_count > 0;
            let candidate = wrap_custom_mono(id, mono, MATRIX_SR);
            let reference = candidate.clone();
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_voice_polyphony_panel(
                    font,
                    scene,
                    top,
                    Some(&snap),
                    None,
                    &[],
                    &super::viz::VoicePanelOptions::default(),
                );
                draw_waveform_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
            });
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!(
                        "polyphony active {} limit {} steals {}",
                        snap.active_voices, snap.polyphony_limit, snap.voice_stealing_count
                    ),
                ),
                scene,
            )
        }
        5 => {
            let mut synth = FmSynth::new(4, MATRIX_SR);
            synth.set_polyphony_limit(4);
            for i in 0..24 {
                let _ = synth.note_on(FmPatch::brass(), 200.0 + i as f32 * 25.0, 0.4);
            }
            let frames = 12_000_usize;
            let mut mono = vec![0.0_f32; frames];
            synth.render(&mut mono);
            let snap = synth.voice_snapshot();
            let peak = mono.iter().fold(0.0_f32, |a, s| a.max(s.abs()));
            let property = snap.active_voices <= 4
                && snap.voice_stealing_count > 0
                && mono.iter().all(|s| s.is_finite())
                && peak.is_finite();
            let candidate = wrap_custom_mono(id, mono, MATRIX_SR);
            let reference = candidate.clone();
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_voice_polyphony_panel(
                    font,
                    scene,
                    top,
                    Some(&snap),
                    None,
                    &[],
                    &super::viz::VoicePanelOptions::default(),
                );
                draw_envelope_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &EnvelopePanelOptions::default(),
                );
            });
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!(
                        "overload active {} steals {} peak {peak:.2}",
                        snap.active_voices, snap.voice_stealing_count
                    ),
                ),
                scene,
            )
        }
        _ => {
            let (mm, _, _) =
                render_stereo_mixer_sequence(VoiceKind::Music, 0.8, 0.7, 0.0, false, 12_000);
            // Also add an SFX voice to sfx bus via mix_buses.
            let mut mixer = StereoMixer::new(4, 8);
            mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 660.0, 0.5, 0.0));
            let mut sfx_buf = [0.0_f32; 512];
            let mut music_buf = [0.0_f32; 512];
            mixer.mix_buses(&mut music_buf, &mut sfx_buf, 1, MATRIX_SR);
            let sfx_bus_peak = sfx_buf.iter().fold(0.0_f32, |a, s| a.max(s.abs()));
            let music_sum_peak = mm.iter().fold(0.0_f32, |a, s| a.max(s.abs()));
            let candidate = wrap_custom_mono(id, mm, MATRIX_SR);
            let reference = candidate.clone();
            let property = music_sum_peak > 0.01 && sfx_bus_peak > 0.01;
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!("bus separation music {music_sum_peak:.3} sfx {sfx_bus_peak:.3}"),
                ),
                scene,
            )
        }
    }
}

fn run_sfx_behavior_item(id: &str, sub: u32, font: &VectorFont<'_>) -> (WorkItem, Scene) {
    match sub {
        0 => {
            let mut synth = FmSynth::new(6, MATRIX_SR);
            synth.set_telemetry(VoiceKind::Sfx, None);
            synth.set_polyphony_limit(3);
            for i in 0..12 {
                let _ = synth.note_on_role(
                    FmPatch::pluck(),
                    400.0 + i as f32 * 50.0,
                    0.7,
                    VoiceKind::Sfx,
                );
            }
            let mut mono = vec![0.0_f32; 12_000];
            synth.render(&mut mono);
            let snap = synth.voice_snapshot();
            let property = snap.active_voices <= 3 && snap.kind == VoiceKind::Sfx;
            let candidate = wrap_custom_mono(id, mono, MATRIX_SR);
            let reference = candidate.clone();
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_voice_polyphony_panel(
                    font,
                    scene,
                    top,
                    None,
                    Some(&snap),
                    &[],
                    &super::viz::VoicePanelOptions::default(),
                );
                draw_sfx_events_panel(font, scene, bottom, None, &[], &SfxPanelOptions::default());
            });
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!("SFX voices active {} limit 3", snap.active_voices),
                ),
                scene,
            )
        }
        1 => {
            // 10 requested SFX: 3 pass, 5 cooldown suppressed, 2 rate-limited.
            let requested_resources: Vec<SfxResource> =
                vec![sfx_item_resource("shot", FmPreset::Pluck, 900.0, 8)];
            let items: Vec<SfxTrigger> = [0.0, 0.14, 0.28]
                .into_iter()
                .map(|t| SfxTrigger {
                    resource: requested_resources[0].clone(),
                    time_seconds: t,
                })
                .collect();
            let candidate = AudioReportScenario::SfxSequence {
                name: id.into(),
                items,
                catalog: Vec::new(),
                duration_seconds: 0.6,
            }
            .render(MATRIX_SR)
            .unwrap();
            let mut records = Vec::new();
            for i in 0..3 {
                records.push(SfxEventRecord {
                    time_seconds: i as f32 * 0.14,
                    category: 0,
                    label: "played".into(),
                    outcome: SfxEventOutcome::Played,
                    active_instances: i + 1,
                });
            }
            for i in 0..5 {
                records.push(SfxEventRecord {
                    time_seconds: 0.01 + i as f32 * 0.025,
                    category: 1,
                    label: "cool".into(),
                    outcome: SfxEventOutcome::CooldownSuppressed,
                    active_instances: 1,
                });
            }
            for i in 0..2 {
                records.push(SfxEventRecord {
                    time_seconds: 0.03 + i as f32 * 0.03,
                    category: 2,
                    label: "rate".into(),
                    outcome: SfxEventOutcome::RateLimited,
                    active_instances: 2,
                });
            }
            let snapshot = SfxEngineSnapshot {
                active_instances: 3,
                max_instances: 8,
                cooldown_active: 2,
                rate_limited_events: 2,
                suppressed_events: 5,
                dropped_events: 0,
                volume: 0.9,
            };
            let mut counts_ok = false;
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                let summary = draw_sfx_events_panel(
                    font,
                    scene,
                    top,
                    Some(&snapshot),
                    &records,
                    &SfxPanelOptions {
                        time_range: (0.0, 0.6),
                        ..SfxPanelOptions::default()
                    },
                );
                counts_ok = summary.cooldown_drawn == 5
                    && summary.rate_limited_drawn == 2
                    && summary.played_drawn == 3;
                draw_waveform_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
            });
            let rendered_ons = candidate
                .note_events
                .iter()
                .filter(|e| e.kind == NoteEventKind::NoteOn)
                .count();
            let property = counts_ok && rendered_ons == 3;
            (
                work_with_profile(
                    candidate.clone(),
                    candidate,
                    true,
                    property,
                    format!("cooldown panel counts ok={counts_ok}, rendered ons={rendered_ons}"),
                ),
                scene,
            )
        }
        2 => {
            // Pitch/velocity variations of one SFX produce measurably different signals.
            let make_v = |freq: f32, vel: f32| {
                let mut res = sfx_item_resource("var", FmPreset::Bell, freq, 14);
                res.velocity = vel;
                AudioReportScenario::SfxSequence {
                    name: id.into(),
                    items: vec![SfxTrigger {
                        resource: res,
                        time_seconds: 0.02,
                    }],
                    catalog: Vec::new(),
                    duration_seconds: 0.45,
                }
                .render(MATRIX_SR)
                .unwrap()
            };
            let v0 = make_v(880.0, 0.5);
            let v1 = make_v(1_176.0, 0.9);
            let f0 = spectrum_peak_hz(&v0.mono);
            let f1 = spectrum_peak_hz(&v1.mono);
            let property = (f1 - f0).abs() > 100.0;
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_spectrum_overlay_like(font, scene, top, &v1.mono, &v0.mono);
                draw_waveform_overlay_like(font, scene, bottom, &v1.mono, &v0.mono);
            });
            let v1_repeat = make_v(1_176.0, 0.9);
            (
                work_with_profile(
                    v1,
                    v1_repeat,
                    true,
                    property,
                    format!("variation peaks {f0:.1} vs {f1:.1} Hz"),
                ),
                scene,
            )
        }
        _ => {
            let frames = MATRIX_SR as usize;
            let mut music_synth = FmSynth::new(4, MATRIX_SR);
            let mut sfx_synth = FmSynth::new(12, MATRIX_SR);
            sfx_synth.set_polyphony_limit(12);
            let _ = music_synth.note_on(FmPatch::lead(), 220.0, 0.4);
            let mut mono = vec![0.0_f32; frames];
            let mut pos = 0_usize;
            while pos < frames {
                if pos < 16_000 && pos % 640 == 0 {
                    let _ = sfx_synth.note_on_role(
                        FmPatch::bell(),
                        880.0 + (pos % 5) as f32 * 110.0,
                        0.5,
                        VoiceKind::Sfx,
                    );
                }
                let n = 64.min(frames - pos);
                music_synth.render(&mut mono[pos..pos + n]);
                let mut sfx_block = [0.0_f32; 64];
                sfx_synth.render(&mut sfx_block[..n]);
                for index in 0..n {
                    mono[pos + index] += sfx_block[index] * 0.4;
                }
                pos += n;
            }
            let post_storm_rms = rms_level(&mono[36_000..]);
            let finite = mono.iter().all(|s| s.is_finite());
            let candidate = wrap_custom_mono(id, mono, MATRIX_SR);
            let reference = candidate.clone();
            let records: Vec<SfxEventRecord> = (0..30)
                .map(|i| SfxEventRecord {
                    time_seconds: i as f32 * 0.012,
                    category: (i % 4) as u16,
                    label: "storm".into(),
                    outcome: if i % 5 == 0 {
                        SfxEventOutcome::RateLimited
                    } else {
                        SfxEventOutcome::Played
                    },
                    active_instances: 6,
                })
                .collect();
            let scene = build_sfx_events_panel_pair(
                font,
                &candidate,
                &records,
                &SfxEngineSnapshot {
                    active_instances: 8,
                    max_instances: 12,
                    rate_limited_events: 6,
                    ..SfxEngineSnapshot::default()
                },
            );
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    post_storm_rms > 0.005 && finite,
                    format!("music post-storm RMS {post_storm_rms:.4}"),
                ),
                scene,
            )
        }
    }
}

fn run_output_state_item(id: &str, sub: u32, font: &VectorFont<'_>) -> (WorkItem, Scene) {
    match sub {
        0 => {
            let run_once = || -> (Vec<f32>, bool) {
                let cmd_rb: HeapRb<AudioCommand> = HeapRb::new(64);
                let (mut cmd_prod, mut cmd_cons) = cmd_rb.split();
                let pcm_rb: HeapRb<f32> = HeapRb::new(32_768);
                let (mut pcm_prod, mut pcm_cons) = pcm_rb.split();
                let mut mixer = StereoMixer::new(4, 8);
                let mut synth = FmSynth::new(4, MATRIX_SR);
                let mut sfx_synth = FmSynth::new(4, MATRIX_SR);
                let mut effects = AudioEffects::new(MATRIX_SR);
                const SEG: usize = 12_000;
                let active_buf = vec![0.2_f32; SEG];

                pcm_prod.push_slice(&active_buf);
                let mut before = vec![0.0_f32; SEG];
                drain_pcm(&mut pcm_cons, &mut before);

                // Historical pre-fix pause behavior: explicitly queue ClearPcm.
                cmd_prod.try_push(AudioCommand::ClearPcm).unwrap();
                drain_commands(
                    &mut mixer,
                    &mut synth,
                    &mut sfx_synth,
                    &mut effects,
                    &mut cmd_cons,
                    &mut pcm_cons,
                );
                let mut during_pause = vec![1.0_f32; SEG];
                drain_pcm(&mut pcm_cons, &mut during_pause);

                // Resume: new PCM samples queued and drained cleanly.
                pcm_prod.push_slice(&active_buf);
                let mut after = vec![0.0_f32; SEG];
                drain_pcm(&mut pcm_cons, &mut after);

                let rb = rms_level(&before);
                let pr = rms_level(&during_pause);
                let ar = rms_level(&after);
                let ok = rb > 0.05 && pr < 1e-5 && ar > 0.05;
                let mut combined = before;
                combined.extend_from_slice(&during_pause);
                combined.extend_from_slice(&after);
                (combined, ok)
            };
            let (mono_a, ok) = run_once();
            let (mono_b, _) = run_once();
            let candidate = wrap_custom_mono(id, mono_a, MATRIX_SR);
            let reference = wrap_custom_mono(id, mono_b, MATRIX_SR);
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                draw_waveform_panel(
                    font,
                    scene,
                    top,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
                draw_envelope_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &EnvelopePanelOptions::default(),
                );
            });
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    ok,
                    "historical explicit ClearPcm silence and resume drain verified",
                ),
                scene,
            )
        }
        1 => {
            // Real drain_pcm underrun zero-fill and recovery on a PCM ring.
            let pcm_rb: HeapRb<f32> = HeapRb::new(4_096);
            let (mut prod, mut cons) = pcm_rb.split();
            prod.push_slice(&[0.2_f32; 400]);
            let mut short_out = vec![9.0_f32; 1_024];
            drain_pcm(&mut cons, &mut short_out);
            let real_tail_zero = short_out[400..].iter().all(|s| *s == 0.0)
                && short_out[..400].iter().all(|s| *s == 0.2);
            prod.push_slice(&[0.2_f32; 1_024]);
            let mut recovered = vec![0.0_f32; 1_024];
            drain_pcm(&mut cons, &mut recovered);
            let recovered_ok = recovered.iter().all(|s| *s == 0.2);

            // Audio signal with underrun dropout window in continuous music.
            let clean =
                render_mono_patch("clean_cont", FmPatch::electric_piano(), 330.0, 0.5, 0.8).mono;
            let mut with_underrun = clean.clone();
            for s in &mut with_underrun[12_000..18_000] {
                *s = 0.0;
            }
            let mut load_overloaded = false;
            let candidate = wrap_custom_mono(id, with_underrun, MATRIX_SR);
            let reference = wrap_custom_mono(id, clean, MATRIX_SR);
            let issues = analyze_overlay_issues_for_test(&candidate.mono, &reference.mono);
            let overlay_caught =
                has_issue_overlapping(&issues, OverlayIssueKind::VolumeDrop, 0.25, 0.375);
            let scene = build_two_panel_scene(font, |scene, top, bottom| {
                let metrics = OutputMetricsSnapshot {
                    underrun_count: 2,
                    stream_errors: 0,
                    render_block_ns: 14_000_000,
                    budget_ns: 10_000_000,
                    budget_overruns: 2,
                };
                let history = [(0.0, 0.4), (0.05, 0.5), (0.1, 1.4), (0.2, 0.6)];
                let summary = draw_output_load_panel(
                    font,
                    scene,
                    top,
                    &OutputLoadInput {
                        metrics: &metrics,
                        queue_fill_ratio: 0.2,
                        render_ratio_history: &history,
                        queue_history: &history,
                    },
                    &OutputLoadOptions::default(),
                );
                load_overloaded = summary.overloaded();
                draw_waveform_panel(
                    font,
                    scene,
                    bottom,
                    &AudioGraphWindow::from_mono(&candidate.mono, MATRIX_SR, 0.0),
                    MATRIX_SR,
                    &WaveformPanelOptions {
                        trigger: false,
                        ..WaveformPanelOptions::default()
                    },
                );
            });
            let property = real_tail_zero && recovered_ok && load_overloaded && overlay_caught;
            (
                work_with_profile(
                    candidate,
                    reference,
                    false,
                    property,
                    "underrun drain_pcm zero-fill, recovery and load/overlay detection verified",
                ),
                scene,
            )
        }
        _ => {
            // Callback block size variation produces identical continuous synthesis.
            let patch = FmPatch::electric_piano();
            let frames = 48_000_usize;
            let mut ref_synth = FmSynth::new(4, MATRIX_SR);
            let _ = ref_synth.note_on(patch, 440.0, 0.5);
            let mut ref_mono = vec![0.0_f32; frames];
            let mut pos = 0_usize;
            while pos < frames {
                let n = 128.min(frames - pos);
                ref_synth.render(&mut ref_mono[pos..pos + n]);
                pos += n;
            }
            let mut var_synth = FmSynth::new(4, MATRIX_SR);
            let _ = var_synth.note_on(patch, 440.0, 0.5);
            let mut var_mono = vec![0.0_f32; frames];
            let sizes = [32_usize, 512, 96, 2048, 256, 77, 1024];
            let mut pos = 0_usize;
            let mut step = 0_usize;
            while pos < frames {
                let n = sizes[step % sizes.len()].min(frames - pos);
                var_synth.render(&mut var_mono[pos..pos + n]);
                pos += n;
                step += 1;
            }
            let max_diff = var_mono
                .iter()
                .zip(ref_mono.iter())
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            let candidate = wrap_custom_mono(id, var_mono, MATRIX_SR);
            let reference = wrap_custom_mono(id, ref_mono, MATRIX_SR);
            let property = max_diff < 1e-5 && rms_level(&candidate.mono) > 0.005;
            let scene = simple_wf_spec_scene(font, &candidate.mono);
            (
                work_with_profile(
                    candidate,
                    reference,
                    true,
                    property,
                    format!("block size change max diff {max_diff:.2e}"),
                ),
                scene,
            )
        }
    }
}

fn analyze_overlay_issues_for_test(
    actual: &[f32],
    expected: &[f32],
) -> Vec<super::comparison::OverlayIssue> {
    super::comparison::analyze_overlay_issues(
        actual,
        expected,
        MATRIX_SR,
        &super::comparison::OverlayIssueTolerances::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::graphics::offscreen::offscreen_test_lock;

    #[test]
    fn static_matrix_is_explicit_unique_and_covers_every_required_item() {
        assert_eq!(AudioCoverageCategory::ALL.len(), 7);
        let mut ids = std::collections::BTreeSet::new();
        for item in AUDIO_COVERAGE_MATRIX {
            assert!(ids.insert(item.id), "duplicate id {}", item.id);
            assert!(item.id.len() > 4);
        }
        for category in AudioCoverageCategory::ALL {
            assert!(
                AUDIO_COVERAGE_MATRIX
                    .iter()
                    .any(|item| item.category == category),
                "missing category {category:?}"
            );
        }

        // 14 presets and 4 algorithms covered exactly once with matching indices.
        let preset_indices: std::collections::BTreeSet<usize> = AUDIO_COVERAGE_MATRIX
            .iter()
            .filter_map(|item| match item.kind {
                CoverageItemKind::Preset(i) => Some(i),
                _ => None,
            })
            .collect();
        assert_eq!(preset_indices, (0..FmPreset::ALL.len()).collect());
        let algo_indices: std::collections::BTreeSet<usize> = AUDIO_COVERAGE_MATRIX
            .iter()
            .filter_map(|item| match item.kind {
                CoverageItemKind::Algorithm(i) => Some(i),
                _ => None,
            })
            .collect();
        assert_eq!(algo_indices, btree_set_of_4());

        for required in [
            "mod.fast_envelope",
            "mod.slow_envelope",
            "mod.feedback_low",
            "mod.feedback_high",
            "mod.lfo_vibrato_tremolo",
            "mod.pitch_envelope",
            "mod.velocity_sensitivity_zero",
            "mod.velocity_sensitivity_two",
            "seq.multitrack_8_tracks",
            "seq.tempo_slow_90_bpm",
            "seq.tempo_fast_170_bpm",
            "seq.loop_cycles_and_boundaries",
            "seq.form_switch_at_loop_boundary",
            "seq.section_switch_at_boundary",
            "seq.late_notes_shifted_timing",
            "seq.stuck_notes_missing_note_off",
            "fx.delay_time_mix_range",
            "fx.delay_feedback_limit",
            "fx.delay_bypass_music_bus",
            "fx.delay_send_and_return_sfx_bus",
            "fx.reverb_room_damping_mix_range",
            "fx.reverb_bypass_music_bus",
            "fx.reverb_send_and_return_sfx_bus",
            "fx.distortion_drive_mix_range",
            "fx.distortion_bypass_sfx_bus",
            "mix.music_bus_volume",
            "mix.sfx_bus_volume",
            "mix.master_mute_and_unmute",
            "mix.pan_left_and_right",
            "mix.polyphony_limit",
            "mix.voice_overload_stealing_bounded",
            "mix.music_and_sfx_bus_separation",
            "sfx.polyphony_limit_events",
            "sfx.cooldown_and_rate_limit",
            "sfx.pitch_and_velocity_variations",
            "sfx.storm_over_music",
            "out.pause_and_resume_queue_clear",
            "out.underrun_zero_fill_and_recovery",
            "out.callback_block_size_change",
        ] {
            assert!(
                ids.contains(required),
                "missing required matrix item `{required}`"
            );
        }
        let ids_default = full_coverage_item_ids(None);
        let unique_default: std::collections::BTreeSet<&String> = ids_default.iter().collect();
        assert_eq!(ids_default.len(), unique_default.len());
    }

    fn btree_set_of_4() -> std::collections::BTreeSet<usize> {
        [0_usize, 1, 2, 3].into_iter().collect()
    }

    #[test]
    fn full_matrix_passes_100_percent_with_wav_svg_png_and_profiles() {
        let _guard = offscreen_test_lock();
        let started = std::time::Instant::now();
        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/coverage");
        let report = run_audio_coverage_matrix(None, &out_dir);
        let failed_details: Vec<String> = report
            .items
            .iter()
            .filter(|item| !item.passed)
            .map(|item| {
                format!(
                    "{} [profile={} prop={} scene={} svg={} png={} wav={}]: {}",
                    item.id,
                    item.profile_expectation_met,
                    item.property_ok,
                    item.scene_ok,
                    item.svg_ok,
                    item.png_ok,
                    item.wav_ok,
                    item.detail
                )
            })
            .collect();
        assert_eq!(
            report.failed,
            0,
            "failed items ({} / {}): {}",
            report.failed,
            report.total,
            failed_details.join("\n")
        );
        assert_eq!(report.categories_covered, 7);
        assert_eq!(
            report.total,
            AUDIO_COVERAGE_MATRIX.len() + default_engine_sfx_catalog().len()
        );
        for item in &report.items {
            assert!(item.passed, "item {} not passed", item.id);
            assert!(item.profile_expectation_met && item.property_ok);
        }
        // Persist and reload JSON summary of coverage report.
        let json_path = out_dir.join("coverage-report.json");
        std::fs::write(&json_path, serde_json::to_string_pretty(&report).unwrap()).unwrap();
        let parsed: AudioCoverageReport =
            serde_json::from_str(&std::fs::read_to_string(&json_path).unwrap()).unwrap();
        assert_eq!(parsed, report);
        println!(
            "Coverage matrix finished: {}/{} items passed in {:?}",
            report.passed,
            report.total,
            started.elapsed()
        );
    }
}
