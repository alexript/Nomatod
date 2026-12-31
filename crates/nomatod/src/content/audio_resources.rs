use std::sync::OnceLock;

use serde::de::DeserializeOwned;
use syringa_p::audio::resources::{
    MusicResource, PatchResource, SfxResource, builtin_patch_resources, validate_patch_catalog,
};

mod manifest {
    include!(concat!(env!("OUT_DIR"), "/audio_resource_manifest.rs"));
}

/// Game audio patch JSON files embedded into the binary with `include_str!`.
pub const PATCH_RESOURCE_DIR: &str = "content/patches";
/// Game music form JSON files embedded into the binary with `include_str!`.
pub const MUSIC_RESOURCE_DIR: &str = "content/music";
/// Game SFX JSON files embedded into the binary with `include_str!`.
pub const SFX_RESOURCE_DIR: &str = "content/sfx";

/// Parses an audio resource from compile-time embedded text without disk reads.
pub fn parse_embedded_json<T: DeserializeOwned>(
    embedded_text: &str,
) -> Result<T, serde_json::Error> {
    serde_json::from_str(embedded_text)
}

/// Full patch catalog in memory: engine built-ins plus game `content/patches/*.json`.
pub fn embedded_patch_catalog() -> &'static [PatchResource] {
    static CACHE: OnceLock<Vec<PatchResource>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut patches: Vec<PatchResource> = builtin_patch_resources().to_vec();
            for (_, text) in manifest::EMBEDDED_PATCH_FILES {
                patches.push(
                    PatchResource::from_json(text)
                        .expect("embedded game patch must pass schema validation"),
                );
            }
            validate_patch_catalog(&patches).expect("embedded patch catalog is valid");
            patches
        })
        .as_slice()
}

/// All campaign music resources validated from embedded JSON and cached in memory.
pub fn embedded_music_resources() -> &'static [MusicResource] {
    static CACHE: OnceLock<Vec<MusicResource>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let catalog = embedded_patch_catalog();
            manifest::EMBEDDED_MUSIC_FILES
                .iter()
                .map(|(_, text)| {
                    MusicResource::from_json(text, catalog)
                        .expect("embedded music resource must pass schema validation")
                })
                .collect()
        })
        .as_slice()
}

/// All game SFX resources validated from embedded JSON and cached in memory.
pub fn embedded_sfx_resources() -> &'static [SfxResource] {
    static CACHE: OnceLock<Vec<SfxResource>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let catalog = embedded_patch_catalog();
            manifest::EMBEDDED_SFX_FILES
                .iter()
                .map(|(_, text)| {
                    SfxResource::from_json(text, catalog)
                        .expect("embedded SFX resource must pass schema validation")
                })
                .collect()
        })
        .as_slice()
}

pub fn music_resource_by_id(id: &str) -> Option<&'static MusicResource> {
    embedded_music_resources()
        .iter()
        .find(|resource| resource.id == id)
}

/// Re-validates every embedded patch, music, and SFX resource already loaded in memory.
pub fn validate_embedded_audio_resources() -> Result<(), Vec<String>> {
    static VALIDATION: std::sync::OnceLock<Result<(), Vec<String>>> = std::sync::OnceLock::new();
    match VALIDATION.get_or_init(validate_embedded_audio_resources_uncached) {
        Ok(()) => Ok(()),
        Err(errors) => Err(errors.clone()),
    }
}

fn validate_embedded_audio_resources_uncached() -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let catalog = embedded_patch_catalog();
    if let Err(issues) = validate_patch_catalog(catalog) {
        errors.extend(issues.into_iter().map(|issue| issue.to_string()));
    }
    for resource in embedded_music_resources() {
        if let Err(issues) = resource.validate(catalog) {
            errors.extend(issues.into_iter().map(|issue| issue.to_string()));
        }
    }
    for resource in embedded_sfx_resources() {
        if let Err(issues) = resource.validate(catalog) {
            errors.extend(issues.into_iter().map(|issue| issue.to_string()));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn embedded_registries_are_complete_unique_and_validated() {
        let music = embedded_music_resources();
        let sfx = embedded_sfx_resources();
        assert_eq!(music.len(), 8);
        assert_eq!(sfx.len(), 19);
        let music_ids: BTreeSet<&str> = music.iter().map(|item| item.id.as_str()).collect();
        let sfx_ids: BTreeSet<&str> = sfx.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(music_ids.len(), music.len());
        assert_eq!(sfx_ids.len(), sfx.len());
        assert_eq!(validate_embedded_audio_resources(), Ok(()));
        let jump: SfxResource =
            parse_embedded_json(include_str!("../../content/sfx/jump.json")).unwrap();
        assert_eq!(jump.id, "sfx.jump");
    }

    #[test]
    fn compiled_binary_physically_contains_resources_and_modules_read_no_audio_disk() {
        let exe = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        for needle in [
            "music.biome1",
            "music.boss_signal",
            "sfx.jump",
            "patch.electric_piano",
        ] {
            assert!(
                exe.windows(needle.len())
                    .any(|window| window == needle.as_bytes()),
                "binary does not contain embedded marker {needle}"
            );
        }

        let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let read_needle = concat!("fs", "::read");
        let text_needle = concat!("read_to", "_string");
        for file in [
            "src/campaign_music.rs",
            "src/music_director.rs",
            "src/audio_sfx.rs",
            "src/application_audio.rs",
            "src/content/audio_resources.rs",
        ] {
            let source = std::fs::read_to_string(crate_root.join(file)).unwrap();
            let source = source.split("#[cfg(test)]").next().unwrap_or(&source);
            assert!(!source.contains(read_needle), "{file} reads from disk");
            assert!(
                !source.contains(text_needle),
                "{file} reads strings from disk"
            );
        }
    }
}
