#!/bin/sh
# Checks bgpu against wgpu, and bnaga against naga over naga's own WGSL tests:
# sh tools/parity.sh WGPU_CHECKOUT [core|shaders]
set -eu
part=${2:-all}
case $#:$part in 1:all | 2:core | 2:shaders) ;; *)
    echo "usage: sh tools/parity.sh WGPU_CHECKOUT [core|shaders]" >&2
    exit 2
    ;;
esac
wgpu=$(cd "$1" && pwd -P)
case $(uname -s) in MINGW* | MSYS*) wgpu=$(cygpath -m "$wgpu") ;; esac
cd "$(dirname "$0")/.."
out=target/parity
rm -rf "$out"
mkdir -p "$out/rebuilt" "$out/ir" "$out/errors"

# Uses the naga in the checkout instead of downloading it again.
oracle() {
    cargo run --release --quiet --manifest-path tools/naga-oracle/Cargo.toml \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".naga.path=\"$wgpu/naga\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".naga-test.path=\"$wgpu/naga-test\"" -- "$@"
}
shaders=$wgpu/naga/tests/in/wgsl

if [ "$part" != shaders ]; then

echo "Types: bgpu-types answers what wgpu-types does."
blood build bgpu_types_parity.main -o "$out/types-parity"
"$out/types-parity" > "$out/types.txt"
cargo run --release --quiet --manifest-path tools/types-oracle/Cargo.toml \
    --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-types.path=\"$wgpu/wgpu-types\"" -- compare "$out/types.txt"

echo "Core: bgpu-core tracks, initializes, limits and checks pipelines as wgpu-core does."
core() {
    cargo run --release --quiet --manifest-path tools/core-logic-oracle/Cargo.toml \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".naga.path=\"$wgpu/naga\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-core.path=\"$wgpu/wgpu-core\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-hal.path=\"$wgpu/wgpu-hal\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-types.path=\"$wgpu/wgpu-types\"" -- "$@"
}
blood build bgpu_core_parity.main -o "$out/core-parity"
for what in track init rest; do
    "$out/core-parity" $what 1 20000 "$out/$what.txt"
    core $what "$out/$what.txt" 1 20000
done
mkdir -p "$out/internal"
"$out/core-parity" internal "$out/internal"
core internal "$out/internal"
own=$PWD/tools/core-logic-oracle/shaders
case $(uname -s) in MINGW* | MSYS*) own=$(cygpath -m "$own") ;; esac
for from in "$shaders" "$own"; do
    rm -rf "$out/pipelines"
    core cases "$from" "$out/pipelines"
    "$out/core-parity" validation "$from" "$out/pipelines"
    core validation "$out/pipelines"
done

echo "Calls: bgpu-core answers each call as wgpu-core does, and makes the same calls on the back end."
# wgpu's back end that does nothing, changed to write down its calls.
noop=$out/wgpu-noop
mkdir -p "$noop"
git -C "$wgpu" archive HEAD | tar -xf - -C "$noop"
patch -d "$noop" -p1 --quiet < tools/core-oracle/noop.patch
noop=$(cd "$noop" && pwd -P)
case $(uname -s) in MINGW* | MSYS*) noop=$(cygpath -m "$noop") ;; esac
cargo_features=
calls() {
    cargo run --release --quiet --manifest-path tools/core-oracle/Cargo.toml $cargo_features \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".naga.path=\"$noop/naga\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-core.path=\"$noop/wgpu-core\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-hal.path=\"$noop/wgpu-hal\"" \
        --config "patch.\"https://github.com/gfx-rs/wgpu\".wgpu-types.path=\"$noop/wgpu-types\"" -- "$@"
}
for what in fixed core resources pipelines render rays; do
    from=tools/core-oracle/calls
    run=run
    if [ $what != fixed ]; then
        # Some of these make wgpu panic, which run-made leaves out.
        from=$out/made/$what
        run=run-made
        calls make $what "$from" 1 100
    fi
    mkdir -p "$out/calls/$what"
    calls $run "$from" "$out/calls/$what"
    "$out/core-parity" calls "$from" "$out/calls/$what"
    calls compare "$from" "$out/calls/$what"
done

# wgpu accepts an unaligned count offset, forbidden by Vulkan and D3D12.
# Replay the same mesh draw with offset 2 and require bgpu's error at finish.
mkdir -p "$out/unaligned"
sed 's/^P116\.counted DrawMeshTasks IB 0 IB 4 1/P116.counted DrawMeshTasks IB 0 IB 2 1/' \
    tools/core-oracle/calls/mesh.calls > "$out/unaligned/mesh.calls"
"$out/core-parity" calls "$out/unaligned" "$out/unaligned"
sed -n '/^finish E116 C116$/{n;p;}' "$out/unaligned/mesh.bgpu" | grep -F 'Indirect buffer offset 2 is not a multiple of 4'

echo "Traces: bgpu-core writes down what a device is asked for as wgpu-core does."
rm -rf "$out/traces"
cargo_features="--features trace"
calls trace tools/core-oracle/calls "$out/traces/wgpu"
"$out/core-parity" trace tools/core-oracle/calls "$out/traces/bgpu"
calls compare-traces "$out/traces/wgpu" "$out/traces/bgpu"

echo "Player: the tests of wgpu's player go well on every API that is here."
blood build bgpu_player.main -o "$out/player"
"$out/player" test "$wgpu/player/tests/player/data/all.ron"

fi
if [ "$part" != core ]; then

blood build bnaga_cli.main -o "$out/bnaga"
blood build bnaga_parity.main -o "$out/bnaga-parity"

echo "Syntax trees: naga builds the same IR from each shader and from bnaga's reconstruction of it."
"$out/bnaga-parity" syntax "$out/rebuilt" "$shaders"/*.wgsl
oracle ir "$shaders" "$out/rebuilt"

echo "IR: bnaga builds what naga does."
"$out/bnaga-parity" ir "$out/ir" "$shaders"/*.wgsl
oracle modules "$shaders" "$out/ir"

echo "Validation: bnaga finds out what naga does."
oracle info "$shaders" "$out/ir"

echo "Overrides: bnaga makes what naga does of each entry point once its overrides are set."
oracle specialized "$shaders" "$out/ir"

echo "SPIR-V: bnaga writes what naga does, with the options of naga's tests and with others."
oracle options "$shaders" "$out/options"
mkdir -p "$out/spv"
"$out/bnaga-parity" spv "$out/spv" "$out/options" "$shaders"/*.wgsl
oracle spv "$shaders" "$out/spv"

own=$PWD/tools/naga-oracle/shaders
case $(uname -s) in MINGW* | MSYS*) own=$(cygpath -m "$own") ;; esac

echo "HLSL: bnaga writes what naga does, for naga's shaders and for ours, with 60 sets of options."
oracle options "$own/hlsl" "$out/options-own"
mkdir -p "$out/hlsl" "$out/hlsl-own"
"$out/bnaga-parity" hlsl "$out/hlsl" "$out/options" "$shaders"/*.wgsl
oracle hlsl "$shaders" "$out/hlsl"
"$out/bnaga-parity" hlsl "$out/hlsl-own" "$out/options-own" "$own"/hlsl/*.wgsl
oracle hlsl "$own/hlsl" "$out/hlsl-own"

echo "Metal: the same, and for altered IR too."
for from in "$shaders" "$own/msl"; do
    rm -rf "$out/msl"
    oracle msl-options "$from" "$out/msl"
    "$out/bnaga-parity" msl "$out/msl" "$from"/*.wgsl
    oracle msl "$from" "$out/msl"
    "$out/bnaga-parity" msl-variants "$out/msl" "$from"/*.wgsl
    oracle msl-variants "$from" "$out/msl"
done

echo "GLSL: the same, and what it says about bindings."
for from in "$shaders" "$own/glsl"; do
    rm -rf "$out/glsl"
    mkdir -p "$out/glsl"
    oracle glsl-options "$from" "$out/glsl"
    "$out/bnaga-parity" glsl "$out/glsl" "$from"/*.wgsl
    oracle glsl "$from" "$out/glsl"
    "$out/bnaga-parity" glsl-variants "$out/glsl" "$from"/*.wgsl
    oracle glsl-variants "$from" "$out/glsl"
done

echo "WGSL: the same, and bnaga reads back what it wrote."
mkdir -p "$out/wgsl"
"$out/bnaga-parity" wgsl "$out/wgsl" "$shaders"/*.wgsl
oracle wgsl-out "$shaders" "$out/wgsl"

echo "Reading SPIR-V: the same IR and the same errors, for naga's modules, random ones and broken ones."
mkdir -p "$out/spv-in"
oracle spv-in-cases "$wgpu/naga/tests/in" "$out/spv-in"
oracle spv-in-made "$out/spv-in/made.cases" 5000 1
oracle spv-in-broken "$out/spv-in/tests.cases" "$out/spv-in/broken.cases" 100 1
for cases in tests written made broken; do
    "$out/bnaga-parity" spv-in "$out/spv-in/$cases.results" "$out/spv-in/$cases.cases"
    oracle spv-in "$out/spv-in/$cases.cases" "$out/spv-in/$cases.results"
done

echo "Reading GLSL: the same IR and the same errors, for naga's shaders, its own GLSL and mutants of them."
oracle glsl-cases "$wgpu/naga" "$out/glsl-in" 10
"$out/bnaga-parity" glsl-in "$out/glsl-in/out" "$out/glsl-in/list.txt"
oracle glsl-in "$out/glsl-in/list.txt" "$out/glsl-in/out"

echo "Errors: bnaga refuses what naga does, in the same words, with every capability and with none."
oracle cases "$wgpu/naga/tests/naga/wgsl_errors.rs" "$out/errors"
"$out/bnaga" --bulk-validate "$out"/errors/*.wgsl 2> "$out/all.txt" || true
oracle errors "$out/errors" all "$out/all.txt"
"$out/bnaga" --bulk-validate --capabilities multisampled_shading,cube_array_textures "$out"/errors/*.wgsl 2> "$out/core.txt" || true
oracle errors "$out/errors" core "$out/core.txt"

echo "Ids: bnaga refuses a module whose ids point at nothing, in naga's words."
mkdir -p "$out/handles"
"$out/bnaga-parity" handles "$out/handles" 6 "$shaders"/*.wgsl
oracle handles "$out/handles"

echo "Doc comments: bnaga keeps what naga does, in naga's shaders and in copies with comments put in."
mkdir -p "$out/docs/out"
oracle docs-cases "$wgpu/naga" "$out/docs/in" 4
# Too many files for one command line.
printf '%s\n' "$out"/docs/in/*.wgsl | xargs "$out/bnaga-parity" docs "$out/docs/out"
oracle docs "$out/docs/in" "$out/docs/out"

echo "Graphs: bnaga writes the .dot files naga does."
mkdir -p "$out/dot"
"$out/bnaga-parity" dot "$out/dot" "$shaders"/*.wgsl
oracle dot "$shaders" "$out/dot"

echo "Text: bnaga writes modules and what validation found out as naga's .txt."
mkdir -p "$out/txt/out" "$out/txt/made-out"
oracle txt-cases "$out/txt/made" 200
"$out/bnaga-parity" txt "$out/txt/out" "$shaders"/*.wgsl
oracle txt "$shaders" "$out/txt/out"
"$out/bnaga-parity" txt "$out/txt/made-out" "$out"/txt/made/*.wgsl
oracle txt "$out/txt/made" "$out/txt/made-out"

echo "Binary: bnaga reads and writes naga's .bin."
mkdir -p "$out/bin/out" "$out/bin/docs-out"
"$out/bnaga-parity" bin "$out/bin/out" "$shaders"/*.wgsl
oracle bin "$shaders" "$out/bin/out"
printf '%s\n' "$out"/docs/in/*.wgsl | xargs "$out/bnaga-parity" bin "$out/bin/docs-out"
oracle bin "$out/docs/in" "$out/bin/docs-out"

echo "Diagnostics: bnaga shows errors on their source as naga does, and made-up ones as codespan-reporting does."
mkdir -p "$out/diag/out" "$out/diag/errors-out"
oracle diag-cases "$out/diag/cases" 3000
printf '%s\n' "$out"/diag/cases/*.case | xargs "$out/bnaga-parity" diag "$out/diag/out"
oracle diag "$out/diag/cases" "$out/diag/out"
"$out/bnaga-parity" diag "$out/diag/errors-out" "$out"/errors/*.wgsl
oracle diag "$out/errors" "$out/diag/errors-out"

echo "naga's tests: the shaders written in the sources of its tests say what naga says of them."
for from in tests/naga/validation.rs tests/naga/spirv_capabilities.rs tests/naga/spirv_debug_info.rs \
    src/front/wgsl/tests.rs src/front/wgsl/error.rs src/front/wgsl/parse/lexer.rs src/front/wgsl/parse/directive.rs \
    src/front/glsl/parser_tests.rs; do
    name=$(echo "$from" | tr '/.' '__')
    mkdir -p "$out/tests/$name" "$out/tests/$name-out"
    oracle cases "$wgpu/naga/$from" "$out/tests/$name"
    "$out/bnaga-parity" diag "$out/tests/$name-out" "$out/tests/$name"/*
    oracle diag "$out/tests/$name" "$out/tests/$name-out"
done

fi
