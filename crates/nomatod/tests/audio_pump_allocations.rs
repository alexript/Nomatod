use nomatod::application_audio::ApplicationAudio;
use nomatod::campaign_balance::balance_operators;
use nomatod::performance::{allocation_count, deallocation_count};
use nomatod::settings::GameSettings;

#[test]
fn silent_application_pump_has_no_steady_state_alloc_or_dealloc() {
    let operators = balance_operators();
    let mut audio =
        ApplicationAudio::new_silent(&operators[0], 1, GameSettings::default()).unwrap();
    for _ in 0..120 {
        audio.step(0.0, true);
    }
    let allocations_before = allocation_count();
    let deallocations_before = deallocation_count();
    assert!(allocations_before > 0, "counting allocator is inactive");

    for _ in 0..600 {
        audio.step(0.0, true);
    }
    let allocations = allocation_count() - allocations_before;
    let deallocations = deallocation_count() - deallocations_before;
    assert_eq!(allocations, 0, "pump allocated {allocations} times");
    assert_eq!(deallocations, 0, "pump deallocated {deallocations} times");
    println!("ApplicationAudio pump allocations={allocations}, deallocations={deallocations}");
}
