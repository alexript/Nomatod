use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn copied_binary_plays_music_and_sfx_from_empty_directory() {
    let root = std::env::temp_dir().join(format!("nomatod-clean-audio-{}", std::process::id()));
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    fs::create_dir_all(&root).unwrap();
    let guard = TempDirGuard(root.clone());

    let source_exe = PathBuf::from(env!("CARGO_BIN_EXE_nomatod"));
    let copied_name = source_exe.file_name().unwrap();
    let copied_exe = root.join(copied_name);
    fs::copy(&source_exe, &copied_exe).unwrap();
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);

    for flag in ["--embedded-audio-smoke", "--campaign-music-smoke"] {
        let output = Command::new(&copied_exe)
            .arg(flag)
            .current_dir(&root)
            .output()
            .expect("run copied nomatod binary");
        assert!(
            output.status.success(),
            "{flag} failed in empty dir:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if flag == "--embedded-audio-smoke" {
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains("Embedded audio smoke passed"), "{stdout}");
        }
    }

    assert_eq!(
        fs::read_dir(&root).unwrap().count(),
        1,
        "clean directory must still contain only the executable"
    );
    drop(guard);
}
