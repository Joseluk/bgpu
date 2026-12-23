"""python tools/report.py: makes the report in `site/` and the charts of the README.

All the times come from `site/results.tsv`, which `tools/bench.sh` writes, so that the page and the README always agree.
`tools/report.html` is the page without its figures; what it wants is written there as {{name}}.
"""
import html
import math
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"

# What each line of the results is called here, in order. The submissions of a single pass are left out: they are a few
# microseconds, and say nothing about a program.
SHADERS = {
    "parse": "Read WGSL",
    "modules": "Read SPIR-V",
    "validate": "Validate",
    "SPIR-V": "Write SPIR-V",
    "HLSL": "Write HLSL",
    "Metal": "Write Metal",
    "GLSL": "Write GLSL",
    "WGSL": "Write WGSL",
}
# A pass is recorded and then finished, and the two are told together: bgpu leaves for the second much of what wgpu does in
# the first, and what a frame pays is both.
CORE = [
    ("Create and drop a buffer", "the same, made and dropped"),
    ("Create and drop a texture and a view", "200,000 textures with a view, made and dropped"),
    ("Create and drop a bind group", "200,000 bind groups of three buffers, made and dropped"),
    ("Submit a small command buffer", "10,000 submissions with a write and a copy each"),
    ("Compute pass, 100,000 dispatches", "a pass of 100,000 dispatches with a bind group each, recorded", "a pass of 100,000 dispatches with a bind group each, finished"),
    ("Render pass, 100,000 draws", "a pass of 100,000 draws that change everything, recorded", "the same, finished"),
    ("Render bundle, 100,000 draws", "the same draws into a bundle, recorded", "the bundle, finished"),
    ("Render pass that runs that bundle", "a pass that runs the bundle, recorded and finished"),
]
DRIVER = [
    ("Record 100,000 draws", "Vulkan, 100,000 draws"),
    ("The same, with a bind group each", "Vulkan, 100,000 draws with a bind group each"),
]


def read_results():
    """What was measured and where, and then the times."""
    lines = [line.split("\t") for line in (SITE / "results.tsv").read_text(encoding="utf-8").splitlines()]
    about = dict(line for line in lines if len(line) == 2)
    return about, [(line[0], int(line[1]), int(line[2])) for line in lines if len(line) == 3 and line[0] != "what"]


def groups(results):
    """The rows of each chart: a label, wgpu's nanoseconds and bgpu's."""
    by_name = {}
    for name, theirs, ours in results:
        # Only `the same, submitted` is there twice, and it is not used.
        by_name["modules" if " modules, " in name else name] = (theirs, ours)

    def row(label, *names):
        return label, sum(by_name[n][0] for n in names), sum(by_name[n][1] for n in names)

    return [row(label, name) for name, label in SHADERS.items()], [row(*r) for r in CORE], [row(*r) for r in DRIVER]


def time_text(ns):
    """Three digits, whatever the size."""
    unit = "ns"
    for larger in ("µs", "ms"):
        if ns >= 999.5:
            ns, unit = ns / 1000, larger
    return f"{ns:.{0 if ns >= 99.95 or unit == 'ns' else 1 if ns >= 9.995 else 2}f} {unit}"


def ratio(theirs, ours):
    return theirs / ours


def ratio_text(r):
    # Never rounded up: 1.99 is not 2.0.
    return f"{int(r * 10) / 10:.1f}×"


def difference(theirs, ours):
    r = ratio(theirs, ours)
    # What is closer than this is noise.
    if 0.95 < r < 1.05:
        return "the same"
    # Never rounded in favor of bgpu.
    return f"{ratio_text(r)} faster" if r > 1 else f"{math.ceil(100 * (1 / r - 1))}% slower"


def bars_html(rows):
    out = []
    for label, theirs, ours in rows:
        longest = max(theirs, ours)
        mark = f'<span class="mark" style="left:{100 * theirs / longest:.1f}%"></span>' if ours > theirs else ""
        out.append(
            f'<tr role="row"><th scope="row" role="rowheader">{html.escape(label)}</th>'
            f'<td class="bar" aria-hidden="true"><span class="track"><span class="theirs-bar" style="width:{100 * theirs / longest:.1f}%"></span>'
            f'<span class="fill" style="width:{100 * ours / longest:.1f}%"></span>{mark}</span></td>'
            f'<td role="cell" class="ratio">{difference(theirs, ours)}</td><td role="cell" class="ours">{time_text(ours)}</td>'
            f'<td role="cell" class="theirs">{time_text(theirs)}</td></tr>'
        )
    return "\n".join(out)


def range_text(rows):
    all_ = sorted(ratio(t, o) for _, t, o in rows)
    return f"{ratio_text(all_[0])[:-1]} to {ratio_text(all_[-1])}"


# The colors of GitHub's own light and dark pages, and a red that can be told from both.
THEMES = {
    "light": {"ink": "#1f2328", "muted": "#59636e", "track": "#d1d9e0", "fill": "#dc1f3a"},
    "dark": {"ink": "#f0f6fc", "muted": "#9198a1", "track": "#3d444d", "fill": "#f23652"},
}
FONT = "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Consolas, monospace"


def bars_svg(name, title, rows, theme):
    c = THEMES[theme]
    width, left, right, top, step = 830, 330, 660, 64, 30
    height = top + step * len(rows) + 6
    told = ", ".join(f"{label}: {difference(t, o)}" for label, t, o in rows)
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" font-family="{FONT}" font-size="14">',
        f"<title>{html.escape(title)}. {html.escape(told)}</title>",
        f'<text x="0" y="18" font-weight="600" font-size="15" fill="{c["ink"]}">{html.escape(title)}</text>',
        f'<rect x="{left}" y="38" width="12" height="10" rx="2" fill="{c["fill"]}"/><text x="{left + 18}" y="48" font-size="12" fill="{c["muted"]}">bgpu</text>',
        f'<rect x="{left + 70}" y="38" width="12" height="10" rx="2" fill="{c["track"]}"/><text x="{left + 88}" y="48" font-size="12" fill="{c["muted"]}">{name}, shorter is better</text>',
    ]
    for i, (label, theirs, ours) in enumerate(rows):
        y = top + i * step
        full = (right - left) / max(theirs, ours)
        out += [
            f'<text x="0" y="{y + 15}" fill="{c["ink"]}">{html.escape(label)}</text>',
            f'<path fill="{c["track"]}" d="{rounded(left, y + 4, full * theirs)}"/>',
            f'<path fill="{c["fill"]}" d="{rounded(left, y + 4, full * ours)}"/>',
            f'<text x="{width}" y="{y + 15}" text-anchor="end" font-weight="600" fill="{c["ink"]}">{difference(theirs, ours)}</text>',
        ]
    return "\n".join(out + ["</svg>", ""])


def alt_text(title, rows):
    return f"{title}. " + ", ".join(f"{label}: {difference(t, o)}" for label, t, o in rows) + "."


def write_readme(texts):
    """What the charts say, for who cannot see them."""
    path = ROOT / "README.md"
    text = path.read_bytes().decode()
    for name, alt in texts.items():
        text, found = re.subn(rf'(speed-{name}-light\.svg" width="830" alt=")[^"]*', lambda m: m[1] + html.escape(alt), text)
        assert found == 1
    path.write_bytes(text.encode())


def rounded(x, y, w, h=14, r=4):
    """A bar from x, square there and round at its other end."""
    return f"M{x} {y}h{w - r:.1f}a{r} {r} 0 0 1 {r} {r}v{h - 2 * r}a{r} {r} 0 0 1 -{r} {r}h-{w - r:.1f}z"


WORDS = {
    "wgsl": "struct fn let var return array",
    "hlsl": "struct typedef const return float float2 float3 float4 uint",
    "metal": "struct using constant const return vertex fragment auto uint",
    "glsl": "struct precision highp float int layout in out smooth void return vec3 vec4 uniform",
}


def code_html(text, language):
    text = html.escape(text.strip("\n"), quote=False)
    words = "|".join(WORDS[language].split())
    pattern = rf"(?P<c>//[^\n]*|^#[^\n]*)|(?P<k>\b(?:{words})\b)|(?P<n>(?<![\w.])\d[\w.]*)|(?P<a>@\w+)"

    def paint(m):
        return f'<i class="{m.lastgroup}">{m[0]}</i>'

    return re.sub(pattern, paint, text, flags=re.M)


def hex_html(data, lines):
    out = []
    for at in range(0, lines * 16, 16):
        words = [f"{int.from_bytes(data[k:k + 4], 'little'):08x}" for k in range(at, at + 16, 4)]
        seen = "".join(chr(b) if 32 <= b < 127 else "." for b in data[at:at + 16])
        out.append(f'<i class="c">{at:04x}</i>  {" ".join(words)}  <i class="c">{html.escape(seen)}</i>')
    out.append(f'<i class="c">and {len(data) - lines * 16:,} bytes more</i>')
    return "\n".join(out)


def main():
    about, results = read_results()
    shaders, core, driver = groups(results)
    shader = lambda name: (SITE / "shader" / name).read_text(encoding="utf-8")
    values = {
        "shader_rows": bars_html(shaders),
        "core_rows": bars_html(core),
        "shader_range": range_text(shaders),
        "driver_rows": bars_html(driver),
        "finish_ratio": ratio_text(next(ratio(t, o) for label, t, o in core if label.startswith("Render pass, "))),
        "runs": about["runs"],
        "machine": html.escape(about["machine"]),
        "bgpu_commit": about["bgpu"],
        "bgpu_short": about["bgpu"][:7],
        "wgpu_commit": about["wgpu"],
        "wgpu_short": about["wgpu"][:7],
        "wgsl": code_html((ROOT / "pkg/bgpu-hal-examples/shaders/triangle.wgsl").read_text(encoding="utf-8"), "wgsl"),
        "hlsl": code_html(shader("triangle.hlsl"), "hlsl"),
        "metal": code_html(shader("triangle.metal"), "metal"),
        "glsl": code_html(shader("triangle.frag"), "glsl"),
        "spirv": hex_html((SITE / "shader/triangle.spv").read_bytes(), 20),
    }
    page = (ROOT / "tools/report.html").read_text(encoding="utf-8")
    page = re.sub(r"\{\{(\w+)\}\}", lambda m: values[m[1]], page)
    (SITE / "index.html").write_text(page, encoding="utf-8", newline="\n")
    write_readme({"shaders": alt_text("bnaga against naga", shaders), "core": alt_text("bgpu-core against wgpu-core", core)})
    for theme in THEMES:
        for name, against, title, rows in (("shaders", "naga", "Shader compiler", shaders), ("core", "wgpu-core", "Core, CPU time", core)):
            (ROOT / f"assets/speed-{name}-{theme}.svg").write_text(bars_svg(against, title, rows, theme), encoding="utf-8", newline="\n")


main()
