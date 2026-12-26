#!/usr/bin/env bash
# Prints what CHANGELOG.md says about a version. Fails when the tag is not the version in
# Cargo.toml, or when the version has no notes:
#   scripts/release-notes.sh v0.1.0
set -euo pipefail

tag="$1"
cd "$(dirname "$0")/.."

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
if [[ "$tag" != "v$version" ]]; then
  echo "The tag is $tag, but Cargo.toml has the version $version." >&2
  exit 1
fi

notes="$(awk -v heading="## [$version]" '
  /^## / { inside = (index($0, heading) == 1); next }
  inside
' CHANGELOG.md)"
if [[ -z "${notes//[[:space:]]/}" ]]; then
  echo "CHANGELOG.md has no notes for the version $version." >&2
  exit 1
fi
printf '%s\n' "$notes"
