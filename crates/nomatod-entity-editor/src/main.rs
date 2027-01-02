use nomatod_entity_editor::cli::{EDITOR_CLI_USAGE, EditorRunMode, parse_editor_cli};
use nomatod_entity_editor::resource_smoke::{default_project_dir, run_resource_smoke};
use nomatod_entity_editor::resource_store::ResourceWorkspace;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let options = parse_editor_cli(&args)?;
    match options.mode {
        EditorRunMode::Help => println!("{EDITOR_CLI_USAGE}"),
        EditorRunMode::Version => {
            println!("nomatod-entity-editor {}", env!("CARGO_PKG_VERSION"));
        }
        EditorRunMode::ResourceSmoke(out_dir) => {
            let report = run_resource_smoke(options.project_dir.as_deref(), &out_dir)?;
            println!(
                "Validated {} entity documents; report: {}",
                report.documents_opened,
                report.report_path.display()
            );
        }
        EditorRunMode::Interactive => {
            let project = options.project_dir.unwrap_or_else(default_project_dir);
            let workspace = ResourceWorkspace::open(&project)?;
            println!(
                "nomatod-entity-editor {}: {} documents in {}",
                env!("CARGO_PKG_VERSION"),
                workspace.state.documents().len(),
                project.display()
            );
            for error in &workspace.load_errors {
                eprintln!("resource error: {error}");
            }
        }
    }
    Ok(())
}
