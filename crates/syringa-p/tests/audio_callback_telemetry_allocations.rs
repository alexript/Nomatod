use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use syringa_p::audio::{
    AudioBus, AudioEffects, EffectKind, EngineTelemetry, FmPatch, FmPreset, FmSynth, Note,
    NoteEventKind, Score, Sequencer, SignalSource, StereoMixer, Track, VoiceKind, VoiceSpec,
    note_event_ring,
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

struct CallbackGraph {
    mixer: StereoMixer,
    music_synth: FmSynth,
    sfx_synth: FmSynth,
    music_fx: AudioEffects,
    sfx_fx: AudioEffects,
    sequencer: Sequencer,
    music: Vec<f32>,
    sfx: Vec<f32>,
    seq: Vec<f32>,
}

impl CallbackGraph {
    fn new(
        tel: Option<Arc<EngineTelemetry>>,
        note_producer: Option<syringa_p::audio::NoteEventProducer>,
    ) -> Self {
        let mut mixer = StereoMixer::new(8, 16);
        mixer.set_telemetry(tel.clone());
        let mut music_synth = FmSynth::new(8, 48_000);
        music_synth.set_telemetry(VoiceKind::Music, tel.clone());
        let mut sfx_synth = FmSynth::new(8, 48_000);
        sfx_synth.set_telemetry(VoiceKind::Sfx, tel.clone());
        let mut music_fx = AudioEffects::new(48_000);
        music_fx.set_telemetry(tel.clone());
        let mut sfx_fx = AudioEffects::new(48_000);
        sfx_fx.set_telemetry(tel.clone());
        let mut sequencer = Sequencer::new(test_score(), 8, 48_000).unwrap();
        sequencer.set_telemetry(tel);

        mixer.start_voice(VoiceSpec::new(VoiceKind::Music, 110.0, 0.3, -0.2));
        mixer.start_voice(VoiceSpec::new(VoiceKind::Sfx, 880.0, 0.2, 0.3));
        music_synth.note_on(FmPatch::bass(), 110.0, 0.7);
        music_synth.note_on(FmPatch::lead(), 330.0, 0.6);
        for fx in [&mut music_fx, &mut sfx_fx] {
            fx.set_send(AudioBus::Music, EffectKind::Delay, 0.3);
            fx.set_send(AudioBus::Music, EffectKind::Reverb, 0.2);
            fx.set_send(AudioBus::Music, EffectKind::Distortion, 0.15);
        }

        Self {
            mixer,
            music_synth,
            sfx_synth,
            music_fx,
            sfx_fx,
            sequencer,
            music: vec![0.0; 1024],
            sfx: vec![0.0; 1024],
            seq: vec![0.0; 1024],
        }
        .with_note_tap(note_producer)
    }

    fn with_note_tap(mut self, producer: Option<syringa_p::audio::NoteEventProducer>) -> Self {
        if let Some(producer) = producer {
            self.sequencer.set_note_event_tap(producer);
        }
        self
    }

    fn run_block(&mut self, offset: usize) {
        let len = 512;
        let _ = offset;
        self.mixer
            .mix_buses(&mut self.music[..len], &mut self.sfx[..len], 2, 48_000);
        self.music_synth
            .mix_into_interleaved(&mut self.music[..len], 2);
        self.sfx_synth.mix_into_interleaved(&mut self.sfx[..len], 2);
        self.music_fx
            .process_bus(AudioBus::Music, &mut self.music[..len], 2);
        self.sfx_fx
            .process_bus(AudioBus::Sfx, &mut self.sfx[..len], 2);
        self.sequencer.render(&mut self.seq[..len]);
        assert!(self.music[..len].iter().all(|s| s.is_finite()));
    }
}

fn test_score() -> Score {
    Score {
        tempo_bpm: 140.0,
        ticks_per_beat: 16,
        loop_ticks: 64,
        tracks: vec![Track::from_notes(
            0,
            FmPreset::Bass,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 12,
                    frequency: 110.0,
                    velocity: 0.7,
                },
                Note {
                    start_tick: 16,
                    duration_ticks: 12,
                    frequency: 130.0,
                    velocity: 0.7,
                },
            ],
        )],
    }
}

#[test]
fn full_callback_graph_with_active_telemetry_allocates_nothing_and_overflows_safely() {
    // 1. Bit-identical offline render with telemetry disabled vs enabled.
    let tel_off = Arc::new(EngineTelemetry::new(4096));
    tel_off.set_enabled(false);
    let mut plain = CallbackGraph::new(None, None);
    let mut disabled_tel = CallbackGraph::new(Some(tel_off.clone()), None);
    let mut enabled_tel = CallbackGraph::new(Some(Arc::new(EngineTelemetry::new(4096))), None);
    for block in 0..64 {
        plain.run_block(block);
        disabled_tel.run_block(block);
        enabled_tel.run_block(block);
        assert_eq!(plain.music, disabled_tel.music);
        assert_eq!(plain.sfx, disabled_tel.sfx);
        assert_eq!(plain.music, enabled_tel.music);
        assert_eq!(plain.seq, enabled_tel.seq);
    }

    // 2. Active collection with tiny tap rings that overflow continuously and no consumer draining.
    let tel = Arc::new(EngineTelemetry::new(64));
    let (note_producer, mut note_consumer) = note_event_ring(16);
    let mut graph = CallbackGraph::new(Some(tel.clone()), Some(note_producer));
    graph.run_block(0); // warm-up

    ALLOCATIONS.store(0, Ordering::SeqCst);
    for block in 0..2_000 {
        graph.run_block(block);
    }
    let allocations = ALLOCATIONS.load(Ordering::SeqCst);
    assert_eq!(
        allocations, 0,
        "audio callback allocated {allocations} times with active telemetry"
    );

    // Caller-side inspection after callback loop: overflow counted, newest samples and notes retained.
    let mut master_samples = Vec::new();
    assert!(tel.taps.drain(SignalSource::MusicBus, &mut master_samples) == 64);
    assert!(master_samples.iter().any(|s| s.abs() > 0.0));
    assert!(tel.taps.lost_samples(SignalSource::MusicBus) > 100_000);
    assert!(
        tel.music_voices.read().voice_stealing_count > 0
            || tel.music_voices.read().polyphony_limit == 8
    );

    let mut events = Vec::new();
    note_consumer.drain(&mut events);
    assert!(!events.is_empty());
    assert!(note_consumer.lost_events() > 0);
    assert!(
        events
            .iter()
            .any(|e| e.kind == NoteEventKind::NoteOn || e.kind == NoteEventKind::NoteOff)
    );
}
