//! Makes the calls that files list on wgpu-core, over wgpu's back end that does nothing, and writes down what they answer.
//!
//!     core-oracle run IN_DIR OUT_DIR      writes OUT_DIR/x.wgpu for each IN_DIR/x.calls
//!     core-oracle run-made IN_DIR OUT_DIR the same for files that `make` made: it leaves out those that wgpu cannot take
//!     core-oracle compare IN_DIR OUT_DIR  compares it with OUT_DIR/x.bgpu, which bgpu-core-parity writes
//!     core-oracle trace IN_DIR OUT_DIR    has wgpu write a trace of each device in OUT_DIR/x/N (needs the feature `trace`)
//!     core-oracle compare-traces WGPU_DIR BGPU_DIR    compares them with those of `bgpu-core-parity trace`
//!     core-oracle make pipelines OUT_DIR SEED FILES   writes files of random calls
//!     core-oracle make core|resources|pipelines|render|rays DIR SEED N    makes N files
//!     core-oracle bench [render|rays|threads]           times it
//!
//! `run.rs` says what a file can hold.
mod args;
mod bench;
mod compare;
mod make;
mod make_core;
mod make_resources;
mod run;
mod traces;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match words[..] {
        ["run", from, to] => run::all(from.as_ref(), to.as_ref(), false),
        ["run-made", from, to] => run::all(from.as_ref(), to.as_ref(), true),
        ["answer", from, to] => run::answer(from.as_ref(), to.as_ref(), false),
        ["answer-made", from, to] => run::answer(from.as_ref(), to.as_ref(), true),
        #[cfg(feature = "trace")]
        ["trace", from, to] => run::trace(from.as_ref(), to.as_ref()),
        ["compare-traces", wgpu, bgpu] => traces::all(wgpu.as_ref(), bgpu.as_ref()),
        ["compare", from, to] => compare::all(from.as_ref(), to.as_ref()),
        ["make", "core", to, seed, files] => make_core::all(to.as_ref(), seed.parse().unwrap(), files.parse().unwrap()),
        ["make", "resources", to, seed, files] => make_resources::all(to.as_ref(), seed.parse().unwrap(), files.parse().unwrap()),
        ["make", what, to, seed, files] => make::all(what, to.as_ref(), args::number(seed), args::number(files)),
        ["bench"] => bench::all(),
        ["bench", "render"] => bench::render::render(false),
        ["bench", "threads"] => bench::render::render(true),
        ["bench", "rays"] => bench::rays::rays(),
        _ => {
            eprintln!("usage: core-oracle run|run-made|compare IN_DIR OUT_DIR\n       core-oracle make core|resources|pipelines|render|rays DIR SEED N\n       core-oracle bench [render|rays|threads]");
            std::process::exit(2);
        }
    }
}
