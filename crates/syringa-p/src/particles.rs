use crate::graphics::Color;
use crate::graphics::vector::{Fill, Paint, Scene, Stroke, Transform2, VectorPath, VectorPoint};
use crate::physics::Vec2;

pub const WORLD_PARTICLE_LIMIT: usize = 512;
pub const UI_PARTICLE_LIMIT: usize = 128;
pub const EMITTER_LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleSpace {
    World,
    Ui,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticlePriority {
    Decorative,
    Telegraph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleShape {
    Line,
    Triangle,
    Quad,
    Circle,
    Arc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectProfile {
    Shot,
    Explosion,
    Hit,
    Ambient,
    Telegraph,
}

impl EffectProfile {
    fn defaults(self) -> (ParticleShape, Color, u16, u32, f32, f32, f32) {
        match self {
            Self::Shot => (
                ParticleShape::Line,
                Color::rgba(0.882, 0.725, 0.416, 1.0),
                8,
                12,
                7.0,
                0.035,
                0.0,
            ),
            Self::Explosion => (
                ParticleShape::Triangle,
                Color::rgba(1.0, 0.478, 0.271, 1.0),
                48,
                42,
                5.0,
                0.09,
                -3.0,
            ),
            Self::Hit => (
                ParticleShape::Triangle,
                Color::rgba(0.839, 0.886, 0.910, 1.0),
                12,
                18,
                4.0,
                0.065,
                -5.0,
            ),
            Self::Ambient => (
                ParticleShape::Circle,
                Color::rgba(0.333, 0.867, 0.878, 0.65),
                3,
                100,
                0.35,
                0.04,
                0.0,
            ),
            Self::Telegraph => (
                ParticleShape::Arc,
                Color::rgba(1.0, 0.710, 0.278, 1.0),
                16,
                30,
                0.8,
                0.12,
                0.0,
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleEmission {
    pub profile: EffectProfile,
    pub space: ParticleSpace,
    pub position: Vec2,
    pub direction: Vec2,
    pub count: u16,
}

impl ParticleEmission {
    pub fn new(profile: EffectProfile, space: ParticleSpace, position: Vec2) -> Self {
        Self {
            profile,
            space,
            position,
            direction: Vec2::new(1.0, 0.0),
            count: profile.defaults().2,
        }
    }

    fn priority(self) -> ParticlePriority {
        if self.profile == EffectProfile::Telegraph {
            ParticlePriority::Telegraph
        } else {
            ParticlePriority::Decorative
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EmitterId(pub u64);

#[derive(Debug, Clone)]
struct Emitter {
    id: EmitterId,
    emission: ParticleEmission,
    interval_ticks: u32,
    until_emit: u32,
    emissions_remaining: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub space: ParticleSpace,
    pub priority: ParticlePriority,
    pub shape: ParticleShape,
    pub position: Vec2,
    pub velocity: Vec2,
    pub color: Color,
    pub age_ticks: u32,
    pub lifetime_ticks: u32,
    pub size: f32,
    pub rotation: f32,
    pub angular_velocity: f32,
    pub gravity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParticleBudget {
    pub world: usize,
    pub ui: usize,
}

impl Default for ParticleBudget {
    fn default() -> Self {
        Self {
            world: WORLD_PARTICLE_LIMIT,
            ui: UI_PARTICLE_LIMIT,
        }
    }
}

impl ParticleBudget {
    fn limit(self, space: ParticleSpace) -> usize {
        match space {
            ParticleSpace::World => self.world.min(WORLD_PARTICLE_LIMIT),
            ParticleSpace::Ui => self.ui.min(UI_PARTICLE_LIMIT),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParticleSystem {
    particles: Vec<Particle>,
    emitters: Vec<Emitter>,
    pending_emissions: Vec<ParticleEmission>,
    world_count: usize,
    ui_count: usize,
    budget: ParticleBudget,
    intensity: f32,
    reduced_motion: bool,
    rng: VisualRng,
    next_emitter_id: u64,
    dropped: u64,
}

impl ParticleSystem {
    pub fn new(seed: u64, budget: ParticleBudget) -> Self {
        Self {
            particles: Vec::with_capacity(WORLD_PARTICLE_LIMIT + UI_PARTICLE_LIMIT),
            emitters: Vec::with_capacity(EMITTER_LIMIT),
            pending_emissions: Vec::with_capacity(EMITTER_LIMIT),
            world_count: 0,
            ui_count: 0,
            budget,
            intensity: 1.0,
            reduced_motion: false,
            rng: VisualRng::new(seed),
            next_emitter_id: 0,
            dropped: 0,
        }
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = if intensity.is_finite() {
            intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn intensity(&self) -> f32 {
        self.intensity
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    pub fn emit(&mut self, emission: ParticleEmission) -> usize {
        let priority = emission.priority();
        let count = if priority == ParticlePriority::Telegraph {
            usize::from(emission.count)
        } else {
            (f32::from(emission.count) * self.intensity).round() as usize
        };
        let mut emitted = 0;
        for _ in 0..count {
            if !self.make_room(emission.space, priority) {
                self.dropped += 1;
                continue;
            }
            let particle = self.create_particle(emission);
            self.particles.push(particle);
            *self.count_mut(emission.space) += 1;
            emitted += 1;
        }
        emitted
    }

    pub fn add_emitter(
        &mut self,
        emission: ParticleEmission,
        interval_ticks: u32,
        emissions_remaining: Option<u32>,
    ) -> Option<EmitterId> {
        if self.emitters.len() >= EMITTER_LIMIT || emissions_remaining == Some(0) {
            return None;
        }
        self.next_emitter_id += 1;
        let id = EmitterId(self.next_emitter_id);
        self.emitters.push(Emitter {
            id,
            emission,
            interval_ticks: interval_ticks.max(1),
            until_emit: 0,
            emissions_remaining,
        });
        Some(id)
    }

    pub fn remove_emitter(&mut self, id: EmitterId) -> bool {
        let previous_len = self.emitters.len();
        self.emitters.retain(|emitter| emitter.id != id);
        self.emitters.len() != previous_len
    }

    pub fn step(&mut self, fixed_dt: f32) {
        self.pending_emissions.clear();
        for emitter in &mut self.emitters {
            if emitter.until_emit == 0 {
                self.pending_emissions.push(emitter.emission);
                emitter.until_emit = emitter.interval_ticks;
                if let Some(remaining) = &mut emitter.emissions_remaining {
                    *remaining = remaining.saturating_sub(1);
                }
            }
            emitter.until_emit = emitter.until_emit.saturating_sub(1);
        }
        self.emitters
            .retain(|emitter| emitter.emissions_remaining != Some(0));
        for index in 0..self.pending_emissions.len() {
            let emission = self.pending_emissions[index];
            self.emit(emission);
        }
        self.pending_emissions.clear();

        let dt = if fixed_dt.is_finite() {
            fixed_dt.max(0.0)
        } else {
            0.0
        };
        for particle in &mut self.particles {
            particle.age_ticks = particle.age_ticks.saturating_add(1);
            particle.velocity.y += particle.gravity * dt;
            particle.position += particle.velocity * dt;
            particle.rotation += particle.angular_velocity * dt;
        }
        self.particles
            .retain(|particle| particle.age_ticks < particle.lifetime_ticks);
        self.world_count = self
            .particles
            .iter()
            .filter(|particle| particle.space == ParticleSpace::World)
            .count();
        self.ui_count = self
            .particles
            .iter()
            .filter(|particle| particle.space == ParticleSpace::Ui)
            .count();
    }

    pub fn draw(&self, scene: &mut Scene) {
        for priority in [ParticlePriority::Decorative, ParticlePriority::Telegraph] {
            for particle in self
                .particles
                .iter()
                .filter(|particle| particle.priority == priority)
            {
                draw_particle(scene, particle, self.intensity);
            }
        }
    }

    pub fn clear(&mut self) {
        self.particles.clear();
        self.emitters.clear();
        self.world_count = 0;
        self.ui_count = 0;
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn len(&self, space: ParticleSpace) -> usize {
        self.count(space)
    }

    fn count(&self, space: ParticleSpace) -> usize {
        match space {
            ParticleSpace::World => self.world_count,
            ParticleSpace::Ui => self.ui_count,
        }
    }

    fn count_mut(&mut self, space: ParticleSpace) -> &mut usize {
        match space {
            ParticleSpace::World => &mut self.world_count,
            ParticleSpace::Ui => &mut self.ui_count,
        }
    }

    pub fn emitter_count(&self) -> usize {
        self.emitters.len()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    fn create_particle(&mut self, emission: ParticleEmission) -> Particle {
        let (shape, color, _, lifetime, speed, size, gravity) = emission.profile.defaults();
        let base_angle = emission.direction.y.atan2(emission.direction.x);
        let spread = match emission.profile {
            EffectProfile::Shot => 0.25,
            EffectProfile::Hit => 1.2,
            EffectProfile::Explosion | EffectProfile::Telegraph => std::f32::consts::TAU,
            EffectProfile::Ambient => 0.8,
        };
        let centered = self.rng.next_f32() - 0.5;
        let angle = if emission.profile == EffectProfile::Explosion
            || emission.profile == EffectProfile::Telegraph
        {
            self.rng.next_f32() * std::f32::consts::TAU
        } else {
            base_angle + centered * spread
        };
        let speed_scale = 0.55 + self.rng.next_f32() * 0.9;
        let motion_scale =
            if self.reduced_motion && emission.priority() == ParticlePriority::Decorative {
                0.35
            } else {
                1.0
            };
        let velocity = Vec2::new(angle.cos(), angle.sin()) * (speed * speed_scale * motion_scale);
        let lifetime_variation = 0.75 + self.rng.next_f32() * 0.5;
        Particle {
            space: emission.space,
            priority: emission.priority(),
            shape,
            position: emission.position,
            velocity,
            color,
            age_ticks: 0,
            lifetime_ticks: ((lifetime as f32 * lifetime_variation).round() as u32).max(1),
            size: size * (0.7 + self.rng.next_f32() * 0.6),
            rotation: self.rng.next_f32() * std::f32::consts::TAU,
            angular_velocity: (self.rng.next_f32() - 0.5) * 5.0 * motion_scale,
            gravity,
        }
    }

    fn make_room(&mut self, space: ParticleSpace, priority: ParticlePriority) -> bool {
        if self.len(space) < self.budget.limit(space) {
            return true;
        }
        if priority == ParticlePriority::Decorative {
            return false;
        }
        let remove = self
            .particles
            .iter()
            .position(|particle| {
                particle.space == space && particle.priority == ParticlePriority::Decorative
            })
            .or_else(|| {
                self.particles
                    .iter()
                    .position(|particle| particle.space == space)
            });
        if let Some(index) = remove {
            self.particles.remove(index);
            *self.count_mut(space) -= 1;
            true
        } else {
            false
        }
    }
}

fn draw_particle(scene: &mut Scene, particle: &Particle, intensity: f32) {
    let remaining = 1.0 - particle.age_ticks as f32 / particle.lifetime_ticks.max(1) as f32;
    let alpha = particle.color.a
        * remaining.clamp(0.0, 1.0)
        * if particle.priority == ParticlePriority::Telegraph {
            1.0
        } else {
            intensity
        };
    if alpha <= 0.0 {
        return;
    }
    let color = Color::rgba(particle.color.r, particle.color.g, particle.color.b, alpha);
    let size = particle.size;
    let path = match particle.shape {
        ParticleShape::Line => {
            let mut path = VectorPath::new(VectorPoint::new(-size * 2.0, 0.0));
            path.line_to(VectorPoint::new(size * 2.0, 0.0));
            path
        }
        ParticleShape::Triangle => {
            let mut path = VectorPath::new(VectorPoint::new(size, 0.0));
            path.line_to(VectorPoint::new(-size, size * 0.7))
                .line_to(VectorPoint::new(-size, -size * 0.7))
                .close();
            path
        }
        ParticleShape::Quad => {
            VectorPath::rectangle(VectorPoint::new(-size, -size), VectorPoint::new(size, size))
        }
        ParticleShape::Circle => VectorPath::circle(VectorPoint::default(), size),
        ParticleShape::Arc => {
            let mut path = VectorPath::new(VectorPoint::new(size, 0.0));
            for index in 1..=6 {
                let angle = index as f32 / 6.0 * std::f32::consts::PI * 1.5;
                path.line_to(VectorPoint::new(size * angle.cos(), size * angle.sin()));
            }
            path
        }
    };
    let transform = Transform2 {
        translation: VectorPoint::new(particle.position.x, particle.position.y),
        rotation: particle.rotation,
        scale: VectorPoint::new(1.0, 1.0),
    };
    let paint = match particle.shape {
        ParticleShape::Line | ParticleShape::Arc => Paint::Stroke(Stroke {
            color,
            width: (size * 0.35).max(0.01),
        }),
        _ => Paint::Fill(Fill { color }),
    };
    scene.draw(path, transform, paint);
}

#[derive(Debug, Clone)]
struct VisualRng {
    state: u64,
}

impl VisualRng {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next(&mut self) -> u64 {
        let mut value = self.state;
        value ^= value >> 12;
        value ^= value << 25;
        value ^= value >> 27;
        self.state = value;
        value.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn next_f32(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use crate::graphics::vector::Camera2;

    use super::*;

    fn scene() -> Scene {
        Scene::new(
            Color::rgba(0.0, 0.0, 0.0, 1.0),
            Camera2 {
                center: VectorPoint::default(),
                viewport: VectorPoint::new(800.0, 600.0),
                world_height: 12.0,
            },
        )
    }

    #[test]
    fn seeded_particles_are_repeatable_and_independent() {
        let mut first = ParticleSystem::new(42, ParticleBudget::default());
        let mut second = ParticleSystem::new(42, ParticleBudget::default());
        let mut other = ParticleSystem::new(7, ParticleBudget::default());
        for system in [&mut first, &mut second, &mut other] {
            system.emit(ParticleEmission::new(
                EffectProfile::Explosion,
                ParticleSpace::World,
                Vec2::ZERO,
            ));
        }
        for _ in 0..10 {
            first.step(1.0 / 60.0);
            second.step(1.0 / 60.0);
            other.step(1.0 / 60.0);
        }
        assert_eq!(first.particles(), second.particles());
        assert_ne!(first.particles(), other.particles());
    }

    #[test]
    fn world_and_ui_budgets_are_independent_and_bounded() {
        let mut system = ParticleSystem::new(1, ParticleBudget::default());
        for _ in 0..100 {
            let mut world =
                ParticleEmission::new(EffectProfile::Hit, ParticleSpace::World, Vec2::ZERO);
            world.count = 24;
            system.emit(world);
            let mut ui = world;
            ui.space = ParticleSpace::Ui;
            system.emit(ui);
        }
        assert_eq!(system.len(ParticleSpace::World), WORLD_PARTICLE_LIMIT);
        assert_eq!(system.len(ParticleSpace::Ui), UI_PARTICLE_LIMIT);
        assert!(system.dropped() > 0);
    }

    #[test]
    fn telegraphs_survive_zero_intensity_and_displace_decorative_particles() {
        let mut system = ParticleSystem::new(9, ParticleBudget::default());
        let mut decorative =
            ParticleEmission::new(EffectProfile::Hit, ParticleSpace::World, Vec2::ZERO);
        decorative.count = 24;
        for _ in 0..100 {
            system.emit(decorative);
        }
        system.set_intensity(0.0);
        assert_eq!(system.emit(decorative), 0);
        let mut telegraph =
            ParticleEmission::new(EffectProfile::Telegraph, ParticleSpace::World, Vec2::ZERO);
        telegraph.count = 16;
        assert_eq!(system.emit(telegraph), 16);
        assert_eq!(system.len(ParticleSpace::World), WORLD_PARTICLE_LIMIT);
        assert_eq!(
            system
                .particles()
                .iter()
                .filter(|particle| particle.priority == ParticlePriority::Telegraph)
                .count(),
            16
        );
        let mut scene = scene();
        system.draw(&mut scene);
        assert_eq!(scene.commands.len(), 16);
        assert!(scene.tessellate().is_ok());
    }

    #[test]
    fn reduced_motion_changes_only_visual_velocity() {
        let emission = ParticleEmission::new(EffectProfile::Shot, ParticleSpace::World, Vec2::ZERO);
        let mut normal = ParticleSystem::new(11, ParticleBudget::default());
        let mut reduced = normal.clone();
        reduced.set_reduced_motion(true);
        normal.emit(emission);
        reduced.emit(emission);
        assert_eq!(
            normal.len(ParticleSpace::World),
            reduced.len(ParticleSpace::World)
        );
        for (normal, reduced) in normal.particles().iter().zip(reduced.particles()) {
            let normal_speed = normal.velocity.x.abs() + normal.velocity.y.abs();
            let reduced_speed = reduced.velocity.x.abs() + reduced.velocity.y.abs();
            assert!((reduced_speed - normal_speed * 0.35).abs() < 0.0001);
        }
    }

    #[test]
    fn emitters_have_fixed_cadence_and_finite_lifetimes() {
        let mut system = ParticleSystem::new(5, ParticleBudget::default());
        let mut emission =
            ParticleEmission::new(EffectProfile::Ambient, ParticleSpace::World, Vec2::ZERO);
        emission.count = 2;
        let id = system.add_emitter(emission, 3, Some(2)).unwrap();
        system.step(1.0 / 60.0);
        assert_eq!(system.len(ParticleSpace::World), 2);
        system.step(1.0 / 60.0);
        system.step(1.0 / 60.0);
        system.step(1.0 / 60.0);
        assert_eq!(system.len(ParticleSpace::World), 4);
        assert_eq!(system.emitter_count(), 0);
        assert!(!system.remove_emitter(id));
        for _ in 0..150 {
            system.step(1.0 / 60.0);
        }
        assert_eq!(system.len(ParticleSpace::World), 0);
    }

    #[test]
    fn all_profiles_generate_finite_vector_geometry() {
        let mut system = ParticleSystem::new(99, ParticleBudget::default());
        for profile in [
            EffectProfile::Shot,
            EffectProfile::Explosion,
            EffectProfile::Hit,
            EffectProfile::Ambient,
            EffectProfile::Telegraph,
        ] {
            system.emit(ParticleEmission::new(
                profile,
                ParticleSpace::World,
                Vec2::ZERO,
            ));
        }
        system.step(1.0 / 60.0);
        let mut scene = scene();
        system.draw(&mut scene);
        let mesh = scene.tessellate().unwrap();
        assert!(!mesh.indices.is_empty());
        assert!(mesh.vertices.iter().all(|vertex| {
            vertex.position.iter().all(|value| value.is_finite())
                && vertex.color.iter().all(|value| value.is_finite())
        }));
    }
}
