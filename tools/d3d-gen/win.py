"""Reads the sources of the `windows` crate: constants, structs, interfaces with their tables, and functions.

Types are tuples: ("name", N), ("ptr", T, writable) or ("array", T, n).
"""

import re
from pathlib import Path

MODULES = """
Graphics/Direct3D12 Graphics/Dxgi Graphics/Dxgi/Common Graphics/Direct3D Graphics/Direct3D/Fxc Graphics/Direct3D/Dxc
Graphics/DirectComposition Graphics/Gdi Foundation Security Devices/Display Devices/DeviceAndDriverInstallation
System/Diagnostics/Debug System/Kernel System/Performance System/Threading System/LibraryLoader UI/WindowsAndMessaging
Graphics/Direct2D/Common System/Com
""".split()

SCALARS = {"u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "f32", "f64", "usize", "isize", "bool"}

# What the generated code takes from `windows_core`, which the other modules build on.
CORE = {"BOOL", "HRESULT", "GUID", "PCSTR", "PSTR", "PCWSTR", "PWSTR", "IUnknown", "c_void"}


def split(text):
    """Splits at the commas outside any bracket."""
    out, depth, part = [], 0, ""
    for i, c in enumerate(text):
        if c in "(<[{":
            depth += 1
        elif c in ")]}" or c == ">" and text[i - 1] not in "-=":
            depth -= 1
        if c == "," and depth == 0:
            out.append(part.strip())
            part = ""
        else:
            part += c
    return out + [part.strip()] if part.strip() else out


def parse_type(text):
    text = text.strip()
    if text.startswith("*"):
        kind, rest = re.match(r"\*\s*(const|mut)\s+(.*)", text, re.S).groups()
        return ("ptr", parse_type(rest), kind == "mut")
    if text.startswith("["):
        inner, count = re.match(r"\[(.*);\s*(\w+)\]$", text, re.S).groups()
        return ("array", parse_type(inner), int(count))
    wrapped = re.match(r"(?:core::mem::ManuallyDrop|core::option::Option|Option|windows_core::OutRef|windows_core::Ref)<(.*)>$", text, re.S)
    if wrapped:
        return parse_type(wrapped[1])
    return ("name", re.sub(r"\s", "", text).split("::")[-1])


class Windows:
    def __init__(self, folder):
        self.constants = {}  # name -> (type, text of the value)
        self.newtypes = {}   # name -> the scalar or pointer inside
        self.structs = {}    # name -> [(field, type)]
        self.unions = set()
        self.packed = {}
        self.interfaces = {}  # name -> {"iid", "bases": oldest first, "table": [(method, args, ret)], "calls": {...}}
        self.functions = {}  # name -> (dll, [(name, type)], ret)
        self.optional = {}   # name -> the arguments that may be null
        self.callbacks = set()
        self.aliases = {}
        self.modules = {}    # name -> module
        self.features = {}   # name -> features its table needs
        f32 = ("name", "f32")
        self.structs["Matrix3x2"] = [(f, f32) for f in ("M11", "M12", "M21", "M22", "M31", "M32")]
        self.structs["Matrix4x4"] = [(f"M{i}{j}", f32) for i in range(1, 5) for j in range(1, 5)]
        self.modules.update(Matrix3x2="numerics", Matrix4x4="numerics")
        for module in MODULES:
            self.read(module, (Path(folder) / "src/Windows/Win32" / module / "mod.rs").read_text(encoding="utf-8"))

    def read(self, module, text):
        # Items for 32-bit x86 have twins for the rest.
        text = re.sub(r'(?:#\[repr[^\n]*\n)?#\[cfg\((?:target_arch = "x86"|target_pointer_width = "32")\)\]\n(?:#\[[^\n]*\n)*(?:pub (?:struct|union) \w+ \{.*?\n\}|impl [^\n]*\{.*?\n\}|pub [^\n]*;)\n', "", text, flags=re.S)

        def own(name):
            self.modules[name] = module

        for name, ty, value in re.findall(r"^pub const (\w+): ([^=]+?) = (.*);$", text, re.M):
            self.constants.setdefault(name, (parse_type(ty)[1], value))
            own(name)
        for name, inner in re.findall(r"^pub struct (\w+)\(pub ([^)]+)\);$", text, re.M):
            self.newtypes[name] = parse_type(inner)
            own(name)
        for attributes, kind, name, body in re.findall(r"((?:^#\[[^\n]*\n)*)^pub (struct|union) (\w+) \{\n(.*?)^\}", text, re.M | re.S):
            if name.endswith("_Vtbl"):
                self.read_table(name[:-5], body)
                continue
            self.structs[name] = [(f.removeprefix("r#"), parse_type(t)) for f, t in re.findall(r"^    pub ([\w#]+): (.*),$", body, re.M)]
            packed = re.search(r"packed\((\d+)\)", attributes)
            if packed:
                self.packed[name] = int(packed[1])
            if kind == "union":
                self.unions.add(name)
            own(name)
        for args in re.findall(r"^windows_core::imp::define_interface!\((.*)\);$", text, re.M):
            name, _, *iid = split(args)
            self.interfaces.setdefault(name, {}).update(iid=int(iid[0].replace("_", ""), 16) if iid else 0)
            self.interfaces[name].setdefault("bases", [])
            own(name)
        for args in re.findall(r"^windows_core::imp::interface_hierarchy!\((.*)\);$", text, re.M):
            name, *bases = [a.split("::")[-1] for a in split(args)]
            self.interfaces[name]["bases"] = bases
        for name, body in re.findall(r"^impl (\w+) \{\n(.*?)^\}", text, re.M | re.S):
            if name in self.interfaces:
                self.interfaces[name]["calls"] = self.read_calls(body)
        for dll, name, args, ret in re.findall(r'^    windows_core::link!\("([\w.-]+)" "system" fn (\w+)\((.*?)\)(?: -> ([^;]*?))?\);$', text, re.M):
            params = [a.split(" : ", 1) for a in split(args)]
            self.functions[name] = (dll, [(n.removeprefix("r#"), parse_type(t)) for n, t in params if n != "..."], parse_type(ret) if ret else None)
            own(name)
        for name, params in re.findall(r"^pub unsafe fn (\w+)(?:<[^(]*>)?\((.*?)\)(?: ->[^\n]*)?(?: \{)?$", text, re.M):
            self.optional[name] = {p.split(": ", 1)[0].removeprefix("r#") for p in split(params) if p.split(": ", 1)[1].startswith("Option<")}
        for name in re.findall(r"^pub type (\w+) = Option<unsafe extern", text, re.M):
            self.callbacks.add(name)
            own(name)
        for name, ty in re.findall(r"^pub type (\w+) = ((?!Option<unsafe)[^;]*);$", text, re.M):
            self.aliases[name] = parse_type(ty)
            own(name)

    def read_table(self, name, body):
        table = []
        for feature, method, args, ret in re.findall(r'((?:^    #\[cfg[^\n]*\n)*)^    pub (\w+): unsafe extern "system" fn\((.*?)\)(?: -> ([^\n]*))?,$', body, re.M):
            self.features.setdefault(name, set()).update(re.findall(r'"(\w+)"', feature))
            types = [parse_type(a) for a in split(args)]
            assert types[0] == ("ptr", ("name", "c_void"), True), (name, method)
            table.append((method, types[1:], parse_type(ret) if ret else None))
        self.interfaces.setdefault(name, {})["table"] = table

    def read_calls(self, body):
        """What the crate's safe-looking wrapper of each method makes of its arguments.

        method -> {"params": {name: type text}, "ret": text, "args": [expression for each argument], "checked": bool}
        """
        calls = {}
        for method, generics, params, ret, code in re.findall(
                r"^    pub unsafe fn (\w+)(<[^(]*>)?\(&self(?:, )?(.*?)\)(?: -> ([^\n]*?))?(?: \{)?\n(.*?)^    \}", body, re.M | re.S):
            bounds = dict(re.findall(r"^        (\w+): windows_core::Param<(.*)>,$", code, re.M))
            typed = {}
            for p in split(params):
                n, t = p.split(": ", 1)
                typed[n.removeprefix("r#")] = bounds.get(t, t)
            call = re.search(r"windows_core::Interface::vtable\(self\)\." + re.escape(method) + r"\)\((.*)\)", code, re.S)
            args, depth = "", 0
            for c in call[1] + ")":
                depth += c == "("
                depth -= c == ")"
                if depth < 0:
                    break
                args += c
            calls[method] = {
                "params": typed, "ret": ret, "args": split(args)[1:], "generic": "T: windows_core::Interface" in code,
                "generics": generics, "checked": bool(re.search(r"\)\.(ok\(\)|map\(|and_then\()", code)),
            }
        return calls

    def scalar(self, name):
        """The scalar `name` is in C, or None if it is a struct."""
        if name in SCALARS:
            return name
        if name in ("PCSTR", "PSTR", "PCWSTR", "PWSTR", "IUnknown") or name in self.interfaces or name in self.callbacks:
            return "u64"
        if name in ("BOOL", "HRESULT"):
            return "i32"
        if name in self.aliases:
            return self.scalar(self.aliases[name][1]) if self.aliases[name][0] == "name" else "u64"
        if name in self.newtypes:
            inner = self.newtypes[name]
            return "u64" if inner[0] == "ptr" else self.scalar(inner[1])
        return None

    def layout(self, ty):
        """The size and alignment of a type on 64-bit Windows."""
        if ty[0] == "ptr":
            return 8, 8
        if ty[0] == "array":
            size, align = self.layout(ty[1])
            return size * ty[2], align
        if ty[1] == "GUID":
            return 16, 4
        scalar = self.scalar(ty[1])
        if scalar:
            size = {"usize": 8, "isize": 8, "bool": 1}.get(scalar) or int(scalar[1:]) // 8
            return size, size
        size, align, _ = self.offsets(ty[1])
        return size, align

    def offsets(self, name):
        at, align, out = 0, 1, []
        for _, ty in self.structs[name]:
            size, a = self.layout(ty)
            a = min(a, self.packed.get(name, 16))
            align = max(align, a)
            start = 0 if name in self.unions else (at + a - 1) // a * a
            out.append(start)
            at = max(at, start + size)
        return (at + align - 1) // align * align, align, out
