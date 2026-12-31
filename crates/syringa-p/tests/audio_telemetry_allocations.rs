use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use syringa_p::audio::{NoteEventKind, SequencerNoteEvent, note_event_ring, signal_tap_channel};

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
fn drop_oldest_tap_and_note_event_producers_allocate_nothing_even_when_overwriting() {
    let (pcm_producer, mut pcm_consumer) = signal_tap_channel(64);
    let (note_producer, mut note_consumer) = note_event_ring(32);
    let block = [0.5_f32, -0.25, 0.125, 0.75];
    pcm_producer.push_pcm(&block);
    note_producer.push_note_event(SequencerNoteEvent {
        sample_time: 1,
        channel: 0,
        kind: NoteEventKind::NoteOn,
        frequency: 440.0,
        velocity: 0.8,
    });

    ALLOCATIONS.store(0, Ordering::SeqCst);
    for i in 0..50_000_u32 {
        pcm_producer.push_pcm(&block);
        pcm_producer.push_sample(i as f32);
        note_producer.push_note_event(SequencerNoteEvent {
            sample_time: u64::from(i),
            channel: (i % 8) as u8,
            kind: if i % 2 == 0 {
                NoteEventKind::NoteOn
            } else {
                NoteEventKind::NoteOff
            },
            frequency: 100.0 + i as f32 % 200.0,
            velocity: 0.5,
        });
    }
    let allocations = ALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(allocations, 0, "producer allocated {allocations} times");

    // Now read on the consumer side: ring must contain only the newest samples/events.
    let mut samples = Vec::with_capacity(256);
    assert_eq!(pcm_consumer.drain(&mut samples), 64);
    assert_eq!(samples[63], 49_999.0);
    assert!(pcm_consumer.lost_samples() >= 64);

    let mut events = Vec::with_capacity(64);
    assert_eq!(note_consumer.drain(&mut events), 32);
    assert_eq!(events[31].sample_time, 49_999);
    assert_eq!(note_consumer.lost_events(), 50_000 + 1 - 32);
}
