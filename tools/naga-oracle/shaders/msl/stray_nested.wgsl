// A pointer that may be out of bounds in a nested block. naga panics when it has to check it.
fn take(p: ptr<function, i32>) { *p = 1; }
@group(0) @binding(0) var<storage, read_write> i: i32;
@compute @workgroup_size(1)
fn main() {
    var a: array<i32, 4>;
    if i > 0 { take(&a[i]); }
    a[i] = a[i + 1];
}
