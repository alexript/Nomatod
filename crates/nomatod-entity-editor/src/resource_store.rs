use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use nomatod::biome1_enemies::Biome1EnemyCatalog;
use nomatod::biome2_enemies::Biome2EnemyCatalog;
use nomatod::biome3_enemies::Biome3EnemyCatalog;
use nomatod::biome4_enemies::Biome4EnemyCatalog;
use nomatod::biome5_enemies::Biome5EnemyCatalog;
use nomatod::campaign_enemies::EnemyBehaviorCatalog;
use nomatod::common_enemies::CommonEnemyCatalog;
use nomatod::content::{ArtifactCatalog, Enemy, OperatorCatalog};
use serde_json::Value;

use crate::{EditorState, ResourceKind};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy)]
pub struct ResourceSpec {
    pub file_name: &'static str,
    pub kind: ResourceKind,
}

pub const ENTITY_RESOURCE_SPECS: [ResourceSpec; 11] = [
    ResourceSpec {
        file_name: "common_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "biome1_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "biome2_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "biome3_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "biome4_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "biome5_enemies.json",
        kind: ResourceKind::EnemyCatalog,
    },
    ResourceSpec {
        file_name: "boss_forge_colossus.json",
        kind: ResourceKind::Enemy,
    },
    ResourceSpec {
        file_name: "boss_relay_warden.json",
        kind: ResourceKind::Enemy,
    },
    ResourceSpec {
        file_name: "artifacts.json",
        kind: ResourceKind::WeaponCatalog,
    },
    ResourceSpec {
        file_name: "operators.json",
        kind: ResourceKind::OperatorCatalog,
    },
    ResourceSpec {
        file_name: "enemy_behaviors.json",
        kind: ResourceKind::BehaviorCatalog,
    },
];

#[derive(Debug, Clone)]
pub struct ResourceFile {
    pub relative_path: PathBuf,
    pub path: PathBuf,
    pub saved_bytes: Vec<u8>,
    pub trailing_newline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    Unchanged(PathBuf),
    Saved(PathBuf),
}

#[derive(Debug)]
pub struct ResourceWorkspace {
    pub root: PathBuf,
    pub state: EditorState,
    pub files: Vec<ResourceFile>,
    pub load_errors: Vec<String>,
}

impl ResourceWorkspace {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(format!(
                "entity workspace root is not a directory: {}",
                root.display()
            ));
        }
        let mut workspace = Self {
            root,
            state: EditorState::default(),
            files: Vec::new(),
            load_errors: Vec::new(),
        };
        for spec in ENTITY_RESOURCE_SPECS {
            let path = workspace.root.join(spec.file_name);
            let raw = match fs::read(&path) {
                Ok(raw) => raw,
                Err(error) => {
                    workspace
                        .load_errors
                        .push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            let text = match std::str::from_utf8(&raw) {
                Ok(text) => text,
                Err(error) => {
                    workspace
                        .load_errors
                        .push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            let value = match serde_json::from_str::<Value>(text) {
                Ok(value) => value,
                Err(error) => {
                    workspace
                        .load_errors
                        .push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            let id = stable_resource_id(spec.file_name, &value);
            workspace
                .state
                .add_document(spec.kind, spec.file_name, id, value)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let trailing_newline = text.ends_with('\n');
            workspace.files.push(ResourceFile {
                relative_path: PathBuf::from(spec.file_name),
                path,
                saved_bytes: raw,
                trailing_newline,
            });
        }
        for index in 0..workspace.state.documents().len() {
            workspace.state.select_document(index)?;
            let errors = workspace.validation_errors_at(index);
            workspace
                .state
                .set_selected_validation_errors(errors.clone())?;
            for error in errors {
                let file_name = &workspace.state.selected().unwrap().item().file_name;
                workspace.load_errors.push(format!("{file_name}: {error}"));
            }
        }
        if !workspace.state.documents().is_empty() {
            workspace.state.select_document(0)?;
        }
        Ok(workspace)
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.state.selected_index()
    }

    pub fn select_document(&mut self, index: usize) -> Result<(), String> {
        self.state.select_document(index)
    }

    pub fn edit_selected(&mut self, path: &str, after: Value) -> Result<bool, String> {
        let changed = self.state.edit_selected(path, after)?;
        self.refresh_selected_validation()?;
        Ok(changed)
    }

    pub fn undo_selected(&mut self) -> Result<bool, String> {
        let changed = self.state.undo_selected()?;
        self.refresh_selected_validation()?;
        Ok(changed)
    }

    pub fn redo_selected(&mut self) -> Result<bool, String> {
        let changed = self.state.redo_selected()?;
        self.refresh_selected_validation()?;
        Ok(changed)
    }

    pub fn revert_selected(&mut self) -> Result<bool, String> {
        let changed = self.state.revert_selected()?;
        self.refresh_selected_validation()?;
        Ok(changed)
    }

    pub fn save_selected(&mut self) -> Result<SaveOutcome, Vec<String>> {
        let index = self.selected_index().ok_or_else(|| {
            vec!["no selected entity document; Ctrl+S requires an open resource".to_owned()]
        })?;
        let errors = self.validation_errors_at(index);
        self.state
            .set_selected_validation_errors(errors.clone())
            .map_err(|error| vec![error])?;
        if !errors.is_empty() {
            return Err(errors);
        }
        if !self.state.selected().unwrap().item().dirty {
            return Ok(SaveOutcome::Unchanged(self.files[index].path.clone()));
        }
        let mut text = serde_json::to_string_pretty(self.state.selected().unwrap().draft())
            .map_err(|error| vec![error.to_string()])?;
        if self.files[index].trailing_newline {
            text.push('\n');
        }
        let bytes = text.into_bytes();
        let path = self.files[index].path.clone();
        atomic_write_bytes(&path, &bytes)
            .map_err(|error| vec![format!("failed to write {}: {error}", path.display())])?;
        self.state
            .mark_selected_saved()
            .map_err(|error| vec![error])?;
        self.files[index].saved_bytes = bytes;
        Ok(SaveOutcome::Saved(path))
    }

    fn refresh_selected_validation(&mut self) -> Result<(), String> {
        let index = self
            .selected_index()
            .ok_or_else(|| "no selected entity document".to_owned())?;
        let errors = self.validation_errors_at(index);
        self.state.set_selected_validation_errors(errors)
    }

    fn validation_errors_at(&self, index: usize) -> Vec<String> {
        let document = &self.state.documents()[index];
        let mut errors = validate_resource_value(document.item().kind, document.draft());
        if errors.is_empty() && document.item().kind == ResourceKind::OperatorCatalog {
            let operators = serde_json::from_value::<OperatorCatalog>(document.draft().clone())
                .expect("operator catalog passed strict validation");
            if let Some(artifact_document) = self
                .state
                .documents()
                .iter()
                .find(|document| document.item().kind == ResourceKind::WeaponCatalog)
            {
                if let Ok(artifacts) =
                    serde_json::from_value::<ArtifactCatalog>(artifact_document.draft().clone())
                {
                    errors.extend(
                        operators
                            .validate_artifact_references(&artifacts)
                            .err()
                            .map(|error| error.errors)
                            .unwrap_or_default(),
                    );
                }
            }
        }
        errors
    }
}

pub fn stable_resource_id(file_name: &str, value: &Value) -> String {
    value
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            let stem = Path::new(file_name)
                .file_stem()
                .map(|stem| stem.to_string_lossy())
                .unwrap_or_else(|| "entity".into());
            format!("catalog.{stem}")
        })
}

pub fn validate_resource_value(kind: ResourceKind, value: &Value) -> Vec<String> {
    match serde_json::to_string(value) {
        Ok(text) => validate_resource_text(kind, &text),
        Err(error) => vec![error.to_string()],
    }
}

pub fn validate_resource_text(kind: ResourceKind, text: &str) -> Vec<String> {
    macro_rules! strict {
        ($catalog:ty) => {
            <$catalog>::from_json(text)
                .map(|_| ())
                .map_err(|error| vec![error.to_string()])
        };
    }
    let result = match kind {
        ResourceKind::EnemyCatalog => {
            let value = serde_json::from_str::<Value>(text);
            match value {
                Ok(value) => {
                    let schema = value.get("schema_version").and_then(Value::as_u64);
                    let ids = value
                        .get("enemies")
                        .and_then(Value::as_array)
                        .map(|enemies| {
                            enemies
                                .iter()
                                .filter_map(|enemy| enemy.get("id")?.as_str())
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    match (schema, ids.as_slice()) {
                        (Some(1), ids) if ids.contains(&"enemy.skitter") => {
                            strict!(CommonEnemyCatalog)
                        }
                        (Some(1), ids) if ids.contains(&"enemy.l1_pouncer") => {
                            strict!(Biome1EnemyCatalog)
                        }
                        (Some(1), ids) if ids.contains(&"enemy.l2_charger") => {
                            strict!(Biome2EnemyCatalog)
                        }
                        (Some(1), ids) if ids.contains(&"enemy.l3_bulwark") => {
                            strict!(Biome3EnemyCatalog)
                        }
                        (Some(1), ids) if ids.contains(&"enemy.l4_rammer") => {
                            strict!(Biome4EnemyCatalog)
                        }
                        (Some(1), ids) if ids.contains(&"enemy.l5_aegis") => {
                            strict!(Biome5EnemyCatalog)
                        }
                        _ => Err(vec![
                            "unknown enemy catalog; expected schema_version 1 and a stable catalog member id"
                                .to_owned(),
                        ]),
                    }
                }
                Err(error) => Err(vec![error.to_string()]),
            }
        }
        ResourceKind::Enemy => validate_boss(text),
        ResourceKind::WeaponCatalog => ArtifactCatalog::from_json(text)
            .map(|_| ())
            .map_err(|error| error.errors),
        ResourceKind::OperatorCatalog => OperatorCatalog::from_json(text)
            .map(|_| ())
            .map_err(|error| error.errors),
        ResourceKind::BehaviorCatalog => strict!(EnemyBehaviorCatalog),
    };
    result.err().unwrap_or_default()
}

fn validate_boss(text: &str) -> Result<(), Vec<String>> {
    let enemy = serde_json::from_str::<Enemy>(text).map_err(|error| vec![error.to_string()])?;
    let mut errors = Vec::new();
    if !enemy.boss {
        errors.push(format!("{} must be a boss", enemy.id.0));
    }
    if !enemy.health.is_finite() || enemy.health <= 0.0 {
        errors.push(format!("{} has invalid health", enemy.id.0));
    }
    if enemy.attacks.len() != 1 || enemy.appearance.shapes.is_empty() {
        errors.push(format!(
            "{} needs one attack and a vector appearance",
            enemy.id.0
        ));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "entity".to_owned());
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

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::resource_smoke::default_project_dir;

    struct TempGuard(PathBuf);

    impl Drop for TempGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn real_content_copy(tag: &str) -> TempGuard {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "nomatod_entity_store_{}_{}_{tag}",
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        for spec in ENTITY_RESOURCE_SPECS {
            let bytes = fs::read(default_project_dir().join(spec.file_name)).unwrap();
            atomic_write_bytes(&root.join(spec.file_name), &bytes).unwrap();
        }
        TempGuard(root)
    }

    fn index(workspace: &ResourceWorkspace, file_name: &str) -> usize {
        workspace
            .state
            .documents()
            .iter()
            .position(|document| document.item().file_name == file_name)
            .unwrap()
    }

    fn assert_no_temp_files(root: &Path) {
        for entry in fs::read_dir(root).unwrap().flatten() {
            assert!(!entry.file_name().to_string_lossy().contains(".tmp-"));
        }
    }

    #[test]
    fn real_content_opens_with_stable_ids_and_schema_version() {
        let workspace = ResourceWorkspace::open(default_project_dir()).unwrap();
        assert!(
            workspace.load_errors.is_empty(),
            "{:?}",
            workspace.load_errors
        );
        assert_eq!(
            workspace.state.documents().len(),
            ENTITY_RESOURCE_SPECS.len()
        );
        let ids = workspace
            .state
            .documents()
            .iter()
            .map(|document| document.item().id.clone())
            .collect::<Vec<_>>();
        assert!(ids.contains(&"catalog.common_enemies".to_owned()));
        assert!(ids.contains(&"catalog.artifacts".to_owned()));
        assert!(ids.contains(&"catalog.operators".to_owned()));
        assert!(ids.contains(&"catalog.enemy_behaviors".to_owned()));
        assert!(ids.contains(&"enemy.boss_forge_colossus".to_owned()));
        for document in workspace.state.documents() {
            if document.item().kind != ResourceKind::Enemy {
                assert_eq!(
                    document
                        .draft()
                        .get("schema_version")
                        .and_then(Value::as_u64),
                    Some(1)
                );
            }
        }
        let reopened = ResourceWorkspace::open(default_project_dir()).unwrap();
        assert_eq!(
            reopened
                .state
                .documents()
                .iter()
                .map(|document| document.item().id.clone())
                .collect::<Vec<_>>(),
            ids
        );
    }

    #[test]
    fn semantic_errors_open_leniently_and_invalid_save_is_blocked() {
        let guard = real_content_copy("lenient");
        let path = guard.0.join("common_enemies.json");
        let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        *value.pointer_mut("/enemies/0/health").unwrap() = Value::from(-1.0);
        fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

        let mut workspace = ResourceWorkspace::open(&guard.0).unwrap();
        assert_eq!(
            workspace.state.documents().len(),
            ENTITY_RESOURCE_SPECS.len()
        );
        assert!(!workspace.load_errors.is_empty());
        assert!(
            !workspace
                .state
                .selected()
                .unwrap()
                .item()
                .validation_errors
                .is_empty()
        );
        let bytes = fs::read(&path).unwrap();
        assert!(workspace.save_selected().is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);

        workspace
            .edit_selected("/enemies/0/health", Value::from(37.0))
            .unwrap();
        assert!(
            workspace
                .state
                .selected()
                .unwrap()
                .item()
                .validation_errors
                .is_empty()
        );
        workspace
            .select_document(index(&workspace, "boss_forge_colossus.json"))
            .unwrap();
        workspace
            .edit_selected("/health", Value::from(321.0))
            .unwrap();
        workspace.select_document(0).unwrap();
        assert_eq!(
            workspace
                .state
                .selected()
                .unwrap()
                .draft()
                .pointer("/enemies/0/health")
                .and_then(Value::as_f64),
            Some(37.0)
        );
        assert!(
            workspace.state.documents()[index(&workspace, "boss_forge_colossus.json")]
                .item()
                .dirty
        );
    }

    #[test]
    fn noop_atomic_save_strict_reread_and_revert_preserve_files() {
        let guard = real_content_copy("save");
        let mut workspace = ResourceWorkspace::open(&guard.0).unwrap();
        let path = guard.0.join("common_enemies.json");
        let original_bytes = fs::read(&path).unwrap();
        let original_mtime = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(
            workspace.save_selected().unwrap(),
            SaveOutcome::Unchanged(path.clone())
        );
        assert_eq!(fs::read(&path).unwrap(), original_bytes);
        assert_eq!(
            fs::metadata(&path).unwrap().modified().unwrap(),
            original_mtime
        );

        let original_id = workspace.state.selected().unwrap().item().id.clone();
        workspace
            .edit_selected("/enemies/0/health", Value::from(37.0))
            .unwrap();
        assert_eq!(
            workspace.save_selected().unwrap(),
            SaveOutcome::Saved(path.clone())
        );
        let first_saved = fs::read(&path).unwrap();
        assert_ne!(first_saved, original_bytes);
        assert!(
            validate_resource_text(
                ResourceKind::EnemyCatalog,
                std::str::from_utf8(&first_saved).unwrap()
            )
            .is_empty()
        );
        assert_eq!(workspace.state.selected().unwrap().item().id, original_id);
        assert!(!workspace.state.selected().unwrap().item().dirty);

        workspace
            .edit_selected("/enemies/0/health", Value::from(38.0))
            .unwrap();
        assert_eq!(
            workspace.save_selected().unwrap(),
            SaveOutcome::Saved(path.clone())
        );
        workspace
            .edit_selected("/enemies/0/health", Value::from(39.0))
            .unwrap();
        let before_revert = fs::read(&path).unwrap();
        assert!(workspace.revert_selected().unwrap());
        assert_eq!(
            workspace
                .state
                .selected()
                .unwrap()
                .draft()
                .pointer("/enemies/0/health")
                .and_then(Value::as_f64),
            Some(38.0)
        );
        assert!(!workspace.state.selected().unwrap().item().dirty);
        assert_eq!(fs::read(&path).unwrap(), before_revert);
        assert!(
            validate_resource_text(
                ResourceKind::EnemyCatalog,
                &fs::read_to_string(&path).unwrap()
            )
            .is_empty()
        );
        assert_no_temp_files(&guard.0);
    }
}
