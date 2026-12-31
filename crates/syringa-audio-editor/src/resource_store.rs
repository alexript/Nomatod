//! Lossless loading/saving of engine resource JSON files (`MusicResource`,
//! `SfxResource`, `PatchResource`) with byte-exact canonical round-trip,
//! atomic writes, per-document drafts, revert, and non-panicking validation.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use syringa_p::audio::resources::{
    MusicPatternResource, MusicResource, MusicSectionResource, MusicTrackResource, PatchResource,
    ResourceError, SfxResource, builtin_patch_resources, validate_patch_catalog,
};
use syringa_p::audio::{FmPatch, FmPreset, MAX_TRACK_LANES};

use crate::patch_lab::PatchInspector;
use crate::project::{EditorPattern, EditorProject, EditorSection};
use crate::sfx_lab::SfxEditorModel;
use crate::{EditorPanel, EditorState, SequencerFocus};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    Music,
    Sfx,
    Patch,
}

impl ResourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Sfx => "SFX",
            Self::Patch => "Patch",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Music => "MUS",
            Self::Sfx => "SFX",
            Self::Patch => "PAT",
        }
    }

    pub fn ui_tag(self) -> &'static str {
        self.tag()
    }

    pub fn directory_name(self) -> &'static str {
        match self {
            Self::Music => "music",
            Self::Sfx => "sfx",
            Self::Patch => "patches",
        }
    }

    fn sort_rank(self) -> u8 {
        match self {
            Self::Music => 0,
            Self::Sfx => 1,
            Self::Patch => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResourceValue {
    Music(MusicResource),
    Sfx(SfxResource),
    Patch(PatchResource),
}

impl ResourceValue {
    pub fn kind(&self) -> ResourceKind {
        match self {
            Self::Music(_) => ResourceKind::Music,
            Self::Sfx(_) => ResourceKind::Sfx,
            Self::Patch(_) => ResourceKind::Patch,
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Self::Music(m) => &m.id,
            Self::Sfx(s) => &s.id,
            Self::Patch(p) => &p.id,
        }
    }

    pub fn as_music(&self) -> Option<&MusicResource> {
        match self {
            Self::Music(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_sfx(&self) -> Option<&SfxResource> {
        match self {
            Self::Sfx(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_patch(&self) -> Option<&PatchResource> {
        match self {
            Self::Patch(p) => Some(p),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResourceDocument {
    pub kind: ResourceKind,
    pub relative_path: PathBuf,
    pub path: PathBuf,
    pub file_name: String,
    pub saved: ResourceValue,
    pub original: ResourceValue,
    pub draft: Option<ResourceValue>,
    pub draft_build_error: Option<Vec<String>>,
    pub initial_validation_errors: Vec<String>,
    pub trailing_newline: bool,
    pub saved_bytes: Vec<u8>,
}

impl ResourceDocument {
    pub fn id(&self) -> &str {
        self.saved.id()
    }

    pub fn is_dirty(&self) -> bool {
        self.draft.is_some() || self.draft_build_error.is_some()
    }
}

fn format_resource_errors(errors: &[ResourceError]) -> Vec<String> {
    errors.iter().map(ToString::to_string).collect()
}

pub fn resolve_patch_id(
    resource: &MusicResource,
    catalog: &[PatchResource],
    patch_id: &str,
) -> Option<FmPatch> {
    resource
        .patches
        .iter()
        .find(|entry| entry.id == patch_id)
        .or_else(|| catalog.iter().find(|entry| entry.id == patch_id))
        .map(|entry| entry.patch)
}

pub fn resource_to_pretty_json(
    value: &ResourceValue,
    trailing_newline: bool,
) -> Result<String, String> {
    let mut text = match value {
        ResourceValue::Music(m) => serde_json::to_string_pretty(m),
        ResourceValue::Sfx(s) => serde_json::to_string_pretty(s),
        ResourceValue::Patch(p) => serde_json::to_string_pretty(p),
    }
    .map_err(|error| error.to_string())?;
    if trailing_newline {
        text.push('\n');
    }
    Ok(text)
}

pub fn parse_resource_text(
    kind: ResourceKind,
    text: &str,
    catalog: &[PatchResource],
) -> Result<ResourceValue, Vec<String>> {
    match kind {
        ResourceKind::Music => MusicResource::from_json(text, catalog)
            .map(ResourceValue::Music)
            .map_err(|errors| format_resource_errors(&errors)),
        ResourceKind::Sfx => SfxResource::from_json(text, catalog)
            .map(ResourceValue::Sfx)
            .map_err(|errors| format_resource_errors(&errors)),
        ResourceKind::Patch => PatchResource::from_json(text)
            .map(ResourceValue::Patch)
            .map_err(|errors| format_resource_errors(&errors)),
    }
}

pub fn parse_resource_lenient(
    kind: ResourceKind,
    text: &str,
    catalog: &[PatchResource],
) -> (Result<ResourceValue, String>, Vec<String>) {
    match kind {
        ResourceKind::Music => match serde_json::from_str::<MusicResource>(text) {
            Ok(model) => {
                let errors = model
                    .validate(catalog)
                    .err()
                    .map(|errs| format_resource_errors(&errs))
                    .unwrap_or_default();
                (Ok(ResourceValue::Music(model)), errors)
            }
            Err(error) => (Err(error.to_string()), Vec::new()),
        },
        ResourceKind::Sfx => match serde_json::from_str::<SfxResource>(text) {
            Ok(model) => {
                let errors = model
                    .validate(catalog)
                    .err()
                    .map(|errs| format_resource_errors(&errs))
                    .unwrap_or_default();
                (Ok(ResourceValue::Sfx(model)), errors)
            }
            Err(error) => (Err(error.to_string()), Vec::new()),
        },
        ResourceKind::Patch => match serde_json::from_str::<PatchResource>(text) {
            Ok(model) => {
                let errors = model
                    .validate()
                    .err()
                    .map(|errs| format_resource_errors(&errs))
                    .unwrap_or_default();
                (Ok(ResourceValue::Patch(model)), errors)
            }
            Err(error) => (Err(error.to_string()), Vec::new()),
        },
    }
}

pub fn validate_resource_value(value: &ResourceValue, catalog: &[PatchResource]) -> Vec<String> {
    match value {
        ResourceValue::Music(m) => m
            .validate(catalog)
            .err()
            .map(|e| format_resource_errors(&e))
            .unwrap_or_default(),
        ResourceValue::Sfx(s) => s
            .validate(catalog)
            .err()
            .map(|e| format_resource_errors(&e))
            .unwrap_or_default(),
        ResourceValue::Patch(p) => p
            .validate()
            .err()
            .map(|e| format_resource_errors(&e))
            .unwrap_or_default(),
    }
}

pub fn validate_editor_resource(
    project: &EditorProject,
    sfx: &SfxEditorModel,
    inspector_patch: FmPatch,
    patch_doc_id: &str,
    kind: ResourceKind,
    original_music: Option<&MusicResource>,
    catalog: &[PatchResource],
) -> Result<ResourceValue, Vec<String>> {
    match kind {
        ResourceKind::Music => {
            let original = original_music.ok_or_else(|| {
                vec!["original MusicResource base is required for music export".to_owned()]
            })?;
            project_to_music_resource(project, original, catalog).map(ResourceValue::Music)
        }
        ResourceKind::Sfx => {
            let mut resource = sfx.resource.clone();
            resource.id = patch_doc_id.to_owned();
            let value = ResourceValue::Sfx(resource);
            let errors = validate_resource_value(&value, catalog);
            if errors.is_empty() {
                Ok(value)
            } else {
                Err(errors)
            }
        }
        ResourceKind::Patch => {
            let value = ResourceValue::Patch(PatchResource::new(patch_doc_id, inspector_patch));
            let errors = validate_resource_value(&value, catalog);
            if errors.is_empty() {
                Ok(value)
            } else {
                Err(errors)
            }
        }
    }
}

fn music_to_project_inner(resource: &MusicResource, catalog: &[PatchResource]) -> EditorProject {
    let mut channel_set = BTreeSet::new();
    for pattern in &resource.patterns {
        for track in &pattern.tracks {
            channel_set.insert(track.channel);
        }
    }
    let mut channels: Vec<u8> = channel_set.into_iter().take(8).collect();
    if channels.is_empty() {
        channels.push(0);
    }

    let mut project = EditorProject::default_project();
    let mut used_channels: BTreeSet<u8> = channels.iter().copied().collect();
    for i in 0..project.tracks.len() {
        let fallback_patch = project.tracks[i].patch;
        let track = &mut project.tracks[i];
        track.lanes = MAX_TRACK_LANES as u8;
        if let Some(&channel) = channels.get(i) {
            let patch_id = resource
                .patterns
                .iter()
                .flat_map(|p| p.tracks.iter())
                .find(|t| t.channel == channel)
                .map(|t| t.patch_id.clone())
                .unwrap_or_else(|| "patch.bell".to_owned());
            let patch = resolve_patch_id(resource, catalog, &patch_id).unwrap_or(fallback_patch);
            track.channel = channel;
            track.patch_id = patch_id.clone();
            track.patch_label = patch_id;
            track.preset_index = FmPreset::ALL.iter().position(|p| p.patch() == patch);
            track.patch = patch;
            track.muted = false;
            track.solo = false;
            track.volume = 1.0;
            track.name = format!("Ch{channel}");
        } else {
            let mut free = 0_u8;
            loop {
                if !used_channels.contains(&free) {
                    break;
                }
                free = free.saturating_add(1);
                if free == u8::MAX {
                    break;
                }
            }
            used_channels.insert(free);
            track.channel = free;
            track.muted = true;
            track.solo = false;
        }
    }

    let tracks_len = project.tracks.len();
    let mut patterns = Vec::new();
    let mut pattern_patch_ids = Vec::new();
    for pattern in &resource.patterns {
        let mut notes_by_track = vec![Vec::new(); tracks_len];
        let mut patch_row = vec![String::new(); tracks_len];
        for track in &pattern.tracks {
            if let Some(slot) = channels.iter().position(|&c| c == track.channel) {
                notes_by_track[slot] = track.notes.clone();
                patch_row[slot] = track.patch_id.clone();
            }
        }
        patterns.push(EditorPattern {
            id: pattern.id.clone(),
            name: pattern.id.clone(),
            loop_ticks: pattern.loop_ticks.max(1),
            notes_by_track,
        });
        pattern_patch_ids.push(patch_row);
    }
    if patterns.is_empty() {
        patterns.push(EditorPattern {
            id: "pattern_0".to_owned(),
            name: "pattern_0".to_owned(),
            loop_ticks: resource.ticks_per_beat.max(1) * 4,
            notes_by_track: vec![Vec::new(); tracks_len],
        });
        pattern_patch_ids.push(vec![String::new(); tracks_len]);
    }
    project.patterns = patterns;
    project.pattern_patch_ids = pattern_patch_ids;

    let pattern_index_for_id = |id: &str| -> usize {
        project
            .patterns
            .iter()
            .position(|p| p.id == id)
            .unwrap_or(0)
            .min(project.patterns.len() - 1)
    };
    project.sections = resource
        .sections
        .iter()
        .map(|s| EditorSection {
            name: s.name.clone(),
            pattern_index: pattern_index_for_id(&s.pattern_id),
            repeats: s.repeats.max(1),
            variation_pattern_index: s.variation_pattern_id.as_deref().map(pattern_index_for_id),
        })
        .collect();
    if project.sections.is_empty() {
        project.sections.push(EditorSection {
            name: "main".to_owned(),
            pattern_index: 0,
            repeats: 1,
            variation_pattern_index: None,
        });
    }

    project.name = resource.id.clone();
    project.loop_form = resource.loop_form;
    project.tempo_bpm = resource.tempo_bpm;
    project.ticks_per_beat = resource.ticks_per_beat;
    project.transitions = resource.transitions;
    project.step_ticks = if resource.ticks_per_beat < 24 {
        1
    } else {
        (resource.ticks_per_beat / 4).max(1)
    };
    project.active_track_count = channels.len().clamp(1, 8);
    project.current_pattern = 0;
    project.current_section = 0;
    project.clear_history();
    project
}

pub fn music_resource_to_project(
    resource: &MusicResource,
    catalog: &[PatchResource],
) -> Result<EditorProject, Vec<String>> {
    resource
        .validate(catalog)
        .map_err(|errors| format_resource_errors(&errors))?;
    Ok(music_to_project_inner(resource, catalog))
}

fn find_patch_entry<'a>(
    inline: &'a [PatchResource],
    catalog: &'a [PatchResource],
    patch_id: &str,
) -> Option<&'a PatchResource> {
    inline
        .iter()
        .find(|entry| entry.id == patch_id)
        .or_else(|| catalog.iter().find(|entry| entry.id == patch_id))
}

fn patch_id_for_slot(
    project: &EditorProject,
    p: usize,
    i: usize,
    inline_patches: &mut Vec<PatchResource>,
    custom_ids: &mut BTreeMap<usize, String>,
    catalog: &[PatchResource],
) -> String {
    let track = &project.tracks[i];
    let hint = project
        .pattern_patch_ids
        .get(p)
        .and_then(|row| row.get(i))
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| track.patch_id.clone());

    let track_patch_unchanged = !track.patch_id.is_empty()
        && find_patch_entry(inline_patches, catalog, &track.patch_id)
            .is_some_and(|entry| entry.patch == track.patch);
    if track_patch_unchanged && !hint.is_empty() {
        return hint;
    }

    if !hint.is_empty()
        && let Some(entry) = find_patch_entry(inline_patches, catalog, &hint)
        && entry.patch == track.patch
    {
        return hint;
    }
    if !track.patch_id.is_empty()
        && let Some(entry) = find_patch_entry(inline_patches, catalog, &track.patch_id)
        && entry.patch == track.patch
    {
        return track.patch_id.clone();
    }
    if let Some(entry) = inline_patches
        .iter()
        .chain(catalog.iter())
        .find(|entry| entry.patch == track.patch)
    {
        return entry.id.clone();
    }

    if let Some(existing) = custom_ids.get(&i) {
        if let Some(entry) = inline_patches.iter_mut().find(|e| &e.id == existing) {
            entry.patch = track.patch;
        }
        return existing.clone();
    }
    let base = format!("patch.editor_custom_{}", track.channel);
    let mut candidate = base.clone();
    let mut suffix = 2_u32;
    loop {
        let exists = inline_patches.iter().any(|e| e.id == candidate)
            || catalog.iter().any(|e| e.id == candidate);
        if !exists {
            break;
        }
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }
    let id = candidate;
    custom_ids.insert(i, id.clone());
    inline_patches.push(PatchResource::new(id.clone(), track.patch));
    id
}

fn unique_new_pattern_id(
    project: &EditorProject,
    index: usize,
    used: &mut BTreeSet<String>,
) -> String {
    let preferred = format!("pattern_{index}");
    if !used.contains(&preferred) && preferred.len() <= 128 {
        used.insert(preferred.clone());
        return preferred;
    }
    let _ = project;
    let mut n = 2_u32;
    loop {
        let candidate = format!("pattern_{index}_{n}");
        if !used.contains(&candidate) {
            used.insert(candidate.clone());
            return candidate;
        }
        n += 1;
    }
}

pub fn project_to_music_resource(
    project: &EditorProject,
    original: &MusicResource,
    catalog: &[PatchResource],
) -> Result<MusicResource, Vec<String>> {
    if project.tracks.is_empty() || project.patterns.is_empty() {
        return Err(vec![
            "editor project must have tracks and at least one pattern".to_owned(),
        ]);
    }
    let mut out = original.clone();
    out.tempo_bpm = project.tempo_bpm;
    out.ticks_per_beat = project.ticks_per_beat;
    out.loop_form = project.loop_form;
    out.transitions = project.transitions;

    let mut inline_patches = original.patches.clone();
    let mut custom_ids = BTreeMap::new();
    let mut new_patterns = Vec::new();
    let mut used_pattern_ids: BTreeSet<String> = BTreeSet::new();

    for (p, pattern) in project.patterns.iter().enumerate() {
        let base = original.patterns.get(p);
        let id = match base {
            Some(bp) if !bp.id.is_empty() && !used_pattern_ids.contains(&bp.id) => {
                used_pattern_ids.insert(bp.id.clone());
                bp.id.clone()
            }
            _ => unique_new_pattern_id(project, p, &mut used_pattern_ids),
        };
        let loop_ticks = pattern.loop_ticks.max(1);
        let markers = match base {
            Some(bp) if bp.loop_ticks == loop_ticks => bp.markers.clone(),
            Some(bp) => bp
                .markers
                .iter()
                .copied()
                .filter(|m| m.tick <= loop_ticks)
                .collect(),
            None => Vec::new(),
        };

        let mut tracks_out: Vec<MusicTrackResource> = Vec::new();
        let mut used_channels = BTreeSet::new();
        let orig_tracks: &[MusicTrackResource] = base.map(|bp| bp.tracks.as_slice()).unwrap_or(&[]);
        for orig_track in orig_tracks {
            if let Some(slot) = project
                .tracks
                .iter()
                .position(|t| t.channel == orig_track.channel)
            {
                let notes = pattern
                    .notes_by_track
                    .get(slot)
                    .cloned()
                    .unwrap_or_default();
                if notes.is_empty() {
                    continue;
                }
                let patch_id = patch_id_for_slot(
                    project,
                    p,
                    slot,
                    &mut inline_patches,
                    &mut custom_ids,
                    catalog,
                );
                used_channels.insert(orig_track.channel);
                tracks_out.push(MusicTrackResource {
                    channel: orig_track.channel,
                    patch_id,
                    notes,
                });
            }
        }
        for (slot, track) in project.tracks.iter().enumerate() {
            if slot >= project.active_track_count {
                break;
            }
            if used_channels.contains(&track.channel) {
                continue;
            }
            let notes = pattern
                .notes_by_track
                .get(slot)
                .cloned()
                .unwrap_or_default();
            if notes.is_empty() {
                continue;
            }
            let patch_id = patch_id_for_slot(
                project,
                p,
                slot,
                &mut inline_patches,
                &mut custom_ids,
                catalog,
            );
            used_channels.insert(track.channel);
            tracks_out.push(MusicTrackResource {
                channel: track.channel,
                patch_id,
                notes,
            });
        }

        new_patterns.push(MusicPatternResource {
            id,
            loop_ticks,
            tracks: tracks_out,
            markers,
        });
    }
    out.patterns = new_patterns;
    out.patches = inline_patches;

    let mut sections_out = Vec::with_capacity(project.sections.len());
    for section in &project.sections {
        let Some(pattern) = out.patterns.get(section.pattern_index) else {
            return Err(vec![format!(
                "section '{}' pattern_index {} out of bounds",
                section.name, section.pattern_index
            )]);
        };
        let variation = match section.variation_pattern_index {
            Some(vi) => match out.patterns.get(vi) {
                Some(vp) => Some(vp.id.clone()),
                None => {
                    return Err(vec![format!(
                        "section '{}' variation_pattern_index {vi} out of bounds",
                        section.name
                    )]);
                }
            },
            None => None,
        };
        sections_out.push(MusicSectionResource {
            name: section.name.clone(),
            pattern_id: pattern.id.clone(),
            repeats: section.repeats,
            variation_pattern_id: variation,
        });
    }
    out.sections = sections_out;

    out.validate(catalog)
        .map_err(|errors| format_resource_errors(&errors))?;
    Ok(out)
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "resource".to_owned());
    let pid = std::process::id();
    for _ in 0..32 {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_name = format!("{file_name}.tmp-{pid}-{n}");
        let tmp_path = match path.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir.join(tmp_name),
            _ => PathBuf::from(tmp_name),
        };
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&tmp_path);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(error);
        }
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate unique temporary file for atomic write",
    ))
}

#[derive(Debug)]
pub struct ResourceWorkspace {
    pub root: PathBuf,
    pub patch_catalog: Vec<PatchResource>,
    pub documents: Vec<ResourceDocument>,
    pub load_errors: Vec<String>,
    pub active_document: Option<usize>,
}

fn json_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().map(|ext| ext == "json").unwrap_or(false) {
                out.push(path);
            }
        }
    }
    out.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    out
}

impl ResourceWorkspace {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        if !root.exists() {
            return Err(format!("workspace root does not exist: {}", root.display()));
        }
        if !root.is_dir() {
            return Err(format!(
                "workspace root is not a directory: {}",
                root.display()
            ));
        }

        let mut patch_catalog = builtin_patch_resources().to_vec();
        let mut load_errors = Vec::new();
        let mut documents = Vec::new();

        for path in json_files_in(&root.join("patches")) {
            let file_name = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "patch.json".to_owned());
            let relative_path = PathBuf::from("patches").join(&file_name);
            let raw = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    load_errors.push(format!("{}: {error}", relative_path.display()));
                    continue;
                }
            };
            let text = match std::str::from_utf8(&raw) {
                Ok(text) => text,
                Err(error) => {
                    load_errors.push(format!("{}: {error}", relative_path.display()));
                    continue;
                }
            };
            let trailing_newline = text.ends_with('\n');
            let (parsed, validation_errors) =
                parse_resource_lenient(ResourceKind::Patch, text, &patch_catalog);
            match parsed {
                Ok(value) => {
                    let mut initial_errors = validation_errors;
                    if let ResourceValue::Patch(pr) = &value {
                        if initial_errors.is_empty() {
                            if patch_catalog.iter().any(|entry| entry.id == pr.id) {
                                initial_errors
                                    .push(format!("duplicate patch catalog ID '{}'", pr.id));
                                load_errors.push(format!(
                                    "{}: duplicate patch id '{}' conflicts with catalog",
                                    relative_path.display(),
                                    pr.id
                                ));
                            } else {
                                patch_catalog.push(pr.clone());
                            }
                        } else {
                            load_errors.push(format!(
                                "{}: patch validation errors: {}",
                                relative_path.display(),
                                initial_errors.join("; ")
                            ));
                        }
                    }
                    documents.push(ResourceDocument {
                        kind: ResourceKind::Patch,
                        relative_path,
                        path: path.clone(),
                        file_name,
                        saved: value.clone(),
                        original: value,
                        draft: None,
                        draft_build_error: None,
                        initial_validation_errors: initial_errors,
                        trailing_newline,
                        saved_bytes: raw,
                    });
                }
                Err(parse_error) => {
                    load_errors.push(format!("{}: {parse_error}", relative_path.display()));
                }
            }
        }

        if let Err(catalog_errors) = validate_patch_catalog(&patch_catalog) {
            for error in catalog_errors {
                load_errors.push(format!("patch_catalog: {error}"));
            }
        }

        for kind in [ResourceKind::Music, ResourceKind::Sfx] {
            for path in json_files_in(&root.join(kind.directory_name())) {
                let file_name = path
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "resource.json".to_owned());
                let relative_path = PathBuf::from(kind.directory_name()).join(&file_name);
                let raw = match fs::read(&path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        load_errors.push(format!("{}: {error}", relative_path.display()));
                        continue;
                    }
                };
                let text = match std::str::from_utf8(&raw) {
                    Ok(text) => text,
                    Err(error) => {
                        load_errors.push(format!("{}: {error}", relative_path.display()));
                        continue;
                    }
                };
                let trailing_newline = text.ends_with('\n');
                let (parsed, validation_errors) =
                    parse_resource_lenient(kind, text, &patch_catalog);
                match parsed {
                    Ok(value) => {
                        if !validation_errors.is_empty() {
                            load_errors.push(format!(
                                "{}: validation errors ({}): {}",
                                relative_path.display(),
                                validation_errors.len(),
                                validation_errors[0]
                            ));
                        }
                        documents.push(ResourceDocument {
                            kind,
                            relative_path,
                            path: path.clone(),
                            file_name,
                            saved: value.clone(),
                            original: value,
                            draft: None,
                            draft_build_error: None,
                            initial_validation_errors: validation_errors,
                            trailing_newline,
                            saved_bytes: raw,
                        });
                    }
                    Err(parse_error) => {
                        load_errors.push(format!("{}: {parse_error}", relative_path.display()));
                    }
                }
            }
        }

        documents.sort_by(|a, b| {
            a.kind
                .sort_rank()
                .cmp(&b.kind.sort_rank())
                .then_with(|| a.file_name.cmp(&b.file_name))
        });

        Ok(Self {
            root,
            patch_catalog,
            documents,
            load_errors,
            active_document: None,
        })
    }

    pub fn document_count(&self) -> usize {
        self.documents.len()
    }

    pub fn document(&self, index: usize) -> Option<&ResourceDocument> {
        self.documents.get(index)
    }

    pub fn document_id(&self, index: usize) -> Option<&str> {
        self.documents.get(index).map(ResourceDocument::id)
    }

    pub fn document_is_dirty(&self, index: usize) -> bool {
        self.documents
            .get(index)
            .is_some_and(ResourceDocument::is_dirty)
    }

    pub fn is_dirty(&self, doc_index: usize, current: Option<&ResourceValue>) -> bool {
        let Some(doc) = self.documents.get(doc_index) else {
            return false;
        };
        match current {
            Some(value) => *value != doc.saved,
            None => doc.is_dirty(),
        }
    }

    pub fn document_validation_errors(
        &self,
        doc_index: usize,
        current: Option<&ResourceValue>,
    ) -> Vec<String> {
        let Some(doc) = self.documents.get(doc_index) else {
            return vec![format!("document index {doc_index} out of bounds")];
        };
        if let Some(value) = current {
            return validate_resource_value(value, &self.patch_catalog);
        }
        let mut errors = doc.draft_build_error.clone().unwrap_or_default();
        let model = doc.draft.as_ref().unwrap_or(&doc.saved);
        for error in validate_resource_value(model, &self.patch_catalog) {
            if !errors.contains(&error) {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            for error in &doc.initial_validation_errors {
                if !errors.contains(error) {
                    errors.push(error.clone());
                }
            }
        }
        errors
    }

    fn build_value_from_state(
        &self,
        doc_index: usize,
        state: &EditorState,
    ) -> Result<ResourceValue, Vec<String>> {
        let doc = self
            .documents
            .get(doc_index)
            .ok_or_else(|| vec![format!("document index {doc_index} out of bounds")])?;
        match doc.kind {
            ResourceKind::Music => {
                let original = match &doc.original {
                    ResourceValue::Music(m) => m,
                    _ => return Err(vec!["music document base mismatch".to_owned()]),
                };
                project_to_music_resource(&state.project, original, &self.patch_catalog)
                    .map(ResourceValue::Music)
            }
            ResourceKind::Sfx => {
                let mut resource = state.sfx.resource.clone();
                resource.id = doc.id().to_owned();
                let value = ResourceValue::Sfx(resource);
                let errors = validate_resource_value(&value, &self.patch_catalog);
                if errors.is_empty() {
                    Ok(value)
                } else {
                    Err(errors)
                }
            }
            ResourceKind::Patch => {
                let value =
                    ResourceValue::Patch(PatchResource::new(doc.id(), state.inspector.patch));
                let errors = validate_resource_value(&value, &self.patch_catalog);
                if errors.is_empty() {
                    Ok(value)
                } else {
                    Err(errors)
                }
            }
        }
    }

    pub fn sync_active_from_editor(&mut self, state: &EditorState) {
        let Some(index) = self.active_document else {
            return;
        };
        if index >= self.documents.len() {
            return;
        }
        let kind = self.documents[index].kind;
        match kind {
            ResourceKind::Music => {
                let built = self.build_value_from_state(index, state);
                let doc = &mut self.documents[index];
                match built {
                    Ok(value) => {
                        doc.draft = if value != doc.saved {
                            Some(value)
                        } else {
                            None
                        };
                        doc.draft_build_error = None;
                    }
                    Err(errors) => {
                        doc.draft = None;
                        doc.draft_build_error = Some(errors);
                    }
                }
            }
            ResourceKind::Sfx | ResourceKind::Patch => {
                let raw = match kind {
                    ResourceKind::Sfx => {
                        let mut resource = state.sfx.resource.clone();
                        resource.id = self.documents[index].id().to_owned();
                        ResourceValue::Sfx(resource)
                    }
                    _ => ResourceValue::Patch(PatchResource::new(
                        self.documents[index].id(),
                        state.inspector.patch,
                    )),
                };
                let errors = validate_resource_value(&raw, &self.patch_catalog);
                let doc = &mut self.documents[index];
                doc.draft = if raw != doc.saved { Some(raw) } else { None };
                doc.draft_build_error = if errors.is_empty() {
                    None
                } else {
                    Some(errors)
                };
            }
        }
    }

    fn load_value_into_state(
        &self,
        kind: ResourceKind,
        value: &ResourceValue,
        doc_id: &str,
        state: &mut EditorState,
    ) -> Result<(), Vec<String>> {
        match (kind, value) {
            (ResourceKind::Music, ResourceValue::Music(music)) => {
                let project = music_to_project_inner(music, &self.patch_catalog);
                state.project = project;
                state.project.clear_history();
                state.panel = EditorPanel::Sequencer;
                state.sequencer_focus = SequencerFocus::Params;
                state.tempo_bpm = state.project.tempo_bpm;
                state.track_count = state.project.active_track_count;
                state.cursor_track = state.cursor_track.min(state.project.tracks.len() - 1);
                let loop_ticks = state.project.current_pattern_ref().loop_ticks.max(1);
                if state.cursor_tick >= loop_ticks {
                    state.cursor_tick = 0;
                }
                state.selected_note = state
                    .project
                    .find_note_at(state.cursor_track, state.cursor_tick);
            }
            (ResourceKind::Sfx, ResourceValue::Sfx(resource)) => {
                state.sfx.catalog = self.patch_catalog.clone();
                state.sfx.resource = resource.clone();
                state.sfx.sync_patch_catalog_index();
                state.sfx.draft_envelope = resource.envelope.unwrap_or_default();
                state.panel = EditorPanel::SfxVoices;
                state.sequencer_focus = SequencerFocus::Params;
            }
            (ResourceKind::Patch, ResourceValue::Patch(resource)) => {
                let mut inspector: PatchInspector = state.inspector.clone();
                inspector.patch = resource.patch;
                inspector.current_patch_id = doc_id.to_owned();
                inspector.refresh_curves();
                state.inspector = inspector;
                state.panel = EditorPanel::Patches;
                state.sequencer_focus = SequencerFocus::Params;
                state.sync_fields_from_inspector();
            }
            _ => return Err(vec!["document kind does not match value".to_owned()]),
        }
        let max_row = state.row_count().saturating_sub(1);
        state.selected_row = state.selected_row.min(max_row);
        Ok(())
    }

    pub fn load_document_into_editor(
        &mut self,
        doc_index: usize,
        state: &mut EditorState,
    ) -> Result<(), Vec<String>> {
        if doc_index >= self.documents.len() {
            return Err(vec![format!("document index {doc_index} out of bounds")]);
        }
        if self.active_document == Some(doc_index) {
            return Ok(());
        }
        self.sync_active_from_editor(state);
        let (kind, value, doc_id) = {
            let doc = &self.documents[doc_index];
            (
                doc.kind,
                doc.draft.clone().unwrap_or_else(|| doc.saved.clone()),
                doc.id().to_owned(),
            )
        };
        self.load_value_into_state(kind, &value, &doc_id, state)?;
        self.active_document = Some(doc_index);
        Ok(())
    }

    pub fn open_document(
        &mut self,
        doc_index: usize,
        state: &mut EditorState,
    ) -> Result<(), Vec<String>> {
        self.load_document_into_editor(doc_index, state)
    }

    pub fn save_document(
        &mut self,
        doc_index: usize,
        state: &mut EditorState,
    ) -> Result<PathBuf, Vec<String>> {
        if doc_index >= self.documents.len() {
            return Err(vec![format!("document index {doc_index} out of bounds")]);
        }
        self.sync_active_from_editor(state);
        let value = self.build_value_from_state(doc_index, state)?;
        let errors = validate_resource_value(&value, &self.patch_catalog);
        if !errors.is_empty() {
            return Err(errors);
        }

        let (path, unchanged) = {
            let doc = &self.documents[doc_index];
            (doc.path.clone(), value == doc.saved)
        };
        if unchanged {
            let doc = &mut self.documents[doc_index];
            doc.draft = None;
            doc.draft_build_error = None;
            return Ok(path);
        }

        let trailing_newline = self.documents[doc_index].trailing_newline;
        let text =
            resource_to_pretty_json(&value, trailing_newline).map_err(|error| vec![error])?;
        let bytes = text.into_bytes();
        atomic_write_bytes(&path, &bytes)
            .map_err(|error| vec![format!("failed to write {}: {error}", path.display())])?;

        {
            let doc = &mut self.documents[doc_index];
            doc.saved = value.clone();
            doc.saved_bytes = bytes;
            doc.draft = None;
            doc.draft_build_error = None;
            doc.initial_validation_errors.clear();
        }

        if let ResourceValue::Patch(pr) = &value {
            let is_builtin = builtin_patch_resources()
                .iter()
                .any(|builtin| builtin.id == pr.id);
            if !is_builtin {
                if let Some(existing) = self
                    .patch_catalog
                    .iter_mut()
                    .find(|entry| entry.id == pr.id)
                {
                    *existing = pr.clone();
                } else {
                    self.patch_catalog.push(pr.clone());
                }
            }
        }

        Ok(path)
    }

    pub fn revert_document(
        &mut self,
        doc_index: usize,
        state: &mut EditorState,
    ) -> Result<(), Vec<String>> {
        if doc_index >= self.documents.len() {
            return Err(vec![format!("document index {doc_index} out of bounds")]);
        }
        let (kind, saved, doc_id) = {
            let doc = &mut self.documents[doc_index];
            doc.draft = None;
            doc.draft_build_error = None;
            (doc.kind, doc.saved.clone(), doc.id().to_owned())
        };
        if self.active_document == Some(doc_index) {
            self.load_value_into_state(kind, &saved, &doc_id, state)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use syringa_p::audio::Note;

    struct TempGuard(PathBuf);

    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_temp_dir(tag: &str) -> TempGuard {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("ed_res_test_{}_{}_{tag}", std::process::id(), n));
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
        assert_eq!(
            matches.len(),
            1,
            "expected exactly one content-bearing sibling crate"
        );
        matches.remove(0)
    }

    fn engine_patches_dir() -> PathBuf {
        fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../syringa-p/assets/patches"))
            .unwrap()
    }

    fn json_paths(dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = fs::read_dir(dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok().map(|x| x.path()))
                    .filter(|p| p.is_file() && p.extension().map(|e| e == "json").unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    fn base_catalog() -> Vec<PatchResource> {
        builtin_patch_resources().to_vec()
    }

    #[test]
    fn all_real_files_roundtrip_byte_identical_and_atomic_copy_parses_equal() {
        let content = game_content_dir();
        let music_files = json_paths(&content.join("music"));
        let sfx_files = json_paths(&content.join("sfx"));
        let game_patch_dir = content.join("patches");
        let game_patch_files = if game_patch_dir.is_dir() {
            json_paths(&game_patch_dir)
        } else {
            Vec::new()
        };
        let engine_patch_files = json_paths(&engine_patches_dir());

        assert_eq!(music_files.len(), 8, "expected 8 music files");
        assert_eq!(sfx_files.len(), 19, "expected 19 sfx files");
        assert_eq!(
            engine_patch_files.len(),
            14,
            "expected 14 engine patch files"
        );

        let catalog = base_catalog();
        let guard = make_temp_dir("bytecopy");
        let mut verified = 0_usize;
        let groups = [
            (ResourceKind::Music, &music_files),
            (ResourceKind::Sfx, &sfx_files),
            (ResourceKind::Patch, &game_patch_files),
            (ResourceKind::Patch, &engine_patch_files),
        ];
        for (kind, files) in groups {
            for path in files {
                let raw = fs::read(path).unwrap();
                let text = std::str::from_utf8(&raw).unwrap();
                assert!(
                    text.ends_with('\n'),
                    "{} must end with newline",
                    path.display()
                );
                let value = parse_resource_text(kind, text, &catalog).unwrap_or_else(|errs| {
                    panic!("strict parse failed for {}: {:?}", path.display(), errs)
                });
                assert!(
                    validate_resource_value(&value, &catalog).is_empty(),
                    "validation failed for {}",
                    path.display()
                );
                let expected_id = value.id().to_owned();
                let pretty = resource_to_pretty_json(&value, true).unwrap();
                assert_eq!(
                    pretty.as_bytes(),
                    &raw[..],
                    "byte mismatch for {} (len {} vs {})",
                    path.display(),
                    pretty.len(),
                    raw.len()
                );

                let dst = guard
                    .0
                    .join(kind.directory_name())
                    .join(path.file_name().unwrap());
                atomic_write_bytes(&dst, &raw).unwrap();
                let reread = fs::read(&dst).unwrap();
                assert_eq!(reread, raw);
                let reparsed =
                    parse_resource_text(kind, std::str::from_utf8(&reread).unwrap(), &catalog)
                        .unwrap();
                assert_eq!(reparsed, value, "model equality after atomic write");
                assert_eq!(reparsed.id(), expected_id);
                verified += 1;
            }
        }
        assert_eq!(verified, 8 + 19 + game_patch_files.len() + 14);
        let no_tmp = json_paths(&guard.0);
        assert!(no_tmp.is_empty());
        println!(
            "BYTE_IDENTICAL_VERIFIED total={} music={} sfx={} game_patches={} engine_patches={}",
            verified,
            music_files.len(),
            sfx_files.len(),
            game_patch_files.len(),
            engine_patch_files.len()
        );
    }

    #[test]
    fn music_editor_project_roundtrip_is_lossless_for_all_8_files() {
        let content = game_content_dir();
        let files = json_paths(&content.join("music"));
        assert_eq!(files.len(), 8);
        let catalog = base_catalog();
        let mut checked = 0;
        let mut saw_three_track_tpb4 = false;
        let mut saw_eight_track_tpb24 = false;
        for path in &files {
            let raw = fs::read(path).unwrap();
            let text = std::str::from_utf8(&raw).unwrap();
            let r = match parse_resource_text(ResourceKind::Music, text, &catalog).unwrap() {
                ResourceValue::Music(m) => m,
                _ => unreachable!(),
            };
            let project = music_resource_to_project(&r, &catalog).unwrap();
            assert_eq!(project.tracks.len(), 8);
            assert_eq!(project.patterns.len(), r.patterns.len());
            let _song_form = project.build_song_form(true);
            assert!(
                _song_form.is_ok(),
                "build_song_form failed for {}",
                path.display()
            );

            let out = project_to_music_resource(&project, &r, &catalog).unwrap();
            assert_eq!(
                out,
                r,
                "structural roundtrip mismatch for {}",
                path.display()
            );
            assert_eq!(
                serde_json::to_string_pretty(&out).unwrap(),
                serde_json::to_string_pretty(&r).unwrap()
            );
            let out_bytes = resource_to_pretty_json(&ResourceValue::Music(out), true).unwrap();
            assert_eq!(
                out_bytes.as_bytes(),
                &raw[..],
                "byte roundtrip {}",
                path.display()
            );

            if r.patterns[0].tracks.len() == 3 {
                saw_three_track_tpb4 = true;
                assert_eq!(r.ticks_per_beat, 4);
                assert_eq!(project.tracks[0].channel, 0);
                assert_eq!(project.tracks[1].channel, 1);
                assert_eq!(project.tracks[2].channel, 2);
            }
            if r.patterns.len() == 7 && r.ticks_per_beat == 24 {
                saw_eight_track_tpb24 = true;
            }
            checked += 1;
        }
        assert_eq!(checked, 8);
        assert!(saw_three_track_tpb4 && saw_eight_track_tpb24);
    }

    #[test]
    fn synthetic_music_tpb4_markers_inline_patches_variation_and_note_edits() {
        let mut custom_patch = FmPreset::Bell.patch();
        custom_patch.master_level = 0.55;
        let inline = PatchResource::new("patch.inline_custom", custom_patch);

        let n1 = Note {
            start_tick: 1,
            duration_ticks: 3,
            frequency: 220.0,
            velocity: 0.7,
        };
        let n2 = Note {
            start_tick: 2,
            duration_ticks: 5,
            frequency: 330.0,
            velocity: 0.6,
        };
        let n3 = Note {
            start_tick: 1,
            duration_ticks: 4,
            frequency: 440.0,
            velocity: 0.8,
        };
        let resource = MusicResource {
            schema_version: 1,
            id: "music.synthetic_unit".to_owned(),
            tempo_bpm: 132.0,
            ticks_per_beat: 4,
            polyphony: 6,
            patterns: vec![
                MusicPatternResource {
                    id: "pat_a".to_owned(),
                    loop_ticks: 16,
                    tracks: vec![
                        MusicTrackResource {
                            channel: 5,
                            patch_id: "patch.inline_custom".to_owned(),
                            notes: vec![n1, n2],
                        },
                        MusicTrackResource {
                            channel: 3,
                            patch_id: "patch.bass".to_owned(),
                            notes: vec![n3],
                        },
                    ],
                    markers: vec![syringa_p::audio::resources::MusicMarker { tick: 4, value: 42 }],
                },
                MusicPatternResource {
                    id: "pat_b".to_owned(),
                    loop_ticks: 16,
                    tracks: vec![MusicTrackResource {
                        channel: 3,
                        patch_id: "patch.reed".to_owned(),
                        notes: vec![Note {
                            start_tick: 0,
                            duration_ticks: 4,
                            frequency: 180.0,
                            velocity: 0.9,
                        }],
                    }],
                    markers: vec![],
                },
            ],
            sections: vec![MusicSectionResource {
                name: "Intro".to_owned(),
                pattern_id: "pat_a".to_owned(),
                repeats: 2,
                variation_pattern_id: Some("pat_b".to_owned()),
            }],
            loop_form: true,
            transitions: syringa_p::audio::resources::MusicTransitionsResource::default(),
            effects: Default::default(),
            patches: vec![inline.clone()],
        };
        let catalog = base_catalog();
        resource.validate(&catalog).unwrap();

        let mut project = music_resource_to_project(&resource, &catalog).unwrap();
        assert_eq!(project.tracks[0].channel, 3);
        assert_eq!(project.tracks[1].channel, 5);
        assert_eq!(project.tracks[1].patch_id, "patch.inline_custom");
        assert_eq!(project.tracks[1].lanes, 8);
        assert_eq!(project.ticks_per_beat, 4);
        assert_eq!(project.step_ticks, 1);
        let out0 = project_to_music_resource(&project, &resource, &catalog).unwrap();
        assert_eq!(
            out0, resource,
            "synthetic lossless roundtrip with per-pattern patch_id and inline patch"
        );

        let orig_id = resource.id.clone();
        let orig_markers = resource.patterns[0].markers.clone();
        let orig_effects = resource.effects;
        let orig_patches = resource.patches.clone();
        let untouched_slot1_notes = project.patterns[0].notes_by_track[1].clone();

        // Edit note duration on slot 0 (channel 3) in pattern 0.
        let cur_dur = project.patterns[0].notes_by_track[0][0].duration_ticks;
        assert!(project.set_note_duration(0, 0, cur_dur + 1));
        let out1 = project_to_music_resource(&project, &resource, &catalog).unwrap();
        assert_eq!(out1.id, orig_id);
        assert_eq!(out1.patterns[0].markers, orig_markers);
        assert_eq!(out1.effects, orig_effects);
        assert_eq!(out1.patches, orig_patches);
        let ch3_out = out1.patterns[0]
            .tracks
            .iter()
            .find(|t| t.channel == 3)
            .expect("channel 3 track present");
        assert_eq!(ch3_out.notes[0].duration_ticks, cur_dur + 1);
        assert_eq!(out1.patterns[1].tracks.len(), 1);
        // Channel 3 in pattern 1 kept its own patch.reed id from pattern_patch_ids.
        assert_eq!(out1.patterns[1].tracks[0].patch_id, "patch.reed");
        assert_eq!(project.patterns[0].notes_by_track[1], untouched_slot1_notes);
        out1.validate(&catalog).unwrap();

        // Remove all notes from channel 3 track in pattern 0 -> omitted from out tracks.
        while !project.patterns[0].notes_by_track[0].is_empty() {
            assert!(project.remove_note(0, 0));
        }
        let out2 = project_to_music_resource(&project, &resource, &catalog).unwrap();
        assert_eq!(out2.patterns[0].tracks.len(), 1);
        assert!(
            out2.patterns[0]
                .tracks
                .iter()
                .all(|t| t.channel != 3 && !t.notes.is_empty())
        );
        out2.validate(&catalog).unwrap();
    }

    #[test]
    fn custom_track_patch_embeds_inline_and_preset_maps_to_catalog_id() {
        let content = game_content_dir();
        let path = content.join("music/level1.json");
        let catalog = base_catalog();
        let r = match parse_resource_text(
            ResourceKind::Music,
            &fs::read_to_string(path).unwrap(),
            &catalog,
        )
        .unwrap()
        {
            ResourceValue::Music(m) => m,
            _ => unreachable!(),
        };
        let mut project = music_resource_to_project(&r, &catalog).unwrap();
        let mut custom = FmPatch::simple();
        custom.master_level = 0.42;
        assert!(project.set_track_patch(0, custom));
        assert!(project.set_track_preset(1, FmPreset::Reed));
        let out = project_to_music_resource(&project, &r, &catalog).unwrap();
        out.validate(&catalog).unwrap();
        assert!(
            out.patches.iter().any(|p| p.patch == custom),
            "custom patch embedded inline"
        );
        let custom_inline = out.patches.iter().find(|p| p.patch == custom).unwrap();
        assert!(
            out.patterns
                .iter()
                .flat_map(|p| p.tracks.iter())
                .any(|t| t.channel == project.tracks[0].channel && t.patch_id == custom_inline.id)
        );
        // Untouched track patch_ids preserved.
        let ch2 = project.tracks[2].channel;
        let orig_ch2_pids: Vec<&str> = r
            .patterns
            .iter()
            .flat_map(|p| p.tracks.iter())
            .filter(|t| t.channel == ch2)
            .map(|t| t.patch_id.as_str())
            .collect();
        for pat in &out.patterns {
            for t in &pat.tracks {
                if t.channel == ch2 {
                    assert!(orig_ch2_pids.contains(&t.patch_id.as_str()));
                }
            }
        }
        // Preset change on track 1 mapped to catalog patch.reed.
        assert!(
            out.patterns
                .iter()
                .flat_map(|p| p.tracks.iter())
                .any(|t| t.channel == project.tracks[1].channel && t.patch_id == "patch.reed")
        );
    }

    fn copy_real_to_dir(src: &Path, dst_dir: &Path, name: &str) -> PathBuf {
        fs::create_dir_all(dst_dir).unwrap();
        let dst = dst_dir.join(name);
        fs::write(&dst, fs::read(src).unwrap()).unwrap();
        dst
    }

    fn assert_no_tmp_files(dir: &Path) {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                assert!(
                    !e.file_name().to_string_lossy().contains(".tmp-"),
                    "leftover temp file {:?}",
                    e.path()
                );
            }
        }
    }

    #[test]
    fn workspace_open_sort_atomic_save_compact_preserved_and_no_tmp_left() {
        let content = game_content_dir();
        let guard = make_temp_dir("ws_save");
        let root = &guard.0;
        let sfx_src = json_paths(&content.join("sfx")).remove(0);
        copy_real_to_dir(&sfx_src, &root.join("sfx"), "a_copy.json");
        let music_src = content.join("music/level1.json");
        copy_real_to_dir(&music_src, &root.join("music"), "level1.json");

        // Compact (non-pretty) SFX file to verify unchanged save skips disk write.
        let sfx_text = fs::read_to_string(&sfx_src).unwrap();
        let sfx_val = parse_resource_text(ResourceKind::Sfx, &sfx_text, &base_catalog()).unwrap();
        let compact = serde_json::to_string(match &sfx_val {
            ResourceValue::Sfx(s) => s,
            _ => unreachable!(),
        })
        .unwrap();
        fs::write(root.join("sfx/compact.json"), compact.as_bytes()).unwrap();

        let mut ws = ResourceWorkspace::open(root).unwrap();
        assert_eq!(ws.document_count(), 3);
        assert_eq!(ws.documents[0].kind, ResourceKind::Music);
        assert_eq!(ws.documents[1].kind, ResourceKind::Sfx);
        assert_eq!(ws.documents[1].file_name, "a_copy.json");
        assert_eq!(ws.documents[2].file_name, "compact.json");
        assert_eq!(ws.active_document, None);
        for i in 0..ws.document_count() {
            assert!(!ws.is_dirty(i, None));
        }

        let compact_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "compact.json")
            .unwrap();
        let compact_path = ws.documents[compact_idx].path.clone();
        let mtime_before = fs::metadata(&compact_path).unwrap().modified().unwrap();

        let mut app_state = EditorState::default();
        ws.load_document_into_editor(compact_idx, &mut app_state)
            .unwrap();
        assert_eq!(ws.active_document, Some(compact_idx));
        ws.save_document(compact_idx, &mut app_state).unwrap();
        assert_eq!(
            fs::read(&compact_path).unwrap(),
            compact.as_bytes(),
            "compact formatting overwritten on no-op save"
        );
        assert_eq!(
            fs::metadata(&compact_path).unwrap().modified().unwrap(),
            mtime_before,
            "mtime changed on no-op save"
        );

        // Edit frequency, save twice (overwrite existing on Windows), verify canonical pretty format.
        let orig_id = app_state.sfx.resource.id.clone();
        app_state.sfx.resource.frequency = 777.0;
        ws.sync_active_from_editor(&app_state);
        assert!(ws.is_dirty(compact_idx, None));
        let saved_path = ws.save_document(compact_idx, &mut app_state).unwrap();
        assert_eq!(saved_path, compact_path);
        assert!(!ws.is_dirty(compact_idx, None));
        assert_eq!(app_state.sfx.resource.frequency, 777.0);

        let disk_bytes = fs::read(&compact_path).unwrap();
        let mut expected_model = match sfx_val {
            ResourceValue::Sfx(mut s) => {
                s.frequency = 777.0;
                s
            }
            _ => unreachable!(),
        };
        expected_model.id = orig_id.clone();
        assert_eq!(
            disk_bytes,
            serde_json::to_string_pretty(&expected_model)
                .unwrap()
                .as_bytes()
        );
        assert_eq!(expected_model.id, orig_id);
        assert_no_tmp_files(&root.join("sfx"));

        // Second overwrite with another field.
        app_state.sfx.resource.volume = 0.5;
        ws.save_document(compact_idx, &mut app_state).unwrap();
        let second = parse_resource_text(
            ResourceKind::Sfx,
            &fs::read_to_string(&compact_path).unwrap(),
            &ws.patch_catalog,
        )
        .unwrap();
        assert_eq!(second.id(), orig_id);
        assert_no_tmp_files(&root.join("sfx"));

        // Direct atomic_write_bytes overwrite twice.
        let atomic_target = root.join("direct_test.json");
        atomic_write_bytes(&atomic_target, b"first").unwrap();
        atomic_write_bytes(&atomic_target, b"second-longer").unwrap();
        assert_eq!(fs::read(&atomic_target).unwrap(), b"second-longer");
        assert_no_tmp_files(root);
    }

    #[test]
    fn revert_restores_last_saved_for_sfx_music_and_patch() {
        let content = game_content_dir();
        let guard = make_temp_dir("ws_revert");
        let root = &guard.0;
        let sfx_src = json_paths(&content.join("sfx")).remove(0);
        let music_src = content.join("music/boss_signal.json");
        copy_real_to_dir(&sfx_src, &root.join("sfx"), "sfx_a.json");
        copy_real_to_dir(&music_src, &root.join("music"), "music_a.json");
        let eng_patches = engine_patches_dir();
        let patch_src = json_paths(&eng_patches).remove(0);
        copy_real_to_dir(&patch_src, &root.join("patches"), "custom_copy.json");

        let mut ws = ResourceWorkspace::open(root).unwrap();
        let sfx_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "sfx_a.json")
            .unwrap();
        let mus_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "music_a.json")
            .unwrap();
        let pat_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "custom_copy.json")
            .unwrap();
        let mut state = EditorState::default();

        // SFX revert to last saved.
        ws.load_document_into_editor(sfx_idx, &mut state).unwrap();
        let saved_orig = state.sfx.resource.clone();
        let sfx_disk_before = fs::read(&ws.documents[sfx_idx].path).unwrap();
        state.sfx.resource.frequency += 123.0;
        state.sfx.resource.volume = 0.3;
        ws.sync_active_from_editor(&state);
        assert!(ws.is_dirty(sfx_idx, None));
        ws.revert_document(sfx_idx, &mut state).unwrap();
        assert_eq!(state.sfx.resource, saved_orig);
        assert!(!ws.is_dirty(sfx_idx, None));
        assert_eq!(
            fs::read(&ws.documents[sfx_idx].path).unwrap(),
            sfx_disk_before
        );

        state.sfx.resource.frequency += 50.0;
        ws.save_document(sfx_idx, &mut state).unwrap();
        let last_saved_freq = state.sfx.resource.frequency;
        state.sfx.resource.frequency += 99.0;
        ws.revert_document(sfx_idx, &mut state).unwrap();
        assert!((state.sfx.resource.frequency - last_saved_freq).abs() < 1e-5);

        // Music revert resets undo history and restores saved music model.
        ws.load_document_into_editor(mus_idx, &mut state).unwrap();
        let saved_music_model = match &ws.documents[mus_idx].saved {
            ResourceValue::Music(m) => m.clone(),
            _ => unreachable!(),
        };
        let music_disk_before = fs::read(&ws.documents[mus_idx].path).unwrap();
        assert!(state.project.set_tempo_bpm(state.project.tempo_bpm + 10.0));
        assert!(state.project.can_undo());
        ws.sync_active_from_editor(&state);
        assert!(ws.is_dirty(mus_idx, None));
        ws.revert_document(mus_idx, &mut state).unwrap();
        assert!(!state.project.can_undo());
        assert!(!ws.is_dirty(mus_idx, None));
        assert_eq!(
            fs::read(&ws.documents[mus_idx].path).unwrap(),
            music_disk_before
        );
        let rebuilt =
            project_to_music_resource(&state.project, &saved_music_model, &ws.patch_catalog)
                .unwrap();
        assert_eq!(rebuilt, saved_music_model);

        // Patch revert.
        ws.load_document_into_editor(pat_idx, &mut state).unwrap();
        let saved_patch = state.inspector.patch;
        state.inspector.patch.master_level = 0.11;
        ws.sync_active_from_editor(&state);
        assert!(ws.is_dirty(pat_idx, None));
        ws.revert_document(pat_idx, &mut state).unwrap();
        assert_eq!(state.inspector.patch, saved_patch);
        assert!(!ws.is_dirty(pat_idx, None));
    }

    #[test]
    fn invalid_documents_validation_errors_and_no_overwrite_and_draft_isolation() {
        let content = game_content_dir();
        let guard = make_temp_dir("ws_invalid");
        let root = &guard.0;
        let sfx_files = json_paths(&content.join("sfx"));
        let src_a = &sfx_files[0];
        copy_real_to_dir(src_a, &root.join("sfx"), "a.json");
        copy_real_to_dir(&sfx_files[1], &root.join("sfx"), "b.json");
        fs::write(root.join("sfx/broken.json"), b"{ this is not json").unwrap();
        // Semantically invalid but serde-parseable SFX.
        let bad_text = fs::read_to_string(src_a).unwrap();
        let mut bad_val =
            match parse_resource_text(ResourceKind::Sfx, &bad_text, &base_catalog()).unwrap() {
                ResourceValue::Sfx(s) => s,
                _ => unreachable!(),
            };
        bad_val.frequency = -5.0;
        fs::write(
            root.join("sfx/invalid_semantic.json"),
            serde_json::to_string_pretty(&bad_val).unwrap() + "\n",
        )
        .unwrap();

        assert!(ResourceWorkspace::open(root.join("does_not_exist_xyz")).is_err());

        let mut ws = ResourceWorkspace::open(root).unwrap();
        assert!(
            !ws.load_errors.is_empty(),
            "expected load_errors for broken JSON"
        );
        assert_eq!(
            ws.document_count(),
            3,
            "a.json + b.json + invalid_semantic.json kept; broken.json skipped"
        );
        let sem_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "invalid_semantic.json")
            .unwrap();
        assert!(
            ws.documents[sem_idx]
                .initial_validation_errors
                .iter()
                .any(|s| s.contains("frequency"))
        );
        assert!(!ws.document_validation_errors(sem_idx, None).is_empty());

        let mut state = EditorState::default();
        // Open semantic-invalid SFX leniently into editor -> editor shows invalid freq, save blocked.
        ws.load_document_into_editor(sem_idx, &mut state).unwrap();
        assert_eq!(state.sfx.resource.frequency, -5.0);
        assert_eq!(state.panel, EditorPanel::SfxVoices);
        let disk_sem_before = fs::read(&ws.documents[sem_idx].path).unwrap();
        assert!(ws.save_document(sem_idx, &mut state).is_err());
        assert_eq!(
            fs::read(&ws.documents[sem_idx].path).unwrap(),
            disk_sem_before
        );

        // Fix via editor model and save succeeds.
        state.sfx.resource.frequency = 440.0;
        ws.save_document(sem_idx, &mut state).unwrap();
        assert!(
            parse_resource_text(
                ResourceKind::Sfx,
                &fs::read_to_string(&ws.documents[sem_idx].path).unwrap(),
                &ws.patch_catalog
            )
            .is_ok()
        );

        // Invalid frequency / duration / patch master / music tempo block save without touching bytes.
        let a_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "a.json")
            .unwrap();
        ws.load_document_into_editor(a_idx, &mut state).unwrap();
        let disk_a_before = fs::read(&ws.documents[a_idx].path).unwrap();
        state.sfx.resource.frequency = -50.0;
        state.sfx.resource.duration_ticks = 0;
        ws.sync_active_from_editor(&state);
        assert!(ws.is_dirty(a_idx, None));
        assert!(!ws.document_validation_errors(a_idx, None).is_empty());
        let errs = ws.save_document(a_idx, &mut state).unwrap_err();
        assert!(!errs.is_empty());
        assert_eq!(fs::read(&ws.documents[a_idx].path).unwrap(), disk_a_before);

        // Draft isolation across switching documents A and B.
        let b_idx = ws
            .documents
            .iter()
            .position(|d| d.file_name == "b.json")
            .unwrap();
        // Fix A frequency first to a custom valid value and keep unsaved.
        state.sfx.resource.frequency = 515.0;
        state.sfx.resource.duration_ticks = 10;
        ws.sync_active_from_editor(&state);
        ws.load_document_into_editor(b_idx, &mut state).unwrap();
        assert_eq!(state.sfx.resource.id, ws.documents[b_idx].id());
        assert!(
            ws.is_dirty(a_idx, None),
            "A draft must stay dirty after switching to B"
        );
        state.sfx.resource.frequency = 615.0;
        ws.sync_active_from_editor(&state);
        ws.load_document_into_editor(a_idx, &mut state).unwrap();
        assert!(
            (state.sfx.resource.frequency - 515.0).abs() < 1e-5,
            "A draft not restored on return"
        );
        ws.revert_document(a_idx, &mut state).unwrap();
        assert!(!ws.is_dirty(a_idx, None));
        assert!(ws.is_dirty(b_idx, None), "B draft still independent");

        // Patch master_level validation error blocks save.
        // Create a Patch workspace separately for clean id.
        let pg = make_temp_dir("patch_only");
        let patch_src = json_paths(&engine_patches_dir()).remove(0);
        copy_real_to_dir(&patch_src, &pg.0.join("patches"), "p.json");
        let mut pws = ResourceWorkspace::open(&pg.0).unwrap();
        pws.load_document_into_editor(0, &mut state).unwrap();
        let pdisk = fs::read(&pws.documents[0].path).unwrap();
        state.inspector.patch.master_level = 5.0;
        assert!(pws.save_document(0, &mut state).is_err());
        assert_eq!(fs::read(&pws.documents[0].path).unwrap(), pdisk);

        // Music tempo invalid blocks save without touching disk.
        let mg = make_temp_dir("music_only");
        copy_real_to_dir(
            &content.join("music/level1.json"),
            &mg.0.join("music"),
            "level1.json",
        );
        let mut mws = ResourceWorkspace::open(&mg.0).unwrap();
        mws.load_document_into_editor(0, &mut state).unwrap();
        let mdisk = fs::read(&mws.documents[0].path).unwrap();
        state.project.tempo_bpm = -10.0;
        mws.sync_active_from_editor(&state);
        assert!(mws.is_dirty(0, None));
        assert!(mws.save_document(0, &mut state).is_err());
        assert_eq!(fs::read(&mws.documents[0].path).unwrap(), mdisk);
    }
}
