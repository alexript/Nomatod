use std::process::ExitCode;

type Scenario = (&'static str, fn() -> ExitCode);

pub fn run() -> ExitCode {
    let scenarios: [Scenario; 32] = [
        ("embedded audio", crate::embedded_audio_smoke::run),
        ("artifact catalog", crate::artifact_catalog_smoke::run),
        ("campaign enemies", crate::campaign_enemies_smoke::run),
        ("campaign routes", crate::campaign_routes_smoke::run),
        ("campaign acceptance", crate::campaign_acceptance_smoke::run),
        ("campaign balance", crate::campaign_balance_smoke::run),
        ("campaign manifest", crate::campaign_manifest_smoke::run),
        ("campaign music", crate::campaign_music_smoke::run),
        ("common enemies", crate::common_enemies_smoke::run),
        (
            "visual and audio content audit",
            crate::content_audit_smoke::run,
        ),
        ("enemy AI", crate::enemy_smoke::run),
        ("experiment and retry", crate::experiment_smoke::run),
        ("audiovisual feedback", crate::feedback_smoke::run),
        ("audio performance", crate::audio_performance_smoke::run),
        ("frame performance", crate::frame_performance_smoke::run),
        ("biome 1 enemies", crate::biome1_enemies_smoke::run),
        ("biome 2 enemies", crate::biome2_enemies_smoke::run),
        ("biome 3 enemies", crate::biome3_enemies_smoke::run),
        ("biome 4 enemies", crate::biome4_enemies_smoke::run),
        ("biome 5 enemies", crate::biome5_enemies_smoke::run),
        ("boss 2", crate::boss2_smoke::run),
        ("boss 4", crate::boss4_smoke::run),
        ("keyboard and gamepad input", crate::input_smoke::run),
        ("inventory and equipment", crate::inventory_smoke::run),
        ("save recovery", crate::save_smoke::run),
        ("data-driven level loader", crate::level_loader_smoke::run),
        ("level 2 routes", crate::level2_smoke::run),
        ("level 3 routes", crate::level3_smoke::run),
        ("level 4 routes", crate::level4_smoke::run),
        ("level 5 routes", crate::level5_smoke::run),
        ("campaign flow", crate::campaign_flow_smoke::run),
        (
            "fixed-tick vertical slice",
            crate::vertical_slice_smoke::run,
        ),
    ];
    for (name, scenario) in scenarios {
        println!("Regression scenario: {name}");
        if scenario() != ExitCode::SUCCESS {
            eprintln!("Regression suite failed at {name}");
            return ExitCode::FAILURE;
        }
    }
    println!(
        "Regression smoke passed: fixed timestep, movement/collisions, damage, all operators, compatibility/equipment, saves, AI, localization, FM sequencer, content schemas and unique enemies"
    );
    println!("Regression music scenario: compiled FM score transitions");
    if crate::sequencer_smoke::run() != ExitCode::SUCCESS {
        return ExitCode::FAILURE;
    }
    println!("Regression HUD/results scenario");
    if crate::hud_smoke::run() != ExitCode::SUCCESS {
        return ExitCode::FAILURE;
    }
    println!("Regression suite passed: 33 headless scenarios");
    ExitCode::SUCCESS
}
