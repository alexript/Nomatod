use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use nomatod::artifacts::{ArtifactSlot, Loadout};
use nomatod::content::Id;
use nomatod::controls::{Action, ConflictPolicy, InputControl};
use nomatod::save::{SaveData, SaveStore, platform_data_root};
use serde_json::json;
use syringa_p::input::Key;

fn data() -> Result<SaveData, String> {
    let mut data = SaveData::default();
    data.unlocked_levels.insert(Id("level.one".to_owned()));
    data.completed_levels.insert(Id("level.one".to_owned()));
    data.artifacts.insert(Id("artifact.alpha".to_owned()));
    data.controls
        .bind(
            Action::Fire,
            InputControl::Key(Key::F),
            ConflictPolicy::Replace,
        )
        .map_err(|error| error.to_string())?;
    for name in ["arden", "mira", "tessa", "jae", "ivo", "rin"] {
        let mut loadout = Loadout::new(Id(format!("operator.{name}")));
        loadout
            .slots
            .insert(ArtifactSlot::Weapon, Id(format!("artifact.{name}_weapon")));
        data.loadouts.push(loadout);
    }
    Ok(data)
}

fn verify() -> Result<(), String> {
    let root = PathBuf::from("target/verification/save-smoke");
    let _ = fs::remove_dir_all(&root);
    let result = (|| {
        let store = SaveStore::new(&root);
        let mut saved = data()?;
        store.save(&saved).map_err(|error| error.to_string())?;
        saved.unlocked_levels.insert(Id("level.two".to_owned()));
        saved.artifacts.insert(Id("artifact.beta".to_owned()));
        store.save(&saved).map_err(|error| error.to_string())?;
        let reopened = SaveStore::new(&root)
            .load()
            .map_err(|error| error.to_string())?;
        if reopened.data != saved || reopened.warning.is_some() || reopened.data.loadouts.len() != 6
        {
            return Err("reopened save does not match the full latest state".to_owned());
        }
        fs::write(store.save_path(), b"corrupted").map_err(|error| error.to_string())?;
        let recovered = store.load().map_err(|error| error.to_string())?;
        if recovered.data != saved
            || !recovered
                .warning
                .as_deref()
                .is_some_and(|warning| warning.contains("recovered"))
        {
            return Err("backup recovery did not preserve the latest valid state".to_owned());
        }
        let invalid = json!({
            "schema_version": 99,
            "completed_levels": [],
            "unlocked_levels": [],
            "artifacts": [],
            "loadouts": [],
            "language": "en",
            "controls": saved.controls
        });
        fs::write(
            store.save_path(),
            serde_json::to_vec(&invalid).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        fs::write(
            store.backup_path(),
            serde_json::to_vec(&invalid).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        let error = store
            .load()
            .err()
            .ok_or_else(|| "unsupported schemas in both files unexpectedly loaded".to_owned())?;
        if !error.to_string().contains("recovery failed") {
            return Err(format!("unclear recovery diagnostic: {error}"));
        }
        store.save(&saved).map_err(|error| error.to_string())?;
        if store.load().map_err(|error| error.to_string())?.data != saved {
            return Err("valid state was not restorable after schema errors".to_owned());
        }
        if root.join("save.tmp").exists() {
            return Err("temporary save file was left behind".to_owned());
        }
        let platform = platform_data_root().map_err(|error| error.to_string())?;
        if platform.file_name().and_then(|name| name.to_str()) != Some("Nomatod") {
            return Err("platform data root has the wrong application directory".to_owned());
        }
        Ok(())
    })();
    let cleanup = fs::remove_dir_all(&root);
    result?;
    cleanup.map_err(|error| error.to_string())?;
    Ok(())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Save smoke passed: six loadouts/custom controls, atomic reopen, latest backup recovery, dual schema error, platform root, cleanup"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Save smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
