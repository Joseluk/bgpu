"""Writes `pkg/bgpu-native/abi.blood` from `webgpu.h` and `wgpu.h`: the structs, enums and flags of the C interface, as they lie in memory.

    python tools/native-abi.py INCLUDE_DIR > pkg/bgpu-native/abi.blood
    python tools/native-abi.py INCLUDE_DIR exports > pkg/bgpu-native/exports.blood

The second writes a function for each of the headers. What it does is in the `do_...` function of the same name in the other files of the package. Adding and releasing
owners is the same for all, and what nobody has written yet says so when it is called.
"""
import glob, re, sys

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

if len(sys.argv) > 2:
    written = {}
    for f in glob.glob("pkg/bgpu-native/*.blood"):
        for n, sig in re.findall(r"^fn do_(\w+)\(.*?\)( -> \w+)?( needs \{ [^}]* \})? \{", open(f, encoding="utf8").read(), re.M) and [(m[1], m[0]) for m in re.finditer(r"^fn do_(\w+)\(.*$", open(f, encoding="utf8").read(), re.M)]:
            written[n] = sig
    print("/// The functions of `webgpu.h` and `wgpu.h`, for C. Written by `tools/native-abi.py`: change that and not this.")
    print("namespace bgpu_native\n")
    missing = []
    for r, n, args in functions:
        name = snake(n.removeprefix("wgpu"))
        a, c = [], []
        for x in args:
            m = re.match(r"(.*?)(\w+)$", x)
            t, v = of(m[1]), snake(m[2])
            by_value = t in {s.removeprefix("WGPU") for s in names}
            # Bytes of the program, and how many: a slice, which needs no copy.
            if v in ("size", "data_size") and a and a[-1] == "data: u64" and "Mapped" not in n:
                a[-1] = "data: [u8]"
                continue
            a.append(f"{'move ' if by_value else ''}{v}: {t}")
            c.append(f"{'move ' if by_value else ''}{v}")
        back = "" if r.strip() == "void" else f" -> {of(r)}"
        head = f'@export("{n}") pub fn {name}({", ".join(a)}){back}'
        if name in written:
            call = f"do_{name}({', '.join(c)})"
            inside = f"provide {{ std.Unsafe }} {{ provide {{ bgpu.Gpu, std.Log.Null, C }} {{ {call} }} }}" if "needs" in written[name] else call
        elif name.endswith("_add_ref"): inside = f"provide {{ std.Unsafe }} {{ add_ref({c[0]}) }}"
        elif name.endswith("_release"): inside = f"provide {{ std.Unsafe }} {{ provide {{ bgpu.Gpu, std.Log.Null, C }} {{ release({c[0]}) }} }}"
        elif name.endswith("_set_label"): inside = ""
        else:
            missing.append(n)
            t = back.removeprefix(" -> ")
            zero = "" if not t else "Future { id: 0 }" if t == "Future" else "0.0" if t[0] == "f" else "0"
            inside = f'provide {{ std.Unsafe }} {{ provide {{ bgpu.Gpu }} {{ missing("{n}") }} }}' + (f"; {zero}" if zero else "")
        print(f"{head} {{ {inside} }}".replace("{  }", "{}"))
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
    if re.fullmatch(r"0x[0-9A-Fa-f]+|\d+", v): out.append(f"pub const {snake(a.removeprefix('WGPU')).upper()}: u64 = {int(v, 0)}")
print("\n".join(out))
