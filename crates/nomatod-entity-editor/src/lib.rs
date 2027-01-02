use serde_json::Value;

pub mod cli;
pub mod resource_smoke;
pub mod resource_store;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    EnemyCatalog,
    Enemy,
    WeaponCatalog,
    OperatorCatalog,
    BehaviorCatalog,
}

impl ResourceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::EnemyCatalog => "Enemy catalog",
            Self::Enemy => "Enemy",
            Self::WeaponCatalog => "Weapons & artifacts",
            Self::OperatorCatalog => "Operators",
            Self::BehaviorCatalog => "Enemy behaviors",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceBrowserItem {
    pub kind: ResourceKind,
    pub file_name: String,
    pub id: String,
    pub dirty: bool,
    pub validation_errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentCommand {
    pub path: String,
    pub before: Value,
    pub after: Value,
}

#[derive(Debug, Clone)]
pub struct EntityDocument {
    item: ResourceBrowserItem,
    saved: Value,
    draft: Value,
    undo: Vec<DocumentCommand>,
    redo: Vec<DocumentCommand>,
}

impl EntityDocument {
    fn new(kind: ResourceKind, file_name: String, id: String, draft: Value) -> Self {
        Self {
            item: ResourceBrowserItem {
                kind,
                file_name,
                id,
                dirty: false,
                validation_errors: Vec::new(),
            },
            saved: draft.clone(),
            draft,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn item(&self) -> &ResourceBrowserItem {
        &self.item
    }

    pub fn resource_id(&self) -> nomatod::content::Id {
        nomatod::content::Id(self.item.id.clone())
    }

    pub fn draft(&self) -> &Value {
        &self.draft
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn apply(&mut self, path: &str, after: Value) -> Result<bool, String> {
        let target = self
            .draft
            .pointer_mut(path)
            .ok_or_else(|| format!("document path does not exist: {path}"))?;
        if *target == after {
            return Ok(false);
        }
        let command = DocumentCommand {
            path: path.to_owned(),
            before: target.clone(),
            after,
        };
        *target = command.after.clone();
        self.undo.push(command);
        self.redo.clear();
        self.sync_dirty();
        Ok(true)
    }

    fn undo(&mut self) -> Result<bool, String> {
        let Some(command) = self.undo.pop() else {
            return Ok(false);
        };
        let target = self
            .draft
            .pointer_mut(&command.path)
            .ok_or_else(|| format!("undo path no longer exists: {}", command.path))?;
        *target = command.before.clone();
        self.redo.push(command);
        self.sync_dirty();
        Ok(true)
    }

    fn redo(&mut self) -> Result<bool, String> {
        let Some(command) = self.redo.pop() else {
            return Ok(false);
        };
        let target = self
            .draft
            .pointer_mut(&command.path)
            .ok_or_else(|| format!("redo path no longer exists: {}", command.path))?;
        *target = command.after.clone();
        self.undo.push(command);
        self.sync_dirty();
        Ok(true)
    }

    fn sync_dirty(&mut self) {
        self.item.dirty = self.draft != self.saved;
    }
}

#[derive(Debug, Default)]
pub struct EditorState {
    documents: Vec<EntityDocument>,
    selected: Option<usize>,
}

impl EditorState {
    pub fn documents(&self) -> &[EntityDocument] {
        &self.documents
    }

    pub fn selected(&self) -> Option<&EntityDocument> {
        self.selected.and_then(|index| self.documents.get(index))
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    pub fn selected_mut(&mut self) -> Result<&mut EntityDocument, String> {
        self.selected
            .and_then(|index| self.documents.get_mut(index))
            .ok_or_else(|| "no selected entity document".to_owned())
    }

    pub fn add_document(
        &mut self,
        kind: ResourceKind,
        file_name: impl Into<String>,
        id: impl Into<String>,
        draft: Value,
    ) -> Result<usize, String> {
        let file_name = file_name.into();
        let id = id.into();
        if file_name.trim().is_empty() || id.trim().is_empty() {
            return Err("entity documents require non-empty file and stable id".to_owned());
        }
        if self
            .documents
            .iter()
            .any(|document| document.item.file_name == file_name)
        {
            return Err(format!("duplicate entity document path: {file_name}"));
        }
        let index = self.documents.len();
        self.documents
            .push(EntityDocument::new(kind, file_name, id, draft));
        if self.selected.is_none() {
            self.selected = Some(index);
        }
        Ok(index)
    }

    pub fn select_document(&mut self, index: usize) -> Result<(), String> {
        if index >= self.documents.len() {
            return Err(format!("entity document index is out of range: {index}"));
        }
        self.selected = Some(index);
        Ok(())
    }

    pub fn edit_selected(&mut self, path: &str, after: Value) -> Result<bool, String> {
        self.selected_mut()?.apply(path, after)
    }

    pub fn undo_selected(&mut self) -> Result<bool, String> {
        self.selected_mut()?.undo()
    }

    pub fn redo_selected(&mut self) -> Result<bool, String> {
        self.selected_mut()?.redo()
    }

    pub fn revert_selected(&mut self) -> Result<bool, String> {
        let saved = self
            .selected()
            .ok_or_else(|| "no selected entity document".to_owned())?
            .saved
            .clone();
        self.edit_selected("", saved)
    }

    pub fn mark_selected_saved(&mut self) -> Result<(), String> {
        let document = self.selected_mut()?;
        document.saved = document.draft.clone();
        document.sync_dirty();
        Ok(())
    }

    pub fn set_selected_validation_errors(&mut self, errors: Vec<String>) -> Result<(), String> {
        self.selected_mut()?.item.validation_errors = errors;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state_with_two_documents() -> EditorState {
        let mut state = EditorState::default();
        state
            .add_document(
                ResourceKind::EnemyCatalog,
                "enemies.json",
                "enemy.catalog",
                json!({"schema_version": 1, "health": 10}),
            )
            .unwrap();
        state
            .add_document(
                ResourceKind::Enemy,
                "boss.json",
                "enemy.boss",
                json!({"health": 20}),
            )
            .unwrap();
        state
    }

    #[test]
    fn selection_preserves_independent_drafts_and_history() {
        let mut state = state_with_two_documents();
        assert_eq!(state.selected().unwrap().resource_id().0, "enemy.catalog");
        state.edit_selected("/health", json!(12)).unwrap();
        state.select_document(1).unwrap();
        state.edit_selected("/health", json!(25)).unwrap();
        state.edit_selected("/health", json!(30)).unwrap();
        assert_eq!(state.documents()[0].draft()["health"], 12);
        assert_eq!(state.documents()[1].draft()["health"], 30);
        assert!(state.documents().iter().all(|document| document.item.dirty));

        state.undo_selected().unwrap();
        assert_eq!(state.selected().unwrap().draft()["health"], 25);
        state.select_document(0).unwrap();
        assert_eq!(state.selected().unwrap().draft()["health"], 12);
        assert!(state.selected().unwrap().can_undo());
        assert!(!state.selected().unwrap().can_redo());
        state.undo_selected().unwrap();
        assert_eq!(state.selected().unwrap().draft()["health"], 10);
        assert!(!state.selected().unwrap().item.dirty);
        state.redo_selected().unwrap();
        assert_eq!(state.selected().unwrap().draft()["health"], 12);
        assert!(state.selected().unwrap().item.dirty);
    }

    #[test]
    fn save_revert_and_undo_keep_saved_semantics() {
        let mut state = state_with_two_documents();
        state.edit_selected("/health", json!(18)).unwrap();
        state.mark_selected_saved().unwrap();
        assert!(!state.selected().unwrap().item.dirty);
        state.edit_selected("/health", json!(24)).unwrap();
        assert!(state.revert_selected().unwrap());
        assert_eq!(state.selected().unwrap().draft()["health"], 18);
        assert!(!state.selected().unwrap().item.dirty);
        state.undo_selected().unwrap();
        assert_eq!(state.selected().unwrap().draft()["health"], 24);
        assert!(state.selected().unwrap().item.dirty);
        state.redo_selected().unwrap();
        assert!(!state.selected().unwrap().item.dirty);
    }

    #[test]
    fn invalid_or_noop_edits_do_not_corrupt_history() {
        let mut state = state_with_two_documents();
        assert!(!state.edit_selected("/health", json!(10)).unwrap());
        assert!(!state.selected().unwrap().can_undo());
        assert!(state.edit_selected("/missing", json!(1)).is_err());
        assert_eq!(state.selected().unwrap().draft()["health"], 10);
        assert!(state.select_document(99).is_err());
        assert!(
            state
                .add_document(
                    ResourceKind::Enemy,
                    "enemies.json",
                    "enemy.duplicate",
                    json!({}),
                )
                .is_err()
        );
    }
}
