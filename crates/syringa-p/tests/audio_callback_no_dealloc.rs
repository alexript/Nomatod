use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use ringbuf::traits::{Producer, Split};
use ringbuf::{HeapCons, HeapRb};
use syringa_p::audio::pcm_stream::drain_pcm;
use syringa_p::audio::{
    AudioBus, AudioCommand, AudioEffects, DelayParameters, DistortionParameters, EffectKind,
    FmNoteId, FmPatch, FmPreset, FmSynth, ReverbParameters, StereoMixer, VoiceId, VoiceKind,
    VoiceSpec, drain_commands,
};

struct CountingAllocator;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static DEALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        DEALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

struct CallbackGraph {
    mixer: StereoMixer,
    synth: FmSynth,
    sfx_synth: FmSynth,
    effects: AudioEffects,
    commands: HeapCons<AudioCommand>,
    pcm: HeapCons<f32>,
    music: Vec<f32>,
    sfx: Vec<f32>,
    pcm_scratch: Vec<f32>,
}

impl CallbackGraph {
    fn new(commands: HeapCons<AudioCommand>, pcm: HeapCons<f32>) -> Self {
        let mut effects = AudioEffects::new(48_000);
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.25);
        effects.set_send(AudioBus::Music, EffectKind::Reverb, 0.2);
        effects.set_send(AudioBus::Sfx, EffectKind::Distortion, 0.15);
        Self {
            mixer: StereoMixer::new(8, 16),
            synth: FmSynth::new(8, 48_000),
            sfx_synth: FmSynth::new(8, 48_000),
            effects,
            commands,
            pcm,
            music: vec![0.0; 1_024],
            sfx: vec![0.0; 1_024],
            pcm_scratch: vec![0.0; 1_024],
        }
    }

    fn run_block(&mut self) {
        drain_commands(
            &mut self.mixer,
            &mut self.synth,
            &mut self.sfx_synth,
            &mut self.effects,
            &mut self.commands,
            &mut self.pcm,
        );
        self.mixer
            .mix_buses(&mut self.music, &mut self.sfx, 2, 48_000);
        let read = drain_pcm(&mut self.pcm, &mut self.pcm_scratch);
        assert_eq!(read, 0);
        for (music, pcm) in self.music.iter_mut().zip(&self.pcm_scratch) {
            *music += *pcm;
        }
        self.synth.mix_into_interleaved(&mut self.music, 2);
        self.sfx_synth.mix_into_interleaved(&mut self.sfx, 2);
        self.effects
            .process_bus(AudioBus::Music, &mut self.music, 2);
        self.effects.process_bus(AudioBus::Sfx, &mut self.sfx, 2);
    }
}

#[test]
fn audio_callback_commands_and_interleaved_render_have_zero_alloc_and_dealloc() {
    let command_ring = HeapRb::new(256);
    let (mut command_producer, command_consumer) = command_ring.split();
    let pcm_ring = HeapRb::new(2_048);
    let (mut pcm_producer, pcm_consumer) = pcm_ring.split();
    let mut graph = CallbackGraph::new(command_consumer, pcm_consumer);

    command_producer
        .try_push(AudioCommand::StartFmPatch {
            id: FmNoteId(90),
            patch: FmPatch::bell(),
            frequency: 440.0,
            velocity: 0.5,
        })
        .unwrap();
    graph.run_block();

    command_producer
        .try_push(AudioCommand::Start {
            id: VoiceId(1),
            spec: VoiceSpec::new(VoiceKind::Music, 220.0, 0.5, 0.0),
        })
        .unwrap();
    command_producer
        .try_push(AudioCommand::Stop { id: VoiceId(1) })
        .unwrap();
    command_producer
        .try_push(AudioCommand::StartFm {
            id: FmNoteId(2),
            preset: FmPreset::Lead,
            frequency: 330.0,
            velocity: 0.6,
        })
        .unwrap();
    for index in 0..16 {
        command_producer
            .try_push(AudioCommand::StartFmPatch {
                id: FmNoteId(100 + index),
                patch: if index % 2 == 0 {
                    FmPatch::bell()
                } else {
                    FmPatch::simple()
                },
                frequency: 440.0 + f32::from(index) * 10.0,
                velocity: 0.5,
            })
            .unwrap();
    }
    command_producer
        .try_push(AudioCommand::StopFm { id: FmNoteId(2) })
        .unwrap();
    command_producer
        .try_push(AudioCommand::MusicVolume(0.8))
        .unwrap();
    command_producer
        .try_push(AudioCommand::SfxVolume(0.7))
        .unwrap();
    command_producer
        .try_push(AudioCommand::Muted(false))
        .unwrap();
    for bus in [AudioBus::Music, AudioBus::Sfx] {
        for effect in [
            EffectKind::Delay,
            EffectKind::Reverb,
            EffectKind::Distortion,
        ] {
            command_producer
                .try_push(AudioCommand::EffectSend {
                    bus,
                    effect,
                    amount: 0.25,
                })
                .unwrap();
            command_producer
                .try_push(AudioCommand::EffectBypass {
                    bus,
                    effect,
                    bypass: false,
                })
                .unwrap();
        }
    }
    command_producer
        .try_push(AudioCommand::DelayParameters {
            bus: AudioBus::Music,
            parameters: DelayParameters::default(),
        })
        .unwrap();
    command_producer
        .try_push(AudioCommand::ReverbParameters {
            bus: AudioBus::Music,
            parameters: ReverbParameters::default(),
        })
        .unwrap();
    command_producer
        .try_push(AudioCommand::DistortionParameters {
            bus: AudioBus::Sfx,
            parameters: DistortionParameters::default(),
        })
        .unwrap();
    command_producer.try_push(AudioCommand::ClearPcm).unwrap();
    assert_eq!(pcm_producer.push_slice(&[0.1; 512]), 512);

    ALLOCATIONS.store(0, Ordering::SeqCst);
    DEALLOCATIONS.store(0, Ordering::SeqCst);
    for _ in 0..64 {
        graph.run_block();
    }
    let allocations = ALLOCATIONS.load(Ordering::SeqCst);
    let deallocations = DEALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(
        allocations, 0,
        "audio callback allocated {allocations} times"
    );
    assert_eq!(
        deallocations, 0,
        "audio callback deallocated {deallocations} times"
    );
    assert!(graph.music.iter().all(|sample| sample.is_finite()));
    assert!(graph.sfx.iter().all(|sample| sample.is_finite()));
    println!("audio callback allocations={allocations}, deallocations={deallocations}");
}
