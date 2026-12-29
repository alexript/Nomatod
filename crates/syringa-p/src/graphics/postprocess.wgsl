struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Effects {
    sampling_glow: vec4<f32>,
    color: vec4<f32>,
};

@group(0) @binding(0)
var source_texture: texture_2d<f32>;
@group(0) @binding(1)
var source_sampler: sampler;
@group(0) @binding(2)
var<uniform> effects: Effects;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let position = positions[index];
    var output: VertexOutput;
    output.position = vec4<f32>(position, 0.0, 1.0);
    output.uv = vec2<f32>(position.x * 0.5 + 0.5, 0.5 - position.y * 0.5);
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let base = textureSample(source_texture, source_sampler, input.uv);
    let texel = effects.sampling_glow.xy;
    let radius = effects.sampling_glow.z;
    var glow = vec3<f32>(0.0);
    var offsets = array<vec2<f32>, 8>(
        vec2<f32>(1.0, 0.0),
        vec2<f32>(-1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, -1.0),
        vec2<f32>(0.707, 0.707),
        vec2<f32>(-0.707, 0.707),
        vec2<f32>(0.707, -0.707),
        vec2<f32>(-0.707, -0.707),
    );
    for (var index = 0u; index < 8u; index += 1u) {
        let sample_color = textureSample(
            source_texture,
            source_sampler,
            input.uv + offsets[index] * texel * radius,
        ).rgb;
        glow += max(sample_color - vec3<f32>(0.65), vec3<f32>(0.0));
    }
    var color = base.rgb + min(glow * (0.02 * effects.sampling_glow.w), vec3<f32>(0.3));
    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    color = mix(vec3<f32>(luminance), color, effects.color.y);
    let distance_from_center = length(input.uv - vec2<f32>(0.5));
    let vignette = 1.0 - effects.color.x * smoothstep(0.25, 0.75, distance_from_center) * 0.6;
    return vec4<f32>(clamp(color * vignette, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
}
