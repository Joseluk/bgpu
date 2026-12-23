// Loops and switches inside each other, with names that hide others.
@group(0) @binding(0) var<storage, read_write> out: array<i32>;
fn pick(a: i32, u: u32) -> i32 {
    switch a { case 1, 2, default: { return 3; } }
}
fn nested(n: i32) -> i32 {
    var total = 0;
    for (var i = 0; i < n; i++) {
        switch i {
            case 0, 5: { continue; }
            case 1: { switch total { case 3: { continue; } case 4, 6: { total += 1; } default: { break; } } }
            case 2: { loop { if total > 3 { break; } total++; continuing { total += 2; break if total == 9; } } }
            case 3, default: { while total < 5 { total++; if total == 4 { continue; } } }
        }
        let total = i * 2;
        if total > 3 { let total = 5; out[0] = total; } else if total < -5 { return total; } else {}
    }
    switch u32(n) { case 4294967295u: { total = 1; } case 7u: {} default: { discard_all(); } }
    { let n = n + 1; out[1] = n; }
    return total;
}
fn discard_all() { out[2] = -2147483648; }
@compute @workgroup_size(1) fn main() { out[3] = nested(out[4]) + pick(1, 2u); loop { break; } loop { return; } }
