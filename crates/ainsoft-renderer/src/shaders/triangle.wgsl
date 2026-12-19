// Step 2: the first triangle.
//
// Every 3D object in a game is built from triangles, so this is
// the foundation of the whole renderer. The three corners are
// written directly in the shader (no vertex buffer yet); each
// corner has its own color and the GPU blends them across the
// face, which is why the middle is a gradient.

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    // Positions are in clip space: -1..1 across the viewport.
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.6),    // top
        vec2<f32>(-0.6, -0.5),  // bottom left
        vec2<f32>(0.6, -0.5),   // bottom right
    );
    // Aino green, Rust-crab orange, Santa-hat red.
    var colors = array<vec3<f32>, 3>(
        vec3<f32>(0.35, 0.95, 0.25),
        vec3<f32>(0.98, 0.45, 0.10),
        vec3<f32>(0.90, 0.15, 0.15),
    );
    var out: VertexOutput;
    out.position = vec4<f32>(positions[index], 0.0, 1.0);
    out.color = colors[index];
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
