//! Every limit of every preset, and every way of comparing and combining limits.

use crate::{line, Out};
use wgpu_types::*;

/// One line per limit, from the `Debug` output, so that no limit can be forgotten.
pub fn limit_lines(out: &mut Out, tag: &str, limits: &Limits) {
    let text = format!("{limits:#?}");
    for field in text.lines().filter(|l| l.starts_with(' ')) {
        line!(out, "L {tag} {}", field.trim().trim_end_matches(','));
    }
}

fn presets() -> Vec<Limits> {
    let mixed = Limits::downlevel_defaults()
        .using_resolution(Limits::unlimited())
        .using_alignment(Limits::defaults());
    vec![
        Limits::defaults(),
        Limits::downlevel_defaults(),
        Limits::downlevel_webgl2_defaults(),
        Limits::unlimited(),
        mixed,
    ]
}

pub fn print(out: &mut Out) {
    let presets = presets();
    for (i, a) in presets.iter().enumerate() {
        let i_tag = i.to_string();
        limit_lines(out, &i_tag, a);
        limit_lines(
            out,
            &format!("{i}.acceleration_min"),
            &a.clone()
                .using_minimum_supported_acceleration_structure_values(),
        );
        limit_lines(
            out,
            &format!("{i}.ray_tracing_min"),
            &a.clone()
                .using_minimum_supported_ray_tracing_pipeline_values(),
        );
        limit_lines(
            out,
            &format!("{i}.mesh_min"),
            &a.clone().using_recommended_minimum_mesh_shader_values(),
        );
        let mut native = a.clone();
        native.zero_native_only();
        limit_lines(out, &format!("{i}.web"), &native);
        for (j, b) in presets.iter().enumerate() {
            line!(out, "L check {i},{j} {}", a.check_limits(b));
            for fatal in [false, true] {
                let mut failed = Vec::new();
                a.check_limits_with_fail_fn(b, fatal, |name, wanted, allowed| {
                    failed.push(format!("L fail {i},{j},{fatal} {name} {wanted} {allowed}"));
                });
                out.0.append(&mut failed);
            }
            let pair = format!("{i},{j}");
            limit_lines(
                out,
                &format!("{pair}.better"),
                &a.clone().or_better_values_from(b),
            );
            limit_lines(
                out,
                &format!("{pair}.worse"),
                &a.clone().or_worse_values_from(b),
            );
            limit_lines(
                out,
                &format!("{pair}.resolution"),
                &a.clone().using_resolution(b.clone()),
            );
            limit_lines(
                out,
                &format!("{pair}.alignment"),
                &a.clone().using_alignment(b.clone()),
            );
            limit_lines(
                out,
                &format!("{pair}.acceleration"),
                &a.clone().using_acceleration_structure_values(b.clone()),
            );
        }
    }
}
