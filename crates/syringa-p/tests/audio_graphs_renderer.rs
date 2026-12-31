use std::process::{Command, Output};

#[test]
fn audio_diagnostics_panel_renders_live_and_recording_through_renderer() {
    let binary = env!("CARGO_BIN_EXE_audio_graphs_smoke");
    let Some(output) = run_smoke_binary(binary) else {
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "audio graphs renderer smoke failed ({:?}):\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
    assert!(
        stdout.contains("Audio graphs Renderer smoke passed"),
        "unexpected smoke output:\n{stdout}\n{stderr}"
    );
}

#[cfg(target_os = "linux")]
fn run_smoke_binary(binary: &str) -> Option<Output> {
    let has_display = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    if !has_display {
        let xvfb_available = Command::new("xvfb-run")
            .arg("--help")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        if !xvfb_available {
            eprintln!("skipping live window smoke: no X display and xvfb-run is not installed");
            return None;
        }
        return Some(
            Command::new("xvfb-run")
                .args(["-a", "-s", "-screen 0 1600x1000x24", binary])
                .output()
                .expect("launch audio graphs smoke under xvfb-run"),
        );
    }
    Some(
        Command::new(binary)
            .output()
            .expect("launch audio graphs smoke binary"),
    )
}

#[cfg(not(target_os = "linux"))]
fn run_smoke_binary(binary: &str) -> Option<Output> {
    Some(
        Command::new(binary)
            .output()
            .expect("launch audio graphs smoke binary"),
    )
}
