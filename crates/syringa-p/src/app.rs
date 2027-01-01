//! Native window lifecycle and the fixed-timestep application loop.
//!
//! [`run_window`] provides platform events without imposing a game loop. [`run_game`]
//! adds fixed-tick updates, interpolated vector rendering, input snapshots, pause on
//! focus loss, and renderer recovery. Both entry points own the platform event loop
//! and must be called from the thread required by the target operating system.

use std::error::Error;
use std::fmt;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::error::{EventLoopError, OsError};
use winit::event::WindowEvent as WinitWindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

use crate::graphics::vector::{Camera2, Scene, VectorMesh, VectorPoint};
use crate::graphics::{Color, GraphicsError, RenderOutcome, Renderer, SceneScreenshotWriter};
use crate::input::{Input, InputSnapshot};
use crate::time::{ClockError, FixedClock, FixedClockConfig, Tick};

const CLEAR_COLOR: Color = Color::rgba(0.015, 0.02, 0.035, 1.0);

/// Initial native window settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    /// Text displayed in the window title bar.
    pub title: String,
    /// Initial logical client-area size in pixels.
    pub size: WindowSize,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// Whether the operating system draws its native cursor over the client area.
    pub cursor_visible: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "syringa-p".to_owned(),
            size: WindowSize::new(1280, 720),
            resizable: true,
            cursor_visible: true,
        }
    }
}

/// Logical client-area dimensions in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

impl WindowSize {
    /// Creates a size from logical pixel dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Observable native window state supplied with every platform event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    /// Current logical client-area size.
    pub size: WindowSize,
    /// Whether the window currently receives keyboard focus.
    pub focused: bool,
    /// Whether the operating system has suspended the application.
    pub suspended: bool,
    /// Whether the user or platform requested application shutdown.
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

/// Window and rendering events emitted by the native event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    /// The native window was created for the first time.
    Created,
    /// Keyboard focus changed; the payload is the new focused state.
    FocusChanged(bool),
    /// The client area changed size.
    Resized(WindowSize),
    /// The platform suspended the application and released its renderer.
    Suspended,
    /// The platform resumed the application and recreated its renderer if needed.
    Resumed,
    /// The user or platform requested shutdown.
    CloseRequested,
    /// The application should update and produce a frame.
    RedrawRequested,
    /// A rendered frame was successfully presented.
    FramePresented,
}

/// Command returned by an event handler or game callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    /// Keep the event loop running without a platform request.
    Continue,
    /// Request orderly event-loop shutdown.
    Exit,
    /// Request a new logical client-area size.
    Resize(WindowSize),
    /// Minimize or restore the native window.
    SetMinimized(bool),
    /// Ask the platform to focus the native window.
    FocusWindow,
}

/// Mutable vector scene associated with one render callback.
pub struct Frame {
    scene: Scene,
    screenshot_label: Option<String>,
    cached_mesh: Option<Rc<VectorMesh>>,
}

impl Frame {
    fn new(size: WindowSize) -> Self {
        Self {
            scene: Scene::new(
                CLEAR_COLOR,
                Camera2 {
                    center: VectorPoint::default(),
                    viewport: VectorPoint::new(size.width as f32, size.height as f32),
                    world_height: 12.0,
                },
            ),
            screenshot_label: None,
            cached_mesh: None,
        }
    }

    /// Returns the scene being prepared for presentation.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Returns the scene for adding vector drawing commands.
    pub fn scene_mut(&mut self) -> &mut Scene {
        &mut self.scene
    }

    /// Requests a PNG of this final scene after successful presentation.
    pub fn request_screenshot(&mut self, state_label: &str) {
        self.screenshot_label = Some(state_label.to_owned());
    }

    /// Reuses a mesh built from an identical scene instead of tessellating it again.
    pub fn use_cached_mesh(&mut self, mesh: Rc<VectorMesh>) {
        self.cached_mesh = Some(mesh);
    }
}

struct FrameOutput {
    action: WindowAction,
    scene: Option<Scene>,
    screenshot_label: Option<String>,
    cached_mesh: Option<Rc<VectorMesh>>,
}

impl FrameOutput {
    fn new(action: WindowAction) -> Self {
        Self {
            action,
            scene: None,
            screenshot_label: None,
            cached_mesh: None,
        }
    }

    fn with_scene(action: WindowAction, scene: Scene) -> Self {
        Self {
            action,
            scene: Some(scene),
            screenshot_label: None,
            cached_mesh: None,
        }
    }

    fn with_screenshot(mut self, label: Option<String>) -> Self {
        self.screenshot_label = label;
        self
    }

    fn with_cached_mesh(mut self, mesh: Option<Rc<VectorMesh>>) -> Self {
        self.cached_mesh = mesh;
        self
    }
}

/// Configuration for the complete fixed-timestep application loop.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EngineConfig {
    /// Native window settings.
    pub window: WindowConfig,
    /// Simulation clock and catch-up limits.
    pub clock: FixedClockConfig,
    /// Optional directory enabling explicit final-frame screenshot requests.
    pub screenshot_directory: Option<PathBuf>,
}

/// Game callbacks driven by [`run_game`].
pub trait Game {
    /// Advances deterministic simulation by one fixed tick.
    fn update(&mut self, tick: Tick, input: &InputSnapshot) -> WindowAction;

    /// Builds a vector frame using the fractional fixed-step interpolation.
    fn render(&mut self, interpolation: f32, frame: &mut Frame) -> WindowAction;

    /// Handles a platform event not consumed by the fixed-timestep loop.
    fn event(&mut self, _event: PlatformEvent, _state: &WindowState) -> WindowAction {
        WindowAction::Continue
    }
}

/// Failure to configure or run the complete application loop.
#[derive(Debug)]
pub enum EngineError {
    /// Invalid fixed-clock configuration.
    Clock(ClockError),
    /// Native window or renderer failure.
    Window(WindowError),
}

impl fmt::Display for EngineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clock(error) => write!(formatter, "invalid engine clock: {error}"),
            Self::Window(error) => write!(formatter, "engine window failed: {error}"),
        }
    }
}

impl Error for EngineError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Clock(error) => Some(error),
            Self::Window(error) => Some(error),
        }
    }
}

/// Native event-loop, window creation, or rendering failure.
#[derive(Debug)]
pub enum WindowError {
    /// The platform event loop could not be created or run.
    EventLoop(EventLoopError),
    /// The operating system rejected native window creation.
    CreateWindow(OsError),
    /// GPU initialization or presentation failed.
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

/// Runs a native event loop and presents an empty scene.
///
/// The handler controls the window through [`WindowAction`]. This entry point is
/// useful for platform smoke tests and applications that manage their own loop.
pub fn run_window<F>(config: WindowConfig, mut handler: F) -> Result<(), WindowError>
where
    F: FnMut(PlatformEvent, &WindowState) -> WindowAction + 'static,
{
    run_window_raw(config, None, move |event, state, _input| {
        FrameOutput::new(handler(event, state))
    })
}

fn run_window_raw<F>(
    config: WindowConfig,
    screenshot_directory: Option<PathBuf>,
    handler: F,
) -> Result<(), WindowError>
where
    F: FnMut(PlatformEvent, &WindowState, &mut Input) -> FrameOutput + 'static,
{
    let event_loop = EventLoop::new().map_err(WindowError::EventLoop)?;
    let state = WindowState::new(config.size);
    let mut application = WindowApplication {
        config,
        state,
        handler,
        input: Input::new(),
        window: None,
        renderer: None,
        error: None,
        screenshot_writer: screenshot_directory.map(SceneScreenshotWriter::new),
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

/// Runs fixed-tick updates and interpolated vector rendering until exit.
///
/// Focus loss and suspension pause simulation. A non-[`WindowAction::Continue`]
/// result from any callback is applied immediately; rendering is skipped when the
/// platform has no active renderer.
pub fn run_game<G>(config: EngineConfig, mut game: G) -> Result<(), EngineError>
where
    G: Game + 'static,
{
    let mut clock = FixedClock::new(config.clock).map_err(EngineError::Clock)?;
    let mut last_frame = None;
    run_window_raw(
        config.window,
        config.screenshot_directory,
        move |event, state, input| {
            match event {
                PlatformEvent::Created | PlatformEvent::Resumed => {
                    clock.set_paused(true);
                    last_frame = Some(Instant::now());
                }
                PlatformEvent::FocusChanged(_) | PlatformEvent::Suspended => {
                    clock.set_paused(!state.focused || state.suspended);
                    last_frame = Some(Instant::now());
                }
                PlatformEvent::RedrawRequested => {
                    let now = Instant::now();
                    let elapsed = last_frame
                        .map(|previous: Instant| now.duration_since(previous))
                        .unwrap_or_default();
                    last_frame = Some(now);
                    clock.set_paused(!state.focused || state.suspended);
                    let timing = clock.advance(elapsed);
                    for offset in 0..timing.updates {
                        let tick =
                            Tick(timing.tick.0 - u64::from(timing.updates) + u64::from(offset) + 1);
                        let action = game.update(tick, &input.snapshot());
                        if action != WindowAction::Continue {
                            return FrameOutput::new(action);
                        }
                    }
                    if clock.is_paused() {
                        let _ = input.snapshot();
                    }
                    let mut frame = Frame::new(state.size);
                    let action = game.render(timing.interpolation, &mut frame);
                    return FrameOutput::with_scene(action, frame.scene)
                        .with_screenshot(frame.screenshot_label)
                        .with_cached_mesh(frame.cached_mesh);
                }
                _ => {}
            }
            FrameOutput::new(game.event(event, state))
        },
    )
    .map_err(EngineError::Window)
}

fn render_scene(
    renderer: &mut Renderer,
    scene: Option<&Scene>,
    cached_mesh: Option<&VectorMesh>,
) -> Result<RenderOutcome, GraphicsError> {
    match scene {
        Some(scene) => match cached_mesh {
            Some(mesh) => renderer.render_mesh(scene, mesh),
            None => renderer.render_scene(scene),
        },
        None => renderer.render(CLEAR_COLOR),
    }
}

struct WindowApplication<F> {
    config: WindowConfig,
    state: WindowState,
    handler: F,
    input: Input,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    error: Option<WindowError>,
    screenshot_writer: Option<SceneScreenshotWriter>,
}

impl<F> WindowApplication<F>
where
    F: FnMut(PlatformEvent, &WindowState, &mut Input) -> FrameOutput,
{
    fn dispatch(&mut self, event: PlatformEvent, event_loop: &ActiveEventLoop) {
        let output = (self.handler)(event, &self.state, &mut self.input);
        self.apply_action(output.action, event_loop);
    }

    fn dispatch_frame(
        &mut self,
        event: PlatformEvent,
        event_loop: &ActiveEventLoop,
    ) -> FrameOutput {
        let output = (self.handler)(event, &self.state, &mut self.input);
        self.apply_action(output.action, event_loop);
        output
    }

    fn apply_action(&mut self, action: WindowAction, event_loop: &ActiveEventLoop) {
        match action {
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
            WindowAction::FocusWindow => {
                if let Some(window) = &self.window {
                    window.focus_window();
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
        window.set_cursor_visible(self.config.cursor_visible);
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

    fn render_frame(
        &mut self,
        scene: Option<&Scene>,
        cached_mesh: Option<&VectorMesh>,
    ) -> Result<RenderOutcome, GraphicsError> {
        let Some(renderer) = &mut self.renderer else {
            return Ok(RenderOutcome::Skipped);
        };
        match render_scene(renderer, scene, cached_mesh) {
            Err(GraphicsError::Surface { source, .. })
                if source != wgpu::SurfaceError::OutOfMemory =>
            {
                self.renderer = None;
                self.create_renderer()?;
                self.renderer
                    .as_mut()
                    .map_or(Ok(RenderOutcome::Skipped), |renderer| {
                        render_scene(renderer, scene, cached_mesh)
                    })
            }
            result => result,
        }
    }

    fn capture_screenshot(&mut self, scene: &Scene, state_label: &str) {
        let Some(writer) = &mut self.screenshot_writer else {
            return;
        };
        let Some(renderer) = &self.renderer else {
            return;
        };
        let (device, queue) = renderer.device_handles();
        match writer.write_scene_with_device(
            scene,
            state_label,
            self.state.size.width,
            self.state.size.height,
            device,
            queue,
        ) {
            Ok(path) => println!("Screenshot saved: {}", path.display()),
            Err(error) => eprintln!("Screenshot capture failed: {error}"),
        }
    }
}

impl<F> ApplicationHandler for WindowApplication<F>
where
    F: FnMut(PlatformEvent, &WindowState, &mut Input) -> FrameOutput,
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
        self.input.release_keyboard_and_mouse();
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
                if !focused {
                    self.input.release_keyboard_and_mouse();
                }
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
            WinitWindowEvent::KeyboardInput { event, .. } => {
                self.input.handle_key_event(&event);
            }
            WinitWindowEvent::CursorMoved { position, .. } => {
                if let Some(window) = &self.window {
                    self.input
                        .handle_cursor_moved(position, window.scale_factor());
                }
            }
            WinitWindowEvent::CursorEntered { .. } => self.input.set_cursor_inside(true),
            WinitWindowEvent::CursorLeft { .. } => self.input.set_cursor_inside(false),
            WinitWindowEvent::MouseWheel { delta, .. } => {
                let scale = self
                    .window
                    .as_ref()
                    .map_or(1.0, |window| window.scale_factor());
                self.input.handle_mouse_wheel(
                    delta,
                    self.input.key_is_down(crate::input::Key::ShiftLeft),
                    scale,
                );
            }
            WinitWindowEvent::MouseInput { state, button, .. } => {
                self.input.handle_mouse_event(state, button);
            }
            WinitWindowEvent::RedrawRequested if !self.state.suspended => {
                self.input.poll_gamepads();
                let output = self.dispatch_frame(PlatformEvent::RedrawRequested, event_loop);
                if event_loop.exiting() {
                    return;
                }
                let scene = output.scene;
                let screenshot_label = output.screenshot_label;
                let cached_mesh = output.cached_mesh;
                match self.render_frame(scene.as_ref(), cached_mesh.as_deref()) {
                    Ok(RenderOutcome::Presented) => {
                        if let (Some(scene), Some(label)) =
                            (scene.as_ref(), screenshot_label.as_deref())
                        {
                            self.capture_screenshot(scene, label);
                        }
                        self.dispatch(PlatformEvent::FramePresented, event_loop);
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
