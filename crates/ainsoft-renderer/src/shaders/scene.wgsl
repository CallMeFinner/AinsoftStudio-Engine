// Scene shading: one directional light plus ambient, so white
// objects still show their 3D shape.

struct Uniforms {
    mvp: mat4x4<f32>,
    eye: vec4<f32>,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) surface: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) surface: vec3<f32>,
    @location(3) world: vec3<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = uniforms.mvp * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    out.normal = in.normal;
    out.surface = in.surface;
    out.world = in.position;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let light_dir = normalize(vec3<f32>(0.45, 0.8, 0.35));
    let n = normalize(in.normal);
    let diffuse = max(dot(n, light_dir), 0.0);
    let shade = 0.35 + 0.65 * diffuse;
    let gloss = in.surface.x * in.surface.x;
    let metal = in.surface.y;

    let view = normalize(uniforms.eye.xyz - in.world);
    let half_dir = normalize(light_dir + view);
    let highlight = pow(max(dot(n, half_dir), 0.0), mix(4.0, 128.0, gloss)) * gloss;
    let tint = mix(vec3<f32>(1.0), in.color, metal);
    // Metals mirror a simple bright-sky, dark-floor surround.
    let sky = smoothstep(-0.3, 0.8, reflect(-view, n).y);
    let body = mix(in.color * shade, in.color * (0.15 + 0.85 * sky), metal * 0.75);
    let lit = body + tint * highlight;
    return vec4<f32>(mix(lit, in.color * 1.15, in.surface.z), 1.0);
}
