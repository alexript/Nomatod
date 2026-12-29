use super::vector::{Camera2, Paint, Scene, Transform2, VectorPath, VectorPoint};

pub const PARALLAX_LAYER_LIMIT: usize = 3;

#[derive(Debug, Clone)]
pub struct ParallaxObject {
    pub path: VectorPath,
    pub transform: Transform2,
    pub paint: Paint,
}

#[derive(Debug, Clone)]
pub struct ParallaxLayer {
    pub factor: VectorPoint,
    pub tile_size: VectorPoint,
    pub objects: Vec<ParallaxObject>,
}

impl ParallaxLayer {
    pub fn new(factor: VectorPoint, tile_size: VectorPoint) -> Self {
        Self {
            factor: VectorPoint::new(finite_unit(factor.x), finite_unit(factor.y)),
            tile_size: VectorPoint::new(finite_tile(tile_size.x), finite_tile(tile_size.y)),
            objects: Vec::new(),
        }
    }

    pub fn add_object(&mut self, path: VectorPath, transform: Transform2, paint: Paint) {
        self.objects.push(ParallaxObject {
            path,
            transform,
            paint,
        });
    }
}

#[derive(Debug, Clone, Default)]
pub struct ParallaxScene {
    layers: Vec<ParallaxLayer>,
}

impl ParallaxScene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_layer(&mut self, layer: ParallaxLayer) -> bool {
        if self.layers.len() >= PARALLAX_LAYER_LIMIT {
            return false;
        }
        self.layers.push(layer);
        true
    }

    pub fn draw(&self, scene: &mut Scene, camera: Camera2) {
        let view = view_size(camera);
        for layer in &self.layers {
            let shift = VectorPoint::new(
                camera.center.x * (1.0 - layer.factor.x),
                camera.center.y * (1.0 - layer.factor.y),
            );
            let min_x =
                ((camera.center.x - view.x * 0.5 - shift.x) / layer.tile_size.x).floor() as i32;
            let max_x =
                ((camera.center.x + view.x * 0.5 - shift.x) / layer.tile_size.x).ceil() as i32;
            let min_y =
                ((camera.center.y - view.y * 0.5 - shift.y) / layer.tile_size.y).floor() as i32;
            let max_y =
                ((camera.center.y + view.y * 0.5 - shift.y) / layer.tile_size.y).ceil() as i32;
            for tile_y in min_y..=max_y {
                for tile_x in min_x..=max_x {
                    let tile_offset = VectorPoint::new(
                        shift.x + tile_x as f32 * layer.tile_size.x,
                        shift.y + tile_y as f32 * layer.tile_size.y,
                    );
                    for object in &layer.objects {
                        let mut transform = object.transform;
                        transform.translation.x += tile_offset.x;
                        transform.translation.y += tile_offset.y;
                        scene.draw(object.path.clone(), transform, object.paint);
                    }
                }
            }
        }
    }

    pub fn layers(&self) -> &[ParallaxLayer] {
        &self.layers
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }
}

fn finite_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn finite_tile(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.25, 1024.0)
    } else {
        8.0
    }
}

fn view_size(camera: Camera2) -> VectorPoint {
    let height = if camera.world_height.is_finite() {
        camera.world_height.clamp(0.1, 1000.0)
    } else {
        12.0
    };
    let aspect = if camera.viewport.x.is_finite()
        && camera.viewport.y.is_finite()
        && camera.viewport.x > 0.0
        && camera.viewport.y > 0.0
    {
        camera.viewport.x / camera.viewport.y
    } else {
        1.0
    };
    VectorPoint::new(height * aspect, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::Color;
    use crate::graphics::vector::{Fill, Scene};

    fn layer(factor: f32) -> ParallaxLayer {
        let mut layer =
            ParallaxLayer::new(VectorPoint::new(factor, factor), VectorPoint::new(8.0, 6.0));
        layer.add_object(
            VectorPath::rectangle(VectorPoint::default(), VectorPoint::new(8.0, 6.0)),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.1, 0.15, 0.2, 1.0),
            }),
        );
        layer
    }

    fn scene() -> Scene {
        Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(1600.0, 900.0),
                world_height: 12.0,
            },
        )
    }

    #[test]
    fn no_more_than_three_layers_are_accepted() {
        let mut parallax = ParallaxScene::new();
        assert!(parallax.add_layer(layer(0.1)));
        assert!(parallax.add_layer(layer(0.3)));
        assert!(parallax.add_layer(layer(0.6)));
        assert!(!parallax.add_layer(layer(0.9)));
        assert_eq!(parallax.layer_count(), PARALLAX_LAYER_LIMIT);
    }

    #[test]
    fn layer_factors_produce_distinct_camera_offsets() {
        let camera = Camera2 {
            center: VectorPoint::new(20.0, 10.0),
            viewport: VectorPoint::new(1600.0, 900.0),
            world_height: 12.0,
        };
        let mut translations = Vec::new();
        for factor in [0.0, 0.5] {
            let mut parallax = ParallaxScene::new();
            parallax.add_layer(layer(factor));
            let mut scene = scene();
            parallax.draw(&mut scene, camera);
            translations.push(scene.commands[0].transform.translation);
        }
        assert_ne!(translations[0], translations[1]);
    }

    #[test]
    fn repeated_vector_tiles_cover_viewport_at_level_edges() {
        let mut parallax = ParallaxScene::new();
        parallax.add_layer(layer(0.35));
        for center in [VectorPoint::new(10.0, 6.0), VectorPoint::new(30.0, 14.0)] {
            let mut scene = scene();
            let camera = Camera2 {
                center,
                ..scene.camera
            };
            parallax.draw(&mut scene, camera);
            let mut min = VectorPoint::new(f32::INFINITY, f32::INFINITY);
            let mut max = VectorPoint::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
            for command in &scene.commands {
                let (command_min, command_max) = command.path.bounds(command.transform).unwrap();
                min.x = min.x.min(command_min.x);
                min.y = min.y.min(command_min.y);
                max.x = max.x.max(command_max.x);
                max.y = max.y.max(command_max.y);
            }
            let view = view_size(camera);
            assert!(min.x <= center.x - view.x * 0.5);
            assert!(max.x >= center.x + view.x * 0.5);
            assert!(min.y <= center.y - view.y * 0.5);
            assert!(max.y >= center.y + view.y * 0.5);
            assert!(scene.tessellate().is_ok());
        }
    }
}
