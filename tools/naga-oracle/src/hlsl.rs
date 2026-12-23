//! `naga-oracle hlsl SHADERS OUT`: requires the HLSL `bnaga-parity hlsl` wrote for each shader, in
//! OUT/NAME.hlsl, to be what naga writes, with the same options, names of entry points and errors.
//! Where naga panics, bnaga must give an error of the kind it has for that. What naga writes for a
//! shader that differs goes to OUT/NAME.naga.hlsl.

use crate::options;
use naga::back::{hlsl, pipeline_constants::process_overrides, TaskDispatchLimits};
use naga::{valid::ModuleInfo, Module, ResourceBinding, ShaderStage};
use std::{borrow::Cow, fmt::Write, fs, panic, path::Path, process::ExitCode};

/// As in `pkg/bnaga-parity/hlsl.blood`, and so is everything `variant` does.
const VARIANTS: u32 = 4 + 48 + 8;

const MODELS: [hlsl::ShaderModel; 12] = {
    use hlsl::ShaderModel::*;
    [V5_0, V5_1, V6_0, V6_1, V6_2, V6_3, V6_4, V6_5, V6_6, V6_7, V6_8, V6_9]
};

#[derive(Default)]
struct Run {
    o: hlsl::Options,
    multisampled: bool,
    specialized: bool,
    paired: bool,
    raw: bool,
    lost: bool,
}

#[derive(Default)]
struct Counts {
    shaders: usize,
    same: usize,
    written: usize,
    errors: usize,
    panics: usize,
    invalid: usize,
    bad: usize,
}

pub fn compare(shaders: &Path, out: &Path) -> ExitCode {
    panic::set_hook(Box::new(|_| {}));
    let mut counts = Counts::default();
    for name in options::tests(shaders, &["wgsl"]) {
        let ours = fs::read_to_string(out.join(format!("{name}.hlsl"))).ok();
        let theirs = render(shaders, &name);
        let (ours, theirs) = match (ours, theirs) {
            (None, None) => {
                counts.invalid += 1;
                continue;
            }
            (Some(a), Some(b)) => (a, b),
            (a, _) => {
                counts.bad += 1;
                println!("{name}: only {} accepts it", if a.is_some() { "bnaga" } else { "naga" });
                continue;
            }
        };
        counts.shaders += 1;
        let (a, b) = (sections(&ours), sections(&theirs));
        let mut problems = Vec::new();
        for (i, y) in b.iter().enumerate() {
            let body = y.split_once('\n').unwrap().1;
            if a.get(i) != Some(y) {
                problems.push(first_difference(y, a.get(i).unwrap_or(&"")));
                continue;
            }
            counts.same += 1;
            match body {
                "panic\n" => counts.panics += 1,
                _ if body.starts_with("error: ") || body.starts_with("overrides: ") => counts.errors += 1,
                _ => counts.written += 1,
            }
        }
        if a.len() != b.len() {
            problems.push(format!("{} sections against {}", b.len(), a.len()));
        }
        if let Some(p) = problems.first() {
            println!("{name}: {} differ. {p}", problems.len());
            fs::write(out.join(format!("{name}.naga.hlsl")), &theirs).expect("writable directory");
        }
        counts.bad += problems.len();
    }
    let Counts { shaders, same, written, errors, panics, invalid, bad } = counts;
    println!("{same} identical in {shaders} shaders ({written} texts, {errors} errors, {panics} panics), {invalid} shaders refused, {bad} different");
    ExitCode::from(u8::from(bad > 0 || written == 0))
}

/// Each output, starting at its title.
fn sections(text: &str) -> Vec<&str> {
    let starts: Vec<usize> = text.match_indices("#### ").map(|(i, _)| i).collect();
    starts.iter().enumerate().map(|(i, &s)| &text[s..starts.get(i + 1).copied().unwrap_or(text.len())]).collect()
}

fn first_difference(theirs: &str, ours: &str) -> String {
    let title = theirs.lines().next().unwrap_or("");
    let (mut a, mut b) = (theirs.lines(), ours.lines());
    for i in 1.. {
        let (x, y) = (a.next(), b.next());
        if x != y || x.is_none() {
            return format!("{title}, line {i}: `{}` against `{}`", x.unwrap_or("(end)").trim(), y.unwrap_or("(end)").trim());
        }
    }
    unreachable!()
}

fn render(shaders: &Path, name: &str) -> Option<String> {
    let parse = |path: &Path| naga::front::wgsl::parse_str(&fs::read_to_string(path).ok()?).ok();
    let mut module = parse(&shaders.join(name))?;
    let info = options::prepare(&mut module).ok()?;
    let params = options::read(shaders, name);
    let own = params.fragment_module.as_ref().map(|f| (parse(&shaders.join(&f.path)).expect("valid fragment module"), f.entry_point.clone()));
    let mut out = String::new();
    for k in 0..VARIANTS {
        let run = variant(&params, k);
        for e in 0..=module.entry_points.len() {
            let entry = e.checked_sub(1).map(|i| (module.entry_points[i].stage, module.entry_points[i].name.clone()));
            if entry.is_none() && run.specialized {
                continue;
            }
            writeln!(out, "#### {k} {e}").unwrap();
            let own = own.as_ref().filter(|_| k < 3).map(|(m, name)| (m, name.as_str()));
            out.push_str(&one(&module, &info, &params, &run, entry, own));
        }
    }
    Some(out)
}

fn one(
    module: &Module,
    info: &ModuleInfo,
    params: &naga_test::Parameters,
    run: &Run,
    entry: Option<(ShaderStage, String)>,
    own: Option<(&Module, &str)>,
) -> String {
    let only = entry.as_ref().filter(|_| run.specialized).map(|(s, n)| (*s, n.as_str()));
    let made = match run.raw {
        true => Ok((Cow::Borrowed(module), Cow::Borrowed(info))),
        false => process_overrides(module, info, only, &params.pipeline_constants),
    };
    let (module, info) = match made {
        Ok(made) => made,
        Err(e) => return format!("overrides: {e}\n"),
    };
    let first = module.entry_points.iter().find(|e| e.stage == ShaderStage::Fragment);
    let consumer = if run.paired { first.map(|e| (&*module, e.name.as_str())) } else { own };
    let consumer = consumer.and_then(|(m, name)| hlsl::FragmentEntryPoint::new(m, name));
    let entry = entry.map(|(stage, name)| (stage, if run.lost { format!("{name}?") } else { name }));
    let pipeline = hlsl::PipelineOptions { entry_point: entry, multisampled: run.multisampled };
    let mut text = String::new();
    let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        hlsl::Writer::new(&mut text, &run.o, &pipeline).write(&module, &info, consumer.as_ref())
    }));
    match result {
        Err(_) => "panic\n".into(),
        Ok(Err(e)) => format!("error: {e}\n"),
        Ok(Ok(reflection)) => {
            text.push_str("----\n");
            for name in reflection.entry_point_names {
                match name {
                    Ok(name) => writeln!(text, "{name}").unwrap(),
                    Err(e) => writeln!(text, "error: {e}").unwrap(),
                }
            }
            text
        }
    }
}

fn target(space: u8, register: u32) -> hlsl::BindTarget {
    hlsl::BindTarget { space, register, ..Default::default() }
}

fn variant(params: &naga_test::Parameters, k: u32) -> Run {
    if k < 3 {
        let mut o = params.hlsl.clone();
        o.mesh_shader_primitive_indices_clamp = params.mesh_output_validation;
        o.task_dispatch_limits = params.task_limits;
        return Run { o, specialized: k == 1, multisampled: k == 2, ..Default::default() };
    }
    let mut o = hlsl::Options { immediates_target: Some(target(0, 0)), ..Default::default() };
    let mut multisampled = false;
    match k {
        3 => {}
        4..=51 => {
            o.shader_model = MODELS[(k as usize - 4) / 4];
            o.restrict_indexing = k & 1 != 0;
            o.force_loop_bounding = k & 2 != 0;
        }
        52 => bind_everything(&mut o, 16),
        53 => {
            bind_everything(&mut o, 2);
            o.external_texture_binding_map.clear();
        }
        54 => {
            o.shader_model = hlsl::ShaderModel::V6_5;
            o.zero_initialize_workgroup_memory = false;
            o.ray_query_initialization_tracking = false;
            o.restrict_indexing = false;
            o.force_loop_bounding = false;
            o.task_dispatch_limits = Some(TaskDispatchLimits { max_mesh_workgroups_per_dim: 5000000, max_mesh_workgroups_total: 77 });
            multisampled = true;
        }
        55 => {
            o.fake_missing_bindings = false;
            o.immediates_target = None;
        }
        58 | 59 => {}
        56 => {
            o.shader_model = hlsl::ShaderModel::V6_9;
            o.immediates_target = None;
        }
        _ => {
            bind_everything(&mut o, 1);
            o.fake_missing_bindings = true;
            o.shader_model = hlsl::ShaderModel::V6_0;
        }
    }
    Run { o, multisampled, paired: k == 3, raw: k == 58, lost: k == 59, ..Default::default() }
}

fn bind_everything(o: &mut hlsl::Options, count: u32) {
    o.shader_model = hlsl::ShaderModel::V6_6;
    o.fake_missing_bindings = false;
    o.special_constants_binding = Some(target(1, 3));
    o.immediates_target = Some(target(2, 4));
    o.sampler_heap_target = hlsl::SamplerHeapBindTargets { standard_samplers: target(5, 6), comparison_samplers: target(7, 8) };
    for group in 0..4 {
        o.sampler_buffer_binding_map.insert(hlsl::SamplerIndexBufferKey { group }, target(9, group + 10));
        let offsets = hlsl::OffsetsBindTarget { space: 11, register: group, size: 16 };
        o.dynamic_storage_buffer_offsets_targets.insert(3 - group, offsets);
        for binding in 0..count {
            let resource = ResourceBinding { group, binding };
            let even = binding % 2 == 0;
            let bound = hlsl::BindTarget {
                space: group as u8,
                register: binding + 1,
                binding_array_size: (binding % 3 == 0).then_some(7),
                dynamic_storage_buffer_offsets_index: (!even).then_some(binding),
                restrict_indexing: even,
            };
            o.binding_map.insert(resource, bound);
            if even {
                let planes = [target(0, binding), target(1, binding), target(2, binding)];
                let external = hlsl::ExternalTextureBindTarget { planes, params: target(3, binding) };
                o.external_texture_binding_map.insert(resource, external);
            }
        }
    }
}
