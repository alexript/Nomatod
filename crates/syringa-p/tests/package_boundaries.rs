use std::fs;
use std::path::Path;

#[test]
fn engine_has_no_game_package_or_source_references() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let game_package = ["noma", "tod"].concat();
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        !manifest.to_lowercase().contains(&game_package),
        "engine manifest must not reference the game package"
    );
    for directory in ["src", "examples"] {
        inspect_directory(&root.join(directory), &game_package);
    }
}

fn inspect_directory(directory: &Path, game_package: &str) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            inspect_directory(&path, game_package);
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rs") {
            let source = fs::read_to_string(&path).unwrap().to_lowercase();
            assert!(
                !source.contains(game_package),
                "engine source must stay independent of the game: {}",
                path.display()
            );
        }
    }
}
