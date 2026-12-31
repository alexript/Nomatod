use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use syringa_p::audio::{TapSource, tap_rings};

struct CountingAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn lock_free_tap_push_and_overflow_allocate_nothing() {
    let (mut producers, mut consumers) = tap_rings(512);
    consumers.set_enabled(true);
    let master = [0.25_f32; 256];
    let music = [0.15_f32; 256];
    let sfx = [0.05_f32; 256];
    let mut drained = Vec::with_capacity(16_384);

    producers.push_block(&master, &music, &sfx);
    ALLOCATIONS.store(0, Ordering::SeqCst);

    for _ in 0..10_000 {
        producers.push_block(&master, &music, &sfx);
        producers.push(TapSource::Master, &master);
        let _ = consumers.dropped(TapSource::Master);
        let _ = consumers.is_enabled();
    }
    let callback_allocations = ALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(
        callback_allocations, 0,
        "tap producer allocated during callback"
    );

    // Drain on caller thread afterwards; overflow must only bump counters, never stop pushes.
    let dropped = consumers.dropped(TapSource::Master);
    assert!(
        dropped > 0,
        "tiny ring should report dropped overflow samples"
    );
    consumers.drain_into(TapSource::Master, &mut drained);
    assert!(!drained.is_empty());
}
