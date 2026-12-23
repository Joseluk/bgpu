"""Checks the bindings against the `windows` crate as Rust compiles it.

`items` writes the list of types, constants, interfaces and methods that the Rust program in `layout/` prints. `check`
compares what it printed with the Blood text in `pkg/bgpu-d3d12/gen`, and writes a Blood program that measures what Blood
makes of it: it changes one field at a time and looks which bytes of the struct changed, and it calls every method on an
object whose table is full of functions that say which one they are.
"""

import re
import struct

from blood import SCALARS as WIDTHS
from blood import field, ident, snake

# A value with no zero byte for each scalar.
PATTERN = {
    "u8": "0x7f", "i8": "0x7f", "u16": "0x7f7f", "i16": "0x7f7f", "u32": "0x7f7f_7f7f", "i32": "0x7f7f_7f7f",
    "f32": "std.f32.from_bits(0x3f3f_3f3f)", "u64": "0x7f7f_7f7f_7f7f_7f7f", "i64": "0x7f7f_7f7f_7f7f_7f7f",
    "f64": "std.f64.from_bits(0x3f3f_3f3f_3f3f_3f3f)",
}


def path(win, name):
    module = win.modules[name]
    return f"windows_numerics::{name}" if module == "numerics" else f"windows::Win32::{module.replace('/', '::')}::{name}"


def raw(name):
    return f"r#{name}" if name == "type" else name


def tables(win, wanted):
    return [n for n in sorted(wanted.types & set(win.interfaces)) if "table" in win.interfaces[n]]


def items(win, wanted, file):
    lines = [f"    layout!({n} {path(win, n)}, {' '.join(raw(f) for f, _ in win.structs[n])});" for n in sorted(wanted.types & set(win.structs))]
    for n in sorted(wanted.constants):
        ty = win.constants[n][0]
        inner = win.newtypes.get(ty, ("name", ty))
        kind = "string" if ty in ("PCWSTR", "PCSTR") else "guid" if ty == "GUID" else "float" if ty in ("f32", "f64") else "pointer" if inner[0] == "ptr" else "newtype" if ty in win.newtypes or ty in ("HRESULT", "BOOL") else "number"
        lines.append(f"    {kind}!({n} {path(win, n)});")
    for n in tables(win, wanted):
        interface = win.interfaces[n]
        if "IUnknown" in interface["bases"]:
            lines.append(f"    iid!({n} {path(win, n)});")
        lines.append(f"    table!({n} {path(win, n)}_Vtbl, {' '.join(m for m, _, _ in interface['table'])});")
    # One function for all of it would take the compiler minutes.
    parts = [lines[i:i + 150] for i in range(0, len(lines), 150)]
    text = "".join(f"fn items_{i}() {{\n" + "\n".join(part) + "\n}\n" for i, part in enumerate(parts))
    file.write_text(text + "fn items() {\n" + "".join(f"    items_{i}();\n" for i in range(len(parts))) + "}\n", newline="\n")


def written(folder):
    """The constants, identifiers and places in tables that the generated Blood text holds."""
    text = "\n".join(f.read_text(encoding="utf-8") for f in sorted(folder.glob("*.blood")))
    constants, iids, slots = {}, {}, {}
    for name, ty, value in re.findall(r"^pub const (\w+): (\w+) = (.*)$", text, re.M):
        if ty == "GUID":
            constants[name] = guid(value)
        elif ty == "str":
            constants[name] = value.strip('"')
        elif ty in ("f32", "f64"):
            constants[name] = struct.pack(">f" if ty == "f32" else ">d", float(value)).hex()
        else:
            constants[name] = str(int(re.sub(r"^\w+ \{ raw: (-?\d+) \}$", r"\1", value)))
    for ty, name, of, value in re.findall(r"^pub const (\w+)\.(\w+): (\w+) = (.*)$", text, re.M):
        if name == "IID":
            iids[ty] = guid(value)
        else:
            assert ty == of
            constants[name] = str(int(re.search(r"raw: (-?\d+)", value)[1]))
    for name, method, body in re.findall(r"^/// `(\w+)::(\w+)`\.\n(@inline pub fn .*?)(?=^///|\Z)", text, re.M | re.S):
        slot = re.findall(r"Table\.slot\(self_\.raw, (\d+)\)", body)
        assert len(slot) == 1, (name, method)
        slots[name, method] = slot[0]
    return constants, iids, slots


def guid(text):
    parts = [int(n, 16) for n in re.findall(r"0x[0-9a-f]+", text)]
    return f"{parts[0]:08x}{parts[1]:04x}{parts[2]:04x}" + "".join(f"{b:02x}" for b in parts[3:])


def compare(what, ours, theirs, least):
    wrong = [f"{k}: {ours.get(k)} here, {theirs.get(k)} in Rust" for k in sorted(set(ours) | set(theirs)) if ours.get(k) != theirs.get(k)]
    assert not wrong, f"{len(wrong)} {what} differ: {wrong[:10]}"
    assert len(ours) >= least, (what, len(ours))
    print(f"{len(ours)} {what} are as Rust has them")


def whole_member(win, union):
    """The first member that is a struct without gaps, whose bytes are all known; the first one if there is none."""
    for f, member in win.structs[union]:
        if member[0] == "name" and member[1] in win.structs and member[1] not in win.unions:
            if sum(win.layout(t)[0] for _, t in win.structs[member[1]]) == win.layout(member)[0]:
                return f, member
    return win.structs[union][0]


def leaf(win, names, ty):
    """The path to the scalar at the start of `ty`, a value for it with no zero byte, and its size."""
    if ty[0] == "array":
        path_, value, size = leaf(win, names, ty[1])
        return "[0]" + path_, value, size
    kind = names.type(ty)
    size = win.layout(ty)[0]
    if kind in PATTERN:
        return "", PATTERN[kind], size
    if kind in ("Ptr", "Pfn", "CStrPtr", "WStrPtr"):
        return "", f"bgpu_d3d12.{kind} {{ addr: {PATTERN['u64']} }}", size
    if kind == "GUID":
        return ".data1", PATTERN["u32"], 4
    if ty[1] in win.interfaces or ty[1] in win.newtypes or ty[1] in ("HRESULT", "IUnknown"):
        scalar = win.scalar(ty[1])
        return "", f"bgpu_d3d12.{kind} {{ raw: {PATTERN[WIDTHS.get(scalar, scalar)]} }}", size
    if ty[1] in win.unions:
        for f, member in win.structs[ty[1]]:
            if member[0] == "name" and (member[1] not in win.structs or names.word(member[1])) or member[0] == "ptr":
                _, value, size = leaf(win, names, member) if not names.word(member[1]) else ("", f"bgpu_d3d12.{member[1]} {{ {names.word(member[1])}: {leaf(win, names, win.structs[member[1]][0][1])[1]} }}", 8)
                return "", f"bgpu_d3d12.{ty[1]} {{ {field(f)}: {value} }}", size
            if member[0] == "array" and names.type(member[1]) in PATTERN:
                return "", f"bgpu_d3d12.{ty[1]} {{ {field(f)}: [{PATTERN[names.type(member[1])]}; {member[2]}] }}", win.layout(member)[0]
        f, member = whole_member(win, ty[1])
        return "", f"bgpu_d3d12.{ty[1]} {{ {field(f)}: patterned_{member[1].lower()}() }}", leaf(win, names, member)[2]
    first, inner = win.structs[ty[1]][0]
    path_, value, size = leaf(win, names, inner)
    return f".{field(first)}{path_}", value, size


def check(win, names, wanted, printed, folder, _value):
    layouts, constants, iids, slots, sizes = {}, {}, {}, {}, {}
    for line in printed.splitlines():
        kind, name, *rest = line.split()
        if kind == "S":
            layouts[name] = [int(n) for n in rest]
        elif kind == "C":
            constants[name] = rest[0]
        elif kind == "I":
            iids[name] = rest[0]
        else:
            sizes[name] = int(rest[0])
            slots.update({(name, m): s for m, s in (r.split("=") for r in rest[1:])})
    ours_constants, ours_iids, ours_slots = written(folder.parent / "bgpu-d3d12/gen")
    compare("constants", ours_constants, constants, 1500)
    compare("interface identifiers", ours_iids, iids, 80)
    compare("places in tables", ours_slots, slots, 500)
    compare("layouts", {n: list(win.offsets(n)[:2]) + win.offsets(n)[2] for n in wanted.types & set(win.structs)}, layouts, 200)

    folder.mkdir(exist_ok=True)
    out, runs, places = [], [], 0
    for name in sorted(wanted.types & set(win.structs)):
        fields = win.structs[name]
        size, align, *offsets = layouts[name]
        body = [f'    let s = p.begin<bgpu_d3d12.{name}>("{name}", {size}, {align})']
        for (f, ty), offset in zip(fields, offsets):
            if name in win.unions:
                continue
            path_, value, bytes_ = leaf(win, names, ty)
            f = field(f)
            body.append(f'    s.{f}{path_} = {value}; s = p.field("{f}", move s, {offset}, {bytes_})')
            places += 1
            if ty[0] == "array" and ty[2] > 1:
                step = win.layout(ty[1])[0]
                last = path_.replace("[0]", f"[{ty[2] - 1}]", 1)
                body.append(f'    s.{f}{last} = {value}; s = p.field("{f}[last]", move s, {offset + step * (ty[2] - 1)}, {bytes_})')
        if len(body) == 1:
            body[0] = body[0].replace("let s", "let _")
        out.append(f"priv fn check_{name.lower()}(mut p: Probe) needs {{ std.Unsafe }} {{\n" + "\n".join(body) + "\n}")
        runs.append(f"        check_{name.lower()}(mut p)")
    patterned = set()
    for union in sorted(wanted.types & win.unions):
        member = whole_member(win, union)[1]
        if member[0] == "name" and member[1] in win.structs and member[1] not in win.unions and member[1] not in patterned:
            patterned.add(member[1])
            path_, value, _ = leaf(win, names, member)
            out.append(f"priv fn patterned_{member[1].lower()}() -> bgpu_d3d12.{member[1]} {{\n    let s = bgpu_d3d12.{member[1]} {{}}\n    s{path_} = {value}\n    s\n}}")
    methods = calls(win, names, wanted, folder.parent / "bgpu-d3d12/gen", slots, out, runs)
    head = "/// Generated by tools/d3d-gen/check.sh.\nnamespace bgpu_d3d12_layout\n\n"
    for i in range(0, len(out), 120):
        (folder / f"part_{i // 120:02}.blood").write_text(head + "\n\n".join(out[i:i + 120]) + "\n", newline="\n")
    most = max(sizes.values())
    stubs = [f'@c_fn("bgpu_d3d12_layout_stub_{i}") pub fn stub_{i}(object: Option<std.ffi.MutPtr<u64>>) -> u64 {{ provide {{ std.Unsafe }} {{ seen(object, {i}) }} }}' for i in range(most)]
    links = [f'    @c_symbol("bgpu_d3d12_layout_stub_{i}") fn stub_{i}() -> std.ffi.CFn<fn(Option<std.ffi.MutPtr<u64>>) -> u64>' for i in range(most)]
    fill = ["    let t: Vec<u64> = []"] + [f"    t.push(Stubs.stub_{i}().raw())" for i in range(most)] + ["    t"]
    (folder / "stubs.blood").write_text(head + SEEN + "\n" + "\n".join(stubs) + "\n\nextern service Stubs {\n" + "\n".join(links) + "\n}\n\npub fn table() -> Vec<u64> needs { Stubs } {\n" + "\n".join(fill) + "\n}\n", newline="\n")
    text = MAIN.replace("CALLS", "\n".join(runs)).replace("STRUCTS", str(len(layouts))).replace("PLACES", str(places)).replace("METHODS", str(methods))
    (folder / "main.blood").write_text(text, newline="\n")
    (folder / "package.blood").write_text(PACKAGE, newline="\n")


def calls(win, names, wanted, gen, slots, out, runs):
    """Writes a function for each interface that calls all its methods with zeros."""
    text = "\n".join(f.read_text(encoding="utf-8") for f in sorted(gen.glob("interfaces*.blood")))
    by_interface, count = {}, 0
    for name, method, blood, generic, params, tail in re.findall(r"^/// `(\w+)::(\w+)`\.\n@inline pub fn \w+\.([\w#]+)(<T: Interface>)?\(self_: \w+(.*?)\)( -> .*?)?(?= needs)", text, re.M):
        by_interface.setdefault(name, []).append((method, blood, generic, params, tail))
    fallible = set(re.findall(r"^/// `(\w+::\w+)`\.\n@inline pub fn [^\n]* fails \{ Error \}", text, re.M))
    for name, methods in by_interface.items():
        body = [f"    let x = bgpu_d3d12.{name} {{ raw: p.object }}"]
        for method, blood, generic, params, tail in methods:
            count += 1
            given, before = [], []
            for p in [p for p in params.split(", ") if p]:
                mut = p.startswith("mut ")
                label, ty = p.removeprefix("mut ").split(": ", 1)
                local = f"a{len(given)}"
                if ty.startswith("["):
                    element = zero(win, ty[1:-1])
                    before.append(f"let {local}: [{qualified(ty[1:-1])}; 4] = [{element}; 4]")
                    given.append(f"mut {local}" if mut else local)
                elif mut:
                    before.append(f"let {local} = {typed_zero(win, ty)}")
                    given.append(f"mut {local}")
                else:
                    given.append(zero(win, ty))
            call = f"x.{blood}({', '.join(given)})"
            result = tail.removeprefix(" -> ")
            if generic:
                call = f"let r: bgpu_d3d12.IUnknown = try {{ {call}? }} catch {{ bgpu_d3d12.Error {{ .. }} => bgpu_d3d12.IUnknown {{ raw: 1 }} }}; let _ = r"
            elif f"{name}::{method}" in fallible:
                call = f"try {{ let _ = {call}? }} catch {{ bgpu_d3d12.Error {{ .. }} => p.failed += 1 }}"
            elif result:
                call = f"let _ = {call}"
            body.append("    { " + "; ".join(before + [call]) + f' }}\n    p.called("{name}::{method}", {slots[name, method]})')
        out.append(f"priv fn call_{name.lower()}(mut p: Probe) needs {{ bgpu_d3d12.D3d, bgpu_d3d12.Table, bgpu_d3d12.At, std.Unsafe }} {{\n" + "\n".join(body) + "\n}")
        runs.append(f"        call_{name.lower()}(mut p)")
    assert count == len(slots), (count, len(slots))
    return count


def qualified(ty):
    return ty if re.fullmatch(r"[uif]\d+|bool", ty) else f"bgpu_d3d12.{ty}"


def zero(win, ty):
    if ty.startswith("["):
        inner, n = ty[1:-1].split("; ")
        return f"[{zero(win, inner)}; {n}]"
    if ty == "bool":
        return "false"
    if ty in ("f32", "f64"):
        return "0.0"
    if re.fullmatch(r"[ui]\d+", ty):
        return "0"
    return f"bgpu_d3d12.{ty}.zero()" if ty in win.unions else f"bgpu_d3d12.{ty} {{}}"


def typed_zero(win, ty):
    return f"0{ty}" if re.fullmatch(r"[ui]\d+", ty) else "0.0f32" if ty == "f32" else zero(win, ty)


PACKAGE = """/// Generated by tools/d3d-gen/check.sh.
Package {
    name: "bgpu-d3d12-layout"
    src: "."
    entry: "bgpu_d3d12_layout.main"
    deps: [Dep { name: "bgpu_d3d12", allow_ffi: true }]
    caps: [.Stdio]
    ffi: Ffi { symbols: ["bgpu_d3d12_layout_stub_*"] }
}
"""

SEEN = """/// Notes in the object, after the address of its table, which function was called.
fn seen(object: Option<std.ffi.MutPtr<u64>>, which: u64) -> u64 needs { std.Unsafe } {
    if object is .Some(o) { o.write_at(1, which + 1) }
    0
}
"""

MAIN = """/// Generated by tools/d3d-gen/check.sh.
namespace bgpu_d3d12_layout

/// Memory to look at a struct in, an object with a table of stubs, and what was found.
pub struct Probe {
    words: Vec<u64>
    at: u64
    object: u64
    name: str = ""
    fields: u64 = 0
    structs: u64 = 0
    methods: u64 = 0
    failed: u64 = 0
    wrong: Vec<str> = []
}

/// Checks the size of `T` and gives one whose bytes are all zero.
pub fn Probe.begin<T: std.Copy>(mut p: Probe, name: str, size: u64, align: u64) -> T needs { std.Unsafe } {
    p.name = name.clone()
    p.structs += 1
    let (s, a) = (std.mem.size_of<T>(), std.mem.align_of<T>())
    if s != size || a != align { p.wrong.push("$name: size $s and alignment $a, not $size and $align") }
    p.clear()
    std.ffi.Ptr.from_raw<T>(p.at).read()
}

/// Checks that the only bytes of `value` that are not zero are the `bytes` at `offset`, and gives a zero `T` again.
pub fn Probe.field<T: std.Copy>(mut p: Probe, field: str, move value: T, offset: u64, bytes: u64) -> T needs { std.Unsafe } {
    p.fields += 1
    p.clear()
    std.ffi.MutPtr.from_raw<T>(p.at).write(move value)
    let memory = std.ffi.Ptr.from_raw<u8>(p.at)
    let found: u64 = 0
    let right = true
    for i in 0..std.mem.size_of<T>() {
        let inside = i >= offset && i < offset + bytes
        let b = memory.read_at(i)
        if b != 0 { found += 1 }
        if (b != 0) != inside { right = false }
    }
    if !right || found != bytes { p.wrong.push("${p.name}.$field is not the $bytes bytes at $offset") }
    p.clear()
    std.ffi.Ptr.from_raw<T>(p.at).read()
}

pub fn Probe.clear(mut p: Probe) needs { std.Unsafe } {
    let words = std.ffi.MutPtr.from_raw<u64>(p.at)
    for i in 0..p.words.len() { words.write_at(i, 0) }
}

/// Checks which function of the table the last call reached.
pub fn Probe.called(mut p: Probe, name: str, slot: u64) needs { std.Unsafe } {
    p.methods += 1
    let note = std.ffi.MutPtr.from_raw<u64>(p.object)
    let reached = note.read_at(1)
    if reached != slot + 1 { p.wrong.push("$name called function $reached - 1 of the table, not $slot") }
    note.write_at(1, 0)
}

pub fn main() -> u8 needs { std.sys.Stdio } {
    provide { std.Unsafe } { provide { bgpu_d3d12.Driver, Stubs } {
        bgpu_d3d12.link()
        let words = Vec.filled(2048, 0u64)
        let at = bgpu_d3d12.At.u64_slice(words).addr
        let functions = table()
        let object = [bgpu_d3d12.At.u64_slice(functions).addr, 0]
        let p = Probe { words, at, object: bgpu_d3d12.At.u64_slice(object).addr }
CALLS
        bgpu_d3d12.keep(functions)
        for w in p.wrong { std.sys.Stdio.eprintln(w) }
        std.sys.Stdio.eprintln("${p.structs} structs, ${p.fields} places in them and ${p.methods} methods tried, ${p.wrong.len()} wrong, ${p.failed} failed")
        if p.wrong.len() == 0 && p.failed == 0 && p.structs == STRUCTS && p.fields >= PLACES && p.methods == METHODS { 0u8 } else { 1u8 }
    } }
}
"""
