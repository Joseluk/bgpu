//! What the environment variables do to every setting that reads them.

use crate::{line, Out};
use wgpu_types::*;

/// Each case is a list of `name=value`.
fn cases() -> Vec<Vec<(String, String)>> {
    let mut cases: Vec<Vec<(String, String)>> = vec![Vec::new()];
    let mut one = |key: &str, values: &[&str]| {
        for value in values {
            cases.push(vec![(key.to_string(), value.to_string())]);
        }
    };
    one("WGPU_BACKEND", &["vulkan,gl", "nonsense", ""]);
    one("WGPU_POWER_PREF", &["low", "HIGH", "none", "max", ""]);
    one("WGPU_METAL_MSL_VERSION", &["2.4", " 3.0 ", "9", ""]);
    one("WGPU_METAL_PROBE_MSL_VERSION", &["", "0", "1"]);
    one(
        "WGPU_GLES_MINOR_VERSION",
        &["automatic", "0", "1", "2", "3", "AUTOMATIC"],
    );
    one("WGPU_GL_FENCE_BEHAVIOR", &["normal", "AutoFinish", "x"]);
    one(
        "WGPU_GL_DEBUG_FNS",
        &[
            "auto",
            "ForceEnabled",
            "force_enabled",
            "enabled",
            "disabled",
            "x",
        ],
    );
    one(
        "WGPU_DX12_COMPILER",
        &[
            "dxc",
            "DynamicDxc",
            "staticdxc",
            "fxc",
            "auto",
            "C:/X/Y.dll",
            "",
        ],
    );
    one(
        "WGPU_DX12_PRESENTATION_SYSTEM",
        &["dxgifromvisual", "Visual", "dxgifromhwnd", "HWND", "x"],
    );
    one(
        "WGPU_DX12_USE_FRAME_LATENCY_WAITABLE_OBJECT",
        &["none", "Wait", "dontwait", "x"],
    );
    one(
        "WGPU_VULKAN_SWAPCHAIN_KIND",
        &["native", "DXGI-HWND", "dxgi-visual", "x"],
    );
    one("WGPU_DX12_AGILITY_SDK_REQUIRE", &["1", "0", "2"]);
    one("WGPU_DX12_AGILITY_SDK_PATH", &["sdk"]);
    one("WGPU_DX12_AGILITY_SDK_VERSION", &["614"]);
    one("WGPU_NOOP_BACKEND", &["1", "0", "yes"]);
    for key in [
        "WGPU_VALIDATION",
        "WGPU_DEBUG",
        "WGPU_DISCARD_HAL_LABELS",
        "WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER",
        "WGPU_GPU_BASED_VALIDATION",
        "WGPU_VALIDATION_INDIRECT_CALL",
        "WGPU_STRICT_WEBGPU_COMPLIANCE",
        "WGPU_DEBUG_PRINTF",
    ] {
        one(key, &["0", "1", "false", ""]);
    }
    for version in [
        "614",
        "+7",
        "-1",
        "4294967295",
        "4294967296",
        "1.5",
        " 2",
        "",
    ] {
        for require in ["1", "?"] {
            cases.push(vec![
                ("WGPU_DX12_AGILITY_SDK_PATH".into(), "d".into()),
                ("WGPU_DX12_AGILITY_SDK_VERSION".into(), version.into()),
                ("WGPU_DX12_AGILITY_SDK_REQUIRE".into(), require.into()),
            ]);
        }
    }
    cases
}

fn agility(sdk: &Option<Dx12AgilitySDK>) -> String {
    match sdk {
        Some(s) => format!("{},{},{:?}", s.sdk_version, s.sdk_path, s.on_load_failure),
        None => "none".into(),
    }
}

fn options(out: &mut Out, tag: &str, o: &BackendOptions) {
    line!(
        out,
        "{tag} gl={:?},{:?},{:?}",
        o.gl.gles_minor_version,
        o.gl.fence_behavior,
        o.gl.debug_fns
    );
    line!(
        out,
        "{tag} dx12={:?},{:?},{:?},{:?} sdk={}",
        o.dx12.shader_compiler,
        o.dx12.presentation_system,
        o.dx12.latency_waitable_object,
        o.dx12.force_shader_model.get(),
        agility(&o.dx12.agility_sdk)
    );
    line!(
        out,
        "{tag} vulkan={:?} sdk={}",
        o.vulkan.swapchain_kind,
        agility(&o.vulkan.agility_sdk)
    );
    line!(
        out,
        "{tag} metal={:?},{} noop={}",
        o.metal.msl_version,
        o.metal.probe_msl_version,
        o.noop.enable
    );
}

/// Options that are far from the defaults, to see what `with_env` keeps.
fn configured() -> BackendOptions {
    let sdk = Dx12AgilitySDK {
        sdk_version: 1,
        sdk_path: "mine".into(),
        on_load_failure: Dx12AgilitySDKLoadFailure::Error,
    };
    BackendOptions {
        gl: GlBackendOptions {
            gles_minor_version: Gles3MinorVersion::Version1,
            fence_behavior: GlFenceBehavior::AutoFinish,
            debug_fns: GlDebugFns::Disabled,
        },
        dx12: Dx12BackendOptions {
            shader_compiler: Dx12Compiler::Fxc,
            presentation_system: Dx12SwapchainKind::DxgiFromVisual,
            latency_waitable_object: Dx12UseFrameLatencyWaitableObject::DontWait,
            force_shader_model: unsafe {
                ForceShaderModelToken::with_shader_model(DxcShaderModel::V6_2)
            },
            agility_sdk: Some(sdk.clone()),
        },
        vulkan: VulkanBackendOptions {
            swapchain_kind: VulkanSwapchainKind::DxgiFromVisual,
            agility_sdk: Some(sdk),
        },
        metal: MetalBackendOptions {
            msl_version: Some(MetalShadingLanguageVersion::Version1_1),
            probe_msl_version: false,
        },
        noop: NoopBackendOptions::enabled(),
    }
}

fn clear() {
    let ours: Vec<_> = std::env::vars_os()
        .map(|(key, _)| key)
        .filter(|key| key.to_string_lossy().to_uppercase().starts_with("WGPU_"))
        .collect();
    for key in ours {
        std::env::remove_var(key);
    }
}

pub fn print(out: &mut Out) {
    for (i, case) in cases().iter().enumerate() {
        clear();
        for (key, value) in case {
            std::env::set_var(key, value);
        }
        let tag = format!("Z {i}");
        options(
            out,
            &format!("{tag} new"),
            &BackendOptions::from_env_or_default(),
        );
        options(
            out,
            &format!("{tag} default"),
            &BackendOptions::default().with_env(),
        );
        options(out, &format!("{tag} configured"), &configured().with_env());
        line!(
            out,
            "{tag} flags={} {} {}",
            InstanceFlags::from_env_or_default().bits(),
            InstanceFlags::all().with_env().bits(),
            InstanceFlags::empty().with_env().bits()
        );
        let descriptor = InstanceDescriptor {
            backends: Backends::DX12,
            memory_budget_thresholds: MemoryBudgetThresholds {
                for_resource_creation: Some(50),
                for_device_loss: Some(60),
            },
            ..InstanceDescriptor::new_without_display_handle()
        }
        .with_env();
        line!(
            out,
            "{tag} instance={} {} {:?}",
            descriptor.backends.bits(),
            descriptor.flags.bits(),
            descriptor.memory_budget_thresholds.for_resource_creation
        );
        line!(
            out,
            "{tag} backends={:?} power={:?}",
            Backends::from_env().map(|b| b.bits()),
            PowerPreference::from_env()
        );
    }
    clear();
}
