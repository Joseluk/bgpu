#!/bin/sh
# Puts the release of Blood that CI uses in DIR, and prints DIR. Linux x86-64 and macOS only.
# BLOOD_VERSION=.. BLOOD_SHA256=.. sh tools/install-blood.sh DIR
set -eu
case $(uname -s) in
    Darwin) archive=blood-$BLOOD_VERSION-macos-arm64.tar.gz ;;
    *) archive=blood-$BLOOD_VERSION-linux-x86_64.tar.gz ;;
esac
mkdir -p "$1"
cd "$1"
curl -fsSLO --retry 5 --retry-all-errors "https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/$archive"
echo "$BLOOD_SHA256  $archive" | shasum -a 256 -c - >&2
tar -xzf "$archive"
rm "$archive"
echo "$1"
