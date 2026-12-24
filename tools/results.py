"""What `tools/bench.sh` measured, as the page, the README and the cards tell it."""
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SITE = ROOT / "site"

# What each line of the results is called here, in order. The submissions of a single pass are left out: they are a few
# microseconds, and say nothing about a program.
SHADERS = {
    "parse": "read WGSL",
    "modules": "read SPIR-V",
    "validate": "validate",
    "SPIR-V": "write SPIR-V",
    "HLSL": "write HLSL",
    "Metal": "write Metal",
    "GLSL": "write GLSL",
    "WGSL": "write WGSL",
}
# A pass is recorded and then finished, and the two are told together: bgpu leaves for the second much of what wgpu does in
# the first, and what a frame pays is both. A lifecycle is to make a thing and to drop it.
CORE = [
    ("buffer lifecycle", "the same, made and dropped"),
    ("texture lifecycle", "200,000 textures with a view, made and dropped"),
    ("bind group lifecycle", "200,000 bind groups of three buffers, made and dropped"),
    ("bind 50,000 textures", "a bind group of 50,000 textures, made and dropped"),
    ("write, copy, submit", "10,000 submissions with a write and a copy each"),
    ("100k dispatches", "a pass of 100,000 dispatches with a bind group each, recorded", "a pass of 100,000 dispatches with a bind group each, finished"),
    ("100k draws", "a pass of 100,000 draws that change everything, recorded", "the same, finished"),
    ("100k draws, bundled", "the same draws into a bundle, recorded", "the bundle, finished"),
    ("run that bundle", "a pass that runs the bundle, recorded and finished"),
]


def read_results():
    """What was measured and where, and then the times."""
    lines = [line.split("\t") for line in (SITE / "results.tsv").read_text(encoding="utf-8").splitlines()]
    about = dict(line for line in lines if len(line) == 2)
    return about, [(line[0], int(line[1]), int(line[2])) for line in lines if len(line) == 3 and line[0] != "what"]


def groups(results):
    """The rows of both charts, the shader compiler and the core: a label, wgpu's nanoseconds and bgpu's."""
    by_name = {}
    for name, theirs, ours in results:
        # `the same, finished` is there for draws and then for rays: the first is meant.
        by_name.setdefault("modules" if " modules, " in name else name, (theirs, ours))

    def row(label, *names):
        return label, sum(by_name[n][0] for n in names), sum(by_name[n][1] for n in names)

    return [row(label, name) for name, label in SHADERS.items()], [row(*r) for r in CORE]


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


def range_text(rows):
    all_ = sorted(ratio(t, o) for _, t, o in rows)
    return f"{ratio_text(all_[0])[:-1]}–{ratio_text(all_[-1])}"


def draws_text(rows):
    """What a render pass gains."""
    return ratio_text(next(ratio(t, o) for label, t, o in rows if label == "100k draws"))


def machine_text(about):
    return about["machine"].split(" 8-Core")[0].replace("AMD ", "")
