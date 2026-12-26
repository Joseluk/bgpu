# Blood on Web Workers

Run `sh tools/web-threads/run.sh` from the repository root. You need Blood 0.0.23, a Clang that targets wasm32,
wasm-ld, rustc, Node and Chrome. Set `BLOOD_CC`, `BLOOD_WASM_LD` and `CHROME` to the programs if needed.
On Windows use Git Bash. The script builds in `target/web-threads` and starts Chrome on a local server with the
COOP and COEP headers that allow the page to share memory.

The page splits a million entities between 1, 2, 4 and 8 workers. Each runs the same Blood function over its own
slice of positions and velocities, four floats each per entity. The first measurement waits for all workers after
each 16 ms simulation step. The second lets each worker do all 120 steps before reporting back. This only works
because the entities move independently. Times are the median of three runs and include messages to and from
the workers. They exclude startup, initialization and checks.

The page checks the first bounce in JavaScript and compares every bit of both arrays with the first single-worker
run after each trial. A difference, worker error or timeout makes the script exit with an error.

The default run only needs the CPU. The Rust helper passes wasm-ld the flags needed to import shared memory and
give each worker its own stack. Only the allocation-free Blood function in this directory runs concurrently.
Each instance of the Blood runtime still uses one thread.

## Send the positions to bgpu

Run `sh tools/web-threads/run.sh gpu` in a browser with WebGPU and WebAssembly JSPI. After all workers finish,
the page runs [a separate Blood module](../../pkg/bgpu-workers-web/) on its main thread. A JavaScript import copies
the four floats per entity from shared memory into the module's private memory. bgpu uploads those 16,000,000
bytes and runs a compute shader that counts entities whose x, y and z coordinates are all in [−50, 50]. The page
checks the four-byte result against a CPU count on every submission. Each group of 64 lanes
adds its subtotal once to the global counter. All lanes participate in the barrier, even in a partial group.

The GPU test reports elapsed time from the start of the memory copy through upload, compute and readback.
It also reports the copy alone. Both times are medians over five submissions after one warm-up, separate from
the CPU simulation. Device and pipeline creation and the reference count are outside the timed interval.
The benchmark waits for each result before starting the next transfer. It measures round-trip latency.
The browser starts reading the result as soon as the copy has been submitted, while bgpu waits for the queue.
