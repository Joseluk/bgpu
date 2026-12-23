//! Everything an adapter reports, one line per fact.

use wgpu_hal::{Adapter as _, Instance as _};

type Api = wgpu_hal::api::Vulkan;

pub fn instance() -> wgpu_hal::vulkan::Instance {
    let descriptor = wgpu_hal::InstanceDescriptor {
        name: "hal-oracle",
        flags: wgpu_types::InstanceFlags::empty(),
        memory_budget_thresholds: wgpu_types::MemoryBudgetThresholds::default(),
        backend_options: wgpu_types::BackendOptions::default(),
        telemetry: None,
        display: None,
    };
    // SAFETY: there is no telemetry and no display to outlive.
    unsafe { <Api as wgpu_hal::Api>::Instance::init(&descriptor) }.expect("no Vulkan")
}

pub fn print() {
    let instance = instance();
    // SAFETY: the instance outlives the adapters.
    let adapters = unsafe { instance.enumerate_adapters(None, None) };
    for (i, exposed) in adapters.iter().enumerate() {
        let info = &exposed.info;
        println!("A {i} name {}", info.name);
        println!("A {i} vendor {}", info.vendor);
        println!("A {i} device {}", info.device);
        println!("A {i} type {:?}", info.device_type);
        println!("A {i} bus {}", info.device_pci_bus_id);
        println!("A {i} driver {}", info.driver);
        println!("A {i} driver_info {}", info.driver_info);
        println!(
            "A {i} subgroups {}..{}",
            info.subgroup_min_size, info.subgroup_max_size
        );
        println!(
            "A {i} transient_saves_memory {:?}",
            info.transient_saves_memory
        );
        for family in &info.queue_families {
            println!("Q {i} {} {}", family.capabilities.bits(), family.num_queues);
        }
        for (name, _) in exposed.features.iter_names() {
            println!("F {i} {name}");
        }
        let c = &exposed.capabilities;
        for field in format!("{:#?}", c.limits)
            .lines()
            .filter(|l| l.starts_with(' '))
        {
            println!("L {i} {}", field.trim().trim_end_matches(','));
        }
        for (name, _) in c.downlevel.flags.iter_names() {
            println!("D {i} {name}");
        }
        println!("D {i} {:?}", c.downlevel.shader_model);
        let a = &c.alignments;
        println!("S {i} buffer_copy_offset {}", a.buffer_copy_offset);
        println!("S {i} buffer_copy_pitch {}", a.buffer_copy_pitch);
        println!(
            "S {i} uniform_bounds_check_alignment {}",
            a.uniform_bounds_check_alignment
        );
        println!("S {i} raw_tlas_instance_size {}", a.raw_tlas_instance_size);
        println!("S {i} scratch {}", a.ray_tracing_scratch_buffer_alignment);
        println!(
            "S {i} group_data_size {}",
            a.ray_tracing_pipeline_group_data_size
        );
        println!(
            "S {i} group_data_alignment {}",
            a.ray_tracing_pipeline_group_data_alignment
        );
        println!(
            "S {i} data_offset_alignment {}",
            a.ray_tracing_pipeline_data_offset_alignment
        );
        println!("R {i} {:?}", c.ray_tracing_invocation_reorder_mode);
        for m in &c.cooperative_matrix_properties {
            println!(
                "M {i} {}x{}x{} {:?} {:?} {}",
                m.m_size, m.n_size, m.k_size, m.ab_type, m.cr_type, m.saturating_accumulation
            );
        }
        for format in crate::formats::all_formats() {
            // SAFETY: the adapter is alive.
            let caps = unsafe { exposed.adapter.texture_format_capabilities(format) };
            println!("T {i} {} {}", name(format), caps.bits());
        }
        for extension in exposed.adapter.required_device_extensions(exposed.features) {
            println!("E {i} {}", extension.to_str().unwrap());
        }
        private(i, &format!("{:#?}", exposed.adapter));
    }
}

/// What the adapter keeps to itself, from its `Debug` output.
fn private(i: usize, text: &str) {
    let start = text.find("private_caps: PrivateCapabilities {").unwrap();
    let lines: Vec<&str> = text[start..].lines().collect();
    let joined = lines[1..].join(" ");
    let joined = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    println!("P {i} {joined}");
}

pub fn name(format: wgpu_types::TextureFormat) -> String {
    serde_json::to_string(&format)
        .unwrap()
        .trim_matches('"')
        .to_string()
}
