#!/usr/bin/env bash
# Installs the npm package from a local build and runs it. Linux only.
# Usage: ./scripts/test-npm.sh <static agentdisk binary> <target>
set -euo pipefail
bin="$(realpath "$1")"; target="$2"
cd "$(dirname "$0")/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"
name="agentdisk-v$version-$target"
mkdir -p "$work/dist/$name" "$work/home"
cp "$bin" "$work/dist/$name/"
tar -czf "$work/dist/$name.tar.gz" -C "$work/dist" "$name"
./scripts/npm-package.sh "$work/dist" "$target"
npm install --silent --global --offline --prefix "$work/prefix" "$work/dist/agentdisk-npm-$version.tgz"
run="$work/prefix/bin/agentdisk"
[ "$("$run" --version)" = "agentdisk $version" ]
code=0; "$run" fit --worktrees 0 --need 999999 >/dev/null || code=$?
[ "$code" -eq 1 ] || { echo "FAILED: exit code $code is not passed on" >&2; exit 1; }
answer="$(echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | "$run" mcp)"
grep -q agentdisk_fit <<<"$answer" || { echo "FAILED: no MCP answer: $answer" >&2; exit 1; }
# With npx there is no `agentdisk` command, so hints must name npx; after an install they must not.
hint="$(HOME="$work/home" "$run" plans)"
grep -q 'with: agentdisk plan' <<<"$hint" || { echo "FAILED: wrong hint after an install: $hint" >&2; exit 1; }
hint="$(HOME="$work/home" npm_config_cache="$work/cache" npx --yes --offline --package "$work/dist/agentdisk-npm-$version.tgz" agentdisk plans)"
grep -q 'with: npx @laaielichter/agentdisk plan' <<<"$hint" || { echo "FAILED: wrong hint with npx: $hint" >&2; exit 1; }
echo "ok: npm package $version ($target)"
