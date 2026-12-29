#!/usr/bin/env bash
# Tests scripts/install.sh, and on Windows scripts/install.ps1, against a release made from a local build.
# Usage: ./scripts/test-install.sh [path to the agentdisk binary]     (Git Bash on Windows)
set -euo pipefail
cd "$(dirname "$0")/.."
bin="${1:-${CARGO_TARGET_DIR:-target}/release/agentdisk}"
work="$(mktemp -d)"
server=""
trap 'if [ -n "$server" ]; then kill "$server" 2>/dev/null || true; fi; rm -rf "$work"' EXIT
sum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
die() { echo "FAILED: $*" >&2; exit 1; }

python="$(command -v python3 || command -v python)"
arch="$(uname -m)"; [ "$arch" != arm64 ] || arch=aarch64
case "$(uname -s)" in
  Linux) target="$arch-unknown-linux-musl"; ext=tar.gz ;;
  Darwin) target="$arch-apple-darwin"; ext=tar.gz ;;
  *) target=x86_64-pc-windows-msvc; ext=zip; [ -f "$bin" ] || bin="$bin.exe" ;;
esac
name="agentdisk-v9.9.9-$target"
mkdir -p "$work/release/$name"
cp "$bin" "$work/release/$name/"
(
  cd "$work/release"
  if [ "$ext" = zip ]; then "$python" -m zipfile -c "$name.zip" "$name"; else tar -czf "$name.tar.gz" "$name"; fi
  rm -rf "$name"
  sum "$name.$ext" | sed 's/ \*/  /' > SHA256SUMS.txt
)

port=$((20000 + RANDOM % 20000))
"$python" -m http.server "$port" --bind 127.0.0.1 --directory "$work/release" >/dev/null 2>&1 &
server=$!
export AGENTDISK_DOWNLOAD_URL="http://127.0.0.1:$port" NO_PROXY=127.0.0.1 no_proxy=127.0.0.1
for _ in $(seq 50); do curl -fs "$AGENTDISK_DOWNLOAD_URL/SHA256SUMS.txt" >/dev/null && break; sleep 0.2; done

try() { # <label> <installer command...>
  local label="$1" dir="$work/bin $1" good
  shift
  export AGENTDISK_INSTALL_DIR="$dir"
  if [ "$ext" = zip ]; then AGENTDISK_INSTALL_DIR="$(cygpath -w "$dir")"; fi
  good="$(cat "$work/release/SHA256SUMS.txt")"
  "$@" || die "$label: install"
  "$dir/agentdisk" --version | grep -q '^agentdisk ' || die "$label: the installed binary does not run"
  "$@" >/dev/null || die "$label: install over an older version"
  [ "$(ls -A "$dir" | wc -l)" -eq 1 ] || die "$label: left files behind"

  # A wrong checksum and a release without this platform must both leave the installed file alone.
  rm "$dir"/agentdisk*
  printf '%064d  %s\n' 0 "$name.$ext" > "$work/release/SHA256SUMS.txt"
  if "$@" > "$work/out" 2>&1; then die "$label: accepted a wrong checksum"; fi
  tr -d '\r\n' < "$work/out" | grep "checksum" >/dev/null || die "$label: no clear checksum error: $(cat "$work/out")"
  printf '%s\n' "${good/$target/other-system}" > "$work/release/SHA256SUMS.txt"
  if "$@" > "$work/out" 2>&1; then die "$label: installed a binary for another system"; fi
  tr -d '\r\n' < "$work/out" | grep "no binary" >/dev/null || die "$label: no clear platform error: $(cat "$work/out")"
  [ -z "$(ls -A "$dir")" ] || die "$label: a refused download was installed"
  printf '%s\n' "$good" > "$work/release/SHA256SUMS.txt"
  echo "ok: $label"
}

if [ "$ext" = zip ]; then
  # The way people run it: piped into iex, without a script folder.
  run='$ErrorActionPreference = "Stop"; Get-Content -Raw scripts/install.ps1 | Invoke-Expression'
  try powershell powershell -NoProfile -ExecutionPolicy Bypass -Command "$run"
  try pwsh pwsh -NoProfile -Command "$run"
  # The default folder and the user PATH: only on a throwaway CI machine.
  if [ "${CI:-}" = true ]; then
    unset AGENTDISK_INSTALL_DIR
    pwsh -NoProfile -Command "$run"
    pwsh -NoProfile -Command "$run" >/dev/null
    paths="$(pwsh -NoProfile -Command '[Environment]::GetEnvironmentVariable("Path", "User")' | tr -d '\r' | tr ';' '\n')"
    [ "$(grep -c 'Programs\\agentdisk$' <<<"$paths")" -eq 1 ] || die "user PATH: $paths"
    "$LOCALAPPDATA/Programs/agentdisk/agentdisk.exe" --version
    echo "ok: user PATH"
  fi
else
  try sh sh scripts/install.sh
fi
