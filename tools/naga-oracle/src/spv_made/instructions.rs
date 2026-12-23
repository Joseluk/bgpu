//! The instructions inside a block, each with operands of the types it wants.

use super::{pointer, put, vector, Maker, F, I, T, U};
use crate::spv_in::Random;
use spirv::{Op, StorageClass as Class};

impl Maker {
    pub(super) fn instruction(&mut self, r: &mut Random) {
        match r.below(20) {
            0..=2 => self.arithmetic(r),
            3 => self.comparison(r),
            4 => self.conversion(r),
            5 => self.composite(r),
            6 | 7 => self.matrix(r),
            8 | 9 => self.extended(r),
            10..=12 => self.memory(r),
            13 | 14 => self.image(r),
            15 => self.atomic(r),
            16 => self.subgroup(r),
            17 => self.call(r),
            18 => self.bits(r),
            _ => self.other(r),
        }
    }

    fn arithmetic(&mut self, r: &mut Random) {
        let t = self.number(r);
        let float = matches!(t, T::Num(2, _));
        let ops = if float {
            &[Op::FAdd, Op::FSub, Op::FMul, Op::FDiv, Op::FRem, Op::FMod, Op::FNegate][..]
        } else {
            &[
                Op::IAdd, Op::ISub, Op::IMul, Op::UDiv, Op::SDiv, Op::UMod, Op::SRem, Op::SMod, Op::BitwiseOr, Op::BitwiseXor,
                Op::BitwiseAnd, Op::ShiftRightLogical, Op::ShiftRightArithmetic, Op::ShiftLeftLogical, Op::SNegate, Op::Not,
            ]
        };
        let op = ops[r.below(ops.len())];
        let n = r.below(4) as u32 + 1;
        // Integers may differ in sign.
        let mut operand = |m: &mut Self| {
            let t = match t {
                T::Num(s, bits) if !float && r.below(3) == 0 => T::Num(1 - s, bits),
                _ => t.clone(),
            };
            m.pick(r, &vector(t, n))
        };
        let mut operands = vec![operand(self)];
        if !matches!(op, Op::FNegate | Op::SNegate | Op::Not) {
            operands.push(operand(self));
        }
        self.emit(op, &vector(t, n), &operands);
    }

    fn comparison(&mut self, r: &mut Random) {
        const INTEGER: [Op; 10] = [
            Op::IEqual, Op::INotEqual, Op::SGreaterThan, Op::SGreaterThanEqual, Op::SLessThan, Op::SLessThanEqual, Op::UGreaterThan,
            Op::UGreaterThanEqual, Op::ULessThan, Op::ULessThanEqual,
        ];
        const FLOAT: [Op; 14] = [
            Op::FOrdEqual, Op::FUnordEqual, Op::FOrdNotEqual, Op::FUnordNotEqual, Op::FOrdLessThan, Op::FUnordLessThan,
            Op::FOrdGreaterThan, Op::FUnordGreaterThan, Op::FOrdLessThanEqual, Op::FUnordLessThanEqual, Op::FOrdGreaterThanEqual,
            Op::FUnordGreaterThanEqual, Op::IsNan, Op::IsInf,
        ];
        const LOGICAL: [Op; 7] =
            [Op::LogicalAnd, Op::LogicalOr, Op::LogicalEqual, Op::LogicalNotEqual, Op::LogicalNot, Op::Any, Op::All];
        let n = r.below(4) as u32 + 1;
        let (op, a, b) = match r.below(3) {
            0 => (INTEGER[r.below(10)], [U, I][r.below(2)].clone(), [U, I][r.below(2)].clone()),
            1 => (FLOAT[r.below(14)], F, F),
            _ => (LOGICAL[r.below(7)], T::Bool, T::Bool),
        };
        let mut operands = vec![self.pick(r, &vector(a, n))];
        if !matches!(op, Op::IsNan | Op::IsInf | Op::LogicalNot | Op::Any | Op::All) {
            operands.push(self.pick(r, &vector(b, n)));
        }
        self.emit(op, &vector(T::Bool, if matches!(op, Op::Any | Op::All) { 1 } else { n }), &operands);
    }

    fn conversion(&mut self, r: &mut Random) {
        let ops = [Op::Bitcast, Op::ConvertSToF, Op::ConvertUToF, Op::ConvertFToU, Op::ConvertFToS, Op::FConvert, Op::UConvert, Op::SConvert];
        let (from, to, n) = (self.number(r), self.number(r), r.below(4) as u32 + 1);
        let x = self.pick(r, &vector(from, n));
        self.emit(ops[r.below(8)], &vector(to, n), &[x]);
    }

    fn composite(&mut self, r: &mut Random) {
        let t = [F, U, I][r.below(3)].clone();
        let n = r.below(3) as u32 + 2;
        let v = vector(t.clone(), n);
        match r.below(8) {
            0 => {
                let first = self.pick(r, &t);
                let same = r.below(2) == 0;
                let parts: Vec<u32> = (0..n).map(|_| if same { first } else { self.pick(r, &t) }).collect();
                self.emit(Op::CompositeConstruct, &v, &parts);
            }
            1 => {
                let x = self.pick(r, &v);
                self.emit(Op::CompositeExtract, &t, &[x, r.below(n as usize) as u32]);
            }
            2 => {
                let (x, part) = (self.pick(r, &v), self.pick(r, &t));
                self.emit(Op::CompositeInsert, &v, &[part, x, r.below(n as usize) as u32]);
            }
            3 => {
                // Into a struct, as deep as a scalar.
                let s = T::Struct(0);
                let (x, part) = (self.pick(r, &s), self.pick(r, &F));
                self.emit(Op::CompositeInsert, &s, &[part, x, 1, r.below(3) as u32, r.below(2) as u32, r.below(2) as u32]);
                let (x, column) = (self.pick(r, &s), r.below(2) as u32);
                self.emit(Op::CompositeExtract, &F, &[x, 0, column, 1]);
            }
            4 => {
                let (m, k) = (r.below(3) as u32 + 2, r.below(3) + 2);
                let (a, b) = (self.pick(r, &v), self.pick(r, &vector(t.clone(), m)));
                let one_side = r.below(2) == 0;
                let picks = (0..k).map(|_| match r.below(8) {
                    0 => u32::MAX,
                    _ => r.below(if one_side { n } else { n + m } as usize) as u32,
                });
                let operands: Vec<u32> = [a, b].into_iter().chain(picks).collect();
                self.emit(Op::VectorShuffle, &vector(t, k as u32), &operands);
            }
            5 => {
                let (x, i) = (self.pick(r, &v), self.pick_integer(r));
                self.emit(Op::VectorExtractDynamic, &t, &[x, i]);
            }
            6 => {
                let (x, part, i) = (self.pick(r, &v), self.pick(r, &t), self.pick(r, &U));
                self.emit(Op::VectorInsertDynamic, &v, &[x, part, i]);
            }
            _ => {
                let x = self.pick(r, &v);
                self.emit(Op::CopyObject, &v, &[x]);
            }
        }
    }

    fn matrix(&mut self, r: &mut Random) {
        let (c, w, k) = (r.below(3) as u32 + 2, r.below(3) as u32 + 2, r.below(3) as u32 + 2);
        let m = T::Mat(c, w);
        match r.below(8) {
            0 => {
                let x = self.pick(r, &m);
                self.emit(Op::Transpose, &T::Mat(w, c), &[x]);
            }
            1 => {
                let (x, s) = (self.pick(r, &m), self.pick(r, &F));
                self.emit(Op::MatrixTimesScalar, &m, &[x, s]);
            }
            2 => {
                let (x, v) = (self.pick(r, &m), self.pick(r, &vector(F, c)));
                self.emit(Op::MatrixTimesVector, &vector(F, w), &[x, v]);
            }
            3 => {
                let (v, x) = (self.pick(r, &vector(F, w)), self.pick(r, &m));
                self.emit(Op::VectorTimesMatrix, &vector(F, c), &[v, x]);
            }
            4 => {
                let (a, b) = (self.pick(r, &m), self.pick(r, &T::Mat(k, c)));
                self.emit(Op::MatrixTimesMatrix, &T::Mat(k, w), &[a, b]);
            }
            5 => {
                let (a, b) = (self.pick(r, &vector(F, w)), self.pick(r, &vector(F, c)));
                self.emit(Op::OuterProduct, &m, &[a, b]);
            }
            6 => {
                let (a, b) = (self.pick(r, &vector(F, w)), self.pick(r, &vector(F, w)));
                self.emit(Op::Dot, &F, &[a, b]);
            }
            _ => {
                let (v, s) = (self.pick(r, &vector(F, w)), self.pick(r, &F));
                self.emit(Op::VectorTimesScalar, &vector(F, w), &[v, s]);
            }
        }
    }

    fn extended(&mut self, r: &mut Random) {
        use spirv::GlslStd450Op as G;
        if r.below(10) == 0 {
            let x = self.pick(r, &U);
            let (glsl, text) = (self.printf, self.text);
            self.emit(Op::ExtInst, &T::Void, &[glsl, 1, text, x]);
            self.values.pop();
            return;
        }
        let op = loop {
            if let Some(op) = G::from_u32(r.below(82) as u32) {
                // Those naga refuses are rare, or no module would pass.
                let refused = matches!(
                    op,
                    G::Modf | G::Frexp | G::IMix | G::PackDouble2x32 | G::UnpackDouble2x32 | G::InterpolateAtCentroid
                        | G::InterpolateAtSample | G::InterpolateAtOffset
                );
                if !refused || r.below(1000) == 0 {
                    break op;
                }
            }
        };
        let arguments = match op {
            G::Atan2 | G::Pow | G::FMin | G::UMin | G::SMin | G::NMin | G::FMax | G::UMax | G::SMax | G::NMax | G::Step | G::Ldexp
            | G::Distance | G::Cross | G::Reflect => 2,
            G::FClamp | G::UClamp | G::SClamp | G::NClamp | G::FMix | G::SmoothStep | G::Fma | G::FaceForward | G::Refract => 3,
            _ => 1,
        };
        let t = if matches!(op, G::MatrixInverse | G::Determinant) { T::Mat(3, 3) } else { self.small(r, F) };
        let mut operands = vec![self.glsl, op as u32];
        for _ in 0..arguments {
            operands.push(self.pick(r, &t));
        }
        self.emit(Op::ExtInst, &t, &operands);
    }

    /// Goes from a variable to some part of it. Answers the class and type of what the pointer is to.
    fn place(&mut self, r: &mut Random, wanted: Option<&T>) -> Option<(u32, Class, T)> {
        let mut roots: Vec<(u32, Class, T)> = self
            .globals
            .iter()
            .filter(|g| !matches!(g.class, Class::UniformConstant | Class::Input | Class::Output))
            .map(|g| (g.id, g.class, g.ty.clone()))
            .collect();
        for g in self.globals.iter().filter(|g| matches!(g.class, Class::Input | Class::Output)) {
            roots.push((g.id, g.class, g.ty.clone()));
        }
        if wanted.is_none() {
            for v in &self.values {
                if let T::Pointer(Class::Function, t) = &v.0 {
                    roots.push((v.1, Class::Function, (**t).clone()));
                }
            }
        }
        let (mut base, class, mut t) = roots[r.below(roots.len())].clone();
        // In one chain, or in several.
        let mut chain = Vec::new();
        loop {
            if wanted == Some(&t) || wanted.is_none() && !matches!(t, T::Struct(2) | T::Runtime(_)) && r.below(4) == 0 {
                break;
            }
            let fixed = [U, I][r.below(2)].clone();
            let index = |m: &mut Self, r: &mut Random, n: u32| if r.below(2) == 0 { m.constant(&fixed, r.below(n as usize) as u32) } else { m.pick(r, &fixed) };
            let next = match t.clone() {
                T::Struct(k) => {
                    let n = r.below(self.structs[k].len());
                    chain.push(self.constant(&fixed, n as u32));
                    self.structs[k][n].clone()
                }
                T::Array(t, n) => {
                    chain.push(index(self, r, n));
                    *t
                }
                T::Runtime(t) => {
                    chain.push(index(self, r, 4));
                    *t
                }
                T::Mat(c, w) => {
                    let constant = self.row_major && r.below(50) != 0;
                    chain.push(if constant { self.constant(&fixed, r.below(c as usize) as u32) } else { index(self, r, c) });
                    vector(F, w)
                }
                T::Vec(t, n) => {
                    chain.push(index(self, r, n));
                    *t
                }
                _ if wanted.is_some() => return None,
                _ => break,
            };
            t = next;
            if r.below(4) == 0 {
                base = self.chain(r, base, class, &t, &chain);
                chain.clear();
            }
        }
        if !chain.is_empty() {
            base = self.chain(r, base, class, &t, &chain);
        }
        Some((base, class, t))
    }
    fn chain(&mut self, r: &mut Random, base: u32, class: Class, t: &T, chain: &[u32]) -> u32 {
        let op = if r.below(2) == 0 { Op::AccessChain } else { Op::InBoundsAccessChain };
        let id = self.emit(op, &pointer(class, t), &[&[base][..], chain].concat());
        self.values.pop();
        id
    }

    fn memory(&mut self, r: &mut Random) {
        let Some((base, class, t)) = self.place(r, None) else { return };
        match r.below(6) {
            0 | 1 => {
                let x = self.pick(r, &t);
                put(&mut self.code, Op::Store, &[&[base, x][..], if r.below(5) == 0 { &[1] } else { &[] }].concat());
            }
            2 => {
                let from = self.values.iter().find(|v| v.0 == pointer(Class::Function, &t)).map(|v| v.1);
                put(&mut self.code, Op::CopyMemory, &[&[from.unwrap_or(base), base][..], if r.below(3) == 0 { &[1] } else { &[] }].concat());
            }
            3 => {
                let g = self.globals.iter().find(|g| g.ty == T::Struct(2)).unwrap().id;
                self.emit(Op::ArrayLength, &U, &[g, 3]);
            }
            _ => {
                let _ = class;
                self.emit(Op::Load, &t, &[&[base][..], if r.below(5) == 0 { &[1] } else { &[] }].concat());
            }
        }
    }

    /// Loads an image or sampler that a variable or parameter has.
    /// naga cannot read or write those in arrays, unless `arrays`.
    fn resource(&mut self, r: &mut Random, storage: bool, compares: Option<bool>, sampler: bool, arrays: bool) -> Option<(u32, T)> {
        let mut all: Vec<(u32, T)> = Vec::new();
        for g in &self.globals {
            let right = g.class == Class::UniformConstant && (g.ty == T::Sampler) == sampler;
            if right && compares.is_none_or(|c| g.compares == c) {
                all.push((g.id, g.ty.clone()));
            }
        }
        for v in &self.values {
            if let T::Pointer(Class::UniformConstant, t) = &v.0 {
                if (**t == T::Sampler) == sampler && !matches!(**t, T::Array(..)) && compares == Some(false) {
                    all.push((v.1, (**t).clone()));
                }
            }
        }
        all.retain(|x| match &x.1 {
            T::Array(t, _) => arrays && matches!(&**t, T::Image(x, _) if (x[4] == 2) == storage),
            T::Image(x, _) => (x[4] == 2) == storage,
            _ => true,
        });
        if all.is_empty() {
            return None;
        }
        let (mut from, mut t) = all[r.below(all.len())].clone();
        if let T::Array(one, n) = t {
            let i = if r.below(2) == 0 { self.constant(&U, r.below(n as usize) as u32) } else { self.pick(r, &U) };
            from = self.chain(r, from, Class::UniformConstant, &one, &[i]);
            t = *one;
        }
        let id = self.emit(Op::Load, &t, &[from]);
        self.values.pop();
        Some((id, t))
    }

    fn image(&mut self, r: &mut Random) {
        let compare = r.below(3) == 0;
        let kind = r.below(6);
        let storage = kind == 0 || kind == 1 && r.below(2) == 0;
        let sampling = kind > 2;
        let (uses, arrays) = ((sampling || storage).then_some(compare && sampling), kind > 1 || r.below(200) == 0);
        let Some((image, t)) = self.resource(r, storage, uses, false, arrays) else { return };
        let T::Image([dim, depth, arrayed, multi, _, _], texel) = &t else { return };
        let size = [1, 2, 3, 3][*dim as usize];
        let four = vector((**texel).clone(), 4);
        let integer = [U, I][r.below(2)].clone();
        let mut operands = Vec::new();
        match kind {
            0 => {
                let (at, x) = (self.pick(r, &vector(integer, size + arrayed)), self.small(r, F));
                let x = self.pick(r, &x);
                put(&mut self.code, Op::ImageWrite, &[&[image, at, x][..], if r.below(6) == 0 { &[0] } else { &[] }].concat());
            }
            1 => {
                let at = self.pick(r, &vector(integer.clone(), size + arrayed));
                operands.extend([image, at]);
                if *multi == 1 {
                    operands.extend([0x40, self.pick(r, &integer)]);
                } else if !storage {
                    operands.extend([2, self.pick(r, &integer)]);
                } else if r.below(8) == 0 {
                    operands.extend([0x1000]);
                }
                let result = if *depth == 1 && r.below(3) == 0 { F } else { four };
                self.emit(if storage { Op::ImageRead } else { Op::ImageFetch }, &result, &operands);
            }
            2 => match r.below(4) {
                0 => {
                    let level = self.pick(r, &integer);
                    self.emit(Op::ImageQuerySizeLod, &vector(integer, size + arrayed), &[image, level]);
                }
                1 => {
                    self.emit(Op::ImageQuerySize, &vector(integer, size + arrayed), &[image]);
                }
                2 => {
                    self.emit(Op::ImageQueryLevels, &integer, &[image]);
                }
                _ => {
                    self.emit(Op::ImageQuerySamples, &integer, &[image]);
                }
            },
            _ => {
                let Some((sampler, _)) = self.resource(r, false, Some(compare), true, false) else { return };
                let both = self.emit(Op::SampledImage, &T::SampledImage(Box::new(t.clone())), &[image, sampler]);
                self.values.pop();
                if r.below(10) == 0 {
                    let again = self.emit(Op::Image, &t, &[both]);
                    self.values.pop();
                    self.emit(Op::ImageQueryLevels, &U, &[again]);
                }
                let gather = r.below(5) == 0;
                let project = !gather && *arrayed == 0 && size < 4 && r.below(3) == 0;
                let explicit = !gather && r.below(2) == 0;
                let op = match (gather, project, compare, explicit) {
                    (true, _, false, _) => Op::ImageGather,
                    (true, _, true, _) => Op::ImageDrefGather,
                    (_, false, false, false) => Op::ImageSampleImplicitLod,
                    (_, false, false, true) => Op::ImageSampleExplicitLod,
                    (_, true, false, false) => Op::ImageSampleProjImplicitLod,
                    (_, true, false, true) => Op::ImageSampleProjExplicitLod,
                    (_, false, true, false) => Op::ImageSampleDrefImplicitLod,
                    (_, false, true, true) => Op::ImageSampleDrefExplicitLod,
                    (_, true, true, false) => Op::ImageSampleProjDrefImplicitLod,
                    (_, true, true, true) => Op::ImageSampleProjDrefExplicitLod,
                };
                let extra = u32::from(project) + arrayed + u32::from(r.below(6) == 0);
                operands.extend([both, self.pick(r, &vector(F, (size + extra).min(4)))]);
                if compare {
                    operands.push(self.pick(r, &F));
                } else if gather {
                    let n = r.below(4) as u32;
                    operands.push(self.constant(&integer, n));
                }
                let (mut mask, mut more) = (0, Vec::new());
                if explicit && r.below(2) == 0 {
                    mask |= 2;
                    more.push(self.pick(r, &F));
                } else if explicit {
                    mask |= 4;
                    more.extend([self.pick(r, &vector(F, size)), self.pick(r, &vector(F, size))]);
                } else if !gather && r.below(3) == 0 {
                    mask |= 1;
                    more.push(self.pick(r, &F));
                }
                if r.below(3) == 0 {
                    mask |= 8;
                    more.push(self.constant(&vector(I, size), 1));
                }
                if r.below(12) == 0 {
                    mask |= 0x80;
                    more.push(self.constant(&F, 1));
                }
                if mask != 0 {
                    operands.push(mask);
                    operands.extend(more);
                }
                self.emit(op, &if compare && !gather { F } else { four }, &operands);
            }
        }
    }

    fn atomic(&mut self, r: &mut Random) {
        let t = [U, I, U, I, F][r.below(5)].clone();
        let (base, class) = if t == F {
            // The other floats are parts of vectors, which cannot be atomic.
            let (g, one) = (self.globals[1].id, self.constant(&U, 1));
            (self.chain(r, g, Class::StorageBuffer, &F, &[one]), Class::StorageBuffer)
        } else {
            let Some((base, class, _)) = self.place(r, Some(&t)) else { return };
            (base, class)
        };
        if !matches!(class, Class::StorageBuffer | Class::Workgroup) {
            return;
        }
        let (scope, semantics) = (self.constant(&U, 2), self.constant(&U, 0));
        let x = self.pick(r, &t);
        const PLAIN: [Op; 11] = [
            Op::AtomicExchange, Op::AtomicIAdd, Op::AtomicISub, Op::AtomicSMin, Op::AtomicUMin, Op::AtomicSMax, Op::AtomicUMax,
            Op::AtomicAnd, Op::AtomicOr, Op::AtomicXor, Op::AtomicFAddEXT,
        ];
        // Only integers can be counted up and down.
        let kinds = if t == F { [0, 1, 4, 5] } else { [0, r.below(4), 4, 5] };
        match kinds[r.below(4)] {
            0 => {
                self.emit(Op::AtomicLoad, &t, &[base, scope, semantics]);
            }
            1 => put(&mut self.code, Op::AtomicStore, &[base, scope, semantics, x]),
            2 => {
                self.emit(Op::AtomicIIncrement, &t, &[base, scope, semantics]);
            }
            3 => {
                self.emit(Op::AtomicIDecrement, &t, &[base, scope, semantics]);
            }
            4 => {
                let y = self.pick(r, &t);
                self.emit(Op::AtomicCompareExchange, &t, &[base, scope, semantics, semantics, x, y]);
            }
            _ => {
                self.emit(PLAIN[r.below(11)], &t, &[base, scope, semantics, x]);
            }
        }
    }

    fn subgroup(&mut self, r: &mut Random) {
        let scope = self.constant(&U, 3);
        let t = self.number(r);
        const ALL: [Op; 16] = [
            Op::GroupNonUniformIAdd, Op::GroupNonUniformFAdd, Op::GroupNonUniformIMul, Op::GroupNonUniformFMul, Op::GroupNonUniformSMax,
            Op::GroupNonUniformUMax, Op::GroupNonUniformFMax, Op::GroupNonUniformSMin, Op::GroupNonUniformUMin, Op::GroupNonUniformFMin,
            Op::GroupNonUniformBitwiseAnd, Op::GroupNonUniformBitwiseOr, Op::GroupNonUniformBitwiseXor, Op::GroupNonUniformLogicalAnd,
            Op::GroupNonUniformLogicalOr, Op::GroupNonUniformLogicalXor,
        ];
        const GATHER: [Op; 6] = [
            Op::GroupNonUniformBroadcast, Op::GroupNonUniformShuffle, Op::GroupNonUniformShuffleDown, Op::GroupNonUniformShuffleUp,
            Op::GroupNonUniformShuffleXor, Op::GroupNonUniformQuadBroadcast,
        ];
        let x = self.pick(r, &t);
        match r.below(8) {
            0 => {
                let c = self.pick(r, &T::Bool);
                self.emit(Op::GroupNonUniformBallot, &vector(U, 4), &[scope, c]);
            }
            1 => {
                let c = self.pick(r, &T::Bool);
                self.emit([Op::GroupNonUniformAll, Op::GroupNonUniformAny][r.below(2)], &T::Bool, &[scope, c]);
            }
            2 => {
                self.emit(Op::GroupNonUniformBroadcastFirst, &t, &[scope, x]);
            }
            3 => {
                let i = self.pick(r, &U);
                self.emit(GATHER[r.below(6)], &t, &[scope, x, i]);
            }
            4 => {
                let way = self.constant(&U, r.below(3) as u32);
                self.emit(Op::GroupNonUniformQuadSwap, &t, &[scope, x, way]);
            }
            5 => {
                let v = self.pick(r, &vector(U, 4));
                self.emit([Op::GroupNonUniformBallotFindLSB, Op::GroupNonUniformBallotFindMSB][r.below(2)], &U, &[scope, v]);
            }
            _ => {
                self.emit(ALL[r.below(16)], &t, &[scope, r.below(3) as u32, x]);
            }
        }
    }

    fn call(&mut self, r: &mut Random) {
        if self.functions.is_empty() {
            return;
        }
        let (f, result, parameters) = self.functions[r.below(self.functions.len())].clone();
        let mut operands = vec![f];
        for p in &parameters {
            let argument = match p {
                T::Pointer(Class::UniformConstant, t) => self.globals.iter().find(|g| g.ty == **t && !g.compares).map(|g| g.id),
                T::Pointer(..) => self.values.iter().find(|v| v.0 == *p).map(|v| v.1),
                _ => Some(self.pick(r, p)),
            };
            let Some(x) = argument else { return };
            operands.push(x);
        }
        self.emit(Op::FunctionCall, &result, &operands);
        if result == T::Void {
            self.values.pop();
        }
    }

    fn bits(&mut self, r: &mut Random) {
        let t = [U, I][r.below(2)].clone();
        let v = self.small(r, t);
        let (x, y) = (self.pick(r, &v), self.pick(r, &v));
        let (offset, count) = (self.pick_integer(r), self.pick_integer(r));
        match r.below(5) {
            0 => self.emit(Op::BitFieldInsert, &v, &[x, y, offset, count]),
            1 => self.emit(Op::BitFieldSExtract, &v, &[x, offset, count]),
            2 => self.emit(Op::BitFieldUExtract, &v, &[x, offset, count]),
            3 => self.emit(Op::BitReverse, &v, &[x]),
            _ => self.emit(Op::BitCount, &v, &[x]),
        };
    }

    fn other(&mut self, r: &mut Random) {
        const DERIVATIVES: [Op; 9] = [
            Op::DPdx, Op::DPdy, Op::Fwidth, Op::DPdxFine, Op::DPdyFine, Op::FwidthFine, Op::DPdxCoarse, Op::DPdyCoarse, Op::FwidthCoarse,
        ];
        match r.below(6) {
            0 | 1 => {
                let t = self.small(r, F);
                let x = self.pick(r, &t);
                self.emit(DERIVATIVES[r.below(9)], &t, &[x]);
            }
            2 => {
                let t = self.number(r);
                let (c, a, b) = (self.pick(r, &T::Bool), self.pick(r, &t), self.pick(r, &t));
                self.emit(Op::Select, &t, &[c, a, b]);
            }
            3 => {
                let bits = [0x48, 0x108, 0x808, 0x88, 0xFC8, 0][r.below(6)];
                let (scope, semantics) = (self.constant(&U, r.below(4) as u32), self.constant(&U, bits));
                if r.below(2) == 0 {
                    put(&mut self.code, Op::ControlBarrier, &[scope, scope, semantics]);
                } else {
                    put(&mut self.code, Op::MemoryBarrier, &[scope, semantics]);
                }
            }
            4 => put(&mut self.code, Op::NoLine, &[]),
            _ => {
                let file = self.text;
                put(&mut self.code, Op::Line, &[file, 1, 2]);
            }
        }
    }
}
