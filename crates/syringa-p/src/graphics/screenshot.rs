//! Reusable final-scene PNG capture with lazy GPU initialization.

use std::path::{Path, PathBuf};

use super::GraphicsError;
use super::offscreen::OffscreenSceneRenderer;
use super::vector::Scene;

pub struct SceneScreenshotWriter {
    directory: PathBuf,
    renderer: Option<OffscreenSceneRenderer>,
    sequence: u64,
}

impl SceneScreenshotWriter {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            renderer: None,
            sequence: 0,
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Renders the final scene through MSAA/post-process and writes a sequenced PNG.
    pub fn write_scene(
        &mut self,
        scene: &Scene,
        state_label: &str,
        width: u32,
        height: u32,
    ) -> Result<PathBuf, GraphicsError> {
        if width == 0 || height == 0 {
            return Err(GraphicsError::Offscreen(
                "cannot capture a zero-sized window".to_owned(),
            ));
        }
        if self.renderer.is_none() {
            self.renderer = Some(OffscreenSceneRenderer::new(width, height)?);
        }
        let renderer = self.renderer.as_mut().expect("renderer initialized");
        renderer.resize(width, height)?;
        self.sequence = self.sequence.wrapping_add(1).max(1);
        let path = self.directory.join(format!(
            "{:05}-{}.png",
            self.sequence,
            sanitized_label(state_label)
        ));
        renderer.save_scene_png(scene, &path)?;
        Ok(path)
    }

    pub fn write_scene_with_device(
        &mut self,
        scene: &Scene,
        state_label: &str,
        width: u32,
        height: u32,
        device: wgpu::Device,
        queue: wgpu::Queue,
    ) -> Result<PathBuf, GraphicsError> {
        if self.renderer.is_none() {
            self.renderer = Some(OffscreenSceneRenderer::from_device(
                device, queue, width, height,
            )?);
        }
        self.write_scene(scene, state_label, width, height)
    }
}

fn sanitized_label(label: &str) -> String {
    let label: String = label
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    let label = label.trim_matches('_');
    if label.is_empty() {
        "frame".to_owned()
    } else {
        label.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Color;
    use crate::graphics::offscreen::offscreen_test_lock;
    use crate::graphics::vector::{Camera2, VectorPoint};

    #[test]
    fn screenshot_writer_produces_non_empty_png_with_window_dimensions() {
        let _guard = offscreen_test_lock();
        let directory =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots/writer-test");
        let mut writer = SceneScreenshotWriter::new(&directory);
        let mut scene = Scene::new(
            Color::rgba(0.02, 0.04, 0.08, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(320.0, 200.0),
                world_height: 10.0,
            },
        );
        scene.effects.glow_intensity = 0.5;
        let path = writer
            .write_scene(&scene, "main menu", 320, 200)
            .expect("screenshot render");
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0_u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (320, 200));
        assert!(pixels.iter().any(|value| *value != 0));

        let resized = writer
            .write_scene(&scene, "paused", 640, 400)
            .expect("resize reuses the device");
        let bytes = std::fs::read(resized).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0_u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (640, 400));
    }
}
