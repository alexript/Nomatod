use std::time::Duration;

use ringbuf::traits::{Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use syringa_p::audio::pcm_stream::{PcmFade, PcmStreamControl};
use syringa_p::time::FixedClock;

use crate::application_audio::plan_watermark_pump_frames;
use crate::campaign_music::MusicCue;
use crate::music_director::MusicDirector;

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: usize = 2;
const PCM_CAPACITY: usize = 131_072;
const PREBUFFER_SAMPLES: usize = 38_400;
const TARGET_SAMPLES: usize = 48_000;
const MAX_PUMP_FRAMES: usize = 2_400;
const CALLBACK_SAMPLES: usize = 960;

struct PumpModel {
    director: MusicDirector,
    reference: MusicDirector,
    producer: HeapProd<f32>,
    consumer: HeapCons<f32>,
    control: PcmStreamControl,
    fade: PcmFade,
    mono: Vec<f32>,
    interleaved: Vec<f32>,
    output: Vec<f32>,
    expected: Vec<f32>,
    last_left: Option<f32>,
}

#[derive(Default)]
struct ModelStats {
    underrun_samples: usize,
    underrun_chunks: usize,
    queue_full_errors: usize,
    dropped_lag_frames: usize,
    played_samples: usize,
    max_abs_diff: f32,
    max_left_step: f32,
}

impl PumpModel {
    fn new() -> Self {
        let ring = HeapRb::new(PCM_CAPACITY);
        let (producer, consumer) = ring.split();
        Self {
            director: MusicDirector::new(MusicCue::Level(1), SAMPLE_RATE).unwrap(),
            reference: MusicDirector::new(MusicCue::Level(1), SAMPLE_RATE).unwrap(),
            producer,
            consumer,
            control: PcmStreamControl::new(PCM_CAPACITY, CHANNELS, PREBUFFER_SAMPLES),
            fade: PcmFade::new(SAMPLE_RATE),
            mono: vec![0.0; MAX_PUMP_FRAMES],
            interleaved: vec![0.0; MAX_PUMP_FRAMES * CHANNELS],
            output: vec![0.0; CALLBACK_SAMPLES],
            expected: vec![0.0; CALLBACK_SAMPLES],
            last_left: None,
        }
    }

    fn pump(&mut self, stats: &mut ModelStats) {
        let frames = plan_watermark_pump_frames(
            self.producer.occupied_len(),
            TARGET_SAMPLES,
            MAX_PUMP_FRAMES,
            CHANNELS,
        )
        .min(self.producer.vacant_len() / CHANNELS);
        if frames == 0 {
            return;
        }
        self.director.render(&mut self.mono[..frames]);
        for (frame, sample) in self.interleaved[..frames * CHANNELS]
            .chunks_exact_mut(CHANNELS)
            .zip(&self.mono[..frames])
        {
            frame.fill(*sample);
        }
        if self
            .producer
            .push_slice(&self.interleaved[..frames * CHANNELS])
            != frames * CHANNELS
        {
            stats.queue_full_errors += 1;
        }
    }

    fn consume(&mut self, stats: &mut ModelStats) {
        let outcome = self.control.consume(&mut self.consumer, &mut self.output);
        stats.underrun_samples += outcome.underrun_samples;
        stats.underrun_chunks += usize::from(outcome.rebuffered);
        stats.played_samples += outcome.read_samples;
        let read_frames = outcome.read_samples / CHANNELS;
        self.reference.render(&mut self.expected[..read_frames]);
        for (frame, expected) in self.output[..outcome.read_samples]
            .chunks_exact(CHANNELS)
            .zip(&self.expected[..read_frames])
        {
            for actual in frame {
                stats.max_abs_diff = stats.max_abs_diff.max((actual - expected).abs());
            }
        }
        self.fade.apply(&mut self.output, CHANNELS, outcome);
        for frame in self.output.chunks_exact(CHANNELS) {
            if let Some(previous) = self.last_left {
                stats.max_left_step = stats.max_left_step.max((frame[0] - previous).abs());
            }
            self.last_left = Some(frame[0]);
        }
    }
}

#[derive(Clone, Copy)]
enum Cadence {
    Steady60,
    Changing,
    JitterAndStalls,
}

fn run_short_scenario(name: &str, cadence: Cadence) -> ModelStats {
    let mut model = PumpModel::new();
    let mut stats = ModelStats::default();
    let mut clock = FixedClock::new(Default::default()).unwrap();
    let mut now_us = 0;
    let mut next_callback_us = 10_000;
    let mut next_stall_us = 2_000_000;
    let mut stall_index = 0;
    let mut frame = 0;
    let jitter = [-5_000, 5_000, -2_000, 3_000, 0];

    while now_us < 20_000_000 {
        let mut frame_us = match cadence {
            Cadence::Steady60 => 16_667,
            Cadence::Changing => match now_us / 5_000_000 {
                0 | 3 => 16_667,
                1 => 33_333,
                _ => 6_944,
            },
            Cadence::JitterAndStalls => (16_667 + jitter[frame % jitter.len()]).max(1) as u64,
        };
        if matches!(cadence, Cadence::JitterAndStalls) && now_us >= next_stall_us {
            frame_us = [40_000, 60_000, 80_000, 100_000, 120_000][stall_index % 5];
            stall_index += 1;
            next_stall_us = now_us + 2_000_000;
        }
        let timing = clock.advance(Duration::from_micros(frame_us));
        stats.dropped_lag_frames += usize::from(timing.dropped_lag);
        now_us += frame_us;
        while next_callback_us <= now_us {
            model.consume(&mut stats);
            next_callback_us += 10_000;
        }
        for _ in 0..timing.updates {
            model.pump(&mut stats);
        }
        frame += 1;
    }

    println!(
        "continuity {name}: played={} diff={} underrun={} rebuffer={} queue_full={} dropped_lag={}",
        stats.played_samples,
        stats.max_abs_diff,
        stats.underrun_samples,
        model.control.rebuffer_count(),
        stats.queue_full_errors,
        stats.dropped_lag_frames
    );
    assert_eq!(stats.underrun_samples, 0, "{name}");
    assert_eq!(stats.underrun_chunks, 0, "{name}");
    assert_eq!(stats.queue_full_errors, 0, "{name}");
    assert_eq!(model.control.rebuffer_count(), 0, "{name}");
    assert!(stats.max_abs_diff < 1.0e-4, "{name}");
    assert!(stats.played_samples > 1_000_000, "{name}");
    stats
}

#[test]
fn watermark_continuity_survives_frame_rates_jitter_and_short_stalls() {
    run_short_scenario("steady 60 FPS", Cadence::Steady60);
    run_short_scenario("60 -> 30 -> 144 -> 60 FPS", Cadence::Changing);
    let stats = run_short_scenario("jitter and 40-120 ms stalls", Cadence::JitterAndStalls);
    assert!(stats.dropped_lag_frames > 0);
}

#[test]
fn long_stall_rebuffers_once_without_repeats_or_fade_clicks() {
    let mut model = PumpModel::new();
    let mut stats = ModelStats::default();
    let mut clock = FixedClock::new(Default::default()).unwrap();
    let mut now_us = 0;
    let mut next_callback_us = 10_000;
    let mut stalled = false;

    while now_us < 3_000_000 {
        let frame_us = if !stalled && now_us >= 500_000 {
            stalled = true;
            650_000
        } else {
            16_667
        };
        let timing = clock.advance(Duration::from_micros(frame_us));
        stats.dropped_lag_frames += usize::from(timing.dropped_lag);
        now_us += frame_us;
        while next_callback_us <= now_us {
            model.consume(&mut stats);
            next_callback_us += 10_000;
        }
        for _ in 0..timing.updates {
            model.pump(&mut stats);
        }
    }

    assert_eq!(stats.underrun_chunks, 1);
    assert_eq!(model.control.rebuffer_count(), 1);
    assert!(stats.underrun_samples > 0);
    assert_eq!(stats.queue_full_errors, 0);
    assert!(stats.max_abs_diff < 1.0e-4);
    assert!(
        stats.max_left_step < 0.35,
        "max step {}",
        stats.max_left_step
    );
    assert!(stats.dropped_lag_frames > 0);
    assert!(model.control.is_streaming());
    println!(
        "long stall: underrun={} rebuffer={} diff={} max_step={} dropped_lag={}",
        stats.underrun_samples,
        model.control.rebuffer_count(),
        stats.max_abs_diff,
        stats.max_left_step,
        stats.dropped_lag_frames
    );
}

#[test]
fn pause_resume_model_preserves_the_exact_next_music_sample() {
    let mut model = PumpModel::new();
    let mut stats = ModelStats::default();
    for _ in 0..10 {
        model.pump(&mut stats);
    }
    assert_eq!(model.producer.occupied_len(), TARGET_SAMPLES);
    model.consume(&mut stats);
    model.control.request_resume_fade();
    let paused_occupied = model.consumer.occupied_len();
    assert!(paused_occupied > 0);

    model.control.request_resume_fade();
    assert_eq!(model.consumer.occupied_len(), paused_occupied);
    model.consume(&mut stats);

    assert_eq!(stats.queue_full_errors, 0);
    assert_eq!(stats.underrun_samples, 0);
    assert_eq!(stats.max_abs_diff, 0.0);
    assert_eq!(model.control.rebuffer_count(), 0);
    assert_eq!(stats.played_samples, CALLBACK_SAMPLES * 2);
}
