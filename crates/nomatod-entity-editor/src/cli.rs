use std::path::PathBuf;

pub const EDITOR_CLI_USAGE: &str = "Usage: nomatod-entity-editor [--project <content_dir>] [--resource-smoke <out_dir> | --version | --help]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorRunMode {
    Interactive,
    ResourceSmoke(PathBuf),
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
    let mut project_dir = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--project" | "--resource-smoke" => {
                let value = args
                    .get(index + 1)
                    .filter(|value| !value.starts_with("--"))
                    .ok_or_else(|| format!("Missing value for {arg}. {EDITOR_CLI_USAGE}"))?
                    .clone();
                if arg == "--project" {
                    if project_dir.is_some() {
                        return Err(format!("Duplicate --project flag. {EDITOR_CLI_USAGE}"));
                    }
                    project_dir = Some(PathBuf::from(value));
                } else {
                    if let Some(previous) = explicit_mode {
                        return Err(format!(
                            "Conflicting mode flags: {previous} and {arg}. {EDITOR_CLI_USAGE}"
                        ));
                    }
                    mode = EditorRunMode::ResourceSmoke(PathBuf::from(value));
                    explicit_mode = Some(arg);
                }
                index += 2;
            }
            "--version" | "--help" | "-h" => {
                if let Some(previous) = explicit_mode {
                    return Err(format!(
                        "Conflicting mode flags: {previous} and {arg}. {EDITOR_CLI_USAGE}"
                    ));
                }
                mode = if arg == "--version" {
                    EditorRunMode::Version
                } else {
                    EditorRunMode::Help
                };
                explicit_mode = Some(arg);
                index += 1;
            }
            _ => return Err(format!("Unknown argument '{arg}'. {EDITOR_CLI_USAGE}")),
        }
    }
    Ok(EditorCliOptions { mode, project_dir })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<EditorCliOptions, String> {
        let args = args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        parse_editor_cli(&args)
    }

    #[test]
    fn parses_project_smoke_and_rejects_invalid_arguments() {
        assert_eq!(parse(&[]).unwrap().mode, EditorRunMode::Interactive);
        let options = parse(&["--resource-smoke", "out", "--project", "content"]).unwrap();
        assert_eq!(options.mode, EditorRunMode::ResourceSmoke("out".into()));
        assert_eq!(options.project_dir, Some("content".into()));
        assert_eq!(parse(&["--help"]).unwrap().mode, EditorRunMode::Help);
        assert_eq!(parse(&["--version"]).unwrap().mode, EditorRunMode::Version);
        assert!(parse(&["--project"]).is_err());
        assert!(parse(&["--project", "a", "--project", "b"]).is_err());
        assert!(parse(&["--resource-smoke", "out", "--help"]).is_err());
        assert!(parse(&["--unknown"]).is_err());
    }
}
