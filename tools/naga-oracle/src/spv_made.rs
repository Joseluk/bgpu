//! Random SPIR-V modules that use everything naga's front end accepts, in functions with structured
//! control flow. They are what naga can read, not always what the specification allows: naga checks
//! little, and what it does with odd operands counts too.

mod instructions;

use crate::spv_in::Random;
use spirv::{BuiltIn, Decoration as D, Op, StorageClass as Class};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum T {
    Void,
    Bool,
    /// Signed or not, or a float (2), and its bits.
    Num(u8, u32),
    Vec(Box<T>, u32),
    /// Columns and rows of `f32`.
    Mat(u32, u32),
    Array(Box<T>, u32),
    Runtime(Box<T>),
    /// One of the module's structs.
    Struct(usize),
    Pointer(Class, Box<T>),
    /// Dim, depth, arrayed, multisampled, sampled, format, and the kind of texel.
    Image([u32; 6], Box<T>),
    Sampler,
    SampledImage(Box<T>),
}

const U: T = T::Num(0, 32);
const I: T = T::Num(1, 32);
const F: T = T::Num(2, 32);

fn vector(t: T, n: u32) -> T {
    if n == 1 { t } else { T::Vec(Box::new(t), n) }
}
fn pointer(c: Class, t: &T) -> T {
    T::Pointer(c, Box::new(t.clone()))
}

struct Global {
    id: u32,
    class: Class,
    ty: T,
    /// Used with depth comparisons.
    compares: bool,
}

#[derive(Default)]
struct Maker {
    next: u32,
    head: Vec<u32>,
    modes: Vec<u32>,
    names: Vec<u32>,
    decorations: Vec<u32>,
    types: Vec<u32>,
    code: Vec<u32>,
    ids: HashMap<T, u32>,
    structs: Vec<Vec<T>>,
    constants: HashMap<(T, u32), u32>,
    globals: Vec<Global>,
    /// Functions, with their result and parameters.
    functions: Vec<(u32, T, Vec<T>)>,
    /// Values that are in scope, and those that no longer are.
    values: Vec<(T, u32)>,
    gone: Vec<(T, u32)>,
    block: u32,
    /// The merge and continue targets of each loop around.
    loops: Vec<(u32, u32)>,
    glsl: u32,
    printf: u32,
    text: u32,
    /// Whether the rows of the matrices in memory are their columns. Only constants may index those.
    row_major: bool,
}

fn put(out: &mut Vec<u32>, op: Op, operands: &[u32]) {
    out.push((operands.len() as u32 + 1) << 16 | op as u32);
    out.extend(operands);
}

fn text(s: &str) -> Vec<u32> {
    let mut b = s.as_bytes().to_vec();
    b.resize(b.len() / 4 * 4 + 4, 0);
    b.chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

pub fn make(r: &mut Random) -> Vec<u32> {
    let mut m = Maker { next: 1, ..Default::default() };
    m.module(r);
    let mut out = vec![spirv::MAGIC_NUMBER, 0x0001_0500, 0, m.next, 0];
    put(&mut out, Op::Capability, &[spirv::Capability::Shader as u32]);
    let imports = [(m.glsl, "GLSL.std.450"), (m.printf, "NonSemantic.DebugPrintf")];
    for (id, name) in imports {
        put(&mut out, Op::ExtInstImport, &[&[id][..], &text(name)].concat());
    }
    put(&mut out, Op::MemoryModel, &[0, 1]);
    for part in [&m.head, &m.modes, &m.names, &m.decorations, &m.types, &m.code] {
        out.extend(part);
    }
    out
}

impl Maker {
    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }
    fn chance(&self, r: &mut Random, percent: usize) -> bool {
        r.below(100) < percent
    }

    fn ty(&mut self, t: &T) -> u32 {
        if let Some(id) = self.ids.get(t) {
            return *id;
        }
        let of = |m: &mut Self, t: &T| m.ty(t);
        let (op, rest) = match t {
            T::Void => (Op::TypeVoid, vec![]),
            T::Bool => (Op::TypeBool, vec![]),
            T::Num(2, bits) => (Op::TypeFloat, vec![*bits]),
            T::Num(signed, bits) => (Op::TypeInt, vec![*bits, u32::from(*signed)]),
            T::Vec(t, n) => (Op::TypeVector, vec![of(self, t), *n]),
            T::Mat(c, r) => (Op::TypeMatrix, vec![of(self, &vector(F, *r)), *c]),
            T::Array(t, n) => (Op::TypeArray, vec![of(self, t), self.constant(&U, *n)]),
            T::Runtime(t) => (Op::TypeRuntimeArray, vec![of(self, t)]),
            T::Struct(k) => (Op::TypeStruct, self.structs[*k].clone().iter().map(|t| of(self, t)).collect()),
            T::Pointer(c, t) => (Op::TypePointer, vec![*c as u32, of(self, t)]),
            T::Image(x, t) => (Op::TypeImage, [&[of(self, t)][..], x].concat()),
            T::Sampler => (Op::TypeSampler, vec![]),
            T::SampledImage(t) => (Op::TypeSampledImage, vec![of(self, t)]),
        };
        let id = self.id();
        put(&mut self.types, op, &[&[id][..], &rest].concat());
        self.ids.insert(t.clone(), id);
        id
    }

    /// A constant with `bits`, or one made of such constants.
    fn constant(&mut self, t: &T, bits: u32) -> u32 {
        if let Some(id) = self.constants.get(&(t.clone(), bits)) {
            return *id;
        }
        let ty = self.ty(t);
        let (op, rest) = match t {
            T::Bool if bits.is_multiple_of(2) => (Op::ConstantTrue, vec![]),
            T::Bool => (Op::ConstantFalse, vec![]),
            T::Num(2, 32) => (Op::Constant, vec![(bits as f32 * 0.5).to_bits()]),
            T::Num(_, 64) => (Op::Constant, vec![bits, bits % 3]),
            T::Num(..) => (Op::Constant, vec![bits]),
            T::Vec(t, n) => (Op::ConstantComposite, (0..*n).map(|i| self.constant(t, bits + i)).collect()),
            T::Mat(c, r) => (Op::ConstantComposite, (0..*c).map(|i| self.constant(&vector(F, *r), bits + i)).collect()),
            _ => (Op::ConstantNull, vec![]),
        };
        let id = self.id();
        put(&mut self.types, op, &[&[ty, id][..], &rest].concat());
        self.constants.insert((t.clone(), bits), id);
        id
    }

    fn emit(&mut self, op: Op, t: &T, operands: &[u32]) -> u32 {
        let ty = self.ty(t);
        let id = self.id();
        put(&mut self.code, op, &[&[ty, id][..], operands].concat());
        self.values.push((t.clone(), id));
        id
    }

    /// A value of type `t`: one there is, or a constant.
    fn pick(&mut self, r: &mut Random, t: &T) -> u32 {
        if self.chance(r, 2) && !self.gone.is_empty() {
            let same: Vec<u32> = self.gone.iter().filter(|v| v.0 == *t).map(|v| v.1).collect();
            if !same.is_empty() {
                return same[r.below(same.len())];
            }
        }
        let same: Vec<u32> = self.values.iter().filter(|v| v.0 == *t).map(|v| v.1).collect();
        if !same.is_empty() && self.chance(r, 80) {
            return same[r.below(same.len())];
        }
        if self.chance(r, 5) && matches!(t, T::Bool | T::Num(..) | T::Vec(..) | T::Mat(..)) {
            return self.emit(Op::Undef, t, &[]);
        }
        let n = r.below(4) as u32;
        self.constant(t, n)
    }

    fn pick_integer(&mut self, r: &mut Random) -> u32 {
        let t = [U, I][r.below(2)].clone();
        self.pick(r, &t)
    }

    fn number(&self, r: &mut Random) -> T {
        [U, I, F, F, F, T::Num(2, 64), T::Num(1, 64), T::Num(0, 64), T::Num(2, 16)][r.below(9)].clone()
    }
    fn small(&self, r: &mut Random, t: T) -> T {
        vector(t, r.below(4) as u32 + 1)
    }

    fn decorate(&mut self, id: u32, what: D, operands: &[u32]) {
        put(&mut self.decorations, Op::Decorate, &[&[id, what as u32][..], operands].concat());
    }

    fn global(&mut self, class: Class, ty: T, compares: bool) -> u32 {
        let t = self.ty(&pointer(class, &ty));
        let id = self.id();
        put(&mut self.types, Op::Variable, &[t, id, class as u32]);
        self.globals.push(Global { id, class, ty, compares });
        id
    }

    fn module(&mut self, r: &mut Random) {
        self.glsl = self.id();
        self.printf = self.id();
        self.text = self.id();
        put(&mut self.names, Op::String, &[&[self.text][..], &text("value %u")].concat());
        if r.below(3) == 0 {
            put(&mut self.names, Op::ModuleProcessed, &text("made"));
        }
        // Specialization constants, and a composite of them.
        for (k, t) in [U, F, T::Bool].iter().enumerate() {
            let (ty, id) = (self.ty(t), self.id());
            let op = if *t == T::Bool { Op::SpecConstantFalse } else { Op::SpecConstant };
            put(&mut self.types, op, &[&[ty, id][..], if *t == T::Bool { &[] } else { &[3] }].concat());
            if r.below(2) == 0 {
                self.decorate(id, D::SpecId, &[k as u32]);
            }
            if *t == F {
                let (ty, whole) = (self.ty(&vector(F, 2)), self.id());
                put(&mut self.types, Op::SpecConstantComposite, &[ty, whole, id, id]);
            }
        }
        self.structs(r);
        self.resources(r);
        for _ in 0..r.below(3) {
            let parameters: Vec<T> = (0..r.below(4)).map(|_| self.parameter(r)).collect();
            let result = if r.below(3) == 0 { T::Void } else { self.number(r) };
            self.function(r, result, parameters);
        }
        for k in 0..r.below(2) + 1 {
            self.entry_point(r, k);
        }
    }

    fn structs(&mut self, r: &mut Random) {
        let (c, rows) = (r.below(3) as u32 + 2, r.below(3) as u32 + 2);
        let matrices = T::Array(Box::new(T::Mat(c, rows)), 3);
        self.structs.push(vec![T::Mat(c, rows), matrices, U, vector(F, 4), T::Array(Box::new(I), 5)]);
        self.structs.push(vec![T::Struct(0), F, T::Array(Box::new(T::Struct(0)), 2)]);
        self.structs.push(vec![U, I, T::Array(Box::new(U), 8), T::Runtime(Box::new(U))]);
        self.row_major = r.below(2) == 0;
        for k in 0..3 {
            let id = self.ty(&T::Struct(k));
            self.decorate(id, if k == 2 && r.below(2) == 0 { D::BufferBlock } else { D::Block }, &[]);
            for m in 0..self.structs[k].len() as u32 {
                if k == 0 && m < 2 {
                    let major = if self.row_major { D::RowMajor } else { D::ColMajor };
                    put(&mut self.decorations, Op::MemberDecorate, &[id, m, major as u32]);
                    put(&mut self.decorations, Op::MemberDecorate, &[id, m, D::MatrixStride as u32, if rows == 2 { 8 } else { 16 }]);
                }
                if r.below(3) == 0 {
                    put(&mut self.names, Op::MemberName, &[&[id, m][..], &text(&format!("m{m}"))].concat());
                }
                if k == 2 && r.below(6) == 0 {
                    put(&mut self.decorations, Op::MemberDecorate, &[id, m, D::NonWritable as u32]);
                }
            }
        }
    }

    fn resources(&mut self, r: &mut Random) {
        let n = r.below(3);
        self.global(Class::Uniform, T::Struct(0), false);
        self.global(Class::StorageBuffer, T::Struct(1), false);
        self.global(Class::StorageBuffer, T::Struct(2), false);
        self.global(Class::Private, T::Array(Box::new(vector(F, 3)), 4), false);
        self.global(Class::Workgroup, T::Array(Box::new(I), 3), false);
        self.global(Class::Workgroup, U, false);
        if n == 0 {
            self.global(Class::PushConstant, T::Struct(0), false);
        }
        self.global(Class::UniformConstant, T::Sampler, false);
        self.global(Class::UniformConstant, T::Sampler, true);
        for k in 0..6 {
            let compares = k % 3 == 2;
            let dim = r.below(4) as u32;
            let arrayed = u32::from(dim != 2 && r.below(3) == 0);
            let storage = k % 3 == 1;
            let multi = u32::from(dim == 1 && !compares && !storage && r.below(4) == 0);
            let kind = if compares || storage { F } else { [F, F, U, I][r.below(4)].clone() };
            let format = if storage { r.below(41) as u32 } else { 0 };
            let depth = u32::from(!storage && kind == F && r.below(4) == 0);
            // Coordinates need the vectors without the array index.
            for t in [F, I, U] {
                self.ty(&vector(t, [1, 2, 3, 3][dim as usize]));
            }
            // Formats 0 and 41 are ones naga has no name for.
            let format = if format == 41 || storage && format == 0 { 1 } else { format };
            let image = T::Image([dim, depth, arrayed, multi, if storage { 2 } else { 1 }, format], Box::new(kind));
            // naga cannot compare depths in arrays.
            let ty = if r.below(if compares { 200 } else { 5 }) == 0 { T::Array(Box::new(image), 3) } else { image };
            self.global(Class::UniformConstant, ty, compares);
        }
        for k in 0..self.globals.len() {
            let g = &self.globals[k];
            if !matches!(g.class, Class::Private | Class::Workgroup) {
                let id = g.id;
                self.decorate(id, D::DescriptorSet, &[n as u32]);
                self.decorate(id, D::Binding, &[k as u32]);
            }
            if self.chance(r, 20) {
                let what = [D::NonReadable, D::NonWritable, D::Coherent, D::Volatile, D::Aliased][r.below(5)];
                self.decorate(self.globals[k].id, what, &[]);
            }
            if self.chance(r, 50) {
                put(&mut self.names, Op::Name, &[&[self.globals[k].id][..], &text(&format!("g{k}"))].concat());
            }
        }
    }

    fn parameter(&mut self, r: &mut Random) -> T {
        match r.below(4) {
            0 => {
                let k = self.globals.iter().position(|g| g.ty == T::Sampler).unwrap() + 2 + r.below(6);
                pointer(Class::UniformConstant, &self.globals[k].ty.clone())
            }
            1 => pointer(Class::UniformConstant, &T::Sampler),
            2 => pointer(Class::Function, &F),
            _ => {
                let t = self.number(r);
                self.small(r, t)
            }
        }
    }

    fn function(&mut self, r: &mut Random, result: T, parameters: Vec<T>) -> u32 {
        let id = self.id();
        let mut signature = vec![self.id(), self.ty(&result)];
        for p in &parameters {
            signature.push(self.ty(p));
        }
        put(&mut self.types, Op::TypeFunction, &signature);
        put(&mut self.code, Op::Function, &[signature[1], id, 0, signature[0]]);
        self.values.clear();
        self.gone.clear();
        for (p, ty) in parameters.iter().zip(&signature[2..]) {
            let parameter = self.id();
            put(&mut self.code, Op::FunctionParameter, &[*ty, parameter]);
            self.values.push((p.clone(), parameter));
        }
        let start = self.id();
        self.label(start);
        for t in [F, U, vector(F, 4), T::Mat(3, 3), T::Struct(0)] {
            let (ty, local) = (self.ty(&pointer(Class::Function, &t)), self.id());
            let mut operands = vec![ty, local, Class::Function as u32];
            if self.chance(r, 30) {
                operands.push(self.constant(&t, 0));
            }
            put(&mut self.code, Op::Variable, &operands);
            self.values.push((pointer(Class::Function, &t), local));
        }
        self.region(r, 3);
        if result == T::Void {
            put(&mut self.code, if r.below(12) == 0 { Op::Kill } else { Op::Return }, &[]);
        } else {
            let value = self.pick(r, &result);
            put(&mut self.code, Op::ReturnValue, &[value]);
        }
        put(&mut self.code, Op::FunctionEnd, &[]);
        self.functions.push((id, result, parameters));
        id
    }

    fn entry_point(&mut self, r: &mut Random, k: usize) {
        use spirv::{ExecutionMode as Mode, ExecutionModel as Model};
        let stage = [Model::Vertex, Model::Fragment, Model::GLCompute, Model::TaskEXT, Model::MeshEXT][r.below(5)];
        let mut interface = Vec::new();
        let three = vector([U, I][r.below(2)].clone(), 3);
        let one = [U, I][r.below(2)].clone();
        let built_ins = [
            (BuiltIn::FragCoord, vector(F, 4)), (BuiltIn::ViewIndex, one.clone()), (BuiltIn::BaseInstance, one.clone()),
            (BuiltIn::BaseVertex, one.clone()), (BuiltIn::InstanceIndex, one.clone()), (BuiltIn::VertexIndex, one.clone()),
            (BuiltIn::DrawIndex, one.clone()), (BuiltIn::PointCoord, vector(F, 2)), (BuiltIn::FrontFacing, T::Bool),
            (BuiltIn::PrimitiveId, one.clone()), (BuiltIn::BaryCoordKHR, vector(F, 3)), (BuiltIn::BaryCoordNoPerspKHR, three.clone()),
            (BuiltIn::SampleId, one.clone()), (BuiltIn::GlobalInvocationId, three.clone()), (BuiltIn::LocalInvocationId, three.clone()),
            (BuiltIn::LocalInvocationIndex, one.clone()), (BuiltIn::WorkgroupId, three.clone()), (BuiltIn::WorkgroupSize, three.clone()),
            (BuiltIn::NumWorkgroups, three), (BuiltIn::NumSubgroups, one.clone()), (BuiltIn::SubgroupId, one.clone()),
            (BuiltIn::SubgroupSize, one.clone()), (BuiltIn::SubgroupLocalInvocationId, one.clone()),
            (BuiltIn::ClipDistance, T::Array(Box::new(F), 1)), (BuiltIn::CullDistance, T::Array(Box::new(F), 2)),
        ];
        let outputs = [
            (BuiltIn::Position, vector(F, 4)), (BuiltIn::PointSize, F), (BuiltIn::FragDepth, F), (BuiltIn::SampleMask, U),
            (BuiltIn::SampleMask, T::Array(Box::new(I), 1)), (BuiltIn::ClipDistance, T::Array(Box::new(F), 1)),
        ];
        for (class, list) in [(Class::Input, &built_ins[..]), (Class::Output, &outputs[..])] {
            for _ in 0..r.below(4) {
                let id;
                if r.below(2) == 0 {
                    let (b, t) = list[r.below(list.len())].clone();
                    id = self.global(class, t, false);
                    self.decorate(id, D::BuiltIn, &[b as u32]);
                    if b == BuiltIn::Position && r.below(2) == 0 {
                        self.decorate(id, D::Invariant, &[]);
                    }
                } else {
                    let t = [F, U, I][r.below(3)].clone();
                    let t = self.small(r, t);
                    id = self.global(class, t, false);
                    self.decorate(id, D::Location, &[interface.len() as u32]);
                    let ways = [D::Flat, D::NoPerspective, D::Centroid, D::Sample, D::PerVertexKHR];
                    for way in ways.into_iter().filter(|_| r.below(5) == 0).collect::<Vec<_>>() {
                        self.decorate(id, way, &[]);
                    }
                    if class == Class::Output && r.below(5) == 0 {
                        self.decorate(id, D::Index, &[r.below(2) as u32]);
                    }
                }
                interface.push(id);
            }
        }
        if r.below(3) == 0 {
            // As `gl_PerVertex`.
            self.structs.push(vec![vector(F, 4), F, T::Array(Box::new(F), 1)]);
            let t = T::Struct(self.structs.len() - 1);
            let ty = self.ty(&t);
            for (m, b) in [BuiltIn::Position, BuiltIn::PointSize, BuiltIn::ClipDistance].into_iter().enumerate() {
                put(&mut self.decorations, Op::MemberDecorate, &[ty, m as u32, D::BuiltIn as u32, b as u32]);
            }
            interface.push(self.global(Class::Output, t, false));
        }
        let f = self.function(r, T::Void, vec![]);
        put(&mut self.head, Op::EntryPoint, &[&[stage as u32, f][..], &text(&format!("main{k}")), &interface].concat());
        for mode in [Mode::EarlyFragmentTests, Mode::DepthUnchanged, Mode::DepthGreater, Mode::DepthLess, Mode::DepthReplacing, Mode::OriginUpperLeft] {
            if r.below(5) == 0 {
                put(&mut self.modes, Op::ExecutionMode, &[f, mode as u32]);
            }
        }
        if stage == Model::GLCompute {
            put(&mut self.modes, Op::ExecutionMode, &[f, Mode::LocalSize as u32, 1, 2, 3]);
        }
        if r.below(2) == 0 {
            put(&mut self.names, Op::Name, &[&[f][..], &text("main")].concat());
        }
    }

    // ---------------------------------------------------------------- control flow

    fn label(&mut self, id: u32) {
        put(&mut self.code, Op::Label, &[id]);
        self.block = id;
    }
    fn branch(&mut self, to: u32) {
        put(&mut self.code, Op::Branch, &[to]);
    }

    /// A region that ends by going to `to`, unless it leaves a loop. Its values go out of scope.
    fn arm(&mut self, r: &mut Random, depth: usize, to: u32) -> u32 {
        let scope = self.values.len();
        self.region(r, depth);
        match self.loops.last() {
            Some(&(merge, again)) if self.chance(r, 15) => self.branch(if r.below(2) == 0 { merge } else { again }),
            _ if self.chance(r, 3) => put(&mut self.code, Op::Unreachable, &[]),
            _ if self.chance(r, 3) => put(&mut self.code, Op::Kill, &[]),
            _ => self.branch(to),
        }
        self.gone.extend(self.values.drain(scope..));
        self.block
    }

    fn region(&mut self, r: &mut Random, depth: usize) {
        for _ in 0..r.below(3) + 1 {
            for _ in 0..r.below(8) {
                self.instruction(r);
            }
            if depth == 0 || self.chance(r, 40) {
                continue;
            }
            match r.below(4) {
                0 => self.make_loop(r, depth - 1),
                1 => self.make_switch(r, depth - 1),
                _ => self.make_if(r, depth - 1),
            }
        }
    }

    fn make_if(&mut self, r: &mut Random, depth: usize) {
        let condition = self.pick(r, &T::Bool);
        let (yes, merge) = (self.id(), self.id());
        let no = if r.below(2) == 0 { merge } else { self.id() };
        put(&mut self.code, Op::SelectionMerge, &[merge, 0]);
        let (a, b) = if r.below(4) == 0 { (no, yes) } else { (yes, no) };
        let weights: &[u32] = if r.below(5) == 0 { &[1, 2] } else { &[] };
        put(&mut self.code, Op::BranchConditional, &[&[condition, a, b][..], weights].concat());
        let mut from = vec![self.block];
        self.label(yes);
        from[0] = if no == merge { from[0] } else { 0 };
        from.push(self.arm(r, depth, merge));
        if no != merge {
            self.label(no);
            from[0] = self.arm(r, depth, merge);
        }
        self.label(merge);
        if r.below(3) == 0 {
            self.phi(r, &from);
        }
    }

    fn phi(&mut self, r: &mut Random, from: &[u32]) {
        let t = self.number(r);
        let operands: Vec<u32> = from.iter().flat_map(|b| [self.constant_or_value(r, &t), *b]).collect();
        self.emit(Op::Phi, &t, &operands);
    }
    /// [[pick]] without adding an instruction before a `phi`.
    fn constant_or_value(&mut self, r: &mut Random, t: &T) -> u32 {
        let all: Vec<u32> = self.values.iter().chain(&self.gone).filter(|v| v.0 == *t).map(|v| v.1).collect();
        if all.is_empty() { self.constant(t, 1) } else { all[r.below(all.len())] }
    }

    fn make_loop(&mut self, r: &mut Random, depth: usize) {
        let (header, body, again, merge) = (self.id(), self.id(), self.id(), self.id());
        self.branch(header);
        let before = self.block;
        self.label(header);
        if r.below(2) == 0 {
            // The second value comes from the end of the loop.
            let (one, next) = (self.constant(&U, 1), self.id());
            let first = self.pick_constant(r);
            let count = self.emit(Op::Phi, &U, &[first, before, next, again]);
            put(&mut self.code, Op::LoopMerge, &[merge, again, 0]);
            self.branch(body);
            self.label(body);
            self.loops.push((merge, again));
            self.arm(r, depth, again);
            self.loops.pop();
            self.label(again);
            let ty = self.ty(&U);
            put(&mut self.code, Op::IAdd, &[ty, next, count, one]);
        } else {
            put(&mut self.code, Op::LoopMerge, &[merge, again, 0]);
            if r.below(2) == 0 {
                self.branch(body);
            } else {
                let condition = self.constant_or_value(r, &T::Bool);
                put(&mut self.code, Op::BranchConditional, &[condition, body, merge]);
            }
            self.label(body);
            self.loops.push((merge, again));
            self.arm(r, depth, again);
            self.loops.pop();
            self.label(again);
            for _ in 0..r.below(3) {
                self.instruction(r);
            }
        }
        let condition = self.constant_or_value(r, &T::Bool);
        match r.below(3) {
            0 => self.branch(header),
            1 => put(&mut self.code, Op::BranchConditional, &[condition, header, merge]),
            _ => put(&mut self.code, Op::BranchConditional, &[condition, merge, header]),
        }
        self.label(merge);
    }
    fn pick_constant(&mut self, r: &mut Random) -> u32 {
        let n = r.below(5) as u32;
        self.constant(&U, n)
    }

    fn make_switch(&mut self, r: &mut Random, depth: usize) {
        let selector = self.pick_integer(r);
        let merge = self.id();
        let otherwise = if r.below(3) == 0 { merge } else { self.id() };
        let targets: Vec<u32> = (0..r.below(4)).map(|_| self.id()).collect();
        let mut operands = vec![selector, otherwise];
        for (k, t) in targets.iter().enumerate() {
            for n in 0..r.below(3) + 1 {
                operands.extend([(k * 4 + n) as u32, *t]);
            }
        }
        if r.below(4) == 0 {
            operands.extend([99, merge]);
        }
        if r.below(4) == 0 {
            operands.extend([100, otherwise]);
        }
        put(&mut self.code, Op::SelectionMerge, &[merge, 0]);
        put(&mut self.code, Op::Switch, &operands);
        for (k, t) in targets.iter().enumerate() {
            self.label(*t);
            let to = if r.below(3) == 0 { targets.get(k + 1).copied().unwrap_or(merge) } else { merge };
            self.arm(r, depth, to);
        }
        if otherwise != merge {
            self.label(otherwise);
            self.arm(r, depth, merge);
        }
        self.label(merge);
    }
}
