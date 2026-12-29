use std::error::Error;
use std::fmt;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::error::{EventLoopError, OsError};
use winit::event::WindowEvent as WinitWindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

use crate::graphics::{Color, GraphicsError, RenderOutcome, Renderer};

const CLEAR_COLOR: Color = Color::rgba(0.015, 0.02, 0.035, 1.0);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    pub title: String,
    pub size: WindowSize,
    pub resizable: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "syringa-p".to_owned(),
            size: WindowSize::new(1280, 720),
            resizable: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

impl WindowSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    pub size: WindowSize,
    pub focused: bool,
    pub suspended: bool,
    pub close_requested: bool,
}

impl WindowState {
    fn new(size: WindowSize) -> Self {
        Self {
            size,
            focused: false,
            suspended: true,
            close_requested: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    Created,
    FocusChanged(bool),
    Resized(WindowSize),
    Suspended,
    Resumed,
    CloseRequested,
    RedrawRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Continue,
    Exit,
    Resize(WindowSize),
    SetMinimized(bool),
}

#[derive(Debug)]
pub enum WindowError {
    EventLoop(EventLoopError),
    CreateWindow(OsError),
    Graphics(GraphicsError),
}

impl fmt::Display for WindowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(error) => write!(formatter, "window event loop failed: {error}"),
            Self::CreateWindow(error) => write!(formatter, "failed to create window: {error}"),
            Self::Graphics(error) => write!(formatter, "graphics failed: {error}"),
        }
    }
}

impl Error for WindowError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EventLoop(error) => Some(error),
            Self::CreateWindow(error) => Some(error),
            Self::Graphics(error) => Some(error),
        }
    }
}

pub fn run_window<F>(config: WindowConfig, handler: F) -> Result<(), WindowError>
where
    F: FnMut(PlatformEvent, &WindowState) -> WindowAction + 'static,
{
    let event_loop = EventLoop::new().map_err(WindowError::EventLoop)?;
    let state = WindowState::new(config.size);
    let mut application = WindowApplication {
        config,
        state,
        handler,
        window: None,
        renderer: None,
        error: None,
    };
    event_loop
        .run_app(&mut application)
        .map_err(WindowError::EventLoop)?;
    if let Some(error) = application.error {
        Err(error)
    } else {
        Ok(())
    }
}

struct WindowApplication<F> {
    config: WindowConfig,
    state: WindowState,
    handler: F,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    error: Option<WindowError>,
}

impl<F> WindowApplication<F>
where
    F: FnMut(PlatformEvent, &WindowState) -> WindowAction,
{
    fn dispatch(&mut self, event: PlatformEvent, event_loop: &ActiveEventLoop) {
        match (self.handler)(event, &self.state) {
            WindowAction::Continue => {}
            WindowAction::Exit => event_loop.exit(),
            WindowAction::Resize(size) => {
                if let Some(window) = &self.window {
                    let _ = window.request_inner_size(LogicalSize::new(size.width, size.height));
                }
            }
            WindowAction::SetMinimized(minimized) => {
                if let Some(window) = &self.window {
                    window.set_minimized(minimized);
                }
            }
        }
    }

    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), OsError> {
        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(
                self.config.size.width,
                self.config.size.height,
            ))
            .with_resizable(self.config.resizable);
        let window = Arc::new(event_loop.create_window(attributes)?);
        self.state.size = WindowSize::new(window.inner_size().width, window.inner_size().height);
        self.window = Some(window);
        Ok(())
    }

    fn create_renderer(&mut self) -> Result<(), GraphicsError> {
        if let Some(window) = &self.window {
            self.renderer = Some(Renderer::new(window.clone(), self.state.size)?);
        }
        Ok(())
    }

    fn render_frame(&mut self) -> Result<RenderOutcome, GraphicsError> {
        let Some(renderer) = &mut self.renderer else {
            return Ok(RenderOutcome::Skipped);
        };
        match renderer.render(CLEAR_COLOR) {
            Err(GraphicsError::Surface { source, .. })
                if source != wgpu::SurfaceError::OutOfMemory =>
            {
                self.renderer = None;
                self.create_renderer()?;
                self.renderer
                    .as_mut()
                    .map_or(Ok(RenderOutcome::Skipped), |renderer| {
                        renderer.render(CLEAR_COLOR)
                    })
            }
            result => result,
        }
    }
}

impl<F> ApplicationHandler for WindowApplication<F>
where
    F: FnMut(PlatformEvent, &WindowState) -> WindowAction,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let created = self.window.is_none();
        if created {
            if let Err(error) = self.create_window(event_loop) {
                self.error = Some(WindowError::CreateWindow(error));
                event_loop.exit();
                return;
            }
        }
        if self.renderer.is_none() {
            if let Err(error) = self.create_renderer() {
                self.error = Some(WindowError::Graphics(error));
                event_loop.exit();
                return;
            }
        }
        self.state.suspended = false;
        if created {
            self.dispatch(PlatformEvent::Created, event_loop);
        }
        self.dispatch(PlatformEvent::Resumed, event_loop);
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.state.suspended = true;
        self.state.focused = false;
        self.renderer = None;
        self.dispatch(PlatformEvent::Suspended, event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WinitWindowEvent,
    ) {
        if self.window.as_ref().map(|window| window.id()) != Some(window_id) {
            return;
        }
        match event {
            WinitWindowEvent::CloseRequested => {
                self.state.close_requested = true;
                self.dispatch(PlatformEvent::CloseRequested, event_loop);
                event_loop.exit();
            }
            WinitWindowEvent::Focused(focused) => {
                self.state.focused = focused;
                self.dispatch(PlatformEvent::FocusChanged(focused), event_loop);
            }
            WinitWindowEvent::Resized(size) => {
                let size = WindowSize::new(size.width, size.height);
                self.state.size = size;
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
                self.dispatch(PlatformEvent::Resized(size), event_loop);
            }
            WinitWindowEvent::RedrawRequested if !self.state.suspended => {
                match self.render_frame() {
                    Ok(RenderOutcome::Presented) => {
                        self.dispatch(PlatformEvent::RedrawRequested, event_loop);
                    }
                    Ok(RenderOutcome::Skipped) => {}
                    Err(error) => {
                        self.error = Some(WindowError::Graphics(error));
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if !self.state.suspended && !self.state.close_requested {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
        }
    }
}
