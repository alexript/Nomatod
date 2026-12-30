use std::alloc::{GlobalAlloc, Layout, System};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use syringa_p::audio::{
    AudioBus, AudioEffects, EffectKind, FmPreset, FmSynth, StereoMixer, VoiceKind, VoiceSpec,
};

const SAMPLE_RATE: u32 = 48_000;
const MAX_REALTIME_RATIO: f64 = 2.0;
const FRAMES: usize = SAMPLE_RATE as usize;
const FRAMES_PER_CALLBACK: usize = 128;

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

#[derive(Debug)]
struct PerformanceReport {
    elapsed_seconds: f64,
    realtime_ratio: f64,
    allocations: usize,
}

fn run_performance_check() -> Result<PerformanceReport, String> {
    let mut mixer = StereoMixer::new(4, 64);
    for (index, kind) in [VoiceKind::Music, VoiceKind::Sfx]
        .into_iter()
        .cycle()
        .take(4)
        .enumerate()
    {
        mixer.start_voice(VoiceSpec::new(kind, 110.0 + index as f32 * 55.0, 0.2, 0.0));
    }
    let mut music_synth = FmSynth::new(4, SAMPLE_RATE);
    let mut sfx_synth = FmSynth::new(4, SAMPLE_RATE);
    for (index, preset) in [FmPreset::Bass, FmPreset::Bell, FmPreset::Lead]
        .into_iter()
        .cycle()
        .take(4)
        .enumerate()
    {
        music_synth.note_on(preset.patch(), 110.0 + index as f32 * 55.0, 0.4);
        sfx_synth.note_on(preset.patch(), 220.0 + index as f32 * 55.0, 0.35);
    }
    let mut effects = AudioEffects::new(SAMPLE_RATE);
    for bus in [AudioBus::Music, AudioBus::Sfx] {
        for effect in [
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Distortion,
        ] {
            effects.set_send(bus, effect, 0.65);
        }
    }
    let mut music = [0.0; FRAMES_PER_CALLBACK];
    let mut sfx = [0.0; FRAMES_PER_CALLBACK];
    mixer.mix_buses(&mut music, &mut sfx, 2, SAMPLE_RATE);
    music_synth.mix_into(&mut music);
    sfx_synth.mix_into(&mut sfx);
    effects.process_bus(AudioBus::Music, &mut music, 2);
    effects.process_bus(AudioBus::Sfx, &mut sfx, 2);

    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..FRAMES / FRAMES_PER_CALLBACK {
        mixer.mix_buses(&mut music, &mut sfx, 2, SAMPLE_RATE);
        music_synth.mix_into(&mut music);
        sfx_synth.mix_into(&mut sfx);
        effects.process_bus(AudioBus::Music, &mut music, 2);
        effects.process_bus(AudioBus::Sfx, &mut sfx, 2);
        for index in 0..FRAMES_PER_CALLBACK {
            let sample = music[index] + sfx[index];
            if !sample.is_finite() {
                return Err("audio callback produced a non-finite sample".to_owned());
            }
        }
    }
    let elapsed_seconds = start.elapsed().as_secs_f64();
    let callback_allocations = ALLOCATIONS.load(Ordering::Relaxed) - allocations;
    let realtime_ratio = elapsed_seconds / (FRAMES as f64 / SAMPLE_RATE as f64);
    if callback_allocations != 0 {
        return Err(format!(
            "audio callback allocated {callback_allocations} times after warmup"
        ));
    }
    if realtime_ratio > MAX_REALTIME_RATIO {
        return Err(format!(
            "audio callback exceeded {MAX_REALTIME_RATIO}x realtime: {realtime_ratio:.3}x"
        ));
    }
    if mixer.underruns() != 0 || music_synth.active_voices() > 4 || sfx_synth.active_voices() > 4 {
        return Err("voice limits or underruns changed during stress rendering".to_owned());
    }
    for bus in [AudioBus::Music, AudioBus::Sfx] {
        for effect in [
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Distortion,
        ] {
            effects.set_bypass(bus, effect, true);
        }
    }
    let allocations = ALLOCATIONS.load(Ordering::Relaxed);
    effects.process_bus(AudioBus::Music, &mut music, 2);
    effects.process_bus(AudioBus::Sfx, &mut sfx, 2);
    if ALLOCATIONS.load(Ordering::Relaxed) != allocations {
        return Err("effect bypass introduced an allocation".to_owned());
    }
    Ok(PerformanceReport {
        elapsed_seconds,
        realtime_ratio,
        allocations: callback_allocations,
    })
}

pub fn run() -> ExitCode {
    match run_performance_check() {
        Ok(report) => {
            println!(
                "Audio performance smoke passed: 8 voices + delay/reverb/distortion, {} frames, {:.4}s CPU ({:.3}x realtime), {} callback allocations, bypass without gameplay changes",
                FRAMES, report.elapsed_seconds, report.realtime_ratio, report.allocations
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Audio performance smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
