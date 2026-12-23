//! Calls about render passes and bundles.
//!
//!     E.render P colors=V/load/store[/>R][/#slice],- depth=V/load/store/rw/load/store/rw ts=Q:begin:end occlusion=Q multiview=
//!         a load is load, clear, clear:value, dontcare or -; a store is store, discard or -; rw or ro. The first three of a
//!         depth attachment are of depth and the others of stencil
//!     P.pipeline R; P.group 0 G 256; P.vertex 0 B 16+32; P.vertex 0 - 0; P.index B Uint16 0+6; P.immediates 0 16
//!     P.blend 1 0 0.5 1; P.stencil 7; P.viewport 0 0 4 4 0 1; P.scissor 0 0 4 4
//!     P.draw vertices instances first first; P.drawindexed indices instances first base first; P.drawmesh 1 1 1
//!     P.indirect Draw B 0; P.multi DrawIndexed B 0 3; P.counted DrawMeshTasks B 0 C 4 3
//!     P.push a; P.pop; P.marker a; P.timestamp Q 0; P.occlusion 0; P.endocclusion; P.begin Q 0; P.stop; P.bundles X Y; P.end
//!     bundle X colors=format,- depth=format/rw/ro samples= multiview= label=
//!         takes X.pipeline and the like, where a pass and a bundle have the same
//!     X.finish B label=                                          makes the bundle B
use super::{Run, args, narrow, number, span, wgc, wgt, Line};
use std::borrow::Cow;
use std::num::NonZeroU32;
use wgc::command as cmd;

fn load<V>(s: &str, value: impl Fn(Option<&str>) -> V) -> Option<wgt::LoadOp<V>> {
    Some(match s.split_once(':').map_or((s, None), |(a, b)| (a, Some(b))) {
        ("-", _) => return None,
        ("load", _) => wgt::LoadOp::Load,
        ("clear", v) => wgt::LoadOp::Clear(value(v)),
        ("dontcare", _) => wgt::LoadOp::DontCare(unsafe { wgt::LoadOpDontCare::enabled() }),
        _ => panic!("no load {s}"),
    })
}

fn store(s: &str) -> Option<wgt::StoreOp> {
    match s { "-" => None, "store" => Some(wgt::StoreOp::Store), "discard" => Some(wgt::StoreOp::Discard), _ => panic!("no store {s}") }
}

fn color(s: Option<&str>) -> wgt::Color {
    let v: Vec<f64> = s.unwrap_or("0;0;0;0").split(';').map(|x| x.parse().unwrap()).collect();
    wgt::Color { r: v[0], g: v[1], b: v[2], a: v[3] }
}

/// The passes and bundle encoders have most calls in common, but no trait.
macro_rules! common {
    ($run:expr, $p:expr, $op:expr, $l:expr) => {{
        let l = $l;
        macro_rules! get { ($map:expr, $name:expr) => { match $map.get($name) { Some(x) => x.clone(), None => return Some(format!("no {}", $name)) } }; }
        match $op {
            "pipeline" => $p.set_pipeline(get!($run.render, l.word(0))),
            "group" => {
                let g = if l.word(1) == "-" { None } else { Some(get!($run.groups, l.word(1))) };
                let offsets: Vec<u32> = l.words[2..].iter().map(|s| narrow(s)).collect();
                $p.set_bind_group(narrow(l.word(0)), g, &offsets)
            }
            "vertex" => {
                let b = if l.word(1) == "-" { None } else { Some(get!($run.buffers, l.word(1)).raw.clone()) };
                let (offset, size) = span(l.word(2));
                $p.set_vertex_buffer(narrow(l.word(0)), b, offset, size)
            }
            "index" => {
                let b = get!($run.buffers, l.word(0)).raw.clone();
                let (offset, size) = span(l.word(2));
                $p.set_index_buffer(b, if l.word(1) == "Uint16" { wgt::IndexFormat::Uint16 } else { wgt::IndexFormat::Uint32 }, offset, size)
            }
            "immediates" => { let data: Vec<u8> = (0..l.num(1)).map(|i| i as u8 + 1).collect(); $p.set_immediates(narrow(l.word(0)), &data) }
            "draw" => $p.draw(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2)), narrow(l.word(3))),
            "drawindexed" => $p.draw_indexed(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2)), l.word(3).parse().unwrap(), narrow(l.word(4))),
            "indirect" if l.word(0) == "Draw" => $p.draw_indirect(get!($run.buffers, l.word(1)).raw.clone(), l.num(2)),
            "indirect" if l.word(0) == "DrawIndexed" => $p.draw_indexed_indirect(get!($run.buffers, l.word(1)).raw.clone(), l.num(2)),
            "pop" => $p.pop_debug_group(),
            _ => panic!("no call {}", $op),
        }
        None::<String>
    }};
}

impl Run {
    /// The answer, if it is a call about these.
    pub(super) fn call_render(&mut self, l: &Line) -> Option<Option<String>> {
        if l.op == "bundle" { self.make_bundle_encoder(l); return Some(None); }
        let (who, op) = l.op.split_once('.')?;
        if op == "render" && self.encoders.contains_key(who) { return Some(self.begin_render(who, l).err().map(|n| format!("no {n}"))); }
        if let Some(mut p) = self.render_passes.remove(who) {
            let answer = self.in_render(&mut p, op, l);
            self.render_passes.insert(who.into(), p);
            return Some(answer);
        }
        let mut b = self.bundle_encoders.remove(who)?;
        if op == "finish" {
            let made = b.finish(&wgt::RenderBundleDescriptor { label: l.label() });
            self.bundles.insert(l.word(0).into(), made);
            return Some(None);
        }
        let answer = self.in_bundle(&mut b, op, l);
        self.bundle_encoders.insert(who.into(), b);
        Some(answer)
    }

    fn begin_render(&mut self, who: &str, l: &Line) -> Result<(), String> {
        let view = |n: &str| self.views.get(n).cloned().ok_or(n.to_string());
        let query_set = |n: &str| self.query_sets.get(n).cloned().ok_or(n.to_string());
        let mut colors = vec![];
        for c in l.list("colors") {
            if c == "-" { colors.push(None); continue; }
            let p: Vec<&str> = c.split('/').collect();
            let mut a = cmd::RenderPassColorAttachment { view: view(p[0])?, depth_slice: None, resolve_target: None, load_op: load(p[1], color).unwrap(), store_op: store(p[2]).unwrap() };
            for more in &p[3..] {
                if let Some(r) = more.strip_prefix('>') { a.resolve_target = Some(view(r)?) }
                if let Some(n) = more.strip_prefix('#') { a.depth_slice = Some(narrow(n)) }
            }
            colors.push(Some(a));
        }
        let depth_stencil_attachment = match l.key("depth") {
            None => None,
            Some(d) => {
                let p: Vec<&str> = d.split('/').collect();
                Some(cmd::RenderPassDepthStencilAttachment {
                    view: view(p[0])?,
                    depth: cmd::PassChannel { load_op: load(p[1], |v| v.map(|v| v.parse().unwrap())), store_op: store(p[2]), read_only: p[3] == "ro" },
                    stencil: cmd::PassChannel { load_op: load(p[4], |v| v.map(|v| number(v) as u32)), store_op: store(p[5]), read_only: p[6] == "ro" },
                })
            }
        };
        let timestamp_writes = match l.key("ts") {
            None => None,
            Some(s) => {
                let p: Vec<&str> = s.split(':').collect();
                let one = |s: &str| if s == "-" { None } else { Some(narrow(s)) };
                Some(cmd::PassTimestampWrites { query_set: query_set(p[0])?, beginning_of_pass_write_index: one(p[1]), end_of_pass_write_index: one(p[2]) })
            }
        };
        let desc = cmd::ResolvedRenderPassDescriptor {
            label: l.label(), color_attachments: Cow::Owned(colors), depth_stencil_attachment, timestamp_writes,
            occlusion_query_set: l.key("occlusion").map(query_set).transpose()?, multiview_mask: l.opt::<u32>("multiview").and_then(NonZeroU32::new),
        };
        let p = self.encoders[who].begin_render_pass(desc);
        self.render_passes.insert(l.word(0).into(), p);
        Ok(())
    }

    fn in_render(&mut self, p: &mut cmd::RenderPass, op: &str, l: &Line) -> Option<String> {
        macro_rules! get { ($map:expr, $name:expr) => { match $map.get($name) { Some(x) => x.clone(), None => return Some(format!("no {}", $name)) } }; }
        let float = |i: usize| l.word(i).parse::<f32>().unwrap();
        let f64s = |i: usize| l.word(i).parse::<f64>().unwrap();
        match (op, l.word(0)) {
            ("blend", _) => p.set_blend_constant(wgt::Color { r: f64s(0), g: f64s(1), b: f64s(2), a: f64s(3) }),
            ("stencil", _) => p.set_stencil_reference(narrow(l.word(0))),
            ("viewport", _) => p.set_viewport(float(0), float(1), float(2), float(3), float(4), float(5)),
            ("scissor", _) => p.set_scissor_rect(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2)), narrow(l.word(3))),
            ("drawmesh", _) => p.draw_mesh_tasks(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2))),
            ("indirect", "DrawMeshTasks") => p.draw_mesh_tasks_indirect(get!(self.buffers, l.word(1)).raw.clone(), l.num(2)),
            ("multi", family) => {
                let (b, offset, count) = (get!(self.buffers, l.word(1)).raw.clone(), l.num(2), narrow(l.word(3)));
                match family { "Draw" => p.multi_draw_indirect(b, offset, count), "DrawIndexed" => p.multi_draw_indexed_indirect(b, offset, count), _ => p.multi_draw_mesh_tasks_indirect(b, offset, count) }
            }
            ("counted", family) => {
                let (b, offset, c, at, max) = (get!(self.buffers, l.word(1)).raw.clone(), l.num(2), get!(self.buffers, l.word(3)).raw.clone(), l.num(4), narrow(l.word(5)));
                match family { "Draw" => p.multi_draw_indirect_count(b, offset, c, at, max), "DrawIndexed" => p.multi_draw_indexed_indirect_count(b, offset, c, at, max), _ => p.multi_draw_mesh_tasks_indirect_count(b, offset, c, at, max) }
            }
            ("push", w) => p.push_debug_group(w, 0),
            ("marker", w) => p.insert_debug_marker(w, 0),
            ("timestamp", q) => p.write_timestamp(get!(self.query_sets, q), narrow(l.word(1))),
            ("occlusion", _) => p.begin_occlusion_query(narrow(l.word(0))),
            ("endocclusion", _) => p.end_occlusion_query(),
            ("begin", q) => p.begin_pipeline_statistics_query(get!(self.query_sets, q), narrow(l.word(1))),
            ("stop", _) => p.end_pipeline_statistics_query(),
            ("bundles", _) => { let mut all = vec![]; for n in &l.words { all.push(get!(self.bundles, *n)); } p.execute_bundles(&all) }
            ("end", _) => p.end(),
            _ => return common!(self, p, op, l),
        }
        None
    }

    fn make_bundle_encoder(&mut self, l: &Line) {
        let desc = cmd::RenderBundleEncoderDescriptor {
            label: l.label(),
            color_formats: Cow::Owned(l.list("colors").into_iter().map(|f| if f == "-" { None } else { Some(args::format(f)) }).collect()),
            depth_stencil: l.key("depth").map(|d| { let p: Vec<&str> = d.split('/').collect(); wgt::RenderBundleDepthStencil { format: args::format(p[0]), depth_read_only: p[1] == "ro", stencil_read_only: p[2] == "ro" } }),
            sample_count: l.n("samples", 1),
            multiview: l.opt::<u32>("multiview").and_then(NonZeroU32::new),
        };
        let e = self.dev().raw.create_render_bundle_encoder(&desc);
        self.bundle_encoders.insert(l.word(0).into(), *e);
    }

    fn in_bundle(&mut self, p: &mut cmd::RenderBundleEncoder, op: &str, l: &Line) -> Option<String> {
        match op {
            "push" => p.push_debug_group(l.word(0)),
            "marker" => p.insert_debug_marker(l.word(0)),
            _ => return common!(self, p, op, l),
        }
        None
    }
}
