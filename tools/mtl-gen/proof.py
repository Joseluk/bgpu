"""Checks the bindings against the objc2 crates as Rust compiles them, and against the Objective-C runtime of a Mac.

`items` writes the list of what the program in `layout/` prints: the value of each constant, the layout of each struct, and
the types of each message, which it asks the runtime for. `check` compares that with the Blood text in
`pkg/bgpu-metal/gen`: its constants, its structs laid out as C does, and the types its methods take and give.
"""

import re
import sys

SIZES = {"u8": 1, "bool": 1, "u32": 4, "i32": 4, "f32": 4, "u64": 8, "i64": 8, "f64": 8, "Ptr": 8}
CODES = {"Q": "u64", "q": "i64", "I": "u32", "i": "i32", "C": "u8", "B": "bool", "f": "f32", "d": "f64"}


def path(b, name):
    return b.c.crate[name].removeprefix("objc2-").replace("-", "_") + "::" + name


def items(b, file):
    lines = [f'    number!("{n}.{k}", {path(b, n)}::{k});' for n in b.enums for k in b.c.enums[n][1]]
    # The fields of a few are private: only their size can be seen.
    for n in b.structs:
        fields = [f for f, _ in b.c.structs[n] if not f.startswith("_")]
        lines.append(f'    layout!("{n}", {path(b, n)}, {", ".join(fields)});' if fields else f'    println!("layout {n} {{}} {{}}", size_of::<{path(b, n)}>(), align_of::<{path(b, n)}>());')
    lines += [f'    message("{m.owner}", {str(m.is_class).lower()}, "{m.selector}");' for m in b.messages]
    parts = [lines[i:i + 200] for i in range(0, len(lines), 200)]
    text = "".join(f"#[allow(deprecated)]\nfn items_{i}() {{\n" + "\n".join(p) + "\n}\n" for i, p in enumerate(parts))
    file.write_text(text + "fn items() {\n" + "".join(f"    items_{i}();\n" for i in range(len(parts))) + "}\n", newline="\n")


def written(folder):
    """The constants, structs, enums and methods of the Blood text."""
    text = "\n".join(f.read_text(encoding="utf-8") for f in sorted(folder.glob("*.blood")))
    constants = {n: int(v) for n, v in re.findall(r"^pub const (\w+\.\w+): \w+ = \w+ \{ raw: (-?\d+) \}", text, re.M)}
    scalars = dict(re.findall(r"^@derive\(Copy, Eq, Ord\) @repr\(transparent\) pub struct (\w+) \{ pub raw: (\w+) = 0 \}", text, re.M))
    objects = set(re.findall(r"^@derive\(Copy, Eq\) @repr\(transparent\) pub struct (\w+) \{ pub raw: u64 = 0 \}", text, re.M))
    structs = {n: re.findall(r"pub \w+: (.*?) = ", body) for n, body in re.findall(r"^@derive\(Copy\) @repr\(C\) pub struct (\w+) \{\n(.*?)^\}", text, re.M | re.S)}
    methods = {}
    for sign, owner, selector, rest, ret in re.findall(r"^/// `([+-])\[(\w+) ([^\]]*)\]`\n@inline pub fn \w+\.\w+\((.*?)\)(?: -> (\w+))? needs", text, re.M):
        params = [p.split(": ", 1) for p in rest.split(", ")]
        methods[owner, sign + selector] = [("mut " if n.startswith("mut ") else "") + t for n, t in params if n not in ("o", "c")], ret or None
    return constants, scalars, objects, structs, methods


def measure(ty, structs, scalars):
    """Size and alignment as C has them."""
    array = re.fullmatch(r"\[(.*); (\d+)\]", ty)
    if array:
        size, align = measure(array[1], structs, scalars)
        return size * int(array[2]), align
    if ty in structs:
        size, align, _ = lay_out(structs[ty], structs, scalars)
        return size, align
    size = SIZES[scalars.get(ty, ty)]
    return size, size


def lay_out(fields, structs, scalars):
    at, most, offsets = 0, 1, []
    for ty in fields:
        size, align = measure(ty, structs, scalars)
        at = (at + align - 1) // align * align
        offsets.append(at)
        at += size
        most = max(most, align)
    return (at + most - 1) // most * most, most, offsets


def tokens(text):
    """The types in an encoding, without the numbers after each."""
    out, i = [], 0
    while i < len(text):
        start = i
        while text[i] in "rnNoORV^A":
            i += 1
        if text[i] in "{(":
            depth = 0
            while True:
                depth += (text[i] in "{(") - (text[i] in "})")
                i += 1
                if depth == 0:
                    break
        elif text[i:i + 2] == "@?":
            i += 2
        elif text[i:i + 2] == '@"':
            i = text.index('"', i + 2) + 1
        else:
            i += 1
        out.append(text[start:i].lstrip("rnNoORV"))
        while i < len(text) and (text[i].isdigit() or text[i] == "-"):
            i += 1
    return out


def scalars_of(ty, structs, scalars):
    array = re.fullmatch(r"\[(.*); (\d+)\]", ty)
    if array:
        return scalars_of(array[1], structs, scalars) * int(array[2])
    if ty in structs:
        return [x for f in structs[ty] for x in scalars_of(f, structs, scalars)]
    return [scalars.get(ty, ty)]


def agrees(ours, code, structs, scalars, objects):
    if code == "v":
        return ours is None
    if ours is None:
        return False
    if code[0] in "@#":
        # What an array holds has no type of its own here.
        return ours in objects or ours in ("Ptr", "u64")
    if code[0] in "^*":
        return ours == "Ptr" or ours.startswith(("[", "mut "))
    if code[0] == "{":
        inside = re.sub(r"\{[^={}]*=", "", code).replace("}", "").replace("{", "")
        return ours in structs and [CODES.get(c) for c in inside] == scalars_of(ours, structs, scalars)
    return CODES.get(code) == scalars.get(ours, ours)


def check(b, printed):
    from gen import OUT
    constants, scalars, objects, structs, methods = written(OUT)
    wrong, seen, absent = [], {"constant": 0, "layout": 0, "message": 0}, []
    for line in printed.read_text(encoding="utf-8").splitlines():
        what, *rest = line.split(" ")
        if what == "constant":
            if constants.pop(rest[0], None) != int(rest[1]):
                wrong.append(line)
        elif what == "layout":
            size, align, offsets = lay_out(structs[rest[0]], structs, scalars)
            theirs = [int(x) for x in rest[1:]]
            if theirs[:2] != [size, align] or theirs[2:] and theirs[2:] != offsets:
                wrong.append(f"{line}, ours {size} {align} {offsets}")
        elif what == "message":
            owner, selector, source, code = rest[0], rest[1], rest[2], " ".join(rest[3:])
            params, ret = methods.pop((owner, selector))
            if code == "?":
                absent.append(f"{owner} {selector}")
                continue
            types = tokens(code)
            if len(types) != len(params) + 3 or not all(agrees(o, t, structs, scalars, objects) for o, t in zip([ret, *params], [types[0], *types[3:]])):
                wrong.append(f"{line}, ours {params} {ret}")
        else:
            continue
        seen[what] += 1
    for x in wrong:
        print("wrong:", x)
    for x in absent:
        print("this Mac does not say:", x)
    if constants or methods:
        print("not printed:", *constants, *methods)
    print(f"{seen['constant']} constants, {seen['layout']} structs, {seen['message']} messages the runtime has the types of; {len(absent)} it does not; {len(wrong)} wrong")
    sys.exit(bool(wrong or constants or methods))
