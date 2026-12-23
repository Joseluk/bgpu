//! `naga-oracle spv-tables FILE`: writes the numbers and names bnaga's SPIR-V front end needs, from the
//! `spirv` crate, as `pkg/bnaga/spv_in/spirv.blood`.

use std::{fmt::Debug, fs, path::Path, process::ExitCode};

/// Every value of an enum, by trying all that fit an opcode.
fn all<T: Debug>(from: fn(u32) -> Option<T>) -> Vec<(u32, String)> {
    (0..=0xFFFF).filter_map(|n| Some((n, format!("{:?}", from(n)?)))).collect()
}

/// `TypeRuntimeArray` as `TYPE_RUNTIME_ARRAY`.
fn upper(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for i in 0..c.len() {
        // `DPdx`, `Dim2D`.
        let odd = name.starts_with("DP") && i == 1 || c[i] == 'D' && i > 0 && c[i - 1].is_ascii_digit();
        let starts = c[i].is_uppercase() && i > 0 && (!c[i - 1].is_uppercase() || c.get(i + 1).is_some_and(|n| n.is_lowercase()));
        if starts && !odd && !out.ends_with('_') {
            out.push('_');
        }
        out.extend(c[i].to_uppercase());
    }
    out
}

struct Tables(String);

impl Tables {
    /// The constants `names`, which must all exist.
    fn constants(&mut self, prefix: &str, all: &[(u32, String)], names: &str) {
        self.0.push('\n');
        let mut found: Vec<_> = names
            .split_whitespace()
            .map(|n| all.iter().find(|x| x.1 == n).unwrap_or_else(|| panic!("no {prefix} {n}")))
            .collect();
        found.sort();
        found.dedup();
        for (n, name) in found {
            self.0 += &format!("priv const {prefix}_{}: u32 = {n}\n", upper(name).trim_start_matches("DIM_").trim_start_matches("DIM"));
        }
    }
    fn flags(&mut self, prefix: &str, values: &[(&str, u32)]) {
        self.0.push('\n');
        for (name, n) in values {
            self.0 += &format!("priv const {prefix}_{name}: u32 = {n}\n");
        }
    }
    fn list(&mut self, comment: &str, name: &str, ty: &str, items: Vec<String>) {
        self.0 += &format!("\n/// {comment}\npriv const {name}: [{ty}; {}] = [", items.len());
        let mut line = String::new();
        for item in items {
            if line.len() + item.len() > 140 {
                self.0 += &format!("\n   {line}");
                line.clear();
            }
            line += &format!(" {item},");
        }
        self.0 += &format!("\n   {line}\n]\n");
    }
}

pub fn write(to: &Path) -> ExitCode {
    let ops = all(spirv::Op::from_u32);
    let capabilities = all(spirv::Capability::from_u32);
    let decorations = all(spirv::Decoration::from_u32);
    let mut t = Tables(format!(
        "/// Numbers and names from the SPIR-V specification: https://registry.khronos.org/SPIR-V/\n///\n\
         /// `naga-oracle spv-tables` writes this file. Do not edit it.\nnamespace bnaga.spv_in\n\npriv const MAGIC: u32 = {}\n",
        spirv::MAGIC_NUMBER
    ));
    t.constants("OP", &ops, OPS);
    let supported: Vec<_> = naga::front::spv::SUPPORTED_CAPABILITIES.iter().map(|c| (*c as u32).to_string()).collect();
    t.list("The capabilities naga accepts.", "SUPPORTED_CAPABILITIES", "u32", supported);
    let extensions = naga::front::spv::SUPPORTED_EXTENSIONS.iter().map(|e| format!("{e:?}")).collect();
    t.list("The extensions naga accepts.", "SUPPORTED_EXTENSIONS", "str", extensions);
    t.constants("DECO", &decorations, DECORATIONS);
    t.constants("BUILTIN", &all(spirv::BuiltIn::from_u32), BUILT_INS);
    t.constants("CLASS", &all(spirv::StorageClass::from_u32), CLASSES);
    t.constants("MODEL", &all(spirv::ExecutionModel::from_u32), "Vertex Fragment GLCompute TaskEXT MeshEXT");
    t.constants("MODE", &all(spirv::ExecutionMode::from_u32), MODES);
    t.constants("SCOPE", &all(spirv::Scope::from_u32), "Device Workgroup Subgroup");
    t.constants("GROUP", &all(spirv::GroupOperation::from_u32), "Reduce InclusiveScan ExclusiveScan");
    t.constants("DIM", &all(spirv::Dim::from_u32), "Dim1D Dim2D Dim3D DimCube");
    let formats = all(spirv::ImageFormat::from_u32);
    let named: Vec<_> = formats.iter().map(|f| f.1.as_str()).filter(|n| *n != "Unknown" && *n != "R64i").collect();
    t.constants("FORMAT", &formats, &named.join(" "));
    let glsl = all(spirv::GlslStd450Op::from_u32);
    let named: Vec<_> = glsl.iter().map(|f| f.1.as_str()).collect();
    t.constants("GL", &glsl, &named.join(" "));
    t.constants("PRINTF", &all(spirv::NonsemanticDebugprintfOp::from_u32), "DebugPrintf");
    use spirv::{ImageOperands as I, MemorySemantics as S};
    t.flags(
        "SEMANTICS",
        &[
            ("UNIFORM", S::UNIFORM_MEMORY.bits()),
            ("SUBGROUP", S::SUBGROUP_MEMORY.bits()),
            ("WORKGROUP", S::WORKGROUP_MEMORY.bits()),
            ("IMAGE", S::IMAGE_MEMORY.bits()),
        ],
    );
    t.flags(
        "IMAGE",
        &[
            ("BIAS", I::BIAS.bits()),
            ("LOD", I::LOD.bits()),
            ("GRAD", I::GRAD.bits()),
            ("CONST_OFFSET", I::CONST_OFFSET.bits()),
            ("SAMPLE", I::SAMPLE.bits()),
        ],
    );
    t.flags("MEMORY_ACCESS", &[("ALL", spirv::MemoryAccess::all().bits())]);
    let numbers = |x: &[(u32, String)]| x.iter().map(|x| x.0.to_string()).collect::<Vec<_>>();
    let names = |x: &[(u32, String)]| x.iter().map(|x| format!("{:?}", x.1)).collect::<Vec<_>>();
    t.list("Every execution model, in order.", "EXECUTION_MODELS", "u32", numbers(&all(spirv::ExecutionModel::from_u32)));
    t.list("Every decoration, in order.", "DECORATIONS", "u32", numbers(&decorations));
    t.list("Every capability, in order.", "CAPABILITIES", "u32", numbers(&capabilities));
    t.list("The names of [[CAPABILITIES]].", "CAPABILITY_NAMES", "str", names(&capabilities));
    t.list("Every opcode, in order.", "OPS", "u32", numbers(&ops));
    t.list("The names of [[OPS]].", "OP_NAMES", "str", names(&ops));
    fs::write(to, t.0).expect("writable file");
    ExitCode::SUCCESS
}

const OPS: &str = "
Capability Extension ExtInstImport MemoryModel EntryPoint ExecutionMode String Source SourceExtension Name MemberName
ModuleProcessed Decorate MemberDecorate TypeVoid TypeBool TypeInt TypeFloat TypeVector TypeMatrix TypeFunction TypePointer
TypeArray TypeRuntimeArray TypeStruct TypeImage TypeSampledImage TypeSampler Constant SpecConstant ConstantComposite
SpecConstantComposite ConstantNull Undef ConstantTrue SpecConstantTrue ConstantFalse SpecConstantFalse Variable Function
ExtInst FunctionParameter Line NoLine Label FunctionEnd Phi AccessChain InBoundsAccessChain VectorExtractDynamic
VectorInsertDynamic CompositeExtract CompositeInsert CompositeConstruct Load Store SNegate FNegate IAdd ISub IMul BitwiseOr
BitwiseXor BitwiseAnd SDiv SRem IEqual INotEqual FAdd FSub FMul UDiv FDiv UMod FRem SMod FMod VectorTimesScalar
VectorTimesMatrix MatrixTimesScalar MatrixTimesVector MatrixTimesMatrix Transpose Dot BitFieldInsert BitFieldSExtract
BitFieldUExtract BitReverse BitCount OuterProduct Not ShiftRightLogical ShiftRightArithmetic ShiftLeftLogical Image
SampledImage ImageWrite ImageFetch ImageRead ImageSampleImplicitLod ImageSampleExplicitLod ImageSampleProjImplicitLod
ImageSampleProjExplicitLod ImageSampleDrefImplicitLod ImageSampleDrefExplicitLod ImageSampleProjDrefImplicitLod
ImageSampleProjDrefExplicitLod ImageGather ImageDrefGather ImageQuerySize ImageQuerySizeLod ImageQueryLevels
ImageQuerySamples Select VectorShuffle Bitcast ConvertSToF ConvertUToF ConvertFToU ConvertFToS FConvert UConvert SConvert
FunctionCall LogicalNot LogicalOr LogicalAnd SGreaterThan SGreaterThanEqual SLessThan SLessThanEqual UGreaterThan
UGreaterThanEqual ULessThan ULessThanEqual FOrdEqual FUnordEqual FOrdNotEqual FUnordNotEqual FOrdLessThan FUnordLessThan
FOrdGreaterThan FUnordGreaterThan FOrdLessThanEqual FUnordLessThanEqual FOrdGreaterThanEqual FUnordGreaterThanEqual
LogicalEqual LogicalNotEqual Any All IsNan IsInf IsFinite IsNormal Kill Unreachable Return ReturnValue Branch
BranchConditional Switch SelectionMerge LoopMerge DPdxCoarse DPdyCoarse FwidthCoarse DPdxFine DPdyFine FwidthFine DPdx DPdy
Fwidth ArrayLength CopyMemory ControlBarrier MemoryBarrier CopyObject GroupNonUniformBallot GroupNonUniformAll
GroupNonUniformAny GroupNonUniformIAdd GroupNonUniformFAdd GroupNonUniformIMul GroupNonUniformFMul GroupNonUniformSMax
GroupNonUniformUMax GroupNonUniformFMax GroupNonUniformSMin GroupNonUniformUMin GroupNonUniformFMin GroupNonUniformBitwiseAnd
GroupNonUniformBitwiseOr GroupNonUniformBitwiseXor GroupNonUniformLogicalAnd GroupNonUniformLogicalOr
GroupNonUniformLogicalXor GroupNonUniformBroadcastFirst GroupNonUniformBroadcast GroupNonUniformShuffle
GroupNonUniformShuffleDown GroupNonUniformShuffleUp GroupNonUniformShuffleXor GroupNonUniformQuadBroadcast
GroupNonUniformQuadSwap GroupNonUniformBallotFindLSB GroupNonUniformBallotFindMSB AtomicLoad AtomicStore AtomicIIncrement
AtomicIDecrement AtomicCompareExchange AtomicExchange AtomicIAdd AtomicISub AtomicSMin AtomicUMin AtomicSMax AtomicUMax
AtomicAnd AtomicOr AtomicXor AtomicFAddEXT";

const DECORATIONS: &str = "
BuiltIn Location Index DescriptorSet Binding BufferBlock Offset ArrayStride MatrixStride Invariant NoPerspective Flat
PerVertexKHR Centroid Sample NonReadable NonWritable Coherent Volatile ColMajor RowMajor SpecId";

const BUILT_INS: &str = "
Position FragCoord ViewIndex BaseInstance BaseVertex ClipDistance CullDistance InstanceIndex PointSize VertexIndex DrawIndex
FragDepth PointCoord FrontFacing PrimitiveId BaryCoordKHR BaryCoordNoPerspKHR SampleId SampleMask GlobalInvocationId
LocalInvocationId LocalInvocationIndex WorkgroupId WorkgroupSize NumWorkgroups NumSubgroups SubgroupId SubgroupSize
SubgroupLocalInvocationId";

const CLASSES: &str = "Function Input Output Private UniformConstant StorageBuffer Uniform Workgroup PushConstant";

const MODES: &str = "
EarlyFragmentTests DepthUnchanged DepthGreater DepthLess DepthReplacing OriginUpperLeft LocalSize";
