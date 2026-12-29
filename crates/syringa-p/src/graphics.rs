use std::error::Error;
use std::fmt;
use std::sync::Arc;

use wgpu::{
    CreateSurfaceError, PresentMode, RequestAdapterError, RequestDeviceError, SurfaceError,
};
use winit::window::Window;

use crate::app::WindowSize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderOutcome {
    Presented,
    Skipped,
}

#[derive(Debug)]
pub enum GraphicsError {
    CreateSurface(CreateSurfaceError),
    RequestAdapter(RequestAdapterError),
    RequestDevice(RequestDeviceError),
    Surface {
        operation: &'static str,
        source: SurfaceError,
    },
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
            Self::Surface { operation, source } => {
                write!(formatter, "GPU surface failed during {operation}: {source}")
            }
        }
    }
}

impl Error for GraphicsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CreateSurface(error) => Some(error),
            Self::RequestAdapter(error) => Some(error),
            Self::RequestDevice(error) => Some(error),
            Self::Surface { source, .. } => Some(source),
        }
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    configuration: wgpu::SurfaceConfiguration,
    size: WindowSize,
}

impl Renderer {
    #[expect(dead_code)]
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
        let renderer = Self {
            surface,
            device,
            queue,
            configuration,
            size,
        };
        if size.width > 0 && size.height > 0 {
            renderer.configure();
        }
        Ok(renderer)
    }

    pub fn resize(&mut self, size: WindowSize) {
        self.size = size;
        self.configuration.width = size.width.max(1);
        self.configuration.height = size.height.max(1);
        if size.width > 0 && size.height > 0 {
            self.configure();
        }
    }

    pub fn render(&mut self, clear: Color) -> Result<RenderOutcome, GraphicsError> {
        if self.size.width == 0 || self.size.height == 0 {
            return Ok(RenderOutcome::Skipped);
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
                label: Some("syringa-p clear encoder"),
            });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("syringa-p clear pass"),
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
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        Ok(RenderOutcome::Presented)
    }

    fn configure(&self) {
        self.surface.configure(&self.device, &self.configuration);
    }
}
