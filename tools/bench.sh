#!/bin/sh
# sh tools/bench.sh WGPU_CHECKOUT [RUNS]
#
# Times bgpu against naga, wgpu-core and wgpu-hal, and writes `site/results.tsv`: the commits, the machine, and then what was
# done, wgpu's time and bgpu's.
#
# Both sides do the same work, and are built as fast as their compilers can make them: wgpu with fat LTO, one codegen unit,
# x86-64-v3 and no strict asserts; bgpu with -O3 and full LTO. They run by turns, RUNS times (5), and of each the fastest
# counts. The core runs over the back end that does nothing, so that neither a driver nor a GPU is measured; the last two
# lines are the Vulkan back ends with the driver of this machine. Needs cargo, a GPU, and blood on PATH.
set -eu
cd "$(dirname "$0")/.."
[ $# -ge 1 ] || { echo "usage: sh tools/bench.sh WGPU_CHECKOUT [RUNS]" >&2; exit 2; }
wgpu=$(cd "$1" && pwd -P)
runs=${2:-5}
# What is published has to be of a commit.
git diff --quiet HEAD -- pkg tools || { echo "bench.sh: pkg or tools have changes that are not committed" >&2; exit 1; }
mkdir -p target/bench site
out=$PWD/target/bench
case $(uname -s) in MINGW* | MSYS*) wgpu=$(cygpath -m "$wgpu"); out=$(cygpath -m "$out") ;; esac
blood=$(command -v blood || command -v blood.exe)

# wgpu's back end that does nothing, changed as for `tools/parity.sh`. What it adds is off here.
# It is only unpacked if it is another, for cargo builds all of it again.
is=$( (git -C "$wgpu" rev-parse HEAD; cat tools/core-oracle/noop.patch) | git hash-object --stdin)
if [ "$(cat "$out/wgpu/.is" 2> /dev/null)" != "$is" ]; then
    rm -rf "$out/wgpu"
    mkdir -p "$out/wgpu"
    git -C "$wgpu" archive HEAD | tar -xf - -C "$out/wgpu"
    patch -d "$out/wgpu" -p1 --quiet < tools/core-oracle/noop.patch
    echo "$is" > "$out/wgpu/.is"
fi
export CARGO_TARGET_DIR="${BENCH_CARGO:-$out/cargo}"
[ "$(uname -m)" = x86_64 ] && export RUSTFLAGS="-C target-cpu=x86-64-v3"
# build TOOL PATH...: what is at each PATH of the checkout is used instead of downloading it. A patch that a tool has no use for
# would change its Cargo.lock.
build() {
    tool=$1; shift
    options=
    [ "$tool" = core-oracle ] && options=--no-default-features
    for path in "$@"; do set -- "$@" --config "patch.\"https://github.com/gfx-rs/wgpu\".${path##*/}.path=\"$out/wgpu/$path\""; shift; done
    cargo build --quiet --profile fastest $options --manifest-path "tools/$tool/Cargo.toml" "$@"
}
build core-oracle naga wgpu-core wgpu-hal wgpu-types
build naga-oracle naga naga-test
build hal-oracle
build api-bench naga wgpu-core wgpu-hal wgpu-types wgpu
"$blood" build bgpu_core_parity.main --opt 3 --lto full -o "$out/core.exe"
"$blood" build bnaga_bench.main --opt 3 --lto full -o "$out/shaders.exe"
"$blood" build bgpu_bench.main --opt 3 --lto full -o "$out/api.exe"

"$blood" build bgpu_hal_examples.main --opt 3 --lto full -o "$out/driver.exe"

theirs=$CARGO_TARGET_DIR/fastest
shaders=$wgpu/naga/tests/in/wgsl
mkdir -p "$out/spv"
"$theirs/naga-oracle" spv-in-cases "$wgpu/naga/tests/in" "$out/spv" > /dev/null
rm -f "$out"/theirs.*.txt "$out"/ours.*.txt
theirs() {
    "$theirs/naga-oracle" bench 10 "$shaders"/*.wgsl
    "$theirs/naga-oracle" spv-in-bench 10 "$out/spv/tests.cases"
    "$theirs/core-oracle" bench
    "$theirs/api-bench"
    "$theirs/hal-oracle" record
}
ours() {
    { "$out/shaders.exe" 10 "$shaders"/*.wgsl
      "$out/shaders.exe" spv-in 10 "$out/spv/tests.cases"
      "$out/core.exe" bench-calls
      "$out/api.exe"
      "$out/driver.exe" record; } 2>&1 | grep -v ": left out: "
}
# All runs on the same processors, on both sides: to be moved from one to another costs more than some of what is timed.
# keep_on MASK LIST: the same ones, for Windows and for Linux.
keep_on() {
    case $(uname -s) in
        MINGW* | MSYS*) powershell.exe -NoProfile -Command "(Get-Process -Id $(cat /proc/$$/winpid)).ProcessorAffinity = $1" ;;
        Linux) taskset -pc "$2" $$ > /dev/null ;;
    esac
}
# What four threads do at once goes on four cores, of which each may be two processors.
keep_on 0x5500 0-3
n=0
while [ $n -lt "$runs" ]; do
    n=$((n + 1))
    "$theirs/core-oracle" bench threads > "$out/theirs.$n.txt"
    "$out/core.exe" bench-calls threads > "$out/ours.$n.txt" 2>&1
done
# And all else on one.
keep_on 0x400 2
n=0
while [ $n -lt "$runs" ]; do
    n=$((n + 1))
    echo "run $n of $runs" >&2
    # Who goes first changes, so that what the first one leaves behind does not always help the same side.
    if [ $((n % 2)) = 0 ]; then sides="theirs ours"; else sides="ours theirs"; fi
    for side in $sides; do "$side" >> "$out/$side.$n.txt"; done
done

# Both print the same lines in the same order: a name, a time, and how much work it was, which must be the same.
awk '
    function fail(why) { print "bench.sh: " why > "/dev/stderr"; bad = 1; exit 1 }
    function keep(n, name, ns, work) {
        if (n in names && names[n] != name) fail("not the same: " names[n] " and " name)
        if (n in works && works[n] != work) fail("not the same work in " name ":" works[n] " and" work)
        names[n] = name; works[n] = work
        if (!((n, side) in best) || ns < best[n, side]) best[n, side] = ns
        if (n > count) count = n
    }
    FNR == 1 { at = 0 }
    { sub(/\r$/, "") }
    /./ {
        at++
        side = FILENAME ~ /ours\.[0-9]+\.txt$/
        work = ""
        if (match($0, /^record: [0-9]+ us for 100000 draws, /)) {
            # Two times in one line.
            rest = substr($0, RLENGTH + 1)
            split($0, t, " ")
            keep(at, "Vulkan, 100,000 draws", t[2] * 1000, "")
            keep(at + 1, "Vulkan, 100,000 draws with a bind group each", rest * 1000, "")
            next
        }
        if (match($0, /: [0-9]+ (us|ms)/)) {
            name = substr($0, 1, RSTART - 1)
            split(substr($0, RSTART + 2, RLENGTH - 2), t, " ")
            rest = substr($0, RSTART + RLENGTH)
            # Of what takes long there are so many that the time of one is the better number.
            if (t[2] == "ms" && match(rest, /[0-9]+ ns each/)) ns = substr(rest, RSTART) + 0
            else ns = t[1] * (t[2] == "ms" ? 1000000 : 1000)
            if (rest ~ / out$/) work = rest
        } else fail("cannot read: " $0)
        keep(at, name, ns, work)
    }
    END {
        if (bad) exit 1
        print "what\twgpu ns\tbgpu ns"
        for (i = 1; i <= count; i++) print names[i] "\t" best[i, 0] "\t" best[i, 1]
    }
' "$out"/theirs.*.txt "$out"/ours.*.txt > "$out/results.tsv"
{
    printf 'bgpu\t%s\n' "$(git rev-parse HEAD)"
    printf 'wgpu\t%s\n' "$(git -C "$wgpu" rev-parse HEAD)"
    printf 'machine\t%s, %s\n' "$( (sed -n 's/^model name.*: *//p' /proc/cpuinfo 2> /dev/null || sysctl -n machdep.cpu.brand_string) | head -1 | sed 's/ *$//')" "$(uname -s | sed 's/^\(MINGW\|MSYS\).*/Windows/')"
    printf 'runs\t%s\n' "$runs"
    cat "$out/results.tsv"
} > site/results.tsv
awk -F '\t' 'NR > 5 { printf "%-75s %12d %12d  %5.2fx\n", $1, $2, $3, $2 / ($3 ? $3 : 1) }' site/results.tsv
