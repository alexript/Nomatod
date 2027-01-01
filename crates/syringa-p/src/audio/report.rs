//! Unified audio scenario rendering, WAV/SVG/PNG export, JSON reference profile, and verdict.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::analysis::{TimelineLanes, rms_level};
use super::comparison::{
    OverlayIssue, OverlayIssueTolerances, SpectrogramCompareOptions, analyze_overlay_issues,
    draw_issue_highlights, draw_spectrogram_difference_map, draw_spectrogram_heatmap_panel,
};
use super::recording::{RecordedAudio, WavFormat};
use super::resources::{PatchResource, SfxResource};
use super::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramFrequencyScale,
    SpectrogramProfile, SpectrogramTolerances,
};
use super::telemetry::{NoteEventKind, SequencerNoteEvent, SequencerSnapshot, note_event_ring};
use super::viz::{
    AudioGraphWindow, EnvelopePanelOptions, NoteSpan, PlotArea, VIZ_AMBER, VIZ_BORDER, VIZ_CYAN,
    VIZ_GREEN, VIZ_MAGENTA, VIZ_MUTED_TEXT, VIZ_PANEL_BG, VIZ_PLOT_BG, VIZ_RED, VIZ_TEXT,
    VIZ_VIOLET, WaveformPanelOptions, draw_envelope_panel, draw_fitted_text,
    draw_note_timeline_panel, draw_viz_line, draw_viz_rect, draw_viz_rect_stroke,
    draw_waveform_panel, note_spans_from_events,
};
use crate::audio::{
    AudioBus, AudioEffects, DelayParameters, DistortionParameters, EffectKind, EffectSends,
    FmPatch, FmSynth, OfflineAudioRenderer, ReverbParameters, Score, Sequencer, SongForm,
};
use crate::graphics::text::{TextAlign, TextStyle, VectorFont};
use crate::graphics::ui::UiRect;
use crate::graphics::vector::{Camera2, Scene, VectorPoint, save_scene_svg};
use crate::graphics::{Color, GraphicsError, OffscreenSceneRenderer};

pub const AUDIO_REPORT_PROFILE_SCHEMA_VERSION: u32 = 1;
pub const AUDIO_REPORT_MANIFEST_SCHEMA_VERSION: u32 = 1;

const ENVELOPE_BINS: usize = 48;
const NOTE_WINDOWS: usize = 16;

/// Source signal for an effect scenario.
#[derive(Debug, Clone)]
pub enum EffectSource {
    PresetNote {
        patch: Box<FmPatch>,
        frequency: f32,
        velocity: f32,
    },
    Score(Box<Score>),
}

impl EffectSource {
    pub fn note(patch: FmPatch, frequency: f32, velocity: f32) -> Self {
        Self::PresetNote {
            patch: Box::new(patch),
            frequency,
            velocity,
        }
    }
}

/// Effect chain parameters applied by `AudioReportScenario::Effect`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectScenarioParams {
    pub delay: DelayParameters,
    pub reverb: ReverbParameters,
    pub distortion: DistortionParameters,
    pub sends: EffectSends,
    pub bypass: [bool; 3],
}

impl Default for EffectScenarioParams {
    fn default() -> Self {
        Self {
            delay: DelayParameters::default(),
            reverb: ReverbParameters::default(),
            distortion: DistortionParameters::default(),
            sends: EffectSends {
                delay: 0.4,
                reverb: 0.35,
                distortion: 0.3,
            },
            bypass: [false; 3],
        }
    }
}

/// One scheduled SFX trigger from an `SfxResource` and shared patch catalog.
#[derive(Debug, Clone)]
pub struct SfxTrigger {
    pub resource: SfxResource,
    pub time_seconds: f32,
}

/// Supported engine scenarios for unified audio reports.
#[derive(Debug, Clone)]
pub enum AudioReportScenario {
    ScoreLoop {
        name: String,
        score: Score,
        duration_seconds: f32,
    },
    SongFormCycle {
        name: String,
        form: SongForm,
        duration_seconds: f32,
    },
    TrackTransition {
        name: String,
        from_form: SongForm,
        to_form: SongForm,
        switch_at_seconds: f32,
        duration_seconds: f32,
    },
    Effect {
        name: String,
        source: EffectSource,
        duration_seconds: f32,
        parameters: EffectScenarioParams,
    },
    SfxSequence {
        name: String,
        items: Vec<SfxTrigger>,
        catalog: Vec<PatchResource>,
        duration_seconds: f32,
    },
    Recorded {
        audio: RecordedAudio,
        label: String,
    },
}

impl AudioReportScenario {
    pub fn name(&self) -> &str {
        match self {
            Self::ScoreLoop { name, .. }
            | Self::SongFormCycle { name, .. }
            | Self::TrackTransition { name, .. }
            | Self::Effect { name, .. }
            | Self::SfxSequence { name, .. } => name,
            Self::Recorded { label, .. } => label,
        }
    }

    pub fn render(&self, sample_rate: u32) -> Result<ScenarioRender, AudioReportError> {
        let sr = sample_rate.max(1);
        match self {
            Self::ScoreLoop {
                name,
                score,
                duration_seconds,
            } => {
                let frames = seconds_to_samples(*duration_seconds, sr);
                let seq = Sequencer::new(score.clone(), 8, sr)
                    .map_err(|error| AudioReportError::Scenario(error.to_string()))?;
                render_sequencer_simple(name, seq, frames, sr, true)
            }
            Self::SongFormCycle {
                name,
                form,
                duration_seconds,
            } => {
                let frames = seconds_to_samples(*duration_seconds, sr);
                let seq = Sequencer::from_form(form.clone(), 8, sr)
                    .map_err(|error| AudioReportError::Scenario(error.to_string()))?;
                render_sequencer_simple(name, seq, frames, sr, true)
            }
            Self::TrackTransition {
                name,
                from_form,
                to_form,
                switch_at_seconds,
                duration_seconds,
            } => {
                let frames = seconds_to_samples(*duration_seconds, sr);
                let mut seq = Sequencer::from_form(from_form.clone(), 8, sr)
                    .map_err(|error| AudioReportError::Scenario(error.to_string()))?;
                let switch_sample = seconds_to_samples(*switch_at_seconds, sr) as u64;
                let to_form = to_form.clone();
                let switch_seconds = *switch_at_seconds;
                let mut annotations: Vec<(f32, String)> = Vec::new();
                let (producer, mut consumer) = note_event_ring(16_384);
                seq.set_note_event_tap(producer);
                let mut renderer = OfflineAudioRenderer::new(sr, 256);
                let mut requested = false;
                let mut switch_count_before = seq.switch_count();
                let audio = renderer.render_sequencer_with(
                    &mut seq,
                    frames,
                    64,
                    |position, current_seq| {
                        if !requested
                            && position >= switch_sample
                            && current_seq.switch_form_at_loop(to_form.clone()).is_ok()
                        {
                            requested = true;
                            annotations.push((
                                position as f32 / sr as f32,
                                format!("transition queued at target {switch_seconds:.3}s"),
                            ));
                        }
                        if current_seq.switch_count() > switch_count_before {
                            switch_count_before = current_seq.switch_count();
                            annotations.push((
                                position as f32 / sr as f32,
                                "track form switch applied at loop boundary".to_owned(),
                            ));
                        }
                    },
                );
                let mut note_events = Vec::new();
                consumer.drain(&mut note_events);
                Ok(assemble_sequencer_render(
                    name,
                    audio,
                    note_events,
                    annotations,
                    seq.snapshot(),
                    sr,
                    true,
                ))
            }
            Self::Effect {
                name,
                source,
                duration_seconds,
                parameters,
            } => {
                let frames = seconds_to_samples(*duration_seconds, sr);
                let mut renderer = OfflineAudioRenderer::new(sr, 256);
                let source_audio = match source {
                    EffectSource::PresetNote {
                        patch,
                        frequency,
                        velocity,
                    } => {
                        let mut synth = FmSynth::new(4, sr);
                        let _ = synth.note_on(**patch, *frequency, *velocity);
                        renderer.render_synth(&mut synth, frames)
                    }
                    EffectSource::Score(score) => {
                        let mut seq = Sequencer::new(score.as_ref().clone(), 8, sr)
                            .map_err(|error| AudioReportError::Scenario(error.to_string()))?;
                        renderer.render_sequencer(&mut seq, frames)
                    }
                };
                let dry_mono = interleaved_to_mono(&source_audio.samples, source_audio.channels);
                let mut wet_interleaved = source_audio.samples.clone();
                let mut effects = AudioEffects::new(sr);
                effects.set_delay_parameters(AudioBus::Music, parameters.delay);
                effects.set_reverb_parameters(AudioBus::Music, parameters.reverb);
                effects.set_distortion_parameters(AudioBus::Music, parameters.distortion);
                effects.set_send(AudioBus::Music, EffectKind::Delay, parameters.sends.delay);
                effects.set_send(AudioBus::Music, EffectKind::Reverb, parameters.sends.reverb);
                effects.set_send(
                    AudioBus::Music,
                    EffectKind::Distortion,
                    parameters.sends.distortion,
                );
                for (index, effect) in [
                    EffectKind::Delay,
                    EffectKind::Reverb,
                    EffectKind::Distortion,
                ]
                .into_iter()
                .enumerate()
                {
                    effects.set_bypass(AudioBus::Music, effect, parameters.bypass[index]);
                }
                let block_samples = 128 * 2;
                for chunk in wet_interleaved.chunks_mut(block_samples) {
                    effects.process_bus(AudioBus::Music, chunk, 2);
                }
                let audio = RecordedAudio::new(sr, 2, wet_interleaved);
                let mono = interleaved_to_mono(&audio.samples, 2);
                let duration = mono.len() as f32 / sr as f32;
                let mut annotations = vec![(0.0, "effect chain start".to_owned())];
                if parameters.bypass.iter().any(|b| *b) {
                    annotations.push((0.0, "bypass active".to_owned()));
                }
                Ok(ScenarioRender {
                    name: name.clone(),
                    audio,
                    mono: mono.clone(),
                    dry_mono,
                    note_events: Vec::new(),
                    note_spans: Vec::new(),
                    timeline: timeline_for_spans(&[], 8),
                    annotations,
                    sequencer: None,
                    duration_seconds: duration,
                    note_events_scheduled: false,
                })
            }
            Self::SfxSequence {
                name,
                items,
                catalog,
                duration_seconds,
            } => {
                let frames = seconds_to_samples(*duration_seconds, sr);
                render_sfx_sequence(name, items, catalog, frames, sr)
            }
            Self::Recorded { audio, label } => {
                let sr = audio.sample_rate.max(1);
                let mono = interleaved_to_mono(&audio.samples, audio.channels.max(1));
                let duration = mono.len() as f32 / sr as f32;
                Ok(ScenarioRender {
                    name: label.clone(),
                    audio: audio.clone(),
                    mono: mono.clone(),
                    dry_mono: mono,
                    note_events: Vec::new(),
                    note_spans: Vec::new(),
                    timeline: timeline_for_spans(&[], 4),
                    annotations: Vec::new(),
                    sequencer: None,
                    duration_seconds: duration,
                    note_events_scheduled: false,
                })
            }
        }
    }
}

/// Rendered audio plus event/note data and event annotations on one time axis.
#[derive(Debug, Clone)]
pub struct ScenarioRender {
    pub name: String,
    pub audio: RecordedAudio,
    pub mono: Vec<f32>,
    pub dry_mono: Vec<f32>,
    pub note_events: Vec<SequencerNoteEvent>,
    pub note_spans: Vec<NoteSpan>,
    pub timeline: TimelineLanes,
    pub annotations: Vec<(f32, String)>,
    pub sequencer: Option<SequencerSnapshot>,
    pub duration_seconds: f32,
    pub note_events_scheduled: bool,
}

fn seconds_to_samples(seconds: f32, sample_rate: u32) -> usize {
    let secs = if seconds.is_finite() {
        seconds.max(0.01)
    } else {
        0.1
    };
    (secs * sample_rate.max(1) as f32).round().max(1.0) as usize
}

fn interleaved_to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels.max(1) as usize;
    samples
        .chunks_exact(ch)
        .map(|frame| {
            let sum: f32 = frame
                .iter()
                .map(|s| if s.is_finite() { *s } else { 0.0 })
                .sum();
            sum / ch as f32
        })
        .collect()
}

fn mono_to_stereo(mono: &[f32], sample_rate: u32) -> RecordedAudio {
    let mut samples = Vec::with_capacity(mono.len() * 2);
    for sample in mono {
        let value = if sample.is_finite() { *sample } else { 0.0 };
        samples.push(value);
        samples.push(value);
    }
    RecordedAudio::new(sample_rate, 2, samples)
}

fn timeline_for_spans(spans: &[NoteSpan], lanes_count: usize) -> TimelineLanes {
    let mut timeline = TimelineLanes::default();
    let lanes = lanes_count.clamp(1, 32);
    for channel in 0..lanes {
        timeline.add_lane(format!("lane_{channel}"), format!("Track {channel}"));
    }
    for span in spans {
        let lane = span.lane.min(lanes - 1);
        timeline.push_event(
            lane,
            span.start_seconds,
            span.end_seconds.max(span.start_seconds + 0.005),
            span.label.clone(),
            span.frequency_hz,
        );
    }
    timeline
}

fn render_sequencer_simple(
    name: &str,
    mut sequencer: Sequencer,
    frames: usize,
    sr: u32,
    schedule_notes: bool,
) -> Result<ScenarioRender, AudioReportError> {
    let (producer, mut consumer) = note_event_ring(16_384);
    sequencer.set_note_event_tap(producer);
    let mut renderer = OfflineAudioRenderer::new(sr, 256);
    let audio = renderer.render_sequencer_with(&mut sequencer, frames, 64, |_, _| {});
    let mut note_events = Vec::new();
    consumer.drain(&mut note_events);
    Ok(assemble_sequencer_render(
        name,
        audio,
        note_events,
        Vec::new(),
        sequencer.snapshot(),
        sr,
        schedule_notes,
    ))
}

fn assemble_sequencer_render(
    name: &str,
    audio: RecordedAudio,
    note_events: Vec<SequencerNoteEvent>,
    annotations: Vec<(f32, String)>,
    snapshot: SequencerSnapshot,
    sr: u32,
    schedule_notes: bool,
) -> ScenarioRender {
    let note_spans = note_spans_from_events(&note_events, audio.frames() as f32 / sr as f32, sr);
    let timeline = timeline_for_spans(&note_spans, 8);
    let mono = interleaved_to_mono(&audio.samples, audio.channels);
    let duration = mono.len() as f32 / sr as f32;
    ScenarioRender {
        name: name.to_owned(),
        dry_mono: mono.clone(),
        audio,
        mono,
        note_events,
        note_spans,
        timeline,
        annotations,
        sequencer: Some(snapshot),
        duration_seconds: duration,
        note_events_scheduled: schedule_notes,
    }
}

fn render_sfx_sequence(
    name: &str,
    items: &[SfxTrigger],
    catalog: &[PatchResource],
    frames: usize,
    sr: u32,
) -> Result<ScenarioRender, AudioReportError> {
    struct ScheduledSfx {
        start: usize,
        end: usize,
        channel: u8,
        frequency: f32,
        velocity: f32,
        patch: FmPatch,
        note_id: u64,
    }
    let mut scheduled = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let patch = item.resource.effective_patch(catalog).map_err(|errors| {
            AudioReportError::Scenario(format!(
                "SFX '{}' patch resolution failed: {} issue(s)",
                item.resource.id,
                errors.len()
            ))
        })?;
        let start = (item.time_seconds.max(0.0) * sr as f32).round() as usize;
        let duration_s = (item.resource.duration_ticks.max(1) as f32
            / item.resource.tick_rate_hz.max(1) as f32)
            .clamp(0.01, 30.0);
        let end = start + (duration_s * sr as f32).round() as usize;
        scheduled.push(ScheduledSfx {
            start,
            end,
            channel: (index % 8) as u8,
            frequency: item.resource.frequency,
            velocity: item.resource.velocity,
            patch,
            note_id: index as u64,
        });
    }

    // Build boundary actions sorted by sample index; NoteOff before NoteOn at same sample.
    let mut actions: Vec<(usize, bool, usize)> = Vec::with_capacity(scheduled.len() * 2);
    for (index, item) in scheduled.iter().enumerate() {
        if item.start < frames {
            actions.push((item.start, true, index));
        }
        if item.end < frames {
            actions.push((item.end, false, index));
        }
    }
    actions.sort_by_key(|(sample, is_on, index)| (*sample, !*is_on, *index));
    actions.dedup_by_key(|action| (action.0, action.1, action.2));

    let mut synth = FmSynth::new(24, sr);
    let mut mono = vec![0.0_f32; frames];
    let mut handles = vec![None; scheduled.len()];
    let mut cursor = 0_usize;
    let mut annotations = Vec::with_capacity(scheduled.len());
    let mut note_events = Vec::new();

    let mut index = 0_usize;
    while index < actions.len() {
        let boundary = actions[index].0.max(cursor).min(frames);
        if boundary > cursor {
            synth.render(&mut mono[cursor..boundary]);
            cursor = boundary;
        }
        while index < actions.len() && actions[index].0 == boundary {
            let (_, is_on, item_index) = actions[index];
            let item = &scheduled[item_index];
            if is_on {
                let handle = synth.note_on(item.patch, item.frequency, item.velocity);
                handles[item_index] = Some(handle);
                annotations.push((
                    boundary as f32 / sr as f32,
                    format!("SFX #{}", item.note_id),
                ));
                note_events.push(SequencerNoteEvent {
                    sample_time: boundary as u64,
                    channel: item.channel,
                    kind: NoteEventKind::NoteOn,
                    frequency: item.frequency,
                    velocity: item.velocity,
                });
            } else if let Some(handle) = handles[item_index].take() {
                synth.note_off(handle);
                note_events.push(SequencerNoteEvent {
                    sample_time: boundary as u64,
                    channel: item.channel,
                    kind: NoteEventKind::NoteOff,
                    frequency: item.frequency,
                    velocity: item.velocity,
                });
            }
            index += 1;
        }
    }
    if cursor < frames {
        synth.render(&mut mono[cursor..frames]);
    }
    // Sustained notes still sounding past clip end keep closed=false so stuck notes are visible.
    let note_spans = note_spans_from_events(&note_events, frames as f32 / sr as f32, sr);
    let timeline = timeline_for_spans(&note_spans, 8);
    let audio = mono_to_stereo(&mono, sr);
    Ok(ScenarioRender {
        name: name.to_owned(),
        audio,
        mono: mono.clone(),
        dry_mono: mono,
        note_events,
        note_spans,
        timeline,
        annotations,
        sequencer: None,
        duration_seconds: frames as f32 / sr as f32,
        note_events_scheduled: true,
    })
}

/// Expected count range of note-on events within one time window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowNoteRange {
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub min_notes: usize,
    pub max_notes: usize,
}

/// Tolerances of `AudioReportProfile` (serde, defaults apply on omitted fields).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioReportTolerances {
    pub duration_abs_tolerance_seconds: f32,
    pub max_rms_db_diff: f32,
    pub max_peak_db_diff: f32,
    pub max_rms_envelope_diff_db: f32,
    pub max_clicks: usize,
    pub click_jump_threshold: f32,
    pub clip_level: f32,
    pub max_clipped_samples: usize,
    pub allow_clipping: bool,
    pub max_overlay_issues: usize,
    pub stuck_note_seconds: f32,
    pub check_stuck_notes: bool,
}

impl Default for AudioReportTolerances {
    fn default() -> Self {
        Self {
            duration_abs_tolerance_seconds: 0.05,
            max_rms_db_diff: 2.5,
            max_peak_db_diff: 2.5,
            max_rms_envelope_diff_db: 4.0,
            max_clicks: 0,
            click_jump_threshold: 0.45,
            clip_level: 0.98,
            max_clipped_samples: 0,
            allow_clipping: false,
            max_overlay_issues: 0,
            stuck_note_seconds: 2.0,
            check_stuck_notes: true,
        }
    }
}

/// Compact JSON reference profile with spectrogram profile, RMS envelope, and tolerances.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioReportProfile {
    pub schema_version: u32,
    pub name: String,
    pub sample_rate: u32,
    pub duration_seconds: f32,
    pub reference_rms_db: f32,
    pub reference_peak_dbfs: f32,
    pub expected_rms_envelope_db: Vec<f32>,
    pub window_note_ranges: Vec<WindowNoteRange>,
    pub max_expected_note_duration_seconds: f32,
    pub spectrogram: SpectrogramProfile,
    pub tolerances: AudioReportTolerances,
}

impl AudioReportProfile {
    pub fn from_render(
        name: &str,
        render: &ScenarioRender,
        tolerances: AudioReportTolerances,
    ) -> Self {
        let spec_config = SpectrogramConfig {
            sample_rate: render.audio.sample_rate.max(1),
            fft_size: 1024,
            hop_size: 512,
            scale: SpectrogramFrequencyScale::Logarithmic,
            min_freq_hz: 40.0,
            ..SpectrogramConfig::default()
        };
        let mut spec_profile = SpectrogramProfile::from_samples(
            &render.mono,
            &spec_config,
            SpectrogramTolerances::default(),
        );
        // Calibrate self-comparison detectors from reference peaks/jumps so clean repeats pass.
        let mut max_jump = 0.0_f32;
        for pair in render.mono.windows(2) {
            max_jump = max_jump.max((pair[1] - pair[0]).abs());
        }
        spec_profile.tolerances.click_jump_threshold = (max_jump * 1.8).max(0.6);
        let ref_clipped = render.mono.iter().filter(|s| s.abs() >= 0.98).count();
        spec_profile.tolerances.max_clipped_samples = ref_clipped;
        spec_profile.tolerances.clip_level = 0.99;
        spec_profile.tolerances.max_dropout_windows = usize::MAX;

        let duration = render.duration_seconds.max(1e-3);
        let reference_rms = rms_level(&render.mono);
        let reference_rms_db = linear_to_db(reference_rms);
        let peak = render.mono.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
        let reference_peak_dbfs = linear_to_db(peak);
        let expected_rms_envelope_db = compute_binned_envelope_db(&render.mono, ENVELOPE_BINS);

        let mut window_note_ranges = Vec::with_capacity(NOTE_WINDOWS);
        for window in 0..NOTE_WINDOWS {
            let t0 = duration * window as f32 / NOTE_WINDOWS as f32;
            let t1 = duration * (window + 1) as f32 / NOTE_WINDOWS as f32;
            let count =
                count_note_ons_in_range(&render.note_events, t0, t1, render.audio.sample_rate);
            window_note_ranges.push(WindowNoteRange {
                start_seconds: t0,
                end_seconds: t1,
                min_notes: count.saturating_sub(count / 4),
                max_notes: count + count / 4 + 1,
            });
        }
        let max_expected_note_duration_seconds = render
            .note_spans
            .iter()
            .map(NoteSpan::duration)
            .fold(0.0_f32, f32::max);

        Self {
            schema_version: AUDIO_REPORT_PROFILE_SCHEMA_VERSION,
            name: name.to_owned(),
            sample_rate: render.audio.sample_rate.max(1),
            duration_seconds: render.duration_seconds,
            reference_rms_db: round_1(reference_rms_db),
            reference_peak_dbfs: round_1(reference_peak_dbfs),
            expected_rms_envelope_db,
            window_note_ranges,
            max_expected_note_duration_seconds: round_3(max_expected_note_duration_seconds),
            spectrogram: spec_profile,
            tolerances,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(text: &str) -> Result<Self, AudioReportError> {
        let profile: Self = serde_json::from_str(text)
            .map_err(|error| AudioReportError::Profile(format!("profile JSON parse: {error}")))?;
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<(), AudioReportError> {
        if self.schema_version != AUDIO_REPORT_PROFILE_SCHEMA_VERSION {
            return Err(AudioReportError::Profile(format!(
                "unsupported profile schema_version {}",
                self.schema_version
            )));
        }
        if self.sample_rate == 0
            || self.duration_seconds <= 0.0
            || !self.duration_seconds.is_finite()
        {
            return Err(AudioReportError::Profile(
                "invalid sample_rate or duration_seconds in profile".to_owned(),
            ));
        }
        if self.expected_rms_envelope_db.iter().any(|v| !v.is_finite()) {
            return Err(AudioReportError::Profile(
                "expected_rms_envelope_db contains non-finite values".to_owned(),
            ));
        }
        self.spectrogram
            .validate()
            .map_err(|error| AudioReportError::Profile(error.to_string()))
    }
}

fn count_note_ons_in_range(
    events: &[SequencerNoteEvent],
    t0: f32,
    t1: f32,
    sample_rate: u32,
) -> usize {
    let sr = sample_rate.max(1) as f32;
    events
        .iter()
        .filter(|event| {
            event.kind == NoteEventKind::NoteOn
                && (event.sample_time as f32 / sr) >= t0
                && (event.sample_time as f32 / sr) < t1
        })
        .count()
}

fn linear_to_db(value: f32) -> f32 {
    if value <= 1e-6 {
        -120.0
    } else {
        (20.0 * value.log10()).max(-120.0)
    }
}

fn round_1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn round_3(value: f32) -> f32 {
    (value * 1000.0).round() / 1000.0
}

fn compute_binned_envelope_db(samples: &[f32], bins: usize) -> Vec<f32> {
    let count = bins.max(1);
    let mut out = Vec::with_capacity(count);
    for bin in 0..count {
        let s0 = samples.len() * bin / count;
        let s1 = samples.len() * (bin + 1) / count;
        let slice = if s0 < s1 { &samples[s0..s1] } else { &[] };
        out.push(round_1(linear_to_db(rms_level(slice))));
    }
    out
}

/// Machine-readable time window with a failure reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportTimeWindow {
    pub start_seconds: f32,
    pub end_seconds: f32,
    pub reason: String,
}

/// Numeric metrics of a report comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioReportMetrics {
    pub duration_seconds: f32,
    pub rms_db: f32,
    pub peak_dbfs: f32,
    pub click_count: usize,
    pub clipped_samples: usize,
    pub mean_band_abs_diff_db: f32,
    pub parasitic_band_count: usize,
    pub rms_envelope_mean_abs_diff_db: f32,
    pub note_on_count: usize,
    pub stuck_note_count: usize,
}

/// Structured comparison verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioReportVerdict {
    pub passed: bool,
    pub failures: Vec<String>,
    pub issues: Vec<OverlayIssue>,
    pub windows: Vec<ReportTimeWindow>,
    pub metrics: AudioReportMetrics,
}

/// Paths of exported report files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioReportFiles {
    pub wav: PathBuf,
    pub report_json: PathBuf,
    pub profile_json: PathBuf,
    pub sync_svg: PathBuf,
    pub sync_png: Option<PathBuf>,
    pub waveform_svg: PathBuf,
    pub waveform_png: Option<PathBuf>,
    pub envelope_svg: PathBuf,
    pub envelope_png: Option<PathBuf>,
    pub spectrogram_svg: PathBuf,
    pub spectrogram_png: Option<PathBuf>,
    pub timeline_svg: PathBuf,
    pub timeline_png: Option<PathBuf>,
    pub difference_svg: Option<PathBuf>,
    pub difference_png: Option<PathBuf>,
}

/// Serializable manifest written to `report.json` (excludes PCM payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioReportManifest {
    pub schema_version: u32,
    pub scenario_name: String,
    pub profile_name: String,
    pub timeline_range_seconds: [f32; 2],
    pub row_plot_rects: Vec<[f32; 4]>,
    pub verdict: AudioReportVerdict,
    pub files: AudioReportFiles,
}

/// Full in-memory report returned by `run_audio_report`.
#[derive(Debug, Clone)]
pub struct AudioDiagnosticReport {
    pub scenario_name: String,
    pub verdict: AudioReportVerdict,
    pub files: AudioReportFiles,
    pub profile: AudioReportProfile,
    pub audio: RecordedAudio,
    pub timeline_range_seconds: (f32, f32),
    pub row_plot_rects: Vec<UiRect>,
}

/// Options for `run_audio_report` (caller thread, never audio callback).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioReportRunOptions {
    pub output_dir: PathBuf,
    pub sample_rate: u32,
    pub wav_format: WavFormat,
    pub export_png: bool,
}

impl Default for AudioReportRunOptions {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from("target/audio-diagnostics/reports"),
            sample_rate: 48_000,
            wav_format: WavFormat::Float32,
            export_png: true,
        }
    }
}

/// Failure of scenario rendering or report export.
#[derive(Debug)]
pub enum AudioReportError {
    Scenario(String),
    Profile(String),
    Io(std::io::Error),
    Graphics(GraphicsError),
}

impl fmt::Display for AudioReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scenario(message) => write!(formatter, "scenario error: {message}"),
            Self::Profile(message) => write!(formatter, "profile error: {message}"),
            Self::Io(error) => write!(formatter, "report IO error: {error}"),
            Self::Graphics(error) => write!(formatter, "report graphics error: {error}"),
        }
    }
}

impl std::error::Error for AudioReportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Graphics(error) => Some(error),
            Self::Scenario(_) | Self::Profile(_) => None,
        }
    }
}

impl From<std::io::Error> for AudioReportError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<GraphicsError> for AudioReportError {
    fn from(error: GraphicsError) -> Self {
        Self::Graphics(error)
    }
}

const REPORT_PX_WIDTH: u32 = 1280;
const REPORT_PX_HEIGHT: u32 = 960;

fn spectrogram_view_for_profile(
    mono: &[f32],
    sample_rate: u32,
    profile: &AudioReportProfile,
) -> Spectrogram {
    let spec_config = SpectrogramConfig {
        sample_rate: sample_rate.max(1),
        fft_size: profile.spectrogram.fft_size,
        hop_size: profile.spectrogram.hop_size,
        window: profile.spectrogram.window,
        scale: SpectrogramFrequencyScale::Logarithmic,
        min_db: -100.0,
        max_db: -6.0,
        min_freq_hz: profile.spectrogram.min_freq_hz,
        max_freq_hz: profile.spectrogram.max_freq_hz,
    };
    SpectrogramAnalyzer::new().from_samples(mono, &spec_config)
}

/// Compares a rendered scenario against a reference profile and optional reference PCM.
/// Pure evaluation (no file IO or GPU) shared by the report facade and coverage matrix.
pub fn evaluate_render_against_profile(
    render: &ScenarioRender,
    profile: &AudioReportProfile,
    expected_pcm: Option<&[f32]>,
) -> AudioReportVerdict {
    if let Err(error) = profile.validate() {
        return AudioReportVerdict {
            passed: false,
            failures: vec![error.to_string()],
            issues: Vec::new(),
            windows: Vec::new(),
            metrics: AudioReportMetrics {
                duration_seconds: 0.0,
                rms_db: -120.0,
                peak_dbfs: -120.0,
                click_count: 0,
                clipped_samples: 0,
                mean_band_abs_diff_db: 0.0,
                parasitic_band_count: 0,
                rms_envelope_mean_abs_diff_db: 0.0,
                note_on_count: 0,
                stuck_note_count: 0,
            },
        };
    }
    let mono = &render.mono;
    let candidate_sr = render.audio.sample_rate.max(1);
    let duration = mono.len() as f32 / candidate_sr as f32;
    let tolerances = &profile.tolerances;

    let mut failures: Vec<String> = Vec::new();
    let mut windows: Vec<ReportTimeWindow> = Vec::new();

    if (duration - profile.duration_seconds).abs() > tolerances.duration_abs_tolerance_seconds {
        failures.push(format!(
            "duration {:.3}s differs from expected {:.3}s",
            duration, profile.duration_seconds
        ));
    }
    let rms_db = linear_to_db(rms_level(mono));
    if (rms_db - profile.reference_rms_db).abs() > tolerances.max_rms_db_diff {
        failures.push(format!(
            "overall RMS {rms_db:.2} dB differs from expected {:.2} dB",
            profile.reference_rms_db
        ));
    }

    let mut click_count = 0_usize;
    let mut clipped_samples = 0_usize;
    let mut peak = 0.0_f32;
    for (index, sample) in mono.iter().enumerate() {
        let value = if sample.is_finite() { *sample } else { 0.0 };
        peak = peak.max(value.abs());
        if value.abs() >= tolerances.clip_level {
            clipped_samples += 1;
        }
        if index > 0 {
            let prev = mono[index - 1];
            if value.is_finite()
                && prev.is_finite()
                && (value - prev).abs() > tolerances.click_jump_threshold
            {
                click_count += 1;
            }
        }
    }
    let peak_dbfs = linear_to_db(peak);
    if peak_dbfs > profile.reference_peak_dbfs + tolerances.max_peak_db_diff {
        failures.push(format!(
            "peak {peak_dbfs:.2} dBFS exceeds expected {:.2} dBFS",
            profile.reference_peak_dbfs
        ));
    }
    if click_count > tolerances.max_clicks {
        failures.push(format!(
            "{click_count} sample jumps above {} detected",
            tolerances.click_jump_threshold
        ));
    }
    if !tolerances.allow_clipping && clipped_samples > tolerances.max_clipped_samples {
        failures.push(format!(
            "{clipped_samples} clipped samples at level {}",
            tolerances.clip_level
        ));
    }

    // Binned RMS envelope comparison produces exact time windows for energy mismatches.
    let envelope_bins = profile.expected_rms_envelope_db.len().max(1);
    let candidate_envelope = compute_binned_envelope_db(mono, envelope_bins);
    let mut env_diff_sum = 0.0_f32;
    for (index, (candidate, expected)) in candidate_envelope
        .iter()
        .zip(profile.expected_rms_envelope_db.iter())
        .enumerate()
    {
        let diff = (candidate - expected).abs();
        env_diff_sum += diff;
        if diff > tolerances.max_rms_envelope_diff_db * 2.0 && diff > 20.0 {
            let t0 = duration * index as f32 / envelope_bins as f32;
            let t1 = duration * (index + 1) as f32 / envelope_bins as f32;
            windows.push(ReportTimeWindow {
                start_seconds: t0,
                end_seconds: t1,
                reason: format!("energy envelope deviation {diff:.1} dB"),
            });
        }
    }
    let rms_envelope_mean_abs_diff_db = if envelope_bins == 0 {
        0.0
    } else {
        env_diff_sum / envelope_bins as f32
    };
    if rms_envelope_mean_abs_diff_db > tolerances.max_rms_envelope_diff_db {
        failures.push(format!(
            "RMS envelope mean diff {rms_envelope_mean_abs_diff_db:.2} dB exceeds tolerance {}",
            tolerances.max_rms_envelope_diff_db
        ));
    }

    // Spectrogram profile comparison.
    let spec_view = spectrogram_view_for_profile(mono, candidate_sr, profile);
    let spectro_cmp = spec_view.compare_with_profile(mono, &profile.spectrogram);
    if !spectro_cmp.band_energy_within_tolerance {
        failures.push(format!(
            "spectral band energy difference too high (mean {:.2} dB, window {:.2} dB)",
            spectro_cmp.mean_band_abs_diff_db, spectro_cmp.max_window_band_abs_diff_db
        ));
    }
    if spectro_cmp.parasitic_detected {
        failures.push(format!(
            "spectrogram parasitic bands count {} (max excess {:.1} dB)",
            spectro_cmp.parasitic_band_count, spectro_cmp.max_band_mean_excess_db
        ));
    }

    // Note-on window count comparisons (only when candidate carries scheduled note metadata).
    let note_on_count = render
        .note_events
        .iter()
        .filter(|e| e.kind == NoteEventKind::NoteOn)
        .count();
    if render.note_events_scheduled {
        for range in &profile.window_note_ranges {
            let actual = count_note_ons_in_range(
                &render.note_events,
                range.start_seconds,
                range.end_seconds,
                candidate_sr,
            );
            if actual < range.min_notes || actual > range.max_notes {
                let reason = format!(
                    "note-on count {actual} outside expected [{}, {}]",
                    range.min_notes, range.max_notes
                );
                failures.push(format!(
                    "note window {:.2}-{:.2}s: {reason}",
                    range.start_seconds, range.end_seconds
                ));
                windows.push(ReportTimeWindow {
                    start_seconds: range.start_seconds,
                    end_seconds: range.end_seconds,
                    reason,
                });
            }
        }
    }

    // Stuck / overlong note checks.
    let mut stuck_count = 0_usize;
    if tolerances.check_stuck_notes {
        for span in &render.note_spans {
            let open_stuck = !span.closed && span.duration() >= tolerances.stuck_note_seconds;
            let overlong = profile.max_expected_note_duration_seconds > 0.0
                && span.duration() > profile.max_expected_note_duration_seconds * 2.0 + 0.15;
            if open_stuck || overlong {
                stuck_count += 1;
                let s0 = span.start_seconds.max(0.0);
                let s1 = span.end_seconds.max(s0 + 0.05);
                let reason = format!(
                    "stuck/overlong note {} Hz ({:.2}s duration, closed={})",
                    span.frequency_hz,
                    span.duration(),
                    span.closed
                );
                failures.push(format!("stuck note {s0:.2}-{s1:.2}s: {reason}"));
                windows.push(ReportTimeWindow {
                    start_seconds: s0,
                    end_seconds: s1,
                    reason,
                });
            }
        }
    }

    // Optional direct PCM overlay comparison classifies defect kinds and exact intervals.
    let mut issues = Vec::new();
    if let Some(reference) = expected_pcm {
        issues = analyze_overlay_issues(
            mono,
            reference,
            candidate_sr,
            &OverlayIssueTolerances::default(),
        );
        if issues.len() > tolerances.max_overlay_issues {
            for issue in &issues {
                failures.push(format!(
                    "overlay {} {:.2}-{:.2}s ({})",
                    issue.kind.label(),
                    issue.start_seconds,
                    issue.end_seconds,
                    issue.detail
                ));
                windows.push(ReportTimeWindow {
                    start_seconds: issue.start_seconds,
                    end_seconds: issue.end_seconds,
                    reason: format!("{}: {}", issue.kind.label(), issue.detail),
                });
            }
        }
    }

    dedup_windows(&mut windows);
    let passed = failures.is_empty();
    let metrics = AudioReportMetrics {
        duration_seconds: duration,
        rms_db,
        peak_dbfs,
        click_count,
        clipped_samples,
        mean_band_abs_diff_db: spectro_cmp.mean_band_abs_diff_db,
        parasitic_band_count: spectro_cmp.parasitic_band_count,
        rms_envelope_mean_abs_diff_db,
        note_on_count,
        stuck_note_count: stuck_count,
    };
    AudioReportVerdict {
        passed,
        failures,
        issues,
        windows,
        metrics,
    }
}

/// Renders a scenario, compares with a JSON profile (and optional reference PCM), and exports files.
pub fn run_audio_report(
    scenario: &AudioReportScenario,
    profile: &AudioReportProfile,
    expected_pcm: Option<&[f32]>,
    options: &AudioReportRunOptions,
) -> Result<AudioDiagnosticReport, AudioReportError> {
    profile.validate()?;
    let sr = options.sample_rate.max(1);
    let render = scenario.render(sr)?;
    let verdict = evaluate_render_against_profile(&render, profile, expected_pcm);
    let duration = render.mono.len() as f32 / render.audio.sample_rate.max(1) as f32;
    let spec_view =
        spectrogram_view_for_profile(&render.mono, render.audio.sample_rate.max(1), profile);
    let output_dir = &options.output_dir;
    std::fs::create_dir_all(output_dir)?;
    let stem = sanitize_file_stem(profile.name.as_str().to_owned() + "_" + scenario.name());
    let export_ctx = ReportExportContext {
        render: &render,
        profile,
        expected_pcm,
        spec_view: &spec_view,
        verdict: &verdict,
        output_dir,
        stem: &stem,
    };
    let files = export_report_files(export_ctx, options)?;

    let timeline_range_seconds = (0.0, duration);
    let row_plot_rects = compute_sync_row_plot_rects((REPORT_PX_WIDTH, REPORT_PX_HEIGHT));
    let manifest = AudioReportManifest {
        schema_version: AUDIO_REPORT_MANIFEST_SCHEMA_VERSION,
        scenario_name: scenario.name().to_owned(),
        profile_name: profile.name.clone(),
        timeline_range_seconds: [timeline_range_seconds.0, timeline_range_seconds.1],
        row_plot_rects: row_plot_rects
            .iter()
            .map(|rect| [rect.min.x, rect.min.y, rect.max.x, rect.max.y])
            .collect(),
        verdict: verdict.clone(),
        files: files.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|error| AudioReportError::Profile(format!("manifest serialize: {error}")))?;
    std::fs::write(&files.report_json, manifest_json)?;
    std::fs::write(
        &files.profile_json,
        profile
            .to_json()
            .map_err(|error| AudioReportError::Profile(error.to_string()))?,
    )?;

    Ok(AudioDiagnosticReport {
        scenario_name: scenario.name().to_owned(),
        verdict,
        files,
        profile: profile.clone(),
        audio: render.audio.clone(),
        timeline_range_seconds,
        row_plot_rects,
    })
}

fn dedup_windows(windows: &mut Vec<ReportTimeWindow>) {
    windows.sort_by(|a, b| {
        a.start_seconds
            .partial_cmp(&b.start_seconds)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.reason.cmp(&b.reason))
    });
    let mut merged: Vec<ReportTimeWindow> = Vec::new();
    for window in windows.drain(..) {
        if let Some(last) = merged.last_mut()
            && last.reason == window.reason
            && window.start_seconds <= last.end_seconds + 0.001
        {
            last.end_seconds = last.end_seconds.max(window.end_seconds);
            continue;
        }
        merged.push(window);
    }
    *windows = merged;
}

fn sanitize_file_stem(text: String) -> String {
    let mut out: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.len() > 80 {
        out.truncate(80);
    }
    if out.is_empty() {
        out = "audio_report".to_owned();
    }
    out
}

struct ReportExportContext<'a> {
    render: &'a ScenarioRender,
    profile: &'a AudioReportProfile,
    expected_pcm: Option<&'a [f32]>,
    spec_view: &'a Spectrogram,
    verdict: &'a AudioReportVerdict,
    output_dir: &'a Path,
    stem: &'a str,
}

fn export_report_files(
    ctx: ReportExportContext<'_>,
    options: &AudioReportRunOptions,
) -> Result<AudioReportFiles, AudioReportError> {
    let ReportExportContext {
        render,
        profile,
        expected_pcm,
        spec_view,
        verdict,
        output_dir,
        stem,
    } = ctx;
    let wav_path = output_dir.join(format!("{stem}.wav"));
    render.audio.write_wav(&wav_path, options.wav_format)?;

    let font =
        VectorFont::neurocast().map_err(|error| AudioReportError::Scenario(error.to_string()))?;
    let camera = Camera2 {
        center: VectorPoint::default(),
        viewport: VectorPoint::new(REPORT_PX_WIDTH as f32, REPORT_PX_HEIGHT as f32),
        world_height: 18.0,
    };
    let half_h = 9.0_f32 * 0.97;
    let half_w = half_h * (REPORT_PX_WIDTH as f32 / REPORT_PX_HEIGHT as f32);
    let frame_rect = UiRect::new(
        VectorPoint::new(-half_w, -half_h),
        VectorPoint::new(half_w, half_h),
    );

    let sync_scene = build_sync_scene(
        &font,
        camera,
        render,
        spec_view,
        profile,
        expected_pcm,
        verdict,
    );
    let waveform_scene = build_waveform_scene(&font, camera, frame_rect, render);
    let envelope_scene = build_envelope_scene(&font, camera, frame_rect, render);
    let spectrogram_scene = build_spectrogram_scene(&font, camera, frame_rect, spec_view);
    let timeline_scene = build_timeline_scene(
        &font,
        camera,
        frame_rect,
        render,
        render.duration_seconds.max(1e-3),
    );

    let path_svg = |suffix: &str| output_dir.join(format!("{stem}_{suffix}.svg"));
    let path_png = |suffix: &str| output_dir.join(format!("{stem}_{suffix}.png"));

    let sync_svg = path_svg("sync");
    let waveform_svg = path_svg("waveform");
    let envelope_svg = path_svg("envelope");
    let spectrogram_svg = path_svg("spectrogram");
    let timeline_svg = path_svg("timeline");
    for (scene, path) in [
        (&sync_scene, &sync_svg),
        (&waveform_scene, &waveform_svg),
        (&envelope_scene, &envelope_svg),
        (&spectrogram_scene, &spectrogram_svg),
        (&timeline_scene, &timeline_svg),
    ] {
        save_scene_svg(scene, REPORT_PX_WIDTH, REPORT_PX_HEIGHT, path)?;
    }

    let mut difference_svg_path = None;
    let mut difference_scene = None;
    if let Some(reference) = expected_pcm {
        let mut scene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
        let diff_opts = SpectrogramCompareOptions {
            config: spec_view.config.clone(),
            ..SpectrogramCompareOptions::default()
        };
        draw_spectrogram_difference_map(
            &font,
            &mut scene,
            frame_rect,
            &render.mono,
            reference,
            &diff_opts,
            &verdict.issues,
        );
        let p = path_svg("difference");
        save_scene_svg(&scene, REPORT_PX_WIDTH, REPORT_PX_HEIGHT, &p)?;
        difference_svg_path = Some(p);
        difference_scene = Some(scene);
    }

    let mut sync_png = None;
    let mut waveform_png = None;
    let mut envelope_png = None;
    let mut spectrogram_png = None;
    let mut timeline_png = None;
    let mut difference_png = None;
    if options.export_png {
        let mut renderer = OffscreenSceneRenderer::new(REPORT_PX_WIDTH, REPORT_PX_HEIGHT)?;
        for (scene, suffix) in [
            (&sync_scene, "sync"),
            (&waveform_scene, "waveform"),
            (&envelope_scene, "envelope"),
            (&spectrogram_scene, "spectrogram"),
            (&timeline_scene, "timeline"),
        ] {
            let target = path_png(suffix);
            renderer.save_scene_png(scene, &target)?;
            match suffix {
                "sync" => sync_png = Some(target),
                "waveform" => waveform_png = Some(target),
                "envelope" => envelope_png = Some(target),
                "spectrogram" => spectrogram_png = Some(target),
                _ => timeline_png = Some(target),
            }
        }
        if let Some(scene) = &difference_scene {
            let target = path_png("difference");
            renderer.save_scene_png(scene, &target)?;
            difference_png = Some(target);
        }
    }

    Ok(AudioReportFiles {
        wav: wav_path,
        report_json: output_dir.join(format!("{stem}_report.json")),
        profile_json: output_dir.join(format!("{stem}_profile.json")),
        sync_svg,
        sync_png,
        waveform_svg,
        waveform_png,
        envelope_svg,
        envelope_png,
        spectrogram_svg,
        spectrogram_png,
        timeline_svg,
        timeline_png,
        difference_svg: difference_svg_path,
        difference_png,
    })
}

fn build_waveform_scene(
    font: &VectorFont<'_>,
    camera: Camera2,
    frame_rect: UiRect,
    render: &ScenarioRender,
) -> Scene {
    let mut scene = Scene::new(VIZ_PANEL_BG, camera);
    let window = AudioGraphWindow::from_mono(&render.mono, render.audio.sample_rate, 0.0);
    draw_waveform_panel(
        font,
        &mut scene,
        frame_rect,
        &window,
        render.audio.sample_rate,
        &WaveformPanelOptions::default(),
    );
    scene
}

fn build_envelope_scene(
    font: &VectorFont<'_>,
    camera: Camera2,
    frame_rect: UiRect,
    render: &ScenarioRender,
) -> Scene {
    let mut scene = Scene::new(VIZ_PANEL_BG, camera);
    let window = AudioGraphWindow::from_mono(&render.mono, render.audio.sample_rate, 0.0);
    draw_envelope_panel(
        font,
        &mut scene,
        frame_rect,
        &window,
        render.audio.sample_rate,
        &EnvelopePanelOptions::default(),
    );
    scene
}

fn build_spectrogram_scene(
    font: &VectorFont<'_>,
    camera: Camera2,
    frame_rect: UiRect,
    spec_view: &Spectrogram,
) -> Scene {
    let mut scene = Scene::new(VIZ_PANEL_BG, camera);
    draw_spectrogram_heatmap_panel(font, &mut scene, frame_rect, spec_view);
    scene
}

fn build_timeline_scene(
    font: &VectorFont<'_>,
    camera: Camera2,
    frame_rect: UiRect,
    render: &ScenarioRender,
    duration: f32,
) -> Scene {
    let mut scene = Scene::new(VIZ_PANEL_BG, camera);
    let options = super::viz::NoteTimelineOptions {
        time_range: (0.0, duration),
        stuck_note_seconds: 2.0,
        ..super::viz::NoteTimelineOptions::default()
    };
    draw_note_timeline_panel(
        font,
        &mut scene,
        frame_rect,
        &render.timeline,
        Some(&render.note_spans),
        render.sequencer.as_ref(),
        &options,
    );
    scene
}

fn sync_outer_frame(viewport_px: (u32, u32)) -> UiRect {
    let world_h = 18.0_f32;
    let half_h = world_h * 0.485;
    let half_w = half_h * (viewport_px.0 as f32 / viewport_px.1.max(1) as f32);
    UiRect::new(
        VectorPoint::new(-half_w, -half_h),
        VectorPoint::new(half_w, half_h),
    )
}

fn sync_content_rect(viewport_px: (u32, u32)) -> UiRect {
    let outer = sync_outer_frame(viewport_px);
    let w = outer.max.x - outer.min.x;
    UiRect::new(
        VectorPoint::new(outer.min.x + w * 0.006, outer.min.y + 0.18),
        VectorPoint::new(outer.max.x - w * 0.006, outer.max.y - 1.05),
    )
}

fn sync_row_frame_rects(viewport_px: (u32, u32)) -> Vec<UiRect> {
    let content = sync_content_rect(viewport_px);
    let ch = content.max.y - content.min.y;
    let gap = ch * 0.025;
    let row_h = (ch - gap * 3.0) / 4.0;
    (0..4)
        .map(|row| {
            let top = content.max.y - row as f32 * (row_h + gap);
            UiRect::new(
                VectorPoint::new(content.min.x, top - row_h),
                VectorPoint::new(content.max.x, top),
            )
        })
        .collect()
}

fn sync_row_plot_rect(viewport_px: (u32, u32), row: usize) -> UiRect {
    let rects = sync_row_frame_rects(viewport_px);
    let frame = rects[row.min(3)];
    let w = frame.max.x - frame.min.x;
    let h = frame.max.y - frame.min.y;
    UiRect::new(
        VectorPoint::new(frame.min.x + w * 0.1, frame.min.y + h * 0.18),
        VectorPoint::new(frame.max.x - w * 0.025, frame.max.y - h * 0.2),
    )
}

fn compute_sync_row_plot_rects(viewport_px: (u32, u32)) -> Vec<UiRect> {
    (0..4)
        .map(|row| sync_row_plot_rect(viewport_px, row))
        .collect()
}

fn draw_sync_row_frame(
    font: &VectorFont<'_>,
    scene: &mut Scene,
    frame_rect: UiRect,
    title: &str,
    duration: f32,
    y_range: (f32, f32),
    y_unit: &str,
) -> PlotArea {
    let w = (frame_rect.max.x - frame_rect.min.x).abs();
    let h = (frame_rect.max.y - frame_rect.min.y).abs();
    draw_viz_rect(scene, frame_rect, VIZ_PANEL_BG);
    draw_viz_rect_stroke(scene, frame_rect, VIZ_BORDER, h * 0.006);
    let rect = UiRect::new(
        VectorPoint::new(frame_rect.min.x + w * 0.1, frame_rect.min.y + h * 0.18),
        VectorPoint::new(frame_rect.max.x - w * 0.025, frame_rect.max.y - h * 0.25),
    );
    draw_viz_rect(scene, rect, VIZ_PLOT_BG);
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(frame_rect.min.x + w * 0.01, frame_rect.max.y - h * 0.1),
        title,
        TextStyle {
            font_size: h * 0.14,
            line_height: h * 0.16,
            max_width: None,
            align: TextAlign::Left,
        },
        VIZ_TEXT,
        w * 0.6,
    );
    let style = TextStyle {
        font_size: h * 0.11,
        line_height: h * 0.12,
        max_width: None,
        align: TextAlign::Left,
    };
    for i in 0..=2_usize {
        let frac = i as f32 / 2.0;
        let value = y_range.0 + (y_range.1 - y_range.0) * frac;
        let y = rect.min.y + (rect.max.y - rect.min.y) * frac;
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(frame_rect.min.x + w * 0.008, y - h * 0.06),
            &format!("{value:.1}"),
            style,
            VIZ_MUTED_TEXT,
            w * 0.09,
        );
    }
    for i in 0..=4_usize {
        let frac = i as f32 / 4.0;
        let x = rect.min.x + (rect.max.x - rect.min.x) * frac;
        let t = duration * frac;
        draw_viz_line(
            scene,
            x,
            rect.min.y,
            x,
            rect.max.y,
            Color::rgba(0.18, 0.24, 0.32, 0.85),
            h * 0.006,
        );
        draw_fitted_text(
            font,
            scene,
            VectorPoint::new(x - w * 0.03, frame_rect.min.y + h * 0.03),
            &format!("{t:.2}s"),
            style,
            VIZ_MUTED_TEXT,
            w * 0.12,
        );
    }
    draw_fitted_text(
        font,
        scene,
        VectorPoint::new(frame_rect.max.x - w * 0.07, frame_rect.max.y - h * 0.1),
        y_unit,
        style,
        VIZ_AMBER,
        w * 0.06,
    );
    super::viz::PlotArea {
        rect,
        x_min: 0.0,
        x_max: duration.max(1e-4),
        y_min: y_range.0.min(y_range.1),
        y_max: y_range.0.max(y_range.1).max(y_range.0 + 1e-6),
    }
}

fn build_sync_scene(
    font: &VectorFont<'_>,
    camera: Camera2,
    render: &ScenarioRender,
    spec_view: &super::spectrogram::Spectrogram,
    profile: &AudioReportProfile,
    expected_pcm: Option<&[f32]>,
    verdict: &AudioReportVerdict,
) -> Scene {
    let mut scene = Scene::new(Color::rgba(0.02, 0.03, 0.05, 1.0), camera);
    let frame_rect = sync_outer_frame((REPORT_PX_WIDTH, REPORT_PX_HEIGHT));
    let w = (frame_rect.max.x - frame_rect.min.x).abs();
    draw_viz_rect(
        &mut scene,
        frame_rect,
        Color::rgba(0.035, 0.045, 0.075, 0.98),
    );
    draw_viz_rect_stroke(&mut scene, frame_rect, VIZ_BORDER, 0.03);
    let status = if verdict.passed { "PASS" } else { "FAIL" };
    draw_fitted_text(
        font,
        &mut scene,
        VectorPoint::new(frame_rect.min.x + w * 0.01, frame_rect.max.y - 0.62),
        &format!(
            "Audio Report: {}  [{}]  dur {:.2}s  RMS {:.1}dB  issues {}  failures {}",
            render.name,
            status,
            render.duration_seconds,
            verdict.metrics.rms_db,
            verdict.issues.len(),
            verdict.failures.len()
        ),
        TextStyle {
            font_size: 0.34,
            line_height: 0.4,
            max_width: None,
            align: TextAlign::Left,
        },
        if verdict.passed { VIZ_GREEN } else { VIZ_RED },
        w * 0.97,
    );

    let rects = sync_row_frame_rects((REPORT_PX_WIDTH, REPORT_PX_HEIGHT));
    let duration = render.duration_seconds.max(1e-3);

    // Row 0: spectrogram heatmap.
    let spec_area = draw_sync_row_frame(
        font,
        &mut scene,
        rects[0],
        "1. Spectrogram (Hz vs time, s)",
        duration,
        (0.0, 1.0),
        "Hz",
    );
    draw_compact_heatmap(&mut scene, &spec_area, spec_view, 128, 32);
    draw_issue_highlights(
        font,
        &mut scene,
        &spec_area,
        &verdict.issues,
        (0.0, duration),
        4,
    );

    // Row 1: waveform (+ expected overlay when provided).
    let wf_area = draw_sync_row_frame(
        font,
        &mut scene,
        rects[1],
        "2. Waveform (amp vs time, s)",
        duration,
        (-1.05, 1.05),
        "amp",
    );
    if let Some(reference) = expected_pcm {
        let ref_pts: Vec<(f32, f32)> = reference
            .iter()
            .enumerate()
            .step_by((reference.len() / 1500).max(1))
            .map(|(i, s)| (i as f32 / render.audio.sample_rate.max(1) as f32, *s))
            .collect();
        wf_area.draw_polyline(&mut scene, &ref_pts, VIZ_GREEN, 0.03, 1800);
    }
    let act_pts: Vec<(f32, f32)> = render
        .mono
        .iter()
        .enumerate()
        .step_by((render.mono.len() / 1500).max(1))
        .map(|(i, s)| (i as f32 / render.audio.sample_rate.max(1) as f32, *s))
        .collect();
    wf_area.draw_polyline(&mut scene, &act_pts, VIZ_CYAN, 0.04, 1800);
    draw_issue_highlights(
        font,
        &mut scene,
        &wf_area,
        &verdict.issues,
        (0.0, duration),
        4,
    );

    // Row 2: RMS envelope comparison (expected from profile vs candidate).
    let env_area = draw_sync_row_frame(
        font,
        &mut scene,
        rects[2],
        "3. RMS envelope (dBFS vs time, s)",
        duration,
        (-100.0, 0.0),
        "dBFS",
    );
    let cand_env =
        compute_binned_envelope_db(&render.mono, profile.expected_rms_envelope_db.len().max(8));
    let bins = cand_env.len().max(1);
    let exp_pts: Vec<(f32, f32)> = profile
        .expected_rms_envelope_db
        .iter()
        .enumerate()
        .map(|(i, v)| (duration * (i as f32 + 0.5) / bins as f32, *v))
        .collect();
    let act_env_pts: Vec<(f32, f32)> = cand_env
        .iter()
        .enumerate()
        .map(|(i, v)| (duration * (i as f32 + 0.5) / bins as f32, *v))
        .collect();
    env_area.draw_polyline(&mut scene, &exp_pts, VIZ_GREEN, 0.04, 256);
    env_area.draw_polyline(&mut scene, &act_env_pts, VIZ_CYAN, 0.045, 256);
    draw_issue_highlights(
        font,
        &mut scene,
        &env_area,
        &verdict.issues,
        (0.0, duration),
        4,
    );

    // Row 3: note/event timeline and annotations.
    let note_area = draw_sync_row_frame(
        font,
        &mut scene,
        rects[3],
        "4. Notes / SFX timeline & annotations (s)",
        duration,
        (0.0, 8.0),
        "lanes",
    );
    for span in render.note_spans.iter().take(200) {
        let lane = span.lane % 8;
        let y1 = 8.0 - lane as f32 - 0.2;
        let y0 = y1 - 0.55;
        let x0 = span.start_seconds.clamp(0.0, duration);
        let x1 = span
            .end_seconds
            .clamp(0.0, duration)
            .max(x0 + duration * 0.003);
        let p0 = note_area.map_point(x0, y0);
        let p1 = note_area.map_point(x1, y1);
        draw_viz_rect(
            &mut scene,
            UiRect::new(
                p0,
                VectorPoint::new(p1.x.max(p0.x + 0.03), p1.y.max(p0.y + 0.03)),
            ),
            if span.closed { VIZ_VIOLET } else { VIZ_MAGENTA },
        );
    }
    for (t, _) in &render.annotations {
        let x = (t.clamp(0.0, duration) / duration) * (note_area.rect.max.x - note_area.rect.min.x)
            + note_area.rect.min.x;
        draw_viz_line(
            &mut scene,
            x,
            note_area.rect.min.y,
            x,
            note_area.rect.max.y,
            VIZ_AMBER,
            0.035,
        );
    }
    draw_issue_highlights(
        font,
        &mut scene,
        &note_area,
        &verdict.issues,
        (0.0, duration),
        4,
    );

    // Mark all failure windows (including note-window / envelope windows) as vertical lines across rows.
    for window in &verdict.windows {
        let frac = ((window.start_seconds - 0.0) / duration).clamp(0.0, 1.0);
        for row_area_rect in compute_sync_row_plot_rects((REPORT_PX_WIDTH, REPORT_PX_HEIGHT)) {
            let x = row_area_rect.min.x + (row_area_rect.max.x - row_area_rect.min.x) * frac;
            draw_viz_line(
                &mut scene,
                x,
                row_area_rect.min.y,
                x,
                row_area_rect.max.y,
                Color { a: 0.6, ..VIZ_RED },
                0.025,
            );
        }
    }
    scene
}

fn draw_compact_heatmap(
    scene: &mut Scene,
    area: &super::viz::PlotArea,
    view: &super::spectrogram::Spectrogram,
    cols: usize,
    rows: usize,
) {
    let width = area.rect.max.x - area.rect.min.x;
    let height = area.rect.max.y - area.rect.min.y;
    for col in 0..cols {
        let pos_t = (col as f32 + 0.5) / cols as f32;
        let time_bin = (pos_t * view.matrix.time_bins as f32)
            .floor()
            .min(view.matrix.time_bins.saturating_sub(1) as f32) as usize;
        for row in 0..rows {
            let freq = view
                .config
                .freq_at_position((row as f32 + 0.5) / rows as f32);
            let level = view.level_db_at(time_bin, freq);
            let x0 = area.rect.min.x + width * col as f32 / cols as f32;
            let x1 = area.rect.min.x + width * (col + 1) as f32 / cols as f32;
            let y0 = area.rect.min.y + height * row as f32 / rows as f32;
            let y1 = area.rect.min.y + height * (row + 1) as f32 / rows as f32;
            draw_viz_rect(
                scene,
                UiRect::new(VectorPoint::new(x0, y0), VectorPoint::new(x1 + 0.01, y1)),
                super::spectrogram::spectrogram_color(
                    level,
                    view.config.min_db,
                    view.config.max_db,
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::comparison::OverlayIssueKind;
    use crate::audio::Note;

    use super::super::comparison::has_issue_overlapping;
    use super::*;
    use crate::audio::resources::SfxCategory;
    use crate::audio::{FmPreset, FormSection, Track};
    use crate::graphics::offscreen::offscreen_test_lock;

    const SR: u32 = 48_000;

    fn test_score(freq_base: f32) -> Score {
        Score {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            loop_ticks: 8,
            tracks: vec![
                Track::from_notes(
                    0,
                    FmPreset::Bass,
                    &[
                        Note {
                            start_tick: 0,
                            duration_ticks: 2,
                            frequency: freq_base,
                            velocity: 0.8,
                        },
                        Note {
                            start_tick: 4,
                            duration_ticks: 2,
                            frequency: freq_base * 1.25,
                            velocity: 0.75,
                        },
                    ],
                ),
                Track::from_notes(
                    1,
                    FmPreset::Bell,
                    &[Note {
                        start_tick: 0,
                        duration_ticks: 2,
                        frequency: freq_base * 4.0,
                        velocity: 0.5,
                    }],
                ),
            ],
        }
    }

    fn test_sfx_resource(id: &str, freq: f32, ticks: u32) -> SfxResource {
        SfxResource {
            schema_version: 1,
            id: id.to_owned(),
            patch_id: None,
            patch: Some(FmPatch::bell()),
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
        }
    }

    fn sfx_scenario(name: &str, items: Vec<SfxTrigger>, duration: f32) -> AudioReportScenario {
        AudioReportScenario::SfxSequence {
            name: name.to_owned(),
            items,
            catalog: Vec::new(),
            duration_seconds: duration,
        }
    }

    fn decode_png_dims_and_distinct(bytes: &[u8]) -> (u32, u32, usize) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut buf = vec![0_u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        let set: std::collections::BTreeSet<(u8, u8, u8)> = buf
            .chunks_exact(4)
            .step_by(89)
            .map(|px| (px[0], px[1], px[2]))
            .collect();
        (info.width, info.height, set.len())
    }

    #[test]
    fn scenario_types_render_audio_and_events() {
        let score_scenario = AudioReportScenario::ScoreLoop {
            name: "loop".into(),
            score: test_score(220.0),
            duration_seconds: 1.5,
        };
        let loop_render = score_scenario.render(SR).unwrap();
        assert!(!loop_render.mono.is_empty());
        assert!(rms_level(&loop_render.mono) > 0.02);
        assert!(loop_render.note_events.len() >= 4);
        assert!(loop_render.note_events_scheduled);

        let from_form = SongForm {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            patterns: vec![test_score(110.0)],
            sections: vec![FormSection::new("a", 0, 2)],
            loop_form: true,
        };
        let mut high_score = test_score(440.0);
        high_score.tempo_bpm = 160.0;
        let to_form = SongForm {
            tempo_bpm: 160.0,
            ticks_per_beat: 4,
            patterns: vec![high_score],
            sections: vec![FormSection::new("b", 0, 2)],
            loop_form: true,
        };
        let transition = AudioReportScenario::TrackTransition {
            name: "trans".into(),
            from_form,
            to_form,
            switch_at_seconds: 1.2,
            duration_seconds: 3.0,
        };
        let trans_render = transition.render(SR).unwrap();
        assert!(
            trans_render.annotations.len() >= 2,
            "{:?}",
            trans_render.annotations
        );
        assert!(trans_render.note_events.len() > 8);

        let effect = AudioReportScenario::Effect {
            name: "fx".into(),
            source: EffectSource::note(FmPatch::electric_piano(), 330.0, 0.6),
            duration_seconds: 1.5,
            parameters: EffectScenarioParams::default(),
        };
        let fx_render = effect.render(SR).unwrap();
        let diff: f32 = fx_render
            .mono
            .iter()
            .zip(fx_render.dry_mono.iter())
            .map(|(w, d)| (w - d).abs())
            .sum();
        assert!(diff / fx_render.mono.len() as f32 > 0.001);

        let sfx = sfx_scenario(
            "sfx",
            vec![
                SfxTrigger {
                    resource: test_sfx_resource("s1", 880.0, 12),
                    time_seconds: 0.1,
                },
                SfxTrigger {
                    resource: test_sfx_resource("s2", 1320.0, 12),
                    time_seconds: 0.4,
                },
            ],
            1.0,
        );
        let sfx_render = sfx.render(SR).unwrap();
        let ons = sfx_render
            .note_events
            .iter()
            .filter(|e| e.kind == NoteEventKind::NoteOn)
            .count();
        assert_eq!(ons, 2);
        assert_eq!(sfx_render.note_spans.len(), 2);
    }

    #[test]
    fn clean_report_passes_and_exports_wav_svg_png_and_json() {
        let scenario = AudioReportScenario::ScoreLoop {
            name: "clean_loop".into(),
            score: test_score(220.0),
            duration_seconds: 2.0,
        };
        let reference = scenario.render(SR).unwrap();
        let profile = AudioReportProfile::from_render(
            "clean_loop",
            &reference,
            AudioReportTolerances::default(),
        );
        let json = profile.to_json().unwrap();
        let parsed = AudioReportProfile::from_json(&json).unwrap();
        assert_eq!(parsed, profile);
        assert!(parsed.to_json().unwrap().len() < 60_000);

        let temp_dir =
            std::env::temp_dir().join(format!("syringa-report-test-{}", std::process::id()));
        let options = AudioReportRunOptions {
            output_dir: temp_dir.clone(),
            sample_rate: SR,
            wav_format: WavFormat::Float32,
            export_png: false,
        };
        let report = run_audio_report(&scenario, &profile, None, &options).unwrap();
        assert!(report.verdict.passed, "{:?}", report.verdict.failures);
        assert!(report.files.sync_png.is_none());
        assert!(report.files.wav.exists());
        assert!(report.files.sync_svg.exists());
        assert!(report.files.timeline_svg.exists());
        let read_back = RecordedAudio::read_wav(&report.files.wav).unwrap().unwrap();
        assert_eq!(read_back.sample_rate, SR);
        assert_eq!(read_back.samples.len(), report.audio.samples.len());
        std::fs::remove_dir_all(&temp_dir).ok();

        // One full PNG-exporting clean report with reference PCM into root target diagnostics.
        let _guard = offscreen_test_lock();
        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/reports/clean");
        let full_opts = AudioReportRunOptions {
            output_dir: out_dir,
            export_png: true,
            ..options
        };
        let full =
            run_audio_report(&scenario, &profile, Some(&reference.mono), &full_opts).unwrap();
        assert!(full.verdict.passed, "{:?}", full.verdict.failures);
        for path in [
            full.files.sync_png.as_ref().unwrap(),
            full.files.waveform_png.as_ref().unwrap(),
            full.files.envelope_png.as_ref().unwrap(),
            full.files.spectrogram_png.as_ref().unwrap(),
            full.files.timeline_png.as_ref().unwrap(),
            full.files.difference_png.as_ref().unwrap(),
        ] {
            let bytes = std::fs::read(path).unwrap();
            let (w, h, distinct) = decode_png_dims_and_distinct(&bytes);
            assert_eq!((w, h), (REPORT_PX_WIDTH, REPORT_PX_HEIGHT));
            assert!(distinct > 5, "non-uniform PNG {}", path.display());
        }
        for svg_path in [
            &full.files.sync_svg,
            &full.files.waveform_svg,
            &full.files.envelope_svg,
            &full.files.spectrogram_svg,
            &full.files.timeline_svg,
        ] {
            let text = std::fs::read_to_string(svg_path).unwrap();
            crate::graphics::vector::assert_valid_svg_xml(&text);
        }
        let manifest_text = std::fs::read_to_string(&full.files.report_json).unwrap();
        let manifest: AudioReportManifest = serde_json::from_str(&manifest_text).unwrap();
        assert!(manifest.verdict.passed);
        assert_eq!(
            manifest.timeline_range_seconds[1],
            full.timeline_range_seconds.1
        );
        assert_eq!(full.row_plot_rects.len(), 4);
        for rect in &full.row_plot_rects[1..] {
            assert!((rect.min.x - full.row_plot_rects[0].min.x).abs() < 1e-6);
            assert!((rect.max.x - full.row_plot_rects[0].max.x).abs() < 1e-6);
        }
    }

    #[test]
    fn five_reference_defects_fail_metrics_and_align_in_sync_window() {
        let _guard = offscreen_test_lock();
        let reference_scenario = sfx_scenario(
            "ref_sfx",
            vec![
                SfxTrigger {
                    resource: test_sfx_resource("a0", 523.25, 10),
                    time_seconds: 0.08,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a1", 659.25, 10),
                    time_seconds: 0.36,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a2", 783.99, 10),
                    time_seconds: 0.64,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a3", 1046.5, 10),
                    time_seconds: 0.92,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a4", 587.33, 10),
                    time_seconds: 1.2,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a5", 698.46, 10),
                    time_seconds: 1.48,
                },
                SfxTrigger {
                    resource: test_sfx_resource("a6", 880.0, 10),
                    time_seconds: 1.76,
                },
            ],
            3.0,
        );
        let reference = reference_scenario.render(SR).unwrap();
        let tolerances = AudioReportTolerances {
            stuck_note_seconds: 0.35,
            ..AudioReportTolerances::default()
        };
        let profile = AudioReportProfile::from_render("sfx_reference", &reference, tolerances);

        let mut base_items = vec![
            SfxTrigger {
                resource: test_sfx_resource("a0", 523.25, 10),
                time_seconds: 0.08,
            },
            SfxTrigger {
                resource: test_sfx_resource("a1", 659.25, 10),
                time_seconds: 0.36,
            },
            SfxTrigger {
                resource: test_sfx_resource("a2", 783.99, 10),
                time_seconds: 0.64,
            },
            SfxTrigger {
                resource: test_sfx_resource("a3", 1046.5, 10),
                time_seconds: 0.92,
            },
            SfxTrigger {
                resource: test_sfx_resource("a4", 587.33, 10),
                time_seconds: 1.2,
            },
            SfxTrigger {
                resource: test_sfx_resource("a5", 698.46, 10),
                time_seconds: 1.48,
            },
            SfxTrigger {
                resource: test_sfx_resource("a6", 880.0, 10),
                time_seconds: 1.76,
            },
        ];

        // 1. Silence dropout in [0.42..0.82] (covers a1/a2 gap region; also zero PCM directly).
        let mut dropout_pcm = reference.mono.clone();
        for s in &mut dropout_pcm[(SR as f32 * 0.42) as usize..(SR as f32 * 0.85) as usize] {
            *s = 0.0;
        }
        // 2. Overlay second track in [1.05..1.55].
        let mut layered_pcm = reference.mono.clone();
        for (i, s) in layered_pcm[(SR as f32 * 1.05) as usize..(SR as f32 * 1.55) as usize]
            .iter_mut()
            .enumerate()
        {
            let t = (i + (SR as f32 * 1.05) as usize) as f32 / SR as f32;
            *s += 0.22 * (std::f32::consts::TAU * 2_493.0 * t).sin();
        }
        // 3. Clicks in [1.75..1.95].
        let mut click_pcm = reference.mono.clone();
        for k in 0..4_usize {
            let idx = (SR as f32 * 1.75) as usize + k * 900;
            click_pcm[idx] = 0.85;
            click_pcm[idx + 1] = -0.85;
        }

        struct Case {
            slug: &'static str,
            scenario: AudioReportScenario,
            kind: Option<OverlayIssueKind>,
            window: (f32, f32),
            reason_token: &'static str,
        }

        let cases = vec![
            Case {
                slug: "dropout",
                scenario: AudioReportScenario::Recorded {
                    audio: mono_to_stereo(&dropout_pcm, SR),
                    label: "dropout".into(),
                },
                kind: Some(OverlayIssueKind::VolumeDrop),
                window: (0.42, 0.85),
                reason_token: "level drop",
            },
            Case {
                slug: "second-track",
                scenario: AudioReportScenario::Recorded {
                    audio: mono_to_stereo(&layered_pcm, SR),
                    label: "second-track".into(),
                },
                kind: Some(OverlayIssueKind::LayeredTrack),
                window: (1.05, 1.55),
                reason_token: "2nd track",
            },
            Case {
                slug: "click",
                scenario: AudioReportScenario::Recorded {
                    audio: mono_to_stereo(&click_pcm, SR),
                    label: "click".into(),
                },
                kind: Some(OverlayIssueKind::Click),
                window: (1.75, 1.95),
                reason_token: "click",
            },
            // 4. Stuck voice: last SFX extended far beyond clip end -> open stuck span in scenario note map.
            Case {
                slug: "stuck-voice",
                scenario: {
                    let mut items = base_items.clone();
                    items.push(SfxTrigger {
                        resource: test_sfx_resource("stuck", 440.0, 120),
                        time_seconds: 2.35,
                    });
                    sfx_scenario("stuck_voice", items, 3.0)
                },
                kind: None,
                window: (2.35, 2.95),
                reason_token: "stuck",
            },
            // 5. Missing/cut SFX: remove one isolated trigger (at 1.48s) -> note window count mismatch.
            Case {
                slug: "cut-sfx",
                scenario: {
                    base_items.remove(5);
                    sfx_scenario("cut_sfx", base_items.clone(), 3.0)
                },
                kind: None,
                window: (1.48, 1.62),
                reason_token: "note window",
            },
        ];

        let root_diag = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/reports/defects");
        for case in cases {
            let out_dir = root_diag.join(case.slug);
            let options = AudioReportRunOptions {
                output_dir: out_dir,
                sample_rate: SR,
                wav_format: WavFormat::Float32,
                export_png: true,
            };
            let report =
                run_audio_report(&case.scenario, &profile, Some(&reference.mono), &options)
                    .unwrap();
            assert!(
                !report.verdict.passed,
                "case {} unexpectedly passed: {:?}",
                case.slug, report.verdict
            );
            if let Some(kind) = case.kind {
                assert!(
                    has_issue_overlapping(
                        &report.verdict.issues,
                        kind,
                        case.window.0,
                        case.window.1
                    ),
                    "case {} missing issue kind {:?} in {:?}: issues={:?}",
                    case.slug,
                    kind,
                    case.window,
                    report.verdict.issues
                );
            }
            assert!(
                report
                    .verdict
                    .failures
                    .iter()
                    .any(|f| f.contains(case.reason_token) || f.contains("overlay")),
                "case {} unexpected failures: {:?}",
                case.slug,
                report.verdict.failures
            );
            assert!(
                report
                    .verdict
                    .windows
                    .iter()
                    .any(|w| w.end_seconds > case.window.0 - 0.15
                        && w.start_seconds < case.window.1 + 0.15),
                "case {} windows do not cover defect {:?}: windows={:?}",
                case.slug,
                case.window,
                report.verdict.windows
            );

            // Synchronized panel geometry: all 4 rows share identical x bounds and timeline range.
            assert_eq!(report.row_plot_rects.len(), 4);
            for rect in &report.row_plot_rects[1..] {
                assert!((rect.min.x - report.row_plot_rects[0].min.x).abs() < 1e-5);
                assert!((rect.max.x - report.row_plot_rects[0].max.x).abs() < 1e-5);
            }
            assert_eq!(report.timeline_range_seconds.0, 0.0);

            let manifest: AudioReportManifest =
                serde_json::from_str(&std::fs::read_to_string(&report.files.report_json).unwrap())
                    .unwrap();
            assert!(!manifest.verdict.passed);
            assert!(report.files.wav.exists());
            for png_opt in [
                &report.files.sync_png,
                &report.files.waveform_png,
                &report.files.envelope_png,
                &report.files.spectrogram_png,
                &report.files.timeline_png,
                &report.files.difference_png,
            ] {
                let path = png_opt.as_ref().unwrap();
                let (w, h, distinct) = decode_png_dims_and_distinct(&std::fs::read(path).unwrap());
                assert_eq!((w, h), (REPORT_PX_WIDTH, REPORT_PX_HEIGHT));
                assert!(distinct > 4);
            }
        }
    }
}
