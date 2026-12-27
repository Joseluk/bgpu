"""Writes `pkg/bgpu-metal/gen` from the sources of the objc2 crates.

    python tools/mtl-gen/gen.py REGISTRY                 writes the bindings
    python tools/mtl-gen/gen.py REGISTRY items FILE      writes what the program in `layout/` prints
    python tools/mtl-gen/gen.py REGISTRY check PRINTED   compares what it printed with the bindings

REGISTRY is the folder of cargo's with the unpacked crates. `check.sh` runs all three. `seeds.txt` names the classes and the
messages that are wanted; whatever enums and structs those need come too, each enum with all its constants.
"""

import re
import sys
from pathlib import Path

import proof
from blood import Types, ident, method_name, write
from crate import Crates

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[1] / "pkg" / "bgpu-metal" / "gen"
# Messages that the crates do not have as such, and what gives their numbers in `support.blood`.
EXTRA = {"alloc": "alloc", "isKindOfClass:": "kind", "respondsToSelector:": "responds", "newLibraryWithData:error:": "data", "UTF8String": "text"}
LETTERS = {"u64": "u", "i64": "i", "u32": "w", "i32": "n", "u8": "c", "bool": "b", "f32": "f", "f64": "d", "Ptr": "p"}


class Message:
    """One selector of one class or protocol."""

    def __init__(self, crates, types, owner, word):
        selector, *hints = word.split("|")
        self.owner, self.found = owner, crates.method(owner, selector)
        if not self.found:
            sys.exit(f"seeds.txt: {owner} has no {selector}")
        self.selector, self.is_class = self.found.selector, self.found.is_class
        slices = dict(h.split("=", 1) for h in hints)
        self.name = slices.pop("as", None) or method_name(self.selector)
        self.params = []
        for name, ty in self.found.params:
            self.params.append((ident(name), slices.pop(name) if name in slices else types.type(ty, owner)))
        if slices:
            sys.exit(f"seeds.txt: {owner} {selector} has no {', '.join(slices)}, but {self.found.params}")
        if self.found.has_error:
            self.params.append(("error_", "mut NSError"))
        # objc2 maps BOOL with an NSError out parameter to Result<(), Retained<NSError>>.
        if self.found.has_error and self.found.ret == "Result<(), Retained<NSError>>":
            self.ret = "bool"
        else:
            self.ret = types.type(self.found.ret, owner) if self.found.ret else None


class Bindings:
    def __init__(self, registry):
        self.c = Crates(registry)
        self.t = Types(self.c)
        self.messages, self.names = [], set()
        for line in (HERE / "seeds.txt").read_text(encoding="utf-8").splitlines():
            words = line.split()
            if not words or line.startswith("#"):
                continue
            if len(words) == 1:
                self.need(words[0])
            for word in words[1:]:
                m = Message(self.c, self.t, words[0], word)
                self.messages.append(m)
                self.need(m.owner)
                for ty in [t for _, t in m.params] + [m.ret or "u64"]:
                    self.need(re.sub(r"^mut |[\[\]]", "", ty))
        seen = [(m.owner, m.name) for m in self.messages]
        assert len(seen) == len(set(seen)), [x for x in seen if seen.count(x) > 1]
        self.selectors = sorted({m.selector for m in self.messages} | set(EXTRA))
        self.classes = sorted({m.owner for m in self.messages if m.is_class} | {"NSString", "CAMetalLayer"})
        self.enums = sorted(n for n in self.names if n in self.c.enums)
        self.structs = sorted(n for n in self.names if n in self.c.structs)
        self.objects = sorted(self.names - set(self.enums) - set(self.structs))
        self.shapes = {}

    def need(self, ty):
        ty = re.sub(r"^\[(.*); \d+\]$", r"\1", ty)
        if ty in LETTERS or ty in self.names:
            return
        if ty not in self.c.enums and ty not in self.c.structs and ty not in self.c.crate:
            sys.exit(f"seeds.txt: nothing is called {ty}")
        self.names.add(ty)
        if ty in self.c.structs:
            for _, inner in self.t.fields(ty):
                self.need(re.sub(r"^\[(.*); \d+\]$", r"\1", inner))

    def enum(self, name):
        raw = self.t.raw(name)
        text = f"@derive(Copy, Eq, Ord) @repr(transparent) pub struct {name} {{ pub raw: {raw} = 0 }}"
        for constant, value in self.c.enums[name][1].items():
            text += f"\npub const {name}.{constant}: {name} = {name} {{ raw: {self.c.value(value)} }}"
        if name in self.c.flags:
            text += f"\n@inline pub fn {name}.or(a: {name}, b: {name}) -> {name} {{ {name} {{ raw: a.raw | b.raw }} }}"
            text += f"\n/// Whether all of `b` is in `a`.\n@inline pub fn {name}.contains(a: {name}, b: {name}) -> bool {{ a.raw & b.raw == b.raw }}"
        return text

    def struct(self, name):
        fields = "".join(f"\n    pub {f}: {t} = {self.t.default(t)}" for f, t in self.t.fields(name))
        return f"@derive(Copy) @repr(C) pub struct {name} {{{fields}\n}}"

    def object(self, name):
        kind = "protocol" if name in self.c.is_protocol else "class"
        text = f"/// The {kind} `{name}`.\n@derive(Copy, Eq) @repr(transparent) pub struct {name} {{ pub raw: u64 = 0 }}"
        return text + f"\n@inline pub fn {name}.is_null(o: {name}) -> bool {{ o.raw == 0 }}"

    def lower(self, name, ty):
        """What C is given for a parameter: pairs of an expression and its type, and what has to be written before."""
        if ty.startswith("mut "):
            return [(f"mut {name}", ty)], ""
        if ty.startswith("["):
            return [(name, ty)], ""
        if ty in LETTERS and ty != "Ptr":
            return [(name, ty)], ""
        if ty == "Ptr":
            return [(f"{name}.addr", "u64")], ""
        if ty in self.c.enums:
            return [(f"{name}.raw", self.t.raw(ty))], ""
        if ty == "MTLTextureSwizzleChannels":
            return [(" | ".join(f"({name}.{c}.raw.to_u32() << {8 * i})" if i else f"{name}.{c}.raw.to_u32()" for i, c in enumerate(("red", "green", "blue", "alpha"))), "u32")], ""
        if ty in self.c.structs:
            words = self.t.words(ty)
            if words is not None:
                return [(f"{name}.{f}", t) for f, t in words], ""
            # C is given the address of a copy, which it may write to.
            return [(f"mut {name}_", f"mut {ty}")], f"let {name}_ = {name}\n    "
        return [(f"{name}.raw", "u64")], ""

    def shape(self, args, ret):
        """The op with these arguments and result, which all calls alike share."""
        def letter(ty):
            return LETTERS.get(ty) or re.sub(r"[^A-Za-z0-9]", "", ty.replace("mut ", "m").replace("[", "s"))
        parts = [letter(t) for _, t in args]
        name = "send" + ("_" if parts else "") + ("".join(parts) if all(len(p) == 1 for p in parts) else "_".join(parts)) + (f"_to_{letter(ret)}" if ret else "")
        params = "".join(f", {'@ptr ' if t.startswith('[') else 'mut ' if t.startswith('mut ') else ''}a{i}: {t.replace('mut ', '')}" for i, (_, t) in enumerate(args))
        self.shapes[name] = f"    @indirect fn {name}(fp: u64, to: u64, selector: u64{params})" + (f" -> {ret}" if ret else "")
        return name

    def call(self, m):
        before, args = "", []
        for name, ty in m.params:
            lowered, first = self.lower(name, ty)
            args += lowered
            before += first
        back = {None: None, "Ptr": "u64"}.get(m.ret, m.ret)
        wrap = "{}"
        if m.ret == "Ptr":
            wrap = "Ptr {{ addr: {} }}"
        elif m.ret and m.ret not in LETTERS:
            if m.ret in self.c.enums:
                back, wrap = self.t.raw(m.ret), m.ret + " {{ raw: {} }}"
            elif m.ret in self.c.structs and self.t.words(m.ret) and len(self.t.words(m.ret)) == 1:
                back, wrap = "u64", f"{m.ret} {{{{ {self.t.words(m.ret)[0][0]}: {{}} }}}}"
            elif m.ret not in self.c.structs:
                back, wrap = "u64", m.ret + " {{ raw: {} }}"
        op = self.shape(args, back)
        to = f"c.classes[{self.classes.index(m.owner)}]" if m.is_class else "o.raw"
        call = wrap.format(f"Msg.{op}(c.send, {to}, c.selectors[{self.selectors.index(m.selector)}]" + "".join(f", {a}" for a, _ in args) + ")")
        params = ([] if m.is_class else [f"o: {m.owner}"]) + ["c: Objc"] + [f"mut {n}: {t[4:]}" if t.startswith("mut ") else f"{n}: {t}" for n, t in m.params]
        sign = "+" if m.is_class else "-"
        ret = f" -> {m.ret}" if m.ret else ""
        body = f"{{\n    {before}{call}\n}}" if before else f"{{ {call} }}"
        return f"/// `{sign}[{m.owner} {m.selector}]`\n@inline pub fn {m.owner}.{m.name}({', '.join(params)}){ret} needs {{ Msg }} {body}"

    def write(self):
        OUT.mkdir(parents=True, exist_ok=True)
        for old in OUT.glob("*.blood"):
            old.unlink()
        write(OUT, "enums", "Enums and flags.", [self.enum(n) for n in self.enums])
        write(OUT, "structs", "Structs.", [self.struct(n) for n in self.structs])
        write(OUT, "objects", "Objects, each a type of its own that holds an address.", [self.object(n) for n in self.objects])
        write(OUT, "messages", "Messages.", [self.call(m) for m in self.messages])
        ops = "/// `objc_msgSend` with each list of arguments that is needed. `fp` is its address.\npub shareable extern service Msg {\n"
        write(OUT, "ops", "The C calls.", [ops + "\n".join(self.shapes[k] for k in sorted(self.shapes)) + "\n}"])
        lists = []
        for what, names in (("selectors", self.selectors), ("classes", self.classes)):
            items = "".join(f'\n        c"{n}",' for n in names)
            lists.append(f"/// The {what}, in the order `Objc.{what}` has them.\nconst {what.upper()}: u64 = {len(names)}\nfn {what[:-1] if what != 'classes' else 'class'}_names() -> [std.ffi.CStr; {len(names)}] {{\n    [{items}\n    ]\n}}")
        lists.append(f"/// Functions of the Objective-C runtime, and what it calls the messages and classes used here. The same for the whole process.\npub struct Objc {{\n    priv send: u64 = 0\n    priv selectors: [u64; {len(self.selectors)}] = [0; {len(self.selectors)}]\n    priv classes: [u64; {len(self.classes)}] = [0; {len(self.classes)}]\n    priv retain: u64 = 0\n    priv release: u64 = 0\n    priv pool_push: u64 = 0\n    priv pool_pop: u64 = 0\n}}")
        for selector, name in EXTRA.items():
            lists.append(f"@inline fn Objc.{name}_selector(c: Objc) -> u64 {{ c.selectors[{self.selectors.index(selector)}] }}")
        for name in ("NSString", "CAMetalLayer"):
            lists.append(f"/// The class itself.\n@inline pub fn {name}.class_(c: Objc) -> u64 {{ c.classes[{self.classes.index(name)}] }}")
        write(OUT, "names", "Names to look up.", lists)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    b = Bindings(sys.argv[1])
    what = sys.argv[2] if len(sys.argv) > 2 else "write"
    if what == "items":
        proof.items(b, Path(sys.argv[3]))
    elif what == "check":
        proof.check(b, Path(sys.argv[3]))
    else:
        b.write()


main()
