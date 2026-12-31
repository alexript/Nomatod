//! Sample-accurate score and song-form playback with loop-boundary transitions.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use super::telemetry::{
    EngineTelemetry, NoteEventKind, NoteEventProducer, SequencerNoteEvent, SequencerSnapshot,
    SignalSource, VoiceSnapshot,
};

use super::{
    FmNoteId, FmPatch, FmPreset, FmSynth, FormSection, MAX_TRACK_LANES, MusicInstruction, Score,
    ScoreError, SongForm,
};

const MAX_TRACKS: usize = 32;

/// Maximum custom patch slots addressable by [`MusicInstruction::ProgramSlot`].
pub const MAX_PATCH_SLOTS: usize = 64;

/// Score or form rejected by sequencer construction or a pending transition.
#[derive(Debug, Clone)]
pub enum SequencerError {
    /// One or more score or form invariants failed validation.
    InvalidScore(Vec<ScoreError>),
    /// A pattern exceeds the fixed channel capacity of 32 tracks.
    TooManyTracks(usize),
    /// Requested section index is outside the current form.
    InvalidSection(usize),
    /// More patch slots than [`MAX_PATCH_SLOTS`] were supplied.
    TooManyPatchSlots(usize),
    /// A `ProgramSlot` instruction references a slot with no patch loaded.
    MissingPatchSlot(u8),
}

impl fmt::Display for SequencerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScore(errors) => {
                for error in errors {
                    writeln!(formatter, "{error}")?;
                }
                Ok(())
            }
            Self::TooManyTracks(count) => {
                write!(
                    formatter,
                    "sequencer supports {MAX_TRACKS} tracks, found {count}"
                )
            }
            Self::InvalidSection(index) => {
                write!(formatter, "section index {index} is out of bounds")
            }
            Self::TooManyPatchSlots(count) => {
                write!(
                    formatter,
                    "sequencer supports {MAX_PATCH_SLOTS} patch slots, found {count}"
                )
            }
            Self::MissingPatchSlot(slot) => {
                write!(formatter, "patch slot {slot} has no patch loaded")
            }
        }
    }
}

impl Error for SequencerError {}

#[derive(Debug, Clone, Copy)]
enum InstrumentSelect {
    Preset(FmPreset),
    Slot(u8),
}

/// FM player with sample-exact integer timing, polyphonic lanes, and song forms.
#[derive(Debug, Clone)]
pub struct Sequencer {
    forms: [SongForm; 2],
    active_form: usize,
    pending_switch: bool,
    track_indices: [usize; MAX_TRACKS],
    synth: FmSynth,
    sample_rate: u32,
    tick: u32,
    sample_position: u64,
    total_samples: u64,
    loops: u64,
    form_loops: u64,
    switches: u64,
    section_switches: u64,
    section_index: usize,
    section_pass: u32,
    pending_section_jump: Option<usize>,
    active_notes: [[Option<FmNoteId>; MAX_TRACK_LANES]; 256],
    instruments: [InstrumentSelect; 256],
    patch_slots: [Option<FmPatch>; MAX_PATCH_SLOTS],
    notes_started: u64,
    playing: bool,
    last_marker: Option<u16>,
    telemetry: Option<Arc<EngineTelemetry>>,
    note_events: Option<Arc<NoteEventProducer>>,
    last_note_channel: u8,
    last_note_is_on: bool,
    last_note_frequency: f32,
    last_note_serial: u64,
    current_cue: Option<u32>,
    pending_cue: Option<u32>,
}

impl Sequencer {
    /// Validates `score` and starts playback at tick zero and sample zero.
    pub fn new(score: Score, max_voices: usize, sample_rate: u32) -> Result<Self, SequencerError> {
        Self::from_form(SongForm::from_score(score), max_voices, sample_rate)
    }

    /// Validates `form` and starts its first section at tick zero and sample zero.
    pub fn from_form(
        form: SongForm,
        max_voices: usize,
        sample_rate: u32,
    ) -> Result<Self, SequencerError> {
        Self::from_form_with_patches(form, &[], max_voices, sample_rate)
    }

    /// Builds a sequencer with custom patch slots (at most [`MAX_PATCH_SLOTS`]).
    pub fn from_form_with_patches(
        form: SongForm,
        patches: &[FmPatch],
        max_voices: usize,
        sample_rate: u32,
    ) -> Result<Self, SequencerError> {
        validate_form(&form)?;
        if patches.len() > MAX_PATCH_SLOTS {
            return Err(SequencerError::TooManyPatchSlots(patches.len()));
        }
        let mut patch_slots = [None; MAX_PATCH_SLOTS];
        for (index, patch) in patches.iter().enumerate() {
            patch_slots[index] = Some(*patch);
        }
        let second = form.clone();
        let sequencer = Self {
            forms: [form, second],
            active_form: 0,
            pending_switch: false,
            track_indices: [0; MAX_TRACKS],
            synth: FmSynth::new(max_voices, sample_rate),
            sample_rate,
            tick: 0,
            sample_position: 0,
            total_samples: 0,
            loops: 0,
            form_loops: 0,
            switches: 0,
            section_switches: 0,
            section_index: 0,
            section_pass: 0,
            pending_section_jump: None,
            active_notes: [[None; MAX_TRACK_LANES]; 256],
            instruments: [InstrumentSelect::Preset(FmPreset::Lead); 256],
            patch_slots,
            notes_started: 0,
            playing: true,
            last_marker: None,
            telemetry: None,
            note_events: None,
            last_note_channel: 0,
            last_note_is_on: false,
            last_note_frequency: 0.0,
            last_note_serial: 0,
            current_cue: None,
            pending_cue: None,
        };
        sequencer.validate_patch_references(&sequencer.forms[0])?;
        Ok(sequencer)
    }

    /// Replaces the custom patch-slot table used by `ProgramSlot` instructions.
    pub fn set_patch_slots(&mut self, patches: &[FmPatch]) -> Result<(), SequencerError> {
        if patches.len() > MAX_PATCH_SLOTS {
            return Err(SequencerError::TooManyPatchSlots(patches.len()));
        }
        self.patch_slots = [None; MAX_PATCH_SLOTS];
        for (index, patch) in patches.iter().enumerate() {
            self.patch_slots[index] = Some(*patch);
        }
        Ok(())
    }

    /// Queues a validated score to replace the current form at the next loop boundary.
    pub fn switch_at_loop(&mut self, score: Score) -> Result<(), SequencerError> {
        self.switch_form_at_loop(SongForm::from_score(score))
    }

    /// Queues a validated form to start at the next pattern loop boundary.
    pub fn switch_form_at_loop(&mut self, form: SongForm) -> Result<(), SequencerError> {
        validate_form(&form)?;
        self.validate_patch_references(&form)?;
        let next = 1 - self.active_form;
        self.forms[next] = form;
        self.pending_switch = true;
        Ok(())
    }

    /// Queues a jump to another section at the end of the current pattern cycle.
    pub fn switch_section_at_boundary(
        &mut self,
        section_index: usize,
    ) -> Result<(), SequencerError> {
        if section_index >= self.forms[self.active_form].sections.len() {
            return Err(SequencerError::InvalidSection(section_index));
        }
        self.pending_section_jump = Some(section_index);
        Ok(())
    }

    /// Attaches a shared telemetry collector (publishes snapshots and output PCM).
    pub fn set_telemetry(&mut self, telemetry: Option<Arc<EngineTelemetry>>) {
        self.telemetry = telemetry;
    }

    /// Sets current and pending host cue identifiers reported in snapshots.
    pub fn set_cue_ids(&mut self, current: Option<u32>, pending: Option<u32>) {
        self.current_cue = current;
        self.pending_cue = pending;
    }

    /// Snapshot of the sequencer's FM voice pool (slots, limit, and steals).
    pub fn voice_snapshot(&self) -> VoiceSnapshot {
        self.synth.voice_snapshot()
    }

    pub fn telemetry(&self) -> Option<&Arc<EngineTelemetry>> {
        self.telemetry.as_ref()
    }

    /// Attaches a lock-free note-on/note-off event producer owned by this sequencer.
    pub fn set_note_event_tap(&mut self, producer: NoteEventProducer) {
        self.note_events = Some(Arc::new(producer));
    }

    /// Returns a sample-free snapshot of current playback and form state.
    pub fn snapshot(&self) -> SequencerSnapshot {
        let track_count = self.forms[self.active_form].patterns[self.current_pattern_index()]
            .tracks
            .len()
            .min(64);
        let mut track_mask = 0_u64;
        for track in self.forms[self.active_form].patterns[self.current_pattern_index()]
            .tracks
            .iter()
            .take(track_count)
        {
            track_mask |= 1_u64 << track.channel;
        }
        SequencerSnapshot {
            active_tracks: track_count as u32,
            track_mask,
            tick: self.tick,
            sample_position: self.sample_position,
            total_samples: self.total_samples,
            loop_count: self.loops,
            form_loop_count: self.form_loops,
            section_index: self.section_index as u32,
            section_pass: self.section_pass,
            playing: self.playing,
            pending_switch: self.pending_switch,
            pending_section: self.pending_section_jump.map(|i| i as i32).unwrap_or(-1),
            current_cue: self.current_cue,
            pending_cue: self.pending_cue,
            last_marker: self.last_marker,
            last_note_channel: self.last_note_channel,
            last_note_is_on: self.last_note_is_on,
            last_note_frequency: self.last_note_frequency,
            last_note_serial: self.last_note_serial,
        }
    }

    /// Replaces `output` with mono samples and advances sample-accurate playback.
    pub fn render(&mut self, output: &mut [f32]) {
        output.fill(0.0);
        for sample in output.iter_mut() {
            if self.playing {
                self.process_due_instructions();
            }
            self.synth.mix_into(std::slice::from_mut(sample));
            self.sample_position += 1;
            self.total_samples += 1;
        }
        if let Some(tel) = self.telemetry.as_deref().filter(|tel| tel.is_enabled()) {
            tel.taps
                .producer(SignalSource::SequencerOutput)
                .push_pcm(output);
            tel.sequencer.publish(&self.snapshot());
        }
    }

    /// Returns the active pattern's score (the full score in single-score mode).
    pub fn score(&self) -> &Score {
        let index = self.current_pattern_index();
        &self.forms[self.active_form].patterns[index]
    }

    /// Returns the active song form, including its section list and patterns.
    pub fn form(&self) -> &SongForm {
        &self.forms[self.active_form]
    }

    /// Converts a tick offset within the current pattern to an exact sample offset.
    pub fn sample_for_tick(&self, tick: u32) -> u64 {
        self.sample_offset_for(
            self.forms[self.active_form].tempo_bpm,
            self.forms[self.active_form].ticks_per_beat,
            tick,
        )
    }

    /// Returns the number of completed pattern loop boundaries.
    pub fn loop_count(&self) -> u64 {
        self.loops
    }

    /// Returns the number of completed full-form cycles.
    pub fn form_loop_count(&self) -> u64 {
        self.form_loops
    }

    /// Returns the number of applied form/score replacements.
    pub fn switch_count(&self) -> u64 {
        self.switches
    }

    /// Returns the number of section transitions (including form wrap and jumps).
    pub fn section_switch_count(&self) -> u64 {
        self.section_switches
    }

    /// Returns the zero-based index of the current section in `form().sections`.
    pub fn section_index(&self) -> usize {
        self.section_index
    }

    /// Returns the zero-based pass number within the current section's repeats.
    pub fn section_pass(&self) -> u32 {
        self.section_pass
    }

    /// Returns the total number of note-on events triggered since construction.
    pub fn notes_started(&self) -> u64 {
        self.notes_started
    }

    /// Returns the loop length in ticks of the currently playing pattern.
    pub fn current_loop_ticks(&self) -> u32 {
        self.forms[self.active_form].patterns[self.current_pattern_index()].loop_ticks
    }

    /// Returns the number of currently sounding FM voices in the synth budget.
    pub fn active_voices(&self) -> usize {
        self.synth.active_voices()
    }

    /// Returns the total number of rendered samples since construction.
    pub fn total_samples(&self) -> u64 {
        self.total_samples
    }

    /// Returns the sample offset within the current pattern pass.
    pub fn sample_position(&self) -> u64 {
        self.sample_position
    }

    /// Returns the next musical tick scheduled for processing.
    pub fn current_tick(&self) -> u32 {
        self.tick
    }

    /// Returns the most recent application-defined musical marker.
    pub fn last_marker(&self) -> Option<u16> {
        self.last_marker
    }

    /// Reports whether playback has not been stopped by `End` or form completion.
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    fn current_pattern_index(&self) -> usize {
        let section: &FormSection = &self.forms[self.active_form].sections[self.section_index];
        if self.section_pass > 0
            && let Some(variation) = section.variation_pattern_index
        {
            return variation;
        }
        section.pattern_index
    }

    fn sample_offset_for(&self, tempo_bpm: f32, ticks_per_beat: u32, tick: u32) -> u64 {
        let tempo_milli = (tempo_bpm * 1000.0).round().max(1.0) as u128;
        let numerator = u128::from(tick) * u128::from(self.sample_rate) * 60_000;
        let denominator = tempo_milli * u128::from(ticks_per_beat.max(1));
        (numerator / denominator) as u64
    }

    fn process_due_instructions(&mut self) {
        while self.playing {
            let threshold = self.sample_offset_for(
                self.forms[self.active_form].tempo_bpm,
                self.forms[self.active_form].ticks_per_beat,
                self.tick,
            );
            if threshold > self.sample_position {
                break;
            }
            let pattern_index = self.current_pattern_index();
            let track_count = self.forms[self.active_form].patterns[pattern_index]
                .tracks
                .len();
            for track in 0..track_count {
                loop {
                    let index = self.track_indices[track];
                    let timed = self.forms[self.active_form].patterns[pattern_index].tracks[track]
                        .instructions
                        .get(index)
                        .copied();
                    let Some(timed) = timed else {
                        break;
                    };
                    if timed.tick != self.tick {
                        break;
                    }
                    self.apply_instruction(timed.instruction);
                    self.track_indices[track] += 1;
                    if !self.playing {
                        break;
                    }
                }
                if !self.playing {
                    break;
                }
            }
            if !self.playing {
                break;
            }
            let loop_ticks = self.forms[self.active_form].patterns[pattern_index].loop_ticks;
            if self.tick == loop_ticks {
                self.advance_boundary();
            } else {
                self.tick += 1;
            }
        }
    }

    fn advance_boundary(&mut self) {
        self.loops += 1;
        self.tick = 0;
        self.sample_position = 0;
        self.track_indices = [0; MAX_TRACKS];
        if self.pending_switch {
            self.active_form = 1 - self.active_form;
            self.pending_switch = false;
            self.switches += 1;
            self.section_index = 0;
            self.section_pass = 0;
            return;
        }
        if let Some(target) = self.pending_section_jump.take() {
            self.section_index = target;
            self.section_pass = 0;
            self.section_switches += 1;
            return;
        }
        let repeats = self.forms[self.active_form].sections[self.section_index]
            .repeats
            .max(1);
        self.section_pass += 1;
        if self.section_pass < repeats {
            return;
        }
        self.section_pass = 0;
        let sections_len = self.forms[self.active_form].sections.len();
        if self.section_index + 1 < sections_len {
            self.section_index += 1;
            self.section_switches += 1;
        } else if self.forms[self.active_form].loop_form {
            self.section_index = 0;
            self.form_loops += 1;
            self.section_switches += 1;
        } else {
            self.form_loops += 1;
            self.playing = false;
        }
    }

    fn apply_instruction(&mut self, instruction: MusicInstruction) {
        match instruction {
            MusicInstruction::ProgramChange { channel, preset } => {
                self.instruments[usize::from(channel)] = InstrumentSelect::Preset(preset);
            }
            MusicInstruction::ProgramSlot { channel, slot } => {
                self.instruments[usize::from(channel)] = InstrumentSelect::Slot(slot);
            }
            MusicInstruction::NoteOn {
                channel,
                frequency,
                velocity,
            } => self.start_lane(channel, 0, frequency, velocity),
            MusicInstruction::NoteOnLane {
                channel,
                lane,
                frequency,
                velocity,
            } => self.start_lane(channel, lane, frequency, velocity),
            MusicInstruction::NoteOff { channel } => self.stop_lane(channel, 0),
            MusicInstruction::NoteOffLane { channel, lane } => self.stop_lane(channel, lane),
            MusicInstruction::Marker(marker) => self.last_marker = Some(marker),
            MusicInstruction::End => self.playing = false,
        }
    }

    fn validate_patch_references(&self, form: &SongForm) -> Result<(), SequencerError> {
        for pattern in &form.patterns {
            for track in &pattern.tracks {
                for timed in &track.instructions {
                    if let MusicInstruction::ProgramSlot { slot, .. } = timed.instruction
                        && self
                            .patch_slots
                            .get(usize::from(slot))
                            .copied()
                            .flatten()
                            .is_none()
                    {
                        return Err(SequencerError::MissingPatchSlot(slot));
                    }
                }
            }
        }
        Ok(())
    }

    fn start_lane(&mut self, channel: u8, lane: u8, frequency: f32, velocity: f32) {
        let channel_index = usize::from(channel);
        let lane_index = usize::from(lane);
        if lane_index >= MAX_TRACK_LANES {
            return;
        }
        if let Some(previous) = self.active_notes[channel_index][lane_index].take() {
            self.synth.note_off(previous);
        }
        let patch = match self.instruments[channel_index] {
            InstrumentSelect::Preset(preset) => preset.patch(),
            InstrumentSelect::Slot(slot) => {
                self.patch_slots[usize::from(slot)].unwrap_or_else(FmPatch::simple)
            }
        };
        let id = self.synth.note_on(patch, frequency, velocity);
        self.active_notes[channel_index][lane_index] = Some(id);
        self.notes_started += 1;
        self.record_note_event(channel, true, frequency, velocity);
    }

    fn stop_lane(&mut self, channel: u8, lane: u8) {
        let lane_index = usize::from(lane);
        if lane_index < MAX_TRACK_LANES
            && let Some(id) = self.active_notes[usize::from(channel)][lane_index].take()
        {
            let frequency = self.synth.note_frequency(id).unwrap_or(0.0);
            self.synth.note_off(id);
            self.record_note_event(channel, false, frequency, 0.0);
        }
    }

    fn record_note_event(&mut self, channel: u8, is_on: bool, frequency: f32, velocity: f32) {
        self.last_note_channel = channel;
        self.last_note_is_on = is_on;
        self.last_note_frequency = frequency;
        self.last_note_serial += 1;
        if let Some(producer) = &self.note_events {
            producer.push_note_event(SequencerNoteEvent {
                sample_time: self.total_samples,
                channel,
                kind: if is_on {
                    NoteEventKind::NoteOn
                } else {
                    NoteEventKind::NoteOff
                },
                frequency,
                velocity,
            });
        }
    }
}

fn validate_form(form: &SongForm) -> Result<(), SequencerError> {
    form.validate().map_err(SequencerError::InvalidScore)?;
    for pattern in &form.patterns {
        if pattern.tracks.len() > MAX_TRACKS {
            return Err(SequencerError::TooManyTracks(pattern.tracks.len()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Note, TimedInstruction, Track};

    fn score(tempo_bpm: f32, loop_ticks: u32) -> Score {
        let notes = [Note {
            start_tick: 0,
            duration_ticks: loop_ticks,
            frequency: 110.0,
            velocity: 0.7,
        }];
        Score {
            tempo_bpm,
            ticks_per_beat: 4,
            loop_ticks,
            tracks: vec![Track::from_notes(0, FmPreset::Bass, &notes)],
        }
    }

    #[test]
    fn integer_timing_has_exact_tick_and_loop_offsets() {
        let sequencer = Sequencer::new(score(120.0, 16), 8, 48_000).unwrap();
        assert_eq!(sequencer.sample_for_tick(1), 6000);
        assert_eq!(sequencer.sample_for_tick(16), 96_000);
    }

    #[test]
    fn two_loops_have_no_sample_drift() {
        let mut sequencer = Sequencer::new(score(120.0, 16), 8, 48_000).unwrap();
        let mut output = vec![0.0; 192_001];
        for chunk in output.chunks_mut(997) {
            sequencer.render(chunk);
        }
        assert_eq!(sequencer.loop_count(), 2);
        assert_eq!(sequencer.total_samples(), 192_001);
        assert_eq!(sequencer.sample_position(), 1);
        assert!(output.iter().any(|sample| sample.abs() > 0.0));
    }

    #[test]
    fn pending_score_switches_exactly_at_loop_boundary() {
        let mut sequencer = Sequencer::new(score(120.0, 16), 8, 48_000).unwrap();
        sequencer.switch_at_loop(score(140.0, 14)).unwrap();
        let mut first_loop = vec![0.0; 96_001];
        sequencer.render(&mut first_loop);
        assert_eq!(sequencer.switch_count(), 1);
        assert_eq!(sequencer.score().tempo_bpm, 140.0);
        assert_eq!(sequencer.sample_for_tick(14), 72_000);
        let mut second_loop = vec![0.0; 72_001];
        sequencer.render(&mut second_loop);
        assert_eq!(sequencer.loop_count(), 2);
        assert_eq!(sequencer.total_samples(), 168_002);
        assert_eq!(sequencer.sample_position(), 2);
    }

    #[test]
    fn eight_tracks_and_chords_play_simultaneously_without_missing_notes() {
        let mut tracks = Vec::new();
        let presets = [
            FmPreset::PunchBass,
            FmPreset::SynthBass,
            FmPreset::Lead,
            FmPreset::Brass,
            FmPreset::Reed,
            FmPreset::ElectricPiano,
            FmPreset::Pluck,
            FmPreset::Bell,
        ];
        let mut expected_notes = 0_u64;
        for (channel, preset) in presets.into_iter().enumerate() {
            let channel = channel as u8;
            let mut notes = Vec::new();
            for step in 0..8_u32 {
                notes.push(Note {
                    start_tick: step * 12,
                    duration_ticks: 10,
                    frequency: 110.0 * (channel as f32 + 1.0) + step as f32 * 11.0,
                    velocity: 0.6,
                });
            }
            expected_notes += notes.len() as u64;
            tracks.push(Track::from_notes(channel, preset, &notes));
        }
        let chord_notes = [
            Note {
                start_tick: 0,
                duration_ticks: 6,
                frequency: 523.25,
                velocity: 0.5,
            },
            Note {
                start_tick: 0,
                duration_ticks: 6,
                frequency: 659.25,
                velocity: 0.5,
            },
        ];
        expected_notes += 2;
        let mut score = Score {
            tempo_bpm: 160.0,
            ticks_per_beat: 24,
            loop_ticks: 96,
            tracks,
        };
        let chord_track = Track::from_polyphonic_notes(8, FmPreset::Bell, &chord_notes, 2).unwrap();
        score.tracks.push(chord_track);
        score.validate().unwrap();

        let mut sequencer = Sequencer::new(score.clone(), 12, 48_000).unwrap();
        assert!(sequencer.form().is_energetic_tempo());
        let mut peak_voices = 0;
        let mut block = [0.0; 997];
        for _ in 0..2 {
            sequencer.render(&mut block);
            peak_voices = peak_voices.max(sequencer.active_voices());
        }
        assert!(
            peak_voices >= 9,
            "expected chord plus 8 tracks, peak {peak_voices}"
        );

        let loop_samples = sequencer.sample_for_tick(96);
        let mut rendered = sequencer.total_samples();
        while rendered < loop_samples {
            let remaining = (loop_samples - rendered) as usize;
            let size = remaining.min(block.len());
            sequencer.render(&mut block[..size]);
            rendered += size as u64;
            assert_eq!(sequencer.total_samples(), rendered);
        }
        assert_eq!(sequencer.notes_started(), expected_notes);
        assert_eq!(sequencer.loop_count(), 0);
        sequencer.render(&mut block[..1]);
        assert_eq!(sequencer.loop_count(), 1);
        assert_eq!(sequencer.sample_position(), 1);

        assert!(sequencer.is_playing());
    }

    #[test]
    fn five_minute_playback_has_exact_integer_loop_and_tick_positions() {
        let sample_rate = 8_000_u32;
        let one = score(163.5, 96);
        let mut sequenced = one.clone();
        sequenced.ticks_per_beat = 24;
        sequenced.tracks = vec![Track::from_notes(
            0,
            FmPreset::Bass,
            &[
                Note {
                    start_tick: 0,
                    duration_ticks: 8,
                    frequency: 110.0,
                    velocity: 0.7,
                },
                Note {
                    start_tick: 36,
                    duration_ticks: 6,
                    frequency: 165.0,
                    velocity: 0.6,
                },
                Note {
                    start_tick: 90,
                    duration_ticks: 6,
                    frequency: 132.0,
                    velocity: 0.5,
                },
            ],
        )];
        let mut a = Sequencer::new(sequenced.clone(), 4, sample_rate).unwrap();
        let mut b = Sequencer::new(sequenced, 4, sample_rate).unwrap();
        let loop_samples = a.sample_for_tick(96);
        let chunk_sizes = [1024_usize, 997, 2048, 311, 4096, 53];
        let target = 205 * loop_samples + 123;
        assert!(target as f64 / f64::from(sample_rate) > 300.0);
        let mut out_a = vec![0.0_f32; target as usize];
        let mut out_b = vec![0.0_f32; target as usize];
        for (sequencer, out, offset) in
            [(&mut a, &mut out_a, 0_usize), (&mut b, &mut out_b, 3_usize)]
        {
            let mut rendered = 0_usize;
            let mut index = offset;
            while rendered < out.len() {
                let size = chunk_sizes[index % chunk_sizes.len()].min(out.len() - rendered);
                sequencer.render(&mut out[rendered..rendered + size]);
                rendered += size;
                index += 1;
            }
        }
        assert_eq!(out_a, out_b);
        assert_eq!(a.total_samples(), target);
        assert_eq!(a.loop_count(), 205);
        assert_eq!(a.sample_position(), 123);
        assert_eq!(b.loop_count(), a.loop_count());
        assert_eq!(b.sample_position(), a.sample_position());
        assert_eq!(b.notes_started(), a.notes_started());

        let expected_tick = (0..96_u32)
            .find(|tick| a.sample_for_tick(*tick) >= a.sample_position())
            .unwrap_or(0);
        assert_eq!(a.current_tick(), expected_tick);
    }

    #[test]
    fn song_form_sections_variations_and_full_form_loop_are_seamless() {
        let with_marker = |mut score: Score, marker: u16| {
            score.tracks[0].instructions.push(TimedInstruction {
                tick: 0,
                instruction: MusicInstruction::Marker(marker),
            });
            score.tracks[0].instructions.sort_by_key(|item| item.tick);
            score
        };
        let p0 = with_marker(score_pattern(8, 110.0, FmPreset::Bass), 10);
        let p1 = with_marker(score_pattern(16, 220.0, FmPreset::Lead), 20);
        let p2 = with_marker(score_pattern(16, 330.0, FmPreset::Bell), 30);
        let p3 = with_marker(score_pattern(16, 440.0, FmPreset::Reed), 21);
        let p4 = with_marker(score_pattern(16, 165.0, FmPreset::Pad), 40);
        let p5 = with_marker(score_pattern(16, 660.0, FmPreset::Brass), 50);
        let form = SongForm {
            tempo_bpm: 150.0,
            ticks_per_beat: 4,
            patterns: vec![p0, p1, p2, p3, p4, p5],
            sections: vec![
                FormSection::new("intro", 0, 1),
                FormSection::new("main", 1, 2).with_variation(3),
                FormSection::new("chorus", 2, 1),
                FormSection::new("bridge", 4, 1),
                FormSection::new("solo", 5, 1),
            ],
            loop_form: true,
        };
        form.validate().unwrap();
        let mut sequencer = Sequencer::from_form(form, 8, 48_000).unwrap();
        let l0 = sequencer.sample_for_tick(8);
        let l16 = sequencer.sample_for_tick(16);
        let cycle_samples = l0 + 5 * l16;

        let mut markers = Vec::new();
        let mut buffer = [0.0; 97];
        let target = 2 * cycle_samples + 1;
        let mut rendered = 0_u64;
        while rendered < target {
            let remaining = (target - rendered) as usize;
            let size = remaining.min(buffer.len());
            sequencer.render(&mut buffer[..size]);
            rendered += size as u64;
            if let Some(marker) = sequencer.last_marker()
                && markers.last().copied() != Some(marker)
            {
                markers.push(marker);
            }
        }
        assert_eq!(
            markers,
            vec![10, 20, 21, 30, 40, 50, 10, 20, 21, 30, 40, 50, 10]
        );
        assert_eq!(sequencer.form_loop_count(), 2);
        assert_eq!(sequencer.section_index(), 0);
        assert_eq!(sequencer.sample_position(), 1);
        assert!(buffer.iter().all(|sample| sample.is_finite()));
    }

    fn score_pattern(loop_ticks: u32, freq: f32, preset: FmPreset) -> Score {
        Score {
            tempo_bpm: 150.0,
            ticks_per_beat: 4,
            loop_ticks,
            tracks: vec![Track::from_notes(
                0,
                preset,
                &[Note {
                    start_tick: 0,
                    duration_ticks: loop_ticks - 1,
                    frequency: freq,
                    velocity: 0.6,
                }],
            )],
        }
    }

    #[test]
    fn section_jump_and_non_looping_form_obey_exact_boundaries() {
        let form = SongForm {
            tempo_bpm: 120.0,
            ticks_per_beat: 4,
            patterns: vec![
                score_pattern(16, 110.0, FmPreset::Bass),
                score_pattern(16, 220.0, FmPreset::Lead),
                score_pattern(8, 330.0, FmPreset::Bell),
            ],
            sections: vec![
                FormSection::new("intro", 0, 1),
                FormSection::new("main", 1, 1),
                FormSection::new("solo", 2, 1),
            ],
            loop_form: true,
        };
        let mut sequencer = Sequencer::from_form(form.clone(), 8, 48_000).unwrap();
        assert!(sequencer.switch_section_at_boundary(3).is_err());
        sequencer.switch_section_at_boundary(2).unwrap();
        let l16 = sequencer.sample_for_tick(16);
        sequencer.render(&mut vec![0.0; l16 as usize]);
        assert_eq!(sequencer.section_index(), 0);
        assert_eq!(sequencer.loop_count(), 0);
        sequencer.render(&mut [0.0; 1]);
        assert_eq!(sequencer.section_index(), 2);
        assert_eq!(sequencer.section_switch_count(), 1);
        assert_eq!(sequencer.sample_position(), 1);
        assert_eq!(sequencer.total_samples(), l16 + 1);

        let mut non_looping = form;
        non_looping.loop_form = false;
        non_looping.sections.truncate(2);
        let mut player = Sequencer::from_form(non_looping, 8, 48_000).unwrap();
        let full_length = 2 * player.sample_for_tick(16) as usize;
        player.render(&mut vec![0.0; full_length + 10]);
        assert!(!player.is_playing());
        assert_eq!(player.form_loop_count(), 1);
    }
}
