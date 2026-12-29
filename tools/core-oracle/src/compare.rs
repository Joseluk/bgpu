//! Compares what the two sides wrote.
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// wgpu records a pre-pass after each pass and submits it immediately before the pass.
/// bgpu omits it when empty. Match both orders, keeping even an empty queue transit buffer.
fn empty_pre_passes(text: &str) -> HashSet<&str> {
    let mut empty = HashMap::new();
    let mut skip = HashSet::new();
    let mut recent = [("", ""); 5];
    for line in text.lines() {
        let Some((id, call)) = line.strip_prefix("  > ").and_then(|s| s.split_once(' ')) else { continue };
        if id == "submit" {
            let list: Vec<_> = call.split(' ').next().unwrap().split(',').collect();
            for pair in list.windows(2) {
                if empty.get(pair[0]) == Some(&pair[1]) { skip.insert(pair[0]); }
            }
        }
        recent.rotate_left(1);
        recent[4] = (id, call);
        let [before, last, (encoder, end), begin, _] = recent;
        if encoder != id || begin != (id, "begin") { continue; }
        // A labeled ray pass also closes its debug group.
        let pass = if last == (id, "pop") { before } else { last };
        if pass.0 != id || !matches!(pass.1, "end_render" | "end_compute" | "end_rays") { continue; }
        if let (Some(c), Some(p)) = (call.strip_prefix("end "), end.strip_prefix("end ")) {
            empty.insert(c, p);
        }
    }
    skip
}

#[test]
fn only_skip_an_empty_pre_pass() {
    let pass = "  > e1 begin\n  > e1 end_render\n  > e1 end c1\n";
    let pre = "  > e1 begin\n  > e1 end c2\n";
    let transit = "  > e2 begin\n  > e2 end c3\n";
    let submit = "  > submit c3,c2,c1 as 1\n";
    let log = format!("{pass}{pre}{transit}{submit}");
    let expected = format!("{pass}{transit}  > submit c3,c1 as 1\n");
    assert_eq!(normal(&log, &empty_pre_passes(&log)), normal(&expected, &HashSet::new()));
    assert!(empty_pre_passes(&log.replace("c2,c1", "c1,c2")).is_empty());
    for work in ["buffers b5:8>8", "textures t1:1>2", "reset q1 0..1", "dispatch [1, 1, 1]"] {
        let busy = log.replace("  > e1 end c2", &format!("  > e1 {work}\n  > e1 end c2"));
        assert!(empty_pre_passes(&busy).is_empty());
    }
}

/// What reaches the back end, in a form in which two sides that do the same write the same.
///
/// - The order of the barriers of one call means nothing to the back end, and each side goes through its resources in
///   its own order.
/// - Only recordings that are submitted count: a mistake can be found before or after something is recorded. They are
///   numbered as they begin, whatever encoder they use, and so are the command buffers they give.
fn normal(text: &str, skip: &HashSet<&str>) -> (Vec<String>, usize) {
    // The recording of each line, which command buffer each recording gave, and which of those were submitted.
    let mut of_line: Vec<Option<usize>> = vec![];
    let mut current: HashMap<&str, usize> = HashMap::new();
    let mut given: Vec<Option<&str>> = vec![];
    let mut submitted: HashSet<&str> = HashSet::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let is_encoder = words.len() > 4 && line.starts_with("  > e");
        if is_encoder && words[4] == "begin" {
            current.insert(words[3], given.len());
            given.push(None);
        }
        let r = if is_encoder { Some(current[words[3]]) } else { None };
        if is_encoder && words[4] == "end" { given[r.unwrap()] = Some(words[5]); }
        if line.starts_with("  > submit") { submitted.extend(words[4].split(',')); }
        of_line.push(r);
    }
    let mut numbers: HashMap<usize, usize> = HashMap::new();
    for (i, c) in given.iter().enumerate() {
        if c.is_some_and(|c| submitted.contains(c) && !skip.contains(c)) { numbers.insert(i, numbers.len() + 1); }
    }
    let number_of = |c: &str| given.iter().position(|g| *g == Some(c)).and_then(|i| numbers.get(&i)).map_or("?".into(), |n| format!("c{n}"));
    let mut out = vec![];
    for (line, r) in text.lines().zip(of_line) {
        let mut words: Vec<String> = line.split(' ').map(String::from).collect();
        if let Some(r) = r {
            let Some(n) = numbers.get(&r) else { continue };
            // A copy of nothing.
            if line.ends_with(' ') { continue; }
            words[3] = format!("e{n}");
            match words[4].as_str() {
                "end" => words[5] = format!("c{n}"),
                "buffers" | "textures" => words[5..].sort(),
                _ => {}
            }
        } else if line.starts_with("  > submit") {
            words[4] = words[4].split(',').filter(|c| !skip.contains(c)).map(number_of).collect::<Vec<_>>().join(",");
        }
        out.push(words.join(" "));
    }
    // The order of resets that follow one another means nothing either.
    let kind = |l: &String| l.split(' ').nth(4).filter(|w| l.starts_with("  > e") && *w == "reset").map(String::from);
    let mut i = 0;
    while i < out.len() {
        let n = out[i..].iter().take_while(|l| kind(l).is_some() && kind(l) == kind(&out[i])).count();
        out[i..i + n].sort();
        i += n.max(1);
    }
    (sort_clears(out), numbers.len())
}

/// Require bgpu to wait for shader reads as well as builds immediately before a BLAS build.
/// Change only the expected barrier. The build itself must still match in full.
fn wait_for_shaders(lines: &mut [String]) {
    for i in 1..lines.len() {
        let Some(encoder) = lines[i - 1].strip_suffix(" structures 1>2") else { continue };
        if !encoder.strip_prefix("  > e").is_some_and(|id| id.parse::<usize>().is_ok()) { continue; }
        let Some(build) = lines[i].strip_prefix(encoder).and_then(|s| s.strip_prefix(" build ")) else { continue };
        // Each descriptor is source>destination:mode:flags:scratch:geometry[:...].
        if build.split(' ').all(|d| {
            let mut fields = d.split(':');
            fields.next().is_some_and(|s| s.starts_with("->a")) && fields.next() == Some("Build")
                && matches!(fields.nth(2), Some("triangles" | "aabbs"))
        }) {
            lines[i - 1] = format!("{encoder} structures 5>2");
        }
    }
}

#[test]
fn only_builds_wait_for_shaders() {
    let barrier = "  > e1 structures 1>2";
    let triangles = "  > e1 build ->a1:Build:0:b1+0:triangles:b2+0*3/12/Float32x3/-/-/1";
    let boxes = "->a2:Build:0:b1+256:aabbs:b3+0*1/24/0";
    let instances = "->a3:Build:0:b1+512:instances:b4+0*1";
    for build in [triangles.to_string(), format!("  > e1 build {boxes}"), format!("{triangles} {boxes}")] {
        let mut lines = [barrier.to_string(), build.clone()];
        wait_for_shaders(&mut lines);
        assert_eq!(lines, ["  > e1 structures 5>2".to_string(), build]);
    }
    for next in [format!("  > e1 build {instances}"), format!("{triangles} {instances}"),
                 triangles.replace("e1 ", "e2 "), triangles.replace("Build", "Update"), "  > e1 end c1".into()] {
        let mut lines = [barrier.to_string(), next];
        wait_for_shaders(&mut lines);
        assert_eq!(lines[0], barrier);
    }
    for usage in ["2>1", "6>3", "1>3", "4>2", "5>2"] {
        let mut lines = [format!("  > e1 structures {usage}"), triangles.to_string()];
        let before = lines.clone();
        wait_for_shaders(&mut lines);
        assert_eq!(lines, before);
    }
}

/// What a recording starts with: buffers that are cleared because nobody wrote them, each after its barrier if it takes
/// one. wgpu goes through them in the order of a hash map, so they are sorted here.
fn sort_clears(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut i = 0;
    while i < lines.len() {
        out.push(lines[i].clone());
        let is_begin = lines[i].starts_with("  > e") && lines[i].ends_with(" begin");
        i += 1;
        if !is_begin { continue; }
        // The buffer of a clear, or of a barrier alone that a clear of it follows.
        let buffer = |l: &str| -> Option<(String, bool)> {
            let w: Vec<&str> = l.split(' ').collect();
            match w.get(4) {
                Some(&"clear") => Some((w[5].into(), false)),
                Some(&"buffers") if w.len() == 6 => Some((w[5].split(':').next()?.into(), true)),
                _ => None,
            }
        };
        let mut blocks: Vec<(String, Vec<String>)> = vec![];
        while let Some((name, is_barrier)) = lines.get(i).and_then(|l| buffer(l)) {
            if is_barrier && lines.get(i + 1).and_then(|l| buffer(l)) != Some((name.clone(), false)) { break; }
            match blocks.last_mut() {
                Some((n, all)) if *n == name && !is_barrier => all.push(lines[i].clone()),
                _ => blocks.push((name, vec![lines[i].clone()])),
            }
            i += 1;
        }
        blocks.sort_by_key(|b| b.0[1..].parse::<u32>().unwrap_or(0));
        for (_, mut all) in blocks {
            // The barrier stays first.
            let first = usize::from(all[0].contains(" buffers "));
            all[first..].sort_by_key(|l| l.rsplit(' ').next().and_then(|r| r.split("..").next()?.parse::<u64>().ok()));
            out.extend(all);
        }
    }
    out
}

/// Of several outputs of a shader that do not fit their targets wgpu names any, by the order of a hash table, and bgpu the
/// first. So the rest of such an error is left out if they name different ones.
fn is_other_output(a: &str, b: &str) -> bool {
    let part = |s: &str| -> Option<(String, String)> {
        let (before, after) = s.split_once("Color state [")?;
        let (target, why) = after.split_once(']')?;
        (why.contains("is incompatible with the shader") || why.contains("because the shader output")).then(|| (before.into(), target.into()))
    };
    matches!((part(a), part(b)), (Some(a), Some(b)) if a.0 == b.0 && a.1 != b.1)
}

/// The part of `s` around the first place where it differs from `t`.
fn around(s: Option<&String>, t: Option<&String>) -> String {
    let Some(s) = s else { return "(nothing)".into() };
    let at = t.map_or(0, |t| s.chars().zip(t.chars()).take_while(|(a, b)| a == b).count());
    let from = at.saturating_sub(60);
    let part: String = s.chars().skip(from).take(300).collect();
    format!("{}{part}", if from > 0 { ".." } else { "" })
}

pub fn all(from: &Path, to: &Path) {
    let (mut files, mut calls, mut errors, mut hal, mut recordings, mut bad, mut other) = (0, 0, 0, 0, 0, 0, 0);
    let mut names: Vec<_> = std::fs::read_dir(from).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "calls")).collect();
    names.sort();
    for name in names {
        let stem = name.file_stem().unwrap().to_str().unwrap();
        let read = |end: &str| std::fs::read_to_string(to.join(format!("{stem}.{end}"))).unwrap_or_default().replace('\r', "");
        let (theirs, ours) = (read("wgpu"), read("bgpu"));
        let (mut a, n) = normal(&theirs, &empty_pre_passes(&theirs));
        wait_for_shaders(&mut a);
        let (mut b, _) = normal(&ours, &HashSet::new());
        recordings += n;
        for (a, b) in a.iter().zip(&mut b) { if is_other_output(a, b) { other += 1; b.clone_from(a); } }
        files += 1;
        calls += a.iter().filter(|l| !l.starts_with(' ')).count();
        errors += a.iter().filter(|l| l.starts_with("  ! ")).count();
        hal += a.iter().filter(|l| l.starts_with("  > ")).count();
        if a.is_empty() || a != b {
            bad += 1;
            if bad <= 15 {
                let at = (0..).find(|&i| i >= a.len() || i >= b.len() || a[i] != b[i]).unwrap();
                let call = a[..at.min(a.len())].iter().rev().chain(a.first()).find(|l| !l.starts_with(' ')).cloned().unwrap_or_default();
                println!("{stem}: differs at line {}, after `{call}`\n  wgpu: {}\n  bgpu: {}", at + 1, around(a.get(at), b.get(at)), around(b.get(at), a.get(at)));
            }
        }
    }
    println!("{files} files, {calls} calls, {errors} errors, {hal} calls to the back end, {recordings} recordings submitted: {bad} files differ");
    if other > 0 { println!("{other} errors name another output that is wrong as well"); }
    if files == 0 || calls == 0 || bad > 0 {
        std::process::exit(1);
    }
}
