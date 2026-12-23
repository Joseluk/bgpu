//! `naga-oracle diag-cases DIR COUNT`: writes to DIR diagnostics made up at random: a source, labels
//! on it and notes.
//!
//! `naga-oracle diag DIR WRITTEN`: requires what `bnaga-parity diag` wrote for each file of DIR,
//! `WRITTEN/NAME.diag`, to be what `codespan-reporting` writes for the made-up ones, and what naga
//! says of the shaders: its errors on top of their source, with every capability and with none.

use codespan_reporting::{diagnostic::{Diagnostic, Label}, files::SimpleFile, term};
use naga::front::{glsl, wgsl};
use naga::valid::{Capabilities, ValidationFlags, Validator};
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

/// What lines are made of: among it tabs, characters of no, one and two columns, and ones that are
/// shown as a mark.
const PIECES: [&str; 16] = ["a", "b", " ", " ", "  ", "\t", "(", "é", "字", "🍽", "\u{301}", "\u{200B}", "\u{1}", "\r", "let x", "⸻"];

fn source(rng: &mut Rng) -> String {
    let mut out = String::new();
    for _ in 0..1 + rng.below(14) {
        for _ in 0..rng.below(9) {
            out.push_str(PIECES[rng.below(PIECES.len())]);
        }
        out.push('\n');
    }
    if rng.below(3) == 0 {
        out.pop();
    }
    out
}

struct Case {
    message: String,
    labels: Vec<(usize, usize, String)>,
    notes: Vec<String>,
    source: String,
}

fn make(rng: &mut Rng) -> Case {
    let source = source(rng);
    // Where a character starts, in the source as naga shows it, whose marks are longer.
    let places: Vec<usize> = source.char_indices().map(|(i, _)| i).chain([source.len()]).collect();
    let near = rng.below(places.len());
    let mut labels = Vec::new();
    for _ in 0..rng.below(5) {
        // Often close to one another, so that they overlap.
        let from = if rng.below(2) == 0 { (near + rng.below(6)).min(places.len() - 1) } else { rng.below(places.len()) };
        let long = if rng.below(4) == 0 { rng.below(60) } else { rng.below(8) };
        let to = (from + long).min(places.len() - 1);
        let text = ["", "here", "and here", "字 there"][rng.below(4)];
        labels.push((places[from], places[to], text.to_string()));
    }
    let notes = (0..rng.below(3)).map(|i| if rng.below(3) == 0 { format!("note {i}\nof two lines") } else { format!("note {i}") }).collect();
    Case { message: "something is wrong".into(), labels, notes, source }
}

pub fn cases(dir: &Path, count: usize) -> ExitCode {
    fs::create_dir_all(dir).expect("writable directory");
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for n in 0..count {
        let case = make(&mut rng);
        let mut out = format!("M {}\n", case.message);
        for (from, to, text) in &case.labels {
            out.push_str(&format!("L {from} {to} {text}\n"));
        }
        for note in &case.notes {
            out.push_str(&format!("N {}\n", note.replace('\n', "\\n")));
        }
        out.push_str("---\n");
        out.push_str(&case.source);
        fs::write(dir.join(format!("{n:05}.case")), out).unwrap();
    }
    println!("{count} cases");
    ExitCode::from(u8::from(count == 0))
}

/// naga's `replace_control_chars`, which it gives `codespan-reporting` the source through.
fn shown(source: &str) -> String {
    source.chars().map(|c| if c.is_control() && !c.is_whitespace() { '\u{FFFD}' } else { c }).collect()
}

fn made_up(text: &str) -> String {
    let (head, source) = text.split_once("---\n").expect("a case");
    let mut diagnostic = Diagnostic::<()>::error();
    let shown = shown(source);
    for line in head.lines() {
        let (kind, rest) = line.split_at(2);
        match kind {
            "M " => diagnostic.message = rest.into(),
            "N " => diagnostic.notes.push(rest.replace("\\n", "\n")),
            _ => {
                let mut parts = rest.splitn(3, ' ');
                let from: usize = parts.next().unwrap().parse().unwrap();
                let to: usize = parts.next().unwrap().parse().unwrap();
                // A span of nothing has no label.
                if (from, to) != (0, 0) {
                    diagnostic.labels.push(Label::primary((), from..to).with_message(parts.next().unwrap_or_default()));
                }
            }
        }
    }
    let files = SimpleFile::new("wgsl", shown);
    let mut out = String::new();
    term::emit_to_string(&mut out, &term::Config::default(), &files, &diagnostic).expect("a diagnostic");
    out
}

fn place(at: Option<naga::SourceLocation>) -> String {
    match at {
        Some(l) => format!("@{}:{}:{}:{}\n", l.line_number, l.line_position, l.offset, l.length),
        None => "@none\n".into(),
    }
}

fn validated(module: &naga::Module, source: &str, capabilities: Capabilities) -> String {
    match Validator::new(ValidationFlags::all(), capabilities).validate(module) {
        Ok(_) => "ok\n".into(),
        Err(e) => e.emit_to_string(source) + &place(e.location(source)),
    }
}

fn wgsl_says(source: &str) -> String {
    let mut out = String::new();
    for capabilities in [Capabilities::all(), Capabilities::empty()] {
        let options = wgsl::Options { capabilities, ..wgsl::Options::new() };
        out += &match wgsl::Frontend::new_with_options(options).parse(source) {
            Ok(module) => validated(&module, source, capabilities),
            Err(e) => e.emit_to_string(source) + &place(e.location(source)),
        };
    }
    out
}

fn glsl_says(source: &str, stage: naga::ShaderStage) -> String {
    match glsl::Frontend::default().parse(&glsl::Options::from(stage), source) {
        Ok(module) => validated(&module, source, Capabilities::all()),
        Err(e) => e.emit_to_string(source) + &e.errors.iter().map(|e| place(e.location(source))).collect::<String>(),
    }
}

pub fn compare(dir: &Path, written: &Path) -> ExitCode {
    let mut names: Vec<String> = fs::read_dir(dir).expect("readable directory").map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    let (mut same, mut errors, mut bad, mut unanswered) = (0, 0, 0, 0);
    for name in names {
        let Some((_, extension)) = name.rsplit_once('.') else { continue };
        if !matches!(extension, "case" | "wgsl" | "vert" | "frag" | "comp") {
            continue;
        }
        let Ok(source) = fs::read_to_string(dir.join(&name)) else { continue };
        let theirs = std::panic::catch_unwind(|| match extension {
            "case" => made_up(&source),
            "wgsl" => wgsl_says(&source),
            "vert" => glsl_says(&source, naga::ShaderStage::Vertex),
            "frag" => glsl_says(&source, naga::ShaderStage::Fragment),
            _ => glsl_says(&source, naga::ShaderStage::Compute),
        });
        let Ok(theirs) = theirs else {
            unanswered += 1;
            continue;
        };
        match fs::read_to_string(written.join(format!("{name}.diag"))) {
            Ok(ours) if ours == theirs => {
                same += 1;
                errors += usize::from(theirs.contains("error: "));
            }
            ours => {
                bad += 1;
                println!("{name}:\n--- naga\n{theirs}--- bnaga\n{}", ours.unwrap_or_else(|e| e.to_string()));
            }
        }
    }
    println!("{same} identical ({errors} with errors), {bad} different, {unanswered} without an answer from naga");
    ExitCode::from(u8::from(bad > 0 || errors == 0))
}
