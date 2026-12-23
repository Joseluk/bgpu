// Ways for a vertex and a fragment shader not to fit, which naga's tests lack.

struct Outputs {
    @builtin(position) position: vec4f,
    @location(0) plain: vec4f,
    @location(1) @interpolate(linear, centroid) centroid: vec4f,
    @location(2) @interpolate(flat, either) flat_either: u32,
    @location(27) last: f32,
}

@vertex fn vs(@location(0) a: vec4f, @location(3) b: vec2u, @location(5) c: i32) -> Outputs {
    var out: Outputs;
    out.position = a;
    out.flat_either = b.x + u32(c);
    return out;
}

@vertex fn vs_double() -> @builtin(position) @invariant vec4f { return vec4f(); }

struct Many {
    @builtin(position) position: vec4f,
    @location(0) a: f32, @location(1) b: f32, @location(2) c: f32, @location(3) d: f32,
}
@vertex fn vs_many() -> Many { return Many(); }


@fragment fn fs_right(@location(0) a: vec4f, @location(1) @interpolate(linear, centroid) b: vec4f) -> @location(0) vec4f { return a + b; }
@fragment fn fs_sampling(@location(1) @interpolate(linear, sample) b: vec4f) -> @location(0) vec4f { return b; }
@fragment fn fs_interpolation(@location(1) @interpolate(perspective, centroid) b: vec4f) -> @location(0) vec4f { return b; }
@fragment fn fs_type(@location(0) a: vec3f) -> @location(0) vec4f { return a.xyzz; }
@fragment fn fs_flat(@location(2) @interpolate(flat, first) c: u32) -> @location(0) vec4u { return vec4u(c); }
@fragment fn fs_last(@location(27) last: f32) -> @location(7) vec4f { return vec4f(last); }
@fragment fn fs_beyond(@location(28) x: f32) -> @location(0) vec4f { return vec4f(x); }

struct FragmentMany {
    @builtin(position) position: vec4f, @builtin(front_facing) front: bool, @builtin(sample_index) index: u32,
    @builtin(sample_mask) mask: u32,
    @location(0) a: f32, @location(1) b: f32, @location(2) c: f32, @location(3) d: f32,
}
@fragment fn fs_many(in: FragmentMany) -> @location(0) vec4f { return vec4f(in.a, in.b, in.c, in.d); }

struct Depth { @builtin(frag_depth) depth: f32, @location(0) color: vec2f, @location(2) more: vec3i }
@fragment fn fs_depth() -> Depth { return Depth(); }
