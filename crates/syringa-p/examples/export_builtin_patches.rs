use std::fs;
use std::path::PathBuf;

use syringa_p::audio::FmPreset;
use syringa_p::audio::resources::{PatchResource, preset_resource_id};

fn main() {
    let dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/patches")));
    fs::create_dir_all(&dir).expect("create patch output directory");
    for preset in FmPreset::ALL {
        let id = preset_resource_id(preset);
        let file_name = format!("{}.json", id.trim_start_matches("patch."));
        let resource = PatchResource::new(id, preset.patch());
        resource.validate().expect("preset patch validates");
        let mut json = serde_json::to_string_pretty(&resource).expect("serialize patch");
        json.push('\n');
        fs::write(dir.join(file_name), json).expect("write patch JSON");
    }
    println!(
        "exported {} patches to {}",
        FmPreset::ALL.len(),
        dir.display()
    );
}
