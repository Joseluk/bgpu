//! Compares what the two sides wrote.
use std::path::Path;

/// Lines that say the back end did something are only right if every barrier of one call is there; their order within
/// the call means nothing to it, and each side goes through its resources in its own order.
fn normal(line: &str) -> String {
    let words: Vec<&str> = line.split(' ').collect();
    if words.len() < 4 || !line.starts_with("  ") || !(words[3] == "buffers" || words[3] == "textures") {
        return line.into();
    }
    let mut list = words[4..].to_vec();
    list.sort();
    format!("{} {}", words[..4].join(" "), list.join(" "))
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
    let (mut files, mut calls, mut errors, mut hal, mut bad) = (0, 0, 0, 0, 0);
    let mut names: Vec<_> = std::fs::read_dir(from).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "calls")).collect();
    names.sort();
    for name in names {
        let stem = name.file_stem().unwrap().to_str().unwrap();
        let read = |end: &str| std::fs::read_to_string(to.join(format!("{stem}.{end}"))).unwrap_or_default().replace('\r', "");
        let (theirs, ours) = (read("wgpu"), read("bgpu"));
        let a: Vec<String> = theirs.lines().map(normal).collect();
        let b: Vec<String> = ours.lines().map(normal).collect();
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
    println!("{files} files, {calls} calls, {errors} errors, {hal} calls to the back end: {bad} files differ");
    if files == 0 || calls == 0 || bad > 0 {
        std::process::exit(1);
    }
}
