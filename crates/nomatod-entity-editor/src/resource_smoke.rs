use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::resource_store::{
    ENTITY_RESOURCE_SPECS, ResourceWorkspace, SaveOutcome, atomic_write_bytes,
    validate_resource_text,
};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSmokeReport {
    pub schema_version: u32,
    pub source_project: PathBuf,
    pub staged_project: PathBuf,
    pub report_path: PathBuf,
    pub documents_opened: usize,
    pub edited_document: String,
    pub edited_id: String,
    pub edit_path: String,
    pub health_before: f64,
    pub health_after: f64,
    pub unchanged_bytes_preserved: bool,
    pub unchanged_mtime_preserved: bool,
    pub independent_drafts: bool,
    pub revert_restored: bool,
    pub strict_revalidation_passed: bool,
    pub source_hash_before: u64,
    pub source_hash_after: u64,
    pub source_project_untouched: bool,
    pub temporary_files_remaining: usize,
}

pub fn default_project_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../nomatod/content")
}

pub fn run_resource_smoke(
    project_dir: Option<&Path>,
    out_dir: &Path,
) -> Result<ResourceSmokeReport, String> {
    if out_dir.as_os_str().is_empty() {
        return Err("resource smoke out_dir must not be empty".to_owned());
    }
    let default_project;
    let source = match project_dir {
        Some(source) => source,
        None => {
            default_project = default_project_dir();
            &default_project
        }
    };
    let source_workspace = ResourceWorkspace::open(source)
        .map_err(|error| format!("cannot open --project {}: {error}", source.display()))?;
    if !source_workspace.load_errors.is_empty() {
        return Err(format!(
            "source workspace has errors: {}",
            source_workspace.load_errors.join("; ")
        ));
    }
    if source_workspace.state.documents().len() != ENTITY_RESOURCE_SPECS.len() {
        return Err(format!(
            "expected {} entity resources, found {}",
            ENTITY_RESOURCE_SPECS.len(),
            source_workspace.state.documents().len()
        ));
    }
    let source_hash_before = hash_project(source)?;
    let staged_project = out_dir.join("content");
    fs::create_dir_all(&staged_project)
        .map_err(|error| format!("cannot create {}: {error}", staged_project.display()))?;
    for spec in ENTITY_RESOURCE_SPECS {
        let bytes = fs::read(source.join(spec.file_name))
            .map_err(|error| format!("cannot read {}: {error}", spec.file_name))?;
        atomic_write_bytes(&staged_project.join(spec.file_name), &bytes)
            .map_err(|error| format!("cannot stage {}: {error}", spec.file_name))?;
    }

    let mut workspace = ResourceWorkspace::open(&staged_project)?;
    if !workspace.load_errors.is_empty() {
        return Err(format!(
            "staged workspace has errors: {}",
            workspace.load_errors.join("; ")
        ));
    }
    let common_index = document_index(&workspace, "common_enemies.json")?;
    workspace.select_document(common_index)?;
    let common_path = workspace.files[common_index].path.clone();
    let bytes_before = fs::read(&common_path).map_err(|error| error.to_string())?;
    let mtime_before = fs::metadata(&common_path)
        .and_then(|metadata| metadata.modified())
        .map_err(|error| error.to_string())?;
    let unchanged = workspace
        .save_selected()
        .map_err(|errors| errors.join("; "))?;
    if unchanged != SaveOutcome::Unchanged(common_path.clone()) {
        return Err("unchanged entity document was unexpectedly rewritten".to_owned());
    }
    let unchanged_bytes_preserved = fs::read(&common_path).unwrap() == bytes_before;
    let unchanged_mtime_preserved = fs::metadata(&common_path)
        .and_then(|metadata| metadata.modified())
        .unwrap()
        == mtime_before;
    if !unchanged_bytes_preserved || !unchanged_mtime_preserved {
        return Err("no-op save did not preserve source bytes and mtime".to_owned());
    }

    let edit_path = "/enemies/0/health";
    let health_before = workspace
        .state
        .selected()
        .and_then(|document| document.draft().pointer(edit_path))
        .and_then(Value::as_f64)
        .ok_or_else(|| "common enemy health is missing or not numeric".to_owned())?;
    let health_after = health_before + 1.0;
    if !workspace.edit_selected(edit_path, Value::from(health_after))? {
        return Err("entity smoke edit did not change the draft".to_owned());
    }
    let edited_id = workspace.state.selected().unwrap().item().id.clone();
    let saved = workspace
        .save_selected()
        .map_err(|errors| errors.join("; "))?;
    if saved != SaveOutcome::Saved(common_path.clone()) {
        return Err("dirty entity document was not saved".to_owned());
    }
    let saved_text = fs::read_to_string(&common_path).map_err(|error| error.to_string())?;
    let strict_revalidation_passed =
        validate_resource_text(workspace.state.selected().unwrap().item().kind, &saved_text)
            .is_empty();
    if !strict_revalidation_passed {
        return Err("saved common enemy catalog failed strict nomatod validation".to_owned());
    }
    let saved_value: Value =
        serde_json::from_str(&saved_text).map_err(|error| error.to_string())?;
    if saved_value.pointer(edit_path).and_then(Value::as_f64) != Some(health_after)
        || saved_value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || workspace.state.selected().unwrap().item().id != edited_id
        || workspace.state.selected().unwrap().item().dirty
    {
        return Err("saved entity changed its stable identity or schema semantics".to_owned());
    }
    let saved_bytes = fs::read(&common_path).map_err(|error| error.to_string())?;

    let boss_index = document_index(&workspace, "boss_forge_colossus.json")?;
    workspace.select_document(boss_index)?;
    let boss_health = workspace
        .state
        .selected()
        .and_then(|document| document.draft().pointer("/health"))
        .and_then(Value::as_f64)
        .ok_or_else(|| "boss health is missing or not numeric".to_owned())?;
    workspace.edit_selected("/health", Value::from(boss_health + 1.0))?;
    workspace.select_document(common_index)?;
    let independent_drafts = workspace
        .state
        .selected()
        .and_then(|document| document.draft().pointer(edit_path))
        .and_then(Value::as_f64)
        == Some(health_after)
        && !workspace.state.selected().unwrap().item().dirty;
    workspace.select_document(boss_index)?;
    let revert_restored = workspace.revert_selected()?
        && workspace
            .state
            .selected()
            .and_then(|document| document.draft().pointer("/health"))
            .and_then(Value::as_f64)
            == Some(boss_health)
        && !workspace.state.selected().unwrap().item().dirty;
    if !independent_drafts || !revert_restored {
        return Err("independent draft or Ctrl+R revert semantics failed".to_owned());
    }
    if fs::read(&common_path).map_err(|error| error.to_string())? != saved_bytes {
        return Err("revert unexpectedly wrote to disk".to_owned());
    }

    let source_hash_after = hash_project(source)?;
    let source_project_untouched = source_hash_before == source_hash_after;
    if !source_project_untouched {
        return Err("resource smoke modified the source --project".to_owned());
    }
    let temporary_files_remaining = count_temporary_files(out_dir)?;
    if temporary_files_remaining != 0 {
        return Err("atomic resource writes left temporary files behind".to_owned());
    }

    let report_path = out_dir.join("resource_smoke_report.json");
    let report = ResourceSmokeReport {
        schema_version: 1,
        source_project: source.to_path_buf(),
        staged_project,
        report_path: report_path.clone(),
        documents_opened: workspace.state.documents().len(),
        edited_document: "common_enemies.json".to_owned(),
        edited_id,
        edit_path: edit_path.to_owned(),
        health_before,
        health_after,
        unchanged_bytes_preserved,
        unchanged_mtime_preserved,
        independent_drafts,
        revert_restored,
        strict_revalidation_passed,
        source_hash_before,
        source_hash_after,
        source_project_untouched,
        temporary_files_remaining,
    };
    let json = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())? + "\n";
    atomic_write_bytes(&report_path, json.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", report_path.display()))?;
    Ok(report)
}

fn document_index(workspace: &ResourceWorkspace, file_name: &str) -> Result<usize, String> {
    workspace
        .state
        .documents()
        .iter()
        .position(|document| document.item().file_name == file_name)
        .ok_or_else(|| format!("entity resource not found: {file_name}"))
}

fn hash_project(root: &Path) -> Result<u64, String> {
    let mut hash = FNV_OFFSET_BASIS;
    for spec in ENTITY_RESOURCE_SPECS {
        let bytes = fs::read(root.join(spec.file_name))
            .map_err(|error| format!("cannot hash {}: {error}", spec.file_name))?;
        for byte in spec.file_name.bytes().chain(bytes) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    Ok(hash)
}

fn count_temporary_files(root: &Path) -> Result<usize, String> {
    let mut count = 0;
    for entry in fs::read_dir(root).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            count += count_temporary_files(&path)?;
        } else if entry.file_name().to_string_lossy().contains(".tmp-") {
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    #[test]
    fn smoke_edits_only_a_copy_and_writes_a_valid_report() {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let out = std::env::temp_dir().join(format!(
            "nomatod_entity_smoke_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&out);
        let source = default_project_dir();
        let report = run_resource_smoke(Some(&source), &out).unwrap();
        assert_eq!(report.documents_opened, ENTITY_RESOURCE_SPECS.len());
        assert!(report.strict_revalidation_passed);
        assert!(report.source_project_untouched);
        assert_eq!(report.source_hash_before, report.source_hash_after);
        assert_eq!(report.temporary_files_remaining, 0);
        let written: ResourceSmokeReport =
            serde_json::from_str(&fs::read_to_string(&report.report_path).unwrap()).unwrap();
        assert_eq!(written.edited_id, "catalog.common_enemies");
        assert_eq!(written.health_after, written.health_before + 1.0);
        let _ = fs::remove_dir_all(out);
    }
}
