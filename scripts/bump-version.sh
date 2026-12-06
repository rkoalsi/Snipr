#!/usr/bin/env bash
# Set the app version everywhere it comes from: [workspace.package] in
# Cargo.toml (all crates inherit it) and Cargo.lock.
#
#   scripts/bump-version.sh 0.2.0
#
# The tray menu, `snip --version`, the macOS Info.plist and the package file
# names all read it from there. Nothing is committed or pushed.
set -euo pipefail
cd "$(dirname "$0")/.."

NEW="${1:-}"
if [[ ! "$NEW" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "usage: $0 <version>   e.g. 0.2.0 or 0.2.0-beta.1" >&2
  exit 1
fi

OLD=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Only the first top-level `version = "..."` line: the one in [workspace.package].
awk -v new="$NEW" '!done && /^version = "/ { print "version = \"" new "\""; done = 1; next } { print }' \
  Cargo.toml > Cargo.toml.tmp && mv Cargo.toml.tmp Cargo.toml
cargo update --workspace --quiet

echo "Version: $OLD -> $NEW"
echo
echo "To publish it:"
echo "  git commit -am \"Release $NEW\""
echo "  git tag v$NEW"
echo "  git push origin main v$NEW"
