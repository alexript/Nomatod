//! Lock-free PCM buffering, consumption, and short gain ramps shared by native output and tests.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use ringbuf::HeapCons;
use ringbuf::traits::{Consumer, Observer};

#[derive(Debug)]
pub struct PcmStreamControl {
    capacity_samples: usize,
    channels: usize,
    resume_threshold_samples: usize,
    streaming: AtomicBool,
    rebuffer_count: AtomicU64,
}

impl PcmStreamControl {
    pub fn new(capacity_samples: usize, channels: usize, prebuffer_samples: usize) -> Self {
        let channels = channels.max(1);
        let resume_threshold_samples =
            prebuffer_samples.min(capacity_samples / 3) / channels * channels;
        Self {
            capacity_samples,
            channels,
            resume_threshold_samples,
            streaming: AtomicBool::new(false),
            rebuffer_count: AtomicU64::new(0),
        }
    }

    pub fn capacity_samples(&self) -> usize {
        self.capacity_samples
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn resume_threshold_samples(&self) -> usize {
        self.resume_threshold_samples
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming.load(Ordering::Acquire)
    }

    pub fn rebuffer_count(&self) -> u64 {
        self.rebuffer_count.load(Ordering::Relaxed)
    }

    /// Returns true when the callback may consume PCM, starting streaming once the threshold is met.
    pub fn before_consume(&self, occupied_samples: usize) -> bool {
        if self.is_streaming() {
            return true;
        }
        if occupied_samples < self.resume_threshold_samples {
            return false;
        }
        self.streaming
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            || self.is_streaming()
    }

    /// Enters buffering after a real streaming underrun without discarding queued samples.
    pub fn on_underrun(&self) {
        if self.streaming.swap(false, Ordering::AcqRel) {
            self.rebuffer_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Requests a fade-in on the next callback while preserving the PCM ring contents.
    pub fn request_resume_fade(&self) {
        self.streaming.store(false, Ordering::Release);
    }

    pub fn consume(&self, consumer: &mut HeapCons<f32>, output: &mut [f32]) -> PcmConsumeOutcome {
        let was_streaming = self.is_streaming();
        if !self.before_consume(consumer.occupied_len()) {
            output.fill(0.0);
            return PcmConsumeOutcome::default();
        }
        let started_streaming = !was_streaming && self.is_streaming();
        let read_samples = drain_pcm(consumer, output);
        let underrun_samples = output.len() - read_samples;
        let rebuffered = underrun_samples > 0;
        if rebuffered {
            self.on_underrun();
        }
        PcmConsumeOutcome {
            attempted: true,
            started_streaming,
            read_samples,
            underrun_samples,
            rebuffered,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PcmConsumeOutcome {
    pub attempted: bool,
    pub started_streaming: bool,
    pub read_samples: usize,
    pub underrun_samples: usize,
    pub rebuffered: bool,
}

/// Reads available PCM and zero-fills only the missing tail, returning the number read.
pub fn drain_pcm(consumer: &mut HeapCons<f32>, output: &mut [f32]) -> usize {
    let read = consumer.pop_slice(output);
    output[read..].fill(0.0);
    read
}

/// Allocation-free per-stream gain state for five ms fade-in and three ms underrun fade-out.
#[derive(Debug, Clone, Copy)]
pub struct PcmFade {
    gain: f32,
    fade_in_step: f32,
    fade_out_frames: usize,
}

impl PcmFade {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        Self {
            gain: 0.0,
            fade_in_step: 1.0 / (sample_rate as f32 * 0.005).max(1.0),
            fade_out_frames: (sample_rate as usize * 3 / 1_000).max(1),
        }
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn apply(&mut self, output: &mut [f32], channels: usize, outcome: PcmConsumeOutcome) {
        if !outcome.attempted {
            self.gain = 0.0;
            return;
        }
        if outcome.started_streaming {
            self.gain = 0.0;
        }
        let channels = channels.max(1);
        let valid_frames = outcome.read_samples / channels;
        if self.gain < 1.0 {
            for frame in 0..valid_frames {
                let gain = self.gain;
                for channel in 0..channels {
                    output[frame * channels + channel] *= gain;
                }
                self.gain = (self.gain + self.fade_in_step).min(1.0);
            }
        }
        if outcome.rebuffered {
            let fade_frames = valid_frames.min(self.fade_out_frames);
            for offset in 0..fade_frames {
                let frame = valid_frames - fade_frames + offset;
                let gain = if fade_frames == 1 {
                    0.0
                } else {
                    1.0 - offset as f32 / (fade_frames - 1) as f32
                };
                for channel in 0..channels {
                    output[frame * channels + channel] *= gain;
                }
            }
            self.gain = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use ringbuf::HeapRb;
    use ringbuf::traits::{Observer, Producer, Split};

    use super::*;

    fn fill_to_target(
        producer: &mut ringbuf::HeapProd<f32>,
        target_samples: usize,
        next_sample: &mut usize,
        scratch: &mut Vec<f32>,
    ) -> usize {
        let count = target_samples
            .saturating_sub(producer.occupied_len())
            .min(producer.vacant_len());
        scratch.clear();
        scratch.extend((0..count).map(|_| {
            let sample = *next_sample as f32;
            *next_sample += 1;
            sample
        }));
        assert_eq!(producer.push_slice(scratch), count);
        count
    }

    fn assert_consumed_sequence(output: &[f32], outcome: PcmConsumeOutcome, expected: &mut usize) {
        for sample in &output[..outcome.read_samples] {
            assert_eq!(*sample, *expected as f32);
            *expected += 1;
        }
        assert!(
            output[outcome.read_samples..]
                .iter()
                .all(|sample| *sample == 0.0)
        );
    }

    #[test]
    fn buffering_holds_samples_until_the_resume_threshold() {
        let control = PcmStreamControl::new(24, 2, 8);
        let ring = HeapRb::new(24);
        let (mut producer, mut consumer) = ring.split();
        assert_eq!(producer.push_slice(&[1.0, 2.0, 3.0, 4.0]), 4);
        let mut output = [9.0; 4];
        let held = control.consume(&mut consumer, &mut output);
        assert_eq!(held, PcmConsumeOutcome::default());
        assert_eq!(output, [0.0; 4]);
        assert_eq!(consumer.occupied_len(), 4);
        assert_eq!(control.rebuffer_count(), 0);

        assert_eq!(producer.push_slice(&[5.0, 6.0, 7.0, 8.0]), 4);
        let mut output = [0.0; 8];
        let started = control.consume(&mut consumer, &mut output);
        assert!(started.started_streaming);
        assert_eq!(started.read_samples, 8);
        assert_eq!(output, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        assert!(control.is_streaming());
    }

    #[test]
    fn watermark_pump_with_short_stalls_has_no_underruns_or_sample_reordering() {
        let control = PcmStreamControl::new(28_800, 2, 14_400);
        let ring = HeapRb::new(28_800);
        let (mut producer, mut consumer) = ring.split();
        let stalls = [
            (1_000, 1_030),
            (2_000, 2_050),
            (3_000, 3_080),
            (4_000, 4_100),
            (5_000, 5_120),
        ];
        let cadence = [16, 17, 17];
        let mut next_pump_ms = 0;
        let mut pump_count = 0;
        let mut next_sample = 1;
        let mut expected_sample = 1;
        let mut scratch = Vec::with_capacity(19_200);
        let mut output = [0.0; 960];
        let mut queue_full_errors = 0;

        for time_ms in 0..10_000 {
            let stalled = stalls
                .iter()
                .any(|(start, end)| time_ms >= *start && time_ms < *end);
            if time_ms >= next_pump_ms && !stalled {
                let vacant_before = producer.vacant_len();
                let pushed = fill_to_target(&mut producer, 19_200, &mut next_sample, &mut scratch);
                if pushed > vacant_before {
                    queue_full_errors += 1;
                }
                next_pump_ms = time_ms + cadence[pump_count % cadence.len()];
                pump_count += 1;
            }
            if time_ms > 0 && time_ms % 10 == 0 {
                let outcome = control.consume(&mut consumer, &mut output);
                assert_eq!(outcome.underrun_samples, 0, "underrun at {time_ms} ms");
                assert_consumed_sequence(&output, outcome, &mut expected_sample);
            }
        }

        assert_eq!(queue_full_errors, 0);
        assert_eq!(control.rebuffer_count(), 0);
        assert!(expected_sample > 900_000);
        assert_eq!(next_sample, expected_sample + producer.occupied_len());
    }

    #[test]
    fn long_stall_rebuffers_once_and_resumes_at_the_exact_next_sample() {
        let control = PcmStreamControl::new(28_800, 2, 14_400);
        let ring = HeapRb::new(28_800);
        let (mut producer, mut consumer) = ring.split();
        let mut next_pump_ms = 0;
        let mut pump_count = 0;
        let mut next_sample = 1;
        let mut expected_sample = 1;
        let mut scratch = Vec::with_capacity(19_200);
        let mut output = [0.0; 960];
        let mut underrun_samples = 0;
        let mut underrun_chunks = 0;
        let clear_pcm_count = 0;
        let mut queue_full_errors = 0;

        for time_ms in 0..1_000 {
            let stalled = (100..550).contains(&time_ms);
            if time_ms >= next_pump_ms && !stalled {
                let vacant_before = producer.vacant_len();
                let pushed = fill_to_target(&mut producer, 19_200, &mut next_sample, &mut scratch);
                if pushed > vacant_before {
                    queue_full_errors += 1;
                }
                next_pump_ms = time_ms + [16, 17, 17][pump_count % 3];
                pump_count += 1;
            }
            if time_ms > 0 && time_ms % 10 == 0 {
                let outcome = control.consume(&mut consumer, &mut output);
                underrun_samples += outcome.underrun_samples;
                underrun_chunks += usize::from(outcome.rebuffered);
                assert_consumed_sequence(&output, outcome, &mut expected_sample);
            }
        }

        assert_eq!(underrun_chunks, 1);
        assert_eq!(control.rebuffer_count(), 1);
        assert_eq!(underrun_samples, 960);
        assert_eq!(clear_pcm_count, 0);
        assert_eq!(queue_full_errors, 0);
        assert!(control.is_streaming());
        assert!(expected_sample > 50_000);
        assert_eq!(next_sample, expected_sample + producer.occupied_len());
    }

    #[test]
    fn resume_gate_preserves_the_next_samples_and_does_not_count_rebuffering() {
        let control = PcmStreamControl::new(16, 2, 4);
        let ring = HeapRb::new(16);
        let (mut producer, mut consumer) = ring.split();
        producer.push_slice(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let mut output = [0.0; 4];
        let first = control.consume(&mut consumer, &mut output);
        assert_eq!(first.read_samples, 4);
        assert_eq!(output, [1.0, 2.0, 3.0, 4.0]);

        control.request_resume_fade();
        assert_eq!(consumer.occupied_len(), 4);
        assert_eq!(control.rebuffer_count(), 0);
        let resumed = control.consume(&mut consumer, &mut output);
        assert!(resumed.started_streaming);
        assert_eq!(resumed.underrun_samples, 0);
        assert_eq!(output, [5.0, 6.0, 7.0, 8.0]);
        assert_eq!(control.rebuffer_count(), 0);
    }

    #[test]
    fn fade_in_and_underrun_fade_out_bound_sample_discontinuities() {
        let mut fade = PcmFade::new(48_000);
        let mut output = vec![1.0; 960];
        fade.apply(
            &mut output,
            2,
            PcmConsumeOutcome {
                attempted: true,
                started_streaming: true,
                read_samples: 960,
                underrun_samples: 0,
                rebuffered: false,
            },
        );
        assert_eq!(fade.gain(), 1.0);
        let max_delta = output
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_delta <= 1.0 / 240.0 + f32::EPSILON);

        let mut output = vec![1.0; 960];
        output[480..].fill(0.0);
        fade.apply(
            &mut output,
            2,
            PcmConsumeOutcome {
                attempted: true,
                started_streaming: false,
                read_samples: 480,
                underrun_samples: 480,
                rebuffered: true,
            },
        );
        assert_eq!(fade.gain(), 0.0);
        assert_eq!(&output[478..480], &[0.0, 0.0]);
        let max_delta = output
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_delta <= 1.0 / 143.0 + 1.0e-6);
    }
}
