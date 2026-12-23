//! Calls about pipelines.
//!
//!     compute P layout= module= entry= constants=k:v,.. nozero cache=
//!     render P layout= vmodule= ventry= vconstants= buffers=.. fmodule= fentry= fconstants= targets=.. ..
//!     render P tmodule= mmodule= ..            with mesh shaders; the task shader may be left out
//!     getlayout L P 0                          the layout of a group of P
//!     cache C data=1,2,.. fallback
//!     passthrough S entries=a,b spirv hlsl ..  with something for each language that is named
//!     subgroup P
//!
//! Lists of a render pipeline, with `-` for nothing:
//!
//!     buffers=stride/v or i/Format@location+offset/..,..
//!     targets=format/mask/src-op-dst/src-op-dst,..   the blending of color and alpha
//!     depth=format depthwrite=true depthcompare=Less bias= slope= biasclamp=
//!     front=compare-fail-depthfail-pass back= stencilread= stencilwrite=
//!     topology= strip= cw cull= unclipped polygon= conservative samples= mask= alphacoverage multiview=
use super::{Run, args, list, narrow, number, wgc, wgt, Line};
use std::borrow::Cow;
use std::sync::Arc;
use wgc::pipeline as pipe;

fn component(s: &str) -> wgt::BlendComponent {
    let c: Vec<&str> = s.split('-').collect();
    wgt::BlendComponent { src_factor: args::blend_factor(c[0]), operation: args::blend_op(c[1]), dst_factor: args::blend_factor(c[2]) }
}

fn target(t: &str) -> Option<wgt::ColorTargetState> {
    if t == "-" { return None; }
    let p: Vec<&str> = t.split('/').collect();
    Some(wgt::ColorTargetState {
        format: args::format(p[0]),
        blend: if p.len() > 2 { Some(wgt::BlendState { color: component(p[2]), alpha: component(p[3]) }) } else { None },
        write_mask: p.get(1).map_or(wgt::ColorWrites::ALL, |m| args::color_writes(m)),
    })
}

fn vertex_buffer(b: &str) -> Option<pipe::VertexBufferLayout<'static>> {
    if b == "-" { return None; }
    let p: Vec<&str> = b.split('/').collect();
    let mut attributes = vec![];
    for a in &p[2..] {
        let (f, rest) = a.split_once('@').unwrap();
        let (at, offset) = rest.split_once('+').unwrap();
        attributes.push(wgt::VertexAttribute { format: args::vertex_format(f), offset: number(offset), shader_location: narrow(at) });
    }
    let step_mode = if p[1] == "i" { wgt::VertexStepMode::Instance } else { wgt::VertexStepMode::Vertex };
    Some(pipe::VertexBufferLayout { array_stride: number(p[0]), step_mode, attributes: Cow::Owned(attributes) })
}

fn face(s: Option<&str>) -> wgt::StencilFaceState {
    let Some(s) = s else { return wgt::StencilFaceState::IGNORE };
    let p: Vec<&str> = s.split('-').collect();
    wgt::StencilFaceState { compare: args::compare(p[0]), fail_op: args::stencil_op(p[1]), depth_fail_op: args::stencil_op(p[2]), pass_op: args::stencil_op(p[3]) }
}

fn depth_stencil(l: &Line) -> Option<wgt::DepthStencilState> {
    let float = |k: &str| l.key(k).map_or(0.0, |s| s.parse().unwrap());
    Some(wgt::DepthStencilState {
        format: args::format(l.key("depth")?),
        depth_write_enabled: l.key("depthwrite").map(|s| s == "true"),
        depth_compare: l.key("depthcompare").map(args::compare),
        stencil: wgt::StencilState { front: face(l.key("front")), back: face(l.key("back")), read_mask: l.n("stencilread", 255), write_mask: l.n("stencilwrite", 255) },
        bias: wgt::DepthBiasState { constant: l.n::<u32>("bias", 0) as i32, slope_scale: float("slope"), clamp: float("biasclamp") },
    })
}

impl Run {
    pub(super) fn call_pipeline(&mut self, l: &Line, body: &str) -> Result<Option<String>, String> {
        let name = l.word(0).to_string();
        let label = l.label();
        match l.op {
            "compute" => {
                let desc = pipe::ComputePipelineDescriptor { label, layout: self.layout_of(l)?, stage: self.stage(l, "")?, cache: self.cache_of(l)? };
                self.compute.insert(name, self.dev().raw.create_compute_pipeline(desc));
            }
            "render" => {
                let vertex = if l.key("mmodule").is_some() {
                    let task = if l.key("tmodule").is_some() { Some(pipe::TaskState { stage: self.stage(l, "t")? }) } else { None };
                    pipe::RenderPipelineVertexProcessor::Mesh(task, pipe::MeshState { stage: self.stage(l, "m")? })
                } else {
                    pipe::RenderPipelineVertexProcessor::Vertex(pipe::VertexState { stage: self.stage(l, "v")?, buffers: Cow::Owned(l.list("buffers").into_iter().map(vertex_buffer).collect()) })
                };
                let targets = Cow::Owned(l.list("targets").into_iter().map(target).collect());
                let desc = pipe::GeneralRenderPipelineDescriptor {
                    label,
                    layout: self.layout_of(l)?,
                    vertex,
                    primitive: wgt::PrimitiveState {
                        topology: l.key("topology").map_or(Default::default(), args::topology),
                        strip_index_format: l.key("strip").map(|s| if s == "Uint16" { wgt::IndexFormat::Uint16 } else { wgt::IndexFormat::Uint32 }),
                        front_face: if l.has("cw") { wgt::FrontFace::Cw } else { wgt::FrontFace::Ccw },
                        cull_mode: l.key("cull").map(|s| if s == "Front" { wgt::Face::Front } else { wgt::Face::Back }),
                        unclipped_depth: l.has("unclipped"),
                        polygon_mode: l.key("polygon").map_or(Default::default(), args::polygon),
                        conservative: l.has("conservative"),
                    },
                    depth_stencil: depth_stencil(l),
                    multisample: wgt::MultisampleState { count: l.n("samples", 1), mask: l.n("mask", !0), alpha_to_coverage_enabled: l.has("alphacoverage") },
                    fragment: if l.key("fmodule").is_some() { Some(pipe::FragmentState { stage: self.stage(l, "f")?, targets }) } else { None },
                    multiview_mask: l.opt::<u32>("multiview").and_then(std::num::NonZeroU32::new),
                    cache: self.cache_of(l)?,
                };
                self.render.insert(name, self.dev().raw.create_render_pipeline(desc));
            }
            "getlayout" => {
                let i = narrow(l.word(2));
                let of = l.word(1);
                let g = if let Some(p) = self.compute.get(of) { p.get_bind_group_layout(i) } else if let Some(p) = self.render.get(of) { p.get_bind_group_layout(i) } else {
                    // As `wgpu` does it.
                    let (g, e) = self.ray_pipelines.get(of).ok_or(of)?.get_bind_group_layout(i);
                    if let Some(e) = e { self.dev().raw.handle_error_nolabel(e, "RayTracingPipeline::get_bind_group_layout"); }
                    g
                };
                self.layouts.insert(name, g);
            }
            "subgroup" => return Ok(Some(format!("{:?}", self.compute.get(&name).ok_or(name)?.get_subgroup_size()))),
            "cache" => {
                let data: Option<Vec<u8>> = l.key("data").map(|s| list(s).into_iter().map(narrow).collect());
                let d = self.dev();
                let (c, e) = unsafe { d.raw.create_pipeline_cache(&pipe::PipelineCacheDescriptor { label: label.clone(), data: data.map(Cow::Owned), fallback: l.has("fallback") }) };
                // As `wgpu` does it.
                if let Some(e) = e { d.raw.handle_error(e, label.as_deref(), "Device::device_create_pipeline_cache_init"); }
                let text = format!("{:?}", c.get_data());
                self.caches.insert(name, c);
                return Ok(Some(text));
            }
            "passthrough" => {
                let entry_points: Vec<_> = l.list("entries").into_iter().map(|e| wgt::PassthroughShaderEntryPoint { name: Cow::Owned(e.to_string()), workgroup_size: (1, 1, 1) }).collect();
                let text = |w: &str| if l.has(w) { Some(Cow::Owned(body.to_string())) } else { None };
                let bytes = |w: &str| if l.has(w) { Some(Cow::Owned(body.as_bytes().to_vec())) } else { None };
                let desc = pipe::ShaderModuleDescriptorPassthrough {
                    label, entry_points: Cow::Owned(entry_points),
                    spirv: if l.has("spirv") { Some(Cow::Owned(vec![0x07230203])) } else { None },
                    dxil: bytes("dxil"), metallib: bytes("metallib"), hlsl: text("hlsl"), msl: text("msl"), glsl: text("glsl"), wgsl: text("wgsl"),
                };
                let s = unsafe { self.dev().raw.create_shader_module_passthrough(&desc) };
                let info = messages(&s);
                self.shaders.insert(name, s);
                return Ok(Some(info));
            }
            op => panic!("no call {op}"),
        }
        Ok(None)
    }

    pub(super) fn layout_of(&self, l: &Line) -> Result<Option<Arc<wgc::binding_model::PipelineLayout>>, String> {
        l.key("layout").map(|n| self.pipeline_layouts.get(n).cloned().ok_or(n.into())).transpose()
    }
    pub(super) fn cache_of(&self, l: &Line) -> Result<Option<Arc<pipe::PipelineCache>>, String> {
        l.key("cache").map(|n| self.caches.get(n).cloned().ok_or(n.into())).transpose()
    }

    pub(super) fn stage(&self, l: &Line, prefix: &str) -> Result<pipe::ProgrammableStageDescriptor<'static>, String> {
        let n = l.key(&format!("{prefix}module")).unwrap();
        let mut constants: naga::back::PipelineConstants = Default::default();
        for c in l.list(&format!("{prefix}constants")) { let (k, v) = c.split_once(':').unwrap(); constants.insert(k.into(), v.parse().unwrap()); }
        Ok(pipe::ProgrammableStageDescriptor {
            module: self.shaders.get(n).cloned().ok_or(n)?,
            entry_point: l.key(&format!("{prefix}entry")).map(|s| Cow::Owned(s.into())),
            constants,
            zero_initialize_workgroup_memory: !l.has("nozero"),
        })
    }
}

/// What the compiler said: the kind, the place and the first line of each.
pub(super) fn messages(s: &pipe::ShaderModule) -> String {
    let all: Vec<String> = s.compilation_info().messages.iter().map(|m| format!("{:?} {:?} {}", m.message_type, m.location, m.message.trim_start().lines().next().unwrap_or(""))).collect();
    all.join("\n")
}
