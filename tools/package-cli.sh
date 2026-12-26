#!/bin/sh
# Build the desktop programs and check the archive contents before packing.
set -eu
cd "$(dirname "$0")/.."
case $(uname -s) in
    MINGW*|MSYS*) package=bgpu-windows-x86_64 exe=.exe ;;
    Linux) package=bgpu-linux-x86_64 exe= ;;
    *) echo "Unsupported packaging host" >&2; exit 1 ;;
esac
case $(uname -m) in x86_64|amd64) ;; *) echo "Expected an x86-64 host" >&2; exit 1 ;; esac
mkdir -p target
out=$(mktemp -d target/cli.XXXXXXXX)
for name in bgpu-examples bgpu-info bgpu-player bnaga; do
    entry=$(echo "$name" | tr - _)
    if [ "$name" = bnaga ]; then entry=bnaga_cli; fi
    blood build "$entry.main" --release -o "$out/$name$exe"
done
cp LICENSE THIRD-PARTY-NOTICES.md "$out/"
cp tools/CLI.md "$out/README.md"
"$out/bgpu-examples$exe" > target/examples.txt
grep -q 'picture cube' target/examples.txt
"$out/bgpu-info$exe" --help
echo '@compute @workgroup_size(1) fn main() {}' > target/check.wgsl
"$out/bnaga$exe" target/check.wgsl target/check.spv
test -s target/check.spv
if [ "$exe" ]; then
    python -m zipfile -c "target/$package.zip" "$out"/*.exe "$out"/*.md "$out/LICENSE"
else
    tar -C "$out" -czf "target/$package.tar.gz" bgpu-examples bgpu-info bgpu-player bnaga README.md LICENSE THIRD-PARTY-NOTICES.md
fi
