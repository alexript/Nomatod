use std::process::{Command, Output};

#[test]
fn spectrogram_scene_and_batch_render_through_engine_renderer() {
    let binary = env!("CARGO_BIN_EXE_spectrogram_render_smoke");
    let Some(output) = run_renderer_smoke(binary) else {
        return;
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "renderer smoke binary failed ({:?}):\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
    assert!(
        stdout.contains("Spectrogram Renderer smoke passed"),
        "unexpected renderer smoke output:\n{stdout}\n{stderr}"
    );
}

#[cfg(target_os = "linux")]
fn run_renderer_smoke(binary: &str) -> Option<Output> {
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
                .args(["-a", "-s", "-screen 0 1280x720x24", binary])
                .output()
                .expect("launch renderer smoke under xvfb-run"),
        );
    }
    Some(
        Command::new(binary)
            .output()
            .expect("launch spectrogram renderer smoke binary"),
    )
}

#[cfg(not(target_os = "linux"))]
fn run_renderer_smoke(binary: &str) -> Option<Output> {
    Some(
        Command::new(binary)
            .output()
            .expect("launch spectrogram renderer smoke binary"),
    )
}
