//! `naga-oracle dot SHADERS WRITTEN`: requires the graphs `bnaga-parity dot` wrote for each `.wgsl`,
//! WRITTEN/NAME.wgsl.dot and NAME.wgsl.cfg.dot, to be naga's. A shader that naga's writer gives no graph
//! of is only counted.

use naga::back::dot::{write, Options};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::{fs, panic, path::Path, process::ExitCode};

pub fn compare(shaders: &Path, written: &Path) -> ExitCode {
    let (mut same, mut bad, mut without) = (0, 0, 0);
    panic::set_hook(Box::new(|_| {}));
    for name in crate::shaders(shaders) {
        let Ok(module) = crate::parse(&shaders.join(&name)) else { continue };
        let info = Validator::new(ValidationFlags::all(), Capabilities::all()).validate(&module).ok();
        for (cfg_only, extension) in [(false, "dot"), (true, "cfg.dot")] {
            let theirs = panic::catch_unwind(panic::AssertUnwindSafe(|| write(&module, info.as_ref(), Options { cfg_only }).unwrap()));
            let ours = fs::read_to_string(written.join(format!("{name}.{extension}")));
            match (theirs, ours) {
                (Err(_), _) => without += 1,
                (Ok(a), Ok(b)) if a == b => same += 1,
                (Ok(a), b) => {
                    bad += 1;
                    let line = b.ok().and_then(|b| a.lines().zip(b.lines()).position(|(x, y)| x != y));
                    println!("{name}.{extension}: differs at line {line:?}");
                }
            }
        }
    }
    println!("{same} identical, {bad} different, {without} without a graph from naga");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}
