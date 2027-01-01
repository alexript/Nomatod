mod animation_smoke;
mod arsenal_smoke;
mod artifact_catalog_smoke;
mod audio_effects_smoke;
mod audio_performance_smoke;
mod audio_sfx_smoke;
mod audio_smoke;
mod audio_stutter_diagnostic;
mod audio_stutter_smoke;
mod biome1_enemies_smoke;
mod biome2_enemies_smoke;
mod biome3_enemies_smoke;
mod biome4_enemies_smoke;
mod biome5_enemies_smoke;
mod bombardier_smoke;
mod boss2_smoke;
mod boss4_smoke;
mod camera_smoke;
mod campaign_acceptance_smoke;
mod campaign_balance_smoke;
mod campaign_enemies_smoke;
mod campaign_flow_smoke;
mod campaign_manifest_smoke;
mod campaign_music_smoke;
mod campaign_routes_smoke;
mod campaign_screens_smoke;
mod common_enemies_smoke;
mod content_audit_smoke;
mod diagnostics_smoke;
mod effects_smoke;
mod embedded_audio_smoke;
mod enemy_smoke;
mod experiment_smoke;
mod feedback_smoke;
mod fighter_smoke;
mod fm_smoke;
mod font_acceptance_smoke;
mod frame_performance_smoke;
mod game_smoke;
mod generalist_smoke;
mod hud_smoke;
mod input_smoke;
mod interaction_smoke;
mod inventory_smoke;
mod level1_smoke;
mod level2_smoke;
mod level3_smoke;
mod level4_smoke;
mod level5_smoke;
mod level_loader_smoke;
mod mage_smoke;
mod marksman_smoke;
mod menu_smoke;
mod operator_menu_smoke;
use nomatod::performance;
mod regression_smoke;
mod roboticist_smoke;
mod save_smoke;
mod sequencer_smoke;
mod ui_smoke;
mod vector_smoke;
mod vertical_slice_smoke;

use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;

use nomatod::content::ContentBundle;
use syringa_p::app::{PlatformEvent, WindowAction, WindowConfig, WindowSize, run_window};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => interactive_application(),
        [flag] if flag == "--audio-debug-overlay" => interactive_application(),
        flags if interactive_arguments_valid(flags) => interactive_application(),
        [flag] if flag == "--version" => {
            println!(
                "Nomatod {} powered by {}",
                env!("CARGO_PKG_VERSION"),
                syringa_p::ENGINE_NAME
            );
            ExitCode::SUCCESS
        }
        [flag, path] if flag == "--validate-content" => validate_content(path),
        [flag] if flag == "--window-smoke" => window_smoke(),
        [flag] if flag == "--game-smoke" => game_smoke::run(),
        [flag] if flag == "--operator-menu-smoke" => operator_menu_smoke::run(),
        [flag] if flag == "--font-acceptance-smoke" => font_acceptance_smoke::run(),
        [flag] if flag == "--input-smoke" => input_smoke::run(),
        [flag] if flag == "--vector-smoke" => vector_smoke::run(),
        [flag] if flag == "--audio-smoke" => audio_smoke::run(),
        [flag] if flag == "--audio-stutter-smoke" => audio_stutter_smoke::run(),
        [flag] if flag == "--audio-performance-smoke" => audio_performance_smoke::run(),
        [flag] if flag == "--audio-effects-smoke" => audio_effects_smoke::run(),
        [flag] if flag == "--audio-sfx-smoke" => audio_sfx_smoke::run(),
        [flag] if flag == "--embedded-audio-smoke" => embedded_audio_smoke::run(),
        [flag] if flag == "--fm-smoke" => fm_smoke::run(),
        [flag] if flag == "--frame-performance-smoke" => frame_performance_smoke::run(),
        [flag] if flag == "--sequencer-smoke" => sequencer_smoke::run(),
        [flag, rest @ ..] if flag == "--diagnostics-smoke" => diagnostics_smoke::run(rest),
        [flag] if flag == "--ui-smoke" => ui_smoke::run(),
        [flag] if flag == "--animation-smoke" => animation_smoke::run(),
        [flag] if flag == "--enemy-smoke" => enemy_smoke::run(),
        [flag] if flag == "--experiment-smoke" => experiment_smoke::run(),
        [flag] if flag == "--feedback-smoke" => feedback_smoke::run(),
        [flag] if flag == "--effects-smoke" => effects_smoke::run(),
        [flag] if flag == "--camera-smoke" => camera_smoke::run(),
        [flag] if flag == "--interaction-smoke" => interaction_smoke::run(),
        [flag] if flag == "--inventory-smoke" => inventory_smoke::run(),
        [flag] if flag == "--level-loader-smoke" => level_loader_smoke::run(),
        [flag] if flag == "--level1-smoke" => level1_smoke::run(),
        [flag] if flag == "--level2-smoke" => level2_smoke::run(),
        [flag] if flag == "--level3-smoke" => level3_smoke::run(),
        [flag] if flag == "--level4-smoke" => level4_smoke::run(),
        [flag] if flag == "--level5-smoke" => level5_smoke::run(),
        [flag] if flag == "--campaign-acceptance-smoke" => campaign_acceptance_smoke::run(),
        [flag] if flag == "--campaign-balance-smoke" => campaign_balance_smoke::run(),
        [flag] if flag == "--campaign-enemies-smoke" => campaign_enemies_smoke::run(),
        [flag] if flag == "--campaign-flow-smoke" => campaign_flow_smoke::run(),
        [flag] if flag == "--campaign-manifest-smoke" => campaign_manifest_smoke::run(),
        [flag] if flag == "--campaign-music-smoke" => campaign_music_smoke::run(),
        [flag] if flag == "--campaign-routes-smoke" => campaign_routes_smoke::run(),
        [flag] if flag == "--campaign-screens-smoke" => campaign_screens_smoke::run(),
        [flag] if flag == "--arsenal-smoke" => arsenal_smoke::run(),
        [flag] if flag == "--marksman-smoke" => marksman_smoke::run(),
        [flag] if flag == "--menu-smoke" => menu_smoke::run(),
        [flag] if flag == "--mage-smoke" => mage_smoke::run(),
        [flag] if flag == "--biome1-enemies-smoke" => biome1_enemies_smoke::run(),
        [flag] if flag == "--biome2-enemies-smoke" => biome2_enemies_smoke::run(),
        [flag] if flag == "--biome3-enemies-smoke" => biome3_enemies_smoke::run(),
        [flag] if flag == "--biome4-enemies-smoke" => biome4_enemies_smoke::run(),
        [flag] if flag == "--biome5-enemies-smoke" => biome5_enemies_smoke::run(),
        [flag] if flag == "--bombardier-smoke" => bombardier_smoke::run(),
        [flag] if flag == "--boss2-smoke" => boss2_smoke::run(),
        [flag] if flag == "--boss4-smoke" => boss4_smoke::run(),
        [flag] if flag == "--fighter-smoke" => fighter_smoke::run(),
        [flag] if flag == "--roboticist-smoke" => roboticist_smoke::run(),
        [flag] if flag == "--generalist-smoke" => generalist_smoke::run(),
        [flag] if flag == "--hud-smoke" => hud_smoke::run(),
        [flag] if flag == "--save-smoke" => save_smoke::run(),
        [flag] if flag == "--artifact-catalog-smoke" => artifact_catalog_smoke::run(),
        [flag] if flag == "--common-enemies-smoke" => common_enemies_smoke::run(),
        [flag] if flag == "--content-audit-smoke" => content_audit_smoke::run(),
        [flag] if flag == "--vertical-slice-smoke" => vertical_slice_smoke::run(),
        [flag] if flag == "--regression-smoke" => regression_smoke::run(),
        _ => {
            eprintln!(
                "Usage: nomatod [--audio-debug-overlay | --version | --validate-content <path> | --window-smoke | --font-acceptance-smoke | --game-smoke | --input-smoke | --vector-smoke | --audio-smoke | --audio-performance-smoke | --audio-effects-smoke | --audio-sfx-smoke | --embedded-audio-smoke | --fm-smoke | --frame-performance-smoke | --sequencer-smoke | --diagnostics-smoke [flags] | --ui-smoke | --animation-smoke | --enemy-smoke | --experiment-smoke | --feedback-smoke | --effects-smoke | --camera-smoke | --interaction-smoke | --inventory-smoke | --level-loader-smoke | --level1-smoke | --level2-smoke | --level3-smoke | --level4-smoke | --level5-smoke | --campaign-acceptance-smoke | --campaign-balance-smoke | --campaign-enemies-smoke | --campaign-flow-smoke | --campaign-manifest-smoke | --campaign-music-smoke | --campaign-routes-smoke | --campaign-screens-smoke | --arsenal-smoke | --marksman-smoke | --menu-smoke | --mage-smoke | --biome1-enemies-smoke | --biome2-enemies-smoke | --biome3-enemies-smoke | --biome4-enemies-smoke | --biome5-enemies-smoke | --bombardier-smoke | --boss2-smoke | --boss4-smoke | --fighter-smoke | --roboticist-smoke | --generalist-smoke | --hud-smoke | --save-smoke | --artifact-catalog-smoke | --common-enemies-smoke | --content-audit-smoke | --vertical-slice-smoke | --regression-smoke]"
            );
            ExitCode::from(2)
        }
    }
}

fn interactive_arguments_valid(arguments: &[String]) -> bool {
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--diagnostics"
            | "--no-diagnostics"
            | "--audio-debug-overlay"
            | "--screenshot-smoke" => index += 1,
            "--screenshot-dir" if index + 1 < arguments.len() => index += 2,
            _ => return false,
        }
    }
    true
}

fn interactive_application() -> ExitCode {
    match nomatod::application::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Nomatod application failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn validate_content(path: &str) -> ExitCode {
    match ContentBundle::load_json(path) {
        Ok(bundle) => {
            println!(
                "Content valid: {} operators, {} levels, {} enemies",
                bundle.operators.len(),
                bundle.levels.len(),
                bundle.enemies.len()
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn window_smoke() -> ExitCode {
    let config = WindowConfig {
        title: "Nomatod".to_owned(),
        ..WindowConfig::default()
    };
    let stage = Rc::new(Cell::new(0_u8));
    let handler_stage = Rc::clone(&stage);
    let mut frames = 0_u8;
    let mut recovery_frames = 0_u8;
    let mut resize_from = WindowSize::new(0, 0);
    let result = run_window(config, move |event, state| match event {
        PlatformEvent::FramePresented => {
            frames = frames.saturating_add(1);
            match handler_stage.get() {
                0 if frames >= 3 => {
                    resize_from = state.size;
                    handler_stage.set(1);
                    WindowAction::Resize(WindowSize::new(900, 600))
                }
                2 => {
                    recovery_frames = recovery_frames.saturating_add(1);
                    if recovery_frames >= 10 {
                        handler_stage.set(3);
                        WindowAction::SetMinimized(false)
                    } else {
                        WindowAction::Continue
                    }
                }
                4 => WindowAction::Exit,
                _ => WindowAction::Continue,
            }
        }
        PlatformEvent::Resized(size) => match handler_stage.get() {
            1 if size != resize_from => {
                handler_stage.set(2);
                WindowAction::SetMinimized(true)
            }
            2 if size.width == 0 || size.height == 0 => {
                handler_stage.set(3);
                WindowAction::SetMinimized(false)
            }
            3 if size.width > 0 && size.height > 0 => {
                handler_stage.set(4);
                WindowAction::Continue
            }
            _ => WindowAction::Continue,
        },
        _ => WindowAction::Continue,
    });
    match result {
        Ok(()) if stage.get() == 4 => {
            println!("Window smoke passed: resize, minimize, restore, present");
            ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!("Window smoke ended at stage {}", stage.get());
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
