use std::path::PathBuf;

use serde::Serialize;
use syringa_p::audio::{AudioWorkerStatsSnapshot, CallbackBlockStats, OutputMetricsSnapshot};
use syringa_p::input::{Input, MouseButton};
use syringa_p::physics::Vec2;

use crate::NativeLiveSnapshot;
use crate::pointer::PointerTarget;
use crate::{
    EditorApp, EditorPanel, FxMixerParam, OverviewGraphPage, PatchInspectorScope, PatchParam,
};

#[derive(Debug, Clone, Copy)]
enum OperationKind {
    Click(MouseButton),
    Drag {
        delta: Vec2,
        shift: bool,
        cancel: bool,
    },
    Wheel {
        delta: Vec2,
        shift: bool,
    },
}

#[derive(Debug, Clone, Copy)]
enum Prepare {
    None,
    PatchAttack,
    PatchMatrix,
    PatchLibrary,
    Capability,
    SequencerAdd,
    SequencerNote,
    SequencerCancel,
    FxVolume,
    FxMute,
    FxBypass,
    OverviewRows,
    ResourceAdd,
    ResourceRemove,
    ResourceSave,
    ResourceRevert,
    ResourceClose,
    Timeline,
}

#[derive(Debug, Clone, Copy)]
enum Expected {
    Changed,
    Saved,
    ProjectSame,
    PatchSame,
    GraphSame,
}

#[derive(Clone, Copy)]
struct Operation {
    name: &'static str,
    target: PointerTarget,
    kind: OperationKind,
    prepare: Prepare,
    expected: Expected,
}

impl Operation {
    fn new(
        name: &'static str,
        target: PointerTarget,
        kind: OperationKind,
        prepare: Prepare,
    ) -> Self {
        Self {
            name,
            target,
            kind,
            prepare,
            expected: Expected::Changed,
        }
    }

    fn cancel(mut self, expected: Expected) -> Self {
        self.expected = expected;
        self
    }

    fn expecting(mut self, expected: Expected) -> Self {
        self.expected = expected;
        self
    }
}

#[derive(Default)]
struct Fingerprint {
    full: String,
    project: String,
    patch: String,
    graph: String,
}

impl Fingerprint {
    fn capture(app: &EditorApp) -> Self {
        let state = &app.state;
        let graph = format!(
            "{:?}|{:?}|{:?}|{}",
            state.graph_view.mode,
            state.graph_view.cursor,
            state.graph_view.page,
            state.graph_view.live_window_seconds
        );
        Self {
            full: serde_json::to_string(&(
                state.panel.title(),
                state.selected_row,
                state.cursor_track,
                state.cursor_tick,
                state.grid_visible_steps,
                &state.project,
                state.inspector.patch,
                &state.sfx.resource,
                &state.fx_settings,
                state.muted,
                state.capability_activation_count,
                state.resource_browser,
                &state.active_resource_id,
                state.active_resource_dirty,
                graph.clone(),
            ))
            .unwrap_or_default(),
            project: serde_json::to_string(&state.project).unwrap_or_default(),
            patch: serde_json::to_string(&state.inspector.patch).unwrap_or_default(),
            graph,
        }
    }
}

#[derive(Clone, Serialize)]
pub struct OperationReport {
    name: String,
    target: String,
    hover_matched: bool,
    model_changed: bool,
}

#[derive(Serialize)]
pub struct PointerSmokeReport {
    pub operations: Vec<OperationReport>,
    pub native_audio_active: bool,
    pub callback_stats: Option<CallbackBlockStats>,
    pub output_metrics: Option<OutputMetricsSnapshot>,
    pub worker_stats: Option<AudioWorkerStatsSnapshot>,
    pub failure: Option<String>,
    pub report_path: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Hover,
    Execute,
    Move,
    Cancel,
    Release,
    Finish,
}

#[derive(Default)]
struct Operations(Vec<Operation>);

impl Operations {
    fn click(&mut self, name: &'static str, target: PointerTarget, prepare: Prepare) {
        self.0.push(Operation::new(
            name,
            target,
            OperationKind::Click(MouseButton::Left),
            prepare,
        ));
    }

    fn drag(&mut self, name: &'static str, target: PointerTarget, delta: Vec2, prepare: Prepare) {
        self.0.push(Operation::new(
            name,
            target,
            OperationKind::Drag {
                delta,
                shift: false,
                cancel: false,
            },
            prepare,
        ));
    }

    fn wheel(&mut self, name: &'static str, target: PointerTarget, delta: Vec2, prepare: Prepare) {
        self.0.push(Operation::new(
            name,
            target,
            OperationKind::Wheel {
                delta,
                shift: false,
            },
            prepare,
        ));
    }
}

pub struct PointerSmoke {
    operations: Vec<Operation>,
    index: usize,
    phase: Phase,
    input: Input,
    target: Option<PointerTarget>,
    origin: Vec2,
    before: Fingerprint,
    hover_matched: bool,
    reports: Vec<OperationReport>,
    edited_note: Option<(usize, u32)>,
    resource_tick: Option<u32>,
    failure: Option<String>,
    native_audio_active: bool,
    native_snapshot: Option<NativeLiveSnapshot>,
    native_worker_stats: Option<AudioWorkerStatsSnapshot>,
}

impl PointerSmoke {
    pub fn new(app: &mut EditorApp) -> Self {
        if !app.live.transport.is_playing() {
            app.transport_play_pause();
        }
        let mut operations = Operations::default();

        operations.click("tab Patches", PointerTarget::Tab(1), Prepare::None);
        let attack = PointerTarget::ParameterRow {
            panel: EditorPanel::Patches,
            row: 0,
        };
        operations.drag(
            "Patch attack drag",
            attack,
            Vec2::new(48.0, 0.0),
            Prepare::PatchAttack,
        );
        operations.wheel(
            "Patch attack wheel",
            attack,
            Vec2::new(0.0, 1.0),
            Prepare::PatchAttack,
        );
        operations.drag(
            "Patch matrix drag",
            PointerTarget::PatchMatrixCell { row: 2, col: 1 },
            Vec2::new(24.0, 0.0),
            Prepare::PatchMatrix,
        );
        operations.0.push(
            Operation::new(
                "Patch matrix cancel",
                PointerTarget::PatchMatrixCell { row: 2, col: 1 },
                OperationKind::Drag {
                    delta: Vec2::new(32.0, 0.0),
                    shift: false,
                    cancel: true,
                },
                Prepare::PatchMatrix,
            )
            .cancel(Expected::PatchSame),
        );
        operations.click(
            "Patch library load",
            PointerTarget::ParameterRow {
                panel: EditorPanel::Patches,
                row: 0,
            },
            Prepare::PatchLibrary,
        );

        operations.click("tab Sequencer", PointerTarget::Tab(2), Prepare::None);
        operations.click(
            "Sequencer add note",
            PointerTarget::SequencerCell { track: 7, tick: 0 },
            Prepare::SequencerAdd,
        );
        operations.drag(
            "Sequencer move note",
            PointerTarget::SequencerNote {
                track: 7,
                note_index: 0,
                tick: 0,
            },
            Vec2::new(48.0, 0.0),
            Prepare::SequencerNote,
        );
        operations.drag(
            "Sequencer duration drag",
            PointerTarget::SequencerDuration {
                track: 7,
                note_index: 0,
                tick: 0,
            },
            Vec2::new(48.0, 0.0),
            Prepare::SequencerNote,
        );
        operations.0.push(Operation::new(
            "Sequencer velocity drag",
            PointerTarget::SequencerNote {
                track: 7,
                note_index: 0,
                tick: 0,
            },
            OperationKind::Drag {
                delta: Vec2::new(0.0, -40.0),
                shift: true,
                cancel: false,
            },
            Prepare::SequencerNote,
        ));
        operations.wheel(
            "Sequencer wheel",
            PointerTarget::SequencerCell { track: 7, tick: 0 },
            Vec2::new(0.0, -1.0),
            Prepare::SequencerNote,
        );
        operations.0.push(
            Operation::new(
                "Sequencer cancel move",
                PointerTarget::SequencerNote {
                    track: 7,
                    note_index: 0,
                    tick: 0,
                },
                OperationKind::Drag {
                    delta: Vec2::new(96.0, 0.0),
                    shift: false,
                    cancel: true,
                },
                Prepare::SequencerCancel,
            )
            .cancel(Expected::ProjectSame),
        );

        operations.click("tab FX", PointerTarget::Tab(3), Prepare::None);
        operations.drag(
            "FX music volume drag",
            PointerTarget::ParameterRow {
                panel: EditorPanel::EffectsMixer,
                row: 0,
            },
            Vec2::new(48.0, 0.0),
            Prepare::FxVolume,
        );
        operations.wheel(
            "FX music volume wheel",
            PointerTarget::ParameterRow {
                panel: EditorPanel::EffectsMixer,
                row: 0,
            },
            Vec2::new(0.0, -1.0),
            Prepare::FxVolume,
        );
        operations.click(
            "FX master mute",
            PointerTarget::ParameterRow {
                panel: EditorPanel::EffectsMixer,
                row: 0,
            },
            Prepare::FxMute,
        );
        operations.click(
            "FX delay bypass",
            PointerTarget::ParameterRow {
                panel: EditorPanel::EffectsMixer,
                row: 0,
            },
            Prepare::FxBypass,
        );

        operations.click("tab SFX", PointerTarget::Tab(4), Prepare::None);
        operations.drag(
            "SFX frequency drag",
            PointerTarget::ParameterRow {
                panel: EditorPanel::SfxVoices,
                row: 0,
            },
            Vec2::new(48.0, 0.0),
            Prepare::None,
        );
        operations.wheel(
            "SFX frequency wheel",
            PointerTarget::ParameterRow {
                panel: EditorPanel::SfxVoices,
                row: 0,
            },
            Vec2::new(0.0, 1.0),
            Prepare::None,
        );

        operations.click("tab API Checklist", PointerTarget::Tab(5), Prepare::None);
        operations.click(
            "API capability apply",
            PointerTarget::ParameterRow {
                panel: EditorPanel::Capabilities,
                row: 0,
            },
            Prepare::None,
        );
        operations.wheel(
            "API capability wheel",
            PointerTarget::ParameterRow {
                panel: EditorPanel::Capabilities,
                row: 0,
            },
            Vec2::new(0.0, 1.0),
            Prepare::Capability,
        );

        operations.click(
            "Overview resource browser",
            PointerTarget::OverviewRow(15),
            Prepare::OverviewRows,
        );
        operations.wheel(
            "Resource browser wheel",
            PointerTarget::ResourceRow(0),
            Vec2::new(0.0, -1.0),
            Prepare::None,
        );
        if !app.state.resource_browser_items.is_empty() {
            operations.click(
                "Resource open",
                PointerTarget::ResourceRow(0),
                Prepare::None,
            );
            operations.click(
                "Resource mouse edit",
                PointerTarget::SequencerCell { track: 7, tick: 0 },
                Prepare::ResourceAdd,
            );
            operations.0.push(
                Operation::new(
                    "Resource Save click",
                    PointerTarget::ResourceRow(0),
                    OperationKind::Click(MouseButton::Left),
                    Prepare::ResourceSave,
                )
                .expecting(Expected::Saved),
            );
            operations.0.push(Operation::new(
                "Resource second edit",
                PointerTarget::SequencerCell { track: 7, tick: 0 },
                OperationKind::Click(MouseButton::Right),
                Prepare::ResourceRemove,
            ));
            operations.click(
                "Resource Revert click",
                PointerTarget::ResourceRow(0),
                Prepare::ResourceRevert,
            );
        }
        operations.click(
            "Resource Close click",
            PointerTarget::ResourceRow(0),
            Prepare::ResourceClose,
        );

        operations.click(
            "Overview timeline click",
            PointerTarget::OverviewTimeline,
            Prepare::Timeline,
        );
        operations.drag(
            "Overview timeline drag",
            PointerTarget::OverviewTimeline,
            Vec2::new(-96.0, 0.0),
            Prepare::Timeline,
        );
        operations.wheel(
            "Overview timeline wheel",
            PointerTarget::OverviewTimeline,
            Vec2::new(0.0, -1.0),
            Prepare::Timeline,
        );
        operations.0.push(Operation::new(
            "Overview timeline Shift zoom",
            PointerTarget::OverviewTimeline,
            OperationKind::Wheel {
                delta: Vec2::new(1.0, 0.0),
                shift: true,
            },
            Prepare::Timeline,
        ));
        operations.0.push(
            Operation::new(
                "Overview timeline cancel",
                PointerTarget::OverviewTimeline,
                OperationKind::Drag {
                    delta: Vec2::new(96.0, 0.0),
                    shift: false,
                    cancel: true,
                },
                Prepare::Timeline,
            )
            .cancel(Expected::GraphSame),
        );

        Self {
            operations: operations.0,
            index: 0,
            phase: Phase::Hover,
            input: Input::new(),
            target: None,
            origin: Vec2::ZERO,
            before: Fingerprint::default(),
            hover_matched: false,
            reports: Vec::new(),
            edited_note: None,
            resource_tick: None,
            failure: None,
            native_audio_active: app.native_audio_active,
            native_snapshot: app.native_live_snapshot().cloned(),
            native_worker_stats: app.native_worker_stats(),
        }
    }

    fn prepare(&mut self, app: &mut EditorApp, prepare: Prepare) {
        match prepare {
            Prepare::None => {}
            Prepare::PatchAttack => {
                app.state.inspector.scope = PatchInspectorScope::Operators;
                app.state.selected_row = app
                    .state
                    .inspector
                    .param_rows()
                    .iter()
                    .position(|param| *param == PatchParam::Attack)
                    .unwrap();
            }
            Prepare::PatchMatrix => app.state.inspector.scope = PatchInspectorScope::Matrix,
            Prepare::Capability => {
                app.state.panel = EditorPanel::Capabilities;
                app.state.selected_row = 0;
            }
            Prepare::PatchLibrary => {
                app.state.inspector.scope = PatchInspectorScope::Library;
                app.state.inspector.library_index = 1;
                app.state.selected_row = app
                    .state
                    .inspector
                    .param_rows()
                    .iter()
                    .position(|param| *param == PatchParam::LoadLibraryEntry)
                    .unwrap();
            }
            Prepare::SequencerAdd => app.state.panel = EditorPanel::Sequencer,
            Prepare::SequencerNote | Prepare::SequencerCancel => {
                app.state.panel = EditorPanel::Sequencer;
            }
            Prepare::FxVolume | Prepare::FxMute | Prepare::FxBypass => {
                let param = match prepare {
                    Prepare::FxVolume => FxMixerParam::MusicVolume,
                    Prepare::FxMute => FxMixerParam::MasterMute,
                    _ => FxMixerParam::DelayBypass,
                };
                app.state.selected_row = app
                    .state
                    .fx_settings
                    .param_rows()
                    .iter()
                    .position(|candidate| *candidate == param)
                    .unwrap();
            }
            Prepare::OverviewRows => {
                app.state.panel = EditorPanel::Overview;
                app.state.selected_row = 15;
            }
            Prepare::ResourceAdd | Prepare::ResourceRemove => {
                app.state.panel = EditorPanel::Sequencer;
            }
            Prepare::ResourceSave | Prepare::ResourceRevert | Prepare::ResourceClose => {
                app.state.panel = EditorPanel::Overview;
                app.state.resource_browser = true;
                let offset = match prepare {
                    Prepare::ResourceSave => 0,
                    Prepare::ResourceRevert => 1,
                    _ => 2,
                };
                app.state.selected_row = app.state.resource_browser_items.len() + offset;
            }
            Prepare::Timeline => {
                app.state.panel = EditorPanel::Overview;
                app.state.graph_view.page = OverviewGraphPage::TracksEffects;
            }
        }
    }

    fn target_for(&mut self, app: &EditorApp, operation: &Operation) -> PointerTarget {
        match operation.prepare {
            Prepare::PatchAttack => PointerTarget::ParameterRow {
                panel: EditorPanel::Patches,
                row: app.state.selected_row,
            },
            Prepare::PatchLibrary => PointerTarget::ParameterRow {
                panel: EditorPanel::Patches,
                row: app.state.selected_row,
            },
            Prepare::FxVolume | Prepare::FxMute | Prepare::FxBypass => {
                PointerTarget::ParameterRow {
                    panel: EditorPanel::EffectsMixer,
                    row: app.state.selected_row,
                }
            }
            Prepare::Capability => PointerTarget::ParameterRow {
                panel: EditorPanel::Capabilities,
                row: 0,
            },
            Prepare::SequencerAdd => {
                let step = app.state.project.step_ticks.max(1);
                let tick = (0..32)
                    .map(|index| index * step)
                    .find(|tick| app.state.project.find_note_at(7, *tick).is_none())
                    .unwrap_or(0);
                self.edited_note = Some((7, tick));
                PointerTarget::SequencerCell { track: 7, tick }
            }
            Prepare::SequencerNote | Prepare::SequencerCancel => {
                let (track, tick) = self.edited_note.unwrap_or((7, 0));
                let note_index = app.state.project.find_note_at(track, tick).unwrap_or(0);
                if matches!(operation.name, "Sequencer duration drag") {
                    PointerTarget::SequencerDuration {
                        track,
                        note_index,
                        tick,
                    }
                } else {
                    PointerTarget::SequencerNote {
                        track,
                        note_index,
                        tick,
                    }
                }
            }
            Prepare::ResourceAdd => {
                let step = app.state.project.step_ticks.max(1);
                let tick = (0..32)
                    .map(|index| index * step)
                    .find(|tick| app.state.project.find_note_at(7, *tick).is_none())
                    .unwrap_or(0);
                self.resource_tick = Some(tick);
                PointerTarget::SequencerCell { track: 7, tick }
            }
            Prepare::ResourceRemove => {
                let track = 7;
                let tick = self.resource_tick.unwrap_or(0);
                PointerTarget::SequencerNote {
                    track,
                    note_index: app.state.project.find_note_at(track, tick).unwrap_or(0),
                    tick,
                }
            }
            Prepare::ResourceSave | Prepare::ResourceRevert | Prepare::ResourceClose => {
                let offset = match operation.prepare {
                    Prepare::ResourceSave => 0,
                    Prepare::ResourceRevert => 1,
                    _ => 2,
                };
                PointerTarget::ResourceRow(app.state.resource_browser_items.len() + offset)
            }
            _ => operation.target,
        }
    }

    fn handle(&mut self, app: &mut EditorApp) -> Result<(), String> {
        app.handle_input(&self.input.snapshot()).map(|_| ())
    }

    pub fn update(&mut self, app: &mut EditorApp) -> Result<bool, String> {
        let result = self.update_inner(app);
        self.native_snapshot = app.native_live_snapshot().cloned();
        self.native_worker_stats = app.native_worker_stats();
        if let Err(error) = &result {
            self.failure = Some(error.clone());
        }
        result
    }

    fn update_inner(&mut self, app: &mut EditorApp) -> Result<bool, String> {
        let Some(operation) = self.operations.get(self.index).copied() else {
            return Ok(true);
        };
        match self.phase {
            Phase::Hover => {
                self.prepare(app, operation.prepare);
                self.handle(app)?;
                let target = self.target_for(app, &operation);
                self.target = Some(target);
                let rect = app
                    .pointer
                    .zone_rect(target)
                    .ok_or_else(|| format!("{}: missing zone for {target:?}", operation.name))?;
                self.origin = if matches!(target, PointerTarget::SequencerNote { .. }) {
                    Vec2::new(
                        rect.min.x + (rect.max.x - rect.min.x) * 0.1,
                        (rect.min.y + rect.max.y) * 0.5,
                    )
                } else {
                    (rect.min + rect.max) * 0.5
                };
                self.input.set_cursor_inside(true);
                self.input.set_cursor_position(self.origin);
                self.handle(app)?;
                self.hover_matched = app.pointer.hovered() == Some(target);
                if !self.hover_matched {
                    return Err(format!(
                        "{}: hover did not match {target:?}",
                        operation.name
                    ));
                }
                self.before = Fingerprint::capture(app);
                self.phase = Phase::Execute;
            }
            Phase::Execute => match operation.kind {
                OperationKind::Click(button) => {
                    self.input.set_mouse_button(button, true);
                    self.handle(app)?;
                    self.phase = Phase::Release;
                }
                OperationKind::Drag { shift, .. } => {
                    self.input.set_key(syringa_p::input::Key::ShiftLeft, shift);
                    self.input.set_mouse_button(MouseButton::Left, true);
                    self.handle(app)?;
                    self.phase = Phase::Move;
                }
                OperationKind::Wheel { delta, shift } => {
                    self.input.set_key(syringa_p::input::Key::ShiftLeft, shift);
                    self.input.add_wheel_delta(delta);
                    self.handle(app)?;
                    self.input.set_key(syringa_p::input::Key::ShiftLeft, false);
                    self.phase = Phase::Finish;
                }
            },
            Phase::Move => {
                let OperationKind::Drag { delta, cancel, .. } = operation.kind else {
                    return Err("invalid drag phase".to_owned());
                };
                self.input.set_cursor_position(self.origin + delta);
                self.handle(app)?;
                self.phase = if cancel {
                    Phase::Cancel
                } else {
                    Phase::Release
                };
            }
            Phase::Cancel => {
                self.input.set_key(syringa_p::input::Key::Escape, true);
                self.handle(app)?;
                self.phase = Phase::Release;
            }
            Phase::Release => {
                self.input.set_key(syringa_p::input::Key::Escape, false);
                self.input.set_key(syringa_p::input::Key::ShiftLeft, false);
                self.input.set_mouse_button(MouseButton::Left, false);
                self.input.set_mouse_button(MouseButton::Right, false);
                self.handle(app)?;
                self.phase = Phase::Finish;
            }
            Phase::Finish => {
                let after = Fingerprint::capture(app);
                let passed = match operation.expected {
                    Expected::Changed => after.full != self.before.full,
                    Expected::Saved => !app.state.active_resource_dirty,
                    Expected::ProjectSame => after.project == self.before.project,
                    Expected::PatchSame => after.patch == self.before.patch,
                    Expected::GraphSame => after.graph == self.before.graph,
                };
                if !passed {
                    return Err(format!("{}: model assertion failed", operation.name));
                }
                if matches!(
                    operation.name,
                    "Sequencer move note" | "Sequencer duration drag" | "Sequencer velocity drag"
                ) && let Some((track, _)) = self.edited_note
                {
                    let tick = app.state.cursor_tick;
                    if app.state.project.find_note_at(track, tick).is_some() {
                        self.edited_note = Some((track, tick));
                    }
                }
                self.reports.push(OperationReport {
                    name: operation.name.to_owned(),
                    target: format!("{:?}", self.target.unwrap_or(operation.target)),
                    hover_matched: self.hover_matched,
                    model_changed: after.full != self.before.full,
                });
                self.index += 1;
                self.phase = Phase::Hover;
            }
        }
        Ok(self.index == self.operations.len())
    }

    pub fn report(&self) -> PointerSmokeReport {
        PointerSmokeReport {
            operations: self.reports.clone(),
            native_audio_active: self.native_audio_active,
            callback_stats: self
                .native_snapshot
                .as_ref()
                .map(|snapshot| snapshot.callback_stats),
            output_metrics: self
                .native_snapshot
                .as_ref()
                .map(|snapshot| snapshot.output_metrics),
            worker_stats: self.native_worker_stats,
            failure: self.failure.clone(),
            report_path: PathBuf::from("target/audio-diagnostics/pointer-smoke/report.json"),
        }
    }
}
