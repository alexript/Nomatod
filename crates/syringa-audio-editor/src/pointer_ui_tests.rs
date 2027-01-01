use syringa_p::graphics::Color;
use syringa_p::graphics::vector::{Camera2, Scene, VectorPoint};
use syringa_p::input::{Input, MouseButton};
use syringa_p::physics::Vec2;

use crate::{EditorApp, EditorPanel, PointerTarget};

fn click(app: &mut EditorApp, input: &mut Input, position: Vec2) {
    input.set_cursor_inside(true);
    input.set_cursor_position(position);
    input.set_mouse_button(MouseButton::Left, true);
    assert!(!app.handle_input(&input.snapshot()).unwrap());
    input.set_mouse_button(MouseButton::Left, false);
    assert!(!app.handle_input(&input.snapshot()).unwrap());
}

#[test]
fn tabs_resource_rows_wheel_and_vector_cursor_work_without_gpu() {
    let mut app = EditorApp::new(false).unwrap();
    let mut input = Input::new();
    app.rebuild_pointer_zones();
    let tab = app
        .pointer
        .zone_rect(PointerTarget::Tab(2))
        .expect("sequencer tab zone");
    click(&mut app, &mut input, (tab.min + tab.max) * 0.5);
    assert_eq!(app.state.panel, EditorPanel::Sequencer);
    assert_eq!(app.pointer.focused_panel(), EditorPanel::Sequencer);

    let mut app = EditorApp::new(false).unwrap();
    app.state.selected_row = 15;
    app.rebuild_pointer_zones();
    let resource = app
        .pointer
        .zone_rect(PointerTarget::OverviewRow(15))
        .expect("visible resource-browser row");
    click(&mut app, &mut input, (resource.min + resource.max) * 0.5);
    assert!(app.state.resource_browser);
    assert_eq!(app.state.selected_row, 0);

    app.rebuild_pointer_zones();
    let first = app
        .pointer
        .zone_rect(PointerTarget::ResourceRow(0))
        .unwrap();
    input.set_cursor_position((first.min + first.max) * 0.5);
    input.add_wheel_delta(Vec2::new(0.0, -1.0));
    assert!(!app.handle_input(&input.snapshot()).unwrap());
    assert_eq!(app.state.selected_row, 1);

    app.rebuild_pointer_zones();
    let close = app
        .pointer
        .zone_rect(PointerTarget::ResourceRow(2))
        .unwrap();
    click(&mut app, &mut input, (close.min + close.max) * 0.5);
    assert!(!app.state.resource_browser);

    input.set_cursor_inside(true);
    input.set_cursor_position(Vec2::new(120.0, 80.0));
    app.handle_input(&input.snapshot()).unwrap();
    let mut scene = Scene::new(
        Color::rgba(0.0, 0.0, 0.0, 1.0),
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(1280.0, 720.0),
            world_height: 12.0,
        },
    );
    app.draw_pointer_cursor(&mut scene);
    let mesh = scene.tessellate().unwrap();
    assert!(!mesh.indices.is_empty());
    assert!(mesh.vertices.iter().all(|vertex| {
        vertex
            .position
            .iter()
            .all(|component| component.is_finite())
            && vertex.color.iter().all(|component| component.is_finite())
    }));
}
