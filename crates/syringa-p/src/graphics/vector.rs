//! CPU vector paths, transforms, draw scenes, and triangle tessellation.
//!
//! ```
//! use syringa_p::graphics::Color;
//! use syringa_p::graphics::vector::{
//!     Camera2, Fill, Paint, Scene, Transform2, VectorPath, VectorPoint,
//! };
//!
//! let camera = Camera2 {
//!     center: VectorPoint::default(),
//!     viewport: VectorPoint::new(1280.0, 720.0),
//!     world_height: 12.0,
//! };
//! let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
//! scene.draw(
//!     VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(2.0, 1.0)),
//!     Transform2::IDENTITY,
//!     Paint::Fill(Fill { color: Color::rgba(1.0, 1.0, 1.0, 1.0) }),
//! );
//! let mesh = scene.tessellate()?;
//! assert_eq!(mesh.indices.len(), 6);
//! # Ok::<(), syringa_p::graphics::vector::VectorError>(())
//! ```

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

use lyon::path::Path as LyonPath;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, StrokeOptions, StrokeTessellator,
    StrokeVertex, VertexBuffers,
};

use super::Color;
use super::effects::ScreenEffects;

/// Two-dimensional point in world units or logical pixels, depending on context.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VectorPoint {
    pub x: f32,
    pub y: f32,
}

impl VectorPoint {
    /// Creates a point from Cartesian coordinates.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Scale, rotation, and translation applied to every point in a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform2 {
    /// Offset applied after scale and rotation.
    pub translation: VectorPoint,
    /// Counterclockwise rotation in radians.
    pub rotation: f32,
    /// Independent horizontal and vertical scale factors.
    pub scale: VectorPoint,
}

impl Default for Transform2 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2 {
    /// Transform with unit scale, zero rotation, and zero translation.
    pub const IDENTITY: Self = Self {
        translation: VectorPoint::new(0.0, 0.0),
        rotation: 0.0,
        scale: VectorPoint::new(1.0, 1.0),
    };

    /// Applies scale, then rotation, then translation to a point.
    pub fn apply(self, point: VectorPoint) -> VectorPoint {
        let x = point.x * self.scale.x;
        let y = point.y * self.scale.y;
        let (sin, cos) = self.rotation.sin_cos();
        VectorPoint::new(
            x * cos - y * sin + self.translation.x,
            x * sin + y * cos + self.translation.y,
        )
    }
}

/// Orthographic mapping from world units to clip-space coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2 {
    /// World-space point at the center of the viewport.
    pub center: VectorPoint,
    /// Logical viewport size in pixels.
    pub viewport: VectorPoint,
    /// Number of world units visible vertically.
    pub world_height: f32,
}

impl Camera2 {
    /// Converts a world point to clip space, returning the origin for invalid sizes.
    pub fn world_to_clip(self, point: VectorPoint) -> VectorPoint {
        if self.viewport.x <= 0.0 || self.viewport.y <= 0.0 || self.world_height <= 0.0 {
            return VectorPoint::default();
        }
        let pixels_per_unit = self.viewport.y / self.world_height;
        VectorPoint::new(
            (point.x - self.center.x) * pixels_per_unit / (self.viewport.x * 0.5),
            (point.y - self.center.y) * pixels_per_unit / (self.viewport.y * 0.5),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathCommand {
    MoveTo(VectorPoint),
    LineTo(VectorPoint),
    QuadraticTo(VectorPoint, VectorPoint),
    CubicTo(VectorPoint, VectorPoint, VectorPoint),
    Close,
}

/// Open or closed path built from lines and quadratic or cubic Bézier curves.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorPath {
    commands: Arc<Vec<PathCommand>>,
}

impl VectorPath {
    /// Returns the ordered path commands without exposing mutable storage.
    pub fn commands(&self) -> impl ExactSizeIterator<Item = &PathCommand> {
        self.commands.iter()
    }

    /// Starts a path at `start`.
    pub fn new(start: VectorPoint) -> Self {
        Self {
            commands: Arc::new(vec![PathCommand::MoveTo(start)]),
        }
    }

    /// Appends a straight segment and returns the same path for chaining.
    pub fn line_to(&mut self, point: VectorPoint) -> &mut Self {
        Arc::make_mut(&mut self.commands).push(PathCommand::LineTo(point));
        self
    }

    /// Appends a quadratic Bézier segment.
    pub fn quadratic_to(&mut self, control: VectorPoint, to: VectorPoint) -> &mut Self {
        Arc::make_mut(&mut self.commands).push(PathCommand::QuadraticTo(control, to));
        self
    }

    /// Appends a cubic Bézier segment with two control points.
    pub fn cubic_to(
        &mut self,
        first: VectorPoint,
        second: VectorPoint,
        to: VectorPoint,
    ) -> &mut Self {
        Arc::make_mut(&mut self.commands).push(PathCommand::CubicTo(first, second, to));
        self
    }

    /// Closes the current contour by connecting it to its starting point.
    pub fn close(&mut self) -> &mut Self {
        Arc::make_mut(&mut self.commands).push(PathCommand::Close);
        self
    }

    /// Builds a closed axis-aligned rectangle from opposite corners.
    pub fn rectangle(min: VectorPoint, max: VectorPoint) -> Self {
        let mut path = Self::new(min);
        path.line_to(VectorPoint::new(max.x, min.y))
            .line_to(max)
            .line_to(VectorPoint::new(min.x, max.y))
            .close();
        path
    }

    /// Approximates a closed circle with four cubic Bézier segments.
    pub fn circle(center: VectorPoint, radius: f32) -> Self {
        const KAPPA: f32 = 0.552_284_8;
        let k = radius * KAPPA;
        let mut path = Self::new(VectorPoint::new(center.x + radius, center.y));
        path.cubic_to(
            VectorPoint::new(center.x + radius, center.y + k),
            VectorPoint::new(center.x + k, center.y + radius),
            VectorPoint::new(center.x, center.y + radius),
        )
        .cubic_to(
            VectorPoint::new(center.x - k, center.y + radius),
            VectorPoint::new(center.x - radius, center.y + k),
            VectorPoint::new(center.x - radius, center.y),
        )
        .cubic_to(
            VectorPoint::new(center.x - radius, center.y - k),
            VectorPoint::new(center.x - k, center.y - radius),
            VectorPoint::new(center.x, center.y - radius),
        )
        .cubic_to(
            VectorPoint::new(center.x + k, center.y - radius),
            VectorPoint::new(center.x + radius, center.y - k),
            VectorPoint::new(center.x + radius, center.y),
        )
        .close();
        path
    }

    /// Returns a path with the transform applied to every vertex and control point.
    pub fn transformed(&self, transform: Transform2) -> Self {
        let commands = self
            .commands
            .iter()
            .map(|command| match *command {
                PathCommand::MoveTo(point) => PathCommand::MoveTo(transform.apply(point)),
                PathCommand::LineTo(point) => PathCommand::LineTo(transform.apply(point)),
                PathCommand::QuadraticTo(control, to) => {
                    PathCommand::QuadraticTo(transform.apply(control), transform.apply(to))
                }
                PathCommand::CubicTo(first, second, to) => PathCommand::CubicTo(
                    transform.apply(first),
                    transform.apply(second),
                    transform.apply(to),
                ),
                PathCommand::Close => PathCommand::Close,
            })
            .collect::<Vec<_>>();
        Self {
            commands: Arc::new(commands),
        }
    }

    /// Returns conservative transformed bounds from vertices and control points.
    pub fn bounds(&self, transform: Transform2) -> Option<(VectorPoint, VectorPoint)> {
        let mut min = VectorPoint::new(f32::INFINITY, f32::INFINITY);
        let mut max = VectorPoint::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut found = false;
        let mut include = |point: VectorPoint| {
            let point = transform.apply(point);
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
            found = true;
        };
        for command in self.commands.iter() {
            match *command {
                PathCommand::MoveTo(point) | PathCommand::LineTo(point) => include(point),
                PathCommand::QuadraticTo(control, to) => {
                    include(control);
                    include(to);
                }
                PathCommand::CubicTo(first, second, to) => {
                    include(first);
                    include(second);
                    include(to);
                }
                PathCommand::Close => {}
            }
        }
        found.then_some((min, max))
    }

    fn to_lyon(&self, transform: Transform2) -> LyonPath {
        let mut builder = LyonPath::builder();
        for command in self.commands.iter() {
            match *command {
                PathCommand::MoveTo(point) => {
                    builder.begin(lyon_point(transform.apply(point)));
                }
                PathCommand::LineTo(point) => {
                    builder.line_to(lyon_point(transform.apply(point)));
                }
                PathCommand::QuadraticTo(control, to) => {
                    builder.quadratic_bezier_to(
                        lyon_point(transform.apply(control)),
                        lyon_point(transform.apply(to)),
                    );
                }
                PathCommand::CubicTo(first, second, to) => {
                    builder.cubic_bezier_to(
                        lyon_point(transform.apply(first)),
                        lyon_point(transform.apply(second)),
                        lyon_point(transform.apply(to)),
                    );
                }
                PathCommand::Close => {
                    builder.close();
                }
            }
        }
        if !matches!(self.commands.last(), Some(PathCommand::Close)) {
            builder.end(false);
        }
        builder.build()
    }
}

/// Solid interior paint for a closed path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    pub color: Color,
}

/// Colored outline paint with a world-unit width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
}

/// Interior or outline paint used by a draw command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paint {
    Fill(Fill),
    Stroke(Stroke),
}

/// One transformed path and its paint in a scene.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawCommand {
    pub path: VectorPath,
    pub transform: Transform2,
    pub paint: Paint,
}

/// Ordered vector drawing commands with a camera and screen-space effects.
#[derive(Debug, Clone)]
pub struct Scene {
    /// Render-target clear color.
    pub clear: Color,
    /// Orthographic world-to-clip mapping.
    pub camera: Camera2,
    /// Runtime post-processing parameters.
    pub effects: ScreenEffects,
    /// Draw commands in presentation order.
    pub commands: Vec<DrawCommand>,
}

impl Scene {
    /// Creates an empty scene with neutral screen effects.
    pub fn new(clear: Color, camera: Camera2) -> Self {
        Self {
            clear,
            camera,
            effects: ScreenEffects::default(),
            commands: Vec::new(),
        }
    }

    /// Appends a transformed path to the scene.
    pub fn draw(&mut self, path: VectorPath, transform: Transform2, paint: Paint) {
        self.commands.push(DrawCommand {
            path,
            transform,
            paint,
        });
    }

    /// Converts all commands into indexed triangles with per-vertex colors.
    pub fn tessellate(&self) -> Result<VectorMesh, VectorError> {
        self.tessellate_with(&mut FillTessellator::new(), &mut StrokeTessellator::new())
    }

    /// Tessellates with caller-owned Lyon tessellators to reuse their allocations.
    pub fn tessellate_with(
        &self,
        fill_tessellator: &mut FillTessellator,
        stroke_tessellator: &mut StrokeTessellator,
    ) -> Result<VectorMesh, VectorError> {
        let mut mesh = VectorMesh::default();
        for command in self.commands.iter() {
            let part = tessellate_command(command, fill_tessellator, stroke_tessellator)?;
            append_mesh(&mut mesh, &part);
        }
        Ok(mesh)
    }
}

fn tessellate_command(
    command: &DrawCommand,
    fill_tessellator: &mut FillTessellator,
    stroke_tessellator: &mut StrokeTessellator,
) -> Result<VectorMesh, VectorError> {
    let mut geometry = VertexBuffers::new();
    let path = command.path.to_lyon(command.transform);
    match command.paint {
        Paint::Fill(fill) => {
            let color = [fill.color.r, fill.color.g, fill.color.b, fill.color.a];
            fill_tessellator
                .tessellate_path(
                    &path,
                    &FillOptions::default().with_tolerance(0.02),
                    &mut BuffersBuilder::new(&mut geometry, move |vertex: FillVertex| {
                        VectorVertex {
                            position: vertex.position().to_array(),
                            color,
                        }
                    }),
                )
                .map_err(|error| VectorError(error.to_string()))?;
        }
        Paint::Stroke(stroke) => {
            let color = [
                stroke.color.r,
                stroke.color.g,
                stroke.color.b,
                stroke.color.a,
            ];
            stroke_tessellator
                .tessellate_path(
                    &path,
                    &StrokeOptions::default()
                        .with_line_width(stroke.width.max(0.001))
                        .with_tolerance(0.02),
                    &mut BuffersBuilder::new(&mut geometry, move |vertex: StrokeVertex| {
                        VectorVertex {
                            position: vertex.position().to_array(),
                            color,
                        }
                    }),
                )
                .map_err(|error| VectorError(error.to_string()))?;
        }
    }
    Ok(VectorMesh {
        vertices: geometry.vertices,
        indices: geometry.indices,
    })
}

fn append_mesh(target: &mut VectorMesh, mesh: &VectorMesh) {
    append_mesh_at(target, mesh, VectorPoint::default());
}

fn append_mesh_at(target: &mut VectorMesh, mesh: &VectorMesh, offset: VectorPoint) {
    let first_index = target.vertices.len() as u32;
    if offset == VectorPoint::default() {
        target.vertices.extend_from_slice(&mesh.vertices);
    } else {
        target
            .vertices
            .extend(mesh.vertices.iter().map(|vertex| VectorVertex {
                position: [vertex.position[0] + offset.x, vertex.position[1] + offset.y],
                color: vertex.color,
            }));
    }
    target
        .indices
        .extend(mesh.indices.iter().map(|index| first_index + index));
}

#[derive(Debug)]
struct CachedCommand {
    command: DrawCommand,
    mesh: VectorMesh,
}

/// Reuses local per-command meshes across scene variants and translations.
pub struct SceneTessellationCache {
    fill_tessellator: FillTessellator,
    stroke_tessellator: StrokeTessellator,
    commands: HashMap<u64, Vec<CachedCommand>>,
    hits: u64,
    misses: u64,
}

impl Default for SceneTessellationCache {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneTessellationCache {
    pub fn new() -> Self {
        Self {
            fill_tessellator: FillTessellator::new(),
            stroke_tessellator: StrokeTessellator::new(),
            commands: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    pub fn tessellate(&mut self, scene: &Scene) -> Result<VectorMesh, VectorError> {
        let previous = std::mem::take(&mut self.commands);
        let mut next: HashMap<u64, Vec<CachedCommand>> = HashMap::new();
        let mut mesh = VectorMesh::default();
        for command in &scene.commands {
            let hash = command_hash(command);
            let translation = command.transform.translation;
            if let Some(cached) = find_cached(&next, hash, command) {
                self.hits += 1;
                append_mesh_at(&mut mesh, &cached.mesh, translation);
                continue;
            }
            if let Some(cached) = find_cached(&previous, hash, command) {
                self.hits += 1;
                append_mesh_at(&mut mesh, &cached.mesh, translation);
                next.entry(hash).or_default().push(CachedCommand {
                    command: local_command(command),
                    mesh: cached.mesh.clone(),
                });
                continue;
            }
            self.misses += 1;
            let local = local_command(command);
            let part = tessellate_command(
                &local,
                &mut self.fill_tessellator,
                &mut self.stroke_tessellator,
            )?;
            append_mesh_at(&mut mesh, &part, translation);
            next.entry(hash).or_default().push(CachedCommand {
                command: local,
                mesh: part,
            });
        }
        self.commands = next;
        Ok(mesh)
    }

    pub fn cache_stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }
}

fn local_command(command: &DrawCommand) -> DrawCommand {
    let mut local = command.clone();
    local.transform.translation = VectorPoint::default();
    local
}

fn find_cached<'a>(
    commands: &'a HashMap<u64, Vec<CachedCommand>>,
    hash: u64,
    command: &DrawCommand,
) -> Option<&'a CachedCommand> {
    commands.get(&hash)?.iter().find(|cached| {
        cached.command.path == command.path
            && cached.command.paint == command.paint
            && cached.command.transform.rotation == command.transform.rotation
            && cached.command.transform.scale == command.transform.scale
    })
}

fn command_hash(command: &DrawCommand) -> u64 {
    fn add(hash: &mut u64, value: u64) {
        *hash ^= value;
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    fn add_point(hash: &mut u64, point: VectorPoint) {
        add(hash, u64::from(point.x.to_bits()));
        add(hash, u64::from(point.y.to_bits()));
    }
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for path_command in command.path.commands() {
        match path_command {
            PathCommand::MoveTo(point) => {
                add(&mut hash, 1);
                add_point(&mut hash, *point);
            }
            PathCommand::LineTo(point) => {
                add(&mut hash, 2);
                add_point(&mut hash, *point);
            }
            PathCommand::QuadraticTo(control, to) => {
                add(&mut hash, 3);
                add_point(&mut hash, *control);
                add_point(&mut hash, *to);
            }
            PathCommand::CubicTo(first, second, to) => {
                add(&mut hash, 4);
                add_point(&mut hash, *first);
                add_point(&mut hash, *second);
                add_point(&mut hash, *to);
            }
            PathCommand::Close => add(&mut hash, 5),
        }
    }
    for value in [
        command.transform.rotation,
        command.transform.scale.x,
        command.transform.scale.y,
    ] {
        add(&mut hash, u64::from(value.to_bits()));
    }
    match command.paint {
        Paint::Fill(fill) => {
            add(&mut hash, 6);
            for component in [fill.color.r, fill.color.g, fill.color.b, fill.color.a] {
                add(&mut hash, u64::from(component.to_bits()));
            }
        }
        Paint::Stroke(stroke) => {
            add(&mut hash, 7);
            for component in [
                stroke.color.r,
                stroke.color.g,
                stroke.color.b,
                stroke.color.a,
                stroke.width,
            ] {
                add(&mut hash, u64::from(component.to_bits()));
            }
        }
    }
    hash
}

/// GPU-compatible colored vertex produced by tessellation.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct VectorVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

/// Indexed triangle mesh produced from a vector scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VectorMesh {
    pub vertices: Vec<VectorVertex>,
    pub indices: Vec<u32>,
}

/// Vector tessellation failure with the underlying diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorError(pub String);

impl fmt::Display for VectorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "vector tessellation failed: {}", self.0)
    }
}

impl Error for VectorError {}

fn lyon_point(point: VectorPoint) -> lyon::math::Point {
    lyon::math::point(point.x, point.y)
}

/// Serializes a vector `Scene` to a self-contained SVG document using its camera mapping.
pub fn scene_to_svg(scene: &Scene, width_px: u32, height_px: u32) -> String {
    let width = width_px.max(1) as f32;
    let height = height_px.max(1) as f32;
    let mut svg = String::with_capacity(scene.commands.len() * 160 + 512);
    svg.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width_px}\" height=\"{height_px}\" viewBox=\"0 0 {width_px} {height_px}\">\n<title>syringa-p vector scene</title>\n"
    ));
    svg.push_str(&format!(
        "<rect x=\"0\" y=\"0\" width=\"{width:.2}\" height=\"{height:.2}\" fill=\"{}\"/>\n",
        svg_color(scene.clear, false)
    ));

    let pixels_per_unit = if scene.camera.world_height > 0.0 {
        scene.camera.viewport.y / scene.camera.world_height
    } else {
        1.0
    };
    let map_point = |point: VectorPoint, transform: Transform2| -> (f32, f32) {
        let world = transform.apply(VectorPoint::new(svg_finite(point.x), svg_finite(point.y)));
        let clip = scene.camera.world_to_clip(world);
        (
            (svg_finite(clip.x) + 1.0) * 0.5 * width,
            (1.0 - svg_finite(clip.y)) * 0.5 * height,
        )
    };

    for command in &scene.commands {
        let transform = command.transform;
        let mut path_data = String::new();
        for cmd in command.path.commands() {
            match cmd {
                PathCommand::MoveTo(point) => {
                    let (x, y) = map_point(*point, transform);
                    path_data.push_str(&format!("M {x:.2} {y:.2} "));
                }
                PathCommand::LineTo(point) => {
                    let (x, y) = map_point(*point, transform);
                    path_data.push_str(&format!("L {x:.2} {y:.2} "));
                }
                PathCommand::QuadraticTo(control, to) => {
                    let (cx, cy) = map_point(*control, transform);
                    let (x, y) = map_point(*to, transform);
                    path_data.push_str(&format!("Q {cx:.2} {cy:.2} {x:.2} {y:.2} "));
                }
                PathCommand::CubicTo(c1, c2, to) => {
                    let (x1, y1) = map_point(*c1, transform);
                    let (x2, y2) = map_point(*c2, transform);
                    let (x, y) = map_point(*to, transform);
                    path_data
                        .push_str(&format!("C {x1:.2} {y1:.2} {x2:.2} {y2:.2} {x:.2} {y:.2} "));
                }
                PathCommand::Close => {
                    path_data.push_str("Z ");
                }
            }
        }
        let path_data = path_data.trim_end();
        if path_data.is_empty() {
            continue;
        }
        let scale = ((transform.scale.x.abs() + transform.scale.y.abs()) * 0.5).max(0.01);
        let scale_factor = scale.max(0.01)
            * if pixels_per_unit.is_finite() {
                pixels_per_unit.abs().max(0.01)
            } else {
                1.0
            };
        match command.paint {
            Paint::Fill(fill) => {
                let opacity = svg_opacity_attr(fill.color, "fill-opacity");
                svg.push_str(&format!(
                    "<path d=\"{path_data}\" fill=\"{}\"{opacity}/>\n",
                    svg_color(fill.color, false)
                ));
            }
            Paint::Stroke(stroke) => {
                let stroke_width = (svg_finite(stroke.width).abs() * scale_factor).max(0.1);
                let opacity = svg_opacity_attr(stroke.color, "stroke-opacity");
                svg.push_str(&format!(
                    "<path d=\"{path_data}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke_width:.3}\"{opacity} stroke-linecap=\"round\" stroke-linejoin=\"round\"/>\n",
                    svg_color(stroke.color, false)
                ));
            }
        }
    }
    svg.push_str("</svg>\n");
    svg
}

fn svg_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn svg_opacity_attr(color: Color, attr: &str) -> String {
    let alpha = svg_finite(color.a).clamp(0.0, 1.0);
    if alpha < 0.999 {
        format!(" {attr}=\"{alpha:.3}\"")
    } else {
        String::new()
    }
}

fn svg_color(color: Color, _stroke: bool) -> String {
    let channel = |value: f32| (svg_finite(value).clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}

/// Writes `scene_to_svg` output to `path`, creating parent directories if needed.
pub fn save_scene_svg(
    scene: &Scene,
    width_px: u32,
    height_px: u32,
    path: impl AsRef<std::path::Path>,
) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, scene_to_svg(scene, width_px, height_px))
}

#[cfg(test)]
pub(crate) fn assert_valid_svg_xml(svg: &str) {
    assert!(
        svg.starts_with("<svg ") && svg.trim_end().ends_with("</svg>"),
        "missing svg root"
    );
    assert!(
        !svg.contains("NaN") && !svg.contains("inf"),
        "non-finite number in SVG"
    );
    let bytes = svg.as_bytes();
    let mut stack: Vec<String> = Vec::new();
    let mut index = 0_usize;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        let mut cursor = index + 1;
        let mut quote: Option<u8> = None;
        while cursor < bytes.len() {
            let byte = bytes[cursor];
            if let Some(q) = quote {
                if byte == q {
                    quote = None;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = Some(byte);
            } else if byte == b'>' {
                break;
            }
            cursor += 1;
        }
        assert!(cursor < bytes.len(), "unclosed tag bracket");
        let inner = &svg[index + 1..cursor];
        index = cursor + 1;
        if inner.starts_with('!') || inner.starts_with('?') {
            continue;
        }
        if let Some(rest) = inner.strip_prefix('/') {
            let name = rest.trim();
            assert_eq!(
                stack.pop().as_deref(),
                Some(name),
                "mismatched closing tag </{name}>"
            );
        } else {
            let trimmed = inner.trim_end();
            if trimmed.ends_with('/') {
                continue;
            }
            let name: String = trimmed.chars().take_while(|c| !c.is_whitespace()).collect();
            assert!(!name.is_empty(), "empty tag name");
            stack.push(name);
        }
    }
    assert!(stack.is_empty(), "unclosed XML tags: {stack:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);

    #[test]
    fn vector_path_clone_uses_copy_on_write_storage() {
        let original = VectorPath::new(VectorPoint::new(1.0, 2.0));
        let mut changed = original.clone();
        changed.line_to(VectorPoint::new(3.0, 4.0));
        assert_eq!(original.commands().len(), 1);
        assert_eq!(changed.commands().len(), 2);
    }

    #[test]
    fn rectangle_fill_produces_triangles_with_vertex_colors() {
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1920.0, 1080.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(2.0, 1.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill { color: WHITE }),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.vertices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(mesh.vertices.iter().all(|vertex| vertex.color == [1.0; 4]));
    }

    #[test]
    fn stroke_line_has_width_and_triangles() {
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let mut path = VectorPath::new(VectorPoint::new(0.0, 0.0));
        path.line_to(VectorPoint::new(2.0, 0.0));
        scene.draw(
            path,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: WHITE,
                width: 0.2,
            }),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.indices.is_empty());
        let min_y = mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((max_y - min_y - 0.2).abs() < 0.001);
    }

    #[test]
    fn cubic_curves_are_tessellated_into_finite_geometry() {
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        scene.draw(
            VectorPath::circle(VectorPoint::new(1.0, 2.0), 0.75),
            Transform2::IDENTITY,
            Paint::Fill(Fill { color: WHITE }),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(mesh.vertices.len() > 8);
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        );
    }

    #[test]
    fn transforms_are_applied_before_tessellation() {
        let transformed = Transform2 {
            translation: VectorPoint::new(3.0, 4.0),
            rotation: 0.0,
            scale: VectorPoint::new(2.0, 3.0),
        };
        let point = transformed.apply(VectorPoint::new(1.0, 1.0));
        assert_eq!(point, VectorPoint::new(5.0, 7.0));
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        scene.draw(
            VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(1.0, 1.0)),
            transformed,
            Paint::Fill(Fill { color: WHITE }),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| vertex.position[0] >= 3.0 && vertex.position[1] >= 4.0)
        );
    }

    #[test]
    fn command_cache_reuses_unchanged_paths_and_matches_direct_tessellation() {
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let path = VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(1.0, 1.0));
        scene.draw(
            path.clone(),
            Transform2::IDENTITY,
            Paint::Fill(Fill { color: WHITE }),
        );
        scene.draw(
            path,
            Transform2::IDENTITY,
            Paint::Fill(Fill { color: WHITE }),
        );
        let mut cache = SceneTessellationCache::new();
        assert_eq!(
            cache.tessellate(&scene).unwrap(),
            scene.tessellate().unwrap()
        );
        assert_eq!(cache.cache_stats(), (1, 1));

        scene.commands[0].paint = Paint::Fill(Fill {
            color: Color::rgba(1.0, 0.0, 0.0, 1.0),
        });
        assert_eq!(
            cache.tessellate(&scene).unwrap(),
            scene.tessellate().unwrap()
        );
        assert_eq!(cache.cache_stats(), (2, 2));
    }

    #[test]
    fn command_cache_applies_translation_without_retessellating() {
        let camera = Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        };
        let mut scene = Scene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera);
        let path = VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(1.0, 1.0));
        for translation in [VectorPoint::new(2.0, 3.0), VectorPoint::new(-4.0, 1.0)] {
            scene.draw(
                path.clone(),
                Transform2 {
                    translation,
                    ..Transform2::IDENTITY
                },
                Paint::Fill(Fill { color: WHITE }),
            );
        }
        let mut cache = SceneTessellationCache::new();
        assert_eq!(
            cache.tessellate(&scene).unwrap(),
            scene.tessellate().unwrap()
        );
        assert_eq!(cache.cache_stats(), (1, 1));
    }

    #[test]
    fn camera_is_resolution_independent_in_clip_space() {
        let point = VectorPoint::new(1.0, 2.0);
        let mut camera = Camera2 {
            center: VectorPoint::new(1.0, 2.0),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        };
        assert_eq!(camera.world_to_clip(point), VectorPoint::default());
        camera.viewport = VectorPoint::new(1920.0, 1080.0);
        assert_eq!(camera.world_to_clip(point), VectorPoint::default());
        let above = VectorPoint::new(1.0, 8.0);
        assert_eq!(camera.world_to_clip(above).y, 1.0);
    }
}
