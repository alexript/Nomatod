//! Offline export of score/fragment audio to WAV and engine graph sheets to
//! SVG/PNG via `syringa-p` engine exporters. Never touches live transport state.

use std::fs;
use std::path::{Path, PathBuf};

use syringa_p::audio::analysis::TimelineLanes;
use syringa_p::audio::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramSceneOptions,
};
use syringa_p::audio::telemetry::{
    EffectsSnapshot, OutputMetricsSnapshot, SequencerSnapshot, VoiceSnapshot,
};
use syringa_p::audio::viz::{
    AudioGraphWindow, BusLevels, EffectReturnLevels, NoteSpan, VoiceHistorySample,
    note_spans_from_events,
};
use syringa_p::audio::{RecordedAudio, WavFormat, note_events_to_timeline};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint, save_scene_svg};

use crate::EditorApp;
use crate::live_engine::LiveAudioCore;
use crate::visualization::{EnginePanelInputs, draw_export_diagnostic_sheet};

pub const EXPORT_W: u32 = 1_600;
pub const EXPORT_H: u32 = 1_000;

#[derive(Debug, Clone, PartialEq)]
pub struct EditorExportOptions {
    pub sample_rate: u32,
    pub wav_format: WavFormat,
    pub include_sfx_overlay: bool,
    pub seconds_override: Option<f32>,
}

impl Default for EditorExportOptions {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            wav_format: WavFormat::Pcm16,
            include_sfx_overlay: false,
            seconds_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorExportPaths {
    pub wav: PathBuf,
    pub dashboard_svg: PathBuf,
    pub dashboard_png: PathBuf,
    pub spectrogram_svg: PathBuf,
    pub spectrogram_png: PathBuf,
}

impl EditorExportPaths {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            wav: dir.join("editor_export.wav"),
            dashboard_svg: dir.join("editor_dashboard.svg"),
            dashboard_png: dir.join("editor_dashboard.png"),
            spectrogram_svg: dir.join("editor_spectrogram.svg"),
            spectrogram_png: dir.join("editor_spectrogram.png"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportRenderResult {
    pub audio: RecordedAudio,
    pub duration_seconds: f32,
    pub music_voices: VoiceSnapshot,
    pub sfx_voices: VoiceSnapshot,
    pub effects: EffectsSnapshot,
    pub sequencer: SequencerSnapshot,
    pub timeline: TimelineLanes,
    pub spans: Vec<NoteSpan>,
    pub dry_block: Vec<f32>,
    pub wet_block: Vec<f32>,
}

pub fn export_spectrogram_options() -> SpectrogramSceneOptions {
    SpectrogramSceneOptions {
        width: EXPORT_W as f32,
        height: EXPORT_H as f32,
        world_height: 12.0,
        max_columns: 96,
        max_rows: 40,
        colorbar_steps: 24,
        ..Default::default()
    }
}

impl EditorApp {
    pub fn render_export_audio(
        &self,
        options: &EditorExportOptions,
    ) -> Result<RecordedAudio, String> {
        self.render_export_bundle(options)
            .map(|bundle| bundle.audio)
    }

    pub fn render_export_bundle(
        &self,
        options: &EditorExportOptions,
    ) -> Result<ExportRenderResult, String> {
        let sr = options.sample_rate.clamp(8_000, 192_000);
        let project = self.state.project.clone();
        let mut fx = self.state.fx_settings.clone();
        fx.muted = false; // export renders the score even if monitor is muted
        fx.polyphony_limit = self.state.polyphony.clamp(4, 8);

        let mut sfx_model = self.state.sfx.clone();
        sfx_model.set_catalog_from_library(&self.state.patch_library);

        let bpm = project.tempo_bpm.max(1.0);
        let tpb = project.ticks_per_beat.max(1);
        let frag = self.live.loop_fragment().or(self.state.loop_fragment_range);
        let seconds = match options.seconds_override {
            Some(sec) => sec.clamp(0.2, 60.0),
            None => {
                if let Some((start, end)) = frag {
                    let one_pass = (end - start).max(1) as f32 * 60.0 / (bpm * tpb as f32);
                    if one_pass < 0.5 {
                        one_pass * 2.0
                    } else {
                        one_pass
                    }
                } else {
                    project.current_pattern_ref().loop_ticks as f32 * 60.0 / (bpm * tpb as f32)
                }
            }
        };
        let seconds = seconds.clamp(0.05, 60.0);
        let total_frames = (seconds * sr as f32).round().max(64.0) as usize;

        let mut fresh = LiveAudioCore::new(&project, &sfx_model, fx, sr)?;
        if let Some((start, end)) = frag {
            fresh.set_loop_fragment(&project, Some((start, end)))?;
        }
        fresh.play();
        if options.include_sfx_overlay {
            fresh.trigger_sfx_model_at(&sfx_model, 0.0)?;
        }

        let mut stereo = Vec::with_capacity(total_frames * 2);
        let mut dry_block = Vec::new();
        let mut wet_block = Vec::new();
        let mut rendered = 0_usize;
        while rendered < total_frames {
            let step = (total_frames - rendered).min(512);
            let chunk = fresh.advance_frames(step);
            stereo.extend_from_slice(
                &chunk.interleaved_stereo[..chunk.interleaved_stereo.len().min(step * 2)],
            );
            dry_block = chunk.music_dry_mono;
            wet_block = chunk.music_bus_mono;
            rendered += step;
        }
        stereo.truncate(total_frames * 2);

        let audio = RecordedAudio::new(sr, 2, stereo);
        let duration_seconds = audio.duration_seconds() as f32;
        let events = fresh.note_events.clone();
        let spans = note_spans_from_events(&events, duration_seconds, sr);
        let timeline = note_events_to_timeline(&events, 16, sr);

        Ok(ExportRenderResult {
            audio,
            duration_seconds,
            music_voices: fresh.music_voice_snapshot(),
            sfx_voices: fresh.sfx_voice_snapshot(),
            effects: EffectsSnapshot::capture(fresh.effects()),
            sequencer: fresh.sequencer.snapshot(),
            timeline,
            spans,
            dry_block,
            wet_block,
        })
    }

    pub fn build_export_dashboard_scene(
        &self,
        bundle: &ExportRenderResult,
        spectrogram: &Spectrogram,
        font: &VectorFont<'_>,
        width: u32,
        height: u32,
    ) -> Scene {
        let mut scene = Scene::new(
            syringa_p::graphics::Color::rgba(0.03, 0.045, 0.075, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(width.max(1) as f32, height.max(1) as f32),
                world_height: 12.0,
            },
        );

        let mut left = Vec::with_capacity(bundle.audio.frames());
        let mut right = Vec::with_capacity(bundle.audio.frames());
        for frame in bundle.audio.samples.chunks_exact(2) {
            left.push(frame[0]);
            right.push(frame[1]);
        }
        let window = AudioGraphWindow {
            left: &left,
            right: &right,
            start_seconds: 0.0,
            duration_seconds: bundle.audio.duration_seconds() as f32,
        };
        let mono_len = left.len().min(4_096);
        let music_levels = BusLevels::from_pcm(&left);
        let sfx_levels = BusLevels::from_pcm(&right);
        let sends = bundle.effects.music_sends;
        let delay_mix = bundle.effects.delay.mix;
        let reverb_mix = bundle.effects.reverb.mix;
        let dist_mix = bundle.effects.distortion.mix;
        let returns = EffectReturnLevels {
            delay: (music_levels.rms * sends.delay * delay_mix).min(1.0),
            reverb: (music_levels.rms * sends.reverb * reverb_mix).min(1.0),
            distortion: (music_levels.rms * sends.distortion * dist_mix).min(1.0),
        };
        let metrics = OutputMetricsSnapshot {
            underrun_count: 0,
            stream_errors: 0,
            render_block_ns: 200_000,
            budget_ns: 10_666_666,
            budget_overruns: 0,
        };
        let seq_snapshot = bundle.sequencer;
        let ratio_history: Vec<(f32, f32)> = (0..16).map(|i| (i as f32 * 0.05, 0.02)).collect();
        let queue_history: Vec<(f32, f32)> = (0..16).map(|i| (i as f32 * 0.05, 0.4)).collect();
        let history: Vec<VoiceHistorySample> = (0..32)
            .map(|i| VoiceHistorySample {
                time_seconds: i as f32 * (bundle.duration_seconds / 32.0).max(0.01),
                active: bundle.music_voices.active_voices,
                limit: bundle.music_voices.polyphony_limit,
                steals: bundle.music_voices.voice_stealing_count,
            })
            .collect();
        let fallback_spans: Vec<NoteSpan> = bundle.spans.clone();
        let dry_ref: &[f32] = if bundle.dry_block.is_empty() {
            &left[..mono_len]
        } else {
            &bundle.dry_block
        };
        let wet_ref: &[f32] = if bundle.wet_block.is_empty() {
            &left[..mono_len]
        } else {
            &bundle.wet_block
        };

        let inputs = EnginePanelInputs {
            sample_rate: bundle.audio.sample_rate,
            window,
            spectrogram,
            music_voices: bundle.music_voices,
            sfx_voices: bundle.sfx_voices,
            voice_history: &history,
            timeline: &bundle.timeline,
            spans: &fallback_spans,
            sequencer: Some(&seq_snapshot),
            timeline_range_seconds: (0.0, bundle.duration_seconds.max(1.0)),
            effects_snapshot: &bundle.effects,
            music_bus_levels: music_levels,
            sfx_bus_levels: sfx_levels,
            returns,
            dry: dry_ref,
            wet: wet_ref,
            music_muted: fx_muted_music(&self.state.fx_settings),
            sfx_muted: false,
            output_metrics: &metrics,
            queue_fill_ratio: 0.5,
            render_ratio_history: &ratio_history,
            queue_history: &queue_history,
        };
        draw_export_diagnostic_sheet(font, &mut scene, width, height, &inputs);
        scene
    }

    fn prepare_cpu_exports(
        &self,
        out_dir: &Path,
        options: &EditorExportOptions,
    ) -> Result<
        (
            EditorExportPaths,
            Spectrogram,
            Scene,
            SpectrogramSceneOptions,
        ),
        String,
    > {
        fs::create_dir_all(out_dir).map_err(|error| error.to_string())?;
        let paths = EditorExportPaths::in_dir(out_dir);
        let bundle = self.render_export_bundle(options)?;

        let config = SpectrogramConfig {
            sample_rate: bundle.audio.sample_rate,
            ..Default::default()
        };
        let spectrogram =
            SpectrogramAnalyzer::new().from_interleaved(&bundle.audio.samples, 2, &config);
        let spec_options = export_spectrogram_options();

        bundle
            .audio
            .write_wav(&paths.wav, options.wav_format)
            .map_err(|error| error.to_string())?;
        spectrogram
            .save_svg(&paths.spectrogram_svg, &spec_options)
            .map_err(|error| error.to_string())?;

        let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
        let dashboard_scene =
            self.build_export_dashboard_scene(&bundle, &spectrogram, &font, EXPORT_W, EXPORT_H);
        save_scene_svg(&dashboard_scene, EXPORT_W, EXPORT_H, &paths.dashboard_svg)
            .map_err(|error| error.to_string())?;

        Ok((paths, spectrogram, dashboard_scene, spec_options))
    }

    /// CPU-only export of WAV + dashboard SVG + standalone spectrogram SVG (no GPU).
    pub fn export_svg_files(&self, out_dir: impl AsRef<Path>) -> Result<EditorExportPaths, String> {
        let (paths, _, _, _) =
            self.prepare_cpu_exports(out_dir.as_ref(), &EditorExportOptions::default())?;
        Ok(paths)
    }

    /// Full export: WAV, 2 SVGs and 2 PNGs rendered by one sequential `OffscreenSceneRenderer`.
    pub fn export_current_audio_and_graphs(
        &self,
        out_dir: impl AsRef<Path>,
    ) -> Result<EditorExportPaths, String> {
        let (paths, spectrogram, dashboard_scene, spec_options) =
            self.prepare_cpu_exports(out_dir.as_ref(), &EditorExportOptions::default())?;
        let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
        let spectrogram_scene = spectrogram.to_scene(&font, &spec_options);

        for png_path in [&paths.dashboard_png, &paths.spectrogram_png] {
            if let Some(parent) = png_path.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
        }

        let mut renderer =
            OffscreenSceneRenderer::new(EXPORT_W, EXPORT_H).map_err(|error| error.to_string())?;
        renderer
            .save_scene_png(&dashboard_scene, &paths.dashboard_png)
            .map_err(|error| error.to_string())?;
        renderer
            .save_scene_png(&spectrogram_scene, &paths.spectrogram_png)
            .map_err(|error| error.to_string())?;
        drop(renderer);

        Ok(paths)
    }
}

fn fx_muted_music(settings: &crate::MixerFxSettings) -> bool {
    settings.muted || settings.music_volume <= 0.0
}

/// Stack-based XML tag balance checker ignoring declarations, comments and self-closing tags.
pub fn svg_tag_balance_ok(text: &str) -> bool {
    let mut stack: Vec<String> = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        if text[index..].starts_with("<!--") {
            match text[index + 4..].find("-->") {
                Some(end) => {
                    index += 4 + end + 3;
                    continue;
                }
                None => return false,
            }
        }
        let Some(close_rel) = text[index..].find('>') else {
            return false;
        };
        let inner = text[index + 1..index + close_rel].trim();
        index += close_rel + 1;
        if inner.is_empty() || inner.starts_with('?') || inner.starts_with('!') {
            continue;
        }
        if let Some(name) = inner.strip_prefix('/') {
            let name = name.trim();
            if stack.pop().as_deref() != Some(name) {
                return false;
            }
        } else if !inner.ends_with('/') {
            let tag_name = inner.split_whitespace().next().unwrap_or("").to_owned();
            if tag_name.is_empty() {
                return false;
            }
            stack.push(tag_name);
        }
    }
    stack.is_empty()
}
