//! Compares how naga and bnaga read SPIR-V.
//!
//! A file of cases holds, for each one, its options, its length in bytes, and the module. Of the options,
//! bit 0 is `adjust_coordinate_space` and bit 1 `strict_capabilities`. For each case `bnaga-parity spv-in`
//! writes 0 and the packed IR, or 1 and the text of the error, with the length in between. Numbers have 32
//! bits. NAME.names, next to NAME.cases, says what each case is.

use crate::{bytes, constants, first_difference, options, pack, parse, spv, spv_asm, spv_made};
use naga::back::{pipeline_constants::process_overrides, spv as out};
use std::{collections::BTreeMap, fs, panic, path::Path, process::ExitCode};

const ADJUST: u32 = 1;
const STRICT: u32 = 2;

struct Case {
    name: String,
    options: u32,
    module: Vec<u8>,
}

fn write(cases: &[Case], to: &Path) {
    let mut all = Vec::new();
    for c in cases {
        all.extend(c.options.to_le_bytes());
        all.extend((c.module.len() as u32).to_le_bytes());
        all.extend(&c.module);
    }
    fs::write(to, all).expect("writable file");
    let names: Vec<_> = cases.iter().map(|c| c.name.as_str()).collect();
    fs::write(to.with_extension("names"), names.join("\n")).expect("writable file");
    println!("{}: {} modules", to.display(), cases.len());
}

/// Pairs of a number and the bytes whose length follows it.
fn records(all: &[u8]) -> Vec<(u32, &[u8])> {
    let number = |at: usize| u32::from_le_bytes(all[at..at + 4].try_into().unwrap());
    let (mut out, mut at) = (Vec::new(), 0);
    while at < all.len() {
        let len = number(at + 4) as usize;
        out.push((number(at), &all[at + 8..at + 8 + len]));
        at += 8 + len;
    }
    out
}

fn read(from: &Path) -> Vec<Case> {
    let all = fs::read(from).expect("a file of cases");
    let names = fs::read_to_string(from.with_extension("names")).expect("the names of the cases");
    let cases = records(&all).into_iter().zip(names.lines());
    cases.map(|((options, module), name)| Case { name: name.into(), options, module: module.into() }).collect()
}

fn as_bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// `naga-oracle spv-in-cases TESTS_IN DIR`: writes DIR/tests.cases, with naga's own tests of its front
/// end, and DIR/written.cases, with the SPIR-V naga writes for each of its WGSL tests.
pub fn collect(tests: &Path, dir: &Path) -> ExitCode {
    fs::create_dir_all(dir).expect("writable directory");
    let mut cases = Vec::new();
    let own = tests.join("spv");
    for name in options::tests(&own, &["spv", "spvasm"]) {
        let path = own.join(&name);
        let module = if name.ends_with(".spv") {
            fs::read(path).unwrap()
        } else {
            match spv_asm::assemble(&fs::read_to_string(path).unwrap()) {
                Ok(words) => as_bytes(&words),
                Err(e) => panic!("{name}: {e}"),
            }
        };
        let test = u32::from(options::read(&own, &name).spv_in.adjust_coordinate_space) | STRICT;
        for (what, options) in [("own", test), ("adjusted", ADJUST | STRICT), ("loose", 0)] {
            cases.push(Case { name: format!("{name} {what}"), options, module: module.clone() });
        }
    }
    write(&cases, &dir.join("tests.cases"));

    let mut cases = Vec::new();
    panic::set_hook(Box::new(|_| {}));
    let shaders = tests.join("wgsl");
    for name in options::tests(&shaders, &["wgsl"]) {
        let Ok(mut module) = parse(&shaders.join(&name)) else { continue };
        let Ok(info) = options::prepare(&mut module) else { continue };
        let text = fs::read_to_string(shaders.join(&name)).unwrap();
        let test = options::read(&shaders, &name);
        let given = if test.pipeline_constants.is_empty() { constants(&module, false) } else { test.pipeline_constants.clone() };
        let Ok((module, info)) = process_overrides(&module, &info, None, &given) else { continue };
        let shared = naga_test::WriterSharedOptions {
            mesh_output_validation: test.mesh_output_validation,
            task_limits: test.task_limits,
            bounds_checks_policies: test.bounds_check_policies,
        };
        let own = test.spv.to_options(&shared, None);
        let mut add = |what: String, o: &out::Options, entry: Option<&naga::EntryPoint>| {
            let pipeline = entry.map(|e| out::PipelineOptions { shader_stage: e.stage, entry_point: e.name.clone() });
            let made = panic::catch_unwind(panic::AssertUnwindSafe(|| out::write_vec(&module, &info, o, pipeline.as_ref())));
            let Ok(Ok(words)) = made else { return };
            for options in [ADJUST | STRICT, 0] {
                cases.push(Case { name: format!("{name} {what} {options}"), options, module: as_bytes(&words) });
            }
        };
        add("own".into(), &own, None);
        for v in spv::VARIANTS {
            add(v.into(), &spv::variant(v, &own.binding_map, &name, &text), None);
        }
        for (i, entry) in module.entry_points.iter().enumerate() {
            add(format!("own {i}"), &own, Some(entry));
        }
    }
    write(&cases, &dir.join("written.cases"));
    ExitCode::SUCCESS
}

/// Numbers that look random and are the same every time.
pub struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// `naga-oracle spv-in-made OUT COUNT SEED`: writes COUNT random modules.
pub fn make_cases(to: &Path, count: usize, seed: u64) -> ExitCode {
    let mut r = Random(seed);
    let cases: Vec<Case> = (0..count)
        .map(|i| Case { name: format!("made {seed}.{i}"), options: r.below(4) as u32, module: as_bytes(&spv_made::make(&mut r)) })
        .collect();
    write(&cases, to);
    ExitCode::SUCCESS
}

/// Where each instruction starts.
fn starts(words: &[u32]) -> Vec<usize> {
    let (mut out, mut at) = (Vec::new(), 5);
    while at < words.len() {
        out.push(at);
        at += (words[at] >> 16).max(1) as usize;
    }
    out
}

/// Breaks a module in one of several ways, and says how.
fn damage(module: &[u8], r: &mut Random) -> (String, Vec<u8>) {
    let mut w: Vec<u32> = module.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
    let starts = starts(&w);
    if starts.is_empty() {
        return ("nothing".into(), module.to_vec());
    }
    let k = r.below(starts.len());
    let at = starts[k];
    let end = starts.get(k + 1).copied().unwrap_or(w.len());
    // An operand of that instruction, or its first word if it has none.
    let operand = (at + 1 + r.below(end - at - 1)).min(w.len() - 1);
    let how = match r.below(12) {
        0 => {
            let n = r.below(w.len());
            w.truncate(n);
            format!("cut to {n} words")
        }
        1 => {
            let n = r.below(module.len());
            return (format!("cut to {n} bytes"), module[..n].to_vec());
        }
        2 => {
            let i = r.below(w.len());
            w[i] = r.next() as u32;
            format!("word {i} random")
        }
        3 => {
            let (i, bit) = (r.below(w.len()), r.below(32));
            w[i] ^= 1 << bit;
            format!("bit {bit} of word {i} flipped")
        }
        4 | 5 => {
            w[operand] = r.below(w[3].min(1 << 16) as usize + 1) as u32;
            format!("operand {operand} another id")
        }
        6 => {
            w[operand] = r.below(5) as u32;
            format!("operand {operand} small")
        }
        7 => {
            let op = if r.below(2) == 0 { r.below(0x1_0000) } else { r.below(450) };
            w[at] = w[at] & 0xFFFF_0000 | op as u32;
            format!("opcode {op} at {at}")
        }
        8 => {
            w.drain(at..end.min(w.len()));
            format!("no instruction at {at}")
        }
        9 => {
            let copy = w[at..end.min(w.len())].to_vec();
            let to = starts[r.below(starts.len())];
            w.splice(to..to, copy);
            format!("instruction at {at} again at {to}")
        }
        10 => {
            let n = r.below(8) as u32;
            w[at] = w[at] & 0xFFFF | n << 16;
            format!("length {n} at {at}")
        }
        _ => {
            // An opcode, or the operands, of another instruction of the same length.
            let same: Vec<usize> = starts.iter().copied().filter(|s| w[*s] >> 16 == w[at] >> 16 && s + end - at <= w.len()).collect();
            let from = same[r.below(same.len())];
            if r.below(2) == 0 { w[at] = w[from] } else { w.copy_within(from + 1..from + end - at, at + 1) }
            format!("instruction at {at} mixed with {from}")
        }
    };
    (how, as_bytes(&w))
}

/// `naga-oracle spv-in-broken CASES OUT ROUNDS SEED`: writes ROUNDS broken versions of each case.
pub fn break_cases(from: &Path, to: &Path, rounds: usize, seed: u64) -> ExitCode {
    let mut r = Random(seed);
    let mut cases = Vec::new();
    for c in read(from) {
        for _ in 0..rounds {
            let (mut how, mut module) = damage(&c.module, &mut r);
            // Some are broken twice.
            if r.below(4) == 0 {
                let (more, twice) = damage(&module, &mut r);
                how = format!("{how}, {more}");
                module = twice;
            }
            cases.push(Case { name: format!("{}: {how}", c.name), options: c.options, module });
        }
    }
    write(&cases, to);
    ExitCode::SUCCESS
}

#[derive(Default)]
struct Tally {
    same: usize,
    errors: BTreeMap<String, usize>,
    panics: BTreeMap<String, usize>,
    different: usize,
}

thread_local! {
    static PANICKED_AT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// What naga makes of a case: the IR, an error, or a panic.
fn naga_reads(c: &Case) -> Result<Result<naga::Module, String>, String> {
    let options = options_of(c);
    panic::catch_unwind(|| naga::front::spv::parse_u8_slice(&c.module, &options).map_err(|e| e.to_string())).map_err(|e| {
        let text = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
        format!("{} {}", PANICKED_AT.take(), text.unwrap_or_default().lines().next().unwrap_or_default())
    })
}

fn options_of(c: &Case) -> naga::front::spv::Options {
    naga::front::spv::Options {
        adjust_coordinate_space: c.options & ADJUST != 0,
        strict_capabilities: c.options & STRICT != 0,
        block_ctx_dump_prefix: None,
    }
}

/// `naga-oracle spv-in-bench ROUNDS CASES`: times naga as `bnaga-bench spv-in` does bnaga.
pub fn time(rounds: usize, cases: &Path) -> ExitCode {
    let (mut total, mut modules, mut bytes) = (0, 0, 0);
    for c in read(cases) {
        let options = options_of(&c);
        let mut best = u128::MAX;
        let accepted = (0..rounds).all(|_| {
            let t = std::time::Instant::now();
            let made = std::hint::black_box(naga::front::spv::parse_u8_slice(std::hint::black_box(&c.module), &options));
            best = best.min(t.elapsed().as_nanos());
            made.is_ok()
        });
        if accepted {
            total += best;
            modules += 1;
            bytes += c.module.len();
        }
    }
    println!("{modules} modules, {bytes} bytes: {} us", total / 1000);
    ExitCode::from(u8::from(modules == 0))
}

/// `naga-oracle spv-in CASES RESULTS`: requires what `bnaga-parity spv-in` made of each case to be what
/// naga makes of it. Where naga panics, bnaga must fail with an error of its own.
pub fn compare(cases: &Path, results: &Path) -> ExitCode {
    let (cases, results) = (read(cases), fs::read(results).expect("bnaga's results"));
    let results = records(&results);
    if results.len() != cases.len() {
        println!("bnaga read {} of {} modules", results.len(), cases.len());
        return ExitCode::FAILURE;
    }
    panic::set_hook(Box::new(|p| {
        let at = p.location().map_or(String::new(), |l| format!("{}:{}", l.file().rsplit(['/', '\\']).next().unwrap(), l.line()));
        PANICKED_AT.with_borrow_mut(|last| *last = at);
    }));
    let mut tally = Tally::default();
    // Some broken modules nest deeper than the main thread has room for.
    std::thread::scope(|s| {
        let work = || {
            for (c, (tag, ours)) in cases.iter().zip(&results) {
                let ours = if *tag == 0 { Ok(*ours) } else { Err(String::from_utf8_lossy(ours)) };
                if let Some(problem) = tally.add(naga_reads(c), ours) {
                    tally.different += 1;
                    println!("{}: {problem}", c.name);
                }
            }
        };
        std::thread::Builder::new().stack_size(1 << 30).spawn_scoped(s, work).unwrap().join().unwrap();
    });
    for (kind, counts) in [("error", &tally.errors), ("panic", &tally.panics)] {
        for (text, n) in counts {
            println!("  {n:6} {kind}: {text}");
        }
    }
    println!(
        "{} identical, {} the same error, {} different, {} where naga panics and bnaga fails",
        tally.same,
        tally.errors.values().sum::<usize>(),
        tally.different,
        tally.panics.values().sum::<usize>()
    );
    ExitCode::from(u8::from(tally.different > 0 || tally.same + tally.errors.len() == 0))
}

impl Tally {
    fn add(&mut self, theirs: Result<Result<naga::Module, String>, String>, ours: Result<&[u8], std::borrow::Cow<str>>) -> Option<String> {
        // The kind of an error, without what it is about.
        let kind = |text: &str| text.split(|c: char| c.is_ascii_digit() || "%{[(".contains(c)).next().unwrap().trim().to_owned();
        match (theirs, ours) {
            (Ok(Ok(theirs)), Ok(ours)) => match pack::unpack::<naga::Module>(ours) {
                Err(e) => return Some(format!("unreadable: {e}")),
                Ok(ours) if bytes(&theirs) != bytes(&ours) => return Some(first_difference(&theirs, &ours)),
                Ok(_) => self.same += 1,
            },
            (Ok(Err(a)), Err(b)) if a == b => *self.errors.entry(kind(&a)).or_default() += 1,
            (Ok(Err(a)), Err(b)) => return Some(format!("naga fails with `{a}`, bnaga with `{b}`")),
            (Ok(Ok(_)), Err(b)) => return Some(format!("only bnaga fails: {b}")),
            (Ok(Err(a)), Ok(_)) => return Some(format!("only naga fails: {a}")),
            (Err(p), Err(b)) if b.starts_with("malformed module") => *self.panics.entry(p).or_default() += 1,
            (Err(p), Err(b)) => return Some(format!("naga panics with `{p}`, bnaga fails with `{b}`")),
            (Err(p), Ok(_)) => return Some(format!("naga panics with `{p}`, bnaga does not fail")),
        }
        None
    }
}
