"""Reads the functions and constants of GL, EGL and WGL from the crates that wgpu-hal calls them through."""

import re
import xml.etree.ElementTree as ElementTree


class Function:
    """`name` is what the library exports; `params` has a name and a C type each, and `result` is a C type or None."""

    def __init__(self, name, params, result, group=None):
        self.name, self.params, self.result, self.group = name, params, result, group


class Api:
    """`constants` has a name, a type and a value as text each."""

    def __init__(self, functions, constants):
        self.functions, self.constants = functions, constants


# The types of GL, and what each is made of. A pointer is a tuple of `const` or `mut` and what it points to.
GL_TYPES = {
    "GLenum": "u32", "GLbitfield": "u32", "GLuint": "u32", "GLint": "i32", "GLsizei": "i32", "GLfloat": "f32", "GLdouble": "f64",
    "GLboolean": "u8", "GLubyte": "u8", "GLbyte": "i8", "GLushort": "u16", "GLshort": "i16", "GLint64": "i64", "GLuint64": "u64",
    "GLintptr": "isize", "GLsizeiptr": "isize", "GLchar": "char", "c_void": "void", "c_char": "char", "GLsync": "sync",
    "GLDEBUGPROC": "callback", "GLDEBUGPROCARB": "callback", "GLDEBUGPROCKHR": "callback",
}
EGL_TYPES = {
    "Int": "i32", "Boolean": "u32", "Enum": "u32", "Attrib": "usize", "Time": "u64", "c_void": "void", "c_char": "char",
    "EGLDisplay": "handle EglDisplay", "EGLConfig": "handle EglConfig", "EGLContext": "handle EglContext", "EGLSurface": "handle EglSurface",
    "EGLSync": "handle EglSync", "EGLImage": "handle EglImage", "EGLClientBuffer": "handle EglClientBuffer",
    "NativeDisplayType": ("mut", "void"), "NativePixmapType": ("mut", "void"), "NativeWindowType": ("mut", "void"),
    'extern "system" fn()': "function",
}
WGL_TYPES = {
    "BOOL": "i32", "int": "i32", "UINT": "u32", "DWORD": "u32", "unsigned int": "u32", "FLOAT": "f32", "HDC": "handle HDC", "HGLRC": "handle HGLRC",
    "HPBUFFERARB": "handle HPBUFFERARB", "PROC": "function", "LPCSTR": ("const", "char"), "const char": "char", "const int": "i32", "const FLOAT": "f32",
    "HGDIOBJ": "handle HGDIOBJ", "HANDLE": "handle HANDLE", "COLORREF": "u32", "LPGLYPHMETRICSFLOAT": ("mut", "void"),
    "LPLAYERPLANEDESCRIPTOR": ("mut", "void"), "const LAYERPLANEDESCRIPTOR": "void", "const COLORREF": "u32", "PIXELFORMATDESCRIPTOR": "void",
    "const PIXELFORMATDESCRIPTOR": "void", "LPPIXELFORMATDESCRIPTOR": ("mut", "void"), "HENHMETAFILE": "handle HANDLE", "void": "void",
    "LPVOID": ("mut", "void"),
}


def rust_type(text, names):
    text = " ".join(text.split())
    for start, how in (("*const ", "const"), ("*mut ", "mut")):
        if text.startswith(start):
            return (how, rust_type(text[len(start):], names))
    return names[text]


def rust_params(text, names):
    out = []
    for p in text.split(","):
        if p.strip():
            name, ty = p.split(":", 1)
            out.append((name.strip().rstrip("_") if name.strip() != "type_" else "type_", rust_type(ty, names)))
    return out


def gl(glow):
    """What `glow` has: every function of `gl46.rs`, and the constants of `lib.rs`."""
    source = (glow / "src/gl46.rs").read_text(encoding="utf-8")
    exported = dict(re.findall(r"pub unsafe fn (\w+)_load_with_dyn\(.*?b\"(\w+)\\0\"", source, re.S))
    functions = []
    for name, params, result in re.findall(r"pub unsafe fn (\w+)\(\s*&self,?\s*(.*?)\)\s*(?:->\s*([^{]+?)\s*)?\{", source, re.S):
        if name in exported:
            functions.append(Function(exported[name], rust_params(params, GL_TYPES), rust_type(result, GL_TYPES) if result else None))
    assert len(functions) == len(exported)
    lib = (glow / "src/lib.rs").read_text(encoding="utf-8")
    constants = re.findall(r"^pub const (\w+): (u8|u32|u64) = (\w+);", lib, re.M)
    assert len(constants) == len(re.findall(r"^pub const ", lib, re.M))
    return Api(functions, constants)


def egl(khronos):
    """What `khronos-egl` has, by the version of EGL that brought it."""
    source = (khronos / "src/lib.rs").read_text(encoding="utf-8")
    functions = []
    for version, body in re.findall(r"^\tEGL(\d_\d) : \"\d_\d\" \{\n(.*?)^\t\}", source[source.index("\napi! {"):], re.M | re.S):
        for name, params, result in re.findall(r"fn (egl\w+)\((.*?)\) -> (.*?);", body, re.S):
            functions.append(Function(name, rust_params(params, EGL_TYPES), rust_type(result, EGL_TYPES), version))
    constants = []
    for name, ty, value in re.findall(r"^\tpub const (\w+): (\w+) = ([^;]+);", source, re.M):
        value = re.sub(r" as Attrib$|u64$", "", value)
        if re.fullmatch(r"-?\w+", value):
            constants.append((name, {"Int": "i32", "Enum": "u32", "Boolean": "u32", "Attrib": "usize"}.get(ty, ty), value))
    known = {n: v for n, _, v in constants}
    return Api(functions, [(n, t, known.get(v, v)) for n, t, v in constants])


def wgl(sys, api):
    """What `glutin_wgl_sys` makes from the registry in `khronos_api`: WGL 1.0, and the extensions its `build.rs` names."""
    build = (sys / "build.rs").read_text(encoding="utf-8")
    wanted = re.findall(r"\"(WGL_\w+)\"", build)
    root = ElementTree.parse(api / "api/xml/wgl.xml").getroot()
    commands = {c.find("proto/name").text: c for c in root.find("commands")}
    values = {e.get("name"): e.get("value") for group in root.findall("enums") for e in group.findall("enum")}
    functions, constants, seen = [], [], set()
    core = [(f.get("name"), f) for f in root.findall("feature")]
    named = {e.get("name"): e for e in root.find("extensions")}
    for title, part in core + [(w, named[w]) for w in wanted]:
        group = "core" if part.tag == "feature" else title
        for item in part.iter():
            name = item.get("name")
            # As glutin_wgl_sys does, without what other libraries export and the codes of Windows' own errors. Two are macros
            # in C, and no library has them.
            if name is None or name in seen or not name.lower().startswith("wgl") or name in ("wglUseFontBitmaps", "wglUseFontOutlines"):
                continue
            if item.tag == "command":
                seen.add(name)
                params = [(p.find("name").text, wgl_type(p)) for p in commands[name].findall("param")]
                functions.append(Function(name, params, wgl_type(commands[name].find("proto")), group))
            elif item.tag == "enum":
                seen.add(name)
                constants.append((name.removeprefix("WGL_"), "u32", values[name]))
    return Api(functions, constants)


def wgl_type(element):
    text = "".join(t for t in element.itertext())
    text = text[: text.rindex(element.find("name").text)]
    depth = text.count("*")
    base = " ".join(text.replace("*", " ").split())
    if base == "void" and depth == 0:
        return None
    ty = WGL_TYPES[base]
    for _ in range(depth):
        ty = ("const" if base.startswith("const") else "mut", ty)
    return ty
