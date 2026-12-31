use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use syringa_p::audio::{
    AudioBus, AudioEffects, EffectKind, FmNoteId, FmPreset, FmStereoMix, FmSynth, VoiceKind,
};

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
fn fm_callback_rendering_and_stealing_allocate_nothing() {
    let mut synth = FmSynth::new(8, 48_000);
    synth.set_polyphony_limit(8);
    let mut music_effects = AudioEffects::new(48_000);
    music_effects.set_send(AudioBus::Music, EffectKind::Delay, 0.2);
    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    let mut delay = [0.0_f32; 1024];
    let mut reverb = [0.0_f32; 1024];
    let mut distortion = [0.0_f32; 1024];
    let mut mono = [0.0_f32; 1024];

    for index in 0..8 {
        let patch = FmPreset::ALL[index % FmPreset::ALL.len()].patch();
        synth.note_on_role(patch, 220.0 + index as f32 * 35.0, 0.8, VoiceKind::Music);
    }

    ALLOCATIONS.store(0, Ordering::SeqCst);
    for block in 0..128 {
        let preset = FmPreset::ALL[block % FmPreset::ALL.len()];
        let patch = preset.patch();
        synth.note_on_role(patch, 110.0 + block as f32 * 11.0, 0.85, VoiceKind::Music);
        if block % 4 == 0 {
            synth.note_on_role(patch, 1_200.0, 0.9, VoiceKind::Sfx);
        }
        synth.note_off(FmNoteId((block % 7) as u16 + 1));
        let _ = synth.set_note_pan(
            FmNoteId((block % 12) as u16 + 1),
            (block as f32 % 16.0) / 8.0 - 1.0,
        );
        synth.mix_stereo(&mut FmStereoMix {
            left: &mut left,
            right: &mut right,
            delay: &mut delay,
            reverb: &mut reverb,
            distortion: &mut distortion,
        });
        synth.render_stereo(&mut left, &mut right);
        synth.render(&mut mono);
        music_effects.process_bus(AudioBus::Music, &mut delay, 1);
    }
    let allocations = ALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(
        allocations, 0,
        "audio render loop allocated {allocations} times"
    );
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(delay.iter().all(|sample| sample.is_finite()));
}
