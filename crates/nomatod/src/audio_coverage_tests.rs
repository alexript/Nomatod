#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use syringa_p::audio::coverage::run_sfx_catalog_coverage;
    use syringa_p::audio::{RecordedAudio, SfxEngineSnapshot};

    use crate::audio_sfx::{GameSound, SfxDirector};
    use crate::content::audio_resources::{embedded_patch_catalog, embedded_sfx_resources};

    #[test]
    fn game_sfx_catalog_and_director_limits_pass_coverage() {
        let sfx = embedded_sfx_resources();
        assert_eq!(sfx.len(), 19);
        let patches = embedded_patch_catalog();

        // Real SfxDirector cooldown and polyphony limits on the game side.
        let mut director = SfxDirector::new(4, 0x1234);
        let accepted = (0..24)
            .filter(|_| director.trigger(GameSound::UiConfirm).is_some())
            .count();
        assert!(accepted >= 1, "at least one UI SFX must trigger");
        assert!(
            accepted < 24 || director.stats().suppressed > 0,
            "rapid repeated SFX must hit cooldown/rate limiting: accepted={accepted}, stats={:?}",
            director.stats()
        );
        for _ in 0..8 {
            director.tick();
        }
        assert!(
            director.active_voices() <= 4,
            "active SFX voices must stay within max_voices=4"
        );
        let snap: SfxEngineSnapshot = director.engine_snapshot();
        assert_eq!(snap.max_instances, 4);

        let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/audio-diagnostics/coverage-game-sfx");
        let report = run_sfx_catalog_coverage(sfx, patches, &out_dir);
        let failed: Vec<String> = report
            .items
            .iter()
            .filter(|item| !item.passed)
            .map(|item| format!("{}: {}", item.id, item.detail))
            .collect();
        assert_eq!(
            report.failed,
            0,
            "failed SFX coverage items: {}",
            failed.join("\n")
        );
        assert_eq!(report.items.len(), 4 + sfx.len());

        for resource in sfx {
            let expected_id = format!("sfx.catalog.{}", resource.id);
            assert!(
                report
                    .items
                    .iter()
                    .any(|item| item.id == expected_id && item.passed),
                "catalog SFX {} missing or failed in matrix",
                resource.id
            );
        }

        // Files exported on disk for every item exist and WAVs read back cleanly.
        for item in &report.items {
            let wav_path = out_dir.join(format!("{}.wav", item.id));
            let png_path = out_dir.join(format!("{}.png", item.id));
            let svg_path = out_dir.join(format!("{}.svg", item.id));
            assert!(
                png_path.exists() && svg_path.exists(),
                "missing exports for {}",
                item.id
            );
            let wav = RecordedAudio::read_wav(&wav_path)
                .expect("read exported WAV")
                .expect("parse exported WAV");
            assert!(wav.frames() > 0, "non-empty WAV {}", wav_path.display());
            assert!(item.svg_ok && item.png_ok && item.wav_ok);
        }

        let report_json = serde_json::to_string_pretty(&report).unwrap();
        std::fs::write(out_dir.join("game-sfx-coverage-report.json"), report_json).unwrap();
    }
}
