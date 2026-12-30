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

use std::error::Error;
use std::fmt;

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
enum PathCommand {
    MoveTo(VectorPoint),
    LineTo(VectorPoint),
    QuadraticTo(VectorPoint, VectorPoint),
    CubicTo(VectorPoint, VectorPoint, VectorPoint),
    Close,
}

/// Open or closed path built from lines and quadratic or cubic Bézier curves.
#[derive(Debug, Clone, PartialEq)]
pub struct VectorPath {
    commands: Vec<PathCommand>,
}

impl VectorPath {
    /// Starts a path at `start`.
    pub fn new(start: VectorPoint) -> Self {
        Self {
            commands: vec![PathCommand::MoveTo(start)],
        }
    }

    /// Appends a straight segment and returns the same path for chaining.
    pub fn line_to(&mut self, point: VectorPoint) -> &mut Self {
        self.commands.push(PathCommand::LineTo(point));
        self
    }

    /// Appends a quadratic Bézier segment.
    pub fn quadratic_to(&mut self, control: VectorPoint, to: VectorPoint) -> &mut Self {
        self.commands.push(PathCommand::QuadraticTo(control, to));
        self
    }

    /// Appends a cubic Bézier segment with two control points.
    pub fn cubic_to(
        &mut self,
        first: VectorPoint,
        second: VectorPoint,
        to: VectorPoint,
    ) -> &mut Self {
        self.commands.push(PathCommand::CubicTo(first, second, to));
        self
    }

    /// Closes the current contour by connecting it to its starting point.
    pub fn close(&mut self) -> &mut Self {
        self.commands.push(PathCommand::Close);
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
        for command in &self.commands {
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
        for command in &self.commands {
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
        let mut geometry = VertexBuffers::new();
        for command in &self.commands {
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
        }
        Ok(VectorMesh {
            vertices: geometry.vertices,
            indices: geometry.indices,
        })
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);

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
