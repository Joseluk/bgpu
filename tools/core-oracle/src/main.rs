//! Makes the calls that files list on wgpu-core, over wgpu's back end that does nothing, and writes down what they answer.
//!
//!     core-oracle run IN_DIR OUT_DIR      writes OUT_DIR/x.wgpu for each IN_DIR/x.calls
//!     core-oracle compare IN_DIR OUT_DIR  compares it with OUT_DIR/x.bgpu, which bgpu-core-parity writes
//!     core-oracle bench                   times it
//!
//! `run.rs` says what a file can hold.
mod args;
mod bench;
mod compare;
mod run;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match words[..] {
        ["run", from, to] => run::all(from.as_ref(), to.as_ref()),
        ["compare", from, to] => compare::all(from.as_ref(), to.as_ref()),
        ["bench"] => bench::all(),
        _ => {
            eprintln!("usage: core-oracle run|compare IN_DIR OUT_DIR, or core-oracle bench");
            std::process::exit(2);
        }
    }
}
