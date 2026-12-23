//! Writes the shaders `naga-oracle glsl-in` compares on, and their list: naga's GLSL tests under
//! every stage and some macros, the GLSL naga writes for its WGSL tests, the sources in its parser
//! tests, and mutants of all of those.

use std::{collections::HashSet, fs, path::Path, process::ExitCode};

use naga::{
    back::glsl,
    valid::{Capabilities, ValidationFlags, Validator},
    ShaderStage,
};

const STAGES: [&str; 3] = ["vert", "frag", "comp"];

/// Macros that rewrite common words, to take the preprocessor through real shaders.
const DEFINES: [&[&str]; 4] = [&["TEST=1", "ENABLE=(TEST+1)"], &["vec4=vec3"], &["float=int"], &["main=main2"]];

struct Cases<'a> {
    dir: &'a Path,
    list: String,
    seen: HashSet<(String, String)>,
    count: usize,
}

impl Cases<'_> {
    fn add(&mut self, stage: &str, source: &str, defines: &[&str]) {
        if !self.seen.insert((format!("{stage} {defines:?}"), source.to_string())) {
            return;
        }
        let id = format!("{:05}", self.count);
        self.count += 1;
        let path = self.dir.join(format!("{id}.glsl"));
        fs::write(&path, source).expect("writable directory");
        self.list += &format!("{id}\t{stage}\t{}", path.display().to_string().replace('\\', "/"));
        for d in defines {
            self.list.push('\t');
            self.list += d;
        }
        self.list.push('\n');
    }
}

pub fn write(naga: &Path, dir: &Path, mutants: usize) -> ExitCode {
    let mut cases = Cases { dir, list: String::new(), seen: HashSet::new(), count: 0 };
    fs::create_dir_all(dir.join("out")).expect("writable directory");
    std::panic::set_hook(Box::new(|_| {}));
    let mut bases: Vec<(&str, String)> = Vec::new();

    for path in files(&naga.join("tests/in/glsl"), &STAGES) {
        let stage = stage_of(&path);
        let source = fs::read_to_string(&path).unwrap();
        for other in STAGES {
            cases.add(other, &source, &[]);
        }
        for defines in DEFINES {
            cases.add(stage, &source, defines);
        }
        bases.push((stage, source));
    }
    let tests = cases.count;

    for path in files(&naga.join("tests/in/wgsl"), &["wgsl"]) {
        for (stage, source) in written_from(&fs::read_to_string(&path).unwrap()) {
            cases.add(stage, &source, &[]);
            bases.push((stage, source));
        }
    }
    let written = cases.count - tests;

    let front = naga.join("src/front/glsl");
    let mut unit_files = vec![front.join("parser_tests.rs")];
    unit_files.extend(files(&front.join("parser_tests"), &["rs"]));
    for path in unit_files {
        for source in literals(&fs::read_to_string(&path).unwrap()) {
            if !source.contains("#version") && !source.contains("void main") {
                continue;
            }
            for stage in STAGES {
                cases.add(stage, &source, &[]);
            }
            bases.push(("vert", source.clone()));
            bases.push(("frag", source));
        }
    }
    let units = cases.count - tests - written;

    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let pool = token_pool(&bases);
    for (stage, source) in &bases {
        for _ in 0..mutants {
            cases.add(stage, &mutate(source, &pool, &mut rng), &[]);
        }
    }
    let mutated = cases.count - tests - written - units;

    fs::write(dir.join("list.txt"), &cases.list).expect("writable directory");
    println!("{tests} from naga's GLSL tests, {written} written from its WGSL tests, {units} from its parser tests, {mutated} mutants");
    ExitCode::from(u8::from(tests == 0 || written == 0 || units == 0))
}

fn files(dir: &Path, extensions: &[&str]) -> Vec<std::path::PathBuf> {
    let mut out: Vec<_> = fs::read_dir(dir)
        .expect("readable directory")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.contains(&e)))
        .collect();
    out.sort();
    out
}

fn stage_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("vert") => "vert",
        Some("frag") => "frag",
        _ => "comp",
    }
}

/// The GLSL naga writes for each entry point of a WGSL shader, where it can.
fn written_from(wgsl: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let Ok(module) = naga::front::wgsl::parse_str(wgsl) else { return out };
    let Ok(info) = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module) else { return out };
    let mut options = glsl::Options { version: glsl::Version::Desktop(460), ..Default::default() };
    for (_, global) in module.global_variables.iter() {
        if let Some(binding) = global.binding {
            options.binding_map.insert(binding, binding.binding as u8);
        }
    }
    for entry in &module.entry_points {
        let stage = match entry.stage {
            ShaderStage::Vertex => "vert",
            ShaderStage::Fragment => "frag",
            ShaderStage::Compute => "comp",
            _ => continue,
        };
        let pipeline = glsl::PipelineOptions { shader_stage: entry.stage, entry_point: entry.name.clone(), multiview: None };
        let mut text = String::new();
        // The writer panics on some shaders it cannot write.
        let written = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            glsl::Writer::new(&mut text, &options, &pipeline, Default::default()).write(&module, &info)
        }));
        if matches!(written, Ok(Ok(_))) {
            out.push((stage, text));
        }
    }
    out
}

/// Every string literal of a Rust file.
fn literals(rust: &str) -> Vec<String> {
    let chars: Vec<char> = rust.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if chars[i] == 'r' && matches!(chars.get(i + 1), Some('"' | '#')) {
            let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
            if chars.get(i + 1 + hashes) != Some(&'"') {
                i += 1;
                continue;
            }
            let mut j = i + 2 + hashes;
            let mut text = String::new();
            while j < chars.len() && !(chars[j] == '"' && chars[j + 1..].iter().take_while(|&&c| c == '#').count() >= hashes) {
                text.push(chars[j]);
                j += 1;
            }
            out.push(text);
            i = j + 1 + hashes;
        } else if chars[i] == '"' {
            let mut j = i + 1;
            let mut text = String::new();
            while j < chars.len() && chars[j] != '"' {
                if chars[j] == '\\' {
                    j += 1;
                    match chars[j] {
                        'n' => text.push('\n'),
                        't' => text.push('\t'),
                        '\n' => {
                            while chars[j + 1].is_whitespace() {
                                j += 1;
                            }
                        }
                        c => text.push(c),
                    }
                } else {
                    text.push(chars[j]);
                }
                j += 1;
            }
            out.push(text);
            i = j + 1;
        } else if chars[i] == '\'' && chars.get(i + 2) == Some(&'\'') {
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

/// xorshift64, so that every run writes the same mutants.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// `source` cut into words, runs of spaces and single other characters.
fn tokens(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut previous = None;
    for c in source.chars() {
        let class = if c.is_ascii_alphanumeric() || c == '_' { Some(0) } else if c == ' ' { Some(1) } else { None };
        match out.last_mut() {
            Some(last) if class.is_some() && class == previous => last.push(c),
            _ => out.push(c.to_string()),
        }
        previous = class;
    }
    out
}

fn token_pool(bases: &[(&str, String)]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out: Vec<String> = [
        "#", "##", "define", "if", "else", "endif", "line", "version", "extension", "pragma", "layout", "uniform", "buffer",
        "in", "out", "inout", "const", "struct", "sampler2D", "samplerShadow", "texture2D", "image2D", "mat2", "mat4x3",
        "dmat3", "dvec2", "uvec4", "bvec3", "double", "uint", "bool", "return", "break", "continue", "discard", "case",
        "default", "switch", "length", "[", "]", "{", "}", "(", ")", ";", ",", ".", "?", ":", "=", "+=", "++", "-", "<<",
        "0", "1u", "4294967296", "-2147483648", "1.0lf", "1e40", "08", "0x", "\n", "\\\n", "/*", "//", "\"", "é", "$",
        "texture", "textureSize", "texelFetch", "imageStore", "imageLoad", "atan", "mix", "clamp", "mod", "transpose",
        "barrier", "gl_Position", "gl_FragDepth", "gl_VertexIndex", "main", "location", "binding", "set", "std140", "std430",
        "push_constant", "local_size_x", "early_fragment_tests", "readonly", "writeonly", "shared", "flat", "noperspective",
        "centroid", "invariant", "precision", "highp", "rgba8", "r32ui", "__LINE__", "defined",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for (_, source) in bases {
        for t in tokens(source) {
            if t.len() < 24 && seen.insert(t.clone()) {
                out.push(t);
            }
        }
    }
    out
}

fn mutate(source: &str, pool: &[String], rng: &mut Rng) -> String {
    let mut t = tokens(source);
    for _ in 0..1 + rng.below(3) {
        if t.is_empty() {
            break;
        }
        let at = rng.below(t.len());
        match rng.below(7) {
            0 => {
                t.remove(at);
            }
            1 => {
                let copy = t[at].clone();
                t.insert(at, copy);
            }
            2 => {
                let other = rng.below(t.len());
                t.swap(at, other);
            }
            3 => t[at] = pool[rng.below(pool.len())].clone(),
            4 => t.insert(at, format!(" {} ", pool[rng.below(pool.len())])),
            5 => {
                // A copy of a few tokens from elsewhere.
                let from = rng.below(t.len());
                let run: Vec<String> = t[from..t.len().min(from + 1 + rng.below(12))].to_vec();
                t.splice(at..at, run);
            }
            _ => {
                if rng.below(4) == 0 {
                    t.truncate(at);
                } else {
                    t.drain(at..t.len().min(at + 1 + rng.below(12)));
                }
            }
        }
    }
    t.concat()
}
