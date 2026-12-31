use std::path::PathBuf;

pub const EDITOR_CLI_USAGE: &str = "Usage: syringa-audio-editor [--window-smoke | --scenario-smoke | --ui-snapshot <dir> | --resource-smoke <out_dir> [--music-id <id>] [--sfx-id <id>] | --version | --help] [--project <dir>]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorRunMode {
    Interactive,
    WindowSmoke,
    ScenarioSmoke,
    UiSnapshot(PathBuf),
    ResourceSmoke {
        out_dir: PathBuf,
        target_music_id: Option<String>,
        target_sfx_id: Option<String>,
    },
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorCliOptions {
    pub mode: EditorRunMode,
    pub project_dir: Option<PathBuf>,
}

pub fn parse_editor_cli(args: &[String]) -> Result<EditorCliOptions, String> {
    let mut mode = EditorRunMode::Interactive;
    let mut explicit_mode: Option<&str> = None;
    let mut project_dir: Option<PathBuf> = None;
    let mut music_id: Option<String> = None;
    let mut sfx_id: Option<String> = None;

    let mut i = 0_usize;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--window-smoke" | "--scenario-smoke" | "--version" | "--help" | "-h" => {
                if let Some(prev) = explicit_mode {
                    return Err(format!(
                        "Conflicting mode flags: {prev} and {arg}. {EDITOR_CLI_USAGE}"
                    ));
                }
                let selected = match arg {
                    "--window-smoke" => EditorRunMode::WindowSmoke,
                    "--scenario-smoke" => EditorRunMode::ScenarioSmoke,
                    "--version" => EditorRunMode::Version,
                    _ => EditorRunMode::Help,
                };
                mode = selected;
                explicit_mode = Some(arg);
                i += 1;
            }
            "--ui-snapshot" | "--resource-smoke" | "--project" | "--music-id" | "--sfx-id" => {
                let value = args
                    .get(i + 1)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| format!("Missing value for {arg}. {EDITOR_CLI_USAGE}"))?
                    .clone();
                match arg {
                    "--ui-snapshot" => {
                        if let Some(prev) = explicit_mode {
                            return Err(format!(
                                "Conflicting mode flags: {prev} and {arg}. {EDITOR_CLI_USAGE}"
                            ));
                        }
                        mode = EditorRunMode::UiSnapshot(PathBuf::from(value));
                        explicit_mode = Some("--ui-snapshot");
                    }
                    "--resource-smoke" => {
                        if let Some(prev) = explicit_mode {
                            return Err(format!(
                                "Conflicting mode flags: {prev} and {arg}. {EDITOR_CLI_USAGE}"
                            ));
                        }
                        mode = EditorRunMode::ResourceSmoke {
                            out_dir: PathBuf::from(value),
                            target_music_id: None,
                            target_sfx_id: None,
                        };
                        explicit_mode = Some("--resource-smoke");
                    }
                    "--project" => {
                        if project_dir.is_some() {
                            return Err(format!("Duplicate --project flag. {EDITOR_CLI_USAGE}"));
                        }
                        project_dir = Some(PathBuf::from(value));
                    }
                    "--music-id" => {
                        if music_id.is_some() {
                            return Err(format!("Duplicate --music-id flag. {EDITOR_CLI_USAGE}"));
                        }
                        music_id = Some(value);
                    }
                    "--sfx-id" => {
                        if sfx_id.is_some() {
                            return Err(format!("Duplicate --sfx-id flag. {EDITOR_CLI_USAGE}"));
                        }
                        sfx_id = Some(value);
                    }
                    _ => unreachable!(),
                }
                i += 2;
            }
            _ => {
                return Err(format!("Unknown argument '{arg}'. {EDITOR_CLI_USAGE}"));
            }
        }
    }

    if music_id.is_some() || sfx_id.is_some() {
        let EditorRunMode::ResourceSmoke {
            out_dir,
            target_music_id: _,
            target_sfx_id: _,
        } = mode
        else {
            return Err(format!(
                "--music-id and --sfx-id require --resource-smoke <out_dir>. {EDITOR_CLI_USAGE}"
            ));
        };
        mode = EditorRunMode::ResourceSmoke {
            out_dir,
            target_music_id: music_id,
            target_sfx_id: sfx_id,
        };
    }

    Ok(EditorCliOptions { mode, project_dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<EditorCliOptions, String> {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        parse_editor_cli(&owned)
    }

    #[test]
    fn cli_parser_modes_projects_and_targets() {
        let default_opts = parse(&[]).unwrap();
        assert_eq!(default_opts.mode, EditorRunMode::Interactive);
        assert_eq!(default_opts.project_dir, None);

        assert_eq!(
            parse(&["--window-smoke"]).unwrap().mode,
            EditorRunMode::WindowSmoke
        );
        let ws_proj = parse(&["--window-smoke", "--project", "some/dir"]).unwrap();
        assert_eq!(ws_proj.mode, EditorRunMode::WindowSmoke);
        assert_eq!(ws_proj.project_dir, Some(PathBuf::from("some/dir")));

        let proj = parse(&["--project", "res"]).unwrap();
        assert_eq!(proj.mode, EditorRunMode::Interactive);
        assert_eq!(proj.project_dir, Some(PathBuf::from("res")));

        let rs1 = parse(&["--project", "src", "--resource-smoke", "out"]).unwrap();
        assert_eq!(
            rs1.mode,
            EditorRunMode::ResourceSmoke {
                out_dir: PathBuf::from("out"),
                target_music_id: None,
                target_sfx_id: None,
            }
        );
        assert_eq!(rs1.project_dir, Some(PathBuf::from("src")));

        let rs2 = parse(&["--resource-smoke", "out2"]).unwrap();
        assert_eq!(
            rs2.mode,
            EditorRunMode::ResourceSmoke {
                out_dir: PathBuf::from("out2"),
                target_music_id: None,
                target_sfx_id: None,
            }
        );
        assert_eq!(rs2.project_dir, None);

        let rs3 = parse(&[
            "--resource-smoke",
            "out3",
            "--project",
            "p",
            "--music-id",
            "music.biome1",
            "--sfx-id",
            "sfx.pickup",
        ])
        .unwrap();
        assert_eq!(
            rs3.mode,
            EditorRunMode::ResourceSmoke {
                out_dir: PathBuf::from("out3"),
                target_music_id: Some("music.biome1".to_owned()),
                target_sfx_id: Some("sfx.pickup".to_owned()),
            }
        );
        assert_eq!(rs3.project_dir, Some(PathBuf::from("p")));

        assert_eq!(parse(&["--version"]).unwrap().mode, EditorRunMode::Version);
        assert_eq!(
            parse(&["--scenario-smoke"]).unwrap().mode,
            EditorRunMode::ScenarioSmoke
        );
        assert_eq!(
            parse(&["--ui-snapshot", "shots"]).unwrap().mode,
            EditorRunMode::UiSnapshot(PathBuf::from("shots"))
        );
    }

    #[test]
    fn cli_parser_rejects_missing_values_and_bad_flags() {
        for args in [
            &["--project"][..],
            &["--resource-smoke"][..],
            &["--ui-snapshot"][..],
            &["--music-id"][..],
            &["--sfx-id"][..],
            &["--bogus"][..],
            &["--project", "--window-smoke"][..],
            &["--window-smoke", "--scenario-smoke"][..],
            &["--window-smoke", "--resource-smoke", "o"][..],
            &["--music-id", "music.a"][..],
        ] {
            assert!(parse(args).is_err(), "expected Err for {args:?}");
        }
    }
}
