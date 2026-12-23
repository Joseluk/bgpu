//! `naga-oracle bin SHADERS WRITTEN`: requires what `bnaga-parity bin` wrote for each `.wgsl`,
//! WRITTEN/NAME.wgsl.bin, to be the module naga makes of it, doc comments and all, encoded as its command line
//! encodes a `.bin`; and NAME.wgsl.again.bin, what bnaga read back and wrote again, to be the same.

use naga::front::wgsl;
use std::{fs, path::Path, process::ExitCode};

pub fn compare(shaders: &Path, written: &Path) -> ExitCode {
    let (mut same, mut bad) = (0, 0);
    for name in crate::shaders(shaders) {
        let source = fs::read_to_string(shaders.join(&name)).expect("a shader");
        let options = wgsl::Options { parse_doc_comments: true, ..wgsl::Options::new() };
        let Ok(module) = wgsl::Frontend::new_with_options(options).parse(&source) else { continue };
        let theirs = bincode::serde::encode_to_vec(&module, bincode::config::standard()).expect("an encodable module");
        for extension in ["bin", "again.bin"] {
            let ours = fs::read(written.join(format!("{name}.{extension}"))).unwrap_or_default();
            if theirs == ours {
                same += 1;
            } else {
                bad += 1;
                let at = theirs.iter().zip(&ours).position(|(a, b)| a != b).unwrap_or(theirs.len().min(ours.len()));
                println!("{name}.{extension}: differs at byte {at} ({} and {} bytes)", theirs.len(), ours.len());
            }
        }
    }
    println!("{same} identical, {bad} different");
    ExitCode::from(u8::from(bad > 0 || same == 0))
}
