"""Reads the generated sources of the `ash` crate into plain Python values.

ash's generator writes very regular Rust, so patterns over the text are enough: nothing here is a Rust parser.
"""

import re
from pathlib import Path

PRIMITIVES = {"u8": 1, "i8": 1, "u16": 2, "u32": 4, "i32": 4, "c_int": 4, "f32": 4, "u64": 8, "i64": 8, "f64": 8, "usize": 8, "c_char": 1}

# What the platform headers call their types. Handles of the operating system are plain numbers.
PLATFORM = {
    "HANDLE": "u64", "HINSTANCE": "u64", "HWND": "u64", "HMONITOR": "u64", "DWORD": "u32", "LPCWSTR": "*const u16",
    "Window": "u64", "RROutput": "u64", "VisualID": "u32", "xcb_window_t": "u32", "xcb_visualid_t": "u32",
    "zx_handle_t": "u32", "GgpStreamDescriptor": "u32", "GgpFrameToken": "u64", "IOSurfaceRef": "*mut c_void",
    "MTLBuffer_id": "*mut c_void", "MTLCommandQueue_id": "*mut c_void", "MTLDevice_id": "*mut c_void",
    "MTLSharedEvent_id": "*mut c_void", "MTLTexture_id": "*mut c_void", "Packed24_8": "u32", "RemoteAddressNV": "c_void",
    "SampleMask": "u32", "Bool32": "u32", "Flags": "u32", "Flags64": "u64", "DeviceSize": "u64", "DeviceAddress": "u64",
    }
OPAQUE = {
    "Display", "xcb_connection_t", "wl_display", "wl_surface", "_screen_buffer", "_screen_context", "_screen_window",
    "SECURITY_ATTRIBUTES", "ANativeWindow", "AHardwareBuffer", "CAMetalLayer", "IDirectFB", "IDirectFBSurface",
}


class Ash:
    """Every type, constant and function of ash, in the order of its sources."""

    def __init__(self, root):
        self.root = Path(root)
        self.text = {f.stem: f.read_text(encoding="utf-8") for f in (self.root / "src/vk").glob("*.rs")}
        self.constants = {}
        self.handles = {}
        self.wraps = {}
        self.values = {}
        self.structs = {}
        self.unions = set()
        self.tags = {}
        self.slices = {}
        self.functions = {}
        self.groups = []
        self.names = {}
        self.aliases = dict(re.findall(r"^pub type (\w+)(?:<'a>)?\s*=\s*(\w+)(?:<'a>)?;", self.text["aliases"], re.M))
        self._constants()
        self._wrappers()
        self._structs()
        self._functions()

    def _number(self, text):
        text = text.strip()
        if "*" in text:
            a, b = text.split("*")
            return self._number(a) * self._number(b)
        if text in ("!0", "!1", "!2"):
            return ~int(text[1])
        if text in self.constants:
            return self.constants[text][1]
        text = re.sub(r"_|(?<=\d)(usize|u32)$", "", text)
        return float(text) if "." in text else int(text, 0)

    def _constants(self):
        for name, ty, value in re.findall(r"^pub const (\w+): (\w+) = ([^;]+);", self.text["constants"], re.M):
            self.constants[name] = (ty, self._number(value))
        for name, value in re.findall(r"^pub const (\w+_SPEC_VERSION): u32 = ([^;]+);", self.text["extensions"], re.M):
            self.constants[name] = ("u32", self._number(value))
        header = re.search(r"HEADER_VERSION: u32 = (\d+);", self.text["definitions"]).group(1)
        self.constants["HEADER_VERSION"] = ("u32", int(header))
        for name, value in re.findall(r'^pub const (\w+_NAME): &CStr\s*=\s*[^"]*b"([^"\\]+)\\0"', self.text["extensions"], re.M):
            self.names[name] = value

    def _wrappers(self):
        """Enums and flags: a number in a struct, with associated constants from several files."""
        for name, kind in re.findall(r"(?:handle_nondispatchable|define_handle)\s*!\s*\(\s*(\w+)\s*,\s*(\w+)", self.text["definitions"]):
            self.handles[name] = kind
        transparent = re.compile(r"#\[repr\(transparent\)\](?:\s*#\[[^\n]*\n)*\s*pub struct (\w+)\(pub\(crate\) (\w+)\);")
        for file in ("enums", "bitflags", "definitions"):
            for name, ty in transparent.findall(self.text[file]):
                self.wraps[name] = (PLATFORM.get(ty, ty), f"vk_bitflags_wrapped!({name}," in self.text[file])
                self.values[name] = {}
        for file in ("enums", "bitflags", "extensions", "feature_extensions"):
            for name, body in re.findall(r"^impl (\w+) \{\n(.*?)^\}", self.text[file], re.M | re.S):
                if name not in self.values:
                    continue
                for const, value in re.findall(r"pub const (\w+): Self\s*=\s*(Self[^;]+);", body):
                    self.values[name][const] = value
        for name, consts in self.values.items():
            for const in consts:
                self._value(consts, const)
        for name, value in self._video_enums():
            self.wraps.setdefault(name, ("u32", False))
            self.values.setdefault(name, {}).update(value)

    def _value(self, consts, const):
        value = consts[const]
        if isinstance(value, str):
            number = re.fullmatch(r"Self\((.*)\)", value, re.S)
            value = self._number(number.group(1)) if number else self._value(consts, value.removeprefix("Self::"))
            consts[const] = value
        return value

    def _video_enums(self):
        """The enums of the video headers that Vulkan's own structs hold by value."""
        used = set(re.findall(r"pub \w+: (StdVideo\w+),", self.text["definitions"]))
        native = self.text["native"]
        for name in sorted(used):
            alias = re.search(rf"^pub use self::(\w+) as {name};|^pub type {name} = ([\w:]+);", native, re.M)
            assert alias, name
            found = re.findall(rf"^pub const {name}_(\w+): {name}\s*=\s*(\d+);", native, re.M)
            yield name, {const: int(value) for const, value in found}

    def _structs(self):
        source = self.text["definitions"]
        item = re.compile(r"#\[repr\(C\)\]\n((?:#\[[^\n]*\n)*)pub (struct|union) (\w+)(?:<'a>)? \{\n(.*?)^\}", re.M | re.S)
        for attributes, kind, name, body in item.findall(source):
            body = re.sub(r"^\s*#\[doc[^\n]*\n", "", body, flags=re.M)
            fields = re.findall(r"pub (\w+):\s*(.*?),\n", body, re.S)
            self.structs[name] = [(f, self.type_of(re.sub(r"\bSelf\b", name, t))) for f, t in fields if f != "_marker"]
            if kind == "union":
                self.unions.add(name)
        for name, tag in re.findall(r"TaggedStructure for (\w+)(?:<'a>|<'_>)? \{\s*const STRUCTURE_TYPE: StructureType\s*=\s*StructureType::(\w+);", source):
            self.tags[name] = tag
        setter = re.compile(
            r"^impl<'a> (\w+)<'a> \{\n(.*?)^\}", re.M | re.S)
        slice_setter = re.compile(
            r"pub fn (\w+)\(\s*mut self,\s*\w+: &'a (?:mut )?\[[^\]]+\],?\s*\) -> Self \{\s*"
            r"self\.(\w+) = \w+\.len\(\) as _;\s*self\.(\w+) = \w+\.as_(?:mut_)?ptr\(\)(?:\.cast\(\))?;\s*self")
        for name, body in setter.findall(source):
            self.slices[name] = slice_setter.findall(body)

    def type_of(self, text):
        """A type as nested tuples: ("ptr", inner, writable), ("array", inner, n) or ("name", x)."""
        text = re.sub(r"\s+", " ", text.strip()).replace("* const", "*const").replace("* mut", "*mut").replace("< '_ >", "<'_>")
        text = re.sub(r"\s*<'(?:_|a)>", "", text).replace("crate::vk::", "")
        if text.startswith("*const ") or text.startswith("*mut "):
            const, inner = text.split(" ", 1)
            if inner == "c_char":
                return ("ptr", ("name", "c_char"), False)
            return ("ptr", self.type_of(inner), const == "*mut")
        if text.startswith("["):
            inner, count = text[1:-1].rsplit(";", 1)
            return ("array", self.type_of(inner), self._number(count))
        if text.startswith("PFN_"):
            return ("name", "PFN")
        if text in OPAQUE or text.startswith("StdVideo") and text not in self.wraps:
            return ("name", "c_void")
        if text in PLATFORM:
            return self.type_of(PLATFORM[text])
        if text == "c_int":
            return ("name", "i32")
        if text == "usize":
            return ("name", "u64")
        return ("name", self.aliases.get(text, text))

    def _functions(self):
        signature = re.compile(r'pub type PFN_(vk\w+)\s*=\s*unsafe extern "system" fn\s*\((.*?)\)\s*(?:\s*->\s*([^;]+))?;', re.S)
        for file in ("features", "extensions"):
            for name, params, result in signature.findall(self.text[file]):
                pairs = re.findall(r"(\w+)\s*:\s*(.*?)(?:\s*,\s*(?=\w+\s*:)|\s*,?\s*$)", params.strip(), re.S)
                self.functions[name] = ([(p, self.type_of(t)) for p, t in pairs], self._result(result))
        tables = (self.root / "src/tables.rs").read_text(encoding="utf-8")
        self._tables(tables, r"^pub struct (\w+?)Fn(?:V(\d_\d))? \{\n(.*?)^\}", None)
        generated = (self.root / "src/extensions_generated.rs").read_text(encoding="utf-8")
        for vendor, body in re.findall(r"^pub mod (\w+) \{\n(.*?)^\}", generated, re.M | re.S):
            for extension, inner in re.findall(r"^    pub mod (\w+) \{\n(.*?)^    \}", body, re.M | re.S):
                self._tables(inner, r"^        pub struct (Instance|Device)Fn(X?) \{\n(.*?)^        \}", (vendor, extension))

    def _tables(self, text, pattern, extension):
        """A group of functions: (field, C name, PFN type) each. The loaders list the C names in field order."""
        for found in re.finditer(pattern, text, re.M | re.S):
            level, version, body = found.groups()
            fields = re.findall(r"pub (\w+):\s*PFN_(\w+)", body)
            names = re.findall(r'b"(vk\w+)\\0"', text[found.end():])[:len(fields)]
            assert all(f.replace("_", "") == n[2:].lower() for (f, _), n in zip(fields, names)), (extension, fields, names)
            if fields:
                self.groups.append((extension, level, version, [(f, n, t) for (f, t), n in zip(fields, names)]))

    def _result(self, text):
        if not text:
            return None
        text = text.strip()
        return ("name", "PFN") if text.startswith("PFN_") else self.type_of(text)

    def layout(self, ty):
        """Size and alignment of a type, by C's rules on a 64-bit target."""
        kind = ty[0]
        if kind == "ptr":
            return 8, 8
        if kind == "array":
            size, align = self.layout(ty[1])
            return size * ty[2], align
        name = ty[1]
        if name in PRIMITIVES:
            return PRIMITIVES[name], PRIMITIVES[name]
        if name == "PFN" or name in self.handles:
            return 8, 8
        if name in self.wraps:
            return self.layout(("name", self.wraps[name][0]))
        size, align, _ = self.offsets(name)
        return size, align

    def offsets(self, name):
        """Size and alignment of a struct and the offset of each field."""
        at, align, places = 0, 1, []
        for _, ty in self.structs[name]:
            field_size, field_align = self.layout(ty)
            align = max(align, field_align)
            if name in self.unions:
                places.append(0)
                at = max(at, field_size)
            else:
                at = -(-at // field_align) * field_align
                places.append(at)
                at += field_size
        return -(-at // align) * align, align, places
