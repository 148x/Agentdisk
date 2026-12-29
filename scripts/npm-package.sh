#!/usr/bin/env bash
# Makes the npm package from release archives.
# Usage: ./scripts/npm-package.sh <folder with agentdisk-v<version>-<target>.tar.gz/.zip> [target...]
# Without targets all of them must be there. Writes agentdisk-npm-<version>.tgz to the same folder.
set -euo pipefail
dist="$(cd "$1" && pwd)"; shift
cd "$(dirname "$0")/.."
if [ $# -eq 0 ]; then
  # The launcher is the one list of what the package holds.
  mapfile -t targets < <(grep -oE "'[a-z0-9_]+-(unknown|apple|pc)-[a-z-]+'" npm/bin/agentdisk.js | tr -d "'" | sort -u)
else
  targets=("$@")
fi
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp -R npm "$work/package"
cp LICENSE LICENSE-APACHE "$work/package/"
for target in "${targets[@]}"; do
  name="agentdisk-v$version-$target"
  exe=agentdisk
  case "$target" in
    *windows*) exe=agentdisk.exe; unzip -q "$dist/$name.zip" -d "$work" ;;
    *) tar -xzf "$dist/$name.tar.gz" -C "$work" ;;
  esac
  mkdir -p "$work/package/native/$target"
  install -m 755 "$work/$name/$exe" "$work/package/native/$target/$exe"
done
(cd "$work/package" && npm pack --silent --pack-destination "$work" >/dev/null)
mv "$work/agentdisk-$version.tgz" "$dist/agentdisk-npm-$version.tgz"
echo "$dist/agentdisk-npm-$version.tgz (${#targets[@]} systems)"
