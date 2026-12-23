"""Writes the bindings of pkg/bgpu-gl/gen from the crates that wgpu-hal uses, and checks them. See check.sh.

gen.py CRATES                 writes the bindings; CRATES is the folder with the sources of the crates
gen.py CRATES items FILE      writes the Rust that prints what the crates say, one line for each item
gen.py CRATES check PRINTED   compares what it printed with the bindings
"""

import pathlib
import re
import sys

import blood
import registry

FOLDER = pathlib.Path(__file__).resolve().parents[2] / "pkg/bgpu-gl/gen"


def load(crates):
    return {
        "gl": registry.gl(crates / "glow-0.18.0"),
        "egl": registry.egl(crates / "khronos-egl-6.0.0"),
        "wgl": registry.wgl(crates / "glutin_wgl_sys-0.6.1", crates / "khronos_api-3.1.0"),
    }


def generate(apis):
    FOLDER.mkdir(exist_ok=True)
    for old in FOLDER.glob("*.blood"):
        old.unlink()
    gl, egl, wgl = apis["gl"], apis["egl"], apis["wgl"]
    blood.write(FOLDER, "constants", "gl", "The constants of OpenGL and OpenGL ES.", blood.constants(gl, ""))
    doc = "Every function of OpenGL and OpenGL ES as a C call through `fp`. The table calls these; so may you, with an address of your own."
    blood.write(FOLDER, "ops", "gl", "The functions of OpenGL and OpenGL ES as C calls.", [blood.service("GlCalls", doc, gl.functions, "gl")])
    doc = "The functions of one context: an address each, zero for one that it does not have."
    blood.write(FOLDER, "gl", "gl", "The functions of OpenGL and OpenGL ES.", blood.table("Gl", doc, "GlCalls", gl.functions, "gl", False))
    items = blood.constants(egl, "EGL_")
    items.append(blood.service("EglCalls", "Every function of EGL as a C call through `fp`.", egl.functions, "egl"))
    items += blood.table("Egl", "The functions of EGL: an address each, zero for one that the library does not have.", "EglCalls", egl.functions, "egl", True)
    items.append(egl_version(egl))
    blood.write(FOLDER, "egl", "egl", "EGL.", items)
    items = blood.constants(wgl, "WGL_")
    items.append(blood.service("WglCalls", "Every function of WGL as a C call through `fp`.", wgl.functions, "wgl"))
    core = [f for f in wgl.functions if f.group == "core"]
    extra = [f for f in wgl.functions if f.group != "core"]
    items += blood.table("Wgl", "The functions of WGL that opengl32.dll exports.", "WglCalls", core, "wgl", True)
    items += blood.table("WglExtra", "The functions of WGL's extensions: an address each, zero for one that the driver does not have.", "WglCalls", extra, "wgl", True)
    blood.write(FOLDER, "wgl", "wgl", "WGL.", items)


def egl_version(egl):
    groups = {}
    for f in egl.functions:
        groups.setdefault(f.group, []).append(f"self_.{blood.op(f, 'egl')}_fp == 0")
    lines, before = [], 0
    for group, missing in groups.items():
        lines.append(f"    if {' || '.join(missing)} {{ return {before} }}")
        before = int(group.replace("_", ""))
    return ("/// The last version of EGL that the library has all the functions of, 15 for 1.5, or 0 if it lacks some of 1.0.\n"
            "pub fn Egl.version(self_: Egl) -> u32 {\n" + "\n".join(lines) + f"\n    {before}\n}}")


def read_bindings():
    """What the files in pkg/bgpu-gl/gen say: constants by name, and for each exported name its op and the op's types."""
    files = [*sorted(FOLDER.glob("*.blood")), FOLDER.parent / "windows.blood"]
    text = "\n".join(f.read_text(encoding="utf-8") for f in files)
    constants = {n: (t, int(v, 0)) for n, t, v in re.findall(r"^pub const (\w+): (\w+) = (-?\w+)$", text, re.M)}
    ops = {}
    for calls, body in re.findall(r"^pub shareable extern service (\w+) \{\n(.*?)^\}", text, re.M | re.S):
        for name, params, result in re.findall(r"@indirect fn (\w+)\(fp: u64(?:, )?(.*)\)(?: -> (\w+))?$", body, re.M):
            ops[calls, name] = (split(params), result)
    functions = {}
    for table, body in re.findall(r"^pub fn (\w+)\.load\(.*?\{\n(.*?)^\}", text, re.M | re.S):
        for name, exported in re.findall(r't\.(\w+)_fp = address\(find\(c"(\w+)"\)\)', body):
            calls = "WglCalls" if table == "WglExtra" else table + "Calls"
            functions[exported] = (table, ops[calls, name])
    for name, library, exported in re.findall(r't\.(\w+)_fp = (\w+)\.symbol\(c"(\w+)"\)', text):
        functions[exported] = (library, ops["WindowsCalls", name])
    return constants, functions


def read_sizes():
    """The bytes that each struct of windows.blood takes, by C's rules."""
    text = (FOLDER.parent / "windows.blood").read_text(encoding="utf-8")
    sizes = {}
    for name, body in re.findall(r"^@derive\(Copy\) @repr\(C\) pub struct (\w+) \{\n(.*?)^\}", text, re.M | re.S):
        at = most = 0
        for ty in re.findall(r"^    pub \w+: ([^=]+) = ", body, re.M):
            count = 1
            if m := re.fullmatch(r"\[(\w+); (\d+)\]", ty):
                ty, count = m[1], int(m[2])
            size = int(ty[1:]) // 8 if ty[1:].isdigit() else 8
            most = max(most, size)
            at = (at + size - 1) // size * size + size * count
        sizes[name] = (at + most - 1) // most * most
    return sizes


def split(params):
    out = []
    for p in re.split(r", (?![^\[]*\])", params) if params else []:
        name, ty = p.split(": ", 1)
        out.append(("mut " if " mut " in f" {name}" else "") + ty)
    return out


# What a type of the bindings looks like to C, as the Rust program prints it. Text is a pointer to bytes, signed or not.
SIZES = {"Ptr": "ptr", "CStrPtr": "ptr byte", "Pfn": "ptr", "Sync": "ptr", "": "()"}


HANDLES = ("HDC", "HGLRC", "HPBUFFERARB", "HANDLE", "HWND")
STRUCTS = ("PIXELFORMATDESCRIPTOR", "WNDCLASSEXA", "MSG")


def abi(ty):
    ty = ty.removeprefix("mut ")
    if ty in STRUCTS:
        return "ptr"
    if ty.startswith("["):
        of = ty[1:-1]
        return "ptr " + ("byte" if of in ("u8", "i8") else "ptr" if of in ("CStrPtr", "Ptr") or of.startswith("Egl") else of)
    if ty.startswith("Egl") or ty in HANDLES:
        return "ptr"
    return SIZES.get(ty, ty)


def expected():
    """The lines the Rust program must print, if the bindings are right."""
    constants, functions = read_bindings()
    lines = {}
    for name, (ty, value) in constants.items():
        lines[name] = f"{ty} {value}"
    for name, size in read_sizes().items():
        lines[f"{name}.size"] = f"u64 {size}"
    for exported, (_, (params, result)) in functions.items():
        lines[exported] = f"({', '.join(abi(p) for p in params)}) -> {abi(result)}"
    return lines


# Where windows-sys has the functions of windows.blood.
LIBRARIES = {
    "kernel32": {
        "System::LibraryLoader": ["GetModuleHandleA"], "Foundation": ["GetLastError", "CloseHandle"],
        "System::Threading": ["CreateThread", "CreateEventA", "SetEvent", "WaitForSingleObject", "AcquireSRWLockExclusive", "ReleaseSRWLockExclusive"],
    },
    "user32": {
        "Graphics::Gdi": ["GetDC", "ReleaseDC"],
        "UI::WindowsAndMessaging": [
            "GetClassInfoExA", "RegisterClassExA", "CreateWindowExA", "DestroyWindow", "PostMessageA", "GetMessageA", "DispatchMessageA",
        ],
    },
    "gdi32": {"Graphics::OpenGL": ["ChoosePixelFormat", "DescribePixelFormat", "GetPixelFormat", "SetPixelFormat", "SwapBuffers"]},
}


def rust_items(apis, crates):
    constants, functions = read_bindings()
    out = [f'#[path = "{(crates / "glow-0.18.0/src/gl46.rs").as_posix()}"]\n#[allow(warnings)]\npub mod gl46;\n', "fn items() {"]
    for name in constants:
        if name.startswith("EGL_"):
            out.append(f'    constant("{name}", khronos_egl::{name[4:]} as i128, std::any::type_name_of_val(&khronos_egl::{name[4:]}));')
        elif name.startswith("WGL_"):
            out.append(f'    constant("{name}", glutin_wgl_sys::wgl_extra::{name[4:]} as i128, "u32");')
        elif name.startswith(("PFD_", "CS_", "WM_")) or name == "INFINITE":
            path = {"P": "Graphics::OpenGL", "C": "UI::WindowsAndMessaging", "W": "UI::WindowsAndMessaging", "I": "System::Threading"}[name[0]]
            out.append(f'    constant("{name}", windows_sys::Win32::{path}::{name} as i128, std::any::type_name_of_val(&windows_sys::Win32::{path}::{name}));')
        else:
            out.append(f'    constant("{name}", glow::{name} as i128, std::any::type_name_of_val(&glow::{name}));')
    for name in read_sizes():
        path = "Graphics::OpenGL" if name == "PIXELFORMATDESCRIPTOR" else "UI::WindowsAndMessaging"
        out.append(f'    constant("{name}.size", std::mem::size_of::<windows_sys::Win32::{path}::{name}>() as i128, "u64");')
    versions = {f.name: f.group for f in apis["egl"].functions}
    for exported, (table, (params, _)) in functions.items():
        holes = ", ".join("_" for _ in params)
        if table == "Gl":
            out.append(f'    method("{exported}", gl46::GlFns::{exported[2:]} as unsafe fn({", ".join(["&_"] + ["_"] * len(params))}) -> _);')
        elif table == "Egl":
            out.append(f'    method("{exported}", <Egl as khronos_egl::api::EGL{versions[exported]}>::{exported} as unsafe fn({", ".join(["&_"] + ["_"] * len(params))}) -> _);')
        elif table == "WglExtra":
            out.append(f'    method("{exported}", glutin_wgl_sys::wgl_extra::Wgl::{exported[3:]} as unsafe fn({", ".join(["&_"] + ["_"] * len(params))}) -> _);')
        elif table in LIBRARIES:
            path = next(m for m, names in LIBRARIES[table].items() if exported in names)
            out.append(f'    function("{exported}", windows_sys::Win32::{path}::{exported} as unsafe extern "system" fn({holes}) -> _);')
        else:
            out.append(f'    function("{exported}", glutin_wgl_sys::wgl::{exported.removeprefix("wgl")} as unsafe extern "system" fn({holes}) -> _);')
    out.append("}")
    return "\n".join(out) + "\n"


def check(printed):
    said = dict(re.sub(r"ptr [iu]8", "ptr byte", line.rstrip("\n")).split(" ", 1) for line in open(printed, encoding="utf-8"))
    wanted = expected()
    wrong = 0
    for name, line in wanted.items():
        if said.get(name) != line:
            wrong += 1
            print(f"{name}: Rust has {said.get(name)}, the bindings {line}")
    functions = sum("->" in line for line in wanted.values())
    sizes = sum(name.endswith(".size") for name in wanted)
    print(f"{functions} functions, {len(wanted) - functions - sizes} constants and {sizes} sizes compared with the crates, {wrong} wrong")
    return wrong or len(said) != len(wanted) or not functions


def main():
    crates = pathlib.Path(sys.argv[1])
    apis = load(crates)
    if len(sys.argv) == 2:
        generate(apis)
    elif sys.argv[2] == "items":
        pathlib.Path(sys.argv[3]).write_text(rust_items(apis, crates), encoding="utf-8", newline="\n")
    elif sys.argv[2] == "check":
        sys.exit(1 if check(sys.argv[3]) else 0)


main()
