//! Neurocast resource merging and closed vector ribbon generation.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use super::super::neurocast::{
    CompiledStroke, NeurocastResource, ResolvedGlyph, StrokeCap, StrokeJoin,
};
use super::super::vector::{PathCommand, VectorPath, VectorPoint};
use super::{FontError, GlyphOutline};

/// Fully compiled Neurocast glyphs with deterministic fallback for every scalar.
pub struct NativeFont {
    glyphs: BTreeMap<char, GlyphOutline>,
    fallback: GlyphOutline,
}

impl NativeFont {
    /// Compiles the embedded Neurocast core resource.
    pub fn neurocast() -> Result<Self, FontError> {
        Self::with_packs(&[])
    }

    /// Compiles core plus packs; later glyph IDs or codepoints replace earlier ones.
    pub fn with_packs(packs: &[&str]) -> Result<Self, FontError> {
        let mut resource = NeurocastResource::core();
        for json in packs {
            let pack: NeurocastResource = serde_json::from_str(json)
                .map_err(|error| FontError(format!("Neurocast pack: {error}")))?;
            if pack.schema_version != 1 {
                return Err(FontError(
                    "Neurocast pack schema_version must be 1".to_owned(),
                ));
            }
            if pack.metrics != resource.metrics {
                return Err(FontError(
                    "Neurocast pack metrics must match the core resource".to_owned(),
                ));
            }
            merge_pack(&mut resource, pack);
        }
        Self::from_resource(resource)
    }

    /// Validates and compiles a complete resource outside the rendering hot path.
    pub fn from_resource(resource: NeurocastResource) -> Result<Self, FontError> {
        let resolved = resource
            .resolve_all()
            .map_err(|error| FontError(error.to_string()))?;
        let fallback = resource
            .resolve_id("__neurocast_missing__")
            .map_err(|error| FontError(error.to_string()))?;
        let glyphs = resolved
            .into_iter()
            .filter_map(|(codepoint, glyph)| {
                char::from_u32(codepoint).map(|character| (character, compile_glyph(&glyph)))
            })
            .collect();
        Ok(Self {
            glyphs,
            fallback: compile_glyph(&fallback),
        })
    }

    /// Returns a cloned cached outline, or the same fallback for an unmapped scalar.
    pub fn glyph(&self, character: char) -> GlyphOutline {
        self.glyphs
            .get(&character)
            .unwrap_or(&self.fallback)
            .clone()
    }
}

fn merge_pack(resource: &mut NeurocastResource, pack: NeurocastResource) {
    for glyph in pack.glyphs {
        resource.glyphs.retain(|existing| {
            existing.id != glyph.id
                && (glyph.codepoint.is_none() || existing.codepoint != glyph.codepoint)
        });
        resource.glyphs.push(glyph);
    }
    for mark in pack.marks {
        resource.marks.retain(|existing| {
            existing.id != mark.id
                && (mark.glyph.codepoint.is_none()
                    || existing.glyph.codepoint != mark.glyph.codepoint)
        });
        resource.marks.push(mark);
    }
    resource.fallback = pack.fallback;
}

fn compile_glyph(glyph: &ResolvedGlyph) -> GlyphOutline {
    GlyphOutline {
        paths: glyph
            .strokes
            .iter()
            .flat_map(expand_stroke)
            .collect::<Vec<_>>(),
        advance: glyph.advance,
    }
}

#[derive(Debug)]
struct FlattenedPath {
    points: Vec<VectorPoint>,
    closed: bool,
}

fn expand_stroke(stroke: &CompiledStroke) -> Vec<VectorPath> {
    flatten(stroke)
        .into_iter()
        .flat_map(|path| expand_flattened(&path, stroke))
        .collect()
}

fn flatten(stroke: &CompiledStroke) -> Vec<FlattenedPath> {
    let mut result = Vec::new();
    let mut points = Vec::new();
    let mut closed = stroke.closed;
    for command in stroke.path.commands() {
        match *command {
            PathCommand::MoveTo(point) => {
                if points.len() > 1 {
                    result.push(FlattenedPath {
                        points: std::mem::take(&mut points),
                        closed,
                    });
                } else {
                    points.clear();
                }
                closed = stroke.closed;
                points.push(point);
            }
            PathCommand::LineTo(point) => points.push(point),
            PathCommand::QuadraticTo(control, end) => {
                if let Some(start) = points.last().copied() {
                    let segments = curve_segments(&[start, control, end]);
                    for step in 1..=segments {
                        let t = step as f32 / segments as f32;
                        let inverse = 1.0 - t;
                        points.push(VectorPoint::new(
                            inverse * inverse * start.x
                                + 2.0 * inverse * t * control.x
                                + t * t * end.x,
                            inverse * inverse * start.y
                                + 2.0 * inverse * t * control.y
                                + t * t * end.y,
                        ));
                    }
                }
            }
            PathCommand::CubicTo(first, second, end) => {
                if let Some(start) = points.last().copied() {
                    let segments = curve_segments(&[start, first, second, end]);
                    for step in 1..=segments {
                        let t = step as f32 / segments as f32;
                        let u = 1.0 - t;
                        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                        points.push(VectorPoint::new(
                            weights[0] * start.x
                                + weights[1] * first.x
                                + weights[2] * second.x
                                + weights[3] * end.x,
                            weights[0] * start.y
                                + weights[1] * first.y
                                + weights[2] * second.y
                                + weights[3] * end.y,
                        ));
                    }
                }
            }
            PathCommand::Close => closed = true,
        }
    }
    if points.len() > 1 {
        result.push(FlattenedPath { points, closed });
    }
    result
}

fn curve_segments(points: &[VectorPoint]) -> usize {
    let length = points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum::<f32>();
    (length * 40.0).ceil().clamp(4.0, 64.0) as usize
}

fn expand_flattened(path: &FlattenedPath, stroke: &CompiledStroke) -> Vec<VectorPath> {
    let mut points = deduplicate(path.points.clone());
    if path.closed && points.len() > 1 && same_point(points[0], points[points.len() - 1]) {
        points.pop();
    }
    if points.len() < 2 {
        return Vec::new();
    }
    let radius = stroke.width.max(0.0001) * 0.5;
    let left = offset_side(&points, path.closed, radius, stroke.join, 1.0);
    let right = offset_side(&points, path.closed, radius, stroke.join, -1.0);
    if path.closed {
        return vec![closed_ribbon(left, true), closed_ribbon(right, false)];
    }

    let mut boundary = left;
    if stroke.cap == StrokeCap::Round {
        append_arc(
            &mut boundary,
            points[points.len() - 1],
            radius,
            normal_for(&points, false, 1.0),
            -PI,
        );
    }
    boundary.extend(right.into_iter().rev());
    if stroke.cap == StrokeCap::Round {
        append_arc(
            &mut boundary,
            points[0],
            radius,
            normal_for(&points, true, -1.0),
            -PI,
        );
    }
    vec![closed_ribbon(boundary, true)]
}

fn offset_side(
    points: &[VectorPoint],
    closed: bool,
    radius: f32,
    join: StrokeJoin,
    side: f32,
) -> Vec<VectorPoint> {
    let mut result = Vec::new();
    for index in 0..points.len() {
        let endpoint = !closed && (index == 0 || index == points.len() - 1);
        if endpoint {
            push_unique(
                &mut result,
                offset(points[index], normal_for(points, index == 0, side), radius),
            );
            continue;
        }
        let previous = if index == 0 {
            points.len() - 1
        } else {
            index - 1
        };
        let next = if index + 1 == points.len() {
            0
        } else {
            index + 1
        };
        let first = segment_normal(points[previous], points[index], side);
        let second = segment_normal(points[index], points[next], side);
        let Some(first) = first else { continue };
        let Some(second) = second else { continue };
        match join {
            StrokeJoin::Chamfer => {
                push_unique(&mut result, offset(points[index], first, radius));
                push_unique(&mut result, offset(points[index], second, radius));
            }
            StrokeJoin::Round => {
                let delta = (first.x * second.y - first.y * second.x)
                    .atan2(first.x * second.x + first.y * second.y);
                append_arc(&mut result, points[index], radius, first, delta);
            }
        }
    }
    result
}

fn normal_for(points: &[VectorPoint], start: bool, side: f32) -> VectorPoint {
    let normal = if start {
        segment_normal(points[0], points[1], side)
    } else {
        segment_normal(points[points.len() - 2], points[points.len() - 1], side)
    };
    normal.unwrap_or(VectorPoint::new(0.0, side))
}

fn segment_normal(start: VectorPoint, end: VectorPoint, side: f32) -> Option<VectorPoint> {
    let x = end.x - start.x;
    let y = end.y - start.y;
    let length = x.hypot(y);
    (length > 1e-6 && length.is_finite())
        .then(|| VectorPoint::new(-y / length * side, x / length * side))
}

fn append_arc(
    points: &mut Vec<VectorPoint>,
    center: VectorPoint,
    radius: f32,
    normal: VectorPoint,
    delta: f32,
) {
    let start = normal.y.atan2(normal.x);
    let segments = (delta.abs() / (PI / 12.0)).ceil().max(1.0) as usize;
    for step in 0..=segments {
        let angle = start + delta * step as f32 / segments as f32;
        push_unique(
            points,
            VectorPoint::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
            ),
        );
    }
}

fn closed_ribbon(points: Vec<VectorPoint>, positive: bool) -> VectorPath {
    let mut points = deduplicate(points);
    if (signed_area(&points) > 0.0) != positive {
        points.reverse();
    }
    let mut path = VectorPath::new(points[0]);
    for point in points.into_iter().skip(1) {
        path.line_to(point);
    }
    path.close();
    path
}

fn signed_area(points: &[VectorPoint]) -> f32 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(first, second)| first.x * second.y - second.x * first.y)
        .sum::<f32>()
        * 0.5
}

fn deduplicate(points: Vec<VectorPoint>) -> Vec<VectorPoint> {
    let mut result = Vec::with_capacity(points.len());
    for point in points {
        push_unique(&mut result, point);
    }
    result
}

fn push_unique(points: &mut Vec<VectorPoint>, point: VectorPoint) {
    if points
        .last()
        .is_none_or(|previous| !same_point(*previous, point))
    {
        points.push(point);
    }
}

fn same_point(first: VectorPoint, second: VectorPoint) -> bool {
    (first.x - second.x).abs() <= 1e-6 && (first.y - second.y).abs() <= 1e-6
}

fn offset(point: VectorPoint, normal: VectorPoint, radius: f32) -> VectorPoint {
    VectorPoint::new(point.x + normal.x * radius, point.y + normal.y * radius)
}

fn distance(first: VectorPoint, second: VectorPoint) -> f32 {
    (first.x - second.x).hypot(first.y - second.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Color;
    use crate::graphics::vector::{Camera2, Paint, Scene, Transform2};

    fn stroke(
        path: VectorPath,
        width: f32,
        closed: bool,
        join: StrokeJoin,
        cap: StrokeCap,
    ) -> CompiledStroke {
        CompiledStroke {
            path,
            width,
            closed,
            join,
            cap,
        }
    }

    fn ribbon_area(path: &VectorPath) -> f32 {
        let points: Vec<VectorPoint> = path
            .commands()
            .filter_map(|command| match *command {
                PathCommand::MoveTo(point) | PathCommand::LineTo(point) => Some(point),
                _ => None,
            })
            .collect();
        signed_area(&points)
    }

    #[test]
    fn open_stroke_has_flat_or_round_caps_and_finite_tessellation() {
        let mut skeleton = VectorPath::new(VectorPoint::new(0.0, 0.0));
        skeleton.line_to(VectorPoint::new(1.0, 0.0));
        let flat = expand_stroke(&stroke(
            skeleton.clone(),
            0.2,
            false,
            StrokeJoin::Round,
            StrokeCap::Flat,
        ));
        assert_eq!(flat.len(), 1);
        assert!(ribbon_area(&flat[0]) > 0.0);
        let flat_bounds = flat[0].bounds(Transform2::IDENTITY).unwrap();
        assert_eq!(flat_bounds.0, VectorPoint::new(0.0, -0.1));
        assert_eq!(flat_bounds.1, VectorPoint::new(1.0, 0.1));

        let round = expand_stroke(&stroke(
            skeleton,
            0.2,
            false,
            StrokeJoin::Round,
            StrokeCap::Round,
        ));
        let round_bounds = round[0].bounds(Transform2::IDENTITY).unwrap();
        assert!((round_bounds.0.x + 0.1).abs() < 1e-5);
        assert!((round_bounds.1.x - 1.1).abs() < 1e-5);
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::new(0.5, 0.0),
                viewport: VectorPoint::new(100.0, 100.0),
                world_height: 2.0,
            },
        );
        scene.draw(
            round[0].clone(),
            Transform2::IDENTITY,
            Paint::Fill(crate::graphics::vector::Fill {
                color: Color::rgba(1.0, 1.0, 1.0, 1.0),
            }),
        );
        assert!(!scene.tessellate().unwrap().indices.is_empty());
    }

    #[test]
    fn closed_stroke_produces_opposite_outer_and_inner_winding() {
        let mut skeleton = VectorPath::new(VectorPoint::new(0.0, 0.0));
        skeleton
            .line_to(VectorPoint::new(1.0, 0.0))
            .line_to(VectorPoint::new(1.0, 1.0))
            .line_to(VectorPoint::new(0.0, 1.0));
        for join in [StrokeJoin::Round, StrokeJoin::Chamfer] {
            let paths = expand_stroke(&stroke(skeleton.clone(), 0.2, true, join, StrokeCap::Flat));
            assert_eq!(paths.len(), 2);
            assert!(ribbon_area(&paths[0]) > 0.0);
            assert!(ribbon_area(&paths[1]) < 0.0);
            assert!(
                paths
                    .iter()
                    .flat_map(|path| path.commands())
                    .all(|command| {
                        let points = match *command {
                            PathCommand::MoveTo(point) | PathCommand::LineTo(point) => {
                                [point.x, point.y]
                            }
                            _ => [0.0, 0.0],
                        };
                        points.into_iter().all(f32::is_finite)
                    })
            );
        }
    }

    #[test]
    fn native_core_and_pack_overrides_compile() {
        let font = NativeFont::neurocast().unwrap();
        assert!(!font.glyph('A').paths.is_empty());
        assert!(!font.glyph('Ж').paths.is_empty());
        assert_eq!(font.glyph('🙂'), font.glyph('\u{10fffd}'));
        assert_eq!(font.glyph('0').advance, font.glyph('9').advance);
        assert_eq!(font.glyph('\u{301}').advance, 0.0);

        let pack = r##"{
            "schema_version":1,"id":"test.pack",
            "metrics":{"units_per_em":1000,"ascender":760,"descender":-220,"cap_height":700,"x_height":520,"default_advance":600,"stroke_width":68},
            "fallback":{"id":"pack.fallback","advance":700,"strokes":[{"kind":"polyline","points":[{"x":0,"y":0},{"x":100,"y":100}]}]},
            "glyphs":[{"id":"u0041","codepoint":65,"advance":900,"strokes":[{"kind":"polyline","points":[{"x":0,"y":0},{"x":100,"y":700}]}]}]
        }"##;
        let packed = NativeFont::with_packs(&[pack]).unwrap();
        assert_eq!(packed.glyph('A').advance, 0.9);
        assert_eq!(packed.glyph('🙂').advance, 0.7);
        assert!(!packed.glyph('Ж').paths.is_empty());
    }
}
