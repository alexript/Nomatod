use std::collections::BTreeMap;

use lyon::tessellation::{FillTessellator, StrokeTessellator};

use super::Color;
use super::effects::ScreenEffects;
use super::vector::{
    Camera2, Paint, Scene, Transform2, VectorError, VectorMesh, VectorPath, VectorPoint,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Background,
    World,
    Vfx,
    Ui,
}

impl Layer {
    const ORDER: [Self; 4] = [Self::Background, Self::World, Self::Vfx, Self::Ui];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SceneObjectId(pub u64);

#[derive(Debug, Clone)]
struct SceneObject {
    layer: Layer,
    path: VectorPath,
    transform: Transform2,
    paint: Paint,
    bounds: Bounds,
    visible: bool,
    dirty: bool,
    mesh: Option<VectorMesh>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    min: VectorPoint,
    max: VectorPoint,
}

impl Bounds {
    fn intersects(self, other: Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchStats {
    pub total_objects: usize,
    pub visible_objects: usize,
    pub rebuilt_meshes: usize,
    pub draw_calls: usize,
}

#[derive(Debug, Clone)]
pub struct BatchedScene {
    pub clear: Color,
    pub camera: Camera2,
    pub effects: ScreenEffects,
    pub mesh: VectorMesh,
    pub draw_order: Vec<SceneObjectId>,
    pub stats: BatchStats,
}

pub struct LayeredScene {
    pub clear: Color,
    pub camera: Camera2,
    pub effects: ScreenEffects,
    objects: BTreeMap<SceneObjectId, SceneObject>,
    next_id: u64,
    fill_tessellator: FillTessellator,
    stroke_tessellator: StrokeTessellator,
}

impl LayeredScene {
    pub fn new(clear: Color, camera: Camera2) -> Self {
        Self {
            clear,
            camera,
            effects: ScreenEffects::default(),
            objects: BTreeMap::new(),
            next_id: 0,
            fill_tessellator: FillTessellator::new(),
            stroke_tessellator: StrokeTessellator::new(),
        }
    }

    pub fn insert(
        &mut self,
        layer: Layer,
        path: VectorPath,
        transform: Transform2,
        paint: Paint,
    ) -> SceneObjectId {
        self.next_id += 1;
        let id = SceneObjectId(self.next_id);
        let bounds = object_bounds(&path, transform, paint);
        self.objects.insert(
            id,
            SceneObject {
                layer,
                path,
                transform,
                paint,
                bounds,
                visible: true,
                dirty: true,
                mesh: None,
            },
        );
        id
    }

    pub fn remove(&mut self, id: SceneObjectId) -> bool {
        self.objects.remove(&id).is_some()
    }

    pub fn set_visible(&mut self, id: SceneObjectId, visible: bool) -> bool {
        if let Some(object) = self.objects.get_mut(&id) {
            object.visible = visible;
            true
        } else {
            false
        }
    }

    pub fn set_transform(&mut self, id: SceneObjectId, transform: Transform2) -> bool {
        if let Some(object) = self.objects.get_mut(&id) {
            if object.transform != transform {
                object.transform = transform;
                object.bounds = object_bounds(&object.path, transform, object.paint);
                object.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn set_paint(&mut self, id: SceneObjectId, paint: Paint) -> bool {
        if let Some(object) = self.objects.get_mut(&id) {
            if object.paint != paint {
                object.paint = paint;
                object.bounds = object_bounds(&object.path, object.transform, paint);
                object.dirty = true;
            }
            true
        } else {
            false
        }
    }

    pub fn build(&mut self) -> Result<BatchedScene, VectorError> {
        let view = camera_bounds(self.camera);
        let mut stats = BatchStats {
            total_objects: self.objects.len(),
            ..BatchStats::default()
        };
        for (_, object) in self
            .objects
            .iter_mut()
            .filter(|(_, object)| object.visible && object.bounds.intersects(view))
        {
            if object.dirty || object.mesh.is_none() {
                let mut scene = Scene::new(self.clear, self.camera);
                scene.draw(object.path.clone(), object.transform, object.paint);
                object.mesh =
                    Some(scene.tessellate_with(
                        &mut self.fill_tessellator,
                        &mut self.stroke_tessellator,
                    )?);
                object.dirty = false;
                stats.rebuilt_meshes += 1;
            }
        }
        let (vertex_count, index_count, visible_count) = self
            .objects
            .values()
            .filter(|object| object.visible && object.bounds.intersects(view))
            .filter_map(|object| object.mesh.as_ref())
            .fold((0, 0, 0), |(vertices, indices, count), mesh| {
                (
                    vertices + mesh.vertices.len(),
                    indices + mesh.indices.len(),
                    count + 1,
                )
            });
        let mut mesh = VectorMesh {
            vertices: Vec::with_capacity(vertex_count),
            indices: Vec::with_capacity(index_count),
        };
        let mut draw_order = Vec::with_capacity(visible_count);
        for layer in Layer::ORDER {
            for (id, object) in self
                .objects
                .iter()
                .filter(|(_, object)| object.layer == layer)
            {
                if !object.visible || !object.bounds.intersects(view) {
                    continue;
                }
                if let Some(object_mesh) = &object.mesh {
                    append_mesh(&mut mesh, object_mesh);
                    draw_order.push(*id);
                    stats.visible_objects += 1;
                }
            }
        }
        stats.draw_calls = usize::from(!mesh.indices.is_empty());
        Ok(BatchedScene {
            clear: self.clear,
            camera: self.camera,
            effects: self.effects,
            mesh,
            draw_order,
            stats,
        })
    }
}

fn object_bounds(path: &VectorPath, transform: Transform2, paint: Paint) -> Bounds {
    let (min, max) = path
        .bounds(transform)
        .unwrap_or((VectorPoint::default(), VectorPoint::default()));
    let expansion = match paint {
        Paint::Fill(_) => 0.0,
        Paint::Stroke(stroke) => stroke.width.max(0.0) * 0.5,
    };
    Bounds {
        min: VectorPoint::new(min.x - expansion, min.y - expansion),
        max: VectorPoint::new(max.x + expansion, max.y + expansion),
    }
}

fn camera_bounds(camera: Camera2) -> Bounds {
    let height = camera.world_height.max(0.001);
    let width = height * camera.viewport.x.max(1.0) / camera.viewport.y.max(1.0);
    Bounds {
        min: VectorPoint::new(
            camera.center.x - width * 0.5,
            camera.center.y - height * 0.5,
        ),
        max: VectorPoint::new(
            camera.center.x + width * 0.5,
            camera.center.y + height * 0.5,
        ),
    }
}

fn append_mesh(target: &mut VectorMesh, source: &VectorMesh) {
    let offset = target.vertices.len() as u32;
    target.vertices.extend_from_slice(&source.vertices);
    target
        .indices
        .extend(source.indices.iter().map(|index| index + offset));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::vector::{Fill, Stroke};

    fn camera() -> Camera2 {
        Camera2 {
            center: VectorPoint::default(),
            viewport: VectorPoint::new(800.0, 600.0),
            world_height: 12.0,
        }
    }

    fn rect() -> VectorPath {
        VectorPath::rectangle(VectorPoint::new(0.0, 0.0), VectorPoint::new(1.0, 1.0))
    }

    fn paint(color: Color) -> Paint {
        Paint::Fill(Fill { color })
    }

    #[test]
    fn layers_and_insertion_order_are_preserved() {
        let mut scene = LayeredScene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera());
        let world = scene.insert(
            Layer::World,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(1.0, 0.0, 0.0, 1.0)),
        );
        let background = scene.insert(
            Layer::Background,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(0.0, 1.0, 0.0, 1.0)),
        );
        let ui = scene.insert(
            Layer::Ui,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(0.0, 0.0, 1.0, 1.0)),
        );
        let batch = scene.build().unwrap();
        assert_eq!(batch.draw_order, [background, world, ui]);
        assert_eq!(batch.stats.draw_calls, 1);
        assert_eq!(batch.stats.rebuilt_meshes, 3);
    }

    #[test]
    fn offscreen_and_hidden_objects_are_culled() {
        let mut scene = LayeredScene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera());
        let visible = scene.insert(
            Layer::World,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(1.0, 1.0, 1.0, 1.0)),
        );
        let hidden = scene.insert(
            Layer::World,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(1.0, 1.0, 1.0, 1.0)),
        );
        scene.insert(
            Layer::World,
            rect(),
            Transform2 {
                translation: VectorPoint::new(1000.0, 1000.0),
                ..Transform2::IDENTITY
            },
            paint(Color::rgba(1.0, 1.0, 1.0, 1.0)),
        );
        scene.set_visible(hidden, false);
        let batch = scene.build().unwrap();
        assert_eq!(batch.draw_order, [visible]);
        assert_eq!(batch.stats.total_objects, 3);
        assert_eq!(batch.stats.visible_objects, 1);
    }

    #[test]
    fn unchanged_meshes_are_reused_and_only_one_update_rebuilds() {
        let mut scene = LayeredScene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera());
        let first = scene.insert(
            Layer::World,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(1.0, 1.0, 1.0, 1.0)),
        );
        scene.insert(
            Layer::World,
            rect(),
            Transform2::IDENTITY,
            paint(Color::rgba(1.0, 1.0, 1.0, 1.0)),
        );
        assert_eq!(scene.build().unwrap().stats.rebuilt_meshes, 2);
        assert_eq!(scene.build().unwrap().stats.rebuilt_meshes, 0);
        scene.set_transform(
            first,
            Transform2 {
                translation: VectorPoint::new(2.0, 0.0),
                ..Transform2::IDENTITY
            },
        );
        assert_eq!(scene.build().unwrap().stats.rebuilt_meshes, 1);
        assert_eq!(scene.build().unwrap().stats.rebuilt_meshes, 0);
    }

    #[test]
    fn stroke_bounds_include_line_width() {
        let mut scene = LayeredScene::new(Color::rgba(0.0, 0.0, 0.0, 1.0), camera());
        let mut path = VectorPath::new(VectorPoint::new(6.0, 0.0));
        path.line_to(VectorPoint::new(7.0, 0.0));
        scene.insert(
            Layer::World,
            path,
            Transform2::IDENTITY,
            Paint::Stroke(Stroke {
                color: Color::rgba(1.0, 1.0, 1.0, 1.0),
                width: 1.0,
            }),
        );
        assert_eq!(scene.build().unwrap().stats.visible_objects, 1);
    }
}
