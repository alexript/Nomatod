use std::process::ExitCode;
use std::time::Duration;

use syringa_p::diagnostics::{
    DebugOverlay, DiagnosticsConfig, FrameMetrics, LogLevel, StructuredLogger,
};
use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::physics::{Aabb, Vec2};

pub fn run(arguments: &[String]) -> ExitCode {
    let config = match DiagnosticsConfig::from_args(arguments) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let mut logger = StructuredLogger::new(config.enabled, 16);
    logger.log(
        LogLevel::Error,
        "diagnostics.smoke",
        "simulated surface timeout",
        [("source".to_owned(), "timeout".to_owned())],
    );
    let mut metrics = FrameMetrics::new(120);
    metrics.record(
        Duration::from_secs_f64(1.0 / 60.0),
        Duration::from_millis(2),
        Duration::from_millis(4),
        false,
    );
    let stats = metrics.stats();
    let mut scene = Scene::new(
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        },
    );
    let overlay = DebugOverlay::new(config);
    overlay.collision(
        &mut scene,
        Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(1.0, 2.0)),
    );
    overlay.ai_path(&mut scene, &[Vec2::new(0.0, 0.0), Vec2::new(2.0, 1.0)]);
    if let Err(error) = scene.tessellate() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if config.enabled {
        if let Some(record) = logger.records().last() {
            println!(
                "Structured log: {:?} {} {} source={}",
                record.level, record.target, record.message, record.fields["source"]
            );
        }
    }
    println!(
        "Frame metrics: {:.2} FPS, {:.2} ms frame, {} ms update, {} ms render",
        stats.fps, stats.frame_ms, stats.update_ms, stats.render_ms
    );
    println!(
        "Diagnostics smoke passed: enabled={}, collisions={}, ai={}",
        config.enabled, config.show_collisions, config.show_ai
    );
    ExitCode::SUCCESS
}
