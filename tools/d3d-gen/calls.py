"""Writes the calls: each method of each interface through its table, and each function of a library through its address.

What a method asks for comes from the wrapper the `windows` crate has for it: which arguments may be null, which are a list
with its length, which one is the result, and whether the code it answers is an error.
"""

import re

from blood import ident, snake
from win import parse_type

CLAUSE = "needs { D3d, Table }"
COUNT = "needs { Unknown, Table }"

# In Blood `make_*` promises a constructor.
RENAMED = {"MakeResident": "request_residency", "MakeWindowAssociation": "associate_window"}


class Argument:
    """One argument of the C function: what the call declares, what the wrapper takes for it, and what it passes on."""

    def __init__(self, declare, take, give, before=()):
        self.declare, self.take, self.give, self.before = declare, take, give, before


class Ops:
    def __init__(self, win, names):
        self.win, self.names = win, names
        self.lines = []

    def add(self, name, arguments, ret):
        params = "".join(f", {a.declare}" for a in arguments)
        self.lines.append(f"    @indirect fn {name}(fp: u64{params}){f' -> {ret}' if ret else ''}")

    def services(self):
        head = "/// Every method and function as a C call through `fp`. The wrappers call these; so may you, with an address of your own.\n"
        yield """/// The three methods every object has, and the one of `ISwapChainPanelNative`.
pub shareable extern service Unknown {
    @indirect fn query_interface(fp: u64, object: u64, iid: GUID, mut out: u64) -> HRESULT
    @indirect fn add_ref(fp: u64, object: u64) -> u32
    @indirect fn release(fp: u64, object: u64) -> u32
    @indirect fn set_swap_chain(fp: u64, panel: u64, swap_chain: IDXGISwapChain1) -> HRESULT
}"""
        yield head + "pub shareable extern service D3d {\n" + "\n".join(self.lines) + "\n}"

    def by_value(self, name, ty, as_bool=True):
        """An argument C takes in a register. Two of `bool` side by side would be easy to swap, so those stay numbers."""
        kind = self.names.type(ty)
        if ty == ("name", "BOOL") and as_bool:
            return Argument(f"{name}: i32", f"{name}: bool", f"if {name} {{ 1i32 }} else {{ 0i32 }}")
        if ty == ("name", "LUID"):
            return Argument(f"{name}: u64", f"{name}: LUID", f"{name}.bits()")
        # On 64-bit Windows a struct that is not the size of a register goes by the address of a copy.
        assert not self.names.is_struct(ty) or self.win.layout(ty)[0] not in (1, 2, 4, 8), (name, ty)
        return Argument(f"{name}: {kind}", f"{name}: {kind}", name)

    def pointer(self, name, ty, optional):
        """A pointer to one thing, or to several whose number is another argument."""
        inner, writable = ty[1], ty[2]
        if optional or inner == ("name", "c_void") or inner[0] == "array":
            return Argument(f"{name}: Ptr", f"{name}: Ptr", name)
        kind = self.names.type(inner)
        if writable:
            return Argument(f"mut {name}: {kind}", f"mut {name}: {kind}", f"mut {name}")
        if self.names.is_struct(inner):
            return Argument(f"{name}: {kind}", f"{name}: {kind}", name)
        return Argument(f"@ptr {name}: [{kind}]", f"{name}: [{kind}]", name)

    def finish(self, lines, head, fp, op, this, arguments, ret, result, checked):
        """The wrapper: `result` is (type, expression) if the function hands something back through an argument."""
        given = ", ".join([fp] + this + [a.give for a in arguments])
        call = f"D3d.{op}({given})"
        before = [line for a in arguments for line in a.before]
        answer = result[0] if result else self.names.type(ret) if ret and not checked else None
        if answer and not result and ret == ("name", "BOOL"):
            answer, call = "bool", f"{call} != 0"
        clause = CLAUSE.replace("Table", "Table, At") if "At." in given else CLAUSE
        out = f"{head}{f' -> {answer}' if answer else ''} {clause}{' fails { Error }' if checked else ''} {{"
        body = before + ([f"Error.check({call})?"] if checked else [f"let _ = {call}" if ret and result else call])
        if result:
            body.append(result[1])
        if len(body) == 1 and len(out) + len(body[0]) < 200:
            lines.append(f"{out} {body[0]} }}")
        else:
            lines.append(out + "\n" + "".join(f"    {b}\n" for b in body) + "}")


def interfaces(win, wanted, ops, guid):
    names = ops.names
    for name in sorted(wanted.types & set(win.interfaces)):
        interface = win.interfaces[name]
        if "table" not in interface:
            continue
        bases = [b for b in interface["bases"] if b in win.interfaces]
        com = "IUnknown" in interface["bases"]
        slot = (3 if com else 0) + sum(len(win.interfaces[b]["table"]) for b in bases)
        doc = f"/// `{name}`." if com else f"/// `{name}`, which is no COM object: it has no count of references."
        lines = [f"{doc}\n@derive(Copy, Eq) @repr(transparent) pub struct {name} {{ pub raw: u64 = 0 }}\n@inline pub fn {name}.is_null(x: {name}) -> bool {{ x.raw == 0 }}"]
        if com:
            lines.append(f"pub const {name}.IID: GUID = {guid(interface['iid'])}\n"
                         f"impl Interface for {name} {{ fn iid() -> GUID {{ {name}.IID }} fn from_raw(raw: u64) -> {name} {{ {name} {{ raw }} }} }}\n"
                         f"/// Gives up one reference, and answers how many are left.\n@inline pub fn {name}.release(x: {name}) -> u32 {COUNT} {{ release_object(x.raw) }}\n"
                         f"/// Counts one more reference, to be released like the first.\n@inline pub fn {name}.add_ref(x: {name}) -> u32 {COUNT} {{ add_object_ref(x.raw) }}\n"
                         f"/// `QueryInterface`: the same object as another interface, with a reference of its own.\n@inline pub fn {name}.cast<T: Interface>(x: {name}) -> T {COUNT} fails {{ Error }} {{ query_interface(x.raw)? }}\n"
                         f"/// The same reference as an `IUnknown`.\n@inline pub fn {name}.as_unknown(x: {name}) -> IUnknown {{ IUnknown {{ raw: x.raw }} }}")
        for base in bases:
            short = snake(re.sub(r"^I(D3D12|DXGI|DComposition|D3D|Dxc)?", "", base))
            lines.append(f"/// The same reference as an `{base}`.\n@inline pub fn {name}.as_{short}(x: {name}) -> {base} {{ {base} {{ raw: x.raw }} }}")
        seen = {}
        for i, (method, args, ret) in enumerate(interface["table"]):
            seen[method] = seen.get(method, 0) + 1
            suffix = f"_{seen[method]}" if seen[method] > 1 else ""
            method_name = ident(RENAMED.get(method) or snake(method) + suffix)
            op = f"{name.lower()}_{snake(method)}{suffix}"
            call = interface["calls"].get(method)
            assert call and len(call["args"]) == len(args), (name, method, call, args)
            arguments, result = translate(ops, args, call)
            checked = ret == ("name", "HRESULT") and call["checked"]
            this = Argument("this: u64", None, None)
            ops.add(op, [this] + arguments, names.type(ret) if ret else None)
            generic = "<T: Interface>" if result and result[0] == "T" else ""
            takes = "".join(f", {t}" for t in [a.take for a in arguments if a.take])
            lines.append(f"/// `{name}::{method}`.")
            head = f"@inline pub fn {name}.{method_name}{generic}(self_: {name}{takes})"
            ops.finish(lines, head, f"Table.slot(self_.raw, {slot + i})", op, ["self_.raw"], arguments, ret, result, checked)
        yield "\n".join(lines)


def translate(ops, args, call):
    """The arguments of one method, and its result if that comes through one of them."""
    out, result = [], None
    params = call["params"]
    for ty, expression in zip(args, call["args"]):
        name = re.search(r"\b(?:r#)?(\w+)", expression.replace("core::mem::transmute", "").replace("&mut ", "").replace("core::mem::", "").lstrip("(&"))[1]
        name_ = ident(name)
        text = params.get(name, "")
        if expression == "&T::IID":
            out.append(Argument("iid: GUID", None, "T.iid()"))
        elif name == "result__":
            assert ty[0] == "ptr", (args, call)
            generic = call["generic"]
            wrapped = re.fullmatch(r"windows_core::Result<(.*)>", call["ret"] or "")
            kind = "T" if generic and ty[1][0] == "ptr" else ops.names.type(parse_type(wrapped[1] if wrapped else call["ret"]))
            if ty[1][0] == "ptr" and (kind == "T" or kind in ops.win.interfaces):
                out.append(Argument("mut out: u64", None, "mut out", ["let out: u64 = 0"]))
                result = ("T", "T.from_raw(out)") if kind == "T" else (kind, f"{kind} {{ raw: out }}")
            else:
                inner = ty[1]
                zero = ops.names.default(inner)
                bool_ = inner == ("name", "BOOL")
                out.append(Argument(f"mut out: {ops.names.type(inner)}", None, "mut out", [f"let out: {ops.names.type(inner)} = {zero}"]))
                result = ("bool", "out != 0") if bool_ else (ops.names.type(inner), "out")
        elif ".len()" in expression:
            width = ops.names.type(ty)
            out.append(Argument(f"{name}_len: {width}", None, f"{name_}.len(){'' if width == 'u64' else f'.to_{width}()'}"))
        elif ".as_ptr()" in expression:
            element = re.search(r"&(mut )?\[(.*?)(?:; \d+)?\]", text)
            kind = ops.names.type(parse_type(element[2]))
            mut = "mut " if element[1] else ""
            if text.startswith("Option<") and kind == "RECT":
                # No areas means everything, which the debug layer only believes of a null address.
                out.append(Argument(f"{name_}: Ptr", f"{name_}: [{kind}]", f"if {name_}.is_empty() {{ Ptr {{}} }} else {{ At.rect_slice({name_}) }}"))
                continue
            out.append(Argument(f"@ptr {mut}{name_}: [{kind}]", f"{mut}{name_}: [{kind}]", f"{mut}{name_}"))
        elif ty[0] == "ptr" and ty[1] == ("name", "c_void") and parse_type(text)[1] in list(ops.win.interfaces) + ["IUnknown"]:
            kind = parse_type(text)[1]
            out.append(Argument(f"{name_}: {kind}", f"{name_}: {kind}", name_))
        elif ty[0] == "ptr" and ty[1][0] == "ptr" and re.search(r"Option<(?:\*mut )?\w+(::\w+)*", text) and parse_type(re.sub(r"^(Option<)?\*(mut|const) ", "", text).rstrip(">").removeprefix("Option<"))[1] in ops.win.interfaces:
            kind = parse_type(re.sub(r"^(Option<)?\*(mut|const) ", "", text).rstrip(">").removeprefix("Option<"))[1]
            if text.startswith("*const"):
                out.append(Argument(f"@ptr {name_}: [{kind}]", f"{name_}: [{kind}]", name_))
                continue
            out.append(Argument(f"mut {name_}: {kind}", f"mut {name_}: {kind}", f"mut {name_}"))
        elif ty[0] == "ptr" and ty[1][0] == "ptr" and ty[2]:
            out.append(Argument(f"mut {name_}: Ptr", f"mut {name_}: Ptr", f"mut {name_}"))
        elif ty[0] == "ptr":
            out.append(ops.pointer(name_, ty, text.startswith("Option<")))
        else:
            out.append(ops.by_value(name_, ty, args.count(ty) == 1))
    return out, result


def functions(win, wanted, ops):
    names = ops.names
    libraries = {}
    for name in sorted(wanted.functions):
        libraries.setdefault(win.functions[name][0], []).append(name)
    for dll, functions_ in libraries.items():
        table = re.sub(r"[-_]\d*", "", dll.removesuffix(".dll").removesuffix(".drv")).capitalize() + "Dll"
        fields = "\n".join(f"    pub {snake(f)}_fp: u64 = 0" for f in functions_)
        fill = "\n".join(f'        {snake(f)}_fp: function(library, c"{f}"),' for f in functions_)
        lines = [f"/// The functions of `{dll}`: an address each, zero for one this version of it has not.\n@derive(Copy) pub struct {table} {{\n    pub library: u64 = 0\n{fields}\n}}\n"
                 f"/// Loads `{dll}` from the system's folder, or the program's.\npub fn {table}.load() -> {table} needs {{ Library, Table, At }} fails {{ LoadError }} {{ {table}.load_from(\"{dll}\")? }}\n"
                 f"/// The same from a library of your choice.\npub fn {table}.load_from(path: str) -> {table} needs {{ Library, Table, At }} fails {{ LoadError }} {{\n"
                 f"    let library = open(path)?\n    {table} {{\n        library,\n{fill}\n    }}\n}}\n"
                 f"/// Unloads the library. Nothing it made may exist any longer.\npub fn {table}.close(x: {table}) needs {{ Library }} {{ close_library(x.library) }}"]
        for name in functions_:
            _, params, ret = win.functions[name]
            optional = win.optional.get(name, set())
            arguments, result, generic = [], None, ""
            for i, (param, ty) in enumerate(params):
                p = ident(param)
                following = params[i + 1][1] if i + 1 < len(params) else None
                if ty == ("ptr", ("name", "GUID"), False) and following == ("ptr", ("ptr", ("name", "c_void"), True), True):
                    arguments.append(Argument("iid: GUID", None, "T.iid()"))
                    generic = "<T: Interface>"
                elif generic and ty == ("ptr", ("ptr", ("name", "c_void"), True), True):
                    arguments.append(Argument("mut out: u64", None, "mut out", ["let out: u64 = 0"]))
                    result = ("T", "T.from_raw(out)")
                elif ty == ("ptr", ("ptr", ("name", "c_void"), True), True):
                    arguments.append(Argument(f"mut {p}: ID3DBlob", f"mut {p}: ID3DBlob", f"mut {p}"))
                elif ty[0] == "ptr":
                    arguments.append(ops.pointer(p, ty, param in optional))
                else:
                    arguments.append(ops.by_value(p, ty, [t for _, t in params].count(ty) == 1))
            op = f"function_{snake(name)}"
            checked = ret == ("name", "HRESULT")
            ops.add(op, arguments, names.type(ret) if ret else None)
            takes = "".join(f", {a.take}" for a in arguments if a.take)
            lines.append(f"/// `{name}`. The library must have it.")
            ops.finish(lines, f"pub fn {table}.{snake(name)}{generic}(self_: {table}{takes})", f"self_.{snake(name)}_fp", op, [], arguments, ret, result, checked)
        yield "\n".join(lines).replace("needs { D3d, Table }", "needs { D3d }")
