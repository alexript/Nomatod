use std::process::ExitCode;

use syringa_p::audio::{Sequencer, compiled};

fn verify() -> Result<(), String> {
    compiled::relay()
        .validate()
        .map_err(|errors| format!("{errors:?}"))?;
    compiled::tundra()
        .validate()
        .map_err(|errors| format!("{errors:?}"))?;
    let mut sequencer =
        Sequencer::new(compiled::relay(), 8, 48_000).map_err(|error| error.to_string())?;
    sequencer
        .switch_at_loop(compiled::tundra())
        .map_err(|error| error.to_string())?;
    let mut output = vec![0.0; 168_002];
    for chunk in output.chunks_mut(641) {
        sequencer.render(chunk);
    }
    if sequencer.loop_count() != 2
        || sequencer.switch_count() != 1
        || sequencer.sample_position() != 2
        || sequencer.score().tempo_bpm != 140.0
    {
        return Err(format!(
            "unexpected sequencer state: loops={}, switches={}, position={}",
            sequencer.loop_count(),
            sequencer.switch_count(),
            sequencer.sample_position()
        ));
    }
    if !output
        .iter()
        .all(|sample| sample.is_finite() && sample.abs() <= 1.0)
        || !output.iter().any(|sample| sample.abs() > 0.0)
    {
        return Err("compiled tracks produced invalid audio".to_owned());
    }
    Ok(())
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(()) => {
            println!(
                "Sequencer smoke passed: compiled tracks, two loops, exact transition, no drift"
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Sequencer smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
