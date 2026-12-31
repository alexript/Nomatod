use std::collections::BTreeMap;
use std::time::Duration;

use crate::graphics::Color;
use crate::graphics::vector::Scene;
use crate::graphics::vector::{Paint, Stroke, Transform2, VectorPath, VectorPoint};
use crate::physics::{Aabb, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticsConfig {
    pub enabled: bool,
    pub show_metrics: bool,
    pub show_collisions: bool,
    pub show_ai: bool,
    pub show_audio: bool,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            enabled: cfg!(debug_assertions),
            show_metrics: true,
            show_collisions: false,
            show_ai: false,
            show_audio: false,
        }
    }
}

impl DiagnosticsConfig {
    pub fn from_args(arguments: &[String]) -> Result<Self, String> {
        let mut config = Self::default();
        for argument in arguments {
            match argument.as_str() {
                "--diagnostics" => config.enabled = true,
                "--no-diagnostics" => {
                    config.enabled = false;
                    config.show_metrics = false;
                    config.show_collisions = false;
                    config.show_ai = false;
                    config.show_audio = false;
                }
                "--metrics" => {
                    config.enabled = true;
                    config.show_metrics = true;
                }
                "--debug-collisions" => {
                    config.enabled = true;
                    config.show_collisions = true;
                }
                "--debug-ai" => {
                    config.enabled = true;
                    config.show_ai = true;
                }
                "--audio-debug-overlay" => {
                    config.enabled = true;
                    config.show_audio = true;
                }
                _ => return Err(format!("unknown diagnostics flag `{argument}`")),
            }
        }
        Ok(config)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    pub level: LogLevel,
    pub target: String,
    pub message: String,
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct StructuredLogger {
    enabled: bool,
    records: Vec<LogRecord>,
    next: usize,
}

impl StructuredLogger {
    pub fn new(enabled: bool, capacity: usize) -> Self {
        Self {
            enabled,
            records: Vec::with_capacity(capacity.max(1)),
            next: 0,
        }
    }

    pub fn log(
        &mut self,
        level: LogLevel,
        target: &str,
        message: &str,
        fields: impl IntoIterator<Item = (String, String)>,
    ) {
        if !self.enabled {
            return;
        }
        let record = LogRecord {
            level,
            target: target.to_owned(),
            message: message.to_owned(),
            fields: fields.into_iter().collect(),
        };
        if self.records.len() < self.records.capacity() {
            self.records.push(record);
        } else {
            self.records[self.next] = record;
        }
        self.next = (self.next + 1) % self.records.capacity();
    }

    pub fn records(&self) -> &[LogRecord] {
        &self.records
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    pub fps: f32,
    pub frame_ms: f32,
    pub update_ms: f32,
    pub render_ms: f32,
    pub dropped_lag_frames: u64,
}

#[derive(Debug, Clone)]
pub struct FrameMetrics {
    frames: Vec<Duration>,
    next: usize,
    count: usize,
    total_seconds: f64,
    last_update: Duration,
    last_render: Duration,
    dropped_lag_frames: u64,
}

impl FrameMetrics {
    pub fn new(capacity: usize) -> Self {
        Self {
            frames: vec![Duration::ZERO; capacity.max(1)],
            next: 0,
            count: 0,
            total_seconds: 0.0,
            last_update: Duration::ZERO,
            last_render: Duration::ZERO,
            dropped_lag_frames: 0,
        }
    }

    pub fn record(
        &mut self,
        frame: Duration,
        update: Duration,
        render: Duration,
        dropped_lag: bool,
    ) {
        let previous = self.frames[self.next];
        self.total_seconds -= previous.as_secs_f64();
        self.total_seconds += frame.as_secs_f64();
        self.frames[self.next] = frame;
        self.next = (self.next + 1) % self.frames.len();
        self.count = (self.count + 1).min(self.frames.len());
        self.last_update = update;
        self.last_render = render;
        if dropped_lag {
            self.dropped_lag_frames += 1;
        }
    }

    pub fn stats(&self) -> FrameStats {
        if self.count == 0 || self.total_seconds <= 0.0 {
            return FrameStats {
                dropped_lag_frames: self.dropped_lag_frames,
                ..FrameStats::default()
            };
        }
        let average = self.total_seconds / self.count as f64;
        FrameStats {
            fps: (1.0 / average) as f32,
            frame_ms: (average * 1000.0) as f32,
            update_ms: self.last_update.as_secs_f32() * 1000.0,
            render_ms: self.last_render.as_secs_f32() * 1000.0,
            dropped_lag_frames: self.dropped_lag_frames,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DebugOverlay {
    config: DiagnosticsConfig,
}

impl DebugOverlay {
    pub fn new(config: DiagnosticsConfig) -> Self {
        Self { config }
    }

    pub fn collision(&self, scene: &mut Scene, body: Aabb) {
        if !self.config.enabled || !self.config.show_collisions {
            return;
        }
        let path = VectorPath::rectangle(
            VectorPoint::new(body.min.x, body.min.y),
            VectorPoint::new(body.max.x, body.max.y),
        );
        scene.draw(
            path,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(1.0, 0.71, 0.28, 0.9),
                width: 0.03,
            }),
        );
    }

    pub fn ai_path(&self, scene: &mut Scene, points: &[Vec2]) {
        if !self.config.enabled || !self.config.show_ai || points.is_empty() {
            return;
        }
        let mut path = VectorPath::new(VectorPoint::new(points[0].x, points[0].y));
        for point in &points[1..] {
            path.line_to(VectorPoint::new(point.x, point.y));
        }
        scene.draw(
            path,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.33, 0.87, 0.88, 0.9),
                width: 0.025,
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logger_is_optional_and_keeps_structured_error_context() {
        let mut logger = StructuredLogger::new(false, 2);
        logger.log(LogLevel::Info, "test", "hidden", []);
        assert!(logger.records().is_empty());
        logger.set_enabled(true);
        logger.log(
            LogLevel::Error,
            "graphics",
            "surface acquire failed",
            [("source".to_owned(), "timeout".to_owned())],
        );
        assert_eq!(logger.records()[0].fields["source"], "timeout");
        assert_eq!(logger.records()[0].target, "graphics");
    }

    #[test]
    fn metrics_use_a_fixed_ring_and_report_average_fps() {
        let mut metrics = FrameMetrics::new(2);
        for _ in 0..4 {
            metrics.record(
                Duration::from_secs_f64(1.0 / 60.0),
                Duration::from_millis(2),
                Duration::from_millis(4),
                false,
            );
        }
        metrics.record(
            Duration::from_millis(20),
            Duration::from_millis(3),
            Duration::from_millis(5),
            true,
        );
        let stats = metrics.stats();
        assert!(stats.fps > 45.0 && stats.fps < 55.0);
        assert_eq!(stats.update_ms, 3.0);
        assert_eq!(stats.render_ms, 5.0);
        assert_eq!(stats.dropped_lag_frames, 1);
    }

    #[test]
    fn overlays_are_vector_commands_and_can_be_disabled() {
        let camera = crate::graphics::vector::Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let overlay = DebugOverlay::new(DiagnosticsConfig {
            enabled: true,
            show_metrics: true,
            show_collisions: true,
            show_ai: true,
            show_audio: false,
        });
        overlay.collision(
            &mut scene,
            Aabb::new(Vec2::new(0.0, 0.0), Vec2::new(1.0, 2.0)),
        );
        overlay.ai_path(&mut scene, &[Vec2::new(0.0, 0.0), Vec2::new(2.0, 1.0)]);
        assert_eq!(scene.commands.len(), 2);
        assert!(scene.tessellate().is_ok());
    }

    #[test]
    fn launch_flags_control_diagnostics() {
        let config = DiagnosticsConfig::from_args(&[
            "--debug-collisions".to_owned(),
            "--debug-ai".to_owned(),
        ])
        .unwrap();
        assert!(config.enabled && config.show_collisions && config.show_ai);
        let disabled = DiagnosticsConfig::from_args(&["--no-diagnostics".to_owned()]).unwrap();
        assert!(!disabled.enabled && !disabled.show_metrics);
        assert!(DiagnosticsConfig::from_args(&["--unknown".to_owned()]).is_err());
    }

    #[test]
    fn audio_overlay_flag_parses_and_resets_with_diagnostics() {
        let config = DiagnosticsConfig::from_args(&["--audio-debug-overlay".to_owned()]).unwrap();
        assert!(config.enabled && config.show_audio);
        let cleared = DiagnosticsConfig::from_args(&[
            "--audio-debug-overlay".to_owned(),
            "--no-diagnostics".to_owned(),
        ])
        .unwrap();
        assert!(!cleared.enabled && !cleared.show_audio);
    }
}
