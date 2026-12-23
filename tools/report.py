"""python tools/report.py: makes the report in `site/` and the charts of the README.

All the times come from `site/results.tsv`, which `tools/bench.sh` writes, so that the page, the README and the cards of
`tools/cards.py` always agree. `tools/report.html` is the page without its figures; what it wants is written there as
{{name}}.
"""
import html
import re

import cards
from results import ROOT, SITE, difference, draws_text, groups, machine_text, range_text, read_results, time_text


def rows_html(rows):
    out = []
    for label, theirs, ours in rows:
        longest = max(theirs, ours)
        out.append(
            f'<tr role="row"><th scope="row" role="rowheader">{html.escape(label)}</th>'
            f'<td class="bar" aria-hidden="true"><span class="track" style="width:{100 * theirs / longest:.1f}%"></span><span class="fill" style="width:{100 * ours / longest:.1f}%"></span></td>'
            f'<td role="cell" class="gain">{difference(theirs, ours)}</td><td role="cell" class="ours">{time_text(ours)}</td>'
            f'<td role="cell" class="theirs">{time_text(theirs)}</td></tr>'
        )
    return "\n".join(out)


def alt_text(title, rows):
    return f"{title}. " + ", ".join(f"{label}: {difference(t, o)}" for label, t, o in rows) + "."


def write_readme(texts):
    """What the charts say, for who cannot see them."""
    path = ROOT / "README.md"
    text = path.read_bytes().decode()
    for name, alt in texts.items():
        text, found = re.subn(rf'(speed-{name}\.svg" width="830" alt=")[^"]*', lambda m: m[1] + html.escape(alt), text)
        assert found == 1
    path.write_bytes(text.encode())


WORDS = {
    "wgsl": "struct fn let var return array",
    "hlsl": "struct typedef const return float float2 float3 float4 uint",
    "metal": "struct using constant const return vertex fragment auto uint",
    "glsl": "struct precision highp float int layout in out smooth void return vec3 vec4 uniform",
}


def code_html(text, language):
    text = html.escape(text.strip("\n"), quote=False)
    words = "|".join(WORDS[language].split())
    # Comments, words of the language, numbers, names, and the rest: it is dim, and names are not.
    pattern = rf"(?P<c>//[^\n]*|^#[^\n]*)|(?P<k>\b(?:{words})\b|@\w+)|(?P<n>(?<![\w.])\d[\w.]*)|(?P<x>&\w+;)|(?P<w>[A-Za-z_]\w*)"

    def paint(m):
        return m[0] if m.lastgroup == "x" else f'<i class="{m.lastgroup}">{m[0]}</i>'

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
    shaders, core = groups(results)
    shader = lambda name: (SITE / "shader" / name).read_text(encoding="utf-8")
    values = {
        "shader_rows": rows_html(shaders),
        "core_rows": rows_html(core),
        "shader_range": range_text(shaders),
        "draws_ratio": draws_text(core),
        "runs": about["runs"],
        "machine": html.escape(machine_text(about)),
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
    for name, image in cards.charts(with_lockup=False).items():
        (ROOT / f"assets/speed-{name}.svg").write_text(image.svg(), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
