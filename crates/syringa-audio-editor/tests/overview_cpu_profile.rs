use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use syringa_audio_editor::EditorApp;
use syringa_p::audio::spectrogram::{SpectrogramAnalyzer, SpectrogramConfig};
use syringa_p::graphics::OffscreenSceneRenderer;
use syringa_p::graphics::text::VectorFont;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::graphics::{Color, GraphicsError};

#[derive(Serialize)]
struct Timing {
    iterations: usize,
    mean_ns: u64,
    p99_ns: u64,
    max_ns: u64,
    samples_ns: Vec<u64>,
}

impl Timing {
    fn measure(iterations: usize, mut operation: impl FnMut()) -> Self {
        let mut samples_ns = Vec::with_capacity(iterations);
        for _ in 0..iterations {
            let started = Instant::now();
            operation();
            samples_ns.push(started.elapsed().as_nanos().min(u64::MAX as u128) as u64);
        }
        let total = samples_ns.iter().sum::<u64>();
        let mut sorted = samples_ns.clone();
        sorted.sort_unstable();
        Self {
            iterations,
            mean_ns: total / samples_ns.len().max(1) as u64,
            p99_ns: sorted
                .get(sorted.len().saturating_sub(1) * 99 / 100)
                .copied()
                .unwrap_or(0),
            max_ns: sorted.last().copied().unwrap_or(0),
            samples_ns,
        }
    }
}

#[derive(Serialize)]
struct OverviewProfile {
    label: String,
    sample_rate: u32,
    advance_block_frames: usize,
    advance_samples_total: u64,
    spectrogram_input_frames: usize,
    scene_vertices: usize,
    scene_indices: usize,
    advance_frames_512: Timing,
    spectrogram_1024_hop_512: Timing,
    refresh_visualizations: Timing,
    overview_scene_build: Timing,
    overview_tessellation: Timing,
    offscreen_upload_render_readback: Option<Timing>,
    gpu_error: Option<String>,
}

fn overview_scene(app: &EditorApp, font: &VectorFont<'_>) -> Scene {
    let mut scene = Scene::new(
        Color::rgba(0.035, 0.047, 0.075, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        },
    );
    app.draw(font, &mut scene);
    scene
}

fn write_report(report: &OverviewProfile) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|path| path.parent())
        .unwrap()
        .join("target/audio-diagnostics/overview-worker");
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join(format!("{}.json", report.label));
    std::fs::write(&path, serde_json::to_vec_pretty(report).unwrap()).unwrap();
    path
}

#[test]
#[ignore = "explicit CPU/GPU timing profile; writes target/audio-diagnostics/overview-worker"]
fn profile_live_audio_and_overview() {
    let label = std::env::var("NOMATOD_OVERVIEW_PROFILE_LABEL").unwrap_or_else(|_| "latest".into());
    let mut app = EditorApp::new(false).unwrap();
    app.transport_play_pause();
    app.advance_live(0.5);
    let samples_before = app.live.sequencer.total_samples();
    let advance = Timing::measure(64, || {
        let chunk = app.live.advance_frames(512);
        assert_eq!(chunk.frames(), 512);
    });
    let advance_samples_total = app.live.sequencer.total_samples() - samples_before;
    assert_eq!(advance_samples_total, 64 * 512);

    let input = app.current_graph_window().left.to_vec();
    let config = SpectrogramConfig {
        sample_rate: app.live.sample_rate,
        fft_size: 1024,
        hop_size: 512,
        ..SpectrogramConfig::default()
    };
    let mut analyzer = SpectrogramAnalyzer::new();
    let spectrogram = Timing::measure(16, || {
        let view = analyzer.from_samples(&input, &config);
        assert!(!view.matrix.levels_db.is_empty());
    });
    let refresh = Timing::measure(16, || app.refresh_visualizations());

    let font = VectorFont::neurocast().unwrap();
    let scene_build = Timing::measure(16, || {
        let scene = overview_scene(&app, &font);
        std::hint::black_box(scene);
    });
    let tessellation = Timing::measure(16, || {
        let scene = overview_scene(&app, &font);
        let mesh = scene.tessellate().unwrap();
        std::hint::black_box(mesh);
    });
    let scene = overview_scene(&app, &font);
    let mesh = scene.tessellate().unwrap();
    let scene_vertices = mesh.vertices.len();
    let scene_indices = mesh.indices.len();
    drop(mesh);

    let (gpu, gpu_error) = match OffscreenSceneRenderer::new(1280, 720) {
        Ok(mut renderer) => {
            let timing = Timing::measure(3, || {
                let scene = overview_scene(&app, &font);
                let frame = renderer.render_scene_rgba8(&scene).unwrap();
                assert_eq!(frame.rgba.len(), 1280 * 720 * 4);
            });
            (Some(timing), None)
        }
        Err(GraphicsError::RequestAdapter(error)) => (None, Some(error.to_string())),
        Err(error) => panic!("offscreen renderer failed: {error}"),
    };
    let report = OverviewProfile {
        label,
        sample_rate: app.live.sample_rate,
        advance_block_frames: 512,
        advance_samples_total,
        spectrogram_input_frames: input.len(),
        scene_vertices,
        scene_indices,
        advance_frames_512: advance,
        spectrogram_1024_hop_512: spectrogram,
        refresh_visualizations: refresh,
        overview_scene_build: scene_build,
        overview_tessellation: tessellation,
        offscreen_upload_render_readback: gpu,
        gpu_error,
    };
    let path = write_report(&report);
    println!("Overview profile saved to {}", path.display());
}
