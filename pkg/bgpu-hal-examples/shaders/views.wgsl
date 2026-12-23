struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) i: u32, @builtin(view_index) view: u32) -> Out {
    let corners = array(vec2(0.0, 0.9), vec2(-0.8, -0.7), vec2(0.9, -0.5));
    let shift = vec2(0.3 * f32(view), 0.0);
    return Out(vec4(corners[i] - shift, 0.0, 1.0), vec3(f32(view), 0.5, 1.0 - f32(view)));
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> { return vec4(in.color, 1.0); }
