#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
MODE=update
if [ "${1:-}" = "--check" ]; then
	MODE=check
	shift
fi
OLD="$(node -p "require('./ha-api/snapshot.json').version")"
TAG="${1:-}"
if [ "$MODE" = check ]; then
	TAG="$OLD"
elif [ -z "$TAG" ]; then
	TAG="$(curl -fsSL "https://api.github.com/repos/home-assistant/core/releases/latest" | python3 -c 'import json, sys; print(json.load(sys.stdin)["tag_name"])')"
fi
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir "$WORK/core"
curl -fsSL --retry 3 "https://github.com/home-assistant/core/archive/refs/tags/$TAG.tar.gz" |
	tar xz -C "$WORK/core" --strip-components=1 --wildcards '*/homeassistant/*.py'
node scripts/ha-api.mjs snapshot "$WORK/core" "$TAG" "$WORK/snapshot.json"

if [ "$MODE" = check ]; then
	if ! cmp -s "$WORK/snapshot.json" ha-api/snapshot.json; then
		echo "::error::ha-api/snapshot.json is not what scripts/ha-api.mjs extracts from Home Assistant $TAG. Run scripts/update-snapshot.sh $TAG instead of editing it."
		exit 1
	fi
	echo "ha-api/snapshot.json is the snapshot of Home Assistant $TAG."
	exit 0
fi

node scripts/ha-api.mjs diff ha-api/snapshot.json "$WORK/snapshot.json"
cp "$WORK/snapshot.json" ha-api/snapshot.json
echo "ha-api/snapshot.json is now Home Assistant $TAG (was $OLD). Run scripts/check-api.sh next."
