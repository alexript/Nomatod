//! Vector graphics, cameras, runtime effects, and the `wgpu` renderer.
//!
//! Games normally access rendering through [`crate::app::run_game`]. Construct a
//! [`vector::Scene`] with paths and paints; the renderer tessellates it and presents
//! it through the active GPU surface. [`layers::BatchedScene`] is the pre-tessellated
//! alternative for cached geometry.

pub mod camera;
pub mod effects;
pub mod layers;
pub mod neurocast;
pub mod offscreen;
pub mod parallax;
mod postprocess;
mod screenshot;
pub mod shadows;
pub mod text;
pub mod ui;
pub mod vector;
mod vector_gpu;

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use wgpu::{
    CreateSurfaceError, PresentMode, RequestAdapterError, RequestDeviceError, SurfaceError,
};
use winit::window::Window;

use crate::app::WindowSize;
use effects::ScreenEffects;
use layers::BatchedScene;
pub use offscreen::{OffscreenFrame, OffscreenSceneRenderer};
use postprocess::PostProcessGpu;
pub use screenshot::SceneScreenshotWriter;
use vector::{Camera2, Scene, VectorMesh, VectorPoint};
pub use vector::{save_scene_svg, scene_to_svg};
use vector_gpu::VectorGpu;

/// Linear RGBA color used by vector vertices and render targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    /// Creates a color from red, green, blue, and alpha components.
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

impl From<Color> for wgpu::Color {
    fn from(color: Color) -> Self {
        Self {
            r: f64::from(color.r),
            g: f64::from(color.g),
            b: f64::from(color.b),
            a: f64::from(color.a),
        }
    }
}

/// Result of attempting to present one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderOutcome {
    /// A frame was submitted and presented.
    Presented,
    /// Rendering was skipped because the surface was unavailable or had zero size.
    Skipped,
}

/// GPU initialization, vector tessellation, or surface presentation failure.
#[derive(Debug)]
pub enum GraphicsError {
    /// The native window surface could not be created.
    CreateSurface(CreateSurfaceError),
    /// No compatible GPU adapter was available.
    RequestAdapter(RequestAdapterError),
    /// The selected adapter could not create a device and queue.
    RequestDevice(RequestDeviceError),
    /// Vector paths could not be tessellated.
    Vector(vector::VectorError),
    /// A named GPU surface operation failed.
    Surface {
        operation: &'static str,
        source: SurfaceError,
    },
    /// Offscreen rendering, readback, or PNG encoding failure.
    Offscreen(String),
}

impl fmt::Display for GraphicsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSurface(error) => {
                write!(formatter, "failed to create GPU surface: {error}")
            }
            Self::RequestAdapter(error) => {
                write!(formatter, "failed to select GPU adapter: {error}")
            }
            Self::RequestDevice(error) => write!(formatter, "failed to create GPU device: {error}"),
            Self::Vector(error) => write!(formatter, "vector scene failed: {error}"),
            Self::Surface { operation, source } => {
                write!(formatter, "GPU surface failed during {operation}: {source}")
            }
            Self::Offscreen(message) => write!(formatter, "offscreen rendering failed: {message}"),
        }
    }
}

impl Error for GraphicsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CreateSurface(error) => Some(error),
            Self::RequestAdapter(error) => Some(error),
            Self::RequestDevice(error) => Some(error),
            Self::Vector(error) => Some(error),
            Self::Surface { source, .. } => Some(source),
            Self::Offscreen(_) => None,
        }
    }
}

/// `wgpu` surface renderer for clear-only frames and vector meshes.
///
/// Instances are created and recovered by the application loop. Lost and outdated
/// surfaces are reconfigured automatically; zero-sized surfaces skip presentation.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    size: WindowSize,
    vector: VectorGpu,
    postprocess: PostProcessGpu,
}

impl Renderer {
    pub(crate) fn new(window: Arc<Window>, size: WindowSize) -> Result<Self, GraphicsError> {
        pollster::block_on(Self::create(window, size))
    }

    async fn create(window: Arc<Window>, size: WindowSize) -> Result<Self, GraphicsError> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window)
            .map_err(GraphicsError::CreateSurface)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .map_err(GraphicsError::RequestAdapter)?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(GraphicsError::RequestDevice)?;
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .or_else(|| capabilities.formats.first().copied())
            .ok_or(GraphicsError::Surface {
                operation: "format selection",
                source: SurfaceError::Other,
            })?;
        let present_mode = if capabilities.present_modes.contains(&PresentMode::Fifo) {
            PresentMode::Fifo
        } else {
            capabilities
                .present_modes
                .first()
                .copied()
                .unwrap_or(PresentMode::Fifo)
        };
        let alpha_mode = capabilities
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let configuration = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: Vec::new(),
        };
        let vector = VectorGpu::new(&device, format, configuration.width, configuration.height);
        let postprocess =
            PostProcessGpu::new(&device, format, configuration.width, configuration.height);
        let renderer = Self {
            surface,
            device,
            queue,
            configuration,
            size,
            vector,
            postprocess,
        };
        if size.width > 0 && size.height > 0 {
            renderer.configure();
        }
        Ok(renderer)
    }

    /// Resizes render targets and reconfigures a non-zero-sized surface.
    pub fn resize(&mut self, size: WindowSize) {
        self.size = size;
        self.configuration.width = size.width.max(1);
        self.configuration.height = size.height.max(1);
        self.vector.resize(
            &self.device,
            self.configuration.format,
            self.configuration.width,
            self.configuration.height,
        );
        self.postprocess.resize(
            &self.device,
            self.configuration.width,
            self.configuration.height,
        );
        if size.width > 0 && size.height > 0 {
            self.configure();
        }
    }

    pub(crate) fn device_handles(&self) -> (wgpu::Device, wgpu::Queue) {
        (self.device.clone(), self.queue.clone())
    }

    /// Presents a frame filled with `clear`.
    pub fn render(&mut self, clear: Color) -> Result<RenderOutcome, GraphicsError> {
        self.render_internal(clear, None, ScreenEffects::default())
    }

    /// Tessellates and presents a vector scene with its camera and screen effects.
    pub fn render_scene(&mut self, scene: &Scene) -> Result<RenderOutcome, GraphicsError> {
        let mesh = scene.tessellate().map_err(GraphicsError::Vector)?;
        self.render_internal(scene.clear, Some((scene.camera, &mesh)), scene.effects)
    }

    /// Presents a scene using a mesh already built from identical vector commands.
    pub fn render_mesh(
        &mut self,
        scene: &Scene,
        mesh: &VectorMesh,
    ) -> Result<RenderOutcome, GraphicsError> {
        self.render_internal(scene.clear, Some((scene.camera, mesh)), scene.effects)
    }

    /// Presents a previously tessellated and batched vector scene.
    pub fn render_batch(&mut self, batch: &BatchedScene) -> Result<RenderOutcome, GraphicsError> {
        self.render_internal(
            batch.clear,
            Some((batch.camera, &batch.mesh)),
            batch.effects,
        )
    }

    fn render_internal(
        &mut self,
        clear: Color,
        content: Option<(Camera2, &VectorMesh)>,
        effects: ScreenEffects,
    ) -> Result<RenderOutcome, GraphicsError> {
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(RenderOutcome::Skipped);
        }
        if let Some((camera, mesh)) = content {
            self.vector.prepare(
                &self.device,
                &self.queue,
                camera,
                VectorPoint::new(self.size.width as f32, self.size.height as f32),
                mesh,
            );
        }
        let use_postprocess = content.is_some() && effects.is_active();
        if use_postprocess {
            self.postprocess.prepare(
                &self.queue,
                self.configuration.width,
                self.configuration.height,
                effects,
            );
        }
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                self.configure();
                self.surface
                    .get_current_texture()
                    .map_err(|source| GraphicsError::Surface {
                        operation: "reacquire after surface reconfiguration",
                        source,
                    })?
            }
            Err(SurfaceError::Timeout) => return Ok(RenderOutcome::Skipped),
            Err(source @ (SurfaceError::OutOfMemory | SurfaceError::Other)) => {
                return Err(GraphicsError::Surface {
                    operation: "acquire frame",
                    source,
                });
            }
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("syringa-p vector encoder"),
            });
        {
            let (target, resolve_target) = if use_postprocess {
                (self.vector.msaa_view(), Some(self.postprocess.scene_view()))
            } else if content.is_some() {
                (self.vector.msaa_view(), Some(&view))
            } else {
                (&view, None)
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("syringa-p vector pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear.into()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if content.is_some() {
                self.vector.draw(&mut pass);
            }
        }
        if use_postprocess {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("syringa-p screen-space effects pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear.into()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.postprocess.draw(&mut pass);
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        Ok(RenderOutcome::Presented)
    }

    fn configure(&self) {
        self.surface.configure(&self.device, &self.configuration);
    }
}
