use std::path::Path;
use std::process::ExitCode;

use nomatod::content_audit::audit_campaign;

pub fn run() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
    match audit_campaign(root) {
        Ok(report) => {
            for audio in &report.audio {
                println!(
                    "FM mix {}: peak={:.3}, RMS={:.3}, DC={:.4}",
                    audio.name, audio.peak, audio.rms, audio.dc_offset
                );
            }
            println!(
                "Content audit smoke passed: {} biome palettes, {} unique vector motifs, {} JSON resources, {} balanced generated FM scores, text/danger contrast, no raster or recorded audio assets",
                report.biome_count,
                report.motif_count,
                report.resource_file_count,
                report.audio.len()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Content audit smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
