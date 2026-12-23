//! Compares error reports.

use crate::shaders;
use naga::{
    front::wgsl::{Frontend, Options},
    valid::{Capabilities, ValidationFlags, Validator},
    Span,
};
use std::{collections::BTreeMap, error::Error, fs, path::Path, process::ExitCode};

/// Writes every string literal in `tests` that looks like WGSL to `dir/TEST-N.wgsl`.
pub fn extract(tests: &Path, dir: &Path) -> ExitCode {
    let text = fs::read_to_string(tests).expect("readable tests").replace("\r\n", "\n");
    let mut written = 0;
    for body in text.split("#[test]\n").skip(1) {
        let name = body.trim_start().trim_start_matches("fn ").split('(').next().unwrap();
        let (glsl, wgsl): (Vec<_>, Vec<_>) = literals(body).into_iter().partition(|s| s.trim_start().starts_with("#version"));
        for (i, src) in wgsl.into_iter().filter(|s| is_wgsl(s)).enumerate() {
            fs::write(dir.join(format!("{name}-{i}.wgsl")), src).expect("writable directory");
            written += 1;
        }
        // The stage a test reads its GLSL as is in its code, so each is written for all three.
        for (i, src) in glsl.into_iter().enumerate() {
            for stage in ["vert", "frag", "comp"] {
                fs::write(dir.join(format!("{name}-{i}.{stage}")), &src).expect("writable directory");
                written += 1;
            }
        }
    }
    println!("{written} cases");
    ExitCode::SUCCESS
}

fn is_wgsl(s: &str) -> bool {
    const WORDS: [&str; 10] = ["fn ", "var", "const", "struct ", "alias ", "override ", "enable ", "requires ", "diagnostic", "let "];
    !s.starts_with("error:") && !s.contains("{{") && s.trim().len() >= 6 && (s.contains('@') || WORDS.iter().any(|w| s.contains(w)))
}

/// The values of the string literals in Rust source.
fn literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find('"') {
        let hashes = rest[..at].len() - rest[..at].trim_end_matches('#').len();
        let raw = rest[..at - hashes].ends_with('r');
        rest = &rest[at + 1..];
        if raw {
            let end = format!("\"{}", "#".repeat(hashes));
            let Some(n) = rest.find(&end) else { break };
            out.push(rest[..n].to_string());
            rest = &rest[n + end.len()..];
        } else {
            let (value, used) = cooked(rest);
            out.push(value);
            rest = &rest[used..];
        }
    }
    out
}

/// The value of a literal whose opening quote has been read, and the length of its source.
fn cooked(src: &str) -> (String, usize) {
    let mut out = String::new();
    let mut chars = src.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (out, i + 1),
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('0') => out.push('\0'),
                Some('u') => {
                    let hex: String = chars.by_ref().map(|(_, c)| c).skip(1).take_while(|c| *c != '}').collect();
                    out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                Some('\n') => while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                Some(c) => out.push(c),
                None => break,
            },
            c => out.push(c),
        }
    }
    (out, src.len())
}

/// An error of any stage.
struct Report {
    message: String,
    labels: Vec<(Span, String)>,
    notes: Vec<String>,
}

fn verdict(src: &str, capabilities: Capabilities) -> Option<Report> {
    let options = Options { parse_doc_comments: false, capabilities };
    let module = match Frontend::new_with_options(options).parse(src) {
        Ok(m) => m,
        Err(e) => return Some(parse_report(&e)),
    };
    let e = Validator::new(ValidationFlags::all(), capabilities).validate(&module).err()?;
    let mut notes = Vec::new();
    let mut cause = e.as_inner().source();
    while let Some(c) = cause {
        notes.push(c.to_string());
        cause = c.source();
    }
    Some(Report {
        message: e.as_inner().to_string(),
        // naga names its own Rust types here.
        labels: e.spans().map(|(span, text)| (*span, text.replace("naga::ir::", ""))).collect(),
        notes,
    })
}

pub fn compare(dir: &Path, capabilities: Capabilities, report: &Path) -> ExitCode {
    let ours = split_report(&fs::read_to_string(report).expect("readable report"));
    let (mut same, mut bad) = (0, 0);
    for name in shaders(dir) {
        let src = fs::read_to_string(dir.join(&name)).unwrap();
        let theirs = verdict(&src, capabilities).map(|e| render(&e, &src, &name));
        match (theirs, ours.get(&name)) {
            (None, None) => {}
            (Some(a), Some(b)) if a.trim_end() == b.trim_end() => same += 1,
            (a, b) => {
                bad += 1;
                println!("--- naga\n{}\n--- bnaga\n{}\n", a.as_deref().unwrap_or("accepted"), b.map_or("accepted", |b| b));
            }
        }
    }
    println!("{same} errors identical, {bad} not");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}

fn parse_report(e: &naga::front::wgsl::ParseError) -> Report {
    Report {
        message: e.message().into(),
        labels: e.labels().map(|(span, text)| (span, text.into())).collect(),
        notes: e.notes().map(str::to_string).collect(),
    }
}

/// An error of naga's WGSL front end as bnaga prints it.
pub fn render_parse(e: &naga::front::wgsl::ParseError, src: &str, path: &str) -> String {
    render(&parse_report(e), src, path)
}

/// The error for each file, whose path is cut down to its name. A list of the files with errors follows them.
fn split_report(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut current = None;
    for line in text.lines().take_while(|l| !l.starts_with("Validation failed for ")) {
        if let Some((path, rest)) = line.split_once(".wgsl:") {
            let name = format!("{}.wgsl", path.rsplit(['/', '\\']).next().unwrap());
            current = rest.contains(" error: ").then(|| name.clone());
            if current.is_some() {
                out.insert(name.clone(), format!("{name}:{rest}\n"));
            }
        } else if let Some(name) = &current {
            out.get_mut(name).unwrap().push_str(&format!("{line}\n"));
        }
    }
    out
}

/// `e` as bnaga prints its own errors. Like naga, it leaves out labels that point nowhere.
fn render(e: &Report, src: &str, path: &str) -> String {
    let labels: Vec<_> = e.labels.iter().filter(|(span, _)| span.is_defined()).collect();
    let mut out = path.to_string();
    if let Some((span, _)) = labels.first() {
        let l = span.location(src);
        out += &format!(":{}:{}", l.line_number, l.line_position);
    }
    out += &format!(": error: {}\n", e.message);
    for (span, text) in labels {
        let range = span.to_range().unwrap();
        let from = src[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let to = src[range.start..].find('\n').map_or(src.len(), |i| range.start + i);
        let number = span.location(src).line_number.to_string();
        let gutter = " ".repeat(number.len());
        let blank = " ".repeat(src[from..range.start].chars().count());
        let carets = "^".repeat(src[range.start..range.end.min(to).max(range.start)].chars().count().max(1));
        let line: String = src[from..to].chars().filter(|c| *c != '\r').map(printable).collect();
        out += &format!("{gutter} |\n{number} | {line}\n{}\n", format!("{gutter} | {blank}{carets} {text}").trim_end());
    }
    for note in &e.notes {
        out += &format!("note: {note}\n");
    }
    out
}

fn printable(c: char) -> char {
    match c {
        '\t' => ' ',
        c if c.is_ascii_control() => '?',
        c => c,
    }
}
