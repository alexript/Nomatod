//! Editable score/song-form project model with patch tracks, sections, transitions,
//! and snapshot-based undo/redo built on `syringa-p` score types.

use serde::{Deserialize, Serialize};

use syringa_p::audio::resources::{MusicTransitionsResource, TransitionBoundary};
use syringa_p::audio::{
    FmPatch, FmPreset, FormSection, MAX_PATCH_SLOTS, MusicInstruction, Note, Score, Sequencer,
    SongForm, Track,
};

pub const MAX_PROJECT_TRACKS: usize = 8;
pub const MIN_ACTIVE_TRACKS: usize = 4;
pub const MAX_ACTIVE_TRACKS: usize = 8;
pub const MAX_UNDO_HISTORY: usize = 64;
pub const MIN_NOTE_FREQUENCY: f32 = 20.0;
pub const MAX_NOTE_FREQUENCY: f32 = 8_000.0;
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;
pub const DEFAULT_SEQUENCER_VOICES: usize = 24;

const DEMO_TICKS_PER_BEAT: u32 = 96;
const DEMO_STEP_TICKS: u32 = 24;
const DEMO_LOOP_TICKS: u32 = 768;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorTrack {
    pub name: String,
    pub channel: u8,
    pub patch: FmPatch,
    pub patch_label: String,
    pub patch_id: String,
    pub preset_index: Option<usize>,
    pub lanes: u8,
    pub muted: bool,
    pub solo: bool,
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorPattern {
    pub id: String,
    pub name: String,
    pub loop_ticks: u32,
    /// Per-track note lists indexed by track index `0..tracks.len()`.
    pub notes_by_track: Vec<Vec<Note>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditorSection {
    pub name: String,
    pub pattern_index: usize,
    pub repeats: u32,
    pub variation_pattern_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct ProjectData {
    name: String,
    tracks: Vec<EditorTrack>,
    patterns: Vec<EditorPattern>,
    sections: Vec<EditorSection>,
    loop_form: bool,
    tempo_bpm: f32,
    ticks_per_beat: u32,
    step_ticks: u32,
    transitions: MusicTransitionsResource,
    active_track_count: usize,
    current_pattern: usize,
    current_section: usize,
    sample_rate: u32,
    pattern_patch_ids: Vec<Vec<String>>,
}

impl ProjectData {
    fn capture(project: &EditorProject) -> Self {
        Self {
            name: project.name.clone(),
            tracks: project.tracks.clone(),
            patterns: project.patterns.clone(),
            sections: project.sections.clone(),
            loop_form: project.loop_form,
            tempo_bpm: project.tempo_bpm,
            ticks_per_beat: project.ticks_per_beat,
            step_ticks: project.step_ticks,
            transitions: project.transitions,
            active_track_count: project.active_track_count,
            current_pattern: project.current_pattern,
            current_section: project.current_section,
            sample_rate: project.sample_rate,
            pattern_patch_ids: project.pattern_patch_ids.clone(),
        }
    }

    fn restore(self, project: &mut EditorProject) {
        project.name = self.name;
        project.tracks = self.tracks;
        project.patterns = self.patterns;
        project.sections = self.sections;
        project.loop_form = self.loop_form;
        project.tempo_bpm = self.tempo_bpm;
        project.ticks_per_beat = self.ticks_per_beat;
        project.step_ticks = self.step_ticks;
        project.transitions = self.transitions;
        project.active_track_count = self.active_track_count;
        project.current_pattern = self.current_pattern;
        project.current_section = self.current_section;
        project.sample_rate = self.sample_rate;
        project.pattern_patch_ids = self.pattern_patch_ids;
    }
}

/// Editable musical project. Undo/redo stacks are excluded from `Serialize` and
/// from `PartialEq` so snapshots compare equal to restored state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorProject {
    pub name: String,
    pub tracks: Vec<EditorTrack>,
    pub patterns: Vec<EditorPattern>,
    pub sections: Vec<EditorSection>,
    pub loop_form: bool,
    pub tempo_bpm: f32,
    pub ticks_per_beat: u32,
    pub step_ticks: u32,
    pub transitions: MusicTransitionsResource,
    pub active_track_count: usize,
    pub current_pattern: usize,
    pub current_section: usize,
    pub sample_rate: u32,
    #[serde(default)]
    pub pattern_patch_ids: Vec<Vec<String>>,
    #[serde(skip)]
    undo_stack: Vec<ProjectData>,
    #[serde(skip)]
    redo_stack: Vec<ProjectData>,
}

impl PartialEq for EditorProject {
    fn eq(&self, other: &Self) -> bool {
        self.data() == other.data()
    }
}

impl Default for EditorProject {
    fn default() -> Self {
        Self::default_project()
    }
}

pub fn is_energetic_tempo(tempo_bpm: f32) -> bool {
    (120.0..=180.0).contains(&tempo_bpm)
}

pub fn semitone_shift(frequency: f32, semitones: i32) -> f32 {
    let base = if frequency.is_finite() && frequency > 0.0 {
        frequency
    } else {
        440.0
    };
    (base * 2.0_f32.powf(semitones as f32 / 12.0)).clamp(MIN_NOTE_FREQUENCY, MAX_NOTE_FREQUENCY)
}

pub fn pitch_label(frequency: f32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let safe = if frequency.is_finite() {
        frequency.clamp(MIN_NOTE_FREQUENCY, MAX_NOTE_FREQUENCY)
    } else {
        440.0
    };
    let midi = (69.0 + 12.0 * (safe / 440.0).log2()).round() as i32;
    let name = NAMES[(midi.rem_euclid(12)) as usize];
    let octave = midi.div_euclid(12) - 1;
    format!("{name}{octave}")
}

fn preset_slug(preset: FmPreset) -> String {
    let raw = format!("{preset:?}");
    let mut out = String::with_capacity(raw.len() + 4);
    for (index, ch) in raw.chars().enumerate() {
        if ch.is_uppercase() && index > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

fn make_track(
    index: usize,
    name: &str,
    preset: FmPreset,
    lanes: u8,
    muted: bool,
    solo: bool,
) -> EditorTrack {
    let preset_index = FmPreset::ALL.iter().position(|p| *p == preset);
    EditorTrack {
        name: name.to_owned(),
        channel: index as u8,
        patch: preset.patch(),
        patch_label: format!("{preset:?}"),
        patch_id: preset_slug(preset),
        preset_index,
        lanes,
        muted,
        solo,
        volume: 1.0,
    }
}

fn note(start: u32, duration: u32, frequency: f32, velocity: f32) -> Note {
    Note {
        start_tick: start,
        duration_ticks: duration,
        frequency,
        velocity,
    }
}

impl EditorProject {
    pub fn default_project() -> Self {
        Self::demo_project_8_tracks()
    }

    pub fn demo_project_8_tracks() -> Self {
        let tracks = vec![
            make_track(0, "Bass", FmPreset::Bass, 4, false, false),
            make_track(1, "Bell", FmPreset::Bell, 4, false, false),
            make_track(2, "Lead", FmPreset::Lead, 4, false, false),
            make_track(3, "Keys", FmPreset::ElectricPiano, 4, false, false),
            make_track(4, "Brass", FmPreset::Brass, 4, false, false),
            make_track(5, "Kick", FmPreset::Kick, 4, false, false),
            make_track(6, "Snare", FmPreset::Snare, 4, false, false),
            make_track(7, "Hat", FmPreset::Hat, 4, false, false),
        ];

        let bass_freqs = [
            110.0, 110.0, 130.81, 110.0, 146.83, 146.83, 164.81, 130.81, 110.0, 110.0, 196.0,
            164.81, 146.83, 146.83, 130.81, 123.47,
        ];
        let bell_freqs = [440.0, 523.25, 659.25, 783.99, 880.0, 659.25, 587.33, 523.25];
        let lead_starts = [0, 72, 192, 240, 288, 384, 456, 576];
        let lead_freqs = [329.63, 392.0, 440.0, 392.0, 329.63, 261.63, 293.66, 329.63];
        let brass_starts = [144, 192, 336, 528, 576, 672];

        let mut main_notes: Vec<Vec<Note>> = vec![Vec::new(); tracks.len()];
        for (i, &freq) in bass_freqs.iter().enumerate() {
            main_notes[0].push(note(i as u32 * 48, 40, freq, 0.85));
        }
        for (i, &freq) in bell_freqs.iter().cycle().take(16).enumerate() {
            main_notes[1].push(note(i as u32 * 48, 36, freq, 0.65));
        }
        for (&start, &freq) in lead_starts.iter().zip(lead_freqs.iter()) {
            main_notes[2].push(note(start, 60, freq, 0.8));
        }
        let chord_roots = [261.63, 220.0, 174.61, 196.0];
        for (block, root) in chord_roots.iter().enumerate() {
            let start = block as u32 * 192;
            for ratio in [1.0_f32, 1.25, 1.5] {
                main_notes[3].push(note(start, 160, root * ratio, 0.62));
            }
        }
        for &start in &brass_starts {
            main_notes[4].push(note(start, 36, 293.66, 0.7));
        }
        for i in 0..8 {
            main_notes[5].push(note(i * 96, 30, 110.0, 0.95));
        }
        for &start in &[96, 288, 480, 672] {
            main_notes[6].push(note(start, 24, 180.0, 0.85));
        }
        for i in 0..16 {
            let vel = if i % 2 == 0 { 0.55 } else { 0.85 };
            main_notes[7].push(note(i as u32 * 48, 18, 880.0, vel));
        }

        let mut var_notes: Vec<Vec<Note>> = vec![Vec::new(); tracks.len()];
        for (i, &freq) in bass_freqs.iter().enumerate() {
            var_notes[0].push(note(i as u32 * 48, 40, semitone_shift(freq, 3), 0.9));
        }
        for (i, &freq) in bell_freqs.iter().rev().cycle().take(16).enumerate() {
            var_notes[1].push(note(i as u32 * 48 + 24, 20, freq * 0.5, 0.7));
        }
        let var_lead_starts = [0, 96, 168, 240, 384, 480, 576, 648];
        for (i, &start) in var_lead_starts.iter().enumerate() {
            let freq = semitone_shift(lead_freqs[i], 2);
            var_notes[2].push(note(start, 56, freq, 0.85));
        }
        let var_roots = [293.66, 261.63, 220.0, 233.08];
        for (block, root) in var_roots.iter().enumerate() {
            let start = block as u32 * 192;
            for ratio in [1.0_f32, 1.2, 1.5] {
                var_notes[3].push(note(start, 160, root * ratio, 0.68));
            }
        }
        for &start in &[48, 240, 432, 624] {
            var_notes[4].push(note(start, 40, 349.23, 0.78));
        }
        for i in 0..8 {
            var_notes[5].push(note(i * 96, 30, 110.0, 0.95));
        }
        var_notes[5].push(note(336, 30, 110.0, 0.85));
        var_notes[5].push(note(720, 30, 110.0, 0.85));
        for &start in &[96, 288, 480, 600, 672] {
            var_notes[6].push(note(start, 24, 180.0, 0.88));
        }
        for i in 0..32 {
            let vel = if i % 4 == 2 { 0.85 } else { 0.5 };
            var_notes[7].push(note(i as u32 * 24, 14, 880.0, vel));
        }

        Self {
            name: "Energetic Eight".to_owned(),
            tracks,
            patterns: vec![
                EditorPattern {
                    id: "main".to_owned(),
                    name: "Main A".to_owned(),
                    loop_ticks: DEMO_LOOP_TICKS,
                    notes_by_track: main_notes,
                },
                EditorPattern {
                    id: "variation".to_owned(),
                    name: "Variation A'".to_owned(),
                    loop_ticks: DEMO_LOOP_TICKS,
                    notes_by_track: var_notes,
                },
            ],
            sections: vec![
                EditorSection {
                    name: "Intro".to_owned(),
                    pattern_index: 0,
                    repeats: 1,
                    variation_pattern_index: None,
                },
                EditorSection {
                    name: "Main".to_owned(),
                    pattern_index: 0,
                    repeats: 2,
                    variation_pattern_index: Some(1),
                },
                EditorSection {
                    name: "Bridge".to_owned(),
                    pattern_index: 1,
                    repeats: 1,
                    variation_pattern_index: None,
                },
            ],
            loop_form: true,
            tempo_bpm: 140.0,
            ticks_per_beat: DEMO_TICKS_PER_BEAT,
            step_ticks: DEMO_STEP_TICKS,
            transitions: MusicTransitionsResource::default(),
            active_track_count: 8,
            current_pattern: 0,
            current_section: 0,
            sample_rate: DEFAULT_SAMPLE_RATE,
            pattern_patch_ids: vec![vec![String::new(); 8]; 2],
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    fn data(&self) -> ProjectData {
        ProjectData::capture(self)
    }

    fn commit(&mut self, before: ProjectData) -> bool {
        if self.data() == before {
            return false;
        }
        self.undo_stack.push(before);
        if self.undo_stack.len() > MAX_UNDO_HISTORY {
            let excess = self.undo_stack.len() - MAX_UNDO_HISTORY;
            self.undo_stack.drain(0..excess);
        }
        self.redo_stack.clear();
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current = self.data();
        self.redo_stack.push(current);
        previous.restore(self);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = self.data();
        self.undo_stack.push(current);
        next.restore(self);
        true
    }

    pub fn is_energetic_tempo(&self) -> bool {
        is_energetic_tempo(self.tempo_bpm)
    }

    pub fn current_pattern_ref(&self) -> &EditorPattern {
        &self.patterns[self
            .current_pattern
            .min(self.patterns.len().saturating_sub(1))]
    }

    pub fn current_section_ref(&self) -> &EditorSection {
        &self.sections[self
            .current_section
            .min(self.sections.len().saturating_sub(1))]
    }

    pub fn track_notes(&self, track: usize) -> &[Note] {
        self.patterns
            .get(self.current_pattern)
            .and_then(|pattern| pattern.notes_by_track.get(track))
            .map_or(&[], Vec::as_slice)
    }

    pub fn find_note_at(&self, track: usize, tick: u32) -> Option<usize> {
        let notes = self.track_notes(track);
        notes
            .iter()
            .position(|note| note.start_tick == tick)
            .or_else(|| {
                notes.iter().position(|note| {
                    tick >= note.start_tick
                        && tick < note.start_tick.saturating_add(note.duration_ticks)
                })
            })
    }

    fn sanitize_frequency(frequency: f32, fallback: f32) -> f32 {
        if frequency.is_finite() && frequency > 0.0 {
            frequency.clamp(MIN_NOTE_FREQUENCY, MAX_NOTE_FREQUENCY)
        } else {
            fallback.clamp(MIN_NOTE_FREQUENCY, MAX_NOTE_FREQUENCY)
        }
    }

    pub fn add_note(
        &mut self,
        track: usize,
        start_tick: u32,
        duration_ticks: u32,
        frequency: f32,
        velocity: f32,
    ) -> bool {
        if track >= self.tracks.len() {
            return false;
        }
        let Some(pattern) = self.patterns.get(self.current_pattern) else {
            return false;
        };
        let loop_ticks = pattern.loop_ticks;
        if loop_ticks == 0 {
            return false;
        }
        let before = self.data();
        let start = start_tick.min(loop_ticks - 1);
        let duration = duration_ticks.max(1).min(loop_ticks - start);
        let note = note(
            start,
            duration,
            Self::sanitize_frequency(frequency, 440.0),
            if velocity.is_finite() {
                velocity.clamp(0.05, 1.0)
            } else {
                0.8
            },
        );
        self.patterns[self.current_pattern].notes_by_track[track].push(note);
        self.commit(before)
    }

    pub fn remove_note(&mut self, track: usize, note_index: usize) -> bool {
        let before = self.data();
        let Some(notes) = self
            .patterns
            .get_mut(self.current_pattern)
            .and_then(|pattern| pattern.notes_by_track.get_mut(track))
        else {
            return false;
        };
        if note_index >= notes.len() {
            return false;
        }
        notes.remove(note_index);
        self.commit(before)
    }

    pub fn move_note(
        &mut self,
        track: usize,
        note_index: usize,
        new_start_tick: u32,
        new_frequency: f32,
    ) -> bool {
        let before = self.data();
        let Some(pattern) = self.patterns.get(self.current_pattern) else {
            return false;
        };
        let loop_ticks = pattern.loop_ticks.max(1);
        let Some(existing) = pattern
            .notes_by_track
            .get(track)
            .and_then(|notes| notes.get(note_index))
            .copied()
        else {
            return false;
        };
        let start = new_start_tick.min(loop_ticks - 1);
        let duration = existing.duration_ticks.max(1).min(loop_ticks - start);
        let frequency = Self::sanitize_frequency(new_frequency, existing.frequency);
        if let Some(target) =
            self.patterns[self.current_pattern].notes_by_track[track].get_mut(note_index)
        {
            target.start_tick = start;
            target.duration_ticks = duration;
            target.frequency = frequency;
        }
        self.commit(before)
    }

    pub fn nudge_selected_note(
        &mut self,
        track: usize,
        note_index: usize,
        dtick: i32,
        d_semitones: i32,
    ) -> bool {
        let Some(note) = self.track_notes(track).get(note_index).copied() else {
            return false;
        };
        let loop_ticks = self.current_pattern_ref().loop_ticks.max(1) as i64;
        let start = (i64::from(note.start_tick) + i64::from(dtick)).clamp(0, loop_ticks - 1) as u32;
        let freq = semitone_shift(note.frequency, d_semitones);
        self.move_note(track, note_index, start, freq)
    }

    pub fn set_note_duration(
        &mut self,
        track: usize,
        note_index: usize,
        duration_ticks: u32,
    ) -> bool {
        let before = self.data();
        let loop_ticks = match self.patterns.get(self.current_pattern) {
            Some(pattern) => pattern.loop_ticks.max(1),
            None => return false,
        };
        let Some(existing) = self
            .patterns
            .get(self.current_pattern)
            .and_then(|pattern| pattern.notes_by_track.get(track))
            .and_then(|notes| notes.get(note_index))
            .copied()
        else {
            return false;
        };
        let duration = duration_ticks.max(1).min(loop_ticks - existing.start_tick);
        if let Some(target) =
            self.patterns[self.current_pattern].notes_by_track[track].get_mut(note_index)
        {
            target.duration_ticks = duration;
        }
        self.commit(before)
    }

    pub fn grid_durations(&self) -> Vec<u32> {
        let tpb = self.ticks_per_beat.max(1);
        let step = self.step_ticks.clamp(1, tpb);
        let mut durations = vec![
            step,
            tpb / 4,
            tpb / 3,
            tpb / 2,
            (tpb * 2) / 3,
            (tpb * 3) / 4,
            tpb,
            (tpb * 3) / 2,
            tpb * 2,
        ];
        durations.retain(|d| *d >= 1);
        durations.sort_unstable();
        durations.dedup();
        durations
    }

    pub fn step_note_duration(&mut self, track: usize, note_index: usize, direction: i32) -> bool {
        let Some(existing) = self.track_notes(track).get(note_index).copied() else {
            return false;
        };
        let loop_ticks = self.current_pattern_ref().loop_ticks.max(1);
        let max_duration = loop_ticks - existing.start_tick;
        let durations = self.grid_durations();
        if durations.is_empty() {
            return self.set_note_duration(track, note_index, max_duration);
        }
        let pos = durations
            .iter()
            .position(|d| *d >= existing.duration_ticks)
            .unwrap_or(durations.len() - 1);
        let len = durations.len() as i64;
        for offset in 1..=len {
            let index = pos as i64 + i64::from(direction) * offset;
            let candidate = durations[index.rem_euclid(len) as usize];
            if candidate <= max_duration && candidate != existing.duration_ticks {
                return self.set_note_duration(track, note_index, candidate);
            }
        }
        false
    }

    pub fn cycle_note_duration(&mut self, track: usize, note_index: usize) -> bool {
        self.step_note_duration(track, note_index, 1)
    }

    pub fn cycle_selected_note_duration(&mut self, track: usize, note_index: usize) -> bool {
        self.cycle_note_duration(track, note_index)
    }

    pub fn set_note_velocity(&mut self, track: usize, note_index: usize, velocity: f32) -> bool {
        let before = self.data();
        if !velocity.is_finite() {
            return false;
        }
        let Some(target) = self
            .patterns
            .get_mut(self.current_pattern)
            .and_then(|pattern| pattern.notes_by_track.get_mut(track))
            .and_then(|notes| notes.get_mut(note_index))
        else {
            return false;
        };
        target.velocity = velocity.clamp(0.05, 1.0);
        self.commit(before)
    }

    pub fn nudge_velocity(&mut self, track: usize, note_index: usize, delta: f32) -> bool {
        let Some(note) = self.track_notes(track).get(note_index).copied() else {
            return false;
        };
        self.set_note_velocity(track, note_index, note.velocity + delta)
    }

    pub fn toggle_note_at(
        &mut self,
        track: usize,
        tick: u32,
        frequency: f32,
        duration_ticks: u32,
        velocity: f32,
    ) -> bool {
        if let Some(index) = self.find_note_at(track, tick) {
            self.remove_note(track, index)
        } else {
            self.add_note(track, tick, duration_ticks, frequency, velocity)
        }
    }

    pub fn set_track_preset(&mut self, track: usize, preset: FmPreset) -> bool {
        let before = self.data();
        let Some(target) = self.tracks.get_mut(track) else {
            return false;
        };
        target.patch = preset.patch();
        target.preset_index = FmPreset::ALL.iter().position(|p| *p == preset);
        target.patch_label = format!("{preset:?}");
        target.patch_id = preset_slug(preset);
        let new_id = target.patch_id.clone();
        for row in &mut self.pattern_patch_ids {
            if track < row.len() {
                row[track] = new_id.clone();
            }
        }
        self.commit(before)
    }

    pub fn set_track_patch(&mut self, track: usize, patch: FmPatch) -> bool {
        let before = self.data();
        let matched = FmPreset::ALL
            .iter()
            .position(|preset| preset.patch() == patch);
        let label = match matched {
            Some(index) => format!("{:?}", FmPreset::ALL[index]),
            None => "Custom".to_owned(),
        };
        let slug = match matched {
            Some(index) => preset_slug(FmPreset::ALL[index]),
            None => "custom".to_owned(),
        };
        let Some(target) = self.tracks.get_mut(track) else {
            return false;
        };
        target.patch = patch;
        target.preset_index = matched;
        target.patch_label = label;
        target.patch_id = slug;
        let new_id = target.patch_id.clone();
        for row in &mut self.pattern_patch_ids {
            if track < row.len() {
                row[track] = new_id.clone();
            }
        }
        self.commit(before)
    }

    pub fn set_track_lanes(&mut self, track: usize, lanes: u8) -> bool {
        let before = self.data();
        let Some(target) = self.tracks.get_mut(track) else {
            return false;
        };
        target.lanes = lanes.clamp(1, 8);
        self.commit(before)
    }

    pub fn set_track_muted(&mut self, track: usize, muted: bool) -> bool {
        let before = self.data();
        let Some(target) = self.tracks.get_mut(track) else {
            return false;
        };
        target.muted = muted;
        self.commit(before)
    }

    pub fn toggle_track_muted(&mut self, track: usize) -> bool {
        let muted = match self.tracks.get(track) {
            Some(track) => !track.muted,
            None => return false,
        };
        self.set_track_muted(track, muted)
    }

    pub fn toggle_track_solo(&mut self, track: usize) -> bool {
        let before = self.data();
        let Some(target) = self.tracks.get_mut(track) else {
            return false;
        };
        target.solo = !target.solo;
        self.commit(before)
    }

    pub fn set_active_track_count(&mut self, count: usize) -> bool {
        let before = self.data();
        self.active_track_count = count
            .clamp(MIN_ACTIVE_TRACKS, MAX_ACTIVE_TRACKS)
            .min(self.tracks.len().max(MIN_ACTIVE_TRACKS));
        self.commit(before)
    }

    pub fn set_tempo_bpm(&mut self, tempo_bpm: f32) -> bool {
        if !tempo_bpm.is_finite() {
            return false;
        }
        let before = self.data();
        self.tempo_bpm = tempo_bpm.clamp(1.0, 400.0);
        self.commit(before)
    }

    pub fn set_step_ticks(&mut self, step_ticks: u32) -> bool {
        let before = self.data();
        self.step_ticks = step_ticks.clamp(1, self.ticks_per_beat.max(1));
        self.commit(before)
    }

    pub fn set_loop_ticks(&mut self, pattern_index: usize, loop_ticks: u32) -> bool {
        let max_loop = self.ticks_per_beat.saturating_mul(64).max(64);
        let target = loop_ticks.clamp(1, max_loop);
        let Some(pattern) = self.patterns.get(pattern_index) else {
            return false;
        };
        for notes in &pattern.notes_by_track {
            for note in notes {
                if note.start_tick.saturating_add(note.duration_ticks) > target {
                    return false;
                }
            }
        }
        let before = self.data();
        self.patterns[pattern_index].loop_ticks = target;
        self.commit(before)
    }

    pub fn set_current_loop_ticks(&mut self, loop_ticks: u32) -> bool {
        self.set_loop_ticks(self.current_pattern, loop_ticks)
    }

    fn unique_pattern_id(&self, base: &str) -> String {
        if !self.patterns.iter().any(|pattern| pattern.id == base) {
            return base.to_owned();
        }
        let mut suffix = 2;
        loop {
            let candidate = format!("{base}-{suffix}");
            if !self.patterns.iter().any(|pattern| pattern.id == candidate) {
                return candidate;
            }
            suffix += 1;
        }
    }

    pub fn add_pattern(&mut self) -> usize {
        let before = self.data();
        let count = self.patterns.len() + 1;
        let id = self.unique_pattern_id(&format!("pattern-{count}"));
        let loop_ticks = self.current_pattern_ref().loop_ticks.max(1);
        let tracks_len = self.tracks.len();
        self.patterns.push(EditorPattern {
            name: format!("Pattern {count}"),
            id,
            loop_ticks,
            notes_by_track: vec![Vec::new(); tracks_len],
        });
        self.pattern_patch_ids.push(vec![String::new(); tracks_len]);
        self.current_pattern = self.patterns.len() - 1;
        let index = self.current_pattern;
        self.commit(before);
        index
    }

    pub fn duplicate_pattern(&mut self, pattern_index: usize) -> usize {
        let source = pattern_index.min(self.patterns.len().saturating_sub(1));
        let before = self.data();
        let mut cloned = self.patterns[source].clone();
        cloned.id = self.unique_pattern_id(&format!("{}-copy", cloned.id));
        cloned.name = format!("{} copy", cloned.name);
        self.patterns.push(cloned);
        let tracks_len = self.tracks.len();
        let row = self
            .pattern_patch_ids
            .get(source)
            .cloned()
            .unwrap_or_else(|| vec![String::new(); tracks_len]);
        let mut padded = vec![String::new(); tracks_len];
        for (i, slot) in padded.iter_mut().enumerate() {
            if let Some(v) = row.get(i) {
                *slot = v.clone();
            }
        }
        self.pattern_patch_ids.push(padded);
        self.current_pattern = self.patterns.len() - 1;
        let index = self.current_pattern;
        self.commit(before);
        index
    }

    pub fn duplicate_current_pattern(&mut self) -> usize {
        self.duplicate_pattern(self.current_pattern)
    }

    pub fn remove_pattern(&mut self, pattern_index: usize) -> bool {
        if self.patterns.len() <= 1 || pattern_index >= self.patterns.len() {
            return false;
        }
        let before = self.data();
        self.patterns.remove(pattern_index);
        if pattern_index < self.pattern_patch_ids.len() {
            self.pattern_patch_ids.remove(pattern_index);
        }
        let last = self.patterns.len() - 1;
        for section in &mut self.sections {
            if section.pattern_index == pattern_index {
                section.pattern_index = pattern_index.min(last);
            } else if section.pattern_index > pattern_index {
                section.pattern_index -= 1;
            }
            section.pattern_index = section.pattern_index.min(last);
            if let Some(mut variation) = section.variation_pattern_index {
                if variation == pattern_index {
                    section.variation_pattern_index = None;
                } else {
                    if variation > pattern_index {
                        variation -= 1;
                    }
                    section.variation_pattern_index = Some(variation.min(last));
                }
            }
        }
        self.current_pattern = self.current_pattern.min(last);
        self.commit(before)
    }

    pub fn select_pattern(&mut self, index: usize) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        let before = self.data();
        let len = self.patterns.len();
        self.current_pattern = index % len;
        self.commit(before)
    }

    pub fn step_pattern(&mut self, direction: i32) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        let len = self.patterns.len() as i64;
        let next = (self.current_pattern as i64 + i64::from(direction)).rem_euclid(len) as usize;
        self.select_pattern(next)
    }

    pub fn select_section(&mut self, index: usize) -> bool {
        if self.sections.is_empty() {
            return false;
        }
        let before = self.data();
        let len = self.sections.len();
        self.current_section = index % len;
        self.commit(before)
    }

    pub fn step_section(&mut self, direction: i32) -> bool {
        if self.sections.is_empty() {
            return false;
        }
        let len = self.sections.len() as i64;
        let next = (self.current_section as i64 + i64::from(direction)).rem_euclid(len) as usize;
        self.select_section(next)
    }

    pub fn add_section(&mut self) -> usize {
        let before = self.data();
        let number = self.sections.len() + 1;
        let pattern_index = self
            .current_pattern
            .min(self.patterns.len().saturating_sub(1));
        self.sections.push(EditorSection {
            name: format!("Section {number}"),
            pattern_index,
            repeats: 1,
            variation_pattern_index: None,
        });
        self.current_section = self.sections.len() - 1;
        let index = self.current_section;
        self.commit(before);
        index
    }

    pub fn remove_section(&mut self, section_index: usize) -> bool {
        if self.sections.len() <= 1 || section_index >= self.sections.len() {
            return false;
        }
        let before = self.data();
        self.sections.remove(section_index);
        self.current_section = self.current_section.min(self.sections.len() - 1);
        self.commit(before)
    }

    pub fn move_section_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.sections.len() {
            return false;
        }
        self.reorder_section(index, index - 1)
    }

    pub fn move_section_down(&mut self, index: usize) -> bool {
        if index + 1 >= self.sections.len() {
            return false;
        }
        self.reorder_section(index, index + 1)
    }

    pub fn reorder_section(&mut self, from: usize, to: usize) -> bool {
        if from >= self.sections.len() || to >= self.sections.len() || from == to {
            return false;
        }
        let before = self.data();
        let section = self.sections.remove(from);
        self.sections.insert(to, section);
        if self.current_section == from {
            self.current_section = to;
        } else if from < self.current_section && to >= self.current_section {
            self.current_section -= 1;
        } else if from > self.current_section && to <= self.current_section {
            self.current_section += 1;
        }
        self.commit(before)
    }

    pub fn set_section_pattern(&mut self, section_index: usize, pattern_index: usize) -> bool {
        if pattern_index >= self.patterns.len() {
            return false;
        }
        let before = self.data();
        let Some(section) = self.sections.get_mut(section_index) else {
            return false;
        };
        section.pattern_index = pattern_index;
        self.commit(before)
    }

    pub fn cycle_section_pattern(&mut self, section_index: usize, direction: i32) -> bool {
        let len = self.patterns.len();
        let Some(section) = self.sections.get(section_index) else {
            return false;
        };
        if len == 0 {
            return false;
        }
        let next =
            (section.pattern_index as i64 + i64::from(direction)).rem_euclid(len as i64) as usize;
        self.set_section_pattern(section_index, next)
    }

    pub fn set_section_repeats(&mut self, section_index: usize, repeats: u32) -> bool {
        let before = self.data();
        let Some(section) = self.sections.get_mut(section_index) else {
            return false;
        };
        section.repeats = repeats.clamp(1, 16);
        self.commit(before)
    }

    pub fn set_section_variation(
        &mut self,
        section_index: usize,
        variation: Option<usize>,
    ) -> bool {
        if let Some(index) = variation
            && index >= self.patterns.len()
        {
            return false;
        }
        let before = self.data();
        let Some(section) = self.sections.get_mut(section_index) else {
            return false;
        };
        section.variation_pattern_index = variation;
        self.commit(before)
    }

    pub fn cycle_section_variation(&mut self, section_index: usize, direction: i32) -> bool {
        let count = self.patterns.len();
        let Some(section) = self.sections.get(section_index) else {
            return false;
        };
        let states = count + 1;
        let current = match section.variation_pattern_index {
            None => 0,
            Some(index) => index + 1,
        };
        let next = (current as i64 + i64::from(direction)).rem_euclid(states as i64) as usize;
        let variation = if next == 0 { None } else { Some(next - 1) };
        self.set_section_variation(section_index, variation)
    }

    pub fn set_loop_form(&mut self, loop_form: bool) -> bool {
        let before = self.data();
        self.loop_form = loop_form;
        self.commit(before)
    }

    pub fn toggle_loop_form(&mut self) -> bool {
        self.set_loop_form(!self.loop_form)
    }

    pub fn cycle_transition_boundary(&mut self, direction: i32) -> bool {
        const BOUNDARIES: [TransitionBoundary; 3] = [
            TransitionBoundary::LoopBoundary,
            TransitionBoundary::SectionBoundary,
            TransitionBoundary::Immediate,
        ];
        let current = BOUNDARIES
            .iter()
            .position(|boundary| *boundary == self.transitions.boundary)
            .unwrap_or(0);
        let next = (current as i64 + i64::from(direction)).rem_euclid(3) as usize;
        let before = self.data();
        self.transitions.boundary = BOUNDARIES[next];
        self.commit(before)
    }

    pub fn set_transition_boundary(&mut self, boundary: TransitionBoundary) -> bool {
        let before = self.data();
        self.transitions.boundary = boundary;
        self.commit(before)
    }

    pub fn set_transition_crossfade(&mut self, seconds: f32) -> bool {
        if !seconds.is_finite() {
            return false;
        }
        let before = self.data();
        self.transitions.crossfade_seconds = seconds.clamp(0.0, 5.0);
        self.commit(before)
    }

    pub fn toggle_preserve_timing(&mut self) -> bool {
        let before = self.data();
        self.transitions.preserve_timing = !self.transitions.preserve_timing;
        self.commit(before)
    }

    pub fn patch_slot_mapping(&self) -> (Vec<FmPatch>, Vec<u8>) {
        let active = self.active_track_count.min(self.tracks.len());
        let mut slots: Vec<FmPatch> = Vec::new();
        let mut mapping = vec![0_u8; self.tracks.len()];
        for (index, track) in self.tracks.iter().enumerate().take(active) {
            let slot = slots.iter().position(|patch| *patch == track.patch);
            let slot = match slot {
                Some(slot) => slot,
                None => {
                    if slots.len() >= MAX_PATCH_SLOTS {
                        0
                    } else {
                        slots.push(track.patch);
                        slots.len() - 1
                    }
                }
            };
            mapping[index] = slot.min(MAX_PATCH_SLOTS - 1) as u8;
        }
        (slots, mapping)
    }

    pub fn build_patch_slots(&self) -> Vec<FmPatch> {
        self.patch_slot_mapping().0
    }

    pub fn track_is_audible(&self, track: usize, respect_mute_solo: bool) -> bool {
        if track >= self.active_track_count {
            return false;
        }
        if !respect_mute_solo {
            return true;
        }
        let meta = &self.tracks[track];
        let active = self.active_track_count.min(self.tracks.len());
        let has_solo = self.tracks[..active].iter().any(|t| t.solo);
        if has_solo {
            meta.solo && !meta.muted
        } else {
            !meta.muted
        }
    }

    pub fn build_pattern_score(
        &self,
        pattern_index: usize,
        respect_mute_solo: bool,
    ) -> Result<Score, Vec<String>> {
        let Some(pattern) = self.patterns.get(pattern_index) else {
            return Err(vec![format!("pattern index {pattern_index} out of bounds")]);
        };
        let mut errors = Vec::new();
        if !self.tempo_bpm.is_finite() || !(1.0..=400.0).contains(&self.tempo_bpm) {
            errors.push(format!("tempo_bpm {} outside 1..=400", self.tempo_bpm));
        }
        if self.ticks_per_beat == 0 {
            errors.push("ticks_per_beat must be positive".to_owned());
        }
        if pattern.loop_ticks == 0 {
            errors.push(format!(
                "pattern[{pattern_index}] loop_ticks must be positive"
            ));
        }
        if pattern.notes_by_track.len() < self.tracks.len() {
            errors.push(format!(
                "pattern[{pattern_index}] notes_by_track length {} < tracks {}",
                pattern.notes_by_track.len(),
                self.tracks.len()
            ));
        }
        let (slots, track_slots) = self.patch_slot_mapping();
        if slots.len() > MAX_PATCH_SLOTS {
            errors.push(format!("too many patch slots: {}", slots.len()));
        }
        let audible: Vec<usize> = (0..self.active_track_count.min(self.tracks.len()))
            .filter(|&track| self.track_is_audible(track, respect_mute_solo))
            .collect();
        if audible.is_empty() {
            errors.push("no audible tracks (all active tracks muted or outside solo)".to_owned());
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut compiled_tracks = Vec::with_capacity(audible.len());
        for index in audible {
            let meta = &self.tracks[index];
            let notes = &pattern.notes_by_track[index];
            match Track::from_patch_slot(meta.channel, track_slots[index], notes, meta.lanes) {
                Ok(track) => compiled_tracks.push(track),
                Err(error) => errors.push(format!("track[{index}] {}: {error}", meta.name)),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let score = Score {
            tempo_bpm: self.tempo_bpm,
            ticks_per_beat: self.ticks_per_beat,
            loop_ticks: pattern.loop_ticks,
            tracks: compiled_tracks,
        };
        score.validate().map_err(|errs| {
            errs.into_iter()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
        })?;
        Ok(score)
    }

    pub fn build_song_form(
        &self,
        respect_mute_solo: bool,
    ) -> Result<(SongForm, Vec<FmPatch>), Vec<String>> {
        let mut patterns = Vec::with_capacity(self.patterns.len());
        let mut errors = Vec::new();
        for index in 0..self.patterns.len() {
            match self.build_pattern_score(index, respect_mute_solo) {
                Ok(score) => patterns.push(score),
                Err(pattern_errors) => {
                    for error in pattern_errors {
                        errors.push(format!("pattern[{index}]: {error}"));
                    }
                }
            }
        }
        let (slots, _) = self.patch_slot_mapping();
        if slots.len() > MAX_PATCH_SLOTS {
            errors.push(format!(
                "patch slot count {} exceeds {}",
                slots.len(),
                MAX_PATCH_SLOTS
            ));
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let sections = self
            .sections
            .iter()
            .map(|section| FormSection {
                name: section.name.clone(),
                pattern_index: section.pattern_index,
                repeats: section.repeats,
                variation_pattern_index: section.variation_pattern_index,
            })
            .collect();
        let form = SongForm {
            tempo_bpm: self.tempo_bpm,
            ticks_per_beat: self.ticks_per_beat,
            patterns,
            sections,
            loop_form: self.loop_form,
        };
        form.validate().map_err(|errs| {
            errs.into_iter()
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
        })?;
        Ok((form, slots))
    }

    pub fn apply_transition_to_sequencer(
        &self,
        seq: &mut Sequencer,
        target_section: usize,
    ) -> Result<(), String> {
        if target_section >= self.sections.len() {
            return Err(format!("target section {target_section} out of bounds"));
        }
        let (mut form, slots) = self.build_song_form(true).map_err(|errs| errs.join("; "))?;
        seq.set_patch_slots(&slots)
            .map_err(|error| error.to_string())?;
        match self.transitions.boundary {
            TransitionBoundary::LoopBoundary => seq
                .switch_form_at_loop(form)
                .map_err(|error| error.to_string()),
            TransitionBoundary::SectionBoundary => {
                if target_section >= seq.form().sections.len() {
                    form.sections.rotate_left(target_section);
                    return seq
                        .switch_form_at_loop(form)
                        .map_err(|error| error.to_string());
                }
                seq.switch_section_at_boundary(target_section)
                    .map_err(|error| error.to_string())
            }
            TransitionBoundary::Immediate => {
                form.sections.rotate_left(target_section);
                let replacement = Box::new(
                    Sequencer::from_form_with_patches(
                        form,
                        &slots,
                        DEFAULT_SEQUENCER_VOICES,
                        self.sample_rate,
                    )
                    .map_err(|error| error.to_string())?,
                );
                *seq = *replacement;
                Ok(())
            }
        }
    }
}

pub fn note_on_frequencies(score: &Score) -> Vec<f32> {
    let mut frequencies = Vec::new();
    for track in &score.tracks {
        for timed in &track.instructions {
            match timed.instruction {
                MusicInstruction::NoteOn { frequency, .. }
                | MusicInstruction::NoteOnLane { frequency, .. } => frequencies.push(frequency),
                _ => {}
            }
        }
    }
    frequencies
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples_for_ticks(ticks: u32, tpb: u32, bpm: f32) -> usize {
        ((ticks as f64) / (tpb as f64) * (60.0 / bpm as f64) * 48_000.0).ceil() as usize
    }

    #[test]
    fn note_crud_clamps_to_loop_and_validates_score() {
        let mut project = EditorProject::demo_project_8_tracks();
        let before_len = project.track_notes(0).len();
        assert!(project.add_note(0, 10_000, 500, 440.0, 0.7));
        let notes = project.track_notes(0);
        assert_eq!(notes.len(), before_len + 1);
        let added = notes[notes.len() - 1];
        let loop_ticks = project.current_pattern_ref().loop_ticks;
        assert!(added.start_tick < loop_ticks);
        assert!(added.start_tick + added.duration_ticks <= loop_ticks);
        assert!(
            project
                .build_pattern_score(project.current_pattern, false)
                .is_ok()
        );

        let index = notes.len() - 1;
        assert!(project.move_note(0, index, 12, 440.0));
        assert!(project.set_note_duration(0, index, 100_000));
        let updated = project.track_notes(0)[index];
        assert!(updated.start_tick + updated.duration_ticks <= loop_ticks);

        assert!(project.move_note(0, index, u32::MAX, 50_000.0));
        let moved = project.track_notes(0)[index];
        assert!(moved.start_tick < loop_ticks);
        assert!(moved.start_tick + moved.duration_ticks <= loop_ticks);
        assert!(moved.frequency <= MAX_NOTE_FREQUENCY);

        assert!(project.set_note_velocity(0, index, 5.0));
        assert_eq!(project.track_notes(0)[index].velocity, 1.0);
        assert!(project.nudge_velocity(0, index, -0.25));
        assert!((project.track_notes(0)[index].velocity - 0.75).abs() < 1e-5);

        let count = project.track_notes(0).len();
        assert!(project.remove_note(0, index));
        assert_eq!(project.track_notes(0).len(), count - 1);
        assert!(!project.remove_note(0, 99_999));

        assert!(!project.set_loop_ticks(0, 24));
        assert_eq!(project.current_pattern_ref().loop_ticks, loop_ticks);
    }

    #[test]
    fn polyphonic_chord_builds_score_and_renders_sound() {
        let mut project = EditorProject::default_project();
        let track = 2;
        project.set_track_lanes(track, 4);
        project.remove_note(track, 0);
        // Clear all existing notes on this track in the current pattern for a clean chord.
        while !project.track_notes(track).is_empty() {
            assert!(project.remove_note(track, 0));
        }
        assert!(project.add_note(track, 0, 96, 261.63, 0.8));
        assert!(project.add_note(track, 0, 96, 329.63, 0.8));
        assert!(project.add_note(track, 0, 96, 392.0, 0.8));
        assert!(project.add_note(track, 48, 96, 493.88, 0.75));

        let score = project
            .build_pattern_score(project.current_pattern, true)
            .unwrap();
        score.validate().unwrap();
        let lanes_notes = score
            .tracks
            .iter()
            .flat_map(|t| t.instructions.iter())
            .filter(|timed| matches!(timed.instruction, MusicInstruction::NoteOnLane { .. }))
            .count();
        assert!(lanes_notes >= 4);

        let (form, patches) = project.build_song_form(true).unwrap();
        let mut sequencer =
            Box::new(Sequencer::from_form_with_patches(form, &patches, 24, 48_000).unwrap());
        let mut buffer = vec![0.0_f32; 12_000];
        sequencer.render(&mut buffer);
        assert!(sequencer.notes_started() >= 4);
        let peak = buffer.iter().fold(0.0_f32, |acc, s| acc.max(s.abs()));
        assert!(peak > 0.02, "expected chord sound, peak={peak}");
        assert!(buffer.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn eight_distinct_patches_slots_mapping_and_pcm_change() {
        let project = EditorProject::demo_project_8_tracks();
        assert_eq!(project.tracks.len(), 8);
        assert_eq!(project.active_track_count, 8);
        for track in 0..8 {
            assert!(
                !project.track_notes(track).is_empty(),
                "track {track} has notes"
            );
        }
        for a in 0..8 {
            for b in (a + 1)..8 {
                assert_ne!(project.tracks[a].patch, project.tracks[b].patch);
            }
        }
        assert!(project.patterns.len() >= 2);
        assert_ne!(
            project.patterns[0].notes_by_track,
            project.patterns[1].notes_by_track
        );
        assert!(project.sections.len() >= 2);
        assert!(
            project
                .sections
                .iter()
                .any(|s| s.variation_pattern_index.is_some())
        );
        assert!(project.loop_form);

        let slots = project.build_patch_slots();
        assert_eq!(slots.len(), 8);
        let score = project.build_pattern_score(0, false).unwrap();
        for track in &score.tracks {
            let expected_slot = project
                .tracks
                .iter()
                .position(|t| t.channel == track.channel)
                .unwrap();
            let slot_instr = track.instructions.iter().find_map(|t| match t.instruction {
                MusicInstruction::ProgramSlot { channel, slot } => Some((channel, slot)),
                _ => None,
            });
            assert_eq!(slot_instr, Some((track.channel, expected_slot as u8)));
            assert_eq!(slots[expected_slot], project.tracks[expected_slot].patch);
        }

        let (form, patches) = project.build_song_form(false).unwrap();
        let mut seq_a = Box::new(
            Sequencer::from_form_with_patches(form.clone(), &patches, 24, 48_000).unwrap(),
        );
        let mut pcm_a = vec![0.0_f32; 32_000];
        seq_a.render(&mut pcm_a);
        assert!(pcm_a.iter().any(|s| *s != 0.0));

        let mut changed = project.clone();
        assert!(changed.set_track_preset(2, FmPreset::Pad));
        assert_eq!(changed.tracks[2].patch, FmPreset::Pad.patch());
        let (form_b, patches_b) = changed.build_song_form(false).unwrap();
        let mut seq_b =
            Box::new(Sequencer::from_form_with_patches(form_b, &patches_b, 24, 48_000).unwrap());
        let mut pcm_b = vec![0.0_f32; 32_000];
        seq_b.render(&mut pcm_b);
        let diff_energy: f32 = pcm_a
            .iter()
            .zip(pcm_b.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        let differing = pcm_a
            .iter()
            .zip(pcm_b.iter())
            .filter(|(a, b)| (*a - *b).abs() > 1e-3)
            .count();
        assert!(
            diff_energy > 0.5 && differing > 5_000,
            "diff_energy={diff_energy} differing={differing}"
        );
    }

    #[test]
    fn sections_order_repeats_variation_and_transitions_work() {
        let mut project = EditorProject::demo_project_8_tracks();
        let before_count = project.sections.len();
        let added = project.add_section();
        assert_eq!(added, before_count);
        assert_eq!(project.sections.len(), before_count + 1);

        assert!(project.set_section_pattern(added, 1));
        assert!(project.set_section_repeats(added, 3));
        assert!(project.set_section_variation(added, Some(0)));
        assert!(project.cycle_section_variation(added, 1));

        assert!(project.reorder_section(added, 0));
        assert_eq!(project.sections[0].pattern_index, 1);
        assert!(project.move_section_down(0));
        assert_eq!(project.sections[1].repeats, 3);
        assert_eq!(project.sections[1].name, format!("Section {}", added + 1));

        let names_before: Vec<String> = project.sections.iter().map(|s| s.name.clone()).collect();
        assert!(project.move_section_up(1));
        let names_after: Vec<String> = project.sections.iter().map(|s| s.name.clone()).collect();
        assert_ne!(names_before, names_after);

        // Reorder so target section sits at index 1 and jump to it.
        let (form, patches) = project.build_song_form(true).unwrap();
        assert!(form.validate().is_ok());
        assert_eq!(form.sections.len(), project.sections.len());
        for (fs, es) in form.sections.iter().zip(project.sections.iter()) {
            assert_eq!(fs.name, es.name);
            assert_eq!(fs.repeats, es.repeats.max(1));
            assert_eq!(fs.pattern_index, es.pattern_index);
            assert_eq!(fs.variation_pattern_index, es.variation_pattern_index);
        }
        let _accepted =
            Box::new(Sequencer::from_form_with_patches(form, &patches, 24, 48_000).unwrap());
        assert!(project.set_tempo_bpm(300.0));
        let (short_form, short_patches) = project.build_song_form(true).unwrap();
        let mut short_seq = Box::new(
            Sequencer::from_form_with_patches(short_form, &short_patches, 24, 48_000).unwrap(),
        );
        let loop_samples =
            samples_for_ticks(project.current_pattern_ref().loop_ticks, 96, 300.0) + 8_192;

        project.transitions.boundary = TransitionBoundary::LoopBoundary;
        let switches_before = short_seq.switch_count();
        project
            .apply_transition_to_sequencer(&mut short_seq, 1)
            .unwrap();
        let mut buf = vec![0.0_f32; 4096];
        let mut rendered = 0;
        while rendered < loop_samples {
            short_seq.render(&mut buf);
            rendered += buf.len();
        }
        assert!(short_seq.switch_count() > switches_before);

        project.transitions.boundary = TransitionBoundary::SectionBoundary;
        let section_switches_before = short_seq.section_switch_count();
        project
            .apply_transition_to_sequencer(&mut short_seq, 2)
            .unwrap();
        rendered = 0;
        while rendered < loop_samples {
            short_seq.render(&mut buf);
            rendered += buf.len();
        }
        assert!(short_seq.section_switch_count() > section_switches_before);
        assert_eq!(short_seq.section_index(), 2);

        project.transitions.boundary = TransitionBoundary::Immediate;
        project
            .apply_transition_to_sequencer(&mut short_seq, 1)
            .unwrap();
        assert_eq!(short_seq.section_index(), 0);
        assert_eq!(
            short_seq.form().sections[short_seq.section_index()].name,
            project.sections[1].name
        );
        short_seq.render(&mut buf);
        assert!(buf.iter().any(|s| s.is_finite()));

        // switch_at_loop on a standalone score also increments switch_count.
        let score = project.build_pattern_score(0, true).unwrap();
        let legacy_form = SongForm::from_score(score.clone());
        let legacy_patches = project.build_patch_slots();
        let mut legacy_seq = Box::new(
            Sequencer::from_form_with_patches(legacy_form, &legacy_patches, 16, 48_000).unwrap(),
        );
        legacy_seq.switch_at_loop(score).unwrap();
        let mut sbuf = vec![0.0_f32; 4096];
        let mut left = samples_for_ticks(
            project.current_pattern_ref().loop_ticks,
            96,
            project.tempo_bpm,
        ) + 4_096;
        while left > 0 {
            legacy_seq.render(&mut sbuf);
            left = left.saturating_sub(sbuf.len());
        }
        assert!(legacy_seq.switch_count() > 0);
    }

    #[test]
    fn mute_and_solo_filter_compiled_instructions() {
        let mut project = EditorProject::demo_project_8_tracks();
        let target_track = 2;
        let channel = project.tracks[target_track].channel;
        let unique_freq = 2_777.0;
        project.clear_notes_for_test(target_track);
        assert!(project.add_note(target_track, 0, 96, unique_freq, 0.9));
        assert!(project.set_track_muted(target_track, true));

        let muted_score = project.build_pattern_score(0, true).unwrap();
        let present = muted_score.tracks.iter().any(|t| {
            t.channel == channel
                && t.instructions.iter().any(|i| match i.instruction {
                    MusicInstruction::NoteOn { frequency, .. }
                    | MusicInstruction::NoteOnLane { frequency, .. } => {
                        (frequency - unique_freq).abs() < 0.01
                    }
                    _ => false,
                })
        });
        assert!(
            !present,
            "muted track must not emit NoteOn for its unique frequency"
        );

        assert!(project.set_track_muted(target_track, false));
        assert!(project.toggle_track_solo(target_track));
        let solo_score = project.build_pattern_score(0, true).unwrap();
        for track in &solo_score.tracks {
            assert_eq!(track.channel, channel, "only solo track should sound");
        }
        assert!(note_on_frequencies(&solo_score).contains(&unique_freq));

        let unfiltered = project.build_pattern_score(0, false).unwrap();
        assert!(unfiltered.tracks.len() >= 8);
    }

    #[test]
    fn undo_redo_restores_exact_project_and_empty_returns_false() {
        let mut project = EditorProject::demo_project_8_tracks();
        assert!(!project.undo());
        assert!(!project.redo());
        let initial = serde_json::to_string(&project).unwrap();

        assert!(project.add_note(1, 720, 24, 600.0, 0.5));
        let added_index = project.track_notes(1).len() - 1;
        assert!(project.move_note(1, added_index, 600, 650.0));
        assert!(project.set_note_duration(1, added_index, 48));
        assert!(project.set_tempo_bpm(155.0));
        assert!(project.set_track_preset(4, FmPreset::Reed));
        let sec = project.add_section();
        assert!(project.reorder_section(sec, 0));

        let after_mutations = serde_json::to_string(&project).unwrap();
        assert_ne!(initial, after_mutations);

        let mut undone = 0;
        while project.undo() {
            undone += 1;
        }
        assert!(undone >= 6, "expected >=6 undoable mutations, got {undone}");
        assert_eq!(serde_json::to_string(&project).unwrap(), initial);
        assert!(!project.undo());

        for _ in 0..undone {
            assert!(project.redo());
        }
        assert_eq!(serde_json::to_string(&project).unwrap(), after_mutations);
        assert!(!project.redo());

        let json = serde_json::to_string(&project).unwrap();
        let restored: EditorProject = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, project);
        assert!(!restored.can_undo());
    }

    #[test]
    fn ticks_for_beats_triplets_dotted_and_tempo_band() {
        let project = EditorProject::demo_project_8_tracks();
        let score = project.build_pattern_score(0, true).unwrap();
        assert_eq!(score.ticks_per_beat, 96);
        assert_eq!(score.ticks_for_beats(1, 3), 32);
        assert_eq!(score.ticks_for_beats(2, 3), 64);
        assert_eq!(score.ticks_for_beats(3, 4), 72);
        assert_eq!(score.ticks_for_beats(3, 2), 144);
        assert_eq!(score.ticks_for_beats(1, 2), 48);

        assert!(project.is_energetic_tempo());
        let mut p = project;
        assert!(p.set_tempo_bpm(120.0));
        assert!(p.is_energetic_tempo());
        assert!(p.set_tempo_bpm(180.0));
        assert!(p.is_energetic_tempo());
        assert!(p.set_tempo_bpm(119.0));
        assert!(!p.is_energetic_tempo());
        assert!(p.set_tempo_bpm(181.0));
        assert!(!p.is_energetic_tempo());
        assert!(p.set_tempo_bpm(0.2));
        assert_eq!(p.tempo_bpm, 1.0);
        assert!(p.set_tempo_bpm(900.0));
        assert_eq!(p.tempo_bpm, 400.0);
    }

    #[test]
    fn note_off_at_exact_loop_boundary_is_valid() {
        let mut project = EditorProject::demo_project_8_tracks();
        let track = 1;
        let count = project.track_notes(track).len();
        for i in (0..count).rev() {
            assert!(project.remove_note(track, i));
        }
        let loop_ticks = project.current_pattern_ref().loop_ticks;
        assert!(project.add_note(track, loop_ticks - 24, 24, 330.0, 0.8));
        let score = project.build_pattern_score(0, true).unwrap();
        assert!(score.validate().is_ok());
        assert!(score.tracks.iter().any(|t| t.instructions.iter().any(|i| {
            i.tick == loop_ticks && matches!(i.instruction, MusicInstruction::NoteOffLane { .. })
        })));
    }

    #[test]
    fn pattern_and_section_removal_keep_form_valid() {
        let mut project = EditorProject::demo_project_8_tracks();
        assert!(project.remove_pattern(0));
        assert!(
            project
                .sections
                .iter()
                .all(|s| s.pattern_index < project.patterns.len())
        );
        assert!(project.sections.iter().all(|s| {
            s.variation_pattern_index
                .is_none_or(|v| v < project.patterns.len())
        }));
        assert!(!project.remove_pattern(0));
        project.patterns.push(EditorPattern {
            id: "temp".into(),
            name: "Temp".into(),
            loop_ticks: project.current_pattern_ref().loop_ticks,
            notes_by_track: vec![Vec::new(); project.tracks.len()],
        });
        project.patterns[0].notes_by_track[0] = project.patterns[1].notes_by_track[0].clone();
        project.patterns[0].notes_by_track[1] = project.patterns[1].notes_by_track[1].clone();
        let extra = project.add_pattern();
        let idx = project.duplicate_pattern(0);
        assert_ne!(project.patterns[extra].id, project.patterns[idx].id);
        assert!(project.remove_pattern(extra));
        let mut all_removed_sections_ok = true;
        while project.sections.len() > 1 {
            all_removed_sections_ok &= project.remove_section(project.sections.len() - 1);
        }
        assert!(all_removed_sections_ok);
        assert!(!project.remove_section(0));
    }

    impl EditorProject {
        fn clear_notes_for_test(&mut self, track: usize) {
            while !self.track_notes(track).is_empty() {
                let _ = self.remove_note(track, 0);
            }
            self.clear_history();
        }
    }
}
