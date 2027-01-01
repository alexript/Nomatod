//! Cached glyph outlines and text layout, including combining-mark clusters.

pub mod native;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

use super::Color;
use super::vector::{Fill, Paint, Scene, Transform2, VectorPath, VectorPoint};
use native::NativeFont;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontError(pub String);

impl fmt::Display for FontError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "font parsing failed: {}", self.0)
    }
}

impl Error for FontError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphOutline {
    pub paths: Vec<VectorPath>,
    pub advance: f32,
}

enum FontSource<'a> {
    Ttf(Box<Face<'a>>),
    Native(NativeFont),
}

pub struct VectorFont<'a> {
    source: FontSource<'a>,
    glyph_cache: RefCell<BTreeMap<char, Option<GlyphOutline>>>,
}

impl<'a> VectorFont<'a> {
    pub fn from_bytes(data: &'a [u8]) -> Result<Self, FontError> {
        let face = Face::parse(data, 0).map_err(|error| FontError(error.to_string()))?;
        Ok(Self {
            source: FontSource::Ttf(Box::new(face)),
            glyph_cache: RefCell::new(BTreeMap::new()),
        })
    }

    pub fn roboto() -> Result<VectorFont<'static>, FontError> {
        VectorFont::from_bytes(include_bytes!("../../assets/fonts/Roboto.ttf"))
    }

    /// Creates the embedded vector-native Neurocast font.
    pub fn neurocast() -> Result<VectorFont<'static>, FontError> {
        Self::with_packs(&[])
    }

    /// Creates Neurocast with later packs overriding matching glyph IDs or codepoints.
    pub fn with_packs(packs: &[&str]) -> Result<VectorFont<'static>, FontError> {
        Ok(VectorFont {
            source: FontSource::Native(NativeFont::with_packs(packs)?),
            glyph_cache: RefCell::new(BTreeMap::new()),
        })
    }

    pub fn glyph(&self, character: char) -> Option<GlyphOutline> {
        if let Some(cached) = self.glyph_cache.borrow().get(&character) {
            return cached.clone();
        }
        let outline = self.compute_glyph(character);
        self.glyph_cache
            .borrow_mut()
            .insert(character, outline.clone());
        outline
    }

    fn compute_glyph(&self, character: char) -> Option<GlyphOutline> {
        let face = match &self.source {
            FontSource::Native(font) => return Some(font.glyph(character)),
            FontSource::Ttf(face) => face,
        };
        let glyph = face.glyph_index(character).unwrap_or(GlyphId(0));
        let mut builder = PathBuilder {
            units: face.units_per_em() as f32,
            paths: Vec::new(),
            current: None,
        };
        face.outline_glyph(glyph, &mut builder);
        let advance =
            face.glyph_hor_advance(glyph).unwrap_or(0) as f32 / face.units_per_em() as f32;
        let mut paths = builder.paths;
        if let Some(path) = builder.current {
            paths.push(path);
        }
        Some(GlyphOutline { paths, advance })
    }

    pub fn advance(&self, character: char) -> f32 {
        if is_combining_mark(character) {
            0.0
        } else {
            self.glyph(character).map_or(0.0, |outline| outline.advance)
        }
    }

    pub fn layout(&self, text: &str, style: TextStyle) -> TextLayout {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            self.layout_paragraph(paragraph, style, &mut lines);
        }
        let line_height = style.line_height.max(style.font_size);
        let width = lines
            .iter()
            .map(|line: &TextLine| line.width)
            .fold(0.0_f32, f32::max);
        let height = lines.len() as f32 * line_height;
        let mut glyphs = Vec::new();
        for (line_index, line) in lines.iter().enumerate() {
            let mut x = line.offset;
            let line_y = line_index as f32 * line_height;
            let mut previous_base = None;
            for character in line.text.chars() {
                if let Some(outline) = self.glyph(character) {
                    let bounds = outline_bounds(&outline);
                    let mut position = VectorPoint::new(x, line_y);
                    if is_combining_mark(character) {
                        if let (Some((base_x, base_bounds)), Some(mark_bounds)) =
                            (previous_base, bounds)
                        {
                            let base_center = bounds_center(base_bounds);
                            let mark_center = bounds_center(mark_bounds);
                            position.x = base_x + (base_center.x - mark_center.x) * style.font_size;
                            position.y +=
                                combining_vertical_offset(character, base_bounds, mark_bounds)
                                    * style.font_size;
                        }
                    } else if !outline.paths.is_empty() {
                        previous_base = bounds.map(|bounds| (x, bounds));
                    } else {
                        previous_base = None;
                    }
                    if !outline.paths.is_empty() {
                        glyphs.push(PositionedGlyph {
                            outline,
                            position,
                            scale: style.font_size,
                        });
                    }
                    x += self.advance(character) * style.font_size;
                }
            }
        }
        TextLayout {
            lines,
            glyphs,
            width,
            height,
        }
    }

    fn layout_paragraph(&self, paragraph: &str, style: TextStyle, lines: &mut Vec<TextLine>) {
        let max_width = style.max_width.unwrap_or(f32::INFINITY);
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            if self.text_width(word, style.font_size) > max_width {
                if !current.is_empty() {
                    self.push_line(current, lines, style);
                }
                let mut chunk = String::new();
                for character in word.chars() {
                    let candidate = format!("{chunk}{character}");
                    if !chunk.is_empty() && self.text_width(&candidate, style.font_size) > max_width
                    {
                        self.push_line(chunk, lines, style);
                        chunk = character.to_string();
                    } else {
                        chunk = candidate;
                    }
                }
                current = chunk;
                continue;
            }
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && self.text_width(&candidate, style.font_size) > max_width {
                self.push_line(current, lines, style);
                current = word.to_owned();
            } else {
                current = candidate;
            }
        }
        self.push_line(current, lines, style);
    }

    fn push_line(&self, text: String, lines: &mut Vec<TextLine>, style: TextStyle) {
        let width = self.text_width(&text, style.font_size);
        let offset = match style.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => style
                .max_width
                .map_or(-width * 0.5, |maximum| (maximum - width) * 0.5),
            TextAlign::Right => style.max_width.map_or(-width, |maximum| maximum - width),
        };
        lines.push(TextLine {
            text,
            width,
            offset,
        });
    }

    fn text_width(&self, text: &str, font_size: f32) -> f32 {
        text.chars()
            .map(|character| self.advance(character))
            .sum::<f32>()
            * font_size
    }
}

fn is_combining_mark(character: char) -> bool {
    matches!(
        character as u32,
        0x0300..=0x036f
            | 0x0483..=0x0489
            | 0x0591..=0x05bd
            | 0x05bf
            | 0x05c1..=0x05c2
            | 0x05c4..=0x05c5
            | 0x0610..=0x061a
            | 0x064b..=0x065f
            | 0x0670
            | 0x06d6..=0x06ed
            | 0x1ab0..=0x1aff
            | 0x1dc0..=0x1dff
            | 0x20d0..=0x20f0
            | 0xfe00..=0xfe0f
            | 0xfe20..=0xfe2f
    )
}

fn outline_bounds(outline: &GlyphOutline) -> Option<(VectorPoint, VectorPoint)> {
    outline
        .paths
        .iter()
        .filter_map(|path| path.bounds(Transform2::IDENTITY))
        .reduce(|(first_min, first_max), (minimum, maximum)| {
            (
                VectorPoint::new(first_min.x.min(minimum.x), first_min.y.min(minimum.y)),
                VectorPoint::new(first_max.x.max(maximum.x), first_max.y.max(maximum.y)),
            )
        })
}

fn bounds_center(bounds: (VectorPoint, VectorPoint)) -> VectorPoint {
    VectorPoint::new(
        (bounds.0.x + bounds.1.x) * 0.5,
        (bounds.0.y + bounds.1.y) * 0.5,
    )
}

fn combining_vertical_offset(
    character: char,
    base: (VectorPoint, VectorPoint),
    mark: (VectorPoint, VectorPoint),
) -> f32 {
    let codepoint = character as u32;
    if matches!(codepoint, 0x0323..=0x032e | 0x0331) {
        base.0.y - mark.1.y - 0.02
    } else if matches!(codepoint, 0x0335..=0x0338) {
        bounds_center(base).y - bounds_center(mark).y
    } else {
        base.1.y - mark.0.y + 0.02
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub font_size: f32,
    pub line_height: f32,
    pub max_width: Option<f32>,
    pub align: TextAlign,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_size: 0.35,
            line_height: 0.5,
            max_width: None,
            align: TextAlign::Left,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextLine {
    pub text: String,
    pub width: f32,
    pub offset: f32,
}

#[derive(Debug, Clone)]
pub struct PositionedGlyph {
    pub outline: GlyphOutline,
    pub position: VectorPoint,
    pub scale: f32,
}

#[derive(Debug, Clone)]
pub struct TextLayout {
    pub lines: Vec<TextLine>,
    pub glyphs: Vec<PositionedGlyph>,
    pub width: f32,
    pub height: f32,
}

impl TextLayout {
    pub fn draw(&self, scene: &mut Scene, origin: VectorPoint, color: Color) {
        for glyph in &self.glyphs {
            for path in &glyph.outline.paths {
                scene.draw(
                    path.clone(),
                    Transform2 {
                        translation: VectorPoint::new(
                            origin.x + glyph.position.x,
                            origin.y + glyph.position.y,
                        ),
                        scale: VectorPoint::new(glyph.scale, glyph.scale),
                        ..Transform2::IDENTITY
                    },
                    Paint::Fill(Fill { color }),
                );
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextRun {
    pub origin: VectorPoint,
    pub color: Color,
    pub style: TextStyle,
}

impl TextRun {
    pub fn draw(&self, font: &VectorFont<'_>, scene: &mut Scene, text: &str) -> TextLayout {
        let layout = font.layout(text, self.style);
        layout.draw(scene, self.origin, self.color);
        layout
    }
}

struct PathBuilder {
    units: f32,
    paths: Vec<VectorPath>,
    current: Option<VectorPath>,
}

impl PathBuilder {
    fn point(&self, x: f32, y: f32) -> VectorPoint {
        VectorPoint::new(x / self.units, y / self.units)
    }
}

impl OutlineBuilder for PathBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        if let Some(path) = self.current.take() {
            self.paths.push(path);
        }
        self.current = Some(VectorPath::new(self.point(x, y)));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let point = self.point(x, y);
        if let Some(path) = &mut self.current {
            path.line_to(point);
        }
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let control = self.point(x1, y1);
        let point = self.point(x, y);
        if let Some(path) = &mut self.current {
            path.quadratic_to(control, point);
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let first = self.point(x1, y1);
        let second = self.point(x2, y2);
        let point = self.point(x, y);
        if let Some(path) = &mut self.current {
            path.cubic_to(first, second, point);
        }
    }

    fn close(&mut self) {
        if let Some(mut path) = self.current.take() {
            path.close();
            self.paths.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::{Camera2, Scene};

    #[test]
    fn glyph_outlines_are_normalized_vector_paths() {
        let font = VectorFont::neurocast().unwrap();
        let glyph = font.glyph('A').unwrap();
        assert!(!glyph.paths.is_empty());
        assert!(glyph.advance > 0.0 && glyph.advance < 2.0);
    }

    #[test]
    fn long_localized_text_wraps_within_max_width() {
        let font = VectorFont::neurocast().unwrap();
        let style = TextStyle {
            max_width: Some(2.0),
            ..TextStyle::default()
        };
        let layout = font.layout(
            "No reliable data about the evacuation corridor and its defensive systems",
            style,
        );
        assert!(layout.lines.len() > 2);
        assert!(layout.lines.iter().all(|line| line.width <= 2.0));
        assert!(!layout.glyphs.is_empty());
    }

    #[test]
    fn unicode_text_and_explicit_newlines_are_supported() {
        let font = VectorFont::neurocast().unwrap();
        let layout = font.layout("Привет мир\nEvacuation", TextStyle::default());
        assert_eq!(layout.lines.len(), 2);
        assert!(!layout.glyphs.is_empty());
    }

    #[test]
    fn alignment_offsets_are_relative_to_layout_width() {
        let font = VectorFont::neurocast().unwrap();
        let centered = font.layout(
            "Centered",
            TextStyle {
                max_width: Some(4.0),
                align: TextAlign::Center,
                ..TextStyle::default()
            },
        );
        let right = font.layout(
            "Right",
            TextStyle {
                max_width: Some(4.0),
                align: TextAlign::Right,
                ..TextStyle::default()
            },
        );
        assert!(centered.lines[0].offset > 0.0);
        assert!(right.lines[0].offset > centered.lines[0].offset);
    }

    #[test]
    fn neurocast_bmp_sample_never_panics_or_produces_non_finite_outlines() {
        let font = VectorFont::neurocast().unwrap();
        for codepoint in (0..=0xffff).step_by(31) {
            let Some(character) = char::from_u32(codepoint) else {
                continue;
            };
            let glyph = font.glyph(character).unwrap();
            assert!(glyph.advance.is_finite() && glyph.advance >= 0.0);
            for path in &glyph.paths {
                if let Some((minimum, maximum)) = path.bounds(Transform2::IDENTITY) {
                    assert!(
                        [minimum.x, minimum.y, maximum.x, maximum.y]
                            .into_iter()
                            .all(f32::is_finite)
                    );
                }
            }
        }
        for character in ['A', 'я', 'Ж', 'Ω', 'α', 'é', 'ё'] {
            assert!(!font.glyph(character).unwrap().paths.is_empty());
        }
        assert_eq!(font.glyph('🙂').unwrap().advance, 0.6);
        assert_eq!(font.advance('\u{301}'), 0.0);
        assert_eq!(font.advance('\u{fe0f}'), 0.0);
    }

    #[test]
    fn combining_marks_attach_to_the_base_without_advancing() {
        let font = VectorFont::neurocast().unwrap();
        let plain = font.layout("e", TextStyle::default());
        let combined = font.layout("e\u{301}\u{327}", TextStyle::default());
        assert_eq!(plain.width, combined.width);
        assert_eq!(combined.glyphs.len(), 3);
        let base = &combined.glyphs[0];
        let acute = &combined.glyphs[1];
        let cedilla = &combined.glyphs[2];
        assert!(acute.position.y > base.position.y);
        assert!(cedilla.position.y < base.position.y);
        assert!((acute.position.x - base.position.x).abs() < 0.2);
        assert!((cedilla.position.x - base.position.x).abs() < 0.2);
        let leading = font.layout("\u{301}A", TextStyle::default());
        assert!(
            leading
                .glyphs
                .iter()
                .all(|glyph| glyph.position.x.is_finite() && glyph.position.y.is_finite())
        );
    }

    #[test]
    fn mixed_neurocast_text_preserves_wrapping_and_digit_metrics() {
        let font = VectorFont::neurocast().unwrap();
        let layout = font.layout(
            "Ekran Привет Ω±∞",
            TextStyle {
                max_width: Some(2.0),
                ..TextStyle::default()
            },
        );
        assert!(layout.lines.len() > 1);
        assert!(layout.lines.iter().all(|line| line.width <= 2.0));
        let actual = layout
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<String>();
        assert_eq!(actual, "Ekran Привет Ω±∞".replace(' ', ""));
        let advances: std::collections::BTreeSet<u32> = ('0'..='9')
            .map(|digit| (font.advance(digit) * 1000.0).round() as u32)
            .collect();
        assert_eq!(advances, std::collections::BTreeSet::from([600]));
    }

    #[test]
    fn neurocast_text_layout_tessellates_without_texture_atlases() {
        let font = VectorFont::neurocast().unwrap();
        let layout = font.layout("Neurocast Привет Ω", TextStyle::default());
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        );
        layout.draw(
            &mut scene,
            VectorPoint::default(),
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn text_layout_tessellates_without_texture_atlases() {
        let font = VectorFont::neurocast().unwrap();
        let layout = font.layout("Vector UI", TextStyle::default());
        let mut scene = Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        );
        layout.draw(
            &mut scene,
            VectorPoint::default(),
            Color::rgba(1.0, 1.0, 1.0, 1.0),
        );
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
    }
}
