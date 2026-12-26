// Blood 0.0.23 exports the module's own memory. Import the same memory in every worker instead.
// Only use this with the allocation-free step in moves. It does not make the runtime thread-safe.
use std::process::{exit, Command};

fn main() {
    let args = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--export-memory");
    let status = Command::new(std::env::var_os("BGPU_WASM_LD").expect("set BGPU_WASM_LD"))
        .args(args)
        .args([
            "--import-memory",
            "--shared-memory",
            "--max-memory=67108864",
            "--extra-features=atomics,bulk-memory",
            "--export=__heap_base",
            "--export=__stack_pointer",
        ])
        .status()
        .expect("could not run wasm-ld");
    exit(status.code().unwrap_or(1));
}
