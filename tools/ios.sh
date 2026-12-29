#!/bin/bash
# Build the UIKit example for both arm64 targets. Run on a Mac with Xcode.
set -euo pipefail
cd "$(dirname "$0")/.."
src=pkg/bgpu-ios-example
out=target/ios
build() {
    local target=$1 sdk=$2 triple=$3 dir="$out/$1"
    mkdir -p "$dir/Triangle.app"
    blood build bgpu_ios_example --target "$target" --emit staticlib --release \
        --emit-header "$dir/triangle.h" -o "$dir/libtriangle.a"
    xcrun --sdk "$sdk" clang -target "$triple" -isysroot "$(xcrun --sdk "$sdk" --show-sdk-path)" \
        -fobjc-arc -I"$dir" "$src/main.m" "$dir/libtriangle.a" \
        -framework Foundation -framework UIKit -framework Metal -framework QuartzCore \
        -o "$dir/Triangle.app/Triangle"
    cp "$src/Info.plist" "$dir/Triangle.app/"
}

build ios-arm64 iphoneos arm64-apple-ios17.4
build ios-sim-arm64 iphonesimulator arm64-apple-ios17.4-simulator
if [[ ${1:-} != --run ]]; then exit 0; fi

# Use a private simulator so the developer's current device stays untouched.
app="$out/ios-sim-arm64/Triangle.app"
codesign --force --sign - "$app"
id=$(xcrun simctl create "bgpu-$$" com.apple.CoreSimulator.SimDeviceType.iPhone-16)
cleanup() {
    xcrun simctl shutdown "$id" || true
    xcrun simctl delete "$id"
}
trap cleanup EXIT
xcrun simctl bootstatus "$id" -b
xcrun simctl install "$id" "$app"
SIMCTL_CHILD_BGPU_IOS_TEST=1 SIMCTL_CHILD_MTL_DEBUG_LAYER=1 \
    xcrun simctl launch --console "$id" org.bgpu.Triangle 2>&1 | tee "$out/simulator.log"
grep -q 'bgpu presented ' "$out/simulator.log"
