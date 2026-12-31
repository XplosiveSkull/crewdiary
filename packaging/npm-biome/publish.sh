#!/bin/sh
# Publish order: platform packages first, metapackage last.
# Dry-run by default; pass --publish to actually publish (needs npm
# login + @crewdiary scope). Version must match Cargo.toml.
set -eu
cd "$(dirname "$0")"
VERSION=$(grep -m1 '^version' ../../Cargo.toml | cut -d'"' -f2)
echo "crewdiary npm publish plan for $VERSION (dry-run unless --publish)"
for p in darwin-arm64 darwin-x64 linux-x64 linux-x64-musl linux-arm64 win32-x64; do
  echo "  1. @crewdiary/cli-$p@$VERSION (from release artifact)"
done
echo "  2. crewdiary@$VERSION (metapackage, last)"
if [ "${1:-}" = "--publish" ]; then
  echo "Refusing: assemble platform packages from release artifacts first,"
  echo "verify @crewdiary scope ownership, then publish each with npm publish."
  exit 1
fi
