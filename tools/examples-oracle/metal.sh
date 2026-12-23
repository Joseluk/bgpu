#!/bin/bash
# metal.sh WGPU [OUT]: compares the pictures of bgpu-examples on Metal with those that wgpu's examples draw on the same
# machine, runs those that only compute, and checks one in a window. Only for macOS. It takes seven minutes on GitHub's.
#
# WGPU is a checkout of wgpu at WGPU_REV of CI. It gets the tests of more-tests.patch, for examples that have none. OUT is for
# what is built and drawn. Needs cargo, and blood on PATH.
set -euo pipefail
cd "$(dirname "$0")/../.."
wgpu=$(cd "$1" && pwd)
out=$(mkdir -p "${2:-target/examples-metal}" && cd "${2:-target/examples-metal}" && pwd)
failed=0

blood build bgpu_examples.main -o "$out/examples" --release &
ours=$!
CARGO_TARGET_DIR="$out/oracle" cargo build --quiet --release --manifest-path tools/examples-oracle/Cargo.toml
grep -q uniform_values::shot "$wgpu/examples/features/src/lib.rs" || git -C "$wgpu" apply "$PWD/tools/examples-oracle/more-tests.patch"
(
    cd "$wgpu"
    # How well the programs are compiled changes no picture, and this takes far less.
    export WGPU_BACKEND=metal CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
    WGPU_INFO_SAVE_GPUCONFIG_REPORT=1 cargo test --quiet -p wgpu-info generate_gpuconfig_report > "$out/config.txt" 2>&1 || { tail -30 "$out/config.txt"; exit 1; }
    # Its tests also hold the pictures against screenshots of other machines, which is not what counts here.
    cargo test -p wgpu-examples -- --test-threads=1 > "$out/wgpu.txt" 2>&1 || true
    grep "^test \[Unsupported\|^test result\|FAIL" "$out/wgpu.txt" || { tail -30 "$out/wgpu.txt"; exit 1; }
    echo "wgpu has drawn after $SECONDS seconds"
    # Without a screenshot to hold it against, a test leaves the picture as the screenshot.
    for name in $(git ls-files --others --exclude-standard examples/features/src | grep "/screenshot.png$"); do mv "$name" "${name%.png}-metal-actual.png"; done
    for name in storage_texture render_to_texture; do
        cargo run --quiet -p wgpu-examples --bin wgpu-examples "$name" "examples/features/src/$name/screenshot-metal-actual.png" > "$out/$name.wgpu.txt" 2>&1 || tail -5 "$out/$name.wgpu.txt"
    done
)
wait $ours

echo "both are built after $SECONDS seconds"
WGPU_CHECKOUT=$wgpu bash tools/examples-oracle/draw.sh "$out/examples" metal "$out/pictures"
"$out/oracle/release/examples-oracle" "$out/pictures" "$wgpu" metal || failed=1
export WGPU_BACKEND=metal MTL_DEBUG_LAYER=1
for name in $("$out/examples" | sed -n "s/^compute //p"); do
    if "$out/examples" "$name" > "$out/$name.txt" 2>&1; then echo "$name: runs"; else echo "$name: exit $?, $(tail -1 "$out/$name.txt")"; failed=1; fi
done
"$out/examples" check-window cube || failed=1
echo "done after $SECONDS seconds"
exit $failed
