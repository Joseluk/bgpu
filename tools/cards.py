"""python tools/cards.py DIRECTORY [CHROME]: draws the cards to share, as SVG and as PNG, `site/card.png`, which is what
others show of a link to the page, and `assets/social-preview.png`, the same for the repository.

The times come from `site/results.tsv`, like those of the page. Headless Chrome turns the SVG images into PNG.
"""
import pathlib
import subprocess
import sys
import tempfile

import ink
from results import ROOT, SITE, difference, draws_text, groups, machine_text, range_text, read_results, time_text

LEFT, RIGHT = 96, 1504


def start(title, height=900, lockup="lockup.svg"):
    image = ink.Image(1600, height, title, with_smoke=True)
    image.picture(LEFT - 4, 62, 112, SITE / lockup)
    return image


def end(image, left, right="joseluk.github.io/bgpu"):
    for x, text in ((LEFT, left), (RIGHT, right)):
        image.text(x, image.height - 54, text, 24, ink.GREY, end=x == RIGHT)
    return image


def chart(title, lead, rows, ours, theirs, note, with_lockup=True):
    """A card, or without the lockup a picture for the README."""
    image = start(title) if with_lockup else ink.Image(1600, 760, title, with_smoke=True)
    # As far apart as there is room for.
    top, step = image.height - 596, min(60, 484 // len(rows))
    image.line(LEFT, top - 60, lead, 36)
    bar, width = 508, 480
    image.text(LEFT, top, "work", 24, ink.DIM)
    image.text(bar, top, ours, 24, ink.RED_TEXT)
    image.text(bar + width, top, f"{theirs} (100%)", 24, ink.DIM, end=True)
    image.text(1354, top, ours, 24, ink.DIM, end=True)
    image.text(RIGHT, top, theirs, 24, ink.DIM, end=True)
    for i, (label, slow, fast) in enumerate(rows):
        y = top + 52 + i * step
        image.text(LEFT, y, label, 32, ink.WHITE, "bold")
        image.bar(bar, y - 28, width, 36, fast / slow, i + 1, 3)
        image.text(1216, y, difference(slow, fast), 32, ink.RED_TEXT, end=True)
        image.text(1354, y, time_text(fast), 26, ink.WHITE, "bold", end=True)
        image.text(RIGHT, y, time_text(slow), 26, ink.DIM, end=True)
    return end(image, note)


def cover(shaders, core, height):
    image = start("bgpu: wgpu, ported to Blood", height)
    lines = [
        ["wgpu, ported to Blood. ", ["same pixels"], ", same errors."],
        ["shader compiler: up to ", [f"{range_text(shaders).split('–')[1]} faster"], " than naga."],
        ["100,000 draws: ", [f"{draws_text(core)} faster"], " in the core."],
        ["Vulkan, Direct3D 12, Metal and OpenGL,"],
        ["with ", ["ray tracing"], " and ", ["mesh shaders"], "."],
    ]
    for i, line in enumerate(lines):
        image.line(LEFT, 310 + (height - 840) // 3 + i * 84, line, 44)
    return end(image, "github.com/Joseluk/bgpu · MIT · pure Blood")


def bnaga(shaders, height):
    image = start("bnaga: naga, ported to Blood", height, "lockup-bnaga.svg")
    lines = [
        ["a shader compiler in ", ["pure Blood"], ": no FFI."],
        ["reads WGSL, SPIR-V and GLSL."],
        ["writes WGSL, SPIR-V, GLSL, HLSL and Metal."],
        [["same output"], " as naga, ", [f"{range_text(shaders)} faster"], "."],
    ]
    for i, line in enumerate(lines):
        image.line(LEFT, 330 + (height - 840) // 3 + i * 84, line, 44)
    return end(image, "github.com/Joseluk/bgpu/tree/main/pkg/bnaga", "MIT")


def charts(with_lockup=True):
    about, results = read_results()
    shaders, core = groups(results)
    machine = machine_text(about)
    return {
        "shaders": chart(
            "The shader compiler of bgpu against naga", ["the shader compiler. ", [f"{range_text(shaders)} faster"], " than naga, same output."],
            shaders, "bnaga", "naga", f"{machine} · naga's own test shaders · fastest of {about['runs']} runs", with_lockup),
        "core": chart(
            "The core of bgpu against wgpu-core", ["the core. ", [f"{range_text(core)} faster"], " than wgpu-core, same calls."],
            core, "bgpu", "wgpu", f"{machine} · CPU time, over a no-op back end", with_lockup),
    }


def draw(image, svg, png, chrome, scratch):
    svg.write_text(image.svg(), encoding="utf-8", newline="\n")
    page = scratch / "page.html"
    page.write_text(f'<body style="margin:0;background:#0c0c0c"><img src="{svg.as_uri()}" style="display:block">', encoding="utf-8")
    options = ["--headless=new", "--hide-scrollbars", "--no-first-run", "--allow-file-access-from-files", f"--user-data-dir={scratch}", "--virtual-time-budget=4000"]
    subprocess.run([chrome, *options, f"--window-size={image.width},{image.height}", f"--screenshot={png}", page.as_uri()], check=True, capture_output=True, timeout=120)
    print(png)


def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    chrome = sys.argv[2] if len(sys.argv) > 2 else "chrome"
    out.mkdir(parents=True, exist_ok=True)
    shaders, core = groups(read_results()[1])
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as scratch:
        scratch = pathlib.Path(scratch)
        for name, image in {"cover": cover(shaders, core, 900), "bnaga": bnaga(shaders, 900), **charts()}.items():
            draw(image, out / f"{name}.svg", out / f"{name}.png", chrome, scratch)
        draw(cover(shaders, core, 840), scratch / "card.svg", SITE / "card.png", chrome, scratch)
        draw(cover(shaders, core, 800), scratch / "card.svg", ROOT / "assets/social-preview.png", chrome, scratch)


if __name__ == "__main__":
    main()
