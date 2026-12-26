"""python tools/web_compare.py DIR: the pictures of a browser in DIR beside those of native bgpu in DIR/native, pixel by pixel."""
import pathlib, sys
d = pathlib.Path(sys.argv[1]); same = near = 0
for f in sorted(d.glob("*.rgba")):
    n = d / "native" / f.name
    if not n.exists(): print(f"{f.stem}: no native one"); continue
    a, b = f.read_bytes(), n.read_bytes()
    if len(a) != len(b): print(f"{f.stem}: sizes {len(a)} and {len(b)}"); continue
    if a == b: same += 1; print(f"{f.stem}: the same, {len(a) // 4} pixels"); continue
    diffs = [max(abs(x - y) for x, y in zip(a[i:i + 4], b[i:i + 4])) for i in range(0, len(a), 4) if a[i:i + 4] != b[i:i + 4]]
    near += 1; print(f"{f.stem}: {len(diffs)} of {len(a) // 4} pixels differ, {sum(x > 2 for x in diffs)} by more than 2, at most by {max(diffs)}")
print(f"{same} the same, {near} not")
