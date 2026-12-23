#!/bin/sh
# Puts the release of Blood that CI uses in DIR, and prints DIR. Linux x86-64 only.
# BLOOD_VERSION=.. BLOOD_SHA256=.. sh tools/install-blood.sh DIR
set -eu
archive=blood-$BLOOD_VERSION-linux-x86_64.tar.gz
mkdir -p "$1"
cd "$1"
curl -fsSLO --retry 5 --retry-all-errors "https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/$archive"
echo "$BLOOD_SHA256  $archive" | sha256sum -c - >&2
tar -xzf "$archive"
rm "$archive"
echo "$1"
