use std::process::ExitCode;
use std::time::Instant;

use nomatod::campaign_balance::load_campaign_levels;
use nomatod::level_runtime::CompiledLevel;
use syringa_p::graphics::Color;
use syringa_p::graphics::layers::{Layer, LayeredScene};
use syringa_p::graphics::vector::{Camera2, Fill, Paint, Transform2, VectorPath, VectorPoint};
use syringa_p::particles::{
    EffectProfile, ParticleBudget, ParticleEmission, ParticleSpace, ParticleSystem,
    WORLD_PARTICLE_LIMIT,
};
use syringa_p::physics::Vec2;

use crate::performance::allocation_count;

const MAX_CACHED_BUILD_MS: f64 = 1000.0 / 60.0;
const MAX_PARTICLE_STEP_MS: f64 = 2.0;
const MAX_LEVEL_COMPILE_MS: f64 = 50.0;

#[derive(Debug)]
struct FramePerformanceReport {
    cached_build_ms: f64,
    particle_step_ms: f64,
    level_compile_ms: f64,
    mesh_vertices: usize,
    max_particles: usize,
    particle_allocations: usize,
}

fn verify() -> Result<FramePerformanceReport, String> {
    let camera = Camera2 {
        center: VectorPoint::default(),
        viewport: VectorPoint::new(1920.0, 1080.0),
        world_height: 12.0,
    };
    let mut scene = LayeredScene::new(Color::rgba(0.043, 0.063, 0.094, 1.0), camera);
    for index in 0..128 {
        let layer = match index % 3 {
            0 => Layer::Background,
            1 => Layer::World,
            _ => Layer::Vfx,
        };
        scene.insert(
            layer,
            VectorPath::circle(VectorPoint::new(index as f32 * 0.05, 0.0), 0.1),
            Transform2::IDENTITY,
            Paint::Fill(Fill {
                color: Color::rgba(0.4, 0.7, 0.9, 1.0),
            }),
        );
    }
    if scene
        .build()
        .map_err(|error| error.to_string())?
        .stats
        .rebuilt_meshes
        != 128
    {
        return Err("initial scene did not build every mesh".to_owned());
    }
    let start = Instant::now();
    let mut mesh_vertices = 0;
    for _ in 0..120 {
        let batch = scene.build().map_err(|error| error.to_string())?;
        if batch.stats.rebuilt_meshes != 0 || batch.stats.visible_objects != 128 {
            return Err("cached scene rebuilt meshes or culled visible objects".to_owned());
        }
        if batch
            .mesh
            .vertices
            .iter()
            .any(|vertex| vertex.position.iter().any(|value| !value.is_finite()))
        {
            return Err("cached scene contains non-finite vertices".to_owned());
        }
        mesh_vertices = batch.mesh.vertices.len();
    }
    let cached_build_ms = start.elapsed().as_secs_f64() * 1000.0 / 120.0;
    if cached_build_ms > MAX_CACHED_BUILD_MS {
        return Err(format!(
            "cached frame took {cached_build_ms:.3}ms (> {MAX_CACHED_BUILD_MS:.3}ms)"
        ));
    }

    let mut particles = ParticleSystem::new(0x5eed, ParticleBudget::default());
    for index in 0..64 {
        particles.add_emitter(
            ParticleEmission::new(
                EffectProfile::Shot,
                ParticleSpace::World,
                Vec2::new(index as f32 * 0.05, 1.0),
            ),
            1,
            None,
        );
    }
    particles.step(1.0 / 60.0);
    let allocations = allocation_count();
    let start = Instant::now();
    let mut max_particles = 0;
    for _ in 0..600 {
        particles.step(1.0 / 60.0);
        max_particles = max_particles.max(particles.len(ParticleSpace::World));
    }
    let particle_step_ms = start.elapsed().as_secs_f64() * 1000.0 / 600.0;
    let particle_allocations = allocation_count() - allocations;
    if particle_allocations != 0 {
        return Err(format!(
            "particle stepping allocated {particle_allocations} times after warmup"
        ));
    }
    if particle_step_ms > MAX_PARTICLE_STEP_MS {
        return Err(format!(
            "particle step took {particle_step_ms:.3}ms (> {MAX_PARTICLE_STEP_MS:.3}ms)"
        ));
    }
    if max_particles > WORLD_PARTICLE_LIMIT || particles.dropped() == 0 {
        return Err("particle budget was not enforced under saturation".to_owned());
    }

    let levels = load_campaign_levels();
    let start = Instant::now();
    for level in levels.iter().cycle().take(25) {
        let compiled = CompiledLevel::compile(level).map_err(|error| error.to_string())?;
        if compiled
            .platform
            .support(compiled.player_spawn, true)
            .is_none()
        {
            return Err(format!("{} spawn lost support", level.id.0));
        }
    }
    let level_compile_ms = start.elapsed().as_secs_f64() * 1000.0 / 25.0;
    if level_compile_ms > MAX_LEVEL_COMPILE_MS {
        return Err(format!(
            "level compilation took {level_compile_ms:.3}ms (> {MAX_LEVEL_COMPILE_MS:.3}ms)"
        ));
    }
    Ok(FramePerformanceReport {
        cached_build_ms,
        particle_step_ms,
        level_compile_ms,
        mesh_vertices,
        max_particles,
        particle_allocations,
    })
}

pub fn run() -> ExitCode {
    match verify() {
        Ok(report) => {
            println!(
                "Frame performance smoke passed: 128 cached objects (0 rebuilds), {:.4}ms build, {:.4}ms particles, {:.4}ms level compile, {} mesh vertices, {}/{} particles, {} particle allocations",
                report.cached_build_ms,
                report.particle_step_ms,
                report.level_compile_ms,
                report.mesh_vertices,
                report.max_particles,
                WORLD_PARTICLE_LIMIT,
                report.particle_allocations
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Frame performance smoke failed: {error}");
            ExitCode::FAILURE
        }
    }
}
