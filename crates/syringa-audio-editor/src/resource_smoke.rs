use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use syringa_p::audio::recording::{RecordedAudio, WavFormat};
use syringa_p::audio::resources::{
    AUDIO_RESOURCE_SCHEMA_VERSION, MusicPatternResource, MusicResource, MusicSectionResource,
    MusicTrackResource, PatchResource, SfxResource, builtin_patch_resources,
};
use syringa_p::audio::spectrogram::{
    SpectrogramAnalyzer, SpectrogramConfig, SpectrogramSceneOptions,
};
use syringa_p::audio::{AudioBus, AudioEffects, EffectKind, Note};

use crate::resource_store::{
    ResourceKind, ResourceValue, ResourceWorkspace, atomic_write_bytes, resource_to_pretty_json,
};
use crate::{EditorApp, SfxEditorModel, SfxParam};

const SMOKE_SAMPLE_RATE: u32 = 48_000;
const MUSIC_RENDER_SECONDS: u32 = 4;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Serialize)]
pub struct ResourceSmokeReport {
    pub out_dir: PathBuf,
    pub music_wav: PathBuf,
    pub sfx_wav: PathBuf,
    pub music_svg: PathBuf,
    pub sfx_svg: PathBuf,
    pub manifest_path: PathBuf,
    pub music_id: String,
    pub sfx_id: String,
    pub music_frames: usize,
    pub sfx_frames: usize,
    pub music_peak: f32,
    pub sfx_peak: f32,
    pub music_hash_before: u64,
    pub music_hash_after: u64,
    pub sfx_hash_before: u64,
    pub sfx_hash_after: u64,
    pub music_changed: bool,
    pub sfx_changed: bool,
    pub source_project_untouched: bool,
}

pub fn fnv1a_hash_u64(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_samples(samples: &[f32]) -> u64 {
    let mut bytes = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        bytes.extend_from_slice(&sample.to_bits().to_le_bytes());
    }
    fnv1a_hash_u64(&bytes)
}

fn format_errors(errors: &[syringa_p::audio::resources::ResourceError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn sample_music_resource_for_smoke() -> MusicResource {
    let catalog = builtin_patch_resources();
    let patch_ids: Vec<String> = catalog.iter().map(|p| p.id.clone()).collect();
    let channels_patches = [
        (0_u8, "patch.punch_bass", "patch.bass"),
        (1_u8, "patch.bell", "patch.electric_piano"),
        (2_u8, "patch.lead", "patch.pluck"),
        (3_u8, "patch.brass", "patch.reed"),
    ];
    let make_track = |idx: usize, channel: u8, primary: &str, secondary: &str| {
        let patch_id = if idx == 0 { primary } else { secondary };
        let fallback = if patch_ids.iter().any(|id| id == patch_id) {
            patch_id.to_owned()
        } else {
            "patch.bell".to_owned()
        };
        let base_hz = 110.0 * (1_u32 << (channel % 4)) as f32;
        let mut notes = Vec::new();
        for step in 0..8_u32 {
            notes.push(Note {
                start_tick: step * 12,
                duration_ticks: 8,
                frequency: (base_hz * (1.0 + step as f32 * 0.125)).clamp(40.0, 4_000.0),
                velocity: 0.75,
            });
        }
        MusicTrackResource {
            channel,
            patch_id: fallback,
            notes,
        }
    };
    let mut patterns = Vec::new();
    for p in 0_usize..2 {
        let tracks = channels_patches
            .iter()
            .map(|(ch, a, b)| make_track(p, *ch, a, b))
            .collect();
        patterns.push(MusicPatternResource {
            id: format!("pattern_{p}"),
            loop_ticks: 96,
            tracks,
            markers: Vec::new(),
        });
    }
    MusicResource {
        schema_version: AUDIO_RESOURCE_SCHEMA_VERSION,
        id: "music.smoke_editor".to_owned(),
        tempo_bpm: 120.0,
        ticks_per_beat: 24,
        polyphony: 8,
        patterns,
        sections: vec![
            MusicSectionResource {
                name: "Intro".to_owned(),
                pattern_id: "pattern_0".to_owned(),
                repeats: 1,
                variation_pattern_id: None,
            },
            MusicSectionResource {
                name: "Verse".to_owned(),
                pattern_id: "pattern_1".to_owned(),
                repeats: 1,
                variation_pattern_id: Some("pattern_0".to_owned()),
            },
        ],
        loop_form: true,
        transitions: Default::default(),
        effects: Default::default(),
        patches: Vec::new(),
    }
}

fn safe_component(text: &str) -> String {
    let out: String = text
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        "resource".to_owned()
    } else {
        out
    }
}

fn render_music_mono(
    resource: &MusicResource,
    catalog: &[PatchResource],
) -> Result<Vec<f32>, String> {
    let compiled = resource
        .compile(catalog)
        .map_err(|errors| format_errors(&errors))?;
    let effects_res = compiled.effects;
    let mut sequencer = compiled
        .into_sequencer(SMOKE_SAMPLE_RATE)
        .map_err(|error| error.to_string())?;
    let mut fx = Box::new(AudioEffects::new(SMOKE_SAMPLE_RATE));
    fx.set_delay_parameters(AudioBus::Music, effects_res.delay);
    fx.set_reverb_parameters(AudioBus::Music, effects_res.reverb);
    fx.set_distortion_parameters(AudioBus::Music, effects_res.distortion);
    fx.set_send(AudioBus::Music, EffectKind::Delay, effects_res.sends.delay);
    fx.set_send(
        AudioBus::Music,
        EffectKind::Reverb,
        effects_res.sends.reverb,
    );
    fx.set_send(
        AudioBus::Music,
        EffectKind::Distortion,
        effects_res.sends.distortion,
    );
    fx.set_bypass(AudioBus::Music, EffectKind::Delay, effects_res.delay_bypass);
    fx.set_bypass(
        AudioBus::Music,
        EffectKind::Reverb,
        effects_res.reverb_bypass,
    );
    fx.set_bypass(
        AudioBus::Music,
        EffectKind::Distortion,
        effects_res.distortion_bypass,
    );

    let total_frames = (SMOKE_SAMPLE_RATE * MUSIC_RENDER_SECONDS) as usize;
    let mut samples = vec![0.0_f32; total_frames];
    for block in samples.chunks_mut(1_024) {
        sequencer.render(block);
        fx.process_bus(AudioBus::Music, block, 1);
    }
    Ok(samples)
}

fn render_sfx_mono(
    resource: &SfxResource,
    catalog: &[PatchResource],
    total_frames: usize,
) -> Result<Vec<f32>, String> {
    let mut model = SfxEditorModel::new();
    model.set_catalog(catalog.to_vec());
    model.resource = resource.clone();
    model.draft_envelope = resource.envelope.unwrap_or_default();
    model.sync_patch_catalog_index();
    let render = model.render_offline_samples(total_frames.max(64), 0)?;
    Ok(render.samples)
}

fn write_spectrogram_svg(samples: &[f32], path: &Path) -> Result<(), String> {
    let config = SpectrogramConfig {
        sample_rate: SMOKE_SAMPLE_RATE,
        fft_size: 1_024,
        hop_size: 256,
        ..Default::default()
    };
    let options = SpectrogramSceneOptions {
        width: 1_280.0,
        height: 720.0,
        max_columns: 128,
        max_rows: 48,
        ..Default::default()
    };
    let mut analyzer = SpectrogramAnalyzer::new();
    let spectrogram = analyzer.from_samples(samples, &config);
    spectrogram
        .save_svg(path, &options)
        .map_err(|error| format!("failed to write SVG {}: {error}", path.display()))?;
    let text = fs::read_to_string(path)
        .map_err(|error| format!("failed to read back SVG {}: {error}", path.display()))?;
    if !text.contains("<svg") || !text.trim_end().ends_with("</svg>") {
        return Err(format!(
            "SVG {} is not a complete svg document",
            path.display()
        ));
    }
    Ok(())
}

fn write_and_verify_wav(path: &Path, mono: &[f32]) -> Result<RecordedAudio, String> {
    let audio = RecordedAudio::new(SMOKE_SAMPLE_RATE, 1, mono.to_vec());
    audio
        .write_wav(path, WavFormat::Pcm16)
        .map_err(|error| format!("failed to write WAV {}: {error}", path.display()))?;
    let bytes = fs::read(path)
        .map_err(|error| format!("failed to read WAV {}: {error}", path.display()))?;
    if bytes.is_empty() {
        return Err(format!("WAV {} is empty", path.display()));
    }
    let decoded = RecordedAudio::from_wav_bytes(&bytes)
        .map_err(|error| format!("failed to parse WAV {}: {error}", path.display()))?;
    if decoded.sample_rate != SMOKE_SAMPLE_RATE || decoded.is_silent() {
        return Err(format!(
            "WAV {} failed sample_rate/silence check (sr={}, peak={})",
            path.display(),
            decoded.sample_rate,
            decoded.peak()
        ));
    }
    Ok(decoded)
}

fn mono_from_recorded(recorded: &RecordedAudio) -> Vec<f32> {
    let channels = usize::from(recorded.channels.max(1));
    if channels == 1 {
        return recorded.samples.clone();
    }
    recorded
        .samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

fn copy_resource_subdir(src_root: &Path, dst_root: &Path, subdir: &str) -> Result<usize, String> {
    let src_dir = src_root.join(subdir);
    let mut copied = 0;
    let entries = match fs::read_dir(&src_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("cannot read {}: {error}", src_dir.display())),
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    for path in paths {
        let bytes =
            fs::read(&path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let name = path
            .file_name()
            .ok_or_else(|| format!("missing file name for {}", path.display()))?;
        atomic_write_bytes(&dst_root.join(subdir).join(name), &bytes)
            .map_err(|error| format!("failed to stage copy of {}: {error}", path.display()))?;
        copied += 1;
    }
    Ok(copied)
}

pub fn run_resource_smoke(
    project_dir: Option<&Path>,
    out_dir: &Path,
    music_id: Option<&str>,
    sfx_id: Option<&str>,
) -> Result<ResourceSmokeReport, String> {
    if out_dir.as_os_str().is_empty() {
        return Err("resource smoke out_dir must not be empty".to_owned());
    }
    let content_root = out_dir.join("content");
    let catalog = builtin_patch_resources().to_vec();

    match project_dir {
        Some(src) => {
            ResourceWorkspace::open(src)
                .map_err(|error| format!("cannot open --project {}: {error}", src.display()))?;
            fs::create_dir_all(&content_root)
                .map_err(|error| format!("cannot create {}: {error}", content_root.display()))?;
            for sub in ["music", "sfx", "patches"] {
                copy_resource_subdir(src, &content_root, sub)?;
            }
        }
        None => {
            fs::create_dir_all(content_root.join("music"))
                .and_then(|()| fs::create_dir_all(content_root.join("sfx")))
                .map_err(|error| error.to_string())?;
            let music = sample_music_resource_for_smoke();
            music
                .validate(&catalog)
                .map_err(|errors| format!("sample music invalid: {}", format_errors(&errors)))?;
            let mut sfx_model = SfxEditorModel::new();
            sfx_model.set_catalog(catalog.clone());
            let sfx = sfx_model.resource;
            sfx.validate(&catalog)
                .map_err(|errors| format!("sample sfx invalid: {}", format_errors(&errors)))?;

            let music_value = ResourceValue::Music(music);
            let music_text = resource_to_pretty_json(&music_value, true)?;
            atomic_write_bytes(
                &content_root.join("music/smoke_track.json"),
                music_text.as_bytes(),
            )
            .map_err(|error| error.to_string())?;

            let sfx_value = ResourceValue::Sfx(sfx);
            let sfx_text = resource_to_pretty_json(&sfx_value, true)?;
            atomic_write_bytes(
                &content_root.join("sfx/smoke_sfx.json"),
                sfx_text.as_bytes(),
            )
            .map_err(|error| error.to_string())?;
        }
    }

    let ws = ResourceWorkspace::open(&content_root).map_err(|error| {
        format!(
            "cannot open staged workspace {}: {error}",
            content_root.display()
        )
    })?;
    if !ws.load_errors.is_empty() {
        return Err(format!(
            "staged workspace has load errors: {}",
            ws.load_errors.join("; ")
        ));
    }

    let music_doc_idx = match music_id {
        Some(wanted) => ws
            .documents
            .iter()
            .position(|d| d.kind == ResourceKind::Music && d.id() == wanted)
            .ok_or_else(|| format!("music resource id '{wanted}' not found in staged workspace"))?,
        None => ws
            .documents
            .iter()
            .position(|d| d.kind == ResourceKind::Music)
            .ok_or_else(|| "no music document found for resource smoke".to_owned())?,
    };
    let sfx_doc_idx = match sfx_id {
        Some(wanted) => ws
            .documents
            .iter()
            .position(|d| d.kind == ResourceKind::Sfx && d.id() == wanted)
            .ok_or_else(|| format!("SFX resource id '{wanted}' not found in staged workspace"))?,
        None => ws
            .documents
            .iter()
            .position(|d| d.kind == ResourceKind::Sfx)
            .ok_or_else(|| "no SFX document found for resource smoke".to_owned())?,
    };

    let (original_music, music_stem) = {
        let doc = &ws.documents[music_doc_idx];
        let m = match &doc.saved {
            ResourceValue::Music(m) => m.clone(),
            _ => return Err("music document holds non-music value".to_owned()),
        };
        (m, safe_component(&doc.file_name))
    };
    let (original_sfx, sfx_stem) = {
        let doc = &ws.documents[sfx_doc_idx];
        let s = match &doc.saved {
            ResourceValue::Sfx(s) => s.clone(),
            _ => return Err("SFX document holds non-SFX value".to_owned()),
        };
        (s, safe_component(&doc.file_name))
    };
    let patch_catalog = ws.patch_catalog.clone();
    drop(ws);

    let music_before_samples = render_music_mono(&original_music, &patch_catalog)?;
    let sfx_duration_frames = {
        let mut m = SfxEditorModel::new();
        m.set_catalog(patch_catalog.clone());
        m.resource = original_sfx.clone();
        let dur = m.duration_seconds().max(0.25) + 0.5;
        (dur * SMOKE_SAMPLE_RATE as f32).round() as usize
    };
    let sfx_before_samples = render_sfx_mono(&original_sfx, &patch_catalog, sfx_duration_frames)?;

    let mut app = EditorApp::new(false)?;
    app.set_resource_workspace(
        ResourceWorkspace::open(&content_root).map_err(|error| error.to_string())?,
    );

    app.open_resource_document(music_doc_idx)
        .map_err(|errors| format!("failed to open music document: {}", errors.join("; ")))?;
    let music_id_open = app
        .resource_workspace
        .as_ref()
        .and_then(|ws| ws.active_document)
        .and_then(|idx| app.resource_workspace.as_ref()?.document_id(idx))
        .unwrap_or_default()
        .to_owned();
    if music_id_open != original_music.id {
        return Err(format!(
            "opened music id {music_id_open} does not match expected {}",
            original_music.id
        ));
    }

    let edit_pattern = app
        .state
        .project
        .current_pattern
        .min(app.state.project.patterns.len() - 1);
    app.state.project.current_pattern = edit_pattern;
    let slot = (0..app.state.project.tracks.len())
        .find(|&i| {
            app.state.project.patterns[edit_pattern]
                .notes_by_track
                .get(i)
                .is_some_and(|notes| !notes.is_empty())
        })
        .ok_or_else(|| "selected music pattern has no notes to edit".to_owned())?;
    let original_notes = app.state.project.patterns[edit_pattern].notes_by_track[slot].clone();
    let mut moved_count = 0;
    for (note_index, note) in original_notes.iter().enumerate().take(24) {
        let target_freq = if note.frequency * 1.5 <= 7_500.0 {
            note.frequency * 1.5
        } else {
            (note.frequency * 0.6).max(30.0)
        };
        if app
            .state
            .project
            .move_note(slot, note_index, note.start_tick, target_freq)
        {
            moved_count += 1;
        }
    }
    if moved_count == 0 {
        return Err("music note editing via move_note produced no change".to_owned());
    }

    let music_saved_path = app
        .save_active_resource()
        .map_err(|errors| format!("failed to save edited music: {}", errors.join("; ")))?;
    if let Some(ws) = app.resource_workspace.as_ref()
        && ws.is_dirty(music_doc_idx, None)
    {
        return Err("music document still dirty after successful save".to_owned());
    }
    let saved_music_text = fs::read_to_string(&music_saved_path).map_err(|e| e.to_string())?;
    let reloaded_music =
        MusicResource::from_json(&saved_music_text, &patch_catalog).map_err(|errors| {
            format!(
                "reloaded music failed engine validation: {}",
                format_errors(&errors)
            )
        })?;
    if reloaded_music.id != original_music.id {
        return Err("music id changed across smoke save".to_owned());
    }
    let music_after_samples = render_music_mono(&reloaded_music, &patch_catalog)?;

    app.open_resource_document(sfx_doc_idx)
        .map_err(|errors| format!("failed to open SFX document: {}", errors.join("; ")))?;
    if app.state.sfx.resource.id != original_sfx.id {
        return Err("opened SFX resource id does not match expected".to_owned());
    }
    let orig_sfx_freq = app.state.sfx.resource.frequency;
    for _ in 0..6 {
        app.state.apply_sfx_param(SfxParam::Frequency, 1.0);
    }
    if app.state.sfx.resource.frequency == orig_sfx_freq {
        for _ in 0..8 {
            app.state.apply_sfx_param(SfxParam::Frequency, -1.0);
        }
    }
    if app.state.sfx.resource.frequency == orig_sfx_freq {
        return Err("SFX frequency editing via apply_sfx_param produced no change".to_owned());
    }

    let sfx_saved_path = app
        .save_active_resource()
        .map_err(|errors| format!("failed to save edited SFX: {}", errors.join("; ")))?;
    if let Some(ws) = app.resource_workspace.as_ref()
        && ws.is_dirty(sfx_doc_idx, None)
    {
        return Err("SFX document still dirty after successful save".to_owned());
    }
    let saved_sfx_text = fs::read_to_string(&sfx_saved_path).map_err(|e| e.to_string())?;
    let reloaded_sfx =
        SfxResource::from_json(&saved_sfx_text, &patch_catalog).map_err(|errors| {
            format!(
                "reloaded SFX failed engine validation: {}",
                format_errors(&errors)
            )
        })?;
    if reloaded_sfx.id != original_sfx.id {
        return Err("SFX id changed across smoke save".to_owned());
    }
    let sfx_after_samples = render_sfx_mono(&reloaded_sfx, &patch_catalog, sfx_duration_frames)?;

    let audio_dir = out_dir.join("audio");
    fs::create_dir_all(&audio_dir).map_err(|e| e.to_string())?;
    let music_wav = audio_dir.join(format!("music_{music_stem}.wav"));
    let sfx_wav = audio_dir.join(format!("sfx_{sfx_stem}.wav"));
    let music_decoded = write_and_verify_wav(&music_wav, &music_after_samples)?;
    let sfx_decoded = write_and_verify_wav(&sfx_wav, &sfx_after_samples)?;

    let music_svg = out_dir.join("spectrograms/music_spectrogram.svg");
    let sfx_svg = out_dir.join("spectrograms/sfx_spectrogram.svg");
    write_spectrogram_svg(&mono_from_recorded(&music_decoded), &music_svg)?;
    write_spectrogram_svg(&mono_from_recorded(&sfx_decoded), &sfx_svg)?;

    let music_hash_before = hash_samples(&music_before_samples);
    let music_hash_after = hash_samples(&music_after_samples);
    let sfx_hash_before = hash_samples(&sfx_before_samples);
    let sfx_hash_after = hash_samples(&sfx_after_samples);
    let music_changed = music_hash_before != music_hash_after;
    let sfx_changed = sfx_hash_before != sfx_hash_after;
    if !music_changed || !sfx_changed {
        return Err(format!(
            "render hashes did not change (music_changed={music_changed}, sfx_changed={sfx_changed})"
        ));
    }

    let music_peak = music_decoded.peak();
    let sfx_peak = sfx_decoded.peak();
    let music_frames = music_decoded.frames();
    let sfx_frames = sfx_decoded.frames();

    let manifest_path = out_dir.join("resource_smoke_report.json");
    let report = ResourceSmokeReport {
        out_dir: out_dir.to_path_buf(),
        music_wav,
        sfx_wav,
        music_svg,
        sfx_svg,
        manifest_path: manifest_path.clone(),
        music_id: original_music.id,
        sfx_id: original_sfx.id,
        music_frames,
        sfx_frames,
        music_peak,
        sfx_peak,
        music_hash_before,
        music_hash_after,
        sfx_hash_before,
        sfx_hash_after,
        music_changed,
        sfx_changed,
        source_project_untouched: true,
    };

    let manifest_json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n";
    atomic_write_bytes(&manifest_path, manifest_json.as_bytes()).map_err(|error| {
        format!(
            "failed to write manifest {}: {error}",
            manifest_path.display()
        )
    })?;
    for path in [
        &report.music_wav,
        &report.sfx_wav,
        &report.music_svg,
        &report.sfx_svg,
        &report.manifest_path,
    ] {
        let meta = fs::metadata(path)
            .map_err(|error| format!("missing smoke output {}: {error}", path.display()))?;
        if meta.len() == 0 {
            return Err(format!("smoke output {} is empty", path.display()));
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempGuard(PathBuf);

    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_out(tag: &str) -> TempGuard {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "ed_resource_smoke_{}_{}_{tag}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempGuard(path)
    }

    fn game_content_dir() -> PathBuf {
        let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        let mut matches = Vec::new();
        for entry in fs::read_dir(&crates_dir).unwrap() {
            let path = entry.unwrap().path();
            if path.join("content/music").is_dir() && path.join("content/sfx").is_dir() {
                matches.push(path.join("content"));
            }
        }
        assert_eq!(matches.len(), 1);
        matches.remove(0)
    }

    fn snapshot_dir_bytes(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out: Vec<(PathBuf, Vec<u8>)> = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_file() {
                out.push((p.file_name().unwrap().into(), fs::read(&p).unwrap()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    #[test]
    fn resource_smoke_runs_with_project_and_without_project() {
        let real = game_content_dir();
        let music_before = snapshot_dir_bytes(&real.join("music"));
        let sfx_before = snapshot_dir_bytes(&real.join("sfx"));

        let guard1 = temp_out("proj");
        let report =
            run_resource_smoke(Some(&real), &guard1.0, Some("music.biome1"), None).unwrap();
        assert!(report.music_changed && report.sfx_changed);
        assert_eq!(report.music_id, "music.biome1");
        assert!(report.music_frames > 0 && report.sfx_frames > 0);
        assert!(report.music_peak > 0.001 && report.sfx_peak > 0.001);
        for p in [
            &report.music_wav,
            &report.sfx_wav,
            &report.music_svg,
            &report.sfx_svg,
            &report.manifest_path,
        ] {
            assert!(
                p.is_file() && fs::metadata(p).unwrap().len() > 0,
                "missing {}",
                p.display()
            );
        }
        let manifest_text = fs::read_to_string(&report.manifest_path).unwrap();
        let manifest_value: serde_json::Value = serde_json::from_str(&manifest_text).unwrap();
        assert_eq!(manifest_value["music_changed"], true);
        assert_eq!(manifest_value["source_project_untouched"], true);

        assert_eq!(snapshot_dir_bytes(&real.join("music")), music_before);
        assert_eq!(snapshot_dir_bytes(&real.join("sfx")), sfx_before);

        let guard2 = temp_out("noproj");
        let report2 = run_resource_smoke(None, &guard2.0, None, None).unwrap();
        assert!(report2.music_changed && report2.sfx_changed);
        assert!(report2.music_frames > 0 && report2.sfx_frames > 0);
    }
}
