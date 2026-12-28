"""Writes `pkg/bgpu-native/abi.blood` from `webgpu.h` and `wgpu.h`: the structs, enums and flags of the C interface, as they lie in memory.

    python tools/native-abi.py INCLUDE_DIR > pkg/bgpu-native/abi.blood
    python tools/native-abi.py INCLUDE_DIR exports > pkg/bgpu-native/exports.blood
    python tools/native-abi.py INCLUDE_DIR exports PACKAGE [NAME...] > exports.blood
    python tools/native-abi.py INCLUDE_DIR procs > pkg/bgpu-native/procs.c
    python tools/native-abi.py INCLUDE_DIR layout blood > pkg/bgpu-native/layout_tests.blood
    python tools/native-abi.py INCLUDE_DIR layout c > pkg/bgpu-native/tests/layout.h

The second writes a function for each of the headers. What it does is in the `do_...` function of the same name in the other files of the package. Adding and releasing
owners and giving labels is the same for all, and what nobody has written yet says so when it is called. The third is for a package that builds the library with functions of
its own: it writes the same functions for that package, and those of the optional headers, but for each NAME, which the package writes itself. The fourth is the table of
`wgpuGetProcAddress`. The last two hold the sizes of all structs, and where their fields are, against the same numbers: those of a 64-bit system.
"""
import glob, os, re, sys

here = sys.argv[1]
sys.stdout.reconfigure(encoding="utf8", newline="\n")
text = "".join(open(f"{here}/{n}", encoding="utf8").read() + "\n" for n in ("webgpu.h", "wgpu.h"))
text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
text = re.sub(r"//[^\n]*", "", text)
text = re.sub(r"^#[^\n]*(\\\n[^\n]*)*", "", text, flags=re.M)

PLAIN = {"uint64_t": "u64", "uint32_t": "u32", "uint16_t": "u16", "int32_t": "i32", "int": "i32", "size_t": "u64", "float": "f32", "double": "f64", "WGPUBool": "u32", "uint8_t": "u8", "char": "u8"}
enums = {n: re.findall(r"(\w+)\s*=\s*(0x[0-9A-Fa-f]+|\d+)", b) for n, b in re.findall(r"typedef enum (\w+)\s*\{(.*?)\}", text, re.S)}
flags = re.findall(r"typedef WGPUFlags (\w+);", text)
bits = re.findall(r"static const (\w+) (\w+)\s*=\s*([^;]+);", text)
handles = re.findall(r"typedef struct \w+Impl\s*\*\s*(\w+)", text)
structs = re.findall(r"typedef struct (\w+)\s*\{(.*?)\}\s*\1", text, re.S)
names = {n for n, _ in structs}
short = {n.removeprefix("WGPU") for n in names}

def snake(n): return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", n).lower()
def of(t):
    """The Blood type of a C type. Every pointer is its address."""
    t = re.sub(r"\b(const|struct|WGPU_NULLABLE)\b", "", t).strip()
    if "*" in t or t in handles or t.endswith("Callback") or t == "WGPUProc": return "u64"
    if t in PLAIN: return PLAIN[t]
    if t in flags or t == "WGPUFlags" or t == "WGPUSubmissionIndex": return "u64"
    if t in enums: return "u32"
    if t in names: return t.removeprefix("WGPU")
    raise SystemExit(f"what is {t!r}?")
def fields(body):
    for line in body.split(";"):
        line = " ".join(line.split())
        if not line: continue
        m = re.match(r"(.*?)(\w+)(\[(\w+)\])?$", line)
        yield {"type": "ty", "view": "view_"}.get(m[2], m[2]), (f"[{of(m[1])}; {m[4]}]" if m[3] else of(m[1]))
functions = [(r.strip(), n, [a.strip() for a in args.split(",") if a.strip() not in ("", "void")]) for r, n, args in re.findall(r"WGPU_EXPORT\s+([^;()]*?)(\w+)\(([^)]*)\)", text)]
functions += [(r.strip(), n, [a.strip() for a in args.split(",") if a.strip() not in ("", "void")]) for r, n, args in re.findall(r"^(?!WGPU_EXPORT|typedef)([\w \*]+?)\b(wgpu\w+)\(([^)]*)\)\s*;", text, re.M)]

what = sys.argv[2] if len(sys.argv) > 2 else "abi"
OTHER, OWN = sys.argv[3] if what == "exports" and len(sys.argv) > 3 else "", sys.argv[4:]
# Where another package finds what is here.
FROM = "bgpu_native." if OTHER else ""
ALL = f"bgpu.Gpu, {FROM}C, {FROM}NativeLog"
if what == "procs":
    all = sorted(n for _, n, _ in functions)
    print("// The table of wgpuGetProcAddress. Written by tools/native-abi.py: change that and not this.\n#include <stddef.h>\n#include <string.h>")
    print("\n".join(f"void {n}(void);" for n in all))
    print("static const struct { const char *name; void (*proc)(void); } PROCS[] = {")
    print("\n".join(f'    {{ "{n}", {n} }},' for n in all))
    print("""};

// The names are in order, so half of what is left goes each time.
void *bgpu_native_proc(const char *name, size_t length) {
    size_t from = 0, to = sizeof PROCS / sizeof PROCS[0];
    while (from < to) {
        size_t at = (from + to) / 2;
        int order = strncmp(name, PROCS[at].name, length);
        if (order == 0 && PROCS[at].name[length] != 0) order = -1;
        if (order == 0) return (void *)PROCS[at].proc;
        if (order < 0) to = at; else from = at + 1;
    }
    return NULL;
}""")
    raise SystemExit
if what == "layout":
    SIZE = {"u64": 8, "f64": 8, "u32": 4, "i32": 4, "f32": 4, "u16": 2, "u8": 1}
    known, rows = {}, []
    def measure(t):
        if t in SIZE: return SIZE[t], SIZE[t]
        if t[0] == "[":
            one, n = t[1:-1].split("; ")
            size, align = measure(one)
            return size * int(n), align
        return known[t]
    for n, body in structs:
        if "union" in body: f, c_names = [("ty", "u32"), ("display", "u64"), ("screen", "i32")], ["type", "data.xlib.display", "data.xlib.screen"]
        else: f = list(fields(body)); c_names = [{"ty": "type", "view_": "view"}.get(a, a) for a, _ in f]
        if not f: continue
        at, most, places = 0, 1, []
        for a, t in f:
            size, align = measure(t)
            at = (at + align - 1) // align * align
            places.append(at)
            at, most = at + size, max(most, align)
        known[n.removeprefix("WGPU")] = ((at + most - 1) // most * most, most)
        rows.append((n, known[n.removeprefix("WGPU")][0], [(snake(a), c, p) for (a, _), c, p in zip(f, c_names, places)]))
    if sys.argv[3] == "c":
        print("// Where everything is in the structs of the headers, and the names of all functions. Written by tools/native-abi.py: change that and not this.\n#include <stddef.h>")
        print("static const char *const NAMES[] = { " + ", ".join(f'"{n}"' for n in sorted(n for _, n, _ in functions)) + " };")
        for n, size, places in rows:
            print(f'_Static_assert(sizeof({n}) == {size}, "{n}");')
            for _, c, p in places: print(f'_Static_assert(offsetof({n}, {c}) == {p}, "{n}.{c}");')
    else:
        print("/// The sizes of the structs. `tests/layout.h` holds those of the headers against the same numbers. Written by `tools/native-abi.py`: change that and not this.")
        print("namespace bgpu_native\n\ntest \"every struct is as large as in C\" {")
        for n, size, _ in rows: print(f"    assert std.mem.size_of<{n.removeprefix('WGPU')}>() == {size}")
        print("}")
    raise SystemExit
if what == "exports":
    written, optional = {}, []
    for f in sorted(glob.glob(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../pkg/bgpu-native/*.blood"))):
        if OTHER: optional += re.findall(r'^(@export\("(bgpu_native_\w+)"\).*)$', open(f, encoding="utf8").read(), re.M)
        for n, sig in re.findall(r"^fn do_(\w+)\(.*?\)( -> \w+)?( needs \{ [^}]* \})? \{", open(f, encoding="utf8").read(), re.M) and [(m[1], m[0]) for m in re.finditer(r"^fn do_(\w+)\(.*$", open(f, encoding="utf8").read(), re.M)]:
            written[n] = sig
    print("/// The functions of `webgpu.h` and `wgpu.h`, for C. Written by `tools/native-abi.py`: change that and not this.")
    print(f"namespace {OTHER or 'bgpu_native'}\n")
    known, missing = {n for _, n, _ in functions} | {n for _, n in optional}, []
    if set(OWN) - known: raise SystemExit(f"there is no {' '.join(sorted(set(OWN) - known))}")
    for r, n, args in functions:
        if n in OWN: continue
        name = snake(n.removeprefix("wgpu"))
        a, c = [], []
        for x in args:
            m = re.match(r"(.*?)(\w+)$", x)
            t, v = of(m[1]), snake(m[2])
            by_value = t in short
            # Bytes of the program, and how many: a slice, which needs no copy.
            if v in ("size", "data_size") and a and a[-1] == "data: u64" and "Mapped" not in n:
                a[-1] = "data: [u8]"
                continue
            a.append(f"{'move ' if by_value else ''}{v}: {FROM if by_value else ''}{t}")
            c.append(f"{'move ' if by_value else ''}{v}")
        t = "" if r.strip() == "void" else of(r)
        back = t and f" -> {FROM if t in short else ''}{t}"
        head = f'@export("{n}") pub fn {name}({", ".join(a)}){back}'
        if name in written:
            call = f"{FROM}do_{name}({', '.join(c)})"
            inside = f"provide {{ std.Unsafe }} {{ provide {{ {ALL}{', std.sys.SystemEnv, std.sys.Clock.Live' if 'Hosted' in written[name] else ''} }} {{ {call} }} }}" if "needs" in written[name] else call
        elif name.endswith("_add_ref"): inside = f"provide {{ std.Unsafe }} {{ provide {{ {FROM}C }} {{ {FROM}add_ref({c[0]}) }} }}"
        elif name.endswith("_release"): inside = f"provide {{ std.Unsafe }} {{ provide {{ {ALL} }} {{ {FROM}release({c[0]}) }} }}"
        elif name.endswith("_set_label"): inside = f"provide {{ std.Unsafe }} {{ provide {{ {ALL} }} {{ {FROM}set_label({c[0]}, {c[1]}) }} }}"
        else:
            missing.append(n)
            zero = "" if not t else f"{FROM}Future {{ id: 0 }}" if t == "Future" else "0.0" if t[0] == "f" else "0"
            inside = f'provide {{ std.Unsafe }} {{ provide {{ bgpu.Gpu }} {{ {FROM}missing("{n}") }} }}' + (f"; {zero}" if zero else "")
        print(f"{head} {{ {inside} }}".replace("{  }", "{}"))
    # Those of `bgpu_metal.h` and its like are only in the package itself.
    for line, n in optional:
        if n not in OWN: print(re.sub(r"\b(do_\w+|add_ref|release|set_label|C|NativeLog|" + "|".join(short) + r")\b(?=[(,)} ])", rf"{FROM}\1", line))
    print(f"{len(functions) - len(missing)} of {len(functions)} are there. Missing: {' '.join(missing)}", file=sys.stderr)
    raise SystemExit

out = ["/// The C interface of `webgpu.h` and `wgpu.h` as it lies in memory: every pointer is its address, and 0 is `NULL`.",
       "/// Written by `tools/native-abi.py`: change that and not this.", "namespace bgpu_native", ""]
for n, body in structs:
    # The one union has a pointer and a number in all of its forms.
    f = [("ty", "u32"), ("display", "u64"), ("screen", "i32")] if "union" in body else list(fields(body))
    if not f: continue
    out.append(f"@repr(C) @derive(Copy) pub struct {n.removeprefix('WGPU')} {{ " + ", ".join(f"pub {snake(a)}: {t}" for a, t in f) + " }")
out.append("")
for n, items in enums.items():
    for a, v in items:
        if a.endswith("_Force32"): continue
        out.append(f"pub const {snake(a.removeprefix('WGPU')).upper()}: u32 = {int(v, 0)}")
for t, a, v in bits:
    v = v.strip()
    # Numbers, and shifts and sums of them.
    if re.fullmatch(r"[0-9A-Fa-fx<|() ]+", v): out.append(f"pub const {snake(a.removeprefix('WGPU')).upper()}: u64 = {eval(v)}")
print("\n".join(out))
