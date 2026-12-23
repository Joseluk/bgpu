"""Writes `pkg/bgpu-d3d12/gen` from the sources of the `windows` crate.

    python tools/d3d-gen/gen.py WINDOWS_DIR                     writes the bindings
    python tools/d3d-gen/gen.py WINDOWS_DIR items FILE          writes what the program in `layout/` prints
    python tools/d3d-gen/gen.py WINDOWS_DIR check PRINTED DIR   checks what it printed, writes the Blood program that measures

`check.sh` runs all three. WINDOWS_DIR is an unpacked windows 0.62.2. `seeds.txt` names what is wanted; whatever those need
comes too, each interface with all its methods and those it inherits, and each enum with all its constants.
"""

import re
import sys
from pathlib import Path

import calls
import proof
from blood import Names, field, write
from win import CORE, SCALARS, Windows

ROOT = Path(__file__).resolve().parents[2]

# Lists too long to be worth it: only the ones asked for.
LONG = {"WIN32_ERROR", "HRESULT", "NTSTATUS", "D3D12_MESSAGE_ID", "WINDOW_MESSAGE", "GUID"}
# Loose numbers and codes that come with the modules this is about.
WHOLE = {"Graphics/Direct3D12", "Graphics/Dxgi", "Graphics/Direct3D/Fxc"}
CODES = re.compile(r"(DXGI|D3D12)_ERROR_|DXGI_STATUS_|E_(FAIL|INVALIDARG|NOINTERFACE|OUTOFMEMORY|NOTIMPL|ACCESSDENIED|POINTER)$|S_(OK|FALSE)$")
# Differs from one processor to the next, and only its address matters here.
OPAQUE = {"CONTEXT"}


class Wanted:
    """What the bindings hold: the seeds and all they lead to."""

    def __init__(self, win, seeds):
        self.win = win
        self.types, self.constants, self.functions = set(), set(), set()
        for seed in seeds:
            if seed in win.functions:
                self.functions.add(seed)
            elif seed in win.constants:
                self.constants.add(seed)
            elif seed not in win.modules:
                sys.exit(f"seeds.txt: the windows crate has no {seed}")
            else:
                self.type(("name", seed))
        for name in self.functions:
            _, params, ret = win.functions[name]
            for ty in [t for _, t in params] + [ret or ("name", "u32")]:
                self.type(ty)
        for name in list(self.constants):
            self.type(("name", win.constants[name][0]))
        for name, (ty, _) in win.constants.items():
            module = win.modules[name]
            if ty in self.types and ty not in LONG or ty in SCALARS and module in WHOLE or ty == "HRESULT" and CODES.match(name):
                self.constants.add(name)

    def type(self, ty):
        while ty[0] in ("ptr", "array"):
            ty = ty[1]
        name, win = ty[1], self.win
        if name in self.types or name in CORE or name in SCALARS or name in win.callbacks or name in OPAQUE:
            return
        if name in win.aliases:
            return self.type(win.aliases[name])
        assert name in win.modules, name
        self.types.add(name)
        for _, inner in win.structs.get(name, []):
            self.type(inner)
        interface = win.interfaces.get(name)
        if interface:
            for base in interface["bases"]:
                self.type(("name", base))
            for _, args, ret in interface.get("table", []):
                for a in args + [ret or ("name", "u32")]:
                    self.type(a)
            for call in interface.get("calls", {}).values():
                for text in list(call["params"].values()) + [call["ret"] or ""]:
                    for other in re.findall(r"\w+", text):
                        if other in win.interfaces and other != "IUnknown":
                            self.type(("name", other))


def number(text):
    """The value of a Rust constant."""
    text = re.sub(r"^\w+(::\w+)*\((.*)\)$", r"\2", text.strip()).removesuffix(" as _").replace("_u32", "")
    text = re.sub(r"(?<=[0-9a-fA-F])(_?[ui](8|16|32|64|size))$", "", text)
    return int(text.replace("_", ""), 0)


def value(win, name):
    """A constant as (Blood type, Blood expression)."""
    ty, text = win.constants[name]
    if text in win.constants:
        return value(win, text)
    if ty in ("PCWSTR", "PCSTR"):
        return "str", re.search(r'"(.*)"', text)[0]
    if ty == "GUID":
        return "GUID", guid(int(re.search(r"0x[0-9a-f_]+", text)[0].replace("_", ""), 16))
    if ty in ("f32", "f64"):
        return ty, repr(float(text.removesuffix(ty).rstrip("_")))
    if ty in SCALARS or ty == "BOOL":
        return {"BOOL": "i32"}.get(ty, ty), str(number(text))
    scalar = win.scalar(ty)
    n = number(text)
    if scalar == "i32":
        n = (n + (1 << 31)) % (1 << 32) - (1 << 31)
    elif scalar == "u64":
        n %= 1 << 64
    return ty, f"{ty} {{ raw: {n} }}"


def guid(n):
    b = n.to_bytes(16, "big")
    return (f"GUID {{ data1: {int.from_bytes(b[:4], 'big'):#010x}, data2: {int.from_bytes(b[4:6], 'big'):#06x}, "
            f"data3: {int.from_bytes(b[6:8], 'big'):#06x}, data4: [{', '.join(map(hex, b[8:]))}] }}")


def constants(win, wanted):
    lines = []
    for name in sorted(wanted.constants):
        if win.constants[name][0] not in wanted.types:
            ty, text = value(win, name)
            lines.append(f"pub const {name}: {ty} = {text}")
    for i in range(0, len(lines), 500):
        yield "\n".join(lines[i:i + 500])
    known = {}
    for n in sorted(wanted.constants):
        if win.constants[n][0] == "HRESULT":
            known.setdefault(number(win.constants[n][1]) & 0xFFFF_FFFF, n)
    arms = "\n".join(f'        0x{code:08x} => "{n}"' for code, n in known.items())
    yield f'/// The name of a result, or `?` for one these bindings do not know.\npub fn HRESULT.name(x: HRESULT) -> str {{\n    match x.raw.to_u32() {{\n{arms}\n        _ => "?"\n    }}\n}}'


def enums(win, wanted, handles):
    by_type = {}
    for name in wanted.constants:
        by_type.setdefault(win.constants[name][0], []).append(name)
    for name in sorted(wanted.types & set(win.newtypes)):
        scalar = win.scalar(name)
        if (scalar == "u64" or scalar in ("isize", "usize")) != handles:
            continue
        inner = {"isize": "u64", "usize": "u64"}.get(scalar, scalar)
        out = [f"/// `{name}`.\n@derive(Copy, Eq) @repr(transparent) pub struct {name} {{ pub raw: {inner} = 0 }}"]
        out += [f"pub const {const}: {name} = {value(win, const)[1]}" for const in sorted(by_type.get(name, []), key=lambda c: (number(win.constants[c][1]), c))]
        if handles:
            out.append(f"@inline pub fn {name}.is_null(h: {name}) -> bool {{ h.raw == 0 }}")
        elif name.endswith(("FLAGS", "FLAG", "STATES", "SUPPORT1", "SUPPORT2", "_MASK", "_ENABLE", "STYLE", "CONSTANTS", "ACCESS")) or "_FLAGS" in name:
            out += [
                f"@inline pub fn {name}.or(a: {name}, b: {name}) -> {name} {{ {name} {{ raw: a.raw | b.raw }} }}",
                f"@inline pub fn {name}.and(a: {name}, b: {name}) -> {name} {{ {name} {{ raw: a.raw & b.raw }} }}",
                f"@inline pub fn {name}.contains(a: {name}, b: {name}) -> bool {{ a.raw & b.raw == b.raw }}",
            ]
        yield "\n".join(out)


def structs(win, names, wanted):
    for name in sorted(wanted.types & set(win.structs)):
        fields = win.structs[name]
        if name in win.unions:
            # A literal writes one member, so zero is the widest member's zero.
            widest = max(fields, key=lambda f: win.layout(f[1])[0])
            members = "\n".join(f"    pub {field(f)}: {names.type(t)}" for f, t in fields)
            yield (f"/// `{name}`: every member starts at the same byte.\n@derive(Copy) @repr(C, union) pub struct {name} {{\n{members}\n}}\n"
                   f"pub fn {name}.zero() -> {name} {{ {name} {{ {field(widest[0])}: {names.default(widest[1])} }} }}")
            continue
        assert name not in win.packed, name
        word = names.word(name)
        out = [f"/// `{name}`.\n@derive(Copy{', Eq' if word else ''}) @repr({'transparent' if word else 'C'}) pub struct {name} {{"]
        for f, t in fields:
            if t[0] == "ptr":
                out.append(f"    /// `{names.pointee(t[1])}`.")
            out.append(f"    pub {field(f)}: {names.type(t)} = {names.default(t)}")
        yield "\n".join(out + ["}"])


def addresses(win, names, wanted):
    out = [
        "/// Addresses of values, for the pointers inside structs and the arguments that may be null: each op hands back the",
        "/// address it was given.",
        "///",
        "/// Call the ops directly on a local: its slot stays where it is until the function returns. The address of a small",
        "/// struct taken through another function is the address of that function's own copy. Fill the value in first and take",
        "/// its address last. `_mut` is for what the callee writes: read the local as usual after the call. Blood",
        "/// takes for granted that nothing writes through the others. A lone number has no address to take, so use an array of",
        "/// one.",
        "///",
        "/// The contents of a `Vec` are freed after its last use in Blood, whoever has their address: see `keep`.",
        "pub shareable extern service At {",
    ]
    for scalar in ("u8", "u16", "u32", "u64", "i32", "f32"):
        out.append(f'    fn {scalar}_slice(@ptr xs: [{scalar}]) -> Ptr = "bgpu_d3d12_at"')
        out.append(f'    fn {scalar}_slice_mut(@ptr mut xs: [{scalar}]) -> Ptr = "bgpu_d3d12_at"')
    out.append('    fn wide_slice(@ptr xs: [WStrPtr]) -> Ptr = "bgpu_d3d12_at"')
    out.append('    fn guid(x: GUID) -> Ptr = "bgpu_d3d12_at"')
    for name in sorted(wanted.types & set(win.structs)):
        op = name.lower()
        if names.is_struct(("name", name)) and name not in win.unions:
            out.append(f'    fn {op}(x: {name}) -> Ptr = "bgpu_d3d12_at"')
        if name not in win.unions:
            out.append(f'    fn {op}_mut(mut x: {name}) -> Ptr = "bgpu_d3d12_at"')
            out.append(f'    fn {op}_slice(@ptr xs: [{name}]) -> Ptr = "bgpu_d3d12_at"')
    for name in sorted(wanted.types & (set(win.newtypes) | set(win.interfaces))):
        out.append(f'    fn {name.lower()}_slice(@ptr xs: [{name}]) -> Ptr = "bgpu_d3d12_at"')
        out.append(f'    fn {name.lower()}_mut(mut x: {name}) -> Ptr = "bgpu_d3d12_at"')
    yield "\n".join(out + ["}"])


def main():
    win = Windows(sys.argv[1])
    names = Names(win)
    seeds = [w for line in (Path(__file__).parent / "seeds.txt").read_text().splitlines() for w in line.split("#")[0].split()]
    wanted = Wanted(win, seeds)
    match sys.argv[2:]:
        case ["items", file]:
            return proof.items(win, wanted, Path(file))
        case ["check", printed, folder]:
            return proof.check(win, names, wanted, Path(printed).read_text(), Path(folder), value)
    out = ROOT / "pkg/bgpu-d3d12/gen"
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.blood"):
        old.unlink()
    ops = calls.Ops(win, names)
    interfaces = list(calls.interfaces(win, wanted, ops, guid))
    functions = list(calls.functions(win, wanted, ops))
    for name, items in (
        ("constants", constants(win, wanted)),
        ("enums", enums(win, wanted, False)),
        ("handles", enums(win, wanted, True)),
        ("structs", structs(win, names, wanted)),
        ("at", addresses(win, names, wanted)),
        ("interfaces", interfaces),
        ("functions", functions),
        ("ops", ops.services()),
    ):
        write(out, name, items)
    print(f"{len(wanted.types)} types ({len(wanted.types & set(win.interfaces))} interfaces), {len(wanted.constants)} constants, {len(ops.lines)} calls")


if __name__ == "__main__":
    main()
