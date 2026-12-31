use std::sync::Arc;

use syringa_p::audio::EngineTelemetry;
use syringa_p::audio::{
    AudioBus, AudioBus as Bus, AudioEffects, DelayParameters, EffectKind, FmPatch, FmPreset,
    FmSynth, MusicInstruction, Note, Score, Sequencer, SignalSource, StereoMixer, Track, VoiceKind,
    note_event_ring, note_events_to_timeline,
};

fn small_score() -> Score {
    Score {
        tempo_bpm: 128.0,
        ticks_per_beat: 16,
        loop_ticks: 64,
        tracks: vec![
            Track::from_notes(
                0,
                FmPreset::Bass,
                &[
                    Note {
                        start_tick: 0,
                        duration_ticks: 16,
                        frequency: 110.0,
                        velocity: 0.8,
                    },
                    Note {
                        start_tick: 24,
                        duration_ticks: 16,
                        frequency: 130.0,
                        velocity: 0.7,
                    },
                ],
            ),
            Track::from_notes(
                1,
                FmPreset::Lead,
                &[Note {
                    start_tick: 0,
                    duration_ticks: 32,
                    frequency: 440.0,
                    velocity: 0.6,
                }],
            ),
        ],
    }
}

#[test]
fn fm_synth_telemetry_reports_groups_stealing_and_keeps_audio_bit_identical() {
    let tel = Arc::new(EngineTelemetry::new(32_768));
    let mut plain = FmSynth::new(2, 48_000);
    let mut tracked = FmSynth::new(2, 48_000);
    tracked.set_telemetry(VoiceKind::Music, Some(tel.clone()));

    for synth in [&mut plain, &mut tracked] {
        synth.note_on(FmPatch::bass(), 110.0, 0.9);
        synth.note_on(FmPatch::bell(), 330.0, 0.8);
        synth.note_on(FmPatch::lead(), 550.0, 0.7); // steals oldest smoothly
    }
    assert_eq!(tracked.voice_stealing_count(), 1);
    let mut a = vec![0.0; 16_384];
    let mut b = vec![0.0; 16_384];
    plain.render(&mut a);
    tracked.render(&mut b);
    assert_eq!(a, b, "telemetry changed FmSynth output samples");

    let snapshot = tel.music_voices.read();
    assert_eq!(snapshot.voice_stealing_count, 1);
    assert_eq!(snapshot.polyphony_limit, 2);
    assert_eq!(snapshot.slot_count as usize, 2);
    let mut pcm = Vec::new();
    assert!(tel.taps.drain(SignalSource::FmMusicGroup, &mut pcm) > 10_000);
    assert!(pcm.iter().any(|s| s.abs() > 0.001));

    // Master disable stops further collection without touching sound.
    tel.set_enabled(false);
    tracked.note_on(FmPatch::bell(), 440.0, 0.5);
    tracked.render(&mut a);
    let mut after = Vec::new();
    assert_eq!(tel.taps.drain(SignalSource::FmMusicGroup, &mut after), 0);
    tel.set_enabled(true);
}

#[test]
fn stereo_mixer_and_effects_taps_cover_buses_sends_returns_and_bypass_without_sound_change() {
    let tel = Arc::new(EngineTelemetry::new(65_536));
    let mut plain_fx = AudioEffects::new(48_000);
    let mut tracked_fx = AudioEffects::new(48_000);
    tracked_fx.set_telemetry(Some(tel.clone()));
    for fx in [&mut plain_fx, &mut tracked_fx] {
        fx.set_send(AudioBus::Music, EffectKind::Delay, 0.4);
        fx.set_send(AudioBus::Music, EffectKind::Reverb, 0.3);
        fx.set_send(AudioBus::Music, EffectKind::Distortion, 0.25);
        fx.set_delay_parameters(
            AudioBus::Music,
            DelayParameters {
                time_seconds: 0.05,
                feedback: 0.2,
                mix: 0.6,
            },
        );
        fx.set_bypass(AudioBus::Music, EffectKind::Distortion, false);
    }
    let mut signal: Vec<f32> = (0..4096).map(|i| 0.2 * (i as f32 * 0.13).sin()).collect();
    let mut plain_out = signal.clone();
    let mut tracked_out = signal.clone();
    plain_fx.process_bus(AudioBus::Music, &mut plain_out, 2);
    tracked_fx.process_bus(AudioBus::Music, &mut tracked_out, 2);
    assert_eq!(
        plain_out, tracked_out,
        "effects telemetry altered processed audio"
    );

    for source in [
        SignalSource::EffectsInput,
        SignalSource::DistortionSend,
        SignalSource::DelaySend,
        SignalSource::ReverbSend,
        SignalSource::EffectOutput,
    ] {
        let mut drained = Vec::new();
        assert!(
            tel.taps.drain(source, &mut drained) >= 4096,
            "empty tap {source:?}"
        );
    }
    let fx_snapshot = tel.effects.read();
    assert_eq!(fx_snapshot.music_sends.delay, 0.4);
    assert_eq!(fx_snapshot.music_sends.reverb, 0.3);

    // StereoMixer bus taps independently.
    let mix_tel = Arc::new(EngineTelemetry::new(65_536));
    let mut mixer_plain = StereoMixer::new(4, 16);
    let mut mixer_tracked = StereoMixer::new(4, 16);
    mixer_tracked.set_telemetry(Some(mix_tel.clone()));
    for mixer in [&mut mixer_plain, &mut mixer_tracked] {
        mixer.start_voice(syringa_p::audio::VoiceSpec::new(
            VoiceKind::Music,
            220.0,
            0.5,
            -0.3,
        ));
        mixer.start_voice(syringa_p::audio::VoiceSpec::new(
            VoiceKind::Sfx,
            880.0,
            0.4,
            0.4,
        ));
    }
    let mut mp = vec![0.0; 2048];
    let mut ms = vec![0.0; 2048];
    let mut tp = vec![0.0; 2048];
    let mut ts = vec![0.0; 2048];
    mixer_plain.mix_buses(&mut mp, &mut ms, 2, 48_000);
    mixer_tracked.mix_buses(&mut tp, &mut ts, 2, 48_000);
    assert_eq!(mp, tp);
    assert_eq!(ms, ts);
    let mut music_tap = Vec::new();
    let mut sfx_tap = Vec::new();
    assert!(mix_tel.taps.drain(SignalSource::MusicBus, &mut music_tap) >= 2048);
    assert!(mix_tel.taps.drain(SignalSource::SfxBus, &mut sfx_tap) >= 2048);
    assert!(music_tap.iter().any(|v| v.abs() > 0.0));
    assert!(sfx_tap.iter().any(|v| v.abs() > 0.0));
    let _ = &mut signal;
}

#[test]
fn sequencer_telemetry_publishes_position_events_timeline_and_cue_ids() {
    let tel = Arc::new(EngineTelemetry::new(65_536));
    let (event_producer, mut event_consumer) = note_event_ring(1024);
    let mut plain = Sequencer::new(small_score(), 8, 48_000).unwrap();
    let mut tracked = Sequencer::new(small_score(), 8, 48_000).unwrap();
    tracked.set_telemetry(Some(tel.clone()));
    tracked.set_note_event_tap(event_producer);
    tracked.set_cue_ids(Some(3), Some(5));

    let mut plain_out = vec![0.0_f32; 96_000];
    let mut tracked_out = vec![0.0_f32; 96_000];
    for chunk in plain_out.chunks_mut(733) {
        plain.render(chunk);
    }
    for chunk in tracked_out.chunks_mut(733) {
        tracked.render(chunk);
    }
    assert_eq!(
        plain_out, tracked_out,
        "sequencer telemetry changed audio samples"
    );

    let snap = tel.sequencer.read();
    assert_eq!(snap.active_tracks, 2);
    assert_eq!(snap.loop_count, plain.loop_count());
    assert_eq!(snap.total_samples, 96_000);
    assert_eq!(snap.current_cue, Some(3));
    assert_eq!(snap.pending_cue, Some(5));
    tel.sequencer.set_cue_ids(Some(3), Some(7));
    assert_eq!(tel.sequencer.read().pending_cue, Some(7));
    assert!(snap.last_note_serial > 0);

    let mut events = Vec::new();
    assert!(event_consumer.drain(&mut events) >= 6);
    assert!(
        events
            .iter()
            .any(|e| e.kind == syringa_p::audio::NoteEventKind::NoteOn)
    );
    assert!(
        events
            .iter()
            .any(|e| e.kind == syringa_p::audio::NoteEventKind::NoteOff)
    );
    let timeline = note_events_to_timeline(&events, 4, 48_000);
    assert!(timeline.lanes.len() >= 2);
    assert!(timeline.events.len() >= 3);

    let mut seq_pcm = Vec::new();
    assert!(tel.taps.drain(SignalSource::SequencerOutput, &mut seq_pcm) > 50_000);
    let _ = Bus::Music;
    let _ = MusicInstruction::End;
}
