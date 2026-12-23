//! Calls about acceleration structures and ray tracing.
//!
//!     blas B triangles=format/vertices/indexformat/indices/flags,.. label= flags= boxes=count/flags,..     `-` for none
//!     tlas T max= flags=
//!     prepare B; ready B; compact C B
//!     raypipeline P gmodule= mmodule= hits=module:entry[/module:entry],.. depth= layout= cache=     as other pipelines
//!     E.build B:t:G;G  B:x:X;X  T:i:I;I          triangles, boxes and instances, in this order of kinds
//!         G is buffer/first/stride/format/vertices/indexformat/indices/flags/indexbuffer/firstindex/transformbuffer/offset
//!         X is buffer/offset/stride/count/flags; I is blas/custom/mask/index/flags/x or -
//!     E.rays P label=; P.pipeline N; P.group 0 G 256; P.immediates 0 16; P.trace 1 1 1; P.indirect B 0; P.push a; P.pop
//!     P.marker a; P.end
use super::{args, narrow, number, wgc, wgt, Line, Run};
use std::borrow::Cow;
use std::sync::Arc;
use wgc::ray_tracing as rt;
use wgc::ray_tracing_pipeline as pipe;

fn or<T>(s: &str, read: impl Fn(&str) -> T) -> Option<T> { if s == "-" { None } else { Some(read(s)) } }
fn index_format(s: &str) -> wgt::IndexFormat { if s == "Uint16" { wgt::IndexFormat::Uint16 } else { wgt::IndexFormat::Uint32 } }

fn triangle_size(p: &[&str]) -> wgt::BlasTriangleGeometrySizeDescriptor {
    wgt::BlasTriangleGeometrySizeDescriptor { vertex_format: args::vertex_format(p[0]), vertex_count: narrow(p[1]), index_format: or(p[2], index_format), index_count: or(p[3], narrow), flags: args::geometry_flags(p[4]) }
}
fn box_size(p: &[&str]) -> wgt::BlasAABBGeometrySizeDescriptor { wgt::BlasAABBGeometrySizeDescriptor { primitive_count: narrow(p[0]), flags: args::geometry_flags(p[1]) } }

/// The geometry of a structure, whose sizes the descriptors only borrow.
enum Geometries { Triangles(Vec<Triangles>), Boxes(Vec<(wgt::BlasAABBGeometrySizeDescriptor, Buffer, u64, u32)>) }
type Buffer = Arc<wgc::resource::Buffer>;
struct Triangles { size: wgt::BlasTriangleGeometrySizeDescriptor, vertices: Buffer, first: u32, stride: u64, indices: Option<Buffer>, first_index: Option<u32>, transform: Option<Buffer>, transform_offset: Option<u64> }

impl Run {
    /// The answer, if it is a call about these.
    pub(super) fn call_rays(&mut self, l: &Line) -> Option<Option<String>> {
        let name = l.word(0).to_string();
        macro_rules! blas { ($n:expr) => { match self.blases.get($n) { Some(x) => x.clone(), None => return Some(Some(format!("no {}", $n))) } }; }
        match l.op {
            "blas" => {
                let desc = wgt::CreateBlasDescriptor { label: l.label(), flags: args::structure_flags(l.key("flags").unwrap_or("")), update_mode: wgt::AccelerationStructureUpdateMode::Build };
                let parts = |k| l.list(k).into_iter().map(|g| g.split('/').collect::<Vec<_>>()).collect::<Vec<_>>();
                let sizes = if l.key("boxes").is_some() {
                    wgt::BlasGeometrySizeDescriptors::AABBs { descriptors: parts("boxes").iter().map(|p| box_size(p)).collect() }
                } else {
                    wgt::BlasGeometrySizeDescriptors::Triangles { descriptors: parts("triangles").iter().map(|p| triangle_size(p)).collect() }
                };
                let d = self.dev().raw;
                let (b, e) = d.create_blas(&desc, sizes);
                if let Some(e) = e { d.handle_error(e, l.key("label"), "Device::create_blas"); }
                self.blases.insert(name, b);
            }
            "tlas" => {
                let desc = wgt::CreateTlasDescriptor { label: l.label(), max_instances: l.n("max", 1), flags: args::structure_flags(l.key("flags").unwrap_or("")), update_mode: wgt::AccelerationStructureUpdateMode::Build };
                let d = self.dev().raw;
                let (t, e) = d.create_tlas(&desc);
                if let Some(e) = e { d.handle_error(e, l.key("label"), "Device::create_tlas"); }
                self.tlases.insert(name, t);
            }
            "prepare" => return Some(match blas!(&name).prepare_compact_async(None) {
                Ok(i) => Some(format!("Some({i})")),
                Err(e) => { self.dev().raw.handle_error_nolabel(e, "Blas::prepare_compact_async"); Some("None".into()) }
            }),
            "ready" => return Some(match blas!(&name).ready_for_compaction() {
                Ok(b) => Some(b.to_string()),
                Err(e) => { self.dev().raw.handle_error_nolabel(e, "Blas::ready_for_compaction"); Some("false".into()) }
            }),
            "compact" => {
                let (b, e) = self.dev().queue.compact_blas(&blas!(l.word(1)));
                if let Some(e) = e { self.dev().raw.handle_error_nolabel(e, "Queue::compact_blas"); }
                self.blases.insert(name, b);
            }
            "raypipeline" => return Some(self.make_ray_pipeline(l).err().map(|n| format!("no {n}"))),
            _ => {
                let (who, op) = l.op.split_once('.')?;
                if op == "build" && self.encoders.contains_key(who) { return Some(self.build(who, l).err().map(|n| format!("no {n}"))); }
                if op == "rays" && self.encoders.contains_key(who) {
                    let p = self.encoders[who].begin_ray_tracing_pass(&wgc::command::RayTracingPassDescriptor { label: l.label() });
                    self.ray_passes.insert(name, p);
                    return Some(None);
                }
                let mut p = self.ray_passes.remove(who)?;
                let answer = self.in_rays(&mut p, op, l);
                self.ray_passes.insert(who.into(), p);
                return Some(answer);
            }
        }
        Some(None)
    }

    fn make_ray_pipeline(&mut self, l: &Line) -> Result<(), String> {
        let hit = |s: &str| -> Result<_, String> {
            let (module, entry) = s.split_once(':').unwrap();
            Ok(wgc::pipeline::ProgrammableStageDescriptor {
                module: self.shaders.get(module).cloned().ok_or(module)?, entry_point: Some(Cow::Owned(entry.into())), constants: Default::default(), zero_initialize_workgroup_memory: !l.has("nozero"),
            })
        };
        let mut intersections = vec![];
        for h in l.list("hits") {
            let (closest, any) = h.split_once('/').map_or((h, None), |(a, b)| (a, Some(b)));
            intersections.push(pipe::RayTracingIntersectionDescriptor::Triangle { closest_hit: hit(closest)?, any_hit: any.map(hit).transpose()? });
        }
        let desc = pipe::RayTracingPipelineDescriptor {
            label: l.label(), layout: self.layout_of(l)?, ray_generation: self.stage(l, "g")?, miss: self.stage(l, "m")?, intersections, max_recursion_depth: l.n("depth", 1), cache: self.cache_of(l)?,
        };
        let d = self.dev().raw;
        let (p, e) = d.create_ray_tracing_pipeline(desc);
        if let Some(e) = e { d.handle_error(e, l.key("label"), "Device::create_ray_tracing_pipeline"); }
        self.ray_pipelines.insert(l.word(0).into(), p);
        Ok(())
    }

    fn build(&mut self, who: &str, l: &Line) -> Result<(), String> {
        let blas = |n: &str| self.blases.get(n).cloned().ok_or(n.to_string());
        let (mut blases, mut tlases) = (vec![], vec![]);
        for w in &l.words {
            let p: Vec<&str> = w.splitn(3, ':').collect();
            let parts = p[2].split(';').filter(|s| !s.is_empty()).map(|s| s.split('/').collect::<Vec<_>>());
            match p[1] {
                "t" => {
                    let mut all = vec![];
                    for g in parts {
                        let buffer = |s: &str| or(s, |n| self.buffer(n)).transpose();
                        all.push(Triangles {
                            size: triangle_size(&g[3..8]), vertices: self.buffer(g[0])?, first: narrow(g[1]), stride: number(g[2]), indices: buffer(g[8])?, first_index: or(g[9], narrow), transform: buffer(g[10])?, transform_offset: or(g[11], number),
                        });
                    }
                    blases.push((blas(p[0])?, Geometries::Triangles(all)));
                }
                "x" => {
                    let mut all = vec![];
                    for g in parts { all.push((box_size(&g[3..5]), self.buffer(g[0])?, number(g[2]), narrow(g[1]))); }
                    blases.push((blas(p[0])?, Geometries::Boxes(all)));
                }
                _ => {
                    let mut instances = vec![];
                    for i in parts {
                        if i[0] == "-" { instances.push(None); continue; }
                        let mut transform = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
                        transform[3] = number(i[5]) as f32;
                        instances.push(Some(rt::OwnedTlasInstance { blas: blas(i[0])?, transform, custom_data: narrow(i[1]), mask: narrow(i[2]), intersection_index: narrow(i[3]), flags: args::tlas_instance_flags(i[4]) }));
                    }
                    tlases.push(rt::ArcTlasPackage { tlas: self.tlases.get(p[0]).cloned().ok_or(p[0])?, instances, lowest_unmodified: 0 });
                }
            }
        }
        let entries = blases.iter().map(|(blas, g)| rt::BlasBuildEntry {
            blas: blas.clone(),
            geometries: match g {
                Geometries::Triangles(all) => rt::BlasGeometries::TriangleGeometries(Box::new(all.iter().map(|t| rt::BlasTriangleGeometry {
                    size: &t.size, vertex_buffer: t.vertices.clone(), index_buffer: t.indices.clone(), transform_buffer: t.transform.clone(), first_vertex: t.first, vertex_stride: t.stride, first_index: t.first_index, transform_buffer_offset: t.transform_offset,
                }))),
                Geometries::Boxes(all) => rt::BlasGeometries::AabbGeometries(Box::new(all.iter().map(|(size, b, stride, offset)| rt::BlasAabbGeometry { size, stride: *stride, aabb_buffer: b.clone(), primitive_offset: *offset }))),
            },
        });
        self.encoders[who].build_acceleration_structures(entries, tlases);
        Ok(())
    }

    fn in_rays(&mut self, p: &mut wgc::command::RayTracingPass, op: &str, l: &Line) -> Option<String> {
        macro_rules! get { ($map:expr, $name:expr) => { match $map.get($name) { Some(x) => x.clone(), None => return Some(format!("no {}", $name)) } }; }
        match op {
            "pipeline" => p.set_pipeline(get!(self.ray_pipelines, l.word(0))),
            "group" => {
                let g = if l.word(1) == "-" { None } else { Some(get!(self.groups, l.word(1))) };
                let offsets: Vec<u32> = l.words[2..].iter().map(|s| narrow(s)).collect();
                p.set_bind_group(narrow(l.word(0)), g, &offsets)
            }
            "immediates" => { let data: Vec<u8> = (0..l.num(1)).map(|i| i as u8 + 1).collect(); p.set_immediates(narrow(l.word(0)), &data) }
            "trace" => p.trace_rays(narrow(l.word(0)), narrow(l.word(1)), narrow(l.word(2))),
            "indirect" => p.trace_rays_indirect(get!(self.buffers, l.word(0)).raw.clone(), l.num(1)),
            "push" => p.push_debug_group(l.word(0), 0),
            "pop" => p.pop_debug_group(),
            "marker" => p.insert_debug_marker(l.word(0), 0),
            "end" => p.end(),
            _ => panic!("no call {op}"),
        }
        None
    }
}
