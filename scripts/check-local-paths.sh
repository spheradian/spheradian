#!/usr/bin/env bash
# Fails if a tracked file, text or binary, contains a path inside someone's home
# directory. Such a path tells the name of the account that made the file.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# The brackets keep this file from matching itself.
pattern='(/[h]ome|/[U]sers|[\\][U]sers)[/\\][A-Za-z0-9._-]+[/\\]'

# Names the files but not the paths, because CI logs are public.
if files="$(git grep --text --extended-regexp --files-with-matches "$pattern")"; then
  echo "These files contain a path inside a home directory:" >&2
  echo "$files" >&2
  exit 1
fi
