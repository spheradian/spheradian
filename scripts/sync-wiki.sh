#!/bin/sh
# Regenerate docs/wiki/ and publish it to the GitHub Wiki git remote.
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WIKI_REMOTE="https://github.com/spheradian/spheradian.wiki.git"
INIT_URL="https://github.com/spheradian/spheradian/wiki/_new"

cd "$REPO_ROOT"
python3 "$REPO_ROOT/scripts/build-wiki.py"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

if ! git clone "$WIKI_REMOTE" "$TMP_DIR/wiki" 2>/dev/null; then
	echo "ERROR: Remote wiki git repository does not exist yet: $WIKI_REMOTE" >&2
	echo "Initialize the first placeholder page once in GitHub Web UI:" >&2
	echo "  $INIT_URL" >&2
	echo "Then re-run: ./scripts/sync-wiki.sh" >&2
	exit 1
fi

cp -f "$REPO_ROOT"/docs/wiki/*.md "$TMP_DIR/wiki/"
cd "$TMP_DIR/wiki"

if [ -z "$(git status --porcelain)" ]; then
	echo "GitHub Wiki is already up to date."
	exit 0
fi

git add ./*.md
git commit -m "docs(wiki): sync architecture and design plan (00-19)"
git push origin HEAD
echo "Published Spheradian Wiki successfully."
