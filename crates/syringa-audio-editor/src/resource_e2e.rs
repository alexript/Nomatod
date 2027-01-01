use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use syringa_p::audio::analysis::{SpectrumAnalyzer, WindowFunction};
use syringa_p::audio::recording::{RecordedAudio, WavFormat};
use syringa_p::audio::resources::{MusicResource, PatchResource, SfxResource};
use syringa_p::audio::{FmSynth, Sequencer, VoiceKind};

use crate::acceptance::default_editor_output_dir;
use crate::export::svg_tag_balance_ok;
use crate::resource_smoke::fnv1a_hash_u64;
use crate::resource_store::{ResourceKind, ResourceWorkspace};
use crate::{EditorApp, SfxParam};

pub const E2E_DEFAULT_CACHE_SUBDIR: &str = "editor-resource-e2e-cache";
const E2E_SAMPLE_RATE: u32 = 48_000;

#[derive(Debug, Clone)]
pub struct ResourceE2eOptions {
    pub workspace_root: PathBuf,
    pub out_dir: PathBuf,
    pub cache_target_dir: PathBuf,
    pub music_id: Option<String>,
    pub sfx_id: Option<String>,
    pub skip_baseline_build: bool,
}

impl ResourceE2eOptions {
    pub fn default_for_workspace_root(workspace_root: PathBuf) -> Self {
        let cache_target_dir = workspace_root.join("target").join(E2E_DEFAULT_CACHE_SUBDIR);
        Self {
            workspace_root,
            out_dir: default_editor_output_dir("resource-e2e"),
            cache_target_dir,
            music_id: None,
            sfx_id: None,
            skip_baseline_build: false,
        }
    }
}

impl Default for ResourceE2eOptions {
    fn default() -> Self {
        Self::default_for_workspace_root(detect_workspace_root())
    }
}

pub fn detect_workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceE2eReport {
    pub music_id: String,
    pub sfx_id: String,
    pub stable_ids_preserved: bool,
    pub source_workspace_content_untouched: bool,
    pub baseline_music_hash: u64,
    pub edited_music_hash: u64,
    pub baseline_sfx_hash: u64,
    pub edited_sfx_hash: u64,
    pub music_differs_from_baseline: bool,
    pub sfx_differs_from_baseline: bool,
    pub music_matches_saved_resource: bool,
    pub sfx_matches_saved_resource: bool,
    pub game_binary_embedded_smoke_passed: bool,
    pub ran_with_content_dir_removed_and_empty_cwd: bool,
    pub baseline_music_wav: PathBuf,
    pub edited_music_wav: PathBuf,
    pub baseline_sfx_wav: PathBuf,
    pub edited_sfx_wav: PathBuf,
    pub baseline_music_spectrogram_svg: PathBuf,
    pub edited_music_spectrogram_svg: PathBuf,
    pub baseline_sfx_spectrogram_svg: PathBuf,
    pub edited_sfx_spectrogram_svg: PathBuf,
    pub baseline_music_spectrogram_png: PathBuf,
    pub edited_music_spectrogram_png: PathBuf,
    pub baseline_sfx_spectrogram_png: PathBuf,
    pub edited_sfx_spectrogram_png: PathBuf,
    pub baseline_direct_sfx_wav: PathBuf,
    pub edited_direct_sfx_wav: PathBuf,
    pub baseline_direct_sfx_hash: u64,
    pub edited_direct_sfx_hash: u64,
    pub png_exported: bool,
    pub png_files_valid: bool,
    pub spectrograms_valid: bool,
    pub offline_cargo_build_used: bool,
    pub music_spectral_centroid_shift_hz: f32,
    pub music_dominant_freq_before_hz: f32,
    pub music_dominant_freq_after_hz: f32,
    pub sfx_dominant_freq_before_hz: f32,
    pub sfx_dominant_freq_after_hz: f32,
    pub sfx_saved_freq_before_hz: f32,
    pub sfx_saved_freq_after_hz: f32,
    pub music_notes_edited: usize,
    pub music_max_abs_diff_vs_baseline: f32,
    pub music_rms_diff_vs_baseline: f32,
    pub music_correlation_vs_baseline: f32,
    pub music_max_abs_diff_vs_saved: f32,
    pub music_correlation_vs_saved: f32,
    pub sfx_max_abs_diff_vs_baseline: f32,
    pub sfx_rms_diff_vs_baseline: f32,
    pub sfx_correlation_vs_baseline: f32,
    pub sfx_max_abs_diff_vs_saved: f32,
    pub sfx_correlation_vs_saved: f32,
    pub music_peak_baseline: f32,
    pub music_peak_edited: f32,
    pub sfx_peak_baseline: f32,
    pub sfx_peak_edited: f32,
    pub embedded_music_count: usize,
    pub embedded_sfx_count: usize,
    pub game_smoke_stdout: String,
    pub report_path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WavComparison {
    pub compared_samples: usize,
    pub max_abs_diff: f32,
    pub rms_diff: f32,
    pub correlation: f32,
}

pub fn compare_wav_samples(a: &[f32], b: &[f32]) -> WavComparison {
    let n = a.len().min(b.len());
    if n == 0 {
        return WavComparison {
            compared_samples: 0,
            max_abs_diff: if a.is_empty() && b.is_empty() {
                0.0
            } else {
                1.0
            },
            rms_diff: if a.is_empty() && b.is_empty() {
                0.0
            } else {
                1.0
            },
            correlation: 0.0,
        };
    }
    let mut max_abs = 0.0_f32;
    let mut sum_sq = 0.0_f64;
    let mut sum_a = 0.0_f64;
    let mut sum_b = 0.0_f64;
    for i in 0..n {
        let va = f64::from(a[i]);
        let vb = f64::from(b[i]);
        let d = (va - vb).abs();
        if d > f64::from(max_abs) {
            max_abs = d as f32;
        }
        sum_sq += d * d;
        sum_a += va;
        sum_b += vb;
    }
    let nf = n as f64;
    let mean_a = sum_a / nf;
    let mean_b = sum_b / nf;
    let mut cov = 0.0_f64;
    let mut var_a = 0.0_f64;
    let mut var_b = 0.0_f64;
    for i in 0..n {
        let da = f64::from(a[i]) - mean_a;
        let db = f64::from(b[i]) - mean_b;
        cov += da * db;
        var_a += da * da;
        var_b += db * db;
    }
    let correlation = if var_a > 1e-24 && var_b > 1e-24 {
        (cov / (var_a.sqrt() * var_b.sqrt())).clamp(-1.0, 1.0) as f32
    } else if max_abs < 1e-12 {
        1.0
    } else {
        0.0
    };
    WavComparison {
        compared_samples: n,
        max_abs_diff: max_abs,
        rms_diff: (sum_sq / nf).sqrt() as f32,
        correlation,
    }
}

pub fn hash_f32_samples(samples: &[f32]) -> u64 {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_bits().to_le_bytes());
    }
    fnv1a_hash_u64(&bytes)
}

pub fn spectral_centroid_hz(samples: &[f32], sample_rate: u32) -> f32 {
    let fft_size = 4_096_usize;
    if samples.len() < fft_size {
        return 0.0;
    }
    let mut analyzer = SpectrumAnalyzer::new(fft_size, WindowFunction::Hann, sample_rate, -120.0);
    let mut mags = vec![0.0_f32; fft_size / 2];
    let bin_hz = analyzer.bin_hz();
    let windows = 8_usize;
    let mut weighted_sum = 0.0_f64;
    let mut weight_total = 0.0_f64;
    for w in 0..windows {
        let start = (w * (samples.len() - fft_size)) / windows;
        analyzer.magnitudes_into(&samples[start..start + fft_size], &mut mags);
        for (bin, &mag) in mags.iter().enumerate().skip(1) {
            if mag.is_finite() && mag > 0.0 {
                let freq = f64::from(bin as f32 * bin_hz);
                let m = f64::from(mag);
                weighted_sum += freq * m;
                weight_total += m;
            }
        }
    }
    if weight_total > 0.0 {
        (weighted_sum / weight_total) as f32
    } else {
        0.0
    }
}

pub fn package_name_from_manifest(manifest_text: &str) -> Option<String> {
    let mut in_package = false;
    for raw_line in manifest_text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_package = line == "[package]";
            continue;
        }
        if in_package && let Some(rest) = line.strip_prefix("name") {
            let rest = rest.trim_start();
            if let Some(val) = rest.strip_prefix('=') {
                let val = val.trim().trim_matches('"');
                if !val.is_empty() {
                    return Some(val.to_owned());
                }
            }
        }
    }
    None
}

pub fn replace_workspace_members(
    manifest_text: &str,
    members: &[String],
) -> Result<String, String> {
    let members_start = manifest_text
        .find("[workspace]")
        .ok_or_else(|| "manifest has no [workspace] section".to_owned())?;
    let tail = &manifest_text[members_start..];
    let rel_members = tail
        .find("members")
        .ok_or_else(|| "[workspace] section has no members key".to_owned())?;
    let abs_members = members_start + rel_members;
    let eq_offset = manifest_text[abs_members..]
        .find('=')
        .ok_or_else(|| "members key has no '='".to_owned())?;
    let after_eq = abs_members + eq_offset + 1;
    let bracket_open_rel = manifest_text[after_eq..]
        .find('[')
        .ok_or_else(|| "members array has no opening bracket".to_owned())?;
    let bracket_open = after_eq + bracket_open_rel;
    let bracket_close_rel = manifest_text[bracket_open..]
        .find(']')
        .ok_or_else(|| "members array has no closing bracket".to_owned())?;
    let bracket_close = bracket_open + bracket_close_rel + 1;

    let formatted = members
        .iter()
        .map(|m| format!("\"{m}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = String::with_capacity(manifest_text.len() + formatted.len());
    out.push_str(&manifest_text[..bracket_open]);
    out.push('[');
    out.push_str(&formatted);
    out.push(']');
    out.push_str(&manifest_text[bracket_close..]);
    Ok(out)
}

pub fn copy_dir_excluding_target(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.is_dir() {
        return Err(format!("source crate directory missing: {}", src.display()));
    }
    fs::create_dir_all(dst).map_err(|e| format!("cannot create {}: {e}", dst.display()))?;
    let mut count = 0_usize;
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .map_err(|e| format!("cannot read {}: {e}", src.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name == "target" || name == ".git" {
            continue;
        }
        let target_path = dst.join(&name);
        if path.is_dir() {
            count += copy_dir_excluding_target(&path, &target_path)?;
        } else if path.is_file() {
            fs::copy(&path, &target_path).map_err(|e| {
                format!(
                    "cannot copy {} -> {}: {e}",
                    path.display(),
                    target_path.display()
                )
            })?;
            count += 1;
        }
    }
    Ok(count)
}

pub fn render_direct_sfx(
    resource: &SfxResource,
    catalog: &[PatchResource],
) -> Result<Vec<f32>, String> {
    let patch = resource
        .effective_patch(catalog)
        .map_err(|errors| format_resource_errors(&errors))?;
    let sr = E2E_SAMPLE_RATE;
    let tick_hz = resource.tick_rate_hz.clamp(1, 1_000);
    let interval = (sr / tick_hz).max(1) as usize;
    let gate_frames = (resource.duration_ticks.max(1) as usize) * interval;
    let total_frames = gate_frames + interval * 2 + (sr / 2) as usize;
    let mut synth = Box::new(FmSynth::new(4, sr));
    let id = synth.note_on_role(patch, resource.frequency, resource.velocity, VoiceKind::Sfx);
    let mut samples = vec![0.0_f32; total_frames];
    synth.render(&mut samples[..gate_frames]);
    synth.note_off(id);
    synth.render(&mut samples[gate_frames..]);
    Ok(samples)
}

fn format_resource_errors(errors: &[syringa_p::audio::resources::ResourceError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

fn quantize_pcm16_mono(samples: &[f32]) -> Result<Vec<f32>, String> {
    let bytes =
        RecordedAudio::new(E2E_SAMPLE_RATE, 1, samples.to_vec()).to_wav_bytes(WavFormat::Pcm16);
    let decoded = RecordedAudio::from_wav_bytes(&bytes).map_err(|e| e.to_string())?;
    Ok(decoded.samples)
}

fn render_music_from_resource(
    resource: &MusicResource,
    catalog: &[PatchResource],
    frames: usize,
) -> Result<Vec<f32>, String> {
    let form = resource
        .to_song_form(catalog)
        .map_err(|errors| format_resource_errors(&errors))?;
    let mut sequencer = Sequencer::from_form(form, 8, E2E_SAMPLE_RATE)
        .map_err(|error| format!("Sequencer::from_form failed: {error}"))?;
    let mut mono = vec![0.0_f32; frames];
    sequencer.render(&mut mono);
    Ok(mono)
}

fn read_wav_mono(path: &Path) -> Result<RecordedAudio, String> {
    let audio = RecordedAudio::read_wav(path)
        .map_err(|e| format!("cannot read WAV {}: {e}", path.display()))?
        .map_err(|e| format!("cannot parse WAV {}: {e}", path.display()))?;
    if audio.is_silent() {
        return Err(format!("WAV {} is silent", path.display()));
    }
    Ok(audio)
}

fn ensure_clean_subdir(parent: &Path, child: &Path) -> Result<(), String> {
    let rel = child.strip_prefix(parent).map_err(|_| {
        format!(
            "refusing to remove path outside {}: {}",
            parent.display(),
            child.display()
        )
    })?;
    if rel.components().count() != 1 || parent.as_os_str().is_empty() || parent.parent().is_none() {
        return Err(format!("refusing unsafe cleanup of {}", child.display()));
    }
    if child.exists() {
        fs::remove_dir_all(child).map_err(|e| format!("cannot remove {}: {e}", child.display()))?;
    }
    Ok(())
}

fn probe_cargo_toml(package_name: &str, game_dir_name: &str) -> String {
    let dep_line = format!("{package_name} = {{ path = \"../{game_dir_name}\" }}");
    format!(
        "[package]\nname = \"embed_probe\"\nversion.workspace = true\nedition.workspace = true\nrust-version.workspace = true\nlicense.workspace = true\n\n[dependencies]\nserde_json.workspace = true\nsyringa-p.workspace = true\n{dep_line}\n"
    )
}

const PROBE_BUILD_RS: &str = r#"fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
}
"#;

const PROBE_MAIN_RS: &str = r##"use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::json;
use syringa_p::audio::analysis::{SpectrumAnalyzer, WindowFunction};
use syringa_p::audio::recording::{RecordedAudio, WavFormat};
use syringa_p::audio::resources::{PatchResource, SfxResource};
use syringa_p::audio::spectrogram::{
    Spectrogram, SpectrogramAnalyzer, SpectrogramConfig, SpectrogramSceneOptions,
};
use syringa_p::audio::{FmSynth, VoiceKind};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;

use __GAME_PKG__::audio_sfx::{GameSound, SfxDirector};
use __GAME_PKG__::campaign_music::{cue_resource_id, music_resource, MusicCue};
use __GAME_PKG__::content::audio_resources::{
    embedded_music_resources, embedded_patch_catalog, embedded_sfx_resources,
    validate_embedded_audio_resources,
};
use __GAME_PKG__::music_director::MusicDirector;

const SAMPLE_RATE: u32 = 48_000;

fn fnv1a(data: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn hash_samples(samples: &[f32]) -> u64 {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_bits().to_le_bytes());
    }
    fnv1a(&bytes)
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |p, s| p.max(s.abs()))
}

fn rms_of(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

fn dominant_freq_hz(samples: &[f32]) -> f32 {
    let start = samples.len() / 4;
    let end = (start + 8_192).min(samples.len());
    if end <= start {
        return 0.0;
    }
    let mut analyzer = SpectrumAnalyzer::new(8_192, WindowFunction::Hann, SAMPLE_RATE, -120.0);
    analyzer.spectrum_db(&samples[start..end]).peak_frequency_hz
}

fn spectrogram_config() -> SpectrogramConfig {
    SpectrogramConfig {
        sample_rate: SAMPLE_RATE,
        fft_size: 1_024,
        hop_size: 256,
        ..Default::default()
    }
}

fn spectrogram_options() -> SpectrogramSceneOptions {
    SpectrogramSceneOptions {
        width: 1_280.0,
        height: 720.0,
        max_columns: 128,
        max_rows: 48,
        ..Default::default()
    }
}

fn render_direct_sfx(resource: &SfxResource, catalog: &[PatchResource]) -> Result<Vec<f32>, String> {
    let patch = resource
        .effective_patch(catalog)
        .map_err(|errors| errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; "))?;
    let sr = SAMPLE_RATE;
    let tick_hz = resource.tick_rate_hz.clamp(1, 1_000);
    let interval = (sr / tick_hz).max(1) as usize;
    let gate_frames = (resource.duration_ticks.max(1) as usize) * interval;
    let total_frames = gate_frames + interval * 2 + (sr / 2) as usize;
    let mut synth = Box::new(FmSynth::new(4, sr));
    let id = synth.note_on_role(patch, resource.frequency, resource.velocity, VoiceKind::Sfx);
    let mut samples = vec![0.0_f32; total_frames];
    synth.render(&mut samples[..gate_frames]);
    synth.note_off(id);
    synth.render(&mut samples[gate_frames..]);
    Ok(samples)
}

fn render_game_director_sfx(sound: GameSound) -> Result<Vec<f32>, String> {
    let resource = sound.resource();
    let sr = SAMPLE_RATE;
    let tick_hz = resource.tick_rate_hz.clamp(1, 1_000);
    let interval = (sr / tick_hz).max(1) as usize;
    let mut synth = Box::new(FmSynth::new(4, sr));
    let mut director = SfxDirector::new(4, 42);
    director
        .trigger_with_synth(sound, &mut synth)
        .ok_or_else(|| format!("SfxDirector did not trigger {sound:?}"))?;
    let mut samples = Vec::new();
    let mut block = vec![0.0_f32; interval];
    for _ in 0..(resource.duration_ticks + 2) {
        synth.render(&mut block);
        samples.extend_from_slice(&block);
        director.tick_with_synth(&mut synth);
    }
    let mut tail = vec![0.0_f32; (sr / 2) as usize];
    synth.render(&mut tail);
    samples.extend_from_slice(&tail);
    Ok(samples)
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    RecordedAudio::new(SAMPLE_RATE, 1, samples.to_vec())
        .write_wav(path, WavFormat::Pcm16)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn parse_args() -> Result<(PathBuf, String, String), String> {
    let mut args = std::env::args().skip(1);
    let mut out = None;
    let mut music_id = None;
    let mut sfx_id = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("missing value for {flag}"))?;
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value)),
            "--music-id" => music_id = Some(value),
            "--sfx-id" => sfx_id = Some(value),
            other => return Err(format!("unknown probe flag {other}")),
        }
    }
    Ok((
        out.ok_or_else(|| "--out is required".to_owned())?,
        music_id.ok_or_else(|| "--music-id is required".to_owned())?,
        sfx_id.ok_or_else(|| "--sfx-id is required".to_owned())?,
    ))
}

fn run() -> Result<(), String> {
    let (out, music_id, sfx_id) = parse_args()?;
    fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;

    validate_embedded_audio_resources().map_err(|errors| errors.join("; "))?;
    let catalog = embedded_patch_catalog();

    let embedded_music = embedded_music_resources()
        .iter()
        .find(|m| m.id == music_id)
        .ok_or_else(|| format!("embedded music {music_id} not found"))?;
    let cues = [
        MusicCue::Menu,
        MusicCue::Level(1),
        MusicCue::Level(2),
        MusicCue::Level(3),
        MusicCue::Level(4),
        MusicCue::Level(5),
        MusicCue::Boss,
        MusicCue::Evacuation,
    ];
    let cue = cues
        .into_iter()
        .find(|c| cue_resource_id(*c) == music_id)
        .ok_or_else(|| format!("no MusicCue maps to {music_id}"))?;
    let mut director = MusicDirector::new(cue, SAMPLE_RATE).map_err(|e| e.to_string())?;
    let loop_samples = director.current_loop_samples() as usize;
    let music_frames = (loop_samples + 512).clamp(48_000, 480_000);
    let mut music_samples = vec![0.0_f32; music_frames];
    director.render(&mut music_samples);
    write_wav(&out.join("embedded_music.wav"), &music_samples)?;

    let sound = GameSound::ALL
        .into_iter()
        .find(|s| s.resource_id() == sfx_id)
        .ok_or_else(|| format!("no GameSound maps to {sfx_id}"))?;
    let game_sfx_samples = render_game_director_sfx(sound)?;
    write_wav(&out.join("embedded_sfx.wav"), &game_sfx_samples)?;

    let embedded_sfx = sound.resource();
    let direct_sfx_samples = render_direct_sfx(embedded_sfx, catalog)?;
    write_wav(&out.join("direct_sfx.wav"), &direct_sfx_samples)?;

    let mut analyzer = SpectrogramAnalyzer::new();
    let config = spectrogram_config();
    let scene_opts = spectrogram_options();
    let music_spec: Spectrogram = analyzer.from_samples(&music_samples, &config);
    let sfx_spec: Spectrogram = analyzer.from_samples(&game_sfx_samples, &config);
    music_spec
        .save_svg(out.join("embedded_music_spectrogram.svg"), &scene_opts)
        .map_err(|e| e.to_string())?;
    sfx_spec
        .save_svg(out.join("embedded_sfx_spectrogram.svg"), &scene_opts)
        .map_err(|e| e.to_string())?;

    let mut png_exported = false;
    if let (Ok(font), Ok(mut renderer)) =
        (VectorFont::neurocast(), OffscreenSceneRenderer::new(1_280, 720))
    {
        let music_scene = music_spec.to_scene(&font, &scene_opts);
        let sfx_scene = sfx_spec.to_scene(&font, &scene_opts);
        let ok1 = renderer
            .save_scene_png(&music_scene, out.join("embedded_music_spectrogram.png"))
            .is_ok();
        let ok2 = renderer
            .save_scene_png(&sfx_scene, out.join("embedded_sfx_spectrogram.png"))
            .is_ok();
        drop(renderer);
        png_exported = ok1 && ok2;
    }

    let report = json!({
        "music_id": embedded_music.id,
        "music_file_id_in_form": music_resource(cue).id,
        "sfx_resource_id": embedded_sfx.id,
        "music_peak": peak_of(&music_samples),
        "music_rms": rms_of(&music_samples),
        "music_samples_hash": hash_samples(&music_samples),
        "sfx_peak": peak_of(&game_sfx_samples),
        "sfx_rms": rms_of(&game_sfx_samples),
        "sfx_samples_hash": hash_samples(&game_sfx_samples),
        "sfx_dominant_freq_hz": dominant_freq_hz(&game_sfx_samples),
        "music_dominant_freq_hz": dominant_freq_hz(&music_samples),
        "direct_sfx_dominant_freq_hz": dominant_freq_hz(&direct_sfx_samples),
        "direct_sfx_peak": peak_of(&direct_sfx_samples),
        "direct_sfx_samples_hash": hash_samples(&direct_sfx_samples),
        "music_samples_rendered": music_samples.len(),
        "sfx_samples_rendered": game_sfx_samples.len(),
        "direct_sfx_samples": direct_sfx_samples.len(),
        "embedded_music_count": embedded_music_resources().len(),
        "embedded_sfx_count": embedded_sfx_resources().len(),
        "png_exported": png_exported,
        "frame_rate_hz": embedded_sfx.tick_rate_hz,
    });
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n";
    fs::write(out.join("probe_report.json"), text).map_err(|e| e.to_string())?;
    println!(
        "embed_probe OK: music={} sfx={} png_exported={png_exported}",
        embedded_music.id, embedded_sfx.id
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("embed_probe failed: {error}");
            ExitCode::FAILURE
        }
    }
}
"##;

#[derive(Debug, Clone, Deserialize)]
struct ProbeReport {
    music_id: String,
    music_file_id_in_form: String,
    sfx_resource_id: String,
    music_samples_rendered: usize,
    sfx_dominant_freq_hz: f32,
    music_dominant_freq_hz: f32,
    embedded_music_count: usize,
    embedded_sfx_count: usize,
    png_exported: bool,
    frame_rate_hz: u32,
}

fn read_probe_report(dir: &Path) -> Result<ProbeReport, String> {
    let path = dir.join("probe_report.json");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("probe report schema error in {}: {e}", path.display()))
}

fn tail_text(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

fn offline_unavailable(output_text_lower: &str) -> bool {
    output_text_lower.contains("--offline")
        || output_text_lower.contains("failed to fetch")
        || output_text_lower.contains("http request")
        || output_text_lower.contains("failed to download")
}

fn run_cargo_build(
    cargo_bin: &std::ffi::OsStr,
    ws_dir: &Path,
    cache_target: &Path,
    package: &str,
    log_dir: &Path,
    label: &str,
) -> Result<bool, String> {
    fs::create_dir_all(log_dir).map_err(|e| e.to_string())?;
    for use_offline in [true, false] {
        let mut cmd = Command::new(cargo_bin);
        cmd.arg("build");
        if use_offline {
            cmd.arg("--offline");
        }
        cmd.arg("--manifest-path")
            .arg(ws_dir.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(cache_target)
            .arg("-p")
            .arg(package)
            .current_dir(ws_dir)
            .env("CARGO_TERM_COLOR", "never")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let out = cmd
            .output()
            .map_err(|e| format!("failed to spawn cargo build for {package}: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let mode_name = if use_offline { "offline" } else { "online" };
        let log_path = log_dir.join(format!("{label}_{package}_{mode_name}.log"));
        fs::write(
            &log_path,
            format!("--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}\n"),
        )
        .map_err(|e| format!("cannot write build log {}: {e}", log_path.display()))?;
        if out.status.success() {
            return Ok(use_offline);
        }
        let combined_lower = format!("{stderr}\n{stdout}").to_lowercase();
        if use_offline && offline_unavailable(&combined_lower) {
            continue;
        }
        return Err(format!(
            "cargo build ({label}) for package '{package}' failed ({status}):\n--- stderr tail ---\n{}\n--- stdout tail ---\n{}\nfull log: {}",
            tail_text(&stderr, 40),
            tail_text(&stdout, 15),
            log_path.display(),
            status = out.status
        ));
    }
    Err(format!("cargo build for '{package}' did not run"))
}

fn run_process_logged(
    exe: &Path,
    args: &[String],
    cwd: &Path,
    log_path: &Path,
) -> Result<(bool, String, String), String> {
    let output = Command::new(exe)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to spawn {}: {e}", exe.display()))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        log_path,
        format!(
            "$ {}\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}\n",
            exe.display()
        ),
    )
    .map_err(|e| format!("cannot write log {}: {e}", log_path.display()))?;
    Ok((output.status.success(), stdout, stderr))
}

fn find_built_binary(target_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let debug_dir = target_dir.join("debug");
    let candidate = debug_dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if candidate.is_file() {
        return Ok(candidate);
    }
    if let Ok(entries) = fs::read_dir(&debug_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.file_stem().is_some_and(|s| s == name)
                && p.extension().is_none_or(|ext| ext == "exe")
            {
                return Ok(p);
            }
        }
    }
    Err(format!(
        "built binary '{name}' not found in {}",
        debug_dir.display()
    ))
}

fn snapshot_files_bytes(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            out.push((
                name,
                fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?,
            ));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn dir_is_empty(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(false)
}

fn find_game_crate(workspace_root: &Path) -> Result<(String, String), String> {
    let crates_dir = workspace_root.join("crates");
    let mut matches = Vec::new();
    for entry in fs::read_dir(&crates_dir)
        .map_err(|e| format!("cannot read {}: {e}", crates_dir.display()))?
    {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.is_dir()
            && path.join("content/music").is_dir()
            && path.join("content/sfx").is_dir()
            && path.join("Cargo.toml").is_file()
        {
            let dir_name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or_else(|| "game crate dir has no name".to_owned())?;
            let manifest = fs::read_to_string(path.join("Cargo.toml"))
                .map_err(|e| format!("cannot read game Cargo.toml: {e}"))?;
            let package_name = package_name_from_manifest(&manifest)
                .ok_or_else(|| "game Cargo.toml has no package.name".to_owned())?;
            if !path.join("src/main.rs").is_file() {
                return Err(format!("game crate {} has no src/main.rs", path.display()));
            }
            matches.push((dir_name, package_name));
        }
    }
    if matches.len() != 1 {
        return Err(format!(
            "expected exactly 1 game crate with content/music and content/sfx, found {}",
            matches.len()
        ));
    }
    Ok(matches.remove(0))
}

fn build_game_and_probe(
    cargo_bin: &std::ffi::OsStr,
    ws_dir: &Path,
    cache_target: &Path,
    package_name: &str,
    log_dir: &Path,
    phase: &str,
) -> Result<bool, String> {
    let offline_a = run_cargo_build(
        cargo_bin,
        ws_dir,
        cache_target,
        package_name,
        log_dir,
        &format!("{phase}_game"),
    )?;
    let offline_b = run_cargo_build(
        cargo_bin,
        ws_dir,
        cache_target,
        "embed_probe",
        log_dir,
        &format!("{phase}_probe"),
    )?;
    Ok(offline_a && offline_b)
}

fn is_png_valid(path: &Path) -> bool {
    fs::read(path)
        .map(|bytes| {
            bytes.len() > 1_000
                && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        })
        .unwrap_or(false)
}

fn png_bytes_hash(path: &Path) -> u64 {
    fs::read(path).map(|b| fnv1a_hash_u64(&b)).unwrap_or(0)
}

pub fn run_resource_e2e_verification(
    options: &ResourceE2eOptions,
) -> Result<ResourceE2eReport, String> {
    if options.out_dir.as_os_str().is_empty()
        || options.out_dir == options.workspace_root
        || options.out_dir.parent().is_none()
    {
        return Err(format!(
            "unsafe out_dir for resource E2E: {}",
            options.out_dir.display()
        ));
    }
    if options.cache_target_dir == options.workspace_root.join("target") {
        return Err(
            "cache_target_dir must be a dedicated subdir, not the shared target/ root".to_owned(),
        );
    }
    let root_cargo_path = options.workspace_root.join("Cargo.toml");
    if !root_cargo_path.is_file() {
        return Err(format!(
            "workspace_root has no Cargo.toml: {}",
            options.workspace_root.display()
        ));
    }
    let (game_dir_name, package_name) = find_game_crate(&options.workspace_root)?;
    let real_content_dir = options
        .workspace_root
        .join("crates")
        .join(&game_dir_name)
        .join("content");
    let real_music_before = snapshot_files_bytes(&real_content_dir.join("music"))?;
    let real_sfx_before = snapshot_files_bytes(&real_content_dir.join("sfx"))?;

    let real_ws = ResourceWorkspace::open(&real_content_dir)
        .map_err(|e| format!("cannot open real game content workspace: {e}"))?;
    let music_file_name = match &options.music_id {
        Some(wanted) => real_ws
            .documents
            .iter()
            .find(|d| d.kind == ResourceKind::Music && d.id() == wanted)
            .map(|d| d.file_name.clone())
            .ok_or_else(|| format!("music_id '{wanted}' not found in game content"))?,
        None => real_ws
            .documents
            .iter()
            .find(|d| d.kind == ResourceKind::Music && d.id() == "music.biome1")
            .or_else(|| {
                real_ws
                    .documents
                    .iter()
                    .find(|d| d.kind == ResourceKind::Music)
            })
            .map(|d| d.file_name.clone())
            .ok_or_else(|| "no music documents in game content".to_owned())?,
    };
    let sfx_file_name = match &options.sfx_id {
        Some(wanted) => real_ws
            .documents
            .iter()
            .find(|d| d.kind == ResourceKind::Sfx && d.id() == wanted)
            .map(|d| d.file_name.clone())
            .ok_or_else(|| format!("sfx_id '{wanted}' not found in game content"))?,
        None => real_ws
            .documents
            .iter()
            .find(|d| d.kind == ResourceKind::Sfx && d.id() == "sfx.pickup")
            .or_else(|| {
                real_ws
                    .documents
                    .iter()
                    .find(|d| d.kind == ResourceKind::Sfx)
            })
            .map(|d| d.file_name.clone())
            .ok_or_else(|| "no SFX documents in game content".to_owned())?,
    };
    let real_music_target_path = real_content_dir.join("music").join(&music_file_name);
    let real_sfx_target_path = real_content_dir.join("sfx").join(&sfx_file_name);
    drop(real_ws);

    fs::create_dir_all(&options.out_dir)
        .map_err(|e| format!("cannot create out_dir {}: {e}", options.out_dir.display()))?;
    let ws_dir = options.out_dir.join("ws");
    ensure_clean_subdir(&options.out_dir, &ws_dir)?;
    fs::create_dir_all(ws_dir.join("crates")).map_err(|e| e.to_string())?;

    let root_cargo_text = fs::read_to_string(&root_cargo_path).map_err(|e| e.to_string())?;
    let members = vec![
        "crates/syringa-p".to_owned(),
        format!("crates/{game_dir_name}"),
        "crates/embed_probe".to_owned(),
    ];
    let copied_manifest = replace_workspace_members(&root_cargo_text, &members)?;
    fs::write(ws_dir.join("Cargo.toml"), copied_manifest).map_err(|e| e.to_string())?;
    if options.workspace_root.join("Cargo.lock").is_file() {
        fs::copy(
            options.workspace_root.join("Cargo.lock"),
            ws_dir.join("Cargo.lock"),
        )
        .map_err(|e| e.to_string())?;
    }

    copy_dir_excluding_target(
        &options.workspace_root.join("crates/syringa-p"),
        &ws_dir.join("crates/syringa-p"),
    )?;
    copy_dir_excluding_target(
        &options.workspace_root.join("crates").join(&game_dir_name),
        &ws_dir.join("crates").join(&game_dir_name),
    )?;

    let probe_dir = ws_dir.join("crates/embed_probe");
    fs::create_dir_all(probe_dir.join("src")).map_err(|e| e.to_string())?;
    fs::write(
        probe_dir.join("Cargo.toml"),
        probe_cargo_toml(&package_name, &game_dir_name),
    )
    .map_err(|e| e.to_string())?;
    fs::write(probe_dir.join("build.rs"), PROBE_BUILD_RS).map_err(|e| e.to_string())?;
    fs::write(
        probe_dir.join("src/main.rs"),
        PROBE_MAIN_RS.replace("__GAME_PKG__", &package_name),
    )
    .map_err(|e| e.to_string())?;

    let staged_content = ws_dir.join("crates").join(&game_dir_name).join("content");
    let staged_music_path = staged_content.join("music").join(&music_file_name);
    let staged_sfx_path = staged_content.join("sfx").join(&sfx_file_name);

    let staged_ws = ResourceWorkspace::open(&staged_content)
        .map_err(|e| format!("cannot open staged workspace: {e}"))?;
    let music_doc_idx = staged_ws
        .documents
        .iter()
        .position(|d| d.kind == ResourceKind::Music && d.file_name == music_file_name)
        .ok_or_else(|| "staged music document missing".to_owned())?;
    let sfx_doc_idx = staged_ws
        .documents
        .iter()
        .position(|d| d.kind == ResourceKind::Sfx && d.file_name == sfx_file_name)
        .ok_or_else(|| "staged SFX document missing".to_owned())?;
    let staged_catalog = staged_ws.patch_catalog.clone();
    let original_music_model = staged_ws.documents[music_doc_idx]
        .saved
        .as_music()
        .cloned()
        .ok_or_else(|| "staged music value type mismatch".to_owned())?;
    let orig_sfx_saved = staged_ws.documents[sfx_doc_idx]
        .saved
        .as_sfx()
        .cloned()
        .ok_or_else(|| "staged SFX value type mismatch".to_owned())?;
    let music_id = original_music_model.id.clone();
    let sfx_id = orig_sfx_saved.id.clone();
    drop(staged_ws);

    let cargo_bin = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let log_dir = options.out_dir.join("build_logs");
    let empty_cwd = options.out_dir.join("empty_cwd");
    ensure_clean_subdir(&options.out_dir, &empty_cwd)?;
    fs::create_dir_all(&empty_cwd).map_err(|e| e.to_string())?;

    let baseline_dir = options.out_dir.join("baseline");
    let baseline_music_wav = baseline_dir.join("embedded_music.wav");
    let baseline_sfx_wav = baseline_dir.join("embedded_sfx.wav");
    let baseline_direct_sfx_wav = baseline_dir.join("direct_sfx.wav");
    let baseline_music_svg = baseline_dir.join("embedded_music_spectrogram.svg");
    let baseline_sfx_svg = baseline_dir.join("embedded_sfx_spectrogram.svg");
    let baseline_music_png = baseline_dir.join("embedded_music_spectrogram.png");
    let baseline_sfx_png = baseline_dir.join("embedded_sfx_spectrogram.png");

    let mut offline_all = true;
    let baseline_probe: ProbeReport = if options.skip_baseline_build
        && baseline_dir.join("probe_report.json").is_file()
        && baseline_music_wav.is_file()
        && baseline_sfx_wav.is_file()
    {
        eprintln!("[resource-e2e] skipping baseline build (reusing baseline outputs)");
        read_probe_report(&baseline_dir)?
    } else {
        ensure_clean_subdir(&options.out_dir, &baseline_dir)?;
        let started = Instant::now();
        eprintln!("[resource-e2e] baseline cargo build started");
        offline_all &= build_game_and_probe(
            &cargo_bin,
            &ws_dir,
            &options.cache_target_dir,
            &package_name,
            &log_dir,
            "baseline",
        )?;
        eprintln!(
            "[resource-e2e] baseline cargo build finished in {:.1}s",
            started.elapsed().as_secs_f64()
        );
        let probe_exe = find_built_binary(&options.cache_target_dir, "embed_probe")?;
        let args = vec![
            "--out".to_owned(),
            baseline_dir.to_string_lossy().into_owned(),
            "--music-id".to_owned(),
            music_id.clone(),
            "--sfx-id".to_owned(),
            sfx_id.clone(),
        ];
        let (ok, _stdout, stderr) = run_process_logged(
            &probe_exe,
            &args,
            &empty_cwd,
            &log_dir.join("baseline_probe_run.log"),
        )?;
        if !ok {
            return Err(format!(
                "baseline probe failed:\n{}",
                tail_text(&stderr, 40)
            ));
        }
        read_probe_report(&baseline_dir)?
    };

    let probe_exe = find_built_binary(&options.cache_target_dir, "embed_probe")?;
    let game_exe = find_built_binary(&options.cache_target_dir, &package_name)?;

    let orig_music_bytes_staged = fs::read(&staged_music_path).map_err(|e| e.to_string())?;
    let orig_sfx_bytes_staged = fs::read(&staged_sfx_path).map_err(|e| e.to_string())?;
    let orig_sfx_freq = orig_sfx_saved.frequency;

    let mut app = EditorApp::new(false).map_err(|e| format!("EditorApp::new failed: {e}"))?;
    let ws_for_app = ResourceWorkspace::open(&staged_content)
        .map_err(|e| format!("cannot reopen staged workspace: {e}"))?;
    app.set_resource_workspace(ws_for_app);
    app.open_resource_document(music_doc_idx)
        .map_err(|errors| format!("open music doc failed: {}", errors.join("; ")))?;

    let first_section_pattern_id = original_music_model
        .sections
        .first()
        .map(|s| s.pattern_id.clone())
        .ok_or_else(|| "original music has no sections".to_owned())?;
    let edit_pattern_idx = app
        .state
        .project
        .patterns
        .iter()
        .position(|p| p.id == first_section_pattern_id)
        .unwrap_or(0);
    app.state.project.current_pattern = edit_pattern_idx;
    let edit_slot = (0..app.state.project.tracks.len())
        .find(|&i| {
            app.state.project.patterns[edit_pattern_idx]
                .notes_by_track
                .get(i)
                .is_some_and(|notes| !notes.is_empty())
        })
        .ok_or_else(|| "first section pattern has no notes on any track".to_owned())?;
    let notes_snapshot =
        app.state.project.patterns[edit_pattern_idx].notes_by_track[edit_slot].clone();
    let mut music_notes_edited = 0_usize;
    for (n_idx, note) in notes_snapshot.iter().enumerate() {
        let candidate = if note.frequency * 1.25 <= 7_800.0 {
            note.frequency * 1.25
        } else {
            (note.frequency * 0.75).max(25.0)
        };
        if app
            .state
            .project
            .move_note(edit_slot, n_idx, note.start_tick, candidate)
        {
            music_notes_edited += 1;
        }
    }
    if music_notes_edited == 0 {
        return Err("music note edit via move_note changed no notes".to_owned());
    }
    let saved_music_path = app
        .save_active_resource()
        .map_err(|errors| format!("save edited music failed: {}", errors.join("; ")))?;
    if saved_music_path != staged_music_path {
        return Err(format!(
            "saved music path mismatch: {} vs {}",
            saved_music_path.display(),
            staged_music_path.display()
        ));
    }

    app.open_resource_document(sfx_doc_idx)
        .map_err(|errors| format!("open SFX doc failed: {}", errors.join("; ")))?;
    let target_up = (orig_sfx_freq * 1.5).min(20_000.0);
    if target_up > orig_sfx_freq + 1.0 {
        for _ in 0..200 {
            if app.state.sfx.resource.frequency >= orig_sfx_freq * 1.45 {
                break;
            }
            app.state.apply_sfx_param(SfxParam::Frequency, 1.0);
        }
    } else {
        for _ in 0..200 {
            if app.state.sfx.resource.frequency <= orig_sfx_freq * 0.75 {
                break;
            }
            app.state.apply_sfx_param(SfxParam::Frequency, -1.0);
        }
    }
    if app.state.sfx.resource.volume > 0.12 {
        app.state.apply_sfx_param(SfxParam::Volume, -1.0);
    }
    let sfx_freq_after = app.state.sfx.resource.frequency;
    if (sfx_freq_after - orig_sfx_freq).abs() < 1.0 {
        return Err("SFX frequency did not change after apply_sfx_param loop".to_owned());
    }
    let saved_sfx_path = app
        .save_active_resource()
        .map_err(|errors| format!("save edited SFX failed: {}", errors.join("; ")))?;
    if saved_sfx_path != staged_sfx_path {
        return Err(format!(
            "saved SFX path mismatch: {} vs {}",
            saved_sfx_path.display(),
            staged_sfx_path.display()
        ));
    }
    drop(app);

    let new_music_bytes_staged = fs::read(&staged_music_path).map_err(|e| e.to_string())?;
    let new_sfx_bytes_staged = fs::read(&staged_sfx_path).map_err(|e| e.to_string())?;
    let staged_files_changed = new_music_bytes_staged != orig_music_bytes_staged
        && new_sfx_bytes_staged != orig_sfx_bytes_staged;

    let no_tmp_music = snapshot_files_bytes(&staged_content.join("music"))?
        .iter()
        .all(|(name, _)| !name.contains(".tmp-"));
    let no_tmp_sfx = snapshot_files_bytes(&staged_content.join("sfx"))?
        .iter()
        .all(|(name, _)| !name.contains(".tmp-"));

    let saved_music_text = String::from_utf8(new_music_bytes_staged).map_err(|e| e.to_string())?;
    let saved_music =
        MusicResource::from_json(&saved_music_text, &staged_catalog).map_err(|errors| {
            format!(
                "saved music failed engine validation: {}",
                format_resource_errors(&errors)
            )
        })?;
    let saved_sfx_text = String::from_utf8(new_sfx_bytes_staged).map_err(|e| e.to_string())?;
    let saved_sfx = SfxResource::from_json(&saved_sfx_text, &staged_catalog).map_err(|errors| {
        format!(
            "saved SFX failed engine validation: {}",
            format_resource_errors(&errors)
        )
    })?;

    let stable_ids_preserved = saved_music.id == music_id
        && saved_sfx.id == sfx_id
        && saved_music_file_name_matches(&staged_music_path, &music_file_name)
        && saved_music_file_name_matches(&staged_sfx_path, &sfx_file_name);

    eprintln!("[resource-e2e] incremental cargo build after edit started");
    let rebuild_started = Instant::now();
    offline_all &= build_game_and_probe(
        &cargo_bin,
        &ws_dir,
        &options.cache_target_dir,
        &package_name,
        &log_dir,
        "edited",
    )?;
    eprintln!(
        "[resource-e2e] incremental cargo build finished in {:.1}s",
        rebuild_started.elapsed().as_secs_f64()
    );

    let moved_content = options.out_dir.join("moved_away_content");
    ensure_clean_subdir(&options.out_dir, &moved_content)?;
    fs::rename(&staged_content, &moved_content)
        .map_err(|e| format!("cannot move staged content aside: {e}"))?;
    ensure_clean_subdir(&options.out_dir, &empty_cwd)?;
    fs::create_dir_all(&empty_cwd).map_err(|e| e.to_string())?;

    let content_missing_before_runs = !staged_content.exists() && dir_is_empty(&empty_cwd);
    let (game_ok, game_stdout, game_stderr) = run_process_logged(
        &game_exe,
        &["--embedded-audio-smoke".to_owned()],
        &empty_cwd,
        &log_dir.join("game_embedded_audio_smoke.log"),
    )?;
    let game_binary_embedded_smoke_passed =
        game_ok && game_stdout.contains("Embedded audio smoke passed");

    let edited_dir = options.out_dir.join("edited");
    ensure_clean_subdir(&options.out_dir, &edited_dir)?;
    let edited_probe_args = vec![
        "--out".to_owned(),
        edited_dir.to_string_lossy().into_owned(),
        "--music-id".to_owned(),
        music_id.clone(),
        "--sfx-id".to_owned(),
        sfx_id.clone(),
    ];
    let probe_after_result = run_process_logged(
        &probe_exe,
        &edited_probe_args,
        &empty_cwd,
        &log_dir.join("edited_probe_run.log"),
    );

    let content_missing_after_runs = !staged_content.exists() && dir_is_empty(&empty_cwd);
    let restore_result = fs::rename(&moved_content, &staged_content);
    restore_result.map_err(|e| format!("failed to restore staged content back: {e}"))?;

    let (probe_after_ok, _probe_after_stdout, probe_after_stderr) =
        probe_after_result.map_err(|e| format!("after probe run error: {e}"))?;
    if !probe_after_ok {
        return Err(format!(
            "after-edit probe failed (game smoke ok={game_binary_embedded_smoke_passed}):\n{}\ngame stderr tail:\n{}",
            tail_text(&probe_after_stderr, 40),
            tail_text(&game_stderr, 20)
        ));
    }
    let edited_probe = read_probe_report(&edited_dir)?;
    let ran_with_content_dir_removed_and_empty_cwd = content_missing_before_runs
        && content_missing_after_runs
        && game_binary_embedded_smoke_passed
        && probe_after_ok
        && edited_probe.music_id == music_id
        && edited_probe.sfx_resource_id == sfx_id;

    let b_music_audio = read_wav_mono(&baseline_music_wav)?;
    let e_music_audio = read_wav_mono(&edited_dir.join("embedded_music.wav"))?;
    let b_sfx_audio = read_wav_mono(&baseline_sfx_wav)?;
    let e_sfx_audio = read_wav_mono(&edited_dir.join("embedded_sfx.wav"))?;
    let b_direct_audio = read_wav_mono(&baseline_direct_sfx_wav)?;
    let e_direct_audio = read_wav_mono(&edited_dir.join("direct_sfx.wav"))?;

    let edited_music_wav = edited_dir.join("embedded_music.wav");
    let edited_sfx_wav = edited_dir.join("embedded_sfx.wav");
    let edited_direct_sfx_wav = edited_dir.join("direct_sfx.wav");
    let edited_music_svg = edited_dir.join("embedded_music_spectrogram.svg");
    let edited_sfx_svg = edited_dir.join("embedded_sfx_spectrogram.svg");
    let edited_music_png = edited_dir.join("embedded_music_spectrogram.png");
    let edited_sfx_png = edited_dir.join("embedded_sfx_spectrogram.png");

    let baseline_music_hash = hash_f32_samples(&b_music_audio.samples);
    let edited_music_hash = hash_f32_samples(&e_music_audio.samples);
    let baseline_sfx_hash = hash_f32_samples(&b_sfx_audio.samples);
    let edited_sfx_hash = hash_f32_samples(&e_sfx_audio.samples);
    let baseline_direct_sfx_hash = hash_f32_samples(&b_direct_audio.samples);
    let edited_direct_sfx_hash = hash_f32_samples(&e_direct_audio.samples);

    let music_base_cmp = compare_wav_samples(&b_music_audio.samples, &e_music_audio.samples);
    let music_differs_from_baseline = music_base_cmp.max_abs_diff > 0.01
        && music_base_cmp.rms_diff > 0.005
        && baseline_music_hash != edited_music_hash;

    let expected_music_raw = render_music_from_resource(
        &saved_music,
        &staged_catalog,
        edited_probe.music_samples_rendered,
    )?;
    let expected_music_quant = quantize_pcm16_mono(&expected_music_raw)?;
    let music_saved_cmp = compare_wav_samples(&e_music_audio.samples, &expected_music_quant);
    let music_matches_saved_resource = music_saved_cmp.max_abs_diff < 1e-3
        && music_saved_cmp.correlation > 0.999
        && edited_probe.music_samples_rendered == e_music_audio.frames()
        && edited_probe.music_samples_rendered == baseline_probe.music_samples_rendered
        && edited_probe.music_file_id_in_form == music_id
        && edited_probe.music_id == music_id;

    let sfx_base_cmp = compare_wav_samples(&b_sfx_audio.samples, &e_sfx_audio.samples);
    let sfx_differs_from_baseline = sfx_base_cmp.max_abs_diff > 0.02
        && baseline_sfx_hash != edited_sfx_hash
        && baseline_direct_sfx_hash != edited_direct_sfx_hash;

    let expected_direct_sfx = render_direct_sfx(&saved_sfx, &staged_catalog)?;
    let expected_direct_quant = quantize_pcm16_mono(&expected_direct_sfx)?;
    let sfx_saved_cmp = compare_wav_samples(&e_direct_audio.samples, &expected_direct_quant);
    let sfx_matches_saved_resource = sfx_saved_cmp.max_abs_diff < 1e-3
        && sfx_saved_cmp.correlation > 0.999
        && e_direct_audio.frames() == expected_direct_quant.len()
        && edited_probe.frame_rate_hz == saved_sfx.tick_rate_hz
        && edited_probe.sfx_resource_id == sfx_id;

    let svg_pair_valid = |a: &Path, b: &Path| -> bool {
        match (fs::read_to_string(a), fs::read_to_string(b)) {
            (Ok(ta), Ok(tb)) => {
                ta.len() > 1_000
                    && tb.len() > 1_000
                    && svg_tag_balance_ok(&ta)
                    && svg_tag_balance_ok(&tb)
                    && fnv1a_hash_u64(ta.as_bytes()) != fnv1a_hash_u64(tb.as_bytes())
            }
            _ => false,
        }
    };
    let spectrograms_valid = svg_pair_valid(&baseline_music_svg, &edited_music_svg)
        && svg_pair_valid(&baseline_sfx_svg, &edited_sfx_svg);

    let png_exported = baseline_probe.png_exported && edited_probe.png_exported;
    let png_files_valid = if png_exported {
        is_png_valid(&baseline_music_png)
            && is_png_valid(&edited_music_png)
            && is_png_valid(&baseline_sfx_png)
            && is_png_valid(&edited_sfx_png)
            && png_bytes_hash(&baseline_music_png) != png_bytes_hash(&edited_music_png)
            && png_bytes_hash(&baseline_sfx_png) != png_bytes_hash(&edited_sfx_png)
    } else {
        true
    };

    let music_centroid_before = spectral_centroid_hz(&b_music_audio.samples, E2E_SAMPLE_RATE);
    let music_centroid_after = spectral_centroid_hz(&e_music_audio.samples, E2E_SAMPLE_RATE);

    let source_workspace_content_untouched = snapshot_files_bytes(&real_content_dir.join("music"))?
        == real_music_before
        && snapshot_files_bytes(&real_content_dir.join("sfx"))? == real_sfx_before
        && fs::read(&real_music_target_path).is_ok()
        && fs::read(&real_sfx_target_path).is_ok();

    let report_path = options.out_dir.join("resource_e2e_report.json");
    let report = ResourceE2eReport {
        music_id: music_id.clone(),
        sfx_id: sfx_id.clone(),
        stable_ids_preserved,
        source_workspace_content_untouched,
        baseline_music_hash,
        edited_music_hash,
        baseline_sfx_hash,
        edited_sfx_hash,
        music_differs_from_baseline,
        sfx_differs_from_baseline,
        music_matches_saved_resource,
        sfx_matches_saved_resource,
        game_binary_embedded_smoke_passed,
        ran_with_content_dir_removed_and_empty_cwd,
        baseline_music_wav,
        edited_music_wav,
        baseline_sfx_wav,
        edited_sfx_wav,
        baseline_music_spectrogram_svg: baseline_music_svg,
        edited_music_spectrogram_svg: edited_music_svg,
        baseline_sfx_spectrogram_svg: baseline_sfx_svg,
        edited_sfx_spectrogram_svg: edited_sfx_svg,
        baseline_music_spectrogram_png: baseline_music_png,
        edited_music_spectrogram_png: edited_music_png,
        baseline_sfx_spectrogram_png: baseline_sfx_png,
        edited_sfx_spectrogram_png: edited_sfx_png,
        baseline_direct_sfx_wav,
        edited_direct_sfx_wav,
        baseline_direct_sfx_hash,
        edited_direct_sfx_hash,
        png_exported,
        png_files_valid,
        spectrograms_valid,
        offline_cargo_build_used: offline_all,
        music_spectral_centroid_shift_hz: music_centroid_after - music_centroid_before,
        music_dominant_freq_before_hz: baseline_probe.music_dominant_freq_hz,
        music_dominant_freq_after_hz: edited_probe.music_dominant_freq_hz,
        sfx_dominant_freq_before_hz: baseline_probe.sfx_dominant_freq_hz,
        sfx_dominant_freq_after_hz: edited_probe.sfx_dominant_freq_hz,
        sfx_saved_freq_before_hz: orig_sfx_freq,
        sfx_saved_freq_after_hz: saved_sfx.frequency,
        music_notes_edited,
        music_max_abs_diff_vs_baseline: music_base_cmp.max_abs_diff,
        music_rms_diff_vs_baseline: music_base_cmp.rms_diff,
        music_correlation_vs_baseline: music_base_cmp.correlation,
        music_max_abs_diff_vs_saved: music_saved_cmp.max_abs_diff,
        music_correlation_vs_saved: music_saved_cmp.correlation,
        sfx_max_abs_diff_vs_baseline: sfx_base_cmp.max_abs_diff,
        sfx_rms_diff_vs_baseline: sfx_base_cmp.rms_diff,
        sfx_correlation_vs_baseline: sfx_base_cmp.correlation,
        sfx_max_abs_diff_vs_saved: sfx_saved_cmp.max_abs_diff,
        sfx_correlation_vs_saved: sfx_saved_cmp.correlation,
        music_peak_baseline: b_music_audio.peak(),
        music_peak_edited: e_music_audio.peak(),
        sfx_peak_baseline: b_sfx_audio.peak(),
        sfx_peak_edited: e_sfx_audio.peak(),
        embedded_music_count: edited_probe.embedded_music_count,
        embedded_sfx_count: edited_probe.embedded_sfx_count,
        game_smoke_stdout: game_stdout.trim().to_owned(),
        report_path: report_path.clone(),
    };
    let report_json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n";
    fs::write(&report_path, report_json)
        .map_err(|e| format!("cannot write report {}: {e}", report_path.display()))?;

    let mut failed = Vec::new();
    for (ok, name) in [
        (
            report.stable_ids_preserved && staged_files_changed && no_tmp_music && no_tmp_sfx,
            "stable_ids_preserved_and_files_changed",
        ),
        (
            report.source_workspace_content_untouched,
            "source_workspace_content_untouched",
        ),
        (
            report.music_differs_from_baseline,
            "music_differs_from_baseline",
        ),
        (
            report.sfx_differs_from_baseline,
            "sfx_differs_from_baseline",
        ),
        (
            report.music_matches_saved_resource,
            "music_matches_saved_resource",
        ),
        (
            report.sfx_matches_saved_resource,
            "sfx_matches_saved_resource",
        ),
        (
            report.game_binary_embedded_smoke_passed,
            "game_binary_embedded_smoke_passed",
        ),
        (
            report.ran_with_content_dir_removed_and_empty_cwd,
            "ran_with_content_dir_removed_and_empty_cwd",
        ),
        (report.spectrograms_valid, "spectrograms_valid"),
        (report.png_files_valid, "png_files_valid"),
        (
            report.embedded_music_count == baseline_probe.embedded_music_count
                && report.embedded_sfx_count == baseline_probe.embedded_sfx_count,
            "embedded_resource_counts_unchanged",
        ),
    ] {
        if !ok {
            failed.push(name.to_owned());
        }
    }
    if !failed.is_empty() {
        return Err(format!(
            "resource E2E verification failed checks: {}\nreport written to {} (music max diff vs saved = {}, sfx max diff vs saved = {})",
            failed.join(", "),
            report_path.display(),
            report.music_max_abs_diff_vs_saved,
            report.sfx_max_abs_diff_vs_saved
        ));
    }

    Ok(report)
}

fn saved_music_file_name_matches(path: &Path, expected: &str) -> bool {
    path.file_name()
        .is_some_and(|n| n.to_string_lossy() == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SfxEditorModel;
    use crate::resource_store::{
        ResourceValue, music_resource_to_project, project_to_music_resource,
        resource_to_pretty_json,
    };
    use std::sync::atomic::{AtomicU64, Ordering};
    use syringa_p::audio::resources::builtin_patch_resources;

    struct TempGuard(PathBuf);

    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_dir(tag: &str) -> TempGuard {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ed_resource_e2e_unit_{}_{}_{tag}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempGuard(path)
    }

    fn game_content_dir() -> PathBuf {
        let root = detect_workspace_root();
        let crates_dir = root.join("crates");
        let mut matches = Vec::new();
        for entry in fs::read_dir(&crates_dir).unwrap() {
            let p = entry.unwrap().path();
            if p.join("content/music").is_dir() && p.join("content/sfx").is_dir() {
                matches.push(p.join("content"));
            }
        }
        assert_eq!(matches.len(), 1);
        matches.remove(0)
    }

    #[test]
    fn manifest_members_and_package_name_helpers_preserve_tables() {
        let root = detect_workspace_root();
        let root_manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let members = vec![
            "crates/syringa-p".to_owned(),
            "crates/example_game".to_owned(),
            "crates/embed_probe".to_owned(),
        ];
        let updated = replace_workspace_members(&root_manifest, &members).unwrap();
        assert!(updated.contains(
            "members = [\"crates/syringa-p\", \"crates/example_game\", \"crates/embed_probe\"]"
        ));
        assert!(updated.contains("resolver = \"3\""));
        assert!(updated.contains("[workspace.package]"));
        assert!(updated.contains("[workspace.dependencies]"));
        assert!(
            updated.contains("syringa-p = { version = \"0.1.0\", path = \"crates/syringa-p\" }")
        );

        let (dir_name, package_name) = find_game_crate(&root).unwrap();
        assert_eq!(dir_name, package_name);
        assert_eq!(
            package_name_from_manifest("[package]\nname = \"abc\"\n"),
            Some("abc".to_owned())
        );
        assert_eq!(
            package_name_from_manifest("[dependencies]\nname = \"bad\""),
            None
        );
        assert!(replace_workspace_members("[package]\nname = \"x\"", &members).is_err());
    }

    #[test]
    fn copy_dir_excluding_target_skips_target_and_git_dirs() {
        let guard = temp_dir("copy");
        let src = guard.0.join("src_crate");
        fs::create_dir_all(src.join("src/nested")).unwrap();
        fs::create_dir_all(src.join("target/debug")).unwrap();
        fs::create_dir_all(src.join(".git")).unwrap();
        fs::write(src.join("Cargo.toml"), b"[package]").unwrap();
        fs::write(src.join("src/nested/lib.rs"), b"pub fn a() {}").unwrap();
        fs::write(src.join("target/debug/junk.rlib"), b"junk").unwrap();
        fs::write(src.join(".git/config"), b"junk").unwrap();

        let dst = guard.0.join("dst_crate");
        let copied = copy_dir_excluding_target(&src, &dst).unwrap();
        assert_eq!(copied, 2);
        assert!(dst.join("Cargo.toml").is_file());
        assert!(dst.join("src/nested/lib.rs").is_file());
        assert!(!dst.join("target").exists());
        assert!(!dst.join(".git").exists());
    }

    #[test]
    fn wav_comparison_hash_and_spectral_centroid_helpers() {
        let sr = 48_000_u32;
        let a: Vec<f32> = (0..8_192)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / sr as f32).sin())
            .collect();
        let cmp_same = compare_wav_samples(&a, &a);
        assert_eq!(cmp_same.max_abs_diff, 0.0);
        assert!((cmp_same.correlation - 1.0).abs() < 1e-6);
        let b: Vec<f32> = (0..8_192)
            .map(|i| (std::f32::consts::TAU * 880.0 * i as f32 / sr as f32).sin())
            .collect();
        let cmp_diff = compare_wav_samples(&a, &b);
        assert!(cmp_diff.max_abs_diff > 0.5);
        assert!(cmp_diff.correlation < 0.5);
        assert_eq!(hash_f32_samples(&a), hash_f32_samples(&a));
        assert_ne!(hash_f32_samples(&a), hash_f32_samples(&b));
        assert_eq!(fnv1a_hash_u64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a_hash_u64(b"a"), 0xaf63_dc4c_8601_ec8c);
        let centroid = spectral_centroid_hz(&a, sr);
        assert!((centroid - 440.0).abs() < 15.0, "centroid={centroid}");
    }

    #[test]
    fn edited_saved_resources_json_roundtrip_preserves_exact_sound() {
        let content = game_content_dir();
        let catalog = builtin_patch_resources().to_vec();
        let music = MusicResource::from_json(
            &fs::read_to_string(content.join("music/level1.json")).unwrap(),
            &catalog,
        )
        .unwrap();
        let mut project = music_resource_to_project(&music, &catalog).unwrap();
        let p_idx = project
            .patterns
            .iter()
            .position(|p| p.id == music.sections[0].pattern_id)
            .unwrap();
        project.current_pattern = p_idx;
        let slot = (0..8)
            .find(|&i| !project.patterns[p_idx].notes_by_track[i].is_empty())
            .unwrap();
        let notes = project.patterns[p_idx].notes_by_track[slot].clone();
        for (idx, n) in notes.iter().enumerate() {
            project.move_note(slot, idx, n.start_tick, (n.frequency * 1.25).min(7_500.0));
        }
        let edited_music = project_to_music_resource(&project, &music, &catalog).unwrap();
        let json_text =
            resource_to_pretty_json(&ResourceValue::Music(edited_music.clone()), true).unwrap();
        let reloaded_music = MusicResource::from_json(&json_text, &catalog).unwrap();
        assert_eq!(reloaded_music, edited_music);

        let frames = 96_000;
        let pcm_direct = render_music_from_resource(&edited_music, &catalog, frames).unwrap();
        let pcm_reloaded = render_music_from_resource(&reloaded_music, &catalog, frames).unwrap();
        let pcm_orig = render_music_from_resource(&music, &catalog, frames).unwrap();
        assert_eq!(
            compare_wav_samples(&pcm_direct, &pcm_reloaded).max_abs_diff,
            0.0
        );
        assert!(compare_wav_samples(&pcm_direct, &pcm_orig).max_abs_diff > 0.01);

        let sfx = SfxResource::from_json(
            &fs::read_to_string(content.join("sfx/pickup.json")).unwrap(),
            &catalog,
        )
        .unwrap();
        let mut model = SfxEditorModel::new();
        model.set_catalog(catalog.clone());
        model.resource = sfx.clone();
        model.draft_envelope = sfx.envelope.unwrap_or_default();
        model.sync_patch_catalog_index();
        for _ in 0..6 {
            model.apply_sfx_param(SfxParam::Frequency, 1.0);
        }
        let edited_sfx = model.resource.clone();
        let sfx_json =
            resource_to_pretty_json(&ResourceValue::Sfx(edited_sfx.clone()), true).unwrap();
        let reloaded_sfx = SfxResource::from_json(&sfx_json, &catalog).unwrap();
        assert_eq!(reloaded_sfx, edited_sfx);

        let s_direct = render_direct_sfx(&edited_sfx, &catalog).unwrap();
        let s_reload = render_direct_sfx(&reloaded_sfx, &catalog).unwrap();
        let s_orig = render_direct_sfx(&sfx, &catalog).unwrap();
        assert_eq!(compare_wav_samples(&s_direct, &s_reload).max_abs_diff, 0.0);
        assert!(compare_wav_samples(&s_direct, &s_orig).max_abs_diff > 0.01);
    }
}
