//! Compares the SPIR-V that `bnaga-parity spv` wrote with naga's, word for word.
//!
//! One thing is not compared: the order of the variables at the start of a function, where naga
//! follows a hash map and bnaga the source. Both are sorted by id first.

use crate::{constants, options, parse};
use naga::back::{pipeline_constants::process_overrides, spv, TaskDispatchLimits};
use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
use std::{fs, panic, path::Path, process::ExitCode};

pub const VARIANTS: [&str; 5] = ["restrict", "zero", "plain", "debug", "shader-only"];

fn all(policy: BoundsCheckPolicy) -> BoundsCheckPolicies {
    BoundsCheckPolicies { index: policy, buffer: policy, image_load: policy, binding_array: policy }
}

/// The options that `variant` in `pkg/bnaga-parity/spv.blood` gives `name`.
pub fn variant<'a>(name: &str, bindings: &spv::BindingMap, file: &'a str, text: &'a str) -> spv::Options<'a> {
    use spv::WriterFlags as Flags;
    let base = || spv::Options {
        binding_map: bindings.clone(),
        flags: Flags::ADJUST_COORDINATE_SPACE | Flags::LABEL_VARYINGS | Flags::CLAMP_FRAG_DEPTH,
        ..Default::default()
    };
    match name {
        "restrict" => spv::Options { lang_version: (1, 4), bounds_check_policies: all(BoundsCheckPolicy::Restrict), ..base() },
        "zero" => spv::Options {
            lang_version: (1, 5),
            bounds_check_policies: all(BoundsCheckPolicy::ReadZeroSkipWrite),
            task_dispatch_limits: Some(TaskDispatchLimits { max_mesh_workgroups_per_dim: 256, max_mesh_workgroups_total: 1024 }),
            ..base()
        },
        "plain" => spv::Options {
            lang_version: (1, 6),
            flags: Flags::empty(),
            zero_initialize_workgroup_memory: spv::ZeroInitializeWorkgroupMemoryMode::Native,
            force_loop_bounding: false,
            ray_query_initialization_tracking: false,
            trace_ray_argument_validation: false,
            use_storage_input_output_16: false,
            mesh_shader_primitive_indices_clamp: false,
            emit_int_div_checks: false,
            ..base()
        },
        "debug" => spv::Options {
            lang_version: (1, 4),
            flags: base().flags
                | Flags::DEBUG
                | Flags::FORCE_POINT_SIZE
                | Flags::PRINT_ON_RAY_QUERY_INITIALIZATION_FAIL
                | Flags::PRINT_ON_TRACE_RAYS_FAIL
                | Flags::COPY_MATRIX_PARAMETERS,
            zero_initialize_workgroup_memory: spv::ZeroInitializeWorkgroupMemoryMode::None,
            debug_info: Some(spv::DebugInfo { source_code: text, file_name: file, language: spv::SourceLanguage::WGSL }),
            ..base()
        },
        _ => spv::Options { lang_version: (1, 4), capabilities: Some([spv::Capability::Shader].into_iter().collect()), ..base() },
    }
}

#[derive(Default)]
struct Tally {
    same: usize,
    errors: usize,
    different: usize,
    /// naga panicked, so there is nothing to compare with.
    panicked: usize,
}

pub fn compare(shaders: &Path, written: &Path) -> ExitCode {
    let mut tally = Tally::default();
    // Its panics are counted, not shown.
    panic::set_hook(Box::new(|_| {}));
    for name in options::tests(shaders, &["wgsl"]) {
        let Ok(mut module) = parse(&shaders.join(&name)) else { continue };
        let Ok(info) = options::prepare(&mut module) else { continue };
        let text = fs::read_to_string(shaders.join(&name)).unwrap();
        let test = options::read(shaders, &name);
        let given = if test.pipeline_constants.is_empty() { constants(&module, false) } else { test.pipeline_constants.clone() };
        let (module, info) = match process_overrides(&module, &info, None, &given) {
            Ok(made) => made,
            Err(e) => {
                tally.add(&format!("{name}.own"), Err(e.to_string()), written);
                continue;
            }
        };
        let shared = naga_test::WriterSharedOptions {
            mesh_output_validation: test.mesh_output_validation,
            task_limits: test.task_limits,
            bounds_checks_policies: test.bounds_check_policies,
        };
        let own = test.spv.to_options(
            &shared,
            Some(spv::DebugInfo { source_code: &text, file_name: &name, language: spv::SourceLanguage::Unknown }),
        );
        let mut run = |to: String, options: &spv::Options, entry: Option<&naga::EntryPoint>| {
            let pipeline = entry.map(|e| spv::PipelineOptions { shader_stage: e.stage, entry_point: e.name.clone() });
            match panic::catch_unwind(panic::AssertUnwindSafe(|| spv::write_vec(&module, &info, options, pipeline.as_ref()))) {
                Ok(made) => tally.add(&to, made.map_err(|e| e.to_string()), written),
                Err(_) => {
                    tally.panicked += 1;
                    println!("{to}: naga panics");
                }
            }
        };
        run(format!("{name}.own"), &own, None);
        for v in VARIANTS {
            run(format!("{name}.{v}"), &variant(v, &own.binding_map, &name, &text), None);
        }
        for (i, entry) in module.entry_points.iter().enumerate() {
            run(format!("{name}.own.{i}"), &own, Some(entry));
            run(format!("{name}.{}.{i}", VARIANTS[0]), &variant(VARIANTS[0], &own.binding_map, &name, &text), Some(entry));
        }
    }
    println!(
        "{} identical, {} the same error, {} different, {} where naga panics",
        tally.same, tally.errors, tally.different, tally.panicked
    );
    ExitCode::from(u8::from(tally.different > 0 || tally.same == 0))
}

impl Tally {
    fn add(&mut self, name: &str, theirs: Result<Vec<u32>, String>, written: &Path) {
        let ours = match fs::read(written.join(format!("{name}.spv"))) {
            Ok(bytes) => Ok(bytes.chunks(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect::<Vec<u32>>()),
            Err(_) => Err(fs::read_to_string(written.join(format!("{name}.err"))).unwrap_or_else(|_| "nothing written".into())),
        };
        let problem = match (theirs, ours) {
            (Ok(a), Ok(b)) => {
                let (a, b) = (instructions(&a), instructions(&b));
                (a != b).then(|| first_difference(&a, &b))
            }
            (Err(a), Err(b)) => {
                if a == b {
                    self.errors += 1;
                    return;
                }
                Some(format!("naga fails with `{a}`, bnaga with `{b}`"))
            }
            (Ok(_), Err(b)) => Some(format!("only bnaga fails: {b}")),
            (Err(a), Ok(_)) => Some(format!("only naga fails: {a}")),
        };
        match problem {
            None => self.same += 1,
            Some(p) => {
                self.different += 1;
                println!("{name}: {p}");
            }
        }
    }
}

/// The header and each instruction, with the variables of each function in order of id.
fn instructions(words: &[u32]) -> Vec<Vec<u32>> {
    const VARIABLE: u32 = 59;
    const LABEL: u32 = 248;
    let mut out = vec![words[..5].to_vec()];
    let mut at = 5;
    while at < words.len() {
        let len = ((words[at] >> 16) as usize).clamp(1, words.len() - at);
        out.push(words[at..at + len].to_vec());
        at += len;
    }
    let mut i = 0;
    while i < out.len() {
        i += 1;
        if out[i - 1][0] & 0xFFFF != LABEL {
            continue;
        }
        let end = out[i..].iter().position(|x| x[0] & 0xFFFF != VARIABLE).map_or(out.len(), |n| i + n);
        out[i..end].sort_by_key(|x| x[2]);
    }
    out
}

fn first_difference(a: &[Vec<u32>], b: &[Vec<u32>]) -> String {
    let show = |x: Option<&Vec<u32>>| match x {
        Some(x) => format!("{:?} {:?}", spirv::Op::from_u32(x[0] & 0xFFFF), &x[1..x.len().min(9)]),
        None => "the end".into(),
    };
    // The bound in the header differs whenever anything else does.
    let i = (1..a.len().max(b.len())).find(|&i| a.get(i) != b.get(i)).unwrap_or(0);
    format!("instruction {i} of {}: {} against {}", a.len(), show(a.get(i)), show(b.get(i)))
}
