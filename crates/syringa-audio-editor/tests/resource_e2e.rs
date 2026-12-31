use std::fs;
use std::path::{Path, PathBuf};

use syringa_audio_editor::acceptance::default_editor_output_dir;
use syringa_audio_editor::resource_e2e::{
    E2E_DEFAULT_CACHE_SUBDIR, ResourceE2eOptions, run_resource_e2e_verification,
};

fn workspace_root_from_manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .expect("workspace root")
}

#[test]
#[ignore = "runs nested cargo build of isolated game copy"]
fn resource_e2e_nested_game_build_embeds_saved_editor_changes() {
    let workspace_root = workspace_root_from_manifest();
    let cache_target_dir = workspace_root.join("target").join(E2E_DEFAULT_CACHE_SUBDIR);
    let options = ResourceE2eOptions {
        workspace_root,
        out_dir: default_editor_output_dir("resource-e2e-test"),
        cache_target_dir,
        music_id: None,
        sfx_id: None,
        skip_baseline_build: false,
    };
    let report = run_resource_e2e_verification(&options).expect("resource E2E verification");
    assert!(report.stable_ids_preserved);
    assert!(report.source_workspace_content_untouched);
    assert!(report.music_differs_from_baseline);
    assert!(report.sfx_differs_from_baseline);
    assert!(report.music_matches_saved_resource);
    assert!(report.sfx_matches_saved_resource);
    assert!(report.game_binary_embedded_smoke_passed);
    assert!(report.ran_with_content_dir_removed_and_empty_cwd);
    assert!(report.spectrograms_valid);
    assert!(report.png_files_valid);
    for path in [
        &report.baseline_music_wav,
        &report.edited_music_wav,
        &report.baseline_sfx_wav,
        &report.edited_sfx_wav,
        &report.baseline_music_spectrogram_svg,
        &report.edited_music_spectrogram_svg,
        &report.baseline_sfx_spectrogram_svg,
        &report.edited_sfx_spectrogram_svg,
        &report.report_path,
    ] {
        assert!(path.is_file(), "missing {}", path.display());
        assert!(
            fs::metadata(path).unwrap().len() > 0,
            "empty {}",
            path.display()
        );
    }
    if report.png_exported {
        for path in [
            &report.baseline_music_spectrogram_png,
            &report.edited_music_spectrogram_png,
            &report.baseline_sfx_spectrogram_png,
            &report.edited_sfx_spectrogram_png,
        ] {
            assert!(path.is_file() && fs::metadata(path).unwrap().len() > 0);
        }
    }
}
