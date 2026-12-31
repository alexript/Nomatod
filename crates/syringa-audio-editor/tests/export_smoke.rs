//! Single-process, single-test GPU scenario and export verification.
//! Never add a second #[test] or parallel GPU device creation in this file.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use syringa_audio_editor::acceptance::run_editor_acceptance_scenario;
use syringa_audio_editor::export::{EXPORT_H, EXPORT_W, svg_tag_balance_ok};
use syringa_audio_editor::{EditorApp, TransportStatus};
use syringa_p::audio::RecordedAudio;

fn decode_png_rgba_like(path: &Path) -> (u32, u32, Vec<u8>) {
    let bytes = fs::read(path).expect("PNG file readable");
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("PNG info decodes");
    let mut out = vec![0_u8; reader.output_buffer_size().expect("output buffer size")];
    let info = reader.next_frame(&mut out).expect("PNG frame decodes");
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("unexpected PNG color type {other:?}"),
    };
    let len = info.buffer_size();
    out.truncate(len);
    assert_eq!(
        out.len(),
        info.width as usize * info.height as usize * channels
    );
    (info.width, info.height, out)
}

fn assert_png_has_rich_graphics(path: &Path) {
    let (w, h, data) = decode_png_rgba_like(path);
    assert_eq!(
        (w, h),
        (EXPORT_W, EXPORT_H),
        "PNG dimensions for {}",
        path.display()
    );
    let channels = data.len() / (w as usize * h as usize);
    let mut colors = HashSet::new();
    let mut different = 0_usize;
    let mut min_lum = 255_u32;
    let mut max_lum = 0_u32;
    let total_pixels = (w as usize) * (h as usize);
    let bg = [data[0], data[1], data[2]];
    for px in data.chunks_exact(channels) {
        let key = ((px[0] as u32) << 16) | ((px[1] as u32) << 8) | (px[2] as u32);
        colors.insert(key);
        let lum = (u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2])) / 3;
        min_lum = min_lum.min(lum);
        max_lum = max_lum.max(lum);
        if (0..3).any(|c| px[c].abs_diff(bg[c]) > 30) {
            different += 1;
        }
    }
    let diff_ratio = different as f32 / total_pixels as f32;
    assert!(
        colors.len() >= 100,
        "too few colors ({}) in {}",
        colors.len(),
        path.display()
    );
    assert!(
        (0.05..0.95).contains(&diff_ratio),
        "non-background ratio {diff_ratio} looks blank/solid in {}",
        path.display()
    );
    assert!(
        min_lum < 120 && max_lum > 150,
        "low contrast min_lum={min_lum} max_lum={max_lum} in {}",
        path.display()
    );
}

#[test]
fn export_produces_decodable_wav_svg_and_png_files() {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let out_dir = workspace_root
        .join("target")
        .join("audio-diagnostics")
        .join("editor")
        .join("acceptance");
    fs::create_dir_all(&out_dir).unwrap();
    let expected = syringa_audio_editor::EditorExportPaths::in_dir(&out_dir);
    for file in [
        &expected.wav,
        &expected.dashboard_svg,
        &expected.dashboard_png,
        &expected.spectrogram_svg,
        &expected.spectrogram_png,
    ] {
        if file.exists() {
            fs::remove_file(file).unwrap();
        }
    }

    // Full acceptance scenario on ONE running EditorApp instance, exporting via
    // Key::X inside step 4 (one OffscreenSceneRenderer inside that export).
    let mut app = EditorApp::new(false).unwrap();
    let app_address = &mut app as *mut EditorApp as usize;
    let report = run_editor_acceptance_scenario(&mut app, &out_dir, true).unwrap();
    assert_eq!(&mut app as *mut EditorApp as usize, app_address);

    assert_eq!(report.tracks_configured, 8);
    assert_eq!(report.distinct_track_patches, 8);
    assert!(report.loop_peak > 0.01);
    assert!(report.max_active_voices_observed >= 2);
    assert!(report.spectrogram_time_bins > 0);
    assert!(report.spectrogram_peak_db > -80.0);
    assert!(report.voice_panel_drawn);
    assert!(report.sfx_parameter_changed);
    assert!(report.sfx_triggered_over_music);
    assert!(report.music_continued_during_sfx);
    assert!(report.transport_playing_after);
    assert_eq!(app.live.transport, TransportStatus::Playing);
    assert_eq!(report.export_paths, expected);

    let paths = report.export_paths;

    // WAV checks.
    assert!(paths.wav.exists(), "WAV missing");
    let wav_bytes = fs::read(&paths.wav).unwrap();
    assert!(
        wav_bytes.len() > 10_000,
        "WAV bytes too small: {}",
        wav_bytes.len()
    );
    let disk_audio = RecordedAudio::from_wav_bytes(&wav_bytes).unwrap();
    assert_eq!(disk_audio.channels, 2);
    assert!(disk_audio.frames() > 10_000);
    assert!(!disk_audio.is_silent() && disk_audio.peak() > 0.01);
    let via_read = RecordedAudio::read_wav(&paths.wav).unwrap().unwrap();
    assert_eq!(via_read.frames(), disk_audio.frames());

    // SVG checks.
    for svg_path in [&paths.dashboard_svg, &paths.spectrogram_svg] {
        assert!(svg_path.exists());
        let text = fs::read_to_string(svg_path).unwrap();
        assert!(fs::metadata(svg_path).unwrap().len() > 50_000);
        assert!(text.contains("<svg") && text.contains("</svg>"));
        assert!(
            svg_tag_balance_ok(&text),
            "unbalanced SVG tags in {}",
            svg_path.display()
        );
        let elements = text.matches("<path").count() + text.matches("<rect").count();
        assert!(
            elements > 500,
            "only {elements} vector elements in {}",
            svg_path.display()
        );
    }

    // PNG checks.
    assert!(paths.dashboard_png.exists() && paths.spectrogram_png.exists());
    assert_png_has_rich_graphics(&paths.dashboard_png);
    assert_png_has_rich_graphics(&paths.spectrogram_png);

    println!(
        "Acceptance scenario and export verified files in {}",
        out_dir.display()
    );
}
