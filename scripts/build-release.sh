#!/usr/bin/env bash
# Builds the files of a release into a new folder: the program in an archive, the Debian package
# and the checksums of both. Needs cargo-deb:
#   scripts/build-release.sh dist
set -euo pipefail

output="$(realpath -m "$1")"
cd "$(dirname "$0")/.."
mkdir "$output"

version="$(cargo pkgid | sed 's/.*[#@]//')"
name="spheradian-$version-$(uname -m)-linux"

# Also builds the program in target/release.
cargo deb --locked --output "$output/"

folder="$(mktemp -d)"
trap 'rm -r "$folder"' EXIT
mkdir "$folder/$name"
install -m 755 target/release/spheradian "$folder/$name/"
install -m 644 README.md LICENSE NOTICE assets/fonts/OFL.txt "$folder/$name/"
tar --create --gzip --owner=0 --group=0 --directory "$folder" --file "$output/$name.tar.gz" "$name"

cd "$output"
sha256sum -- *.deb *.tar.gz | tee SHA256SUMS
