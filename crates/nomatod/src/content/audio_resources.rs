use std::sync::OnceLock;

use serde::de::DeserializeOwned;
use syringa_p::audio::resources::{
    MusicResource, PatchResource, SfxResource, builtin_patch_resources,
};

/// Game audio patch JSON files embedded into the binary with `include_str!`.
pub const PATCH_RESOURCE_DIR: &str = "content/patches";
/// Game music form JSON files embedded into the binary with `include_str!`.
pub const MUSIC_RESOURCE_DIR: &str = "content/music";
/// Game SFX JSON files embedded into the binary with `include_str!`.
pub const SFX_RESOURCE_DIR: &str = "content/sfx";

const EMBEDDED_MUSIC: [&str; 8] = [
    include_str!("../../content/music/menu.json"),
    include_str!("../../content/music/level1.json"),
    include_str!("../../content/music/level2.json"),
    include_str!("../../content/music/level3.json"),
    include_str!("../../content/music/level4.json"),
    include_str!("../../content/music/level5.json"),
    include_str!("../../content/music/boss_signal.json"),
    include_str!("../../content/music/evacuation_signal.json"),
];

const EMBEDDED_SFX: [&str; 19] = [
    include_str!("../../content/sfx/footstep.json"),
    include_str!("../../content/sfx/land.json"),
    include_str!("../../content/sfx/jump.json"),
    include_str!("../../content/sfx/marksman_attack.json"),
    include_str!("../../content/sfx/mage_attack.json"),
    include_str!("../../content/sfx/bombardier_attack.json"),
    include_str!("../../content/sfx/fighter_attack.json"),
    include_str!("../../content/sfx/roboticist_attack.json"),
    include_str!("../../content/sfx/generalist_attack.json"),
    include_str!("../../content/sfx/hit.json"),
    include_str!("../../content/sfx/explosion.json"),
    include_str!("../../content/sfx/pickup.json"),
    include_str!("../../content/sfx/equip.json"),
    include_str!("../../content/sfx/death.json"),
    include_str!("../../content/sfx/boss.json"),
    include_str!("../../content/sfx/evacuation.json"),
    include_str!("../../content/sfx/ui_move.json"),
    include_str!("../../content/sfx/ui_confirm.json"),
    include_str!("../../content/sfx/ui_cancel.json"),
];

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

/// All campaign music resources validated from embedded JSON and cached in memory.
pub fn embedded_music_resources() -> &'static [MusicResource] {
    static CACHE: OnceLock<Vec<MusicResource>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let catalog = embedded_builtin_patches();
            EMBEDDED_MUSIC
                .iter()
                .map(|text| {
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
            let catalog = embedded_builtin_patches();
            EMBEDDED_SFX
                .iter()
                .map(|text| {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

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
        for item in music {
            assert!(item.validate(embedded_builtin_patches()).is_ok());
        }
        for item in sfx {
            assert!(item.validate(embedded_builtin_patches()).is_ok());
        }
        let jump: SfxResource =
            parse_embedded_json(include_str!("../../content/sfx/jump.json")).unwrap();
        assert_eq!(jump.id, "sfx.jump");
    }
}
