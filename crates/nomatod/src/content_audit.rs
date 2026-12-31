use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use syringa_p::audio::{Score, Sequencer};

use crate::campaign_balance::load_campaign_levels;
use crate::campaign_music::{MusicCue, level_scores, score};
use crate::content::{Level, Rgba, ShapeStyle, VectorShape, VisualLayer};

const SAMPLE_RATE: u32 = 48_000;
const ACTIVE_TEXT: Rgba = [0.957, 0.973, 0.980, 1.0];
const DANGER: Rgba = [1.0, 0.349, 0.392, 1.0];
const BACKGROUNDS: [Rgba; 5] = [
    [0.067, 0.110, 0.157, 1.0],
    [0.051, 0.141, 0.157, 1.0],
    [0.063, 0.094, 0.157, 1.0],
    [0.063, 0.145, 0.118, 1.0],
    [0.031, 0.043, 0.071, 1.0],
];

#[derive(Debug, Clone, PartialEq)]
pub struct AudioMixStats {
    pub name: String,
    pub peak: f32,
    pub rms: f32,
    pub dc_offset: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContentAuditReport {
    pub biome_count: usize,
    pub motif_count: usize,
    pub resource_file_count: usize,
    pub audio: Vec<AudioMixStats>,
}

pub fn audit_campaign(content_root: impl AsRef<Path>) -> Result<ContentAuditReport, String> {
    let levels = load_campaign_levels();
    let motif_count = audit_visuals(&levels)?;
    let resource_file_count = audit_resource_files(content_root.as_ref())?;
    let audio = audit_audio()?;
    Ok(ContentAuditReport {
        biome_count: levels.len(),
        motif_count,
        resource_file_count,
        audio,
    })
}

fn audit_visuals(levels: &[Level]) -> Result<usize, String> {
    if levels.len() != BACKGROUNDS.len() {
        return Err(format!(
            "expected five campaign biomes, found {}",
            levels.len()
        ));
    }
    let mut motif_count = 0;
    let mut silhouettes = BTreeSet::new();
    for (level, expected_background) in levels.iter().zip(BACKGROUNDS) {
        if level.visual_layers.len() > 3 {
            return Err(format!("{} has more than three depth layers", level.id.0));
        }
        let background = level
            .visual_layers
            .iter()
            .find(|layer| layer.layer == VisualLayer::Background)
            .ok_or_else(|| format!("{} has no background layer", level.id.0))?;
        let [backdrop, motifs @ ..] = background.appearance.shapes.as_slice() else {
            return Err(format!("{} has an empty background", level.id.0));
        };
        let VectorShape::Rectangle { style, .. } = backdrop else {
            return Err(format!("{} backdrop is not a rectangle", level.id.0));
        };
        let background_color = style
            .fill
            .ok_or_else(|| format!("{} backdrop has no fill", level.id.0))?;
        if !color_matches(background_color, expected_background) {
            return Err(format!(
                "{} uses background {background_color:?}, expected {expected_background:?}",
                level.id.0
            ));
        }
        if motifs.len() < 3 {
            return Err(format!(
                "{} has {} characteristic motifs, expected at least three",
                level.id.0,
                motifs.len()
            ));
        }
        for motif in motifs {
            let silhouette = format!("{motif:?}");
            if !silhouettes.insert(silhouette) {
                return Err(format!("{} repeats another biome motif", level.id.0));
            }
        }
        motif_count += motifs.len();
        for (name, color) in [("active text", ACTIVE_TEXT), ("danger", DANGER)] {
            let contrast = contrast_ratio(color, background_color);
            if contrast < 4.5 {
                return Err(format!(
                    "{} {name} contrast is {contrast:.2}:1, expected at least 4.5:1",
                    level.id.0
                ));
            }
        }
    }
    for level in levels {
        for layer in &level.visual_layers {
            for shape in &layer.appearance.shapes {
                let style = match shape {
                    VectorShape::Circle { style, .. }
                    | VectorShape::Rectangle { style, .. }
                    | VectorShape::Polygon { style, .. }
                    | VectorShape::Polyline { style, .. } => style,
                };
                validate_style(&level.id.0, style)?;
            }
        }
    }
    Ok(motif_count)
}

fn validate_style(level_id: &str, style: &ShapeStyle) -> Result<(), String> {
    for color in [style.fill, style.stroke].into_iter().flatten() {
        if color
            .iter()
            .any(|component| !component.is_finite() || !(0.0..=1.0).contains(component))
        {
            return Err(format!(
                "{level_id} contains an invalid RGBA color {color:?}"
            ));
        }
    }
    if !style.stroke_width.is_finite() || style.stroke_width < 0.0 {
        return Err(format!("{level_id} contains an invalid stroke width"));
    }
    Ok(())
}

fn color_matches(actual: Rgba, expected: Rgba) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(actual, expected)| (actual - expected).abs() <= 0.0005)
}

fn contrast_ratio(first: Rgba, second: Rgba) -> f32 {
    let first = relative_luminance(first);
    let second = relative_luminance(second);
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn relative_luminance(color: Rgba) -> f32 {
    fn linear(component: f32) -> f32 {
        if component <= 0.04045 {
            component / 12.92
        } else {
            ((component + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

fn audit_resource_files(root: &Path) -> Result<usize, String> {
    let mut files = 0;
    audit_resource_directory(root, &mut files)?;
    if files == 0 {
        return Err(format!("{} contains no resources", root.display()));
    }
    Ok(files)
}

fn audit_resource_directory(directory: &Path, files: &mut usize) -> Result<(), String> {
    let entries = fs::read_dir(directory)
        .map_err(|error| format!("cannot inspect {}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read content entry: {error}"))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
        if file_type.is_dir() {
            audit_resource_directory(&path, files)?;
        } else if !file_type.is_file()
            || path.extension().and_then(|extension| extension.to_str()) != Some("json")
        {
            return Err(format!(
                "content must contain only JSON generator data: {}",
                path.display()
            ));
        } else {
            *files += 1;
        }
    }
    Ok(())
}

fn audit_audio() -> Result<Vec<AudioMixStats>, String> {
    let mut scores: Vec<(String, Score, Option<u16>)> = level_scores()
        .into_iter()
        .enumerate()
        .map(|(index, score)| {
            let name = if index == 0 {
                "music.menu".to_owned()
            } else {
                format!("music.biome{index}")
            };
            (name, score, None)
        })
        .collect();
    scores.push((
        "music.boss_signal".to_owned(),
        score(MusicCue::Boss),
        Some(1),
    ));
    scores.push((
        "music.evacuation_signal".to_owned(),
        score(MusicCue::Evacuation),
        Some(2),
    ));
    let mut signatures = BTreeSet::new();
    let mut reports = Vec::with_capacity(scores.len());
    for (name, score, marker) in scores {
        score
            .validate()
            .map_err(|errors| format!("{name} is invalid: {errors:?}"))?;
        if !signatures.insert(format!("{score:?}")) {
            return Err(format!("{name} duplicates another score"));
        }
        let mut sequencer =
            Sequencer::new(score, 8, SAMPLE_RATE).map_err(|error| format!("{name}: {error}"))?;
        let sample_count = sequencer.sample_for_tick(sequencer.score().loop_ticks) as usize + 257;
        let mut output = vec![0.0; sample_count];
        for chunk in output.chunks_mut(397) {
            sequencer.render(chunk);
        }
        if sequencer.last_marker() != marker {
            return Err(format!("{name} emitted the wrong musical marker"));
        }
        reports.push(measure_mix(&name, &output)?);
    }
    Ok(reports)
}

fn measure_mix(name: &str, samples: &[f32]) -> Result<AudioMixStats, String> {
    if samples.is_empty() || samples.iter().any(|sample| !sample.is_finite()) {
        return Err(format!("{name} produced empty or non-finite audio"));
    }
    let peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let rms = (samples
        .iter()
        .map(|sample| f64::from(*sample) * f64::from(*sample))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt() as f32;
    let dc_offset =
        samples.iter().map(|sample| f64::from(*sample)).sum::<f64>() / samples.len() as f64;
    if peak <= 0.001 {
        return Err(format!("{name} is silent"));
    }
    if peak > 1.0 {
        return Err(format!("{name} clips at {peak:.3}"));
    }
    if !(0.001..=0.35).contains(&rms) {
        return Err(format!("{name} RMS {rms:.3} is outside 0.001..=0.35"));
    }
    if dc_offset.abs() > 0.05 {
        return Err(format!("{name} DC offset {dc_offset:.3} exceeds 0.05"));
    }
    Ok(AudioMixStats {
        name: name.to_owned(),
        peak,
        rms,
        dc_offset: dc_offset as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_content_passes_visual_and_audio_audit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
        let report = audit_campaign(root).unwrap();
        assert_eq!(report.biome_count, 5);
        assert_eq!(report.motif_count, 15);
        assert_eq!(report.resource_file_count, 44);
        assert_eq!(report.audio.len(), 8);
    }

    #[test]
    fn contrast_uses_wcag_relative_luminance() {
        assert!(contrast_ratio(ACTIVE_TEXT, BACKGROUNDS[4]) > 4.5);
        assert!(contrast_ratio(DANGER, BACKGROUNDS[0]) > 4.5);
        assert!(contrast_ratio(BACKGROUNDS[0], BACKGROUNDS[1]) < 4.5);
    }

    #[test]
    fn mix_audit_rejects_silence_clipping_and_excess_loudness() {
        assert!(measure_mix("silent", &[0.0; 256]).is_err());
        assert!(measure_mix("clipped", &[1.1; 256]).is_err());
        assert!(measure_mix("loud", &[0.5, -0.5]).is_err());
    }
}
