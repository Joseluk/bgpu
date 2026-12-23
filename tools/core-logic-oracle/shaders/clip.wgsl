// Clip distances take the place of other outputs.
enable clip_distances;

struct Five {
    @builtin(position) position: vec4f,
    @builtin(clip_distances) clip: array<f32, 5>,
    @location(0) a: f32, @location(1) b: f32, @location(2) c: f32,
}
@vertex fn vs_five() -> Five { return Five(); }

struct One { @builtin(position) position: vec4f, @builtin(clip_distances) clip: array<f32, 1>, @location(0) a: f32, @location(1) b: f32 }
@vertex fn vs_one() -> One { return One(); }

@fragment fn fs(@location(0) a: f32, @location(1) b: f32) -> @location(0) f32 { return a + b; }
