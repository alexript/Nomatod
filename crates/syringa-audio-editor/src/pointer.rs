use syringa_p::input::{ButtonState, InputSnapshot, Key, MouseButton};
use syringa_p::physics::Vec2;

use crate::EditorPanel;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LogicalRect {
    pub min: Vec2,
    pub max: Vec2,
}

impl LogicalRect {
    pub const fn new(min: Vec2, max: Vec2) -> Self {
        Self { min, max }
    }

    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.min.x.min(self.max.x)
            && point.x <= self.min.x.max(self.max.x)
            && point.y >= self.min.y.min(self.max.y)
            && point.y <= self.min.y.max(self.max.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerTarget {
    Tab(usize),
    OverviewRow(usize),
    ResourceRow(usize),
    SequencerCell {
        track: usize,
        tick: u32,
    },
    SequencerNote {
        track: usize,
        note_index: usize,
        tick: u32,
    },
    SequencerDuration {
        track: usize,
        note_index: usize,
        tick: u32,
    },
    ParameterRow {
        panel: EditorPanel,
        row: usize,
    },
    PatchMatrixCell {
        row: usize,
        col: usize,
    },
    OverviewTimeline,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerZone {
    pub target: PointerTarget,
    pub rect: LogicalRect,
    pub panel: EditorPanel,
}

impl PointerZone {
    pub const fn new(target: PointerTarget, rect: LogicalRect, panel: EditorPanel) -> Self {
        Self {
            target,
            rect,
            panel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    Focus(EditorPanel),
    Click(PointerTarget),
    SecondaryClick(PointerTarget),
    Wheel {
        target: PointerTarget,
        delta: Vec2,
    },
    DragStart {
        target: PointerTarget,
        origin: Vec2,
    },
    DragMove {
        target: PointerTarget,
        origin: Vec2,
        current: Vec2,
    },
    DragEnd {
        target: PointerTarget,
        origin: Vec2,
        current: Vec2,
    },
    DragCancel {
        target: PointerTarget,
    },
}

#[derive(Debug, Clone, Copy)]
struct DragState {
    target: PointerTarget,
    origin: Vec2,
    dragging: bool,
}

pub struct PointerDispatcher {
    zones: Vec<PointerZone>,
    hovered: Option<PointerTarget>,
    focused_panel: EditorPanel,
    position: Vec2,
    inside: bool,
    drag: Option<DragState>,
    secondary_pressed: Option<PointerTarget>,
    drag_threshold_px: f32,
}

impl Default for PointerDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl PointerDispatcher {
    pub fn new() -> Self {
        Self {
            zones: Vec::new(),
            hovered: None,
            focused_panel: EditorPanel::Overview,
            position: Vec2::ZERO,
            inside: false,
            drag: None,
            secondary_pressed: None,
            drag_threshold_px: 5.0,
        }
    }

    pub fn set_zones(&mut self, zones: impl IntoIterator<Item = PointerZone>) {
        self.zones.clear();
        self.zones.extend(zones);
    }

    pub fn hovered(&self) -> Option<PointerTarget> {
        self.hovered
    }

    pub fn zone_rect(&self, target: PointerTarget) -> Option<LogicalRect> {
        self.zones
            .iter()
            .find(|zone| zone.target == target)
            .map(|zone| zone.rect)
    }

    pub fn focused_panel(&self) -> EditorPanel {
        self.focused_panel
    }

    pub fn position(&self) -> Vec2 {
        self.position
    }

    pub fn cursor_inside(&self) -> bool {
        self.inside
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.is_some_and(|drag| drag.dragging)
    }

    pub fn process(&mut self, input: &InputSnapshot) -> Vec<PointerEvent> {
        let mut events = Vec::new();
        let position = input.cursor_position();
        self.position = position;
        self.inside = input.cursor_inside();
        self.hovered = if input.cursor_inside() {
            self.zones
                .iter()
                .find(|zone| zone.rect.contains(position))
                .map(|zone| zone.target)
        } else {
            None
        };

        if input.key(Key::Escape) == ButtonState::JustPressed
            && let Some(drag) = self.drag.take()
            && drag.dragging
        {
            events.push(PointerEvent::DragCancel {
                target: drag.target,
            });
        }

        let left = input.mouse_button(MouseButton::Left);
        if left == ButtonState::JustPressed {
            self.drag = self.hovered.map(|target| DragState {
                target,
                origin: position,
                dragging: false,
            });
            if let Some(zone) = self
                .zones
                .iter()
                .find(|zone| Some(zone.target) == self.hovered)
            {
                self.focused_panel = zone.panel;
                events.push(PointerEvent::Focus(zone.panel));
            }
        }

        if left.is_down()
            && let Some(mut drag) = self.drag
        {
            let delta = position - drag.origin;
            let distance_squared = delta.x * delta.x + delta.y * delta.y;
            if !drag.dragging && distance_squared >= self.drag_threshold_px.powi(2) {
                drag.dragging = true;
                self.drag = Some(drag);
                events.push(PointerEvent::DragStart {
                    target: drag.target,
                    origin: drag.origin,
                });
            }
            if drag.dragging {
                events.push(PointerEvent::DragMove {
                    target: drag.target,
                    origin: drag.origin,
                    current: position,
                });
            }
        }

        if left == ButtonState::JustReleased
            && let Some(drag) = self.drag.take()
        {
            if drag.dragging {
                events.push(PointerEvent::DragEnd {
                    target: drag.target,
                    origin: drag.origin,
                    current: position,
                });
            } else if self.hovered == Some(drag.target) {
                events.push(PointerEvent::Click(drag.target));
            }
        }

        let right = input.mouse_button(MouseButton::Right);
        if right == ButtonState::JustPressed {
            self.secondary_pressed = self.hovered;
            if let Some(zone) = self
                .zones
                .iter()
                .find(|zone| Some(zone.target) == self.hovered)
            {
                self.focused_panel = zone.panel;
                events.push(PointerEvent::Focus(zone.panel));
            }
        }
        if right == ButtonState::JustReleased
            && let Some(target) = self.secondary_pressed.take()
            && self.hovered == Some(target)
        {
            events.push(PointerEvent::SecondaryClick(target));
        }

        let wheel = input.wheel_delta();
        if (wheel.x != 0.0 || wheel.y != 0.0)
            && let Some(target) = self.hovered
        {
            events.push(PointerEvent::Wheel {
                target,
                delta: wheel,
            });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use syringa_p::input::Input;

    use super::*;

    fn dispatcher() -> PointerDispatcher {
        let mut pointer = PointerDispatcher::new();
        pointer.set_zones([
            PointerZone::new(
                PointerTarget::Tab(0),
                LogicalRect::new(Vec2::ZERO, Vec2::new(100.0, 40.0)),
                EditorPanel::Overview,
            ),
            PointerZone::new(
                PointerTarget::OverviewRow(13),
                LogicalRect::new(Vec2::new(0.0, 40.0), Vec2::new(200.0, 100.0)),
                EditorPanel::Patches,
            ),
        ]);
        pointer
    }

    #[test]
    fn hit_click_wheel_and_panel_focus_use_logical_coordinates() {
        let mut pointer = dispatcher();
        let mut input = Input::new();
        input.set_cursor_inside(true);
        input.set_cursor_position(Vec2::new(50.0, 20.0));
        assert!(pointer.process(&input.snapshot()).is_empty());
        assert_eq!(pointer.hovered(), Some(PointerTarget::Tab(0)));

        input.set_mouse_button(MouseButton::Left, true);
        assert_eq!(
            pointer.process(&input.snapshot()),
            vec![PointerEvent::Focus(EditorPanel::Overview)]
        );
        input.set_mouse_button(MouseButton::Left, false);
        assert_eq!(
            pointer.process(&input.snapshot()),
            vec![PointerEvent::Click(PointerTarget::Tab(0))]
        );
        assert_eq!(pointer.focused_panel(), EditorPanel::Overview);

        input.set_cursor_position(Vec2::new(120.0, 60.0));
        input.add_wheel_delta(Vec2::new(-2.0, 3.0));
        assert_eq!(
            pointer.process(&input.snapshot()),
            vec![PointerEvent::Wheel {
                target: PointerTarget::OverviewRow(13),
                delta: Vec2::new(-2.0, 3.0),
            }]
        );
        input.set_mouse_button(MouseButton::Left, true);
        let events = pointer.process(&input.snapshot());
        assert!(events.contains(&PointerEvent::Focus(EditorPanel::Patches)));
        assert_eq!(pointer.focused_panel(), EditorPanel::Patches);
    }

    #[test]
    fn drag_threshold_release_and_escape_cancel_are_distinct() {
        let mut pointer = dispatcher();
        let mut input = Input::new();
        input.set_cursor_inside(true);
        input.set_cursor_position(Vec2::new(50.0, 20.0));
        input.set_mouse_button(MouseButton::Left, true);
        pointer.process(&input.snapshot());
        input.set_cursor_position(Vec2::new(52.0, 21.0));
        pointer.process(&input.snapshot());
        assert!(!pointer.is_dragging());
        input.set_mouse_button(MouseButton::Left, false);
        assert_eq!(
            pointer.process(&input.snapshot()),
            vec![PointerEvent::Click(PointerTarget::Tab(0))]
        );

        input.set_cursor_position(Vec2::new(50.0, 20.0));
        input.set_mouse_button(MouseButton::Left, true);
        pointer.process(&input.snapshot());
        input.set_cursor_position(Vec2::new(70.0, 20.0));
        let events = pointer.process(&input.snapshot());
        assert!(events.contains(&PointerEvent::DragStart {
            target: PointerTarget::Tab(0),
            origin: Vec2::new(50.0, 20.0),
        }));
        assert!(pointer.is_dragging());
        input.set_key(Key::Escape, true);
        assert_eq!(
            pointer.process(&input.snapshot()),
            vec![PointerEvent::DragCancel {
                target: PointerTarget::Tab(0)
            }]
        );
        assert!(!pointer.is_dragging());
        input.set_key(Key::Escape, false);
        input.set_mouse_button(MouseButton::Left, false);
        assert!(pointer.process(&input.snapshot()).is_empty());

        input.set_cursor_position(Vec2::new(50.0, 20.0));
        input.set_mouse_button(MouseButton::Left, true);
        pointer.process(&input.snapshot());
        input.set_cursor_position(Vec2::new(85.0, 20.0));
        pointer.process(&input.snapshot());
        input.set_mouse_button(MouseButton::Left, false);
        let events = pointer.process(&input.snapshot());
        assert!(events.contains(&PointerEvent::DragEnd {
            target: PointerTarget::Tab(0),
            origin: Vec2::new(50.0, 20.0),
            current: Vec2::new(85.0, 20.0),
        }));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, PointerEvent::Click(_)))
        );
    }

    #[test]
    fn leaving_window_clears_hover_without_a_click() {
        let mut pointer = dispatcher();
        let mut input = Input::new();
        input.set_cursor_inside(true);
        input.set_cursor_position(Vec2::new(50.0, 20.0));
        pointer.process(&input.snapshot());
        input.set_cursor_inside(false);
        assert!(pointer.process(&input.snapshot()).is_empty());
        assert_eq!(pointer.hovered(), None);
    }
}
