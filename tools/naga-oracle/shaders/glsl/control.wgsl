// Switches that are loops, and `continue` through them.
@group(0) @binding(0) var<storage, read_write> out: array<i32>;
fn pick(x: i32) -> i32 {
    switch x { case 1, 2, default { return 1; } }
}
fn many(x: u32, y: i32) -> i32 {
    var r = 0;
    switch x { case 1u: { r = 1; } case 2u, 3u: { return 2; } case 4u: {} default: { r = 3; } case 5u, 7u: { r = 4; } }
    switch y { case -1: { r = 1; } default: {} }
    switch y { default: { r += 1; } }
    return r;
}
fn loops(n: i32) -> i32 {
    var r = 0;
    for (var i = 0; i < n; i++) {
        switch i { default: { if (i == 3) { continue; } switch r { default: { if (r > 9) { continue; } r++; } } } }
        while r < 20 {
            r += 2;
            switch r { case 4: { continue; } case 6: { break; } default: { switch n { default: { continue; } } } }
        }
    }
    loop { r++; continuing { r *= 2; break if r > 100; } }
    loop { if (r > 200) { break; } continuing { switch r { default: { r += 3; } } } }
    loop { r++; if (r > 300) { break; } }
    loop { let should_continue = r; let loop_init = r + should_continue; if (loop_init > 400) { break; } else { r += loop_init; } continuing { break if r > 7; } }
    { let x = r; { let x = x + 1; r = x; } }
    if (r > 1) {} else { r = 3; }
    if (r > 1) { r = 3; } else if (r > 0) { r = 4; } else {}
    return r;
}
@compute @workgroup_size(1) fn main() { out[0] = pick(out[1]) + many(u32(out[2]), out[3]) + loops(out[4]); if (out[0] > 1) { return; } out[0] = 1; }
