use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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
        "ed_resource_cli_{}_{}_{tag}",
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

fn resource_id_of(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["id"].as_str().unwrap().to_owned()
}

fn check_smoke_outputs(out: &Path) {
    for sub in ["audio", "spectrograms", "content/music", "content/sfx"] {
        assert!(
            out.join(sub).is_dir(),
            "missing output dir {}",
            out.join(sub).display()
        );
    }
    let count_ext = |dir: &Path, ext: &str| {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().is_some_and(|e| e == ext))
            .count()
    };
    assert!(count_ext(&out.join("audio"), "wav") >= 2);
    assert!(count_ext(&out.join("spectrograms"), "svg") >= 2);
    let manifest = out.join("resource_smoke_report.json");
    assert!(manifest.is_file());
    let text = fs::read_to_string(&manifest).unwrap();
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["music_changed"], true);
    assert_eq!(value["sfx_changed"], true);
    assert_eq!(value["source_project_untouched"], true);
}

#[test]
fn resource_smoke_binary_runs_cpu_headless_and_reports_errors() {
    let bin = env!("CARGO_BIN_EXE_syringa-audio-editor");
    let content = game_content_dir();
    let out1 = temp_dir("with_project");
    let music_id = resource_id_of(&content.join("music/level1.json"));
    let sfx_id = resource_id_of(&content.join("sfx/pickup.json"));

    let result1 = Command::new(bin)
        .arg("--resource-smoke")
        .arg(&out1.0)
        .arg("--project")
        .arg(&content)
        .arg("--music-id")
        .arg(&music_id)
        .arg("--sfx-id")
        .arg(&sfx_id)
        .output()
        .expect("spawn editor binary");
    assert!(
        result1.status.success(),
        "resource smoke failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&result1.stdout),
        String::from_utf8_lossy(&result1.stderr)
    );
    let stdout1 = String::from_utf8_lossy(&result1.stdout);
    assert!(
        stdout1.contains("Editor resource smoke passed:"),
        "stdout: {stdout1}"
    );
    assert!(stdout1.contains("resource smoke passed"));
    check_smoke_outputs(&out1.0);

    let out2 = temp_dir("no_project");
    let result2 = Command::new(bin)
        .arg("--resource-smoke")
        .arg(&out2.0)
        .output()
        .expect("spawn editor binary");
    assert!(
        result2.status.success(),
        "resource smoke without --project failed\nstderr:\n{}",
        String::from_utf8_lossy(&result2.stderr)
    );
    assert!(String::from_utf8_lossy(&result2.stdout).contains("resource smoke passed"));
    check_smoke_outputs(&out2.0);

    let missing = temp_dir("missing_root").0.join("does_not_exist");
    let result3 = Command::new(bin)
        .arg("--resource-smoke")
        .arg(&out1.0)
        .arg("--project")
        .arg(&missing)
        .output()
        .expect("spawn editor binary");
    assert!(!result3.status.success());
    let stderr3 = String::from_utf8_lossy(&result3.stderr);
    assert!(!stderr3.contains("panicked"), "panicked: {stderr3}");
    assert!(
        stderr3.contains("Editor resource smoke failed:"),
        "stderr: {stderr3}"
    );

    let result4 = Command::new(bin).arg("--project").output().unwrap();
    assert_eq!(result4.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result4.stderr).contains("Usage:"));

    let result5 = Command::new(bin).arg("--unknown-flag").output().unwrap();
    assert_eq!(result5.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result5.stderr).contains("Unknown argument"));
}
