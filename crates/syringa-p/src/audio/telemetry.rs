//! Lock-free signal taps and sample-free instrument state snapshots.
//!
//! PCM taps store each sample with its monotonic sequence tag in one `AtomicU64` word:
//! producers overwrite the oldest slot unconditionally (`drop-oldest` semantics) with
//! a single atomic store after data write and a Release publish of the write cursor.
//! There are no mutexes and no allocations on the producer side. Consumers read with
//! Acquire ordering, detect slots overwritten before they read them, and count losses.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use super::{
    AudioBus, AudioEffects, DelayParameters, DistortionParameters, EffectKind, EffectSends,
    ReverbParameters, VoiceKind,
};

/// Maximum FM/mixer voice slots carried by `VoiceSnapshot` without heap allocation.
pub const MAX_SNAPSHOT_VOICES: usize = 32;

/// Identification of signal collection points across the whole audio chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalSource {
    Master,
    MusicBus,
    SfxBus,
    FmMusicGroup,
    FmSfxGroup,
    EffectsInput,
    EffectsSends,
    DelaySend,
    DelayReturn,
    ReverbSend,
    ReverbReturn,
    DistortionSend,
    DistortionReturn,
    EffectOutput,
    SequencerOutput,
}

impl SignalSource {
    pub const ALL: [Self; 15] = [
        Self::Master,
        Self::MusicBus,
        Self::SfxBus,
        Self::FmMusicGroup,
        Self::FmSfxGroup,
        Self::EffectsInput,
        Self::EffectsSends,
        Self::DelaySend,
        Self::DelayReturn,
        Self::ReverbSend,
        Self::ReverbReturn,
        Self::DistortionSend,
        Self::DistortionReturn,
        Self::EffectOutput,
        Self::SequencerOutput,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Master => 0,
            Self::MusicBus => 1,
            Self::SfxBus => 2,
            Self::FmMusicGroup => 3,
            Self::FmSfxGroup => 4,
            Self::EffectsInput => 5,
            Self::EffectsSends => 6,
            Self::DelaySend => 7,
            Self::DelayReturn => 8,
            Self::ReverbSend => 9,
            Self::ReverbReturn => 10,
            Self::DistortionSend => 11,
            Self::DistortionReturn => 12,
            Self::EffectOutput => 13,
            Self::SequencerOutput => 14,
        }
    }
}

#[derive(Debug)]
struct PcmTapInner {
    slots: Box<[AtomicU64]>,
    mask: usize,
    write_seq: AtomicU64,
    next_seq: AtomicU64,
    enabled: AtomicBool,
    lost_samples: AtomicU64,
    overflow_events: AtomicU64,
}

impl PcmTapInner {
    fn load_slot(&self, seq: u64) -> Option<f32> {
        let raw = self.slots[(seq as usize) & self.mask].load(Ordering::Acquire);
        let expected_tag = seq.wrapping_add(1) as u32;
        let tag = (raw >> 32) as u32;
        if tag == expected_tag {
            Some(f32::from_bits(raw as u32))
        } else {
            None
        }
    }
}

/// Single-producer handle (intentionally not `Clone`). Pushes never allocate or block.
#[derive(Debug)]
pub struct SignalTapProducer {
    inner: Arc<PcmTapInner>,
}

impl SignalTapProducer {
    /// Pushes one sample, overwriting the oldest ring slot if full (`drop-oldest`).
    pub fn push_sample(&self, sample: f32) {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return;
        }
        self.store_unconditional(sample);
    }

    fn store_unconditional(&self, sample: f32) {
        let seq = self.inner.write_seq.load(Ordering::Relaxed);
        let tag = seq.wrapping_add(1) as u32;
        let word = ((tag as u64) << 32) | u64::from(sample.to_bits());
        let slot = (seq as usize) & self.inner.mask;
        self.inner.slots[slot].store(word, Ordering::Relaxed);
        self.inner
            .write_seq
            .store(seq.wrapping_add(1), Ordering::Release);
    }

    /// Pushes a mono or pre-interleaved PCM slice. When full, oldest samples are dropped.
    pub fn push_pcm(&self, samples: &[f32]) {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return;
        }
        for &sample in samples {
            self.store_unconditional(sample);
        }
    }

    /// Pushes a scaled PCM block (useful for pre-gain effect send levels) without allocation.
    pub fn push_scaled(&self, samples: &[f32], gain: f32) {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return;
        }
        for &sample in samples {
            self.store_unconditional(sample * gain);
        }
    }

    /// Pushes left and right channel buffers interleaved without heap allocation.
    pub fn push_stereo_block(&self, left: &[f32], right: &[f32]) {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return;
        }
        let count = left.len().min(right.len());
        for index in 0..count {
            self.store_unconditional(left[index]);
            self.store_unconditional(right[index]);
        }
    }

    /// Sets whether pushes are captured for this source.
    pub fn set_enabled(&self, enabled: bool) {
        self.inner.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.inner.enabled.load(Ordering::Relaxed)
    }

    /// Total samples ever pushed while enabled.
    pub fn pushed_samples(&self) -> u64 {
        self.inner.write_seq.load(Ordering::Acquire)
    }
}

/// Consumer handle reading from a `SignalTapProducer` channel. Tracks loss counters.
#[derive(Debug)]
pub struct SignalTapConsumer {
    inner: Arc<PcmTapInner>,
}

impl SignalTapConsumer {
    /// Drains available samples into `out`. Returns number of appended samples.
    ///
    /// Samples overwritten before they could be read are counted in `lost_samples`
    /// (and each episode of cursor overflow increments `overflow_events`).
    pub fn drain(&self, out: &mut Vec<f32>) -> usize {
        let latest = self.inner.write_seq.load(Ordering::Acquire);
        let mut cursor = self.inner.next_seq.load(Ordering::Relaxed);
        let capacity = (self.inner.mask + 1) as u64;
        if latest < cursor {
            cursor = latest;
        }
        if latest.saturating_sub(cursor) > capacity {
            let target = latest - capacity;
            let skipped = target - cursor;
            self.inner
                .lost_samples
                .fetch_add(skipped, Ordering::Relaxed);
            self.inner.overflow_events.fetch_add(1, Ordering::Relaxed);
            cursor = target;
        }
        let start_len = out.len();
        while cursor < latest {
            match self.inner.load_slot(cursor) {
                Some(sample) => out.push(sample),
                None => {
                    self.inner.lost_samples.fetch_add(1, Ordering::Relaxed);
                    self.inner.overflow_events.fetch_add(1, Ordering::Relaxed);
                }
            }
            cursor += 1;
        }
        self.inner.next_seq.store(cursor, Ordering::Relaxed);
        out.len() - start_len
    }

    /// Returns samples lost to drop-oldest overwrite or concurrent overwrite before read.
    pub fn lost_samples(&self) -> u64 {
        self.inner.lost_samples.load(Ordering::Relaxed)
    }

    pub fn overflow_events(&self) -> u64 {
        self.inner.overflow_events.load(Ordering::Relaxed)
    }

    pub fn pending_samples(&self) -> usize {
        let latest = self.inner.write_seq.load(Ordering::Acquire);
        latest
            .saturating_sub(self.inner.next_seq.load(Ordering::Relaxed))
            .min(self.inner.mask as u64 + 1) as usize
    }
}

/// Creates an independent lock-free `drop-oldest` PCM tap channel.
pub fn signal_tap_channel(capacity_samples: usize) -> (SignalTapProducer, SignalTapConsumer) {
    let capacity = capacity_samples.max(16).next_power_of_two();
    let slots = (0..capacity)
        .map(|_| AtomicU64::new(0))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let inner = Arc::new(PcmTapInner {
        slots,
        mask: capacity - 1,
        write_seq: AtomicU64::new(0),
        next_seq: AtomicU64::new(0),
        enabled: AtomicBool::new(true),
        lost_samples: AtomicU64::new(0),
        overflow_events: AtomicU64::new(0),
    });
    let producer = SignalTapProducer {
        inner: inner.clone(),
    };
    let consumer = SignalTapConsumer { inner };
    (producer, consumer)
}

/// Preallocated multi-source tap hub covering every source in `SignalSource::ALL`.
#[derive(Debug)]
pub struct SignalTapHub {
    producers: Vec<SignalTapProducer>,
    consumers: Vec<SignalTapConsumer>,
}

impl SignalTapHub {
    pub fn new(capacity_per_source: usize) -> Self {
        let channels: Vec<(SignalTapProducer, SignalTapConsumer)> = (0..SignalSource::ALL.len())
            .map(|_| signal_tap_channel(capacity_per_source))
            .collect();
        let producers = channels
            .iter()
            .map(|(producer, _)| SignalTapProducer {
                inner: producer.inner.clone(),
            })
            .collect();
        let consumers = channels.into_iter().map(|(_, consumer)| consumer).collect();
        Self {
            producers,
            consumers,
        }
    }

    pub fn producer(&self, source: SignalSource) -> &SignalTapProducer {
        &self.producers[source.index()]
    }

    /// Offline-friendly entry point: pushes a PCM block into a source tap.
    pub fn push_pcm(&self, source: SignalSource, samples: &[f32]) {
        self.producer(source).push_pcm(samples);
    }

    pub fn push_stereo_block(&self, source: SignalSource, left: &[f32], right: &[f32]) {
        self.producer(source).push_stereo_block(left, right);
    }

    /// Drains into caller storage on the consumer thread (callback never calls this).
    pub fn drain(&self, source: SignalSource, out: &mut Vec<f32>) -> usize {
        self.consumers[source.index()].drain(out)
    }

    pub fn set_source_enabled(&self, source: SignalSource, enabled: bool) {
        self.producer(source).set_enabled(enabled);
    }

    pub fn set_all_enabled(&self, enabled: bool) {
        for producer in &self.producers {
            producer.set_enabled(enabled);
        }
    }

    pub fn lost_samples(&self, source: SignalSource) -> u64 {
        self.consumers[source.index()].lost_samples()
    }
}

/// Per-voice status without samples. Packed into one `AtomicU32` in stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSlotSnapshot {
    pub kind: VoiceKind,
    pub active: bool,
    pub releasing: bool,
    pub age: u32,
    pub priority: u8,
}

impl VoiceSlotSnapshot {
    pub const EMPTY: Self = Self {
        kind: VoiceKind::Music,
        active: false,
        releasing: false,
        age: 0,
        priority: 0,
    };

    fn pack(self) -> u32 {
        let age = self.age.min(0xFFFF);
        age | ((self.active as u32) << 16)
            | ((self.releasing as u32) << 17)
            | ((u32::from(self.kind == VoiceKind::Sfx)) << 18)
            | (u32::from(self.priority) << 19)
    }

    fn unpack(word: u32) -> Self {
        Self {
            age: word & 0xFFFF,
            active: (word & (1 << 16)) != 0,
            releasing: (word & (1 << 17)) != 0,
            kind: if word & (1 << 18) != 0 {
                VoiceKind::Sfx
            } else {
                VoiceKind::Music
            },
            priority: (word >> 19) as u8,
        }
    }
}

/// Snapshot of FM/synth voice pool, polyphony limit, and stealing counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceSnapshot {
    pub kind: VoiceKind,
    pub active_voices: u32,
    pub polyphony_limit: u32,
    pub voice_stealing_count: u64,
    pub slot_count: u8,
    pub slots: [VoiceSlotSnapshot; MAX_SNAPSHOT_VOICES],
}

impl Default for VoiceSnapshot {
    fn default() -> Self {
        Self {
            kind: VoiceKind::Music,
            active_voices: 0,
            polyphony_limit: 0,
            voice_stealing_count: 0,
            slot_count: 0,
            slots: [VoiceSlotSnapshot::EMPTY; MAX_SNAPSHOT_VOICES],
        }
    }
}

/// Snapshot of sequencer position, tracks, loop/form state, and pending cue/section.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SequencerSnapshot {
    pub active_tracks: u32,
    pub track_mask: u64,
    pub tick: u32,
    pub sample_position: u64,
    pub total_samples: u64,
    pub loop_count: u64,
    pub form_loop_count: u64,
    pub section_index: u32,
    pub section_pass: u32,
    pub playing: bool,
    pub pending_switch: bool,
    pub pending_section: i32,
    pub current_cue: Option<u32>,
    pub pending_cue: Option<u32>,
    pub last_marker: Option<u16>,
    pub last_note_channel: u8,
    pub last_note_is_on: bool,
    pub last_note_frequency: f32,
    pub last_note_serial: u64,
}

impl Default for SequencerSnapshot {
    fn default() -> Self {
        Self {
            active_tracks: 0,
            track_mask: 0,
            tick: 0,
            sample_position: 0,
            total_samples: 0,
            loop_count: 0,
            form_loop_count: 0,
            section_index: 0,
            section_pass: 0,
            playing: false,
            pending_switch: false,
            pending_section: -1,
            current_cue: None,
            pending_cue: None,
            last_marker: None,
            last_note_channel: 0,
            last_note_is_on: false,
            last_note_frequency: 0.0,
            last_note_serial: 0,
        }
    }
}

/// Engine-owned generic SFX state snapshot (populated by audio engine or host director).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SfxEngineSnapshot {
    pub active_instances: u32,
    pub max_instances: u32,
    pub cooldown_active: u32,
    pub rate_limited_events: u64,
    pub suppressed_events: u64,
    pub dropped_events: u64,
    pub volume: f32,
}

impl Default for SfxEngineSnapshot {
    fn default() -> Self {
        Self {
            active_instances: 0,
            max_instances: 0,
            cooldown_active: 0,
            rate_limited_events: 0,
            suppressed_events: 0,
            dropped_events: 0,
            volume: 1.0,
        }
    }
}

fn pack_opt_u32(value: Option<u32>) -> u32 {
    value.unwrap_or(u32::MAX)
}

fn unpack_opt_u32(value: u32) -> Option<u32> {
    if value == u32::MAX { None } else { Some(value) }
}

/// Versioned atomic snapshot slot for fixed scalar layouts. Never blocks or allocates.
/// Atomic store for `VoiceSnapshot`.
#[derive(Debug)]
pub struct VoiceSnapshotStore {
    seq: AtomicU64,
    kind: AtomicU32,
    active_voices: AtomicU32,
    limit: AtomicU32,
    steals: AtomicU64,
    slot_count: AtomicU32,
    slots: [AtomicU32; MAX_SNAPSHOT_VOICES],
}

impl Default for VoiceSnapshotStore {
    fn default() -> Self {
        Self::new()
    }
}

impl VoiceSnapshotStore {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            kind: AtomicU32::new(0),
            active_voices: AtomicU32::new(0),
            limit: AtomicU32::new(0),
            steals: AtomicU64::new(0),
            slot_count: AtomicU32::new(0),
            slots: [const { AtomicU32::new(0) }; MAX_SNAPSHOT_VOICES],
        }
    }

    pub fn publish(&self, snapshot: &VoiceSnapshot) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        self.kind.store(
            u32::from(snapshot.kind == VoiceKind::Sfx),
            Ordering::Relaxed,
        );
        self.active_voices
            .store(snapshot.active_voices, Ordering::Relaxed);
        self.limit
            .store(snapshot.polyphony_limit, Ordering::Relaxed);
        self.steals
            .store(snapshot.voice_stealing_count, Ordering::Relaxed);
        self.slot_count
            .store(u32::from(snapshot.slot_count), Ordering::Relaxed);
        for (index, slot) in snapshot.slots.iter().enumerate() {
            self.slots[index].store(slot.pack(), Ordering::Relaxed);
        }
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn read(&self) -> VoiceSnapshot {
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = VoiceSnapshot {
                kind: if self.kind.load(Ordering::Relaxed) != 0 {
                    VoiceKind::Sfx
                } else {
                    VoiceKind::Music
                },
                active_voices: self.active_voices.load(Ordering::Relaxed),
                polyphony_limit: self.limit.load(Ordering::Relaxed),
                voice_stealing_count: self.steals.load(Ordering::Relaxed),
                slot_count: self.slot_count.load(Ordering::Relaxed) as u8,
                slots: std::array::from_fn(|i| {
                    VoiceSlotSnapshot::unpack(self.slots[i].load(Ordering::Relaxed))
                }),
            };
            let after = self.seq.load(Ordering::Acquire);
            if before == after {
                return snapshot;
            }
        }
        self.read_latest_best_effort()
    }

    fn read_latest_best_effort(&self) -> VoiceSnapshot {
        VoiceSnapshot {
            kind: if self.kind.load(Ordering::Relaxed) != 0 {
                VoiceKind::Sfx
            } else {
                VoiceKind::Music
            },
            active_voices: self.active_voices.load(Ordering::Relaxed),
            polyphony_limit: self.limit.load(Ordering::Relaxed),
            voice_stealing_count: self.steals.load(Ordering::Relaxed),
            slot_count: self.slot_count.load(Ordering::Relaxed) as u8,
            slots: std::array::from_fn(|i| {
                VoiceSlotSnapshot::unpack(self.slots[i].load(Ordering::Relaxed))
            }),
        }
    }
}

/// Atomic store for `SequencerSnapshot`.
#[derive(Debug)]
pub struct SequencerSnapshotStore {
    seq: AtomicU64,
    active_tracks: AtomicU32,
    track_mask: AtomicU64,
    tick: AtomicU32,
    sample_position: AtomicU64,
    total_samples: AtomicU64,
    loop_count: AtomicU64,
    form_loop_count: AtomicU64,
    section_index: AtomicU32,
    section_pass: AtomicU32,
    flags: AtomicU32,
    pending_section: AtomicU32,
    current_cue: AtomicU32,
    pending_cue: AtomicU32,
    last_marker: AtomicU32,
    last_note_frequency: AtomicU32,
    last_note_serial: AtomicU64,
}

impl Default for SequencerSnapshotStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SequencerSnapshotStore {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            active_tracks: AtomicU32::new(0),
            track_mask: AtomicU64::new(0),
            tick: AtomicU32::new(0),
            sample_position: AtomicU64::new(0),
            total_samples: AtomicU64::new(0),
            loop_count: AtomicU64::new(0),
            form_loop_count: AtomicU64::new(0),
            section_index: AtomicU32::new(0),
            section_pass: AtomicU32::new(0),
            flags: AtomicU32::new(0),
            pending_section: AtomicU32::new((-1_i32) as u32),
            current_cue: AtomicU32::new(u32::MAX),
            pending_cue: AtomicU32::new(u32::MAX),
            last_marker: AtomicU32::new(u32::MAX),
            last_note_frequency: AtomicU32::new(0),
            last_note_serial: AtomicU64::new(0),
        }
    }

    pub fn publish(&self, s: &SequencerSnapshot) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        self.active_tracks.store(s.active_tracks, Ordering::Relaxed);
        self.track_mask.store(s.track_mask, Ordering::Relaxed);
        self.tick.store(s.tick, Ordering::Relaxed);
        self.sample_position
            .store(s.sample_position, Ordering::Relaxed);
        self.total_samples.store(s.total_samples, Ordering::Relaxed);
        self.loop_count.store(s.loop_count, Ordering::Relaxed);
        self.form_loop_count
            .store(s.form_loop_count, Ordering::Relaxed);
        self.section_index.store(s.section_index, Ordering::Relaxed);
        self.section_pass.store(s.section_pass, Ordering::Relaxed);
        let flags = u32::from(s.playing)
            | (u32::from(s.pending_switch) << 1)
            | (u32::from(s.last_note_is_on) << 2)
            | (u32::from(s.last_note_channel) << 8);
        self.flags.store(flags, Ordering::Relaxed);
        self.pending_section
            .store(s.pending_section as u32, Ordering::Relaxed);
        self.current_cue
            .store(pack_opt_u32(s.current_cue), Ordering::Relaxed);
        self.pending_cue
            .store(pack_opt_u32(s.pending_cue), Ordering::Relaxed);
        self.last_marker.store(
            s.last_marker.map(u32::from).unwrap_or(u32::MAX),
            Ordering::Relaxed,
        );
        self.last_note_frequency
            .store(s.last_note_frequency.to_bits(), Ordering::Relaxed);
        self.last_note_serial
            .store(s.last_note_serial, Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn read(&self) -> SequencerSnapshot {
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = self.read_fields();
            if before == self.seq.load(Ordering::Acquire) {
                return snapshot;
            }
        }
        self.read_fields()
    }

    fn read_fields(&self) -> SequencerSnapshot {
        let flags = self.flags.load(Ordering::Relaxed);
        let marker = self.last_marker.load(Ordering::Relaxed);
        SequencerSnapshot {
            active_tracks: self.active_tracks.load(Ordering::Relaxed),
            track_mask: self.track_mask.load(Ordering::Relaxed),
            tick: self.tick.load(Ordering::Relaxed),
            sample_position: self.sample_position.load(Ordering::Relaxed),
            total_samples: self.total_samples.load(Ordering::Relaxed),
            loop_count: self.loop_count.load(Ordering::Relaxed),
            form_loop_count: self.form_loop_count.load(Ordering::Relaxed),
            section_index: self.section_index.load(Ordering::Relaxed),
            section_pass: self.section_pass.load(Ordering::Relaxed),
            playing: flags & 1 != 0,
            pending_switch: flags & 2 != 0,
            pending_section: self.pending_section.load(Ordering::Relaxed) as i32,
            current_cue: unpack_opt_u32(self.current_cue.load(Ordering::Relaxed)),
            pending_cue: unpack_opt_u32(self.pending_cue.load(Ordering::Relaxed)),
            last_marker: if marker == u32::MAX {
                None
            } else {
                Some(marker as u16)
            },
            last_note_channel: (flags >> 8) as u8,
            last_note_is_on: flags & 4 != 0,
            last_note_frequency: f32::from_bits(self.last_note_frequency.load(Ordering::Relaxed)),
            last_note_serial: self.last_note_serial.load(Ordering::Relaxed),
        }
    }
}

/// Atomic store for `SfxEngineSnapshot`.
#[derive(Debug)]
pub struct SfxSnapshotStore {
    seq: AtomicU64,
    active: AtomicU32,
    max_instances: AtomicU32,
    cooldown: AtomicU32,
    rate_limited: AtomicU64,
    suppressed: AtomicU64,
    dropped: AtomicU64,
    volume: AtomicU32,
}

impl Default for SfxSnapshotStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SfxSnapshotStore {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            active: AtomicU32::new(0),
            max_instances: AtomicU32::new(0),
            cooldown: AtomicU32::new(0),
            rate_limited: AtomicU64::new(0),
            suppressed: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            volume: AtomicU32::new(1.0_f32.to_bits()),
        }
    }

    pub fn publish(&self, s: &SfxEngineSnapshot) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        self.active.store(s.active_instances, Ordering::Relaxed);
        self.max_instances.store(s.max_instances, Ordering::Relaxed);
        self.cooldown.store(s.cooldown_active, Ordering::Relaxed);
        self.rate_limited
            .store(s.rate_limited_events, Ordering::Relaxed);
        self.suppressed
            .store(s.suppressed_events, Ordering::Relaxed);
        self.dropped.store(s.dropped_events, Ordering::Relaxed);
        self.volume.store(s.volume.to_bits(), Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn read(&self) -> SfxEngineSnapshot {
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = self.read_fields();
            if before == self.seq.load(Ordering::Acquire) {
                return snapshot;
            }
        }
        self.read_fields()
    }

    fn read_fields(&self) -> SfxEngineSnapshot {
        SfxEngineSnapshot {
            active_instances: self.active.load(Ordering::Relaxed),
            max_instances: self.max_instances.load(Ordering::Relaxed),
            cooldown_active: self.cooldown.load(Ordering::Relaxed),
            rate_limited_events: self.rate_limited.load(Ordering::Relaxed),
            suppressed_events: self.suppressed.load(Ordering::Relaxed),
            dropped_events: self.dropped.load(Ordering::Relaxed),
            volume: f32::from_bits(self.volume.load(Ordering::Relaxed)),
        }
    }
}

/// Snapshot of effect parameters, bus sends, and bypass flags (pure getters).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EffectsSnapshot {
    pub music_sends: EffectSends,
    pub sfx_sends: EffectSends,
    pub delay: DelayParameters,
    pub reverb: ReverbParameters,
    pub distortion: DistortionParameters,
    pub music_bypass: [bool; 3],
    pub sfx_bypass: [bool; 3],
}

impl EffectsSnapshot {
    pub fn capture(effects: &AudioEffects) -> Self {
        Self {
            music_sends: effects.sends(AudioBus::Music),
            sfx_sends: effects.sends(AudioBus::Sfx),
            delay: effects.delay_parameters(AudioBus::Music),
            reverb: effects.reverb_parameters(AudioBus::Music),
            distortion: effects.distortion_parameters(AudioBus::Music),
            music_bypass: [
                effects.bypassed(AudioBus::Music, EffectKind::Delay),
                effects.bypassed(AudioBus::Music, EffectKind::Reverb),
                effects.bypassed(AudioBus::Music, EffectKind::Distortion),
            ],
            sfx_bypass: [
                effects.bypassed(AudioBus::Sfx, EffectKind::Delay),
                effects.bypassed(AudioBus::Sfx, EffectKind::Reverb),
                effects.bypassed(AudioBus::Sfx, EffectKind::Distortion),
            ],
        }
    }

    pub fn bus_sends(&self, bus: AudioBus) -> EffectSends {
        match bus {
            AudioBus::Music => self.music_sends,
            AudioBus::Sfx => self.sfx_sends,
        }
    }
}

/// Output stream metrics snapshot: underruns/budget overruns, stream errors, block render time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OutputMetricsSnapshot {
    pub underrun_count: u64,
    pub stream_errors: u64,
    pub render_block_ns: u64,
    pub budget_ns: u64,
    pub budget_overruns: u64,
}

/// Atomic store for `OutputMetricsSnapshot`.
#[derive(Debug)]
pub struct OutputMetricsStore {
    seq: AtomicU64,
    underrun: AtomicU64,
    errors: AtomicU64,
    render_ns: AtomicU64,
    budget_ns: AtomicU64,
    overruns: AtomicU64,
}

impl Default for OutputMetricsStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputMetricsStore {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            underrun: AtomicU64::new(0),
            errors: AtomicU64::new(0),
            render_ns: AtomicU64::new(0),
            budget_ns: AtomicU64::new(0),
            overruns: AtomicU64::new(0),
        }
    }

    pub fn publish(&self, s: &OutputMetricsSnapshot) {
        self.seq.fetch_add(1, Ordering::Relaxed);
        self.underrun.store(s.underrun_count, Ordering::Relaxed);
        self.errors.store(s.stream_errors, Ordering::Relaxed);
        self.render_ns.store(s.render_block_ns, Ordering::Relaxed);
        self.budget_ns.store(s.budget_ns, Ordering::Relaxed);
        self.overruns.store(s.budget_overruns, Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn read(&self) -> OutputMetricsSnapshot {
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let snapshot = OutputMetricsSnapshot {
                underrun_count: self.underrun.load(Ordering::Relaxed),
                stream_errors: self.errors.load(Ordering::Relaxed),
                render_block_ns: self.render_ns.load(Ordering::Relaxed),
                budget_ns: self.budget_ns.load(Ordering::Relaxed),
                budget_overruns: self.overruns.load(Ordering::Relaxed),
            };
            if before == self.seq.load(Ordering::Acquire) {
                return snapshot;
            }
        }
        OutputMetricsSnapshot {
            underrun_count: self.underrun.load(Ordering::Relaxed),
            stream_errors: self.errors.load(Ordering::Relaxed),
            render_block_ns: self.render_ns.load(Ordering::Relaxed),
            budget_ns: self.budget_ns.load(Ordering::Relaxed),
            budget_overruns: self.overruns.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_tap_drop_oldest_keeps_newest_samples_and_counts_losses() {
        let (producer, consumer) = signal_tap_channel(64); // power of two = 64
        let first: Vec<f32> = (0..100).map(|i| i as f32 * 0.125).collect();
        producer.push_pcm(&first);
        let mut out = Vec::new();
        let read = consumer.drain(&mut out);
        assert_eq!(read, 64, "ring must hold newest 64 samples");
        let expected: Vec<f32> = (36..100).map(|i| i as f32 * 0.125).collect();
        assert_eq!(
            out, expected,
            "drop-oldest must keep latest samples in order"
        );
        assert_eq!(consumer.lost_samples(), 36);
        assert_eq!(consumer.overflow_events(), 1);

        // Subsequent drains only return new samples; incremental overflow counted exactly.
        let more: Vec<f32> = (0..30).map(|i| 500.0 + i as f32).collect();
        producer.push_pcm(&more);
        out.clear();
        assert_eq!(consumer.drain(&mut out), 30);
        assert_eq!(out, more);
        assert_eq!(
            consumer.lost_samples(),
            36,
            "no extra loss for non-overflow push"
        );

        // Stereo blocks are pushed interleaved without allocations in producer.
        producer.push_stereo_block(&[1.0, 2.0, 3.0], &[-1.0, -2.0, -3.0]);
        let mut stereo = Vec::new();
        consumer.drain(&mut stereo);
        assert_eq!(stereo, vec![1.0, -1.0, 2.0, -2.0, 3.0, -3.0]);

        producer.set_enabled(false);
        producer.push_pcm(&[9.0; 100]);
        assert_eq!(consumer.pending_samples(), 0);
    }

    #[test]
    fn tap_hub_covers_all_sources_for_live_and_offline_pcm() {
        let hub = SignalTapHub::new(256);
        for source in SignalSource::ALL {
            hub.push_pcm(source, &[0.5, -0.5]);
            let mut samples = Vec::new();
            assert_eq!(hub.drain(source, &mut samples), 2);
            assert_eq!(samples, vec![0.5, -0.5]);
        }
        hub.set_all_enabled(false);
        hub.push_pcm(SignalSource::Master, &[1.0; 16]);
        let mut none = Vec::new();
        assert_eq!(hub.drain(SignalSource::Master, &mut none), 0);
    }

    #[test]
    fn snapshot_stores_roundtrip_copy_models_and_serialize_json() {
        let voice_store = VoiceSnapshotStore::new();
        let mut voices = VoiceSnapshot {
            kind: VoiceKind::Sfx,
            active_voices: 2,
            polyphony_limit: 8,
            voice_stealing_count: 17,
            slot_count: 3,
            ..VoiceSnapshot::default()
        };
        voices.slots[0] = VoiceSlotSnapshot {
            kind: VoiceKind::Sfx,
            active: true,
            releasing: false,
            age: 42,
            priority: 3,
        };
        voices.slots[1] = VoiceSlotSnapshot {
            kind: VoiceKind::Music,
            active: true,
            releasing: true,
            age: 7,
            priority: 1,
        };
        voice_store.publish(&voices);
        assert_eq!(voice_store.read(), voices);

        let seq_store = SequencerSnapshotStore::new();
        let seq = SequencerSnapshot {
            active_tracks: 8,
            track_mask: 0xFF,
            tick: 120,
            sample_position: 12_345,
            total_samples: 98_765,
            loop_count: 3,
            form_loop_count: 1,
            section_index: 2,
            section_pass: 1,
            playing: true,
            pending_switch: true,
            pending_section: -1,
            current_cue: Some(4),
            pending_cue: Some(2),
            last_marker: Some(7),
            last_note_channel: 5,
            last_note_is_on: true,
            last_note_frequency: 440.0,
            last_note_serial: 99,
        };
        seq_store.publish(&seq);
        assert_eq!(seq_store.read(), seq);

        let sfx_store = SfxSnapshotStore::new();
        let sfx = SfxEngineSnapshot {
            active_instances: 3,
            max_instances: 4,
            cooldown_active: 2,
            rate_limited_events: 10,
            suppressed_events: 12,
            dropped_events: 1,
            volume: 0.7,
        };
        sfx_store.publish(&sfx);
        assert_eq!(sfx_store.read(), sfx);

        let metrics_store = OutputMetricsStore::new();
        let metrics = OutputMetricsSnapshot {
            underrun_count: 0,
            stream_errors: 0,
            render_block_ns: 50_000,
            budget_ns: 10_000_000,
            budget_overruns: 0,
        };
        metrics_store.publish(&metrics);
        assert_eq!(metrics_store.read(), metrics);

        let json = serde_json::to_string(&seq).unwrap();
        let decoded: SequencerSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, seq);
        let voice_json = serde_json::to_string(&voices).unwrap();
        let voice_back: VoiceSnapshot = serde_json::from_str(&voice_json).unwrap();
        assert_eq!(voice_back, voices);
    }

    #[test]
    fn effects_snapshot_captures_sends_params_and_bypass() {
        let mut effects = AudioEffects::new(48_000);
        effects.set_send(AudioBus::Music, EffectKind::Delay, 0.4);
        effects.set_send(AudioBus::Sfx, EffectKind::Reverb, 0.25);
        effects.set_bypass(AudioBus::Music, EffectKind::Distortion, true);
        let snapshot = EffectsSnapshot::capture(&effects);
        assert_eq!(snapshot.music_sends.delay, 0.4);
        assert_eq!(snapshot.sfx_sends.reverb, 0.25);
        assert!(snapshot.music_bypass[2]);
        assert!(!snapshot.music_bypass[0]);
        assert_eq!(snapshot.bus_sends(AudioBus::Sfx).reverb, 0.25);
    }
}

use super::analysis::TimelineLanes;

/// Kind of sequencer note event in the lock-free event ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteEventKind {
    NoteOn,
    NoteOff,
}

/// One sequencer note-on or note-off event with sample timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SequencerNoteEvent {
    pub sample_time: u64,
    pub channel: u8,
    pub kind: NoteEventKind,
    pub frequency: f32,
    pub velocity: f32,
}

#[derive(Debug)]
struct NoteEventInner {
    guards: Box<[AtomicU64]>,
    word_time: Box<[AtomicU64]>,
    word_freq: Box<[AtomicU64]>,
    word_vel_meta: Box<[AtomicU64]>,
    mask: usize,
    write_seq: AtomicU64,
    enabled: AtomicBool,
}

/// Single-producer lock-free note event ring writer (not `Clone`, no Mutex, no allocations).
#[derive(Debug)]
pub struct NoteEventProducer {
    inner: Arc<NoteEventInner>,
}

impl NoteEventProducer {
    pub fn push_note_event(&self, event: SequencerNoteEvent) {
        if !self.inner.enabled.load(Ordering::Relaxed) {
            return;
        }
        let seq = self.inner.write_seq.load(Ordering::Relaxed);
        let slot = (seq as usize) & self.inner.mask;
        let generation = seq / (self.inner.mask as u64 + 1);
        let odd_tag = (generation << 1) | 1;
        let even_tag = generation << 1;
        self.inner.guards[slot].store(odd_tag, Ordering::Relaxed);
        self.inner.word_time[slot].store(event.sample_time, Ordering::Relaxed);
        self.inner.word_freq[slot].store(u64::from(event.frequency.to_bits()), Ordering::Relaxed);
        let kind_bit = u64::from(event.kind == NoteEventKind::NoteOff);
        let meta = kind_bit | (u64::from(event.channel) << 1);
        self.inner.word_vel_meta[slot].store(
            u64::from(event.velocity.to_bits()) | (meta << 32),
            Ordering::Relaxed,
        );
        self.inner.guards[slot].store(even_tag, Ordering::Release);
        self.inner
            .write_seq
            .store(seq.wrapping_add(1), Ordering::Release);
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.inner.enabled.store(enabled, Ordering::Relaxed);
    }
}

/// Consumer handle for the lock-free note event ring. Overwritten events are counted.
#[derive(Debug)]
pub struct NoteEventConsumer {
    inner: Arc<NoteEventInner>,
    next_seq: u64,
    lost_events: u64,
}

impl NoteEventConsumer {
    pub fn drain(&mut self, out: &mut Vec<SequencerNoteEvent>) -> usize {
        let latest = self.inner.write_seq.load(Ordering::Acquire);
        let capacity = self.inner.mask as u64 + 1;
        let mut cursor = self.next_seq;
        if latest.saturating_sub(cursor) > capacity {
            self.lost_events += (latest - capacity) - cursor;
            cursor = latest - capacity;
        }
        let start_len = out.len();
        while cursor < latest {
            let slot = (cursor as usize) & self.inner.mask;
            let generation = cursor / capacity;
            let expected = generation << 1;
            let g1 = self.inner.guards[slot].load(Ordering::Acquire);
            if g1 != expected || g1 & 1 != 0 {
                self.lost_events += 1;
                cursor += 1;
                continue;
            }
            let time = self.inner.word_time[slot].load(Ordering::Relaxed);
            let freq_bits = self.inner.word_freq[slot].load(Ordering::Relaxed) as u32;
            let vel_meta = self.inner.word_vel_meta[slot].load(Ordering::Relaxed);
            let g2 = self.inner.guards[slot].load(Ordering::Acquire);
            if g1 != g2 {
                self.lost_events += 1;
            } else {
                let vel_bits = (vel_meta & 0xFFFF_FFFF) as u32;
                let meta = (vel_meta >> 32) as u32;
                out.push(SequencerNoteEvent {
                    sample_time: time,
                    channel: (meta >> 1) as u8,
                    kind: if meta & 1 != 0 {
                        NoteEventKind::NoteOff
                    } else {
                        NoteEventKind::NoteOn
                    },
                    frequency: f32::from_bits(freq_bits),
                    velocity: f32::from_bits(vel_bits),
                });
            }
            cursor += 1;
        }
        self.next_seq = cursor;
        out.len() - start_len
    }

    pub fn lost_events(&self) -> u64 {
        self.lost_events
    }
}

/// Creates a lock-free ring buffer for sequencer note-on/note-off events.
pub fn note_event_ring(capacity_events: usize) -> (NoteEventProducer, NoteEventConsumer) {
    let capacity = capacity_events.max(16).next_power_of_two();
    let inner = Arc::new(NoteEventInner {
        guards: (0..capacity)
            .map(|_| AtomicU64::new(u64::MAX))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        word_time: (0..capacity)
            .map(|_| AtomicU64::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        word_freq: (0..capacity)
            .map(|_| AtomicU64::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        word_vel_meta: (0..capacity)
            .map(|_| AtomicU64::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        mask: capacity - 1,
        write_seq: AtomicU64::new(0),
        enabled: AtomicBool::new(true),
    });
    (
        NoteEventProducer {
            inner: inner.clone(),
        },
        NoteEventConsumer {
            inner,
            next_seq: 0,
            lost_events: 0,
        },
    )
}

/// Converts ordered note-on/note-off events into `TimelineLanes` note intervals.
pub fn note_events_to_timeline(
    events: &[SequencerNoteEvent],
    channels: usize,
    sample_rate: u32,
) -> TimelineLanes {
    let mut timeline = TimelineLanes::default();
    let channel_count = channels.clamp(1, 256);
    let mut lanes = Vec::with_capacity(channel_count);
    for channel in 0..channel_count {
        lanes.push(timeline.add_lane(format!("track_{channel}"), format!("Track {channel}")));
    }
    let rate = sample_rate.max(1) as f64;
    let mut open: Vec<Option<(u64, f32)>> = vec![None; channel_count];
    for event in events {
        let ch = usize::from(event.channel).min(channel_count - 1);
        let time_s = (event.sample_time as f64 / rate) as f32;
        match event.kind {
            NoteEventKind::NoteOn => {
                open[ch] = Some((event.sample_time, event.frequency));
            }
            NoteEventKind::NoteOff => {
                if let Some((start_sample, freq)) = open[ch].take() {
                    let start_s = (start_sample as f64 / rate) as f32;
                    timeline.push_event(
                        lanes[ch],
                        start_s,
                        time_s.max(start_s),
                        format!("{freq:.1} Hz"),
                        freq,
                    );
                }
            }
        }
    }
    for (ch, entry) in open.into_iter().enumerate() {
        if let Some((start_sample, freq)) = entry {
            let start_s = (start_sample as f64 / rate) as f32;
            timeline.push_event(
                lanes[ch],
                start_s,
                start_s + 0.05,
                format!("{freq:.1} Hz (open)"),
                freq,
            );
        }
    }
    timeline
}

#[cfg(test)]
mod note_ring_tests {
    use super::*;

    #[test]
    fn note_event_ring_preserves_order_and_converts_to_timeline_lanes() {
        let (producer, mut consumer) = note_event_ring(32);
        let events = [
            SequencerNoteEvent {
                sample_time: 0,
                channel: 0,
                kind: NoteEventKind::NoteOn,
                frequency: 220.0,
                velocity: 0.8,
            },
            SequencerNoteEvent {
                sample_time: 480,
                channel: 1,
                kind: NoteEventKind::NoteOn,
                frequency: 440.0,
                velocity: 0.7,
            },
            SequencerNoteEvent {
                sample_time: 2400,
                channel: 0,
                kind: NoteEventKind::NoteOff,
                frequency: 220.0,
                velocity: 0.0,
            },
            SequencerNoteEvent {
                sample_time: 4800,
                channel: 1,
                kind: NoteEventKind::NoteOff,
                frequency: 440.0,
                velocity: 0.0,
            },
        ];
        for event in events {
            producer.push_note_event(event);
        }
        let mut drained = Vec::new();
        assert_eq!(consumer.drain(&mut drained), 4);
        assert_eq!(drained, events);
        assert_eq!(consumer.lost_events(), 0);

        let timeline = note_events_to_timeline(&drained, 2, 48_000);
        assert_eq!(timeline.lanes.len(), 2);
        assert_eq!(timeline.count_intersecting(Some(0), 0.02, 0.04), 1);
        assert_eq!(timeline.count_intersecting(Some(1), 0.01, 0.05), 1);
        assert_eq!(timeline.count_intersecting(None, 0.12, 0.2), 0);

        let (p, mut c) = note_event_ring(16);
        for i in 0..40_u32 {
            p.push_note_event(SequencerNoteEvent {
                sample_time: u64::from(i),
                channel: 0,
                kind: NoteEventKind::NoteOn,
                frequency: i as f32,
                velocity: 1.0,
            });
        }
        let mut kept = Vec::new();
        assert_eq!(c.drain(&mut kept), 16);
        assert_eq!(kept[0].sample_time, 24);
        assert_eq!(kept[15].sample_time, 39);
        assert_eq!(c.lost_events(), 24);
    }
}

/// Atomic lock-free store for `EffectsSnapshot` (updated and read on non-callback or per block).
#[derive(Debug)]
pub struct EffectsSnapshotStore {
    seq: AtomicU64,
    values: [AtomicU32; 15],
}

impl Default for EffectsSnapshotStore {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectsSnapshotStore {
    pub fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            values: [const { AtomicU32::new(0) }; 15],
        }
    }

    pub fn publish(&self, s: &EffectsSnapshot) {
        let words = [
            s.music_sends.delay.to_bits(),
            s.music_sends.reverb.to_bits(),
            s.music_sends.distortion.to_bits(),
            s.sfx_sends.delay.to_bits(),
            s.sfx_sends.reverb.to_bits(),
            s.sfx_sends.distortion.to_bits(),
            s.delay.time_seconds.to_bits(),
            s.delay.feedback.to_bits(),
            s.delay.mix.to_bits(),
            s.reverb.room_size.to_bits(),
            s.reverb.damping.to_bits(),
            s.reverb.mix.to_bits(),
            s.distortion.drive.to_bits(),
            s.distortion.mix.to_bits(),
            u32::from(s.music_bypass[0])
                | (u32::from(s.music_bypass[1]) << 1)
                | (u32::from(s.music_bypass[2]) << 2)
                | (u32::from(s.sfx_bypass[0]) << 3)
                | (u32::from(s.sfx_bypass[1]) << 4)
                | (u32::from(s.sfx_bypass[2]) << 5),
        ];
        self.seq.fetch_add(1, Ordering::Relaxed);
        for (index, word) in words.iter().enumerate() {
            self.values[index].store(*word, Ordering::Relaxed);
        }
        self.seq.fetch_add(1, Ordering::Release);
    }

    pub fn read(&self) -> EffectsSnapshot {
        let read_words = || {
            let mut words = [0_u32; 15];
            for (index, slot) in words.iter_mut().enumerate() {
                *slot = self.values[index].load(Ordering::Relaxed);
            }
            words
        };
        for _ in 0..8 {
            let before = self.seq.load(Ordering::Acquire);
            if before & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let w = read_words();
            if before == self.seq.load(Ordering::Acquire) {
                return unpack_effects_words(w);
            }
        }
        unpack_effects_words(read_words())
    }
}

fn unpack_effects_words(w: [u32; 15]) -> EffectsSnapshot {
    let flags = w[14];
    EffectsSnapshot {
        music_sends: EffectSends {
            delay: f32::from_bits(w[0]),
            reverb: f32::from_bits(w[1]),
            distortion: f32::from_bits(w[2]),
        },
        sfx_sends: EffectSends {
            delay: f32::from_bits(w[3]),
            reverb: f32::from_bits(w[4]),
            distortion: f32::from_bits(w[5]),
        },
        delay: DelayParameters {
            time_seconds: f32::from_bits(w[6]),
            feedback: f32::from_bits(w[7]),
            mix: f32::from_bits(w[8]),
        },
        reverb: ReverbParameters {
            room_size: f32::from_bits(w[9]),
            damping: f32::from_bits(w[10]),
            mix: f32::from_bits(w[11]),
        },
        distortion: DistortionParameters {
            drive: f32::from_bits(w[12]),
            mix: f32::from_bits(w[13]),
        },
        music_bypass: [flags & 1 != 0, flags & 2 != 0, flags & 4 != 0],
        sfx_bypass: [flags & 8 != 0, flags & 16 != 0, flags & 32 != 0],
    }
}

/// Central shareable telemetry collector for engine components (one instance per audio engine).
///
/// All fields support `&self` lock-free updates from the audio callback and lock-free reads
/// or drains from editor/game threads. Attach via `Arc<EngineTelemetry>`.
#[derive(Debug)]
pub struct EngineTelemetry {
    pub taps: SignalTapHub,
    pub music_voices: VoiceSnapshotStore,
    pub sfx_voices: VoiceSnapshotStore,
    pub sequencer: SequencerSnapshotStore,
    pub sfx: SfxSnapshotStore,
    pub effects: EffectsSnapshotStore,
    pub metrics: OutputMetricsStore,
    enabled: AtomicBool,
}

impl EngineTelemetry {
    pub fn new(tap_capacity_samples: usize) -> Self {
        Self {
            taps: SignalTapHub::new(tap_capacity_samples),
            music_voices: VoiceSnapshotStore::new(),
            sfx_voices: VoiceSnapshotStore::new(),
            sequencer: SequencerSnapshotStore::new(),
            sfx: SfxSnapshotStore::new(),
            effects: EffectsSnapshotStore::new(),
            metrics: OutputMetricsStore::new(),
            enabled: AtomicBool::new(true),
        }
    }

    /// Master enable/disable switch; when disabled, components skip tap pushes and snapshot work.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        self.taps.set_all_enabled(enabled);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }
}

impl SequencerSnapshotStore {
    /// Updates current and pending cue identifiers without touching the rest of the snapshot.
    pub fn set_cue_ids(&self, current: Option<u32>, pending: Option<u32>) {
        self.current_cue
            .store(pack_opt_u32(current), Ordering::Relaxed);
        self.pending_cue
            .store(pack_opt_u32(pending), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod engine_telemetry_tests {
    use super::*;

    #[test]
    fn effects_store_and_master_switch_work() {
        let telemetry = EngineTelemetry::new(128);
        assert!(telemetry.is_enabled());
        let mut fx = AudioEffects::new(48_000);
        fx.set_send(AudioBus::Music, EffectKind::Delay, 0.33);
        let snap = EffectsSnapshot::capture(&fx);
        telemetry.effects.publish(&snap);
        assert_eq!(telemetry.effects.read(), snap);
        telemetry.set_enabled(false);
        assert!(!telemetry.is_enabled());
        telemetry
            .taps
            .producer(SignalSource::Master)
            .push_pcm(&[0.5; 16]);
        let mut out = Vec::new();
        assert_eq!(telemetry.taps.drain(SignalSource::Master, &mut out), 0);
    }

    #[test]
    fn engine_telemetry_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<EngineTelemetry>();
    }
}
