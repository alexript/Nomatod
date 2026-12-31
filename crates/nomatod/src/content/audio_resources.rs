use serde::de::DeserializeOwned;
use syringa_p::audio::resources::{PatchResource, builtin_patch_resources};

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

/// Shared built-in patch catalog embedded from engine JSON resources.
pub fn embedded_builtin_patches() -> &'static [PatchResource] {
    builtin_patch_resources()
}

#[cfg(test)]
mod tests {
    use super::*;
    use syringa_p::audio::resources::PatchResource;

    #[test]
    fn resource_paths_and_in_memory_parsing_work() {
        assert_eq!(PATCH_RESOURCE_DIR, "content/patches");
        assert_eq!(MUSIC_RESOURCE_DIR, "content/music");
        assert_eq!(SFX_RESOURCE_DIR, "content/sfx");
        let patches = embedded_builtin_patches();
        assert_eq!(patches.len(), 14);
        let json = include_str!("../../../syringa-p/assets/patches/lead.json");
        let embedded: PatchResource = parse_embedded_json(json).unwrap();
        assert_eq!(embedded.id, "patch.lead");
    }
}
