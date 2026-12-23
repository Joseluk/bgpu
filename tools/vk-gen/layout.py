"""Checks the bindings against ash as Rust compiles it.

`items` writes the list of types and constants the Rust program in `layout/` prints. `check` compares what it printed with
what was written in Blood, and writes a Blood program that measures the structs as Blood compiles them: it changes one
field at a time and looks which bytes of the struct changed.
"""

from blood import SCALARS

# A value with no zero byte for each scalar.
PATTERN = {
    "u8": "0x7f", "i8": "0x7f", "u16": "0x7f7f", "u32": "0x7f7f_7f7f", "i32": "0x7f7f_7f7f", "f32": "std.f32.from_bits(0x3f3f_3f3f)",
    "u64": "0x7f7f_7f7f_7f7f_7f7f", "i64": "0x7f7f_7f7f_7f7f_7f7f", "f64": "std.f64.from_bits(0x3f3f_3f3f_3f3f_3f3f)",
}


def items(ash, path):
    lines = [f"    layout!({name} {' '.join(f for f, _ in fields)});" for name, fields in ash.structs.items()]
    lines += [f"    constant!({name} {const});" for name, consts in ash.values.items() if not name.startswith("StdVideo") for const in consts]
    # One function for all of it would take the compiler minutes.
    parts = [lines[i:i + 200] for i in range(0, len(lines), 200)]
    text = "".join(f"fn items_{i}() {{\n" + "\n".join(part) + "\n}\n" for i, part in enumerate(parts))
    text += "fn items() {\n" + "".join(f"    items_{i}();\n" for i in range(len(parts))) + "}\n"
    path.write_text(text, newline="\n")


def leaf(ash, names, ty):
    """The path to the scalar at the start of `ty`, a value for it with no zero byte, and its size (0: not known)."""
    if ty[0] == "array":
        path, value, size = leaf(ash, names, ty[1])
        return "[0]" + path, value, size
    if ty[0] == "ptr" or ty[1] == "PFN" or ty[1] in ash.handles:
        return "", f"bgpu_vk.{names.type(ty)} {{ {'raw' if ty[0] == 'name' and ty[1] != 'PFN' else 'addr'}: {PATTERN['u64']} }}", 8
    if ty[1] in ash.wraps:
        inner, flags = ash.wraps[ty[1]]
        return "", f"bgpu_vk.{names.type(ty)} {{ {'bits' if flags else 'raw'}: {PATTERN[inner]} }}", ash.layout(ty)[0]
    if names.type(ty) in SCALARS:
        return "", PATTERN[names.type(ty)], ash.layout(ty)[0]
    if ty[1] in ash.unions:
        for field, member in ash.structs[ty[1]]:
            if member[0] != "array" and (member[0] == "ptr" or member[1] not in ash.structs or member[1] in ash.unions):
                _, value, size = leaf(ash, names, member)
                return "", f"bgpu_vk.{ty[1]} {{ {names.field(field)}: {value} }}", size
            if member[0] == "array":
                _, value, size = leaf(ash, names, member[1])
                return "", f"bgpu_vk.{ty[1]} {{ {names.field(field)}: [{value}; {member[2]}] }}", size * member[2]
        field, member = ash.structs[ty[1]][0]
        return "", f"bgpu_vk.{ty[1]} {{ {names.field(field)}: patterned_{names.of(member[1])}() }}", leaf(ash, names, member)[2]
    first, inner = ash.structs[ty[1]][0]
    path, value, size = leaf(ash, names, inner)
    return f".{names.field(first)}{path}", value, size


def check(ash, names, printed, folder):
    structs, constants = {}, {}
    for line in printed.splitlines():
        kind, *rest = line.split()
        if kind == "S":
            structs[rest[0]] = [int(n) for n in rest[1:]]
        else:
            constants[rest[0], rest[1]] = int(rest[2])
    ours = {name: list(ash.offsets(name)[:2]) + ash.offsets(name)[2] for name in ash.structs}
    values = {(n, c): v for n, consts in ash.values.items() if not n.startswith("StdVideo") for c, v in consts.items()}
    wrong = [n for n in ours if ours[n] != structs.get(n)] + [c for c in values if values[c] != constants.get(c)]
    assert not wrong and len(ours) > 1000 and len(values) > 3000, wrong[:10]
    print(f"{len(ours)} structs and {len(values)} constants are as ash has them")

    folder.mkdir(exist_ok=True)
    out, calls, fields_checked = [], [], 0
    for name, fields in ash.structs.items():
        size, align, *offsets = structs[name]
        n = names.of(name)
        body = [f'    let s = p.begin<bgpu_vk.{n}>("{name}", {size}, {align})']
        for (field, ty), offset in zip(fields, offsets):
            if name in ash.unions:
                continue
            path, value, bytes_ = leaf(ash, names, ty)
            f = names.field(field)
            body.append(f'    s.{f}{path} = {value}; s = p.field("{field}", move s, {offset}, {bytes_})')
            fields_checked += 1
            if ty[0] == "array" and ty[1][0] == "name" and ty[2] > 1:
                step = ash.layout(ty[1])[0]
                last = path.replace("[0]", f"[{ty[2] - 1}]", 1)
                body.append(f'    s.{f}{last} = {value}; s = p.field("{field}[last]", move s, {offset + step * (ty[2] - 1)}, {bytes_})')
        if len(body) == 1:
            body[0] = body[0].replace("let s", "let _")
        out.append(f"priv fn check_{names.snake(name)}(mut p: Probe) needs {{ std.Unsafe }} {{\n" + "\n".join(body) + "\n}")
        calls.append(f"        check_{names.snake(name)}(mut p)")
    for union in ash.unions:
        field, member = ash.structs[union][0]
        if member[0] == "name" and member[1] in ash.structs and member[1] not in ash.unions:
            path, value, _ = leaf(ash, names, member)
            out.append(f"priv fn patterned_{member[1]}() -> bgpu_vk.{member[1]} {{\n    let s = bgpu_vk.{member[1]} {{}}\n    s{path} = {value}\n    s\n}}")
    head = "/// Generated by tools/vk-gen/check.sh.\nnamespace bgpu_vk_layout\n\n"
    for i in range(0, len(out), 150):
        (folder / f"structs_{i // 150:02}.blood").write_text(head + "\n\n".join(out[i:i + 150]) + "\n", newline="\n")
    (folder / "main.blood").write_text(MAIN.replace("CALLS", "\n".join(calls)).replace("STRUCTS", str(len(ours))).replace("FIELDS", str(fields_checked)), newline="\n")
    (folder / "package.blood").write_text(PACKAGE, newline="\n")


PACKAGE = """/// Generated by tools/vk-gen/check.sh.
Package {
    name: "bgpu-vk-layout"
    src: "."
    entry: "bgpu_vk_layout.main"
    deps: [Dep { name: "bgpu-vk", allow_ffi: true }]
    caps: [.Stdio]
    ffi: Ffi {}
}
"""

MAIN = """/// Generated by tools/vk-gen/check.sh.
namespace bgpu_vk_layout

/// Memory to look at a struct in, and what was found.
pub struct Probe { words: Vec<u64>, at: u64, name: str = "", fields: u64 = 0, structs: u64 = 0, wrong: Vec<str> = [] }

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

pub fn main() -> u8 needs { std.sys.Stdio } {
    provide { std.Unsafe } { provide { bgpu_vk.Driver } {
        bgpu_vk.link_at()
        let words = Vec.filled(1024, 0u64)
        let at = bgpu_vk.At.u64_slice(words).addr
        let p = Probe { words, at }
CALLS
        for w in p.wrong { std.sys.Stdio.eprintln(w) }
        std.sys.Stdio.eprintln("${p.structs} structs and ${p.fields} places in them measured, ${p.wrong.len()} wrong")
        if p.wrong.len() == 0 && p.structs == STRUCTS && p.fields >= FIELDS { 0u8 } else { 1u8 }
    } }
}
"""
