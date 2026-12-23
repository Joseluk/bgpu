//! Compares the traces that `core-oracle trace` and `bgpu-core-parity trace` wrote of the same files. They have to be the same
//! text, but for the numbers of the ids, and have the same data. There are some differences that do not count:
//!
//! - The order in which things go, as each side lets go of them in its own order. Only how many go is compared.
//! - Whether the buffer inside an external texture, writes of nothing, and what goes with a lost device are told.
//! - Whether a buffer is destroyed before or after what was written to it while it was mapped.
//! - Which bits those without a name are.
//! - The order of the constants of a pipeline, which wgpu has in a hash map: it is another each time.
//! - What a shader in GLSL or SPIR-V is in the file: bgpu writes it as WGSL if it can.
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub fn all(wgpu: &Path, bgpu: &Path) {
    let (mut traces, mut actions, mut differ) = (0, 0, 0);
    for dir in folders(wgpu) {
        let name = dir.strip_prefix(wgpu).unwrap().display().to_string();
        traces += 1;
        match compare(&dir, &bgpu.join(dir.strip_prefix(wgpu).unwrap())) {
            Ok(n) => actions += n,
            Err(why) => { differ += 1; println!("{name}: {why}"); }
        }
    }
    println!("{traces} traces, {actions} actions: {differ} differ");
    if differ > 0 || traces == 0 { std::process::exit(1); }
}

/// The folders with a trace, two levels down.
fn folders(from: &Path) -> Vec<std::path::PathBuf> {
    let under = |p: &Path| -> Vec<_> { std::fs::read_dir(p).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect() };
    let mut out: Vec<_> = under(from).iter().flat_map(|p| under(p)).filter(|p| p.join("trace.ron").exists()).collect();
    out.sort();
    out
}

/// The lines of a trace, with the constants of each pipeline in order.
fn in_order(text: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = text.lines().collect();
    let mut from = None;
    for i in 0..lines.len() {
        if lines[i].ends_with(" constants: {") { from = Some(i + 1); }
        if lines[i].trim() == "}," { if let Some(at) = from.take() { lines[at..i].sort(); } }
    }
    lines
}

/// The actions, each with its lines.
fn read(dir: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(dir.join("trace.ron")).map_err(|_| "there is no trace".to_string())?.replace("\r\n", "\n");
    let inside = text.strip_prefix("[\n").and_then(|t| t.strip_suffix(']')).ok_or("the trace has no end")?;
    let mut out: Vec<String> = vec![];
    let mut one = String::new();
    for line in in_order(inside) {
        one += line;
        one.push('\n');
        // An action ends on a line that is not indented.
        if !line.starts_with(' ') && line.ends_with(',') { out.push(std::mem::take(&mut one)); }
    }
    Ok(out)
}

/// The text without its numbers of ids, of files and of bits without a name, and the ids and the files.
fn split(action: &str) -> (String, Vec<&str>, Vec<&str>) {
    let (mut text, mut ids, mut files) = (String::new(), vec![], vec![]);
    let mut rest = action;
    loop {
        let next = ["PointerId(", "File(\"data", "\"0x"].iter().filter_map(|m| rest.find(m).map(|at| (at, *m))).min();
        let Some((at, mark)) = next else { break };
        let from = at + mark.len();
        let len = rest[from..].find(|c: char| !c.is_ascii_hexdigit() && c != '?').unwrap();
        text += &rest[..from];
        match mark {
            "PointerId(" => ids.push(&rest[from..from + len]),
            "\"0x" => (),
            _ => files.push(&rest[at + 6..from + rest[from..].find('"').unwrap()]),
        }
        rest = &rest[from + len..];
    }
    (text + rest, ids, files)
}

fn head(action: &str) -> &str { action.split('(').next().unwrap() }
fn first_id(action: &str) -> &str { split(action).1.first().copied().unwrap_or("") }
fn makes(action: &str) -> bool { action.starts_with("Create") || action.starts_with("Get") }

/// Gives each thing that wgpu made a number of its own: its ids are addresses, which are used again. `?` is for what nobody
/// said was made.
fn number(all: Vec<String>) -> Vec<String> {
    let mut names: HashMap<String, usize> = HashMap::new();
    let mut made = 0;
    all.into_iter().map(|a| {
        if makes(&a) { made += 1; names.insert(first_id(&a).to_string(), made); }
        let mut parts = a.split("PointerId(");
        let mut out = parts.next().unwrap().to_string();
        for p in parts {
            let (id, rest) = p.split_once(')').unwrap();
            out += &format!("PointerId({}){rest}", names.get(id).map_or("?".into(), |n| n.to_string()));
        }
        if a.starts_with("Drop") { names.remove(first_id(&a)); }
        out
    }).collect()
}

/// What counts, and how many there are of each kind that goes.
fn tidy(all: Vec<String>) -> (Vec<String>, BTreeMap<String, usize>) {
    let buffers: HashSet<String> = all.iter().filter(|a| a.starts_with("CreateBuffer(")).map(|a| first_id(a).to_string()).collect();
    let mut gone = BTreeMap::new();
    let mut out: Vec<String> = vec![];
    for a in all {
        if a.starts_with("Drop") { *gone.entry(head(&a).to_string()).or_default() += 1; continue; }
        let of_buffer = a.starts_with("WriteBuffer(") || a.starts_with("DestroyBuffer(");
        if of_buffer && !buffers.contains(first_id(&a)) || a.contains("\n    size: 0,\n    queued: false") { continue; }
        // The write comes first.
        if a.starts_with("WriteBuffer(") && out.last().is_some_and(|b| b.starts_with("DestroyBuffer(") && first_id(b) == first_id(&a)) { out.insert(out.len() - 1, a); } else { out.push(a); }
    }
    (out, gone)
}

/// The number of actions, or the first difference.
fn compare(wgpu: &Path, bgpu: &Path) -> Result<usize, String> {
    let (theirs, their_gone) = tidy(number(read(wgpu)?));
    let (ours, our_gone) = tidy(read(bgpu)?);
    let mut names: HashMap<String, String> = HashMap::new();
    for i in 0..theirs.len().max(ours.len()) {
        let (Some(x), Some(y)) = (theirs.get(i), ours.get(i)) else {
            if theirs[i.min(theirs.len())..].iter().all(|a| a.starts_with("Destroy")) && ours.len() <= i { break; }
            return Err(format!("wgpu has {} actions, and bgpu {}", theirs.len(), ours.len()));
        };
        let (their_text, their_ids, their_files) = split(x);
        let (our_text, our_ids, our_files) = split(y);
        let is_translated = x.starts_with("CreateShaderModule(") && !x.contains(".wgsl\")") && y.contains(".wgsl\")");
        if their_text != our_text && !(is_translated && their_text.replace(".glsl\")", ".wgsl\")").replace(".spv\")", ".wgsl\")") == our_text) {
            let at = their_text.lines().zip(our_text.lines()).position(|(a, b)| a != b).unwrap_or(0);
            return Err(format!("action {i}, {}: line {at}\n  wgpu: {}\n  bgpu: {}", head(x), x.lines().nth(at).unwrap_or("").trim(), y.lines().nth(at).unwrap_or("").trim()));
        }
        for (k, (a, b)) in their_ids.iter().zip(&our_ids).enumerate() {
            if *a != "?" && names.entry(a.to_string()).or_insert_with(|| b.to_string()) != b {
                return Err(format!("action {i}, {}: id {k} is something else", head(x)));
            }
        }
        for (a, b) in their_files.iter().zip(&our_files) {
            // The file may have all of a staging buffer, which can be longer than the write.
            let (a, b) = (std::fs::read(wgpu.join(a)).unwrap(), std::fs::read(bgpu.join(b)).unwrap_or_default());
            if !is_translated && (a.len() < b.len() || a[..b.len()] != b[..] || !x.starts_with("WriteBuffer") && a.len() != b.len()) { return Err(format!("action {i}, {}: other data", head(x))); }
        }
    }
    if their_gone != our_gone { return Err(format!("what goes: wgpu {their_gone:?}, bgpu {our_gone:?}")); }
    Ok(theirs.len())
}
