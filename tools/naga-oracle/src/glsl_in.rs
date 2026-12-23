//! Compares what `bnaga-parity glsl-in` made of GLSL shaders with what naga's GLSL front end makes.
//!
//! LIST holds one shader per line: `ID<TAB>STAGE<TAB>PATH`, then a `<TAB>NAME=VALUE` per macro. OUT
//! holds bnaga's `ID.ir`, the packed module, or `ID.err`, one `START..END MESSAGE` line per error.

use std::{fs, panic, path::Path, process::ExitCode};

use naga::{front::glsl, ShaderStage};

pub fn compare(list: &Path, out: &Path) -> ExitCode {
    let (mut modules, mut errors, mut shuffled, mut bad, mut panics) = (0, 0, 0, 0, 0);
    let list = fs::read_to_string(list).expect("readable list");
    panic::set_hook(Box::new(|_| {}));
    for line in list.lines() {
        let mut fields = line.split('\t');
        let id = fields.next().expect("an id");
        let stage = match fields.next().expect("a stage") {
            "vert" => ShaderStage::Vertex,
            "frag" => ShaderStage::Fragment,
            "comp" => ShaderStage::Compute,
            other => panic!("unknown stage {other}"),
        };
        let path = fields.next().expect("a path");
        let mut options = glsl::Options::from(stage);
        for define in fields {
            let (name, value) = define.split_once('=').expect("NAME=VALUE");
            options.defines.insert(name.into(), value.into());
        }
        let ir = fs::read(out.join(format!("{id}.ir"))).ok();
        let err = fs::read_to_string(out.join(format!("{id}.err"))).ok();
        let source = fs::read_to_string(path).expect("readable shader");
        let parsed = panic::catch_unwind(|| glsl::Frontend::default().parse(&options, &source));
        let problem = match parsed {
            Err(_) if ir.is_some() || err.is_some() => {
                panics += 1;
                continue;
            }
            Err(_) => Some("naga panics and bnaga wrote nothing".to_string()),
            Ok(Ok(theirs)) => match (ir, err) {
                (Some(ours), _) => match crate::pack::unpack::<naga::Module>(&ours) {
                    Ok(ours) if crate::bytes(&ours) == crate::bytes(&theirs) => {
                        modules += 1;
                        continue;
                    }
                    Ok(ours) => Some(crate::first_difference(&theirs, &ours)),
                    Err(e) => Some(format!("unreadable: {e}")),
                },
                (None, Some(e)) => Some(format!("only bnaga refuses it:\n{e}")),
                (None, None) => Some("bnaga wrote nothing".into()),
            },
            Ok(Err(theirs)) => {
                let theirs: String = theirs
                    .errors
                    .iter()
                    .map(|e| {
                        let range = e.meta.to_range().unwrap_or(0..0);
                        let message = e.kind.to_string().replace('\n', "\\n");
                        format!("{}..{} {message}\n", range.start, range.end)
                    })
                    .collect();
                if err.as_deref() == Some(theirs.as_str()) {
                    errors += 1;
                    continue;
                }
                // naga takes unused qualifiers out of a `HashMap`, so their order changes from run to run.
                if err.as_deref().is_some_and(|ours| reordered(&theirs, ours)) {
                    shuffled += 1;
                    continue;
                }
                let ours = err.unwrap_or_else(|| "accepted, or wrote nothing".into());
                Some(format!("errors differ\n--- naga\n{theirs}--- bnaga\n{ours}"))
            }
        };
        if let Some(p) = problem {
            bad += 1;
            println!("{id} ({path}): {p}");
        }
    }
    println!("{modules} modules identical, {errors} error lists identical, {shuffled} with unused qualifiers in another order, {bad} different, {panics} naga panics");
    ExitCode::from(u8::from(bad > 0 || modules + errors == 0))
}

/// Whether two error lists differ only in the order of their "Unexpected qualifier" lines.
fn reordered(a: &str, b: &str) -> bool {
    let sorted = |text: &str| {
        let mut lines: Vec<String> = text.lines().map(String::from).collect();
        let at: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].ends_with(" Unexpected qualifier")).collect();
        let mut unused: Vec<String> = at.iter().map(|&i| lines[i].clone()).collect();
        unused.sort();
        for (i, line) in at.into_iter().zip(unused) {
            lines[i] = line;
        }
        lines
    };
    sorted(a) == sorted(b)
}
