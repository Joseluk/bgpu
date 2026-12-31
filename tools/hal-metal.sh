#!/bin/bash
# hal-metal.sh [OUT]: compares bgpu-hal's Metal back end with wgpu-hal's on the first adapter: what it reports, the pixels of
# every example that draws off screen, the examples that check themselves, and a window that is drawn on, resized and closed.
# Then it says how long each takes to record 100,000 draws. Only for macOS.
#
# All ours but the last runs with Metal's validation layer on, which must say nothing. A virtual device has no log for what
# shaders print, and both sides warn of it. Needs cargo, and blood on PATH. OUT is
# for what it builds and draws.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(mkdir -p "${1:-target/hal-metal}" && cd "${1:-target/hal-metal}" && pwd)

blood build bgpu_hal_examples.main -o "$out/examples" --release &
CARGO_TARGET_DIR="$out/cargo" cargo build --quiet --release --locked --manifest-path tools/hal-oracle/Cargo.toml --bin hal-oracle-metal
wait $!
theirs="$out/cargo/release/hal-oracle-metal"
failed=0

# ours NAME ARGS...: runs an example, and complains if it fails or the validation layer speaks.
ours() {
    local name=$1; shift
    if ! MTL_DEBUG_LAYER=1 "$out/examples" "$@" --metal > "$out/$name.out" 2> "$out/$name.err"; then
        echo "FAILED: $name"
        tail -8 "$out/$name.err"
        failed=1
        return 1
    fi
    if grep -v "Metal API Validation Enabled\|MTLLogState" "$out/$name.err" | grep -iE "validation|assert|metal\[|MTL"; then echo "MESSAGES: $name"; failed=1; fi
}
same() { if cmp "$1.bgpu" "$1.wgpu"; then echo "same: $2"; else failed=1; fi; }

ours adapters adapters || true
# bgpu also exposes binary archives on Metal. Check that extra feature once per adapter,
# then compare every shared fact with the oracle unchanged.
awk '
    $1 == "A" { adapters[$2] = 1 }
    /^F [0-9]+ PIPELINE_CACHE$/ { caches[$2]++; next }
    { print }
    END {
        for (i in adapters) if (caches[i] != 1) { print "expected one PIPELINE_CACHE on adapter " i > "/dev/stderr"; exit 1 }
        for (i in caches) if (!(i in adapters)) exit 1
    }
' "$out/adapters.out" > "$out/adapters.bgpu"
"$theirs" adapters > "$out/adapters.theirs"
# wgpu says that ETC2, EAC and ASTC formats can be copied and sampled on adapters without their feature. bgpu says that
# they can do nothing there, so expect 0 for those and compare the others unchanged.
awk '
    $1 == "F" { features[$2, $3] = 1 }
    $1 == "T" && $3 ~ /^(etc2|eac|astc)-/ {
        needed = "TEXTURE_COMPRESSION_ETC2"
        if ($3 ~ /^astc-/) needed = "TEXTURE_COMPRESSION_ASTC"
        if ($3 ~ /^astc-.*-hdr$/) needed = "TEXTURE_COMPRESSION_ASTC_HDR"
        if (!(($2, needed) in features)) $4 = 0
    }
    { print }
' "$out/adapters.theirs" > "$out/adapters.wgpu"
if ! diff "$out/adapters.bgpu" "$out/adapters.wgpu" > "$out/adapters.diff"; then head -40 "$out/adapters.diff"; fi
same "$out/adapters" "$(wc -l < "$out/adapters.wgpu" | tr -d ' ') facts of adapters"
for picture in triangle scene halmark rays mesh external layers; do
    # Not every adapter can do the last ones.
    if ! "$theirs" $picture "$out/$picture.wgpu" > /dev/null 2> "$out/$picture.theirs"; then echo "wgpu-hal cannot draw $picture here: $(grep -v "^note" "$out/$picture.theirs" | tail -1)"; continue; fi
    if ours $picture $picture "$out/$picture.bgpu"; then same "$out/$picture" "pixels of $picture"; fi
done
for check in compute commands features window; do if ours $check $check; then grep -v "Metal API Validation Enabled\|MTLLogState" "$out/$check.err"; fi; done
echo "ours, $("$out/examples" record --metal 2>&1 | tail -1)"
echo "theirs, $("$theirs" record 2> /dev/null | tail -1)"
exit $failed
