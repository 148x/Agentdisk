#!/bin/sh
# Installs the agentdisk release binary for the current user on Linux or macOS. No root, no Rust.
#
#   curl -fsSL https://raw.githubusercontent.com/laaielichter/Agentdisk/main/scripts/install.sh | sh
#
# It downloads one archive from the GitHub release, checks it against SHA256SUMS.txt and puts one
# file, `agentdisk`, in ~/.local/bin. It changes nothing else: no shell profile, no agent settings.
#
#   AGENTDISK_VERSION=v0.4.0         a certain version instead of the latest
#   AGENTDISK_INSTALL_DIR=/some/bin  another folder
#   AGENTDISK_DOWNLOAD_URL=https://… a mirror: a folder with the archives and SHA256SUMS.txt
set -eu

repo="https://github.com/laaielichter/Agentdisk"

fail() { echo "agentdisk install: $*" >&2; exit 1; }

fetch() { # <url> <file>
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --retry 3 -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -O "$2" "$1"
  else
    fail "curl or wget is needed"
  fi
}

sha256() { # <file>
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  else
    fail "sha256sum or shasum is needed to check the download"
  fi
}

# Everything is in one function, so a script that was cut off while downloading runs nothing.
main() {
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "no binary for $(uname -m); build it with Rust: $repo#install" ;;
  esac
  case "$(uname -s)" in
    # The musl build is static and runs on every distribution, also with an old glibc or on Alpine.
    Linux) targets="$arch-unknown-linux-musl $arch-unknown-linux-gnu" ;;
    Darwin) targets="$arch-apple-darwin" ;;
    *) fail "no binary for $(uname -s); see $repo#install" ;;
  esac

  if [ -n "${AGENTDISK_DOWNLOAD_URL:-}" ]; then
    base="${AGENTDISK_DOWNLOAD_URL%/}"
  elif [ -n "${AGENTDISK_VERSION:-}" ]; then
    base="$repo/releases/download/v${AGENTDISK_VERSION#v}"
  else
    base="$repo/releases/latest/download"
  fi
  dir="${AGENTDISK_INSTALL_DIR:-${HOME:?HOME is not set; set AGENTDISK_INSTALL_DIR}/.local/bin}"

  tmp="$(mktemp -d)"
  new=""
  trap 'rm -rf "$tmp"; if [ -n "$new" ]; then rm -f "$new"; fi' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM

  fetch "$base/SHA256SUMS.txt" "$tmp/sums" || fail "cannot download $base/SHA256SUMS.txt"
  archive=""
  for target in $targets; do
    # A line is "<sha256>  agentdisk-v1.2.3-<target>.tar.gz".
    line="$(grep -E "^[0-9a-f]{64} [ *]agentdisk-v[0-9A-Za-z.+-]+-$target\.tar\.gz\$" "$tmp/sums" | head -n 1 || true)"
    if [ -n "$line" ]; then
      want="${line%% *}"
      archive="${line##*[ *]}"
      break
    fi
  done
  [ -n "$archive" ] || fail "this release has no binary for $(uname -s) $arch; build it with Rust: $repo#install"

  fetch "$base/$archive" "$tmp/archive.tar.gz" || fail "cannot download $base/$archive"
  got="$(sha256 "$tmp/archive.tar.gz")"
  [ "$got" = "$want" ] || fail "checksum of $archive is wrong (expected $want, got $got); nothing was installed"

  tar -xzf "$tmp/archive.tar.gz" -C "$tmp"
  bin="$tmp/${archive%.tar.gz}/agentdisk"
  [ -f "$bin" ] || fail "$archive does not contain agentdisk"
  chmod 755 "$bin"
  version="$("$bin" --version)" || fail "the downloaded binary does not run on this system; build it with Rust: $repo#install"

  mkdir -p "$dir"
  # Copy next to the target and rename, so a running agentdisk is never half replaced.
  new="$dir/.agentdisk.new.$$"
  cp "$bin" "$new"
  mv -f "$new" "$dir/agentdisk"
  new=""

  echo "Installed $version in $dir/agentdisk"
  case ":$PATH:" in
    *":$dir:"*) ;;
    *)
      echo "$dir is not on your PATH. Add this line to your shell profile:"
      echo "  export PATH=\"$dir:\$PATH\""
      ;;
  esac
  echo "Next: agentdisk scan -p <projects folder>    Connect your agent: $repo/blob/main/docs/clients.md"
}

main
