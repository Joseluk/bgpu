"""Writes `pkg/bgpu-vk/gen` from the sources of the `ash` crate.

    python tools/vk-gen/gen.py ASH_DIR                     writes the bindings
    python tools/vk-gen/gen.py ASH_DIR items FILE          writes what the program in `layout/` prints
    python tools/vk-gen/gen.py ASH_DIR check PRINTED DIR   checks what it printed, writes the Blood program that measures

`check.sh` runs the last two.

ASH_DIR is an unpacked ash 0.38.0+1.3.281, for example ~/.cargo/registry/src/*/ash-0.38.0+1.3.281.
"""

import sys
from pathlib import Path

import commands
import layout
from ash import Ash
from blood import Names, write

ROOT = Path(__file__).resolve().parents[2]


def constants(ash):
    out = ["/// Vulkan's constants."]
    for name, (ty, value) in ash.constants.items():
        if ty == "f32":
            out.append(f"pub const {name}: f32 = {value}")
        elif ty in ("u32", "Bool32"):
            out.append(f"pub const {name}: u32 = {value & 0xFFFF_FFFF}")
        else:
            out.append(f"pub const {name}: u64 = {value & 0xFFFF_FFFF_FFFF_FFFF}")
    return ["\n".join(out)]


def extensions(ash):
    return ["/// The names of the extensions.\n" + "\n".join(f'pub const {n}: str = "{v}"' for n, v in ash.names.items())]


def handles(ash, names):
    for name, kind in ash.handles.items():
        n = names.of(name)
        yield (f"/// `Vk{name}`.\n@derive(Copy, Eq) @repr(transparent) pub struct {n} {{ pub raw: u64 = 0 }}\n"
               f"pub const {n}.OBJECT_TYPE: ObjectType = ObjectType {{ raw: {ash.values['ObjectType'][kind]} }}\n"
               f"@inline pub fn {n}.is_null(h: {n}) -> bool {{ h.raw == 0 }}")


def enums(ash, names):
    for name, (ty, is_flags) in ash.wraps.items():
        if is_flags:
            continue
        n = names.of(name)
        out = [f"/// `Vk{name}`.\n@derive(Copy, Eq) @repr(transparent) pub struct {n} {{ pub raw: {ty} = 0 }}"]
        seen = {}
        for const, value in ash.values[name].items():
            out.append(f"pub const {n}.{const}: {n} = {n} {{ raw: {value} }}")
            seen.setdefault(value, const)
        if name == "StructureType":
            yield "\n".join(out)
            continue
        out.append(f"/// The constant's name, or `?` for a value these bindings do not know.\npub fn {n}.name(x: {n}) -> str {{")
        if seen:
            out.append("    match x.raw {")
            out += [f'        {value} => "{const}"' for value, const in seen.items()]
            out.append('        _ => "?"\n    }\n}')
        else:
            out[-1] = out[-1].replace(f"(x: {n})", f"(_x: {n})") + ' "?" }'
        yield "\n".join(out)


def flags(ash, names):
    for name, (ty, is_flags) in ash.wraps.items():
        if not is_flags:
            continue
        n = names.of(name)
        out = [f"/// `Vk{name}`.\n@derive(Copy, Eq) @repr(transparent) pub struct {n} {{ pub bits: {ty} = 0 }}"]
        out += [f"pub const {n}.{const}: {n} = {n} {{ bits: {value} }}" for const, value in ash.values[name].items()]
        out += [
            f"@inline pub fn {n}.or(a: {n}, b: {n}) -> {n} {{ {n} {{ bits: a.bits | b.bits }} }}",
            f"@inline pub fn {n}.and(a: {n}, b: {n}) -> {n} {{ {n} {{ bits: a.bits & b.bits }} }}",
            f"@inline pub fn {n}.without(a: {n}, b: {n}) -> {n} {{ {n} {{ bits: a.bits & ~b.bits }} }}",
            f"@inline pub fn {n}.contains(a: {n}, b: {n}) -> bool {{ a.bits & b.bits == b.bits }}",
            f"@inline pub fn {n}.intersects(a: {n}, b: {n}) -> bool {{ a.bits & b.bits != 0 }}",
            f"@inline pub fn {n}.is_empty(a: {n}) -> bool {{ a.bits == 0 }}",
        ]
        yield "\n".join(out)


def structs(ash, names):
    for name, fields in ash.structs.items():
        n = names.of(name)
        if name in ash.unions:
            # A literal writes one member, so zero is the widest member's zero.
            widest = max(fields, key=lambda f: ash.layout(f[1])[0])
            members = "\n".join(f"    pub {names.field(f)}: {names.type(t)}" for f, t in fields)
            yield (f"/// `Vk{name}`: every member starts at the same byte.\n@derive(Copy) @repr(C, union) pub struct {n} {{\n{members}\n}}\n"
                   f"pub fn {n}.zero() -> {n} {{ {n} {{ {names.field(widest[0])}: {names.default(widest[1])} }} }}")
            continue
        out = [f"/// `Vk{name}`.\n@derive(Copy) @repr(C) pub struct {n} {{"]
        for f, t in fields:
            tag = f == "s_type" and ash.tags.get(name)
            default = f"StructureType.{tag}" if tag else names.default(t)
            out.append(f"    pub {names.field(f)}: {names.type(t)} = {default}")
        out.append("}")
        types = dict(fields)
        for setter, count, pointer in ash.slices.get(name, []):
            element = names.element(types[pointer][1])
            mut = types[pointer][2]
            op = names.slice_op(types[pointer][1], mut)
            width = types[count][1]
            out.append(f"/// Points `{pointer}` at `xs` and sets `{count}`. A `Vec` needs a `keep` after the call that takes `s`.\n"
                       f"pub fn {n}.set_{setter}(mut s: {n}, {'mut ' if mut else ''}xs: [{element}]) needs {{ At }} {{\n"
                       f"    s.{names.field(count)} = xs.len(){'' if width == 'u64' else f'.to_{width}()'}\n"
                       f"    s.{names.field(pointer)} = At.{op}({'mut ' if mut else ''}xs)\n}}")
        yield "\n".join(out)


def pointers(ash, names):
    """Runs last, when `names` has seen every pointer type the other files use."""
    for n in sorted(names.pointers - {"Ptr", "CStrPtr"}):
        yield (f"/// The address of a `{names.pointers_to[n]}`, or null.\n@derive(Copy, Eq) @repr(transparent) pub struct {n} {{ pub addr: u64 = 0 }}\n"
               f"@inline pub fn {n}.any(p: {n}) -> Ptr {{ Ptr {{ addr: p.addr }} }}")


def addresses(ash, names):
    out = [
        "/// Addresses of values, for the pointers inside Vulkan's structs: each op hands back the address it was given.",
        "///",
        "/// Call the ops directly on a local: its slot stays where it is until the function returns. The address of a small",
        "/// struct taken through another function is the address of that function's own copy. Fill the value in first and",
        "/// take its address last. An op that takes `mut` is for structs Vulkan writes: after the call that fills them in,",
        "/// read the local as usual.",
        "///",
        "/// The contents of a `Vec` are freed after its last use in Blood, whoever has their address: see `keep`.",
        "pub shareable extern service At {",
    ]
    for name, fields in ash.structs.items():
        if name in ash.unions:
            continue
        written = any(f == "p_next" and t[2] for f, t in fields)
        # A struct nothing points at only ever goes in a chain, so its address needs no type of its own.
        typed = f"{name}Ptr"
        out.append(f"    fn {names.snake(name)}({'mut ' if written else ''}x: {name}) -> {typed if typed in names.pointers else 'Ptr'} = \"bgpu_vk_at\"")
    for op, (element, pointer, writable) in sorted(names.slices.items()):
        out.append(f"    fn {op}({'@ptr mut' if writable else '@ptr'} xs: [{element}]) -> {pointer} = \"bgpu_vk_at\"")
    out.append("}")
    yield "\n".join(out)


def main():
    ash = Ash(sys.argv[1])
    match sys.argv[2:]:
        case ["items", file]:
            return layout.items(ash, Path(file))
        case ["check", printed, folder]:
            return layout.check(ash, Names(ash), Path(printed).read_text(), Path(folder))
    names = Names(ash)
    out = ROOT / "pkg/bgpu-vk/gen"
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.blood"):
        old.unlink()
    for name, items in (
        ("constants", constants(ash)),
        ("extensions", extensions(ash)),
        ("handles", handles(ash, names)),
        ("enums", enums(ash, names)),
        ("flags", flags(ash, names)),
        ("structs", structs(ash, names)),
        ("ops", commands.service(ash, names)),
        ("commands", commands.tables(ash, names)),
        ("at", addresses(ash, names)),
        ("pointers", pointers(ash, names)),
    ):
        write(out, name, items)


if __name__ == "__main__":
    main()
