//! Headless offscreen rendering of vector `Scene` values through the engine `wgpu` pipeline.

use std::path::{Path, PathBuf};

use super::GraphicsError;
use super::effects::ScreenEffects;
use super::postprocess::PostProcessGpu;
use super::vector::{Scene, VectorPoint};
use super::vector_gpu::VectorGpu;

const BYTES_PER_PIXEL: u32 = 4;

/// Raw tightly-packed RGBA8 offscreen render result.
#[derive(Debug, Clone, PartialEq)]
pub struct OffscreenFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl OffscreenFrame {
    pub fn to_png_bytes(&self) -> Result<Vec<u8>, GraphicsError> {
        if self.width == 0 || self.height == 0 {
            return Err(GraphicsError::Offscreen(
                "zero-sized frame cannot encode PNG".to_owned(),
            ));
        }
        if self.rgba.len() != (self.width as usize) * (self.height as usize) * 4 {
            return Err(GraphicsError::Offscreen(
                "RGBA buffer length does not match frame dimensions".to_owned(),
            ));
        }
        let mut out = Vec::with_capacity(self.rgba.len() / 2 + 256);
        {
            let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|error| GraphicsError::Offscreen(format!("PNG header: {error}")))?;
            writer
                .write_image_data(&self.rgba)
                .map_err(|error| GraphicsError::Offscreen(format!("PNG pixels: {error}")))?;
        }
        Ok(out)
    }

    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), GraphicsError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| GraphicsError::Offscreen(format!("create output dir: {error}")))?;
        }
        std::fs::write(path, self.to_png_bytes()?)
            .map_err(|error| GraphicsError::Offscreen(format!("write PNG file: {error}")))
    }
}

/// Reusable headless renderer using the same `VectorGpu`/`PostProcessGpu` pipeline as `Renderer`.
pub struct OffscreenSceneRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    vector: VectorGpu,
    postprocess: PostProcessGpu,
    target: wgpu::Texture,
    target_view: wgpu::TextureView,
    readback: wgpu::Buffer,
    width: u32,
    height: u32,
    padded_bytes_per_row: u32,
}

impl OffscreenSceneRenderer {
    pub fn new(width: u32, height: u32) -> Result<Self, GraphicsError> {
        if width == 0 || height == 0 {
            return Err(GraphicsError::Offscreen(
                "offscreen dimensions must be non-zero".to_owned(),
            ));
        }
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let primary_options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        };
        let adapter = match pollster::block_on(instance.request_adapter(&primary_options)) {
            Ok(adapter) => adapter,
            Err(_) => {
                let fallback_options = wgpu::RequestAdapterOptions {
                    force_fallback_adapter: true,
                    ..primary_options
                };
                pollster::block_on(instance.request_adapter(&fallback_options))
                    .map_err(GraphicsError::RequestAdapter)?
            }
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(GraphicsError::RequestDevice)?;

        Self::from_device(device, queue, width, height)
    }

    /// Uses existing device handles, avoiding a second device beside a native window renderer.
    pub fn from_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Result<Self, GraphicsError> {
        if width == 0 || height == 0 {
            return Err(GraphicsError::Offscreen(
                "offscreen dimensions must be non-zero".to_owned(),
            ));
        }
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let vector = VectorGpu::new(&device, format, width, height);
        let postprocess = PostProcessGpu::new(&device, format, width, height);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("syringa-p offscreen target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let unpadded_bytes_per_row = width * BYTES_PER_PIXEL;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("syringa-p offscreen readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            vector,
            postprocess,
            target,
            target_view,
            readback,
            width,
            height,
            padded_bytes_per_row,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), GraphicsError> {
        if width == 0 || height == 0 {
            return Err(GraphicsError::Offscreen(
                "offscreen dimensions must be non-zero".to_owned(),
            ));
        }
        if (width, height) == self.size() {
            return Ok(());
        }
        self.vector.resize(
            &self.device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
        );
        self.postprocess.resize(&self.device, width, height);
        self.width = width;
        self.height = height;
        let unpadded_bytes_per_row = width * BYTES_PER_PIXEL;
        self.padded_bytes_per_row = unpadded_bytes_per_row
            .div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        self.target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("syringa-p offscreen target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.target_view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        self.readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("syringa-p offscreen readback"),
            size: u64::from(self.padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(())
    }

    pub fn render_scene_rgba8(&mut self, scene: &Scene) -> Result<OffscreenFrame, GraphicsError> {
        let mesh = scene.tessellate().map_err(GraphicsError::Vector)?;
        self.vector.prepare(
            &self.device,
            &self.queue,
            scene.camera,
            VectorPoint::new(self.width as f32, self.height as f32),
            &mesh,
        );
        let effects: ScreenEffects = scene.effects;
        let use_postprocess = effects.is_active();
        if use_postprocess {
            self.postprocess
                .prepare(&self.queue, self.width, self.height, effects);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("syringa-p offscreen vector encoder"),
            });
        {
            let (target, resolve_target) = if use_postprocess {
                (self.vector.msaa_view(), Some(self.postprocess.scene_view()))
            } else {
                (self.vector.msaa_view(), Some(&self.target_view))
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("syringa-p offscreen vector pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(scene.clear.into()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.vector.draw(&mut pass);
        }
        if use_postprocess {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("syringa-p offscreen postprocess pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(scene.clear.into()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.postprocess.draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let (sender, receiver) = std::sync::mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device
            .poll(wgpu::PollType::Wait)
            .map_err(|error| GraphicsError::Offscreen(format!("device poll: {error:?}")))?;
        receiver
            .recv()
            .map_err(|error| GraphicsError::Offscreen(format!("map callback: {error}")))?
            .map_err(|error| GraphicsError::Offscreen(format!("map readback: {error}")))?;

        let mapped = self.readback.get_mapped_range(..);
        let row_bytes = (self.width * BYTES_PER_PIXEL) as usize;
        let mut rgba = vec![0_u8; row_bytes * self.height as usize];
        for row in 0..self.height as usize {
            let src_start = row * self.padded_bytes_per_row as usize;
            let dst_start = row * row_bytes;
            rgba[dst_start..dst_start + row_bytes]
                .copy_from_slice(&mapped[src_start..src_start + row_bytes]);
        }
        drop(mapped);
        self.readback.unmap();

        Ok(OffscreenFrame {
            width: self.width,
            height: self.height,
            rgba,
        })
    }

    pub fn render_scene_png(&mut self, scene: &Scene) -> Result<Vec<u8>, GraphicsError> {
        self.render_scene_rgba8(scene)?.to_png_bytes()
    }

    pub fn save_scene_png(
        &mut self,
        scene: &Scene,
        path: impl AsRef<Path>,
    ) -> Result<PathBuf, GraphicsError> {
        let path = path.as_ref();
        let frame = self.render_scene_rgba8(scene)?;
        frame.write_png(path)?;
        Ok(path.to_path_buf())
    }
}

/// Serializes headless GPU tests in one test binary: concurrent wgpu device creation can crash some drivers.
#[cfg(test)]
pub(crate) fn offscreen_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::audio::spectrogram::{
        SpectrogramAnalyzer, SpectrogramConfig, SpectrogramSceneOptions,
    };
    use crate::graphics::Color;
    use crate::graphics::text::{TextRun, TextStyle, VectorFont};
    use crate::graphics::vector::{
        Camera2, Fill, Paint, Stroke, Transform2, VectorPath, save_scene_svg, scene_to_svg,
    };

    fn diagnostics_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/export-smoke")
    }

    /// Compact well-formed XML stack checker honoring quotes and self-closing tags.
    fn assert_well_formed_xml(svg: &str) {
        assert!(svg.starts_with("<svg ") && svg.trim_end().ends_with("</svg>"));
        assert!(!svg.contains("NaN") && !svg.contains("inf"));
        let bytes = svg.as_bytes();
        let mut stack: Vec<String> = Vec::new();
        let mut index = 0_usize;
        while index < bytes.len() {
            if bytes[index] != b'<' {
                index += 1;
                continue;
            }
            let end = (index + 1..bytes.len())
                .find(|&i| bytes[i] == b'>')
                .expect("tag close '>' exists");
            let inner = &svg[index + 1..end];
            index = end + 1;
            if inner.starts_with('!') || inner.starts_with('?') {
                continue;
            }
            if let Some(rest) = inner.strip_prefix('/') {
                let name = rest.trim();
                assert_eq!(
                    stack.pop().as_deref(),
                    Some(name),
                    "mismatched closing </{name}>"
                );
            } else {
                let trimmed = inner.trim_end();
                if trimmed.ends_with('/') {
                    continue;
                }
                let name: String = trimmed.chars().take_while(|c| !c.is_whitespace()).collect();
                assert!(!name.is_empty());
                stack.push(name);
            }
        }
        assert!(stack.is_empty(), "unclosed tags: {stack:?}");
    }

    fn decode_png_rgba(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("PNG info decodes");
        assert_eq!(reader.info().color_type, png::ColorType::Rgba);
        assert_eq!(reader.info().bit_depth, png::BitDepth::Eight);
        let mut out = vec![0_u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut out).expect("PNG frame decodes");
        out.truncate(info.buffer_size());
        (info.width, info.height, out)
    }

    #[test]
    fn scene_svg_and_offscreen_png_export_are_valid_and_match_colors() {
        let _guard = super::offscreen_test_lock();
        let mut scene = Scene::new(
            Color::rgba(0.05, 0.1, 0.2, 1.0),
            Camera2 {
                center: VectorPoint::new(0.0, 0.0),
                viewport: VectorPoint::new(320.0, 200.0),
                world_height: 10.0,
            },
        );
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(-2.0, -2.0), VectorPoint::new(2.0, 2.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.95, 0.1, 0.1, 0.9),
            }),
        );
        scene.draw(
            VectorPath::circle(VectorPoint::new(4.0, 1.5), 1.0),
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(0.1, 0.95, 0.2, 1.0),
                width: 0.15,
            }),
        );
        let font = VectorFont::neurocast().unwrap();
        TextRun {
            origin: VectorPoint::new(-7.0, 3.6),
            color: Color::rgba(0.95, 0.95, 0.95, 1.0),
            style: TextStyle {
                font_size: 0.8,
                ..TextStyle::default()
            },
        }
        .draw(&font, &mut scene, "SVG & PNG <test>");

        let svg = scene_to_svg(&scene, 320, 200);
        assert_well_formed_xml(&svg);
        assert_eq!(
            svg.matches("<path ").count(),
            scene.commands.len(),
            "one path per draw command"
        );

        let mut renderer = OffscreenSceneRenderer::new(320, 200).expect("offscreen renderer");
        let frame = renderer
            .render_scene_rgba8(&scene)
            .expect("offscreen render");
        assert_eq!(frame.rgba.len(), 320 * 200 * 4);
        let pixel_at = |x: u32, y: u32| -> [u8; 4] {
            let idx = ((y * 320 + x) * 4) as usize;
            [
                frame.rgba[idx],
                frame.rgba[idx + 1],
                frame.rgba[idx + 2],
                frame.rgba[idx + 3],
            ]
        };
        let center = pixel_at(160, 100);
        let corner = pixel_at(5, 5);
        assert!(
            center[0] > 180 && center[0] - center[1] > 120,
            "center red rect pixel: {center:?}"
        );
        assert!(
            u16::from(corner[2]) > u16::from(corner[0]) * 3 / 2 && corner[0] < 90,
            "corner clear pixel: {corner:?}"
        );

        let png_bytes = frame.to_png_bytes().unwrap();
        let (w, h, decoded) = decode_png_rgba(&png_bytes);
        assert_eq!((w, h), (320, 200));
        assert_eq!(decoded.len(), 320 * 200 * 4);
        let decoded_distinct = decoded.chunks_exact(4).any(|px| px != &decoded[..4]);
        assert!(decoded_distinct);

        // Reuse the same renderer for a second scene with different content.
        let mut second_scene = Scene::new(Color::rgba(0.5, 0.5, 0.5, 1.0), scene.camera);
        second_scene.draw(
            VectorPath::rectangle(VectorPoint::new(-4.0, -4.0), VectorPoint::new(4.0, 4.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.1, 0.2, 0.95, 1.0),
            }),
        );
        let second_png = renderer.render_scene_png(&second_scene).unwrap();
        let (_, _, decoded2) = decode_png_rgba(&second_png);
        let mid = ((200 / 2 * 320 + 160) * 4) as usize;
        assert!(decoded2[mid + 2] > 150 && decoded2[mid] < 90);

        // Persist into diagnostics dir and reload both formats from disk.
        let out_dir = diagnostics_dir();
        std::fs::create_dir_all(&out_dir).unwrap();
        let svg_path = out_dir.join("primitives-export.svg");
        let png_path = out_dir.join("primitives-export.png");
        save_scene_svg(&scene, 320, 200, &svg_path).unwrap();
        renderer.save_scene_png(&scene, &png_path).unwrap();
        assert_well_formed_xml(&std::fs::read_to_string(&svg_path).unwrap());
        let disk_png = std::fs::read(&png_path).unwrap();
        assert_eq!(decode_png_rgba(&disk_png).0, 320);

        let temp_dir = std::env::temp_dir().join(format!(
            "syringa-p-export-test-{}-{}",
            std::process::id(),
            scene.commands.len()
        ));
        save_scene_svg(&scene, 320, 200, temp_dir.join("nested/a.svg")).unwrap();
        assert!(temp_dir.join("nested/a.svg").exists());
        std::fs::remove_dir_all(&temp_dir).ok();
    }

    #[test]
    fn spectrogram_scene_exports_valid_svg_and_offscreen_png() {
        let _guard = super::offscreen_test_lock();
        let samples: Vec<f32> = (0..24_000).map(|i| (i as f32 * 0.07).sin() * 0.5).collect();
        let view = SpectrogramAnalyzer::new().from_samples(&samples, &SpectrogramConfig::default());
        let font = VectorFont::neurocast().unwrap();
        let options = SpectrogramSceneOptions {
            width: 640.0,
            height: 400.0,
            max_columns: 96,
            max_rows: 40,
            ..SpectrogramSceneOptions::default()
        };
        let scene = view.to_scene(&font, &options);
        let svg = scene_to_svg(&scene, 640, 400);
        assert_well_formed_xml(&svg);

        let mut renderer = OffscreenSceneRenderer::new(640, 400).unwrap();
        let png_bytes = renderer.render_scene_png(&scene).unwrap();
        let (w, h, rgba) = decode_png_rgba(&png_bytes);
        assert_eq!((w, h), (640, 400));
        let out_dir = diagnostics_dir();
        std::fs::create_dir_all(&out_dir).unwrap();
        save_scene_svg(&scene, 640, 400, out_dir.join("spectrogram-export.svg")).unwrap();
        std::fs::write(out_dir.join("spectrogram-export.png"), &png_bytes).unwrap();

        // Distinct color palette (heatmap renders multiple distinct RGB values).
        let mut palette = std::collections::BTreeSet::new();
        for pixel in rgba.chunks_exact(4) {
            palette.insert((pixel[0], pixel[1], pixel[2]));
            if palette.len() > 40 {
                break;
            }
        }
        assert!(
            palette.len() > 20,
            "expected rich heatmap colors, got {}",
            palette.len()
        );
    }
}
