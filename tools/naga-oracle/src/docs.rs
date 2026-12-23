//! `naga-oracle docs-cases NAGA DIR COUNT`: writes to DIR each of naga's WGSL shaders and COUNT
//! copies of it with doc comments put in at random, most of them before a line and some where the
//! grammar has no room for one.
//!
//! `naga-oracle docs DIR WRITTEN`: requires what `bnaga-parity docs` made of each, WRITTEN/NAME.ir or
//! NAME.err, to be what naga makes of it when it parses doc comments.

use crate::{errors, pack};
use naga::front::wgsl::{Frontend, Options};
use naga::valid::Capabilities;
use std::{fs, path::Path, process::ExitCode};

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }
}

const COMMENTS: [&str; 8] = [
    "/// one line\n",
    "/// first\n/// second\n",
    "/** a block */\n",
    "/** 🍽️ /* nested */\n */\n",
    "//! of the module\n",
    "/*! of the module */\n",
    "///\n",
    "// not a doc comment\n",
];

pub fn cases(naga: &Path, dir: &Path, count: usize) -> ExitCode {
    fs::create_dir_all(dir).expect("writable directory");
    let shaders = naga.join("tests/in/wgsl");
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut written = 0;
    for name in crate::shaders(&shaders) {
        let src = fs::read_to_string(shaders.join(&name)).unwrap().replace("\r\n", "\n");
        let stem = name.trim_end_matches(".wgsl");
        fs::write(dir.join(&name), &src).unwrap();
        written += 1;
        let lines: Vec<usize> = std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect();
        // Where a declaration or a member may start.
        let spaces: Vec<usize> = src.match_indices([' ', ';', '{', '}', '(', ',']).map(|(i, _)| i + 1).collect();
        for k in 0..count {
            let mut places = Vec::new();
            for _ in 0..1 + rng.below(8) {
                let wild = k % 4 == 3 && !spaces.is_empty();
                let at = if wild { spaces[rng.below(spaces.len())] } else { lines[rng.below(lines.len())] };
                // Module comments are only allowed at the top.
                let which = if wild || k % 2 == 1 { rng.below(COMMENTS.len()) } else { rng.below(4) };
                places.push((at, COMMENTS[which]));
            }
            if rng.below(3) == 0 {
                places.push((0, COMMENTS[4 + rng.below(2)]));
            }
            places.sort();
            let mut out = src.clone();
            for (at, comment) in places.into_iter().rev() {
                out.insert_str(at, comment);
            }
            fs::write(dir.join(format!("{stem}-{k}.wgsl")), out).unwrap();
            written += 1;
        }
    }
    println!("{written} cases");
    ExitCode::from(u8::from(written == 0))
}

pub fn compare(dir: &Path, written: &Path) -> ExitCode {
    let (mut modules, mut documented, mut errs, mut bad) = (0, 0, 0, 0);
    for name in crate::shaders(dir) {
        let src = fs::read_to_string(dir.join(&name)).unwrap();
        let options = Options { parse_doc_comments: true, capabilities: Capabilities::all() };
        let theirs = Frontend::new_with_options(options).parse(&src);
        let problem = match theirs {
            Ok(theirs) => match fs::read(written.join(format!("{name}.ir"))).map(|b| pack::unpack::<naga::Module>(&b)) {
                Ok(Ok(ours)) if crate::bytes(&ours) == crate::bytes(&theirs) => {
                    modules += 1;
                    documented += usize::from(theirs.doc_comments.is_some());
                    None
                }
                Ok(Ok(ours)) if format!("{:?}", ours.doc_comments) != format!("{:?}", theirs.doc_comments) => {
                    Some(format!("naga {:?}\n  bnaga {:?}", theirs.doc_comments, ours.doc_comments))
                }
                Ok(Ok(ours)) => Some(crate::first_difference(&theirs, &ours)),
                Ok(Err(e)) => Some(format!("unreadable: {e}")),
                Err(_) => Some("only naga accepts it".into()),
            },
            Err(e) => {
                let theirs = errors::render_parse(&e, &src, &name);
                match fs::read_to_string(written.join(format!("{name}.err"))) {
                    Ok(ours) if ours.trim_end() == theirs.trim_end() => {
                        errs += 1;
                        None
                    }
                    Ok(ours) => Some(format!("--- naga\n{theirs}--- bnaga\n{ours}")),
                    Err(_) => Some(format!("only naga refuses it: {}", e.message())),
                }
            }
        };
        if let Some(p) = problem {
            bad += 1;
            println!("{name}: {p}");
        }
    }
    println!("{modules} modules identical ({documented} with doc comments), {errs} errors identical, {bad} different");
    ExitCode::from(u8::from(bad > 0 || documented == 0 || errs == 0))
}
