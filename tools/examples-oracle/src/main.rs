//! `examples-oracle OURS WGPU RENDERER [NAME...]`: compares pictures.
//!
//! `OURS` is a directory with `NAME.rgba` files of `bgpu-examples`. `WGPU` is a checkout of wgpu where its examples'
//! tests ran, which leaves `*-actual.png` files next to each `screenshot.png`. `RENDERER` is how the name of those
//! begins, such as `vulkan` or `dx12-NVIDIA`.
//!
//! Each picture is held against the screenshot as wgpu's test does it, and against what wgpu drew, pixel by pixel.

use std::path::{Path, PathBuf};

/// Name, directory, screenshot, the highest mean, and the highest value of a percentile. The last five are not tests of
/// wgpu and have no screenshot, so they are only held against what it draws.
type Picture = (
    &'static str,
    &'static str,
    &'static str,
    f32,
    Option<(f32, f32)>,
);

const PICTURES: &[Picture] = &[
    ("boids", "boids", "screenshot", 0.005, None),
    (
        "bunnymark",
        "bunnymark",
        "screenshot",
        0.05,
        Some((0.99, 0.37)),
    ),
    (
        "conservative-raster",
        "conservative_raster",
        "screenshot",
        0.0,
        None,
    ),
    ("cube", "cube", "screenshot", 0.041, None),
    (
        "cube-lines",
        "cube",
        "screenshot-lines",
        0.05,
        Some((0.95, 0.36)),
    ),
    ("mesh_shader", "mesh_shader", "screenshot", 0.005, None),
    ("mipmap", "mipmap", "screenshot", 0.02, None),
    (
        "mipmap-query",
        "mipmap",
        "screenshot_query",
        0.03,
        Some((0.99, 0.1)),
    ),
    (
        "msaa-line",
        "msaa_line",
        "screenshot",
        0.065,
        Some((0.5, 0.29)),
    ),
    (
        "multiple_render_targets",
        "multiple_render_targets",
        "screenshot",
        0.014,
        None,
    ),
    (
        "ray_aabb_compute",
        "ray_aabb_compute",
        "screenshot",
        0.02,
        None,
    ),
    (
        "ray_cube_compute",
        "ray_cube_compute",
        "screenshot",
        0.02,
        None,
    ),
    (
        "ray_cube_fragment",
        "ray_cube_fragment",
        "screenshot",
        0.02,
        None,
    ),
    (
        "ray_cube_normals",
        "ray_cube_normals",
        "screenshot",
        0.02,
        None,
    ),
    ("ray_scene", "ray_scene", "screenshot", 0.02, None),
    ("ray_shadows", "ray_shadows", "screenshot", 0.02, None),
    (
        "ray_traced_triangle",
        "ray_traced_triangle",
        "screenshot",
        0.02,
        None,
    ),
    ("shadow", "shadow", "screenshot", 0.026, None),
    ("skybox", "skybox", "screenshot", 0.02, None),
    ("skybox-bc7", "skybox", "screenshot_bc7", 0.02, None),
    ("skybox-etc2", "skybox", "screenshot_etc2", 0.016, None),
    ("skybox-astc", "skybox", "screenshot_astc", 0.017, None),
    (
        "srgb-blend-srg",
        "srgb_blend",
        "screenshot-srgb",
        0.04,
        None,
    ),
    (
        "srgb-blend-linear",
        "srgb_blend",
        "screenshot-linear",
        0.04,
        None,
    ),
    (
        "stencil-triangles",
        "stencil_triangles",
        "screenshot",
        0.04,
        None,
    ),
    (
        "texture-arrays",
        "texture_arrays",
        "screenshot",
        0.0001,
        None,
    ),
    (
        "texture-arrays-uniform",
        "texture_arrays",
        "screenshot",
        0.0001,
        None,
    ),
    (
        "texture-arrays-non-uniform",
        "texture_arrays",
        "screenshot",
        0.0001,
        None,
    ),
    ("water", "water", "screenshot", 0.018, None),
    ("multiview", "multiview", "screenshot", 0.0, None),
    (
        "render-with-compute",
        "render_with_compute",
        "screenshot",
        0.0,
        None,
    ),
    (
        "storage_texture",
        "storage_texture",
        "screenshot",
        0.0,
        None,
    ),
    (
        "render_to_texture",
        "render_to_texture",
        "screenshot",
        0.0,
        None,
    ),
    ("uniform-values", "uniform_values", "screenshot", 0.0, None),
];

fn read_png(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut reader = png::Decoder::new(file).read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    Some((info.width, info.height, data))
}

fn rgb(data: &[u8]) -> Vec<u8> {
    data.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect()
}

/// What wgpu drew, if it did.
fn actual(dir: &Path, screenshot: &str, renderer: &str) -> Option<PathBuf> {
    let start = format!("{screenshot}-{renderer}");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            name.starts_with(&start) && name.ends_with("-actual.png")
        })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ours, wgpu, renderer, only @ ..] = args.as_slice() else {
        eprintln!("usage: examples-oracle OURS WGPU RENDERER [NAME...]");
        std::process::exit(2)
    };
    let mut is_good = true;
    for &(name, dir, screenshot, max_mean, percentile) in PICTURES {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        let dir = Path::new(wgpu).join("examples/features/src").join(dir);
        let theirs = actual(&dir, screenshot, renderer).and_then(|p| read_png(&p));
        let Ok(pixels) = std::fs::read(Path::new(ours).join(format!("{name}.rgba"))) else {
            println!(
                "{name}: not drawn{}",
                if theirs.is_some() {
                    ", but wgpu does"
                } else {
                    ""
                }
            );
            is_good &= theirs.is_none();
            continue;
        };
        let mut fits = true;
        let mut mean = 0.0;
        if let Some((width, height, reference)) = read_png(&dir.join(format!("{screenshot}.png"))) {
            if pixels.len() != reference.len() {
                println!(
                    "{name}: {} bytes instead of {}",
                    pixels.len(),
                    reference.len()
                );
                is_good = false;
                continue;
            }
            let map = nv_flip::flip(
                nv_flip::FlipImageRgb8::with_data(width, height, &rgb(&reference)),
                nv_flip::FlipImageRgb8::with_data(width, height, &rgb(&pixels)),
                nv_flip::DEFAULT_PIXELS_PER_DEGREE,
            );
            let mut pool = nv_flip::FlipPool::from_image(&map);
            mean = pool.mean();
            fits = mean <= max_mean;
            if let Some((p, max)) = percentile {
                fits &= pool.get_percentile(p, true) <= max;
            }
        }
        let equal = match theirs {
            None => "wgpu did not draw it".to_owned(),
            Some((_, _, t)) => {
                let pairs = || t.as_chunks::<4>().0.iter().zip(pixels.as_chunks::<4>().0);
                let count = pairs().filter(|(a, b)| a != b).count();
                let most = t
                    .iter()
                    .zip(&pixels)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max()
                    .unwrap_or(0);
                is_good &= count == 0;
                if count == 0 {
                    "equal to wgpu".to_owned()
                } else {
                    format!("{count} pixels differ from wgpu, by up to {most}")
                }
            }
        };
        is_good &= fits;
        println!(
            "{name}: {}, mean {mean:.6} of {max_mean}, {equal}",
            if fits { "fits" } else { "DOES NOT FIT" }
        );
    }
    std::process::exit(if is_good { 0 } else { 1 })
}
