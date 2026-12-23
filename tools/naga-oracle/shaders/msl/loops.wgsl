// Loops whose `continuing` needs what the body made: values, results of calls and atomics, names.
struct Pair { a: i32, b: vec3<f32> }
var<workgroup> counter: atomic<u32>;
var<workgroup> shared_: array<atomic<i32>, 4>;
@group(0) @binding(0) var<storage, read_write> data: array<Pair>;
fn next(i: i32) -> Pair { return Pair(i + 1, vec3<f32>(f32(i))); }
@compute @workgroup_size(4)
fn main(@builtin(local_invocation_index) index: u32) {
    var i = 0;
    var total = vec3<f32>();
    loop {
        let named = next(i);
        let n = atomicAdd(&counter, 1u);
        let twice = named.a * named.a + i;
        let named_too = data[i];
        if n > 100u { break; }
        loop {
            let inner = twice + i32(n);
            total += f32(inner);
            continuing {
                i += inner;
                break if inner > 3 || twice == 7;
            }
        }
        if named_too.a == 3 { continue; }
        switch i {
            case 1, 2: { continue; }
            case 3: { break; }
            default: { total *= 2.0; }
        }
        continuing {
            i = named.a + twice;
            let x = named_too.b * named.b;
            total += x;
            atomicStore(&shared_[i], i32(n));
            break if atomicCompareExchangeWeak(&shared_[index], i, twice).exchanged;
        }
    }
    for (var k = 0u; k < arrayLength(&data); k++) {
        while i < 10 { i++; if k == 5u { return; } }
        data[k].b = total;
    }
    switch index {
        case 0u: {}
        case 4u, default: { data[index].a = i; }
    }
}
