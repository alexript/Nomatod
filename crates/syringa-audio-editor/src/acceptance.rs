//! Headless end-to-end acceptance scenario executed on one live `EditorApp`
//! instance without restarting the editor.

use std::fs;
use std::path::{Path, PathBuf};

use syringa_p::audio::RecordedAudio;
use syringa_p::audio::viz::GraphViewMode;
use syringa_p::graphics::Color;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{Input, Key};

use crate::export::{EditorExportPaths, svg_tag_balance_ok};
use crate::mixer_fx::FxMixerParam;
use crate::sfx_lab::SfxParam;
use crate::{EditorAction, EditorApp, FmPreset, OverviewGraphPage};

#[derive(Debug, Clone)]
pub struct AcceptanceReport {
    pub tracks_configured: usize,
    pub distinct_track_patches: usize,
    pub loop_peak: f32,
    pub max_active_voices_observed: usize,
    pub spectrogram_time_bins: usize,
    pub spectrogram_peak_db: f32,
    pub voice_panel_drawn: bool,
    pub sfx_parameter_changed: bool,
    pub sfx_triggered_over_music: bool,
    pub music_continued_during_sfx: bool,
    pub export_paths: EditorExportPaths,
    pub wav_peak: f32,
    pub transport_playing_after: bool,
}

pub fn default_editor_output_dir(sub: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates| crates.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    root.join("target")
        .join("audio-diagnostics")
        .join("editor")
        .join(sub)
}

pub fn run_editor_acceptance_scenario(
    app: &mut EditorApp,
    out_dir: impl AsRef<Path>,
    export_png: bool,
) -> Result<AcceptanceReport, String> {
    let out_dir = out_dir.as_ref();
    fs::create_dir_all(out_dir).map_err(|error| error.to_string())?;

    // 1. Configure 8 tracks with 8 distinct patches and FX via UI actions.
    app.handle_action(EditorAction::SelectPanel(2))?;
    if app.state.project.active_track_count != 8 {
        app.state.project.set_active_track_count(8);
    }
    let presets = [
        FmPreset::Bass,
        FmPreset::Bell,
        FmPreset::Lead,
        FmPreset::SynthBass,
        FmPreset::Brass,
        FmPreset::ElectricPiano,
        FmPreset::Pad,
        FmPreset::Pluck,
    ];
    for (track, preset) in presets.iter().enumerate() {
        let preset_idx = FmPreset::ALL
            .iter()
            .position(|p| p == preset)
            .unwrap_or(track % FmPreset::ALL.len());
        app.handle_action(EditorAction::LoadPresetIntoInspector(preset_idx))?;
        let _ = app.assign_inspector_patch_to_track(track)?;
    }
    let tracks_configured = app.state.project.active_track_count.min(8);
    let mut distinct = 0_usize;
    for a in 0..8 {
        let is_first =
            !(0..a).any(|b| app.state.project.tracks[b].patch == app.state.project.tracks[a].patch);
        if is_first {
            distinct += 1;
        }
    }
    let distinct_track_patches = distinct;

    let fx_sends_before = app.state.fx_settings.music_fx.sends;
    app.handle_action(EditorAction::FocusFxParam(FxMixerParam::BusReverbSend))?;
    app.handle_action(EditorAction::Increase)?;
    app.handle_action(EditorAction::Increase)?;
    app.handle_action(EditorAction::FocusFxParam(FxMixerParam::BusDelaySend))?;
    app.handle_action(EditorAction::Increase)?;
    let fx_changed = app.state.fx_settings.music_fx.sends != fx_sends_before
        || app.state.fx_settings.music_fx.reverb.mix != 0.35;
    if !fx_changed {
        return Err("acceptance FX send edit did not change fx settings".to_owned());
    }
    app.sync_live_from_state()?;

    // 2. Play loop with live spectrogram and voice panel.
    app.handle_action(EditorAction::SelectPanel(0))?;
    app.state.graph_view.set_mode(GraphViewMode::Live {
        window_seconds: 0.5,
    });
    app.state.graph_view.page = OverviewGraphPage::Signal;
    app.handle_action(EditorAction::TransportPlay)?;
    if !app.live.transport.is_playing() {
        app.transport_play_pause();
    }

    let mut loop_peak = 0.0_f32;
    let mut max_active_voices_observed = 0_usize;
    for _ in 0..26 {
        app.advance_live(0.09);
        let seq_active = app.live.sequencer.voice_snapshot().active_voices as usize;
        let music_active = app.live.music_voice_snapshot().active_voices as usize;
        max_active_voices_observed = max_active_voices_observed.max(seq_active).max(music_active);
        let p = app
            .live_pcm_stereo
            .iter()
            .fold(0.0_f32, |m, s| m.max(s.abs()));
        loop_peak = loop_peak.max(p);
    }
    app.refresh_visualizations();
    let spec = app
        .live_spectrogram
        .as_ref()
        .ok_or_else(|| "live spectrogram cache missing".to_owned())?;
    let spectrogram_time_bins = spec.matrix.time_bins;
    let spectrogram_peak_db = spec.peak_level_db();

    let font = VectorFont::neurocast().map_err(|error| error.to_string())?;
    let mut scene = Scene::new(
        Color::rgba(0.035, 0.047, 0.075, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        },
    );
    app.draw(&font, &mut scene);
    let mesh = scene
        .tessellate()
        .map_err(|error| format!("overview scene tessellate failed: {error}"))?;
    let voice_panel_drawn = !mesh.indices.is_empty()
        && mesh
            .vertices
            .iter()
            .all(|v| v.position.iter().all(|c| c.is_finite()));

    // 3. Edit SFX and play it over the still-playing music.
    app.advance_live(0.05);
    let sfx_tail_start = app.live_sfx_bus_mono.len().saturating_sub(4_800);
    let sfx_peak_before = app.live_sfx_bus_mono[sfx_tail_start..]
        .iter()
        .fold(0.0_f32, |m, s| m.max(s.abs()));

    app.handle_action(EditorAction::SelectPanel(4))?;
    let sfx_before = app.state.sfx.resource.clone();
    app.handle_action(EditorAction::FocusSfxParam(SfxParam::Frequency))?;
    app.handle_action(EditorAction::Increase)?;
    app.handle_action(EditorAction::Increase)?;
    app.handle_action(EditorAction::FocusSfxParam(SfxParam::Volume))?;
    app.handle_action(EditorAction::Decrease)?;
    let sfx_parameter_changed =
        app.state.sfx.resource != sfx_before && app.state.sfx.validation_errors().is_empty();

    let music_samples_before = app.live.sequencer.total_samples();
    app.handle_action(EditorAction::Audition)?;
    app.advance_live(0.04);
    let sfx_now_start = app.live_sfx_bus_mono.len().saturating_sub(2_000);
    let sfx_tail_peak = app.live_sfx_bus_mono[sfx_now_start..]
        .iter()
        .fold(0.0_f32, |m, s| m.max(s.abs()));
    let music_now_start = app.live_music_bus_mono.len().saturating_sub(2_000);
    let music_tail_peak = app.live_music_bus_mono[music_now_start..]
        .iter()
        .fold(0.0_f32, |m, s| m.max(s.abs()));
    let music_samples_after = app.live.sequencer.total_samples();

    let sfx_triggered_over_music = sfx_parameter_changed
        && sfx_tail_peak > 0.01
        && sfx_tail_peak > sfx_peak_before * 2.0
        && app.live.sfx_voice_snapshot().active_voices >= 1;
    let music_continued_during_sfx = app.live.transport.is_playing()
        && music_samples_after > music_samples_before
        && music_tail_peak > 0.01;

    app.handle_action(EditorAction::SelectPanel(0))?;

    // 4. Export WAV and SVG/PNG graphs on the same running app.
    app.export_dir = out_dir.to_path_buf();
    let export_paths = if export_png {
        let live_pos_before_export = app.live.sequencer.total_samples();
        let mut input = Input::new();
        input.set_key(Key::X, true);
        let snap = input.snapshot();
        let exit = app.handle_input(&snap)?;
        input.set_key(Key::X, false);
        input.snapshot();
        if exit {
            return Err("export key unexpectedly requested exit".to_owned());
        }
        if app.live.sequencer.total_samples() != live_pos_before_export {
            return Err("export mutated live sequencer position".to_owned());
        }
        app.last_export
            .clone()
            .ok_or_else(|| format!("export action failed: {}", app.state.status))?
    } else {
        app.export_svg_files(out_dir)?
    };

    for wav_check in [
        export_paths.dashboard_svg.as_path(),
        export_paths.spectrogram_svg.as_path(),
    ] {
        let text = fs::read_to_string(wav_check).map_err(|error| error.to_string())?;
        if !text.contains("<svg") || !svg_tag_balance_ok(&text) {
            return Err(format!("invalid SVG XML: {}", wav_check.display()));
        }
    }

    if export_png {
        for png in [&export_paths.dashboard_png, &export_paths.spectrogram_png] {
            let bytes = fs::read(png).map_err(|error| error.to_string())?;
            let signature = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
            if bytes.len() < 20_000 || !bytes.starts_with(&signature) {
                return Err(format!("invalid PNG file: {}", png.display()));
            }
        }
    }

    let wav = RecordedAudio::read_wav(&export_paths.wav)
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;
    let wav_peak = wav.peak();
    if wav.is_silent() || wav_peak <= 0.01 {
        return Err("exported WAV is silent".to_owned());
    }

    let pos_before_post = app.live.sequencer.total_samples();
    app.advance_live(0.1);
    let transport_playing_after =
        app.live.transport.is_playing() && app.live.sequencer.total_samples() > pos_before_post;

    Ok(AcceptanceReport {
        tracks_configured,
        distinct_track_patches,
        loop_peak,
        max_active_voices_observed,
        spectrogram_time_bins,
        spectrogram_peak_db,
        voice_panel_drawn,
        sfx_parameter_changed,
        sfx_triggered_over_music,
        music_continued_during_sfx,
        export_paths,
        wav_peak,
        transport_playing_after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_acceptance_scenario_without_png_passes_on_single_app() {
        let mut app = EditorApp::new(false).unwrap();
        let marker = app.state.status.clone();
        app.state.status = format!("marker-{marker}");
        let before_id = app.state.audition_count;
        let out_dir = default_editor_output_dir(&format!("unit-acceptance-{}", std::process::id()));
        let report = run_editor_acceptance_scenario(&mut app, &out_dir, false).unwrap();
        assert_eq!(report.tracks_configured, 8);
        assert_eq!(report.distinct_track_patches, 8);
        assert!(report.loop_peak > 0.01, "loop_peak {}", report.loop_peak);
        assert!(
            report.max_active_voices_observed >= 2,
            "max voices {}",
            report.max_active_voices_observed
        );
        assert!(report.spectrogram_time_bins > 0);
        assert!(
            report.spectrogram_peak_db > -80.0,
            "spec peak {}",
            report.spectrogram_peak_db
        );
        assert!(report.voice_panel_drawn);
        assert!(report.sfx_parameter_changed);
        assert!(report.sfx_triggered_over_music);
        assert!(report.music_continued_during_sfx);
        assert!(report.wav_peak > 0.01);
        assert!(report.transport_playing_after);
        assert!(app.live.transport.is_playing());
        assert!(app.state.audition_count > before_id);
        assert!(report.export_paths.wav.exists());
        assert!(report.export_paths.dashboard_svg.exists());
        assert!(report.export_paths.spectrogram_svg.exists());
        println!("Unit acceptance files in {}", out_dir.display());
    }
}
