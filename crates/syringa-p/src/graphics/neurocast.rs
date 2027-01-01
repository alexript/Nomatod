//! Versioned, vector-only Neurocast font resources and deterministic glyph compilation.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::vector::{Transform2, VectorPath, VectorPoint};

const SMOKE_RESOURCE: &str = include_str!("../../assets/fonts/neurocast-smoke.json");
const CORE_RESOURCE: &str = include_str!("../../assets/fonts/neurocast-core.json");
const MAX_COORDINATE_EMS: f32 = 4.0;

/// A complete Neurocast font resource. Coordinates and advances use font units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeurocastResource {
    pub schema_version: u32,
    pub id: String,
    pub metrics: FontMetrics,
    pub fallback: GlyphResource,
    #[serde(default)]
    pub marks: Vec<MarkResource>,
    pub glyphs: Vec<GlyphResource>,
}

/// Shared vertical metrics and defaults in font units.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontMetrics {
    pub units_per_em: f32,
    pub ascender: f32,
    pub descender: f32,
    pub cap_height: f32,
    pub x_height: f32,
    pub default_advance: f32,
    pub stroke_width: f32,
}

/// A source glyph, composition, or horizontally mirrored variant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlyphResource {
    pub id: String,
    #[serde(default)]
    pub codepoint: Option<u32>,
    #[serde(default)]
    pub advance: Option<f32>,
    #[serde(default)]
    pub stroke_width: Option<f32>,
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub join: StrokeJoin,
    #[serde(default)]
    pub cap: StrokeCap,
    #[serde(default)]
    pub strokes: Vec<GlyphStroke>,
    #[serde(default)]
    pub composition: Option<GlyphComposition>,
    #[serde(default)]
    pub mirror_x_of: Option<String>,
    #[serde(default)]
    pub scale: Option<GlyphScale>,
}

/// A stroke expressed as lines, one quadratic curve, or one cubic curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GlyphStroke {
    Polyline {
        points: Vec<FontPoint>,
    },
    Quadratic {
        start: FontPoint,
        control: FontPoint,
        end: FontPoint,
    },
    Cubic {
        start: FontPoint,
        first: FontPoint,
        second: FontPoint,
        end: FontPoint,
    },
}

/// A point in the font's coordinate system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontPoint {
    pub x: f32,
    pub y: f32,
}

/// Stroke join retained by the compiled resource for stroke-capable renderers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeJoin {
    #[default]
    Round,
    Chamfer,
}

/// Stroke cap retained by the compiled resource for stroke-capable renderers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeCap {
    #[default]
    Round,
    Flat,
}

/// A base glyph and zero or more anchored marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlyphComposition {
    pub base: String,
    #[serde(default)]
    pub marks: Vec<MarkPlacement>,
}

/// A reusable mark and its anchor relative to the base glyph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkPlacement {
    pub id: String,
    pub anchor: MarkAnchor,
    #[serde(default)]
    pub offset: FontPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkAnchor {
    Top,
    Center,
    Below,
}

/// A named zero-advance glyph available to compositions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkResource {
    pub id: String,
    pub glyph: GlyphResource,
}

/// Non-uniform scale applied after direct geometry, composition, or mirroring.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlyphScale {
    pub x: f32,
    pub y: f32,
}

/// A compiled stroke in em units, with its resource styling preserved.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledStroke {
    pub path: VectorPath,
    pub width: f32,
    pub closed: bool,
    pub join: StrokeJoin,
    pub cap: StrokeCap,
}

/// Deterministic geometry and advance for one resolved glyph.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedGlyph {
    pub advance: f32,
    pub strokes: Vec<CompiledStroke>,
}

impl ResolvedGlyph {
    pub fn paths(&self) -> impl Iterator<Item = &VectorPath> {
        self.strokes.iter().map(|stroke| &stroke.path)
    }
}

/// A schema or glyph resolution error with a stable resource path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeurocastError {
    pub path: String,
    pub message: String,
}

impl NeurocastError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for NeurocastError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for NeurocastError {}

impl NeurocastResource {
    /// Parses and fully validates a resource, including all reference graphs.
    pub fn from_json(json: &str) -> Result<Self, NeurocastError> {
        let resource: Self = serde_json::from_str(json)
            .map_err(|error| NeurocastError::new("resource", error.to_string()))?;
        resource.validate()?;
        Ok(resource)
    }

    /// Returns the small built-in resource used to exercise every schema feature.
    pub fn smoke() -> Self {
        Self::from_json(SMOKE_RESOURCE).expect("built-in Neurocast smoke resource must be valid")
    }

    /// Loads the embedded ASCII, Latin-1, Latin Extended-A, and Greek core set.
    pub fn core() -> Self {
        Self::from_json(CORE_RESOURCE).expect("embedded Neurocast core resource must be valid")
    }

    /// Validates identifiers, Unicode mappings, geometry, advances, and references.
    pub fn validate(&self) -> Result<(), NeurocastError> {
        if self.schema_version != 1 {
            return Err(NeurocastError::new(
                "schema_version",
                "only schema_version 1 is supported",
            ));
        }
        validate_id("id", &self.id)?;
        self.validate_metrics()?;

        let mut ids = BTreeSet::new();
        let mut codepoints = BTreeMap::new();
        for (index, glyph) in self.glyphs.iter().enumerate() {
            let path = format!("glyphs[{index}]");
            validate_glyph(self, glyph, &path, false)?;
            if !ids.insert(glyph.id.as_str()) {
                return Err(NeurocastError::new(
                    format!("{path}.id"),
                    "duplicate glyph or mark id",
                ));
            }
            if let Some(codepoint) = glyph.codepoint {
                if let Some(previous) = codepoints.insert(codepoint, glyph.id.as_str()) {
                    return Err(NeurocastError::new(
                        format!("{path}.codepoint"),
                        format!("codepoint is already assigned to {previous}"),
                    ));
                }
            }
        }
        for (index, mark) in self.marks.iter().enumerate() {
            let path = format!("marks[{index}]");
            if mark.id != mark.glyph.id {
                return Err(NeurocastError::new(
                    format!("{path}.id"),
                    "mark id and glyph id must match",
                ));
            }
            validate_glyph(self, &mark.glyph, &format!("{path}.glyph"), true)?;
            if !ids.insert(mark.id.as_str()) {
                return Err(NeurocastError::new(
                    format!("{path}.id"),
                    "duplicate glyph or mark id",
                ));
            }
            if let Some(codepoint) = mark.glyph.codepoint {
                if let Some(previous) = codepoints.insert(codepoint, mark.id.as_str()) {
                    return Err(NeurocastError::new(
                        format!("{path}.glyph.codepoint"),
                        format!("codepoint is already assigned to {previous}"),
                    ));
                }
            }
        }
        validate_glyph(self, &self.fallback, "fallback", false)?;
        if self.fallback.strokes.is_empty() {
            return Err(NeurocastError::new(
                "fallback.strokes",
                "fallback must contain visible geometry",
            ));
        }

        self.resolve_internal(&self.fallback, &mut Vec::new(), true)?;
        for glyph in &self.glyphs {
            self.resolve_internal(glyph, &mut Vec::new(), false)?;
        }
        Ok(())
    }

    /// Resolves a glyph by stable id, using the resource fallback when absent.
    pub fn resolve_id(&self, id: &str) -> Result<ResolvedGlyph, NeurocastError> {
        self.validate()?;
        match self.glyphs.iter().find(|glyph| glyph.id == id) {
            Some(glyph) => self.resolve_internal(glyph, &mut Vec::new(), false),
            None => self.resolve_internal(&self.fallback, &mut Vec::new(), true),
        }
    }

    /// Resolves a Unicode scalar, using the deterministic fallback when unmapped.
    pub fn resolve_char(&self, character: char) -> Result<ResolvedGlyph, NeurocastError> {
        self.validate()?;
        let codepoint = character as u32;
        match self
            .glyphs
            .iter()
            .chain(self.marks.iter().map(|mark| &mark.glyph))
            .find(|glyph| glyph.codepoint == Some(codepoint))
        {
            Some(glyph) => {
                let is_mark = self.marks.iter().any(|mark| mark.glyph.id == glyph.id);
                self.resolve_internal(glyph, &mut Vec::new(), is_mark)
            }
            None => self.resolve_internal(&self.fallback, &mut Vec::new(), true),
        }
    }

    /// Resolves every mapped codepoint after one shared validation pass.
    pub fn resolve_all(&self) -> Result<BTreeMap<u32, ResolvedGlyph>, NeurocastError> {
        self.validate()?;
        self.glyphs
            .iter()
            .map(|glyph| (glyph, false))
            .chain(self.marks.iter().map(|mark| (&mark.glyph, true)))
            .filter_map(|(glyph, is_mark)| {
                glyph.codepoint.map(|codepoint| (glyph, codepoint, is_mark))
            })
            .map(|(glyph, codepoint, is_mark)| {
                self.resolve_internal(glyph, &mut Vec::new(), is_mark)
                    .map(|resolved| (codepoint, resolved))
            })
            .collect()
    }

    fn validate_metrics(&self) -> Result<(), NeurocastError> {
        let metrics = self.metrics;
        finite("metrics.units_per_em", metrics.units_per_em)?;
        if !(16.0..=32_768.0).contains(&metrics.units_per_em) {
            return Err(NeurocastError::new(
                "metrics.units_per_em",
                "must be in 16..=32768",
            ));
        }
        for (name, value) in [
            ("ascender", metrics.ascender),
            ("descender", metrics.descender),
            ("cap_height", metrics.cap_height),
            ("x_height", metrics.x_height),
            ("default_advance", metrics.default_advance),
            ("stroke_width", metrics.stroke_width),
        ] {
            let path = format!("metrics.{name}");
            finite(&path, value)?;
            if value.abs() > metrics.units_per_em * MAX_COORDINATE_EMS {
                return Err(NeurocastError::new(
                    path,
                    "metric is outside the coordinate range",
                ));
            }
        }
        if metrics.ascender <= 0.0
            || metrics.descender >= 0.0
            || metrics.cap_height <= 0.0
            || metrics.x_height <= 0.0
            || metrics.x_height > metrics.cap_height
            || metrics.cap_height > metrics.ascender
            || metrics.default_advance <= 0.0
            || metrics.stroke_width <= 0.0
        {
            return Err(NeurocastError::new(
                "metrics",
                "vertical metrics, advance, and stroke width have invalid ordering or signs",
            ));
        }
        Ok(())
    }

    fn find_glyph(&self, id: &str) -> Option<&GlyphResource> {
        self.glyphs.iter().find(|glyph| glyph.id == id)
    }

    fn find_mark(&self, id: &str) -> Option<&MarkResource> {
        self.marks.iter().find(|mark| mark.id == id)
    }

    fn resolve_internal(
        &self,
        glyph: &GlyphResource,
        stack: &mut Vec<String>,
        is_mark: bool,
    ) -> Result<ResolvedGlyph, NeurocastError> {
        if stack.iter().any(|id| id == &glyph.id) {
            return Err(NeurocastError::new(
                format!("glyphs.{}", glyph.id),
                format!("composition or mirror cycle: {}", stack.join(" -> ")),
            ));
        }
        stack.push(glyph.id.clone());
        let result = self.resolve_uncycled(glyph, stack, is_mark);
        stack.pop();
        result
    }

    fn resolve_uncycled(
        &self,
        glyph: &GlyphResource,
        stack: &mut Vec<String>,
        is_mark: bool,
    ) -> Result<ResolvedGlyph, NeurocastError> {
        let default_advance = if is_mark {
            0.0
        } else {
            self.metrics.default_advance
        };
        let mut resolved = if let Some(source_id) = &glyph.mirror_x_of {
            let source = self.find_glyph(source_id).ok_or_else(|| {
                NeurocastError::new(
                    format!("glyphs.{}.mirror_x_of", glyph.id),
                    format!("unknown glyph {source_id}"),
                )
            })?;
            let mut source = self.resolve_internal(source, stack, false)?;
            let mirror = Transform2 {
                translation: VectorPoint::new(source.advance, 0.0),
                scale: VectorPoint::new(-1.0, 1.0),
                ..Transform2::IDENTITY
            };
            for stroke in &mut source.strokes {
                stroke.path = stroke.path.transformed(mirror);
                stroke.width = glyph
                    .stroke_width
                    .unwrap_or(stroke.width * self.metrics.units_per_em)
                    / self.metrics.units_per_em;
            }
            source
        } else if let Some(composition) = &glyph.composition {
            let base = self.find_glyph(&composition.base).ok_or_else(|| {
                NeurocastError::new(
                    format!("glyphs.{}.composition.base", glyph.id),
                    format!("unknown glyph {}", composition.base),
                )
            })?;
            let mut resolved = self.resolve_internal(base, stack, false)?;
            let composition_advance = glyph.advance.map_or(resolved.advance, |advance| {
                advance / self.metrics.units_per_em
            });
            for placement in &composition.marks {
                let mark = self.find_mark(&placement.id).ok_or_else(|| {
                    NeurocastError::new(
                        format!("glyphs.{}.composition.marks", glyph.id),
                        format!("unknown mark {}", placement.id),
                    )
                })?;
                let mut mark = self.resolve_internal(&mark.glyph, stack, true)?;
                let y = match placement.anchor {
                    MarkAnchor::Top => self.metrics.ascender,
                    MarkAnchor::Center => self.metrics.x_height * 0.5,
                    MarkAnchor::Below => self.metrics.descender,
                };
                let translation = Transform2 {
                    translation: VectorPoint::new(
                        (composition_advance * self.metrics.units_per_em * 0.5
                            + placement.offset.x)
                            / self.metrics.units_per_em,
                        (y + placement.offset.y) / self.metrics.units_per_em,
                    ),
                    ..Transform2::IDENTITY
                };
                for stroke in &mut mark.strokes {
                    stroke.path = stroke.path.transformed(translation);
                }
                resolved.strokes.extend(mark.strokes);
            }
            resolved
        } else {
            ResolvedGlyph {
                advance: glyph.advance.unwrap_or(default_advance) / self.metrics.units_per_em,
                strokes: compile_strokes(self, glyph),
            }
        };

        if let Some(advance) = glyph.advance {
            resolved.advance = advance / self.metrics.units_per_em;
        }
        if let Some(scale) = glyph.scale {
            let transform = Transform2 {
                scale: VectorPoint::new(scale.x, scale.y),
                ..Transform2::IDENTITY
            };
            for stroke in &mut resolved.strokes {
                stroke.path = stroke.path.transformed(transform);
                stroke.width *= scale.x.min(scale.y);
            }
            resolved.advance *= scale.x;
        }
        Ok(resolved)
    }
}

fn validate_glyph(
    font: &NeurocastResource,
    glyph: &GlyphResource,
    path: &str,
    is_mark: bool,
) -> Result<(), NeurocastError> {
    validate_id(&format!("{path}.id"), &glyph.id)?;
    if let Some(codepoint) = glyph.codepoint {
        if char::from_u32(codepoint).is_none() {
            return Err(NeurocastError::new(
                format!("{path}.codepoint"),
                "not a Unicode scalar value",
            ));
        }
    }
    let coordinate_limit = font.metrics.units_per_em * MAX_COORDINATE_EMS;
    if let Some(advance) = glyph.advance {
        finite(&format!("{path}.advance"), advance)?;
        if (is_mark && advance != 0.0)
            || (!is_mark && advance <= 0.0)
            || advance.abs() > coordinate_limit
        {
            return Err(NeurocastError::new(
                format!("{path}.advance"),
                if is_mark {
                    "mark advance must be zero"
                } else {
                    "advance must be positive and within the coordinate range"
                },
            ));
        }
    }
    if let Some(width) = glyph.stroke_width {
        finite(&format!("{path}.stroke_width"), width)?;
        if width <= 0.0 || width > coordinate_limit {
            return Err(NeurocastError::new(
                format!("{path}.stroke_width"),
                "stroke width must be positive and within the coordinate range",
            ));
        }
    }
    if glyph.composition.is_some() && glyph.mirror_x_of.is_some() {
        return Err(NeurocastError::new(
            path,
            "composition and mirror_x_of are mutually exclusive",
        ));
    }
    if (glyph.composition.is_some() || glyph.mirror_x_of.is_some()) && !glyph.strokes.is_empty() {
        return Err(NeurocastError::new(
            format!("{path}.strokes"),
            "derived glyphs cannot also contain direct strokes",
        ));
    }
    if glyph.composition.is_none() && glyph.mirror_x_of.is_none() && glyph.strokes.is_empty() {
        let allowed_empty = matches!(glyph.codepoint, Some(0x20 | 0xA0 | 0x2000..=0x200A));
        if !allowed_empty {
            return Err(NeurocastError::new(
                format!("{path}.strokes"),
                "only space, non-breaking space, and U+2000..=200A may be empty",
            ));
        }
    }
    for (index, stroke) in glyph.strokes.iter().enumerate() {
        let stroke_path = format!("{path}.strokes[{index}]");
        match stroke {
            GlyphStroke::Polyline { points } => {
                if points.len() < 2 {
                    return Err(NeurocastError::new(
                        stroke_path,
                        "polyline requires at least two points",
                    ));
                }
                for (index, point) in points.iter().enumerate() {
                    validate_point(
                        &format!("{stroke_path}.points[{index}]"),
                        *point,
                        coordinate_limit,
                    )?;
                }
            }
            GlyphStroke::Quadratic {
                start,
                control,
                end,
            } => {
                for (name, point) in [("start", start), ("control", control), ("end", end)] {
                    validate_point(&format!("{stroke_path}.{name}"), *point, coordinate_limit)?;
                }
            }
            GlyphStroke::Cubic {
                start,
                first,
                second,
                end,
            } => {
                for (name, point) in [
                    ("start", start),
                    ("first", first),
                    ("second", second),
                    ("end", end),
                ] {
                    validate_point(&format!("{stroke_path}.{name}"), *point, coordinate_limit)?;
                }
            }
        }
    }
    if let Some(composition) = &glyph.composition {
        if font.find_glyph(&composition.base).is_none() {
            return Err(NeurocastError::new(
                format!("{path}.composition.base"),
                format!("unknown glyph {}", composition.base),
            ));
        }
        for (index, placement) in composition.marks.iter().enumerate() {
            if font.find_mark(&placement.id).is_none() {
                return Err(NeurocastError::new(
                    format!("{path}.composition.marks[{index}].id"),
                    format!("unknown mark {}", placement.id),
                ));
            }
            validate_point(
                &format!("{path}.composition.marks[{index}].offset"),
                placement.offset,
                coordinate_limit,
            )?;
        }
    }
    if let Some(source) = &glyph.mirror_x_of {
        if font.find_glyph(source).is_none() {
            return Err(NeurocastError::new(
                format!("{path}.mirror_x_of"),
                format!("unknown glyph {source}"),
            ));
        }
    }
    if let Some(scale) = glyph.scale {
        for (name, value) in [("x", scale.x), ("y", scale.y)] {
            finite(&format!("{path}.scale.{name}"), value)?;
            if !(0.05..=8.0).contains(&value) {
                return Err(NeurocastError::new(
                    format!("{path}.scale.{name}"),
                    "scale must be in 0.05..=8",
                ));
            }
        }
    }
    Ok(())
}

fn compile_strokes(font: &NeurocastResource, glyph: &GlyphResource) -> Vec<CompiledStroke> {
    let units = font.metrics.units_per_em;
    let width = glyph.stroke_width.unwrap_or(font.metrics.stroke_width) / units;
    glyph
        .strokes
        .iter()
        .map(|stroke| {
            let point = |point: &FontPoint| VectorPoint::new(point.x / units, point.y / units);
            let mut path = match stroke {
                GlyphStroke::Polyline { points } => {
                    let mut points = points.iter();
                    let mut path =
                        VectorPath::new(point(points.next().expect("validated polyline")));
                    for next in points {
                        path.line_to(point(next));
                    }
                    path
                }
                GlyphStroke::Quadratic {
                    start,
                    control,
                    end,
                } => {
                    let mut path = VectorPath::new(point(start));
                    path.quadratic_to(point(control), point(end));
                    path
                }
                GlyphStroke::Cubic {
                    start,
                    first,
                    second,
                    end,
                } => {
                    let mut path = VectorPath::new(point(start));
                    path.cubic_to(point(first), point(second), point(end));
                    path
                }
            };
            if glyph.closed {
                path.close();
            }
            CompiledStroke {
                path,
                width,
                closed: glyph.closed,
                join: glyph.join,
                cap: glyph.cap,
            }
        })
        .collect()
}

fn validate_id(path: &str, id: &str) -> Result<(), NeurocastError> {
    if id.is_empty()
        || !id.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
    {
        return Err(NeurocastError::new(
            path,
            "id must be non-empty ASCII letters, digits, '.', '_', or '-'",
        ));
    }
    Ok(())
}

fn finite(path: &str, value: f32) -> Result<(), NeurocastError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(NeurocastError::new(path, "value must be finite"))
    }
}

fn validate_point(path: &str, point: FontPoint, limit: f32) -> Result<(), NeurocastError> {
    finite(&format!("{path}.x"), point.x)?;
    finite(&format!("{path}.y"), point.y)?;
    if point.x.abs() > limit || point.y.abs() > limit {
        return Err(NeurocastError::new(
            path,
            "point is outside the coordinate range",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(glyph: &ResolvedGlyph) -> Vec<(VectorPoint, VectorPoint)> {
        glyph
            .paths()
            .map(|path| {
                path.bounds(Transform2::IDENTITY)
                    .expect("visible stroke bounds")
            })
            .collect()
    }

    #[test]
    fn smoke_resource_covers_empty_space_curves_composition_mirror_and_fallback() {
        let font = NeurocastResource::smoke();
        assert_eq!(font.schema_version, 1);
        assert_eq!(font.resolve_char(' ').unwrap().advance, 0.6);
        assert!(font.resolve_char(' ').unwrap().strokes.is_empty());
        assert!(font.resolve_char('\u{a0}').unwrap().strokes.is_empty());

        let base = font.resolve_char('A').unwrap();
        let composed = font.resolve_char('\u{c1}').unwrap();
        assert_eq!(base.advance, composed.advance);
        assert_eq!(composed.strokes.len(), base.strokes.len() + 1);
        assert_eq!(composed.strokes[0].join, StrokeJoin::Round);
        assert_eq!(composed.strokes[0].cap, StrokeCap::Round);

        let mirrored = font.resolve_char('d').unwrap();
        let source = font.resolve_char('b').unwrap();
        assert_ne!(mirrored.strokes[0].path, source.strokes[0].path);
        let mirrored_bounds = bounds(&mirrored)[0];
        let source_bounds = bounds(&source)[0];
        assert!((mirrored_bounds.0.x - (source.advance - source_bounds.1.x)).abs() < 1e-5);
        assert!((mirrored_bounds.1.x - (source.advance - source_bounds.0.x)).abs() < 1e-5);
        assert_eq!(mirrored_bounds.0.y, source_bounds.0.y);
        assert_eq!(mirrored_bounds.1.y, source_bounds.1.y);
        assert!(mirrored.strokes[0].closed);
        assert_eq!(
            font.glyphs
                .iter()
                .filter(|glyph| glyph.codepoint == Some('d' as u32))
                .count(),
            1
        );
        assert!(
            font.glyphs
                .iter()
                .find(|glyph| glyph.codepoint == Some('d' as u32))
                .unwrap()
                .strokes
                .is_empty()
        );

        assert_eq!(
            font.resolve_char('Ж').unwrap(),
            font.resolve_id("missing").unwrap()
        );
        assert!(!font.resolve_char('Ж').unwrap().strokes.is_empty());
        for glyph in &font.glyphs {
            for stroke in &font.resolve_id(&glyph.id).unwrap().strokes {
                assert!(stroke.width.is_finite() && stroke.width > 0.0);
                if let Some((minimum, maximum)) = stroke.path.bounds(Transform2::IDENTITY) {
                    for coordinate in [minimum.x, minimum.y, maximum.x, maximum.y] {
                        assert!(coordinate.is_finite());
                    }
                }
            }
        }
    }

    #[test]
    fn quadratic_cubic_scale_and_overrides_compile() {
        let font = NeurocastResource::smoke();
        let curve = font.resolve_id("smoke.curves").unwrap();
        assert_eq!(curve.strokes.len(), 2);
        assert_eq!(curve.advance, 0.5);
        assert_eq!(curve.strokes[0].width, 0.08);
        assert_eq!(curve.strokes[0].join, StrokeJoin::Chamfer);
        assert_eq!(curve.strokes[0].cap, StrokeCap::Flat);
        let scaled = font.resolve_id("smoke.scaled").unwrap();
        assert_eq!(scaled.advance, curve.advance * 0.5);
        assert_eq!(scaled.strokes.len(), curve.strokes.len());
    }

    #[test]
    fn core_resource_covers_ascii_latin_and_greek_with_distinct_forms() {
        let font = NeurocastResource::core();
        let resolved = font.resolve_all().unwrap();
        let required = (0x20..=0x7e)
            .chain(0xa0..=0xff)
            .chain(0x100..=0x17f)
            .chain((0x391..=0x3a9).filter(|codepoint| *codepoint != 0x3a2))
            .chain(0x3b1..=0x3c9);
        for codepoint in required {
            assert!(
                resolved.contains_key(&codepoint),
                "missing U+{codepoint:04X}"
            );
        }
        assert!(resolved[&0x20].strokes.is_empty());
        assert!(resolved[&0xa0].strokes.is_empty());
        let digit_advances: BTreeSet<u32> = ('0'..='9')
            .map(|digit| (resolved[&(digit as u32)].advance * 1000.0).round() as u32)
            .collect();
        assert_eq!(digit_advances, BTreeSet::from([600]));
        assert_ne!(resolved[&('I' as u32)], resolved[&('l' as u32)]);
        assert_ne!(resolved[&('I' as u32)], resolved[&('1' as u32)]);
        assert_ne!(resolved[&('l' as u32)], resolved[&('1' as u32)]);
        assert_ne!(resolved[&('O' as u32)], resolved[&('0' as u32)]);
        assert_ne!(resolved[&('q' as u32)], resolved[&('p' as u32)]);
        assert_eq!(
            font.glyphs
                .iter()
                .find(|glyph| glyph.codepoint == Some('q' as u32))
                .unwrap()
                .mirror_x_of
                .as_deref(),
            Some("u0070")
        );
        assert_eq!(
            resolved[&('m' as u32)].strokes.len(),
            resolved[&('r' as u32)].strokes.len() + resolved[&('n' as u32)].strokes.len()
        );
        assert!(resolved[&('Á' as u32)].strokes.len() > resolved[&('A' as u32)].strokes.len());
        assert_eq!(
            resolved[&('Á' as u32)].advance,
            resolved[&('A' as u32)].advance
        );
        assert_eq!(
            resolved[&('Ά' as u32)].strokes.len(),
            resolved[&('Α' as u32)].strokes.len() + 1
        );

        let round_bounds = bounds(&resolved[&('O' as u32)]);
        let flat_bounds = bounds(&resolved[&('H' as u32)]);
        let round_y: Vec<f32> = round_bounds
            .iter()
            .flat_map(|(minimum, maximum)| [minimum.y, maximum.y])
            .collect();
        let flat_y: Vec<f32> = flat_bounds
            .iter()
            .flat_map(|(minimum, maximum)| [minimum.y, maximum.y])
            .collect();
        let minimum = |values: &[f32]| values.iter().copied().fold(f32::INFINITY, f32::min);
        let maximum = |values: &[f32]| values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(minimum(&round_y) < minimum(&flat_y));
        assert!(maximum(&round_y) > maximum(&flat_y));
        for glyph in resolved.values() {
            assert!(glyph.advance.is_finite() && glyph.advance >= 0.0);
            for stroke in &glyph.strokes {
                assert!(stroke.width.is_finite() && stroke.width > 0.0);
                if let Some((minimum, maximum)) = stroke.path.bounds(Transform2::IDENTITY) {
                    assert!(
                        [minimum.x, minimum.y, maximum.x, maximum.y]
                            .into_iter()
                            .all(f32::is_finite)
                    );
                }
            }
        }
    }

    #[test]
    fn extended_resource_covers_cyrillic_symbols_and_unicode_whitespace() {
        let font = NeurocastResource::core();
        let resolved = font.resolve_all().unwrap();
        let whitespace = 0x2000..=0x200a;
        let currencies = [
            0xa2, 0xa3, 0xa5, 0x20a9, 0x20aa, 0x20ab, 0x20ac, 0x20b4, 0x20ba, 0x20bd,
        ];
        let arrows = [
            0x2190, 0x2191, 0x2192, 0x2193, 0x2194, 0x2195, 0x2196, 0x2197, 0x2198, 0x2199, 0x21a9,
            0x21bb, 0x21c4, 0x21c5, 0x21c6, 0x21cb, 0x21e7, 0x21e9,
        ];
        let math = [
            0xb1, 0xd7, 0xf7, 0x2211, 0x2212, 0x221a, 0x221e, 0x2248, 0x2260, 0x2264, 0x2265,
        ];
        let hud = [
            0x25a1, 0x25ab, 0x25b2, 0x25b6, 0x25bc, 0x25c0, 0x25c7, 0x25cb, 0x25ce, 0x25c9, 0x25ef,
        ];
        let required = (0x400..=0x45f)
            .chain([0x490, 0x491])
            .chain(whitespace.clone())
            .chain(0x2010..=0x2027)
            .chain(currencies)
            .chain(arrows)
            .chain(math)
            .chain(hud);
        for codepoint in required {
            assert!(
                resolved.contains_key(&codepoint),
                "missing extended U+{codepoint:04X}"
            );
        }
        for codepoint in whitespace {
            let glyph = &resolved[&codepoint];
            assert!(glyph.strokes.is_empty());
            assert!(glyph.advance > 0.0);
        }
        assert!(resolved[&0x401].strokes.len() > resolved[&0x415].strokes.len());
        assert!(resolved[&0x40d].strokes.len() > resolved[&0x418].strokes.len());
        assert_ne!(resolved[&0x418], resolved[&('N' as u32)]);
        assert_ne!(resolved[&0x42f], resolved[&('R' as u32)]);
        assert!(resolved[&0x403].strokes.len() > resolved[&0x393].strokes.len());
        assert!(resolved[&0x45c].strokes.len() > resolved[&0x43a].strokes.len());
        assert_eq!(resolved[&0x25ab].advance, resolved[&0x25a1].advance * 0.55);
        for codepoint in [0x20ac, 0x20bd, 0x20b4, 0x20ba, 0x20a9, 0x20aa, 0x20ab] {
            assert!(!resolved[&codepoint].strokes.is_empty());
        }
    }

    #[test]
    fn complete_resource_validates_every_composition_anchor_and_fallback() {
        let font = NeurocastResource::core();
        let resolved = font.resolve_all().unwrap();
        let mut anchors = BTreeSet::new();
        for glyph in &font.glyphs {
            if let Some(composition) = &glyph.composition {
                assert!(font.find_glyph(&composition.base).is_some());
                for placement in &composition.marks {
                    assert!(font.find_mark(&placement.id).is_some());
                    anchors.insert(placement.anchor);
                }
            }
            if let Some(source) = &glyph.mirror_x_of {
                assert!(font.find_glyph(source).is_some());
            }
        }
        assert_eq!(
            anchors,
            BTreeSet::from([MarkAnchor::Top, MarkAnchor::Center, MarkAnchor::Below])
        );
        let fallback = font.resolve_char('\u{1f642}').unwrap();
        assert_eq!(fallback, font.resolve_id("missing").unwrap());
        assert!(!fallback.strokes.is_empty());
        for (codepoint, glyph) in resolved {
            let is_whitespace = matches!(codepoint, 0x20 | 0xa0 | 0x2000..=0x200a);
            assert!(
                is_whitespace || !glyph.strokes.is_empty(),
                "empty U+{codepoint:04X}"
            );
        }
    }

    #[test]
    fn core_resource_exports_cpu_only_svg_specimens() {
        use crate::graphics::vector::{Camera2, Paint, Scene, Stroke};
        use crate::graphics::{Color, save_scene_svg};

        let font = NeurocastResource::core();
        let resolved = font.resolve_all().unwrap();
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/visual-diagnostics/fonts");
        let mut scene = Scene::new(
            Color::rgba(0.025, 0.035, 0.055, 1.0),
            Camera2 {
                center: VectorPoint::new(800.0, 500.0),
                viewport: VectorPoint::new(1600.0, 1000.0),
                world_height: 1000.0,
            },
        );
        for (index, glyph) in font.glyphs.iter().take(400).enumerate() {
            let resolved = &resolved[&glyph.codepoint.unwrap()];
            let transform = Transform2 {
                translation: VectorPoint::new(
                    30.0 + (index % 20) as f32 * 78.0,
                    900.0 - (index / 20) as f32 * 45.0,
                ),
                scale: VectorPoint::new(45.0, 45.0),
                ..Transform2::IDENTITY
            };
            for stroke in &resolved.strokes {
                scene.draw(
                    stroke.path.clone(),
                    transform,
                    Paint::Stroke(Stroke {
                        color: Color::rgba(0.65, 0.95, 0.88, 1.0),
                        width: stroke.width,
                    }),
                );
            }
        }
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.indices.is_empty());
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| vertex.position.into_iter().all(f32::is_finite))
        );
        save_scene_svg(&scene, 1600, 1000, output.join("neurocast-core.svg")).unwrap();

        let mut extended = Scene::new(
            Color::rgba(0.025, 0.035, 0.055, 1.0),
            Camera2 {
                center: VectorPoint::new(800.0, 250.0),
                viewport: VectorPoint::new(1600.0, 500.0),
                world_height: 500.0,
            },
        );
        for (index, glyph) in font.glyphs.iter().skip(400).enumerate() {
            let resolved = &resolved[&glyph.codepoint.unwrap()];
            let transform = Transform2 {
                translation: VectorPoint::new(
                    30.0 + (index % 20) as f32 * 78.0,
                    400.0 - (index / 20) as f32 * 45.0,
                ),
                scale: VectorPoint::new(45.0, 45.0),
                ..Transform2::IDENTITY
            };
            for stroke in &resolved.strokes {
                extended.draw(
                    stroke.path.clone(),
                    transform,
                    Paint::Stroke(Stroke {
                        color: Color::rgba(0.72, 0.82, 1.0, 1.0),
                        width: stroke.width,
                    }),
                );
            }
        }
        let extended_mesh = extended.tessellate().unwrap();
        assert!(!extended_mesh.indices.is_empty());
        assert!(
            extended_mesh
                .vertices
                .iter()
                .all(|vertex| vertex.position.into_iter().all(f32::is_finite))
        );
        save_scene_svg(&extended, 1600, 500, output.join("neurocast-extended.svg")).unwrap();

        let mut pairs = Scene::new(
            Color::rgba(0.025, 0.035, 0.055, 1.0),
            Camera2 {
                center: VectorPoint::new(600.0, 120.0),
                viewport: VectorPoint::new(1200.0, 240.0),
                world_height: 240.0,
            },
        );
        let mut x = 30.0;
        for character in ['I', 'l', '1', 'O', '0', 'r', 'n', 'm', 'C', 'G', 'c', 'e'] {
            let glyph = &resolved[&(character as u32)];
            let transform = Transform2 {
                translation: VectorPoint::new(x, 55.0),
                scale: VectorPoint::new(120.0, 120.0),
                ..Transform2::IDENTITY
            };
            for stroke in &glyph.strokes {
                pairs.draw(
                    stroke.path.clone(),
                    transform,
                    Paint::Stroke(Stroke {
                        color: Color::rgba(0.95, 0.8, 0.45, 1.0),
                        width: stroke.width,
                    }),
                );
            }
            x += glyph.advance * 120.0 + 20.0;
        }
        save_scene_svg(&pairs, 1200, 240, output.join("neurocast-core-pairs.svg")).unwrap();
    }

    #[test]
    fn typography_metrics_side_clearance_and_fallback_are_stable() {
        let resource = NeurocastResource::core();
        assert_eq!(resource.metrics.x_height, 520.0);
        assert_eq!(resource.metrics.cap_height, 700.0);
        let resolved = resource.resolve_all().unwrap();
        let fallback = resource.resolve_char('🙂').unwrap();
        for (codepoint, glyph) in &resolved {
            let character = char::from_u32(*codepoint).unwrap();
            assert_ne!(glyph, &fallback, "unexpected fallback U+{codepoint:04X}");
            if !(character.is_alphabetic() || character.is_ascii_digit())
                || glyph.strokes.is_empty()
            {
                continue;
            }
            let bounds = bounds(glyph);
            let minimum_x = bounds
                .iter()
                .map(|(minimum, _)| minimum.x)
                .fold(f32::INFINITY, f32::min);
            let maximum_x = bounds
                .iter()
                .map(|(_, maximum)| maximum.x)
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                minimum_x >= 0.039,
                "left clearance U+{codepoint:04X}: {minimum_x}"
            );
            assert!(
                glyph.advance - maximum_x >= 0.039,
                "right clearance U+{codepoint:04X}: {}",
                glyph.advance - maximum_x
            );
        }
        let x_bounds = bounds(&resolved[&('x' as u32)]);
        let h_bounds = bounds(&resolved[&('H' as u32)]);
        assert_eq!(x_bounds[0].1.y, 0.52);
        assert_eq!(h_bounds[0].1.y, 0.7);

        let first = crate::graphics::text::VectorFont::neurocast().unwrap();
        let second = crate::graphics::text::VectorFont::neurocast().unwrap();
        for character in ['神', '語', '🙂', '🚀'] {
            assert_eq!(first.glyph(character), second.glyph(character));
            assert_eq!(first.glyph(character), first.glyph('\u{10fffd}'));
        }
    }

    fn native_specimen_scene() -> crate::graphics::vector::Scene {
        use crate::graphics::text::{TextRun, TextStyle, VectorFont};
        use crate::graphics::vector::{Camera2, Scene};

        let font = VectorFont::neurocast().unwrap();
        let mut scene = Scene::new(
            crate::graphics::Color::rgba(0.018, 0.022, 0.028, 1.0),
            Camera2 {
                center: VectorPoint::new(960.0, 540.0),
                viewport: VectorPoint::new(1920.0, 1080.0),
                world_height: 1080.0,
            },
        );
        let lines = [
            "Neurocast Aa Gg Rr 0123456789 I l 1 O 0 rn m",
            "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ",
            "абвгдеёжзийклмнопрстуфхцчшщъыьэюя ЄІЇҐ Ў ЂЉЊЋЌЏ Ѓ",
            "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ αβγδεζηθικλμνξοπρςστυφχψω",
            "! ? ... — “ ” ‘ ’ « » † ‡ • …",
            "€ £ ¥ ₽ ₴ ₺ ₩ ¢ ₪ ₫ ← ↑ → ↓ ↔ ↕ − ± × ÷ ≈ ≠ ≤ ≥ ∞ √ ∑",
            "□ ▫ ▲ ▶ ▼ ◀ ◇ ○ ◎ ◉ ◯",
            "神 語 🙂 🚀 Ekran Привет Ω±∞",
        ];
        let mut y = 1000.0;
        for size in [40.0, 24.0, 18.0] {
            for line in lines {
                let layout = TextRun {
                    origin: VectorPoint::new(50.0, y),
                    color: crate::graphics::Color::rgba(0.86, 0.88, 0.9, 1.0),
                    style: TextStyle {
                        font_size: size,
                        line_height: size * 1.35,
                        max_width: None,
                        align: crate::graphics::text::TextAlign::Left,
                    },
                }
                .draw(&font, &mut scene, line);
                assert!(
                    layout.width <= 1830.0,
                    "specimen line width {}",
                    layout.width
                );
                y -= size * 1.35;
            }
            y -= 42.0;
        }
        for (index, digit) in ('0'..='9').enumerate() {
            TextRun {
                origin: VectorPoint::new(1840.0, 1000.0 - index as f32 * 28.0),
                color: crate::graphics::Color::rgba(0.95, 0.95, 0.95, 1.0),
                style: TextStyle {
                    font_size: 24.0,
                    line_height: 32.0,
                    max_width: None,
                    align: crate::graphics::text::TextAlign::Left,
                },
            }
            .draw(&font, &mut scene, &digit.to_string());
        }
        scene
    }

    fn specimen_output_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/visual-diagnostics/fonts")
    }

    #[test]
    fn full_specimen_page_covers_scripts_and_symbols_at_18_24_40_px() {
        let scene = native_specimen_scene();
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.indices.is_empty());
        assert!(
            mesh.vertices
                .iter()
                .all(|vertex| vertex.position.into_iter().all(f32::is_finite))
        );
        let svg = crate::graphics::scene_to_svg(&scene, 1920, 1080);
        assert!(svg.starts_with("<svg ") && svg.trim_end().ends_with("</svg>"));
        let output = specimen_output_dir();
        std::fs::create_dir_all(&output).unwrap();
        std::fs::write(output.join("neurocast-specimen.svg"), svg).unwrap();
    }

    #[test]
    fn full_specimen_page_exports_one_locked_offscreen_png() {
        let _guard = crate::graphics::offscreen::offscreen_test_lock();
        let scene = native_specimen_scene();
        let output = specimen_output_dir();
        std::fs::create_dir_all(&output).unwrap();
        let mut renderer = crate::graphics::OffscreenSceneRenderer::new(1920, 1080).unwrap();
        renderer
            .save_scene_png(&scene, output.join("neurocast-specimen.png"))
            .unwrap();
    }

    #[test]
    fn validator_rejects_schema_ids_codepoints_and_advances() {
        let mut font = NeurocastResource::smoke();
        font.schema_version = 2;
        assert_eq!(font.validate().unwrap_err().path, "schema_version");

        let mut font = NeurocastResource::smoke();
        font.glyphs[1].id = font.glyphs[0].id.clone();
        assert!(font.validate().unwrap_err().message.contains("duplicate"));

        let mut font = NeurocastResource::smoke();
        font.glyphs[1].codepoint = font.glyphs[0].codepoint;
        assert!(
            font.validate()
                .unwrap_err()
                .message
                .contains("already assigned")
        );

        let mut font = NeurocastResource::smoke();
        font.glyphs[0].codepoint = Some(0xD800);
        assert!(
            font.validate()
                .unwrap_err()
                .message
                .contains("Unicode scalar")
        );

        let mut font = NeurocastResource::smoke();
        font.glyphs[0].advance = Some(-1.0);
        assert!(font.validate().is_err());

        let mut font = NeurocastResource::smoke();
        font.marks[0].glyph.advance = Some(10.0);
        assert!(
            font.validate()
                .unwrap_err()
                .message
                .contains("mark advance")
        );
    }

    #[test]
    fn validator_rejects_bad_references_cycles_and_geometry() {
        let mut font = NeurocastResource::smoke();
        font.glyphs
            .iter_mut()
            .find(|glyph| glyph.composition.is_some())
            .unwrap()
            .composition
            .as_mut()
            .unwrap()
            .base = "missing".into();
        assert!(
            font.validate()
                .unwrap_err()
                .message
                .contains("unknown glyph")
        );

        let mut font = NeurocastResource::smoke();
        let mirror = font
            .glyphs
            .iter_mut()
            .find(|glyph| glyph.mirror_x_of.is_some())
            .unwrap();
        mirror.mirror_x_of = Some(mirror.id.clone());
        assert!(font.validate().unwrap_err().message.contains("cycle"));

        let mut font = NeurocastResource::smoke();
        font.glyphs[0].advance = Some(f32::NAN);
        assert!(font.validate().unwrap_err().message.contains("finite"));

        let mut font = NeurocastResource::smoke();
        let direct = font
            .glyphs
            .iter_mut()
            .find(|glyph| !glyph.strokes.is_empty())
            .unwrap();
        let GlyphStroke::Polyline { points } = &mut direct.strokes[0] else {
            panic!("smoke glyph must start with a polyline");
        };
        points[0].x = 100_000.0;
        assert!(
            font.validate()
                .unwrap_err()
                .message
                .contains("coordinate range")
        );
    }
}
