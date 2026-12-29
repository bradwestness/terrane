#!/bin/sh
# Terrane installer for Linux (x86-64, ARM64) and macOS (Apple Silicon ARM64).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/bradwestness/terrane/main/install.sh | sh
#
# Optional environment variables:
#   TERRANE_HOME       Install root (default: "$HOME/.terrane")
#   TERRANE_VERSION    Specific version to install (e.g. "0.9.0"; default: latest release)
#   TERRANE_BASE_URL   Custom release base URL (default: GitHub Releases)
#   TERRANE_WITH_Z3=1  Also install a pinned sibling Z3 binary into toolchains/<ver>/bin/z3
set -eu

REPO="bradwestness/terrane"
Z3_VERSION="4.14.1"
TERRANE_HOME="${TERRANE_HOME:-$HOME/.terrane}"
TERRANE_VERSION="${TERRANE_VERSION:-}"
TERRANE_BASE_URL="${TERRANE_BASE_URL:-}"
TERRANE_WITH_Z3="${TERRANE_WITH_Z3:-0}"

say() {
  printf '%s\n' "$*"
}

err() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "required command '$1' not found in PATH"
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    err "neither sha256sum nor shasum found; cannot verify SHA256SUMS.txt"
  fi
}

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os" in
    Linux)
      case "$arch" in
        x86_64|amd64) printf 'x86_64-unknown-linux-gnu' ;;
        aarch64|arm64) printf 'aarch64-unknown-linux-gnu' ;;
        *) err "unsupported Linux architecture: $arch" ;;
      esac
      ;;
    Darwin)
      case "$arch" in
        arm64|aarch64) printf 'aarch64-apple-darwin' ;;
        x86_64)
          err "unsupported macOS architecture 'x86_64': pre-built binaries are published for Apple Silicon (arm64) only (see docs/Compatibility-Policy.md)"
          ;;
        *) err "unsupported macOS architecture: $arch" ;;
      esac
      ;;
    *)
      err "unsupported OS '$os' (use install.ps1 on Windows)"
      ;;
  esac
}

resolve_version() {
  if [ -n "$TERRANE_VERSION" ]; then
    printf '%s' "${TERRANE_VERSION#v}"
    return
  fi
  if [ -n "$TERRANE_BASE_URL" ]; then
    api_url="${TERRANE_BASE_URL%/}/latest.json"
    ver="$(curl -fsSL -H "User-Agent: terrane-installer" "$api_url" \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\{0,1\}\([^"]*\)".*/\1/p' \
      | head -n 1)"
    [ -n "$ver" ] || err "failed to resolve latest Terrane release version from $api_url"
    printf '%s' "$ver"
    return
  fi
  # Resolve via GitHub's /releases/latest HTTP redirect first so shared CI runners
  # never hit api.github.com's 60 req/hr unauthenticated IP rate limit.
  latest_url="https://github.com/${REPO}/releases/latest"
  final_url="$(curl -fsSLI -H "User-Agent: terrane-installer" -o /dev/null -w '%{url_effective}' "$latest_url" 2>/dev/null || true)"
  ver="$(printf '%s\n' "$final_url" | sed -n 's|.*/releases/tag/v\{0,1\}\([^/?#]*\).*|\1|p' | head -n 1)"
  if [ -z "$ver" ]; then
    api_url="https://api.github.com/repos/${REPO}/releases/latest"
    ver="$(curl -fsSL -H "User-Agent: terrane-installer" "$api_url" \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\{0,1\}\([^"]*\)".*/\1/p' \
      | head -n 1)"
  fi
  [ -n "$ver" ] || err "failed to resolve latest Terrane release version from $latest_url"
  printf '%s' "$ver"
}

validate_version() {
  case "$1" in
    ""|.*|*..*|*/*|*\\*)
      err "unsafe version string: '$1'"
      ;;
  esac
}

install_pinned_z3() {
  dest_bin="$1"
  triple="$2"
  tmp_dir="$3"
  case "$triple" in
    x86_64-unknown-linux-gnu) z3_pkg="z3-${Z3_VERSION}-x64-glibc-2.35" ;;
    aarch64-unknown-linux-gnu) z3_pkg="z3-${Z3_VERSION}-arm64-glibc-2.35" ;;
    aarch64-apple-darwin) z3_pkg="z3-${Z3_VERSION}-arm64-osx-13.7.2" ;;
    *) say "note: skipping Z3 auto-install for target $triple"; return ;;
  esac
  if ! command -v unzip >/dev/null 2>&1; then
    say "note: 'unzip' not found; skipping pinned Z3 auto-install"
    return
  fi
  z3_url="https://github.com/Z3Prover/z3/releases/download/z3-${Z3_VERSION}/${z3_pkg}.zip"
  say "Installing pinned Z3 ${Z3_VERSION} into ${dest_bin}/z3..."
  curl -fsSL "$z3_url" -o "${tmp_dir}/z3.zip"
  unzip -q -o "${tmp_dir}/z3.zip" "${z3_pkg}/bin/z3" -d "${tmp_dir}/z3_out"
  mv -f "${tmp_dir}/z3_out/${z3_pkg}/bin/z3" "${dest_bin}/z3"
  chmod +x "${dest_bin}/z3"
}

main() {
  need_cmd curl
  need_cmd tar

  triple="$(detect_target)"
  ver="$(resolve_version)"
  validate_version "$ver"

  archive="terrane-native-${triple}.tar.gz"

  if [ -n "$TERRANE_BASE_URL" ]; then
    dl_base="${TERRANE_BASE_URL%/}/v${ver}"
  else
    dl_base="https://github.com/bradwestness/terrane/releases/download/v${ver}"
  fi

  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT INT TERM

  say "Downloading Terrane v${ver} (${triple})..."
  curl -fsSL -H "User-Agent: terrane-installer" "${dl_base}/SHA256SUMS.txt" -o "${tmp_dir}/SHA256SUMS.txt"
  curl -fsSL -H "User-Agent: terrane-installer" "${dl_base}/${archive}" -o "${tmp_dir}/${archive}"

  expected="$(awk -v f="$archive" '{name=$2; sub(/^\*/, "", name); if (name == f) { print tolower($1); exit }}' "${tmp_dir}/SHA256SUMS.txt")"
  [ -n "$expected" ] || err "${archive} not found in SHA256SUMS.txt"
  actual="$(sha256_file "${tmp_dir}/${archive}" | tr '[:upper:]' '[:lower:]')"
  if [ "$actual" != "$expected" ]; then
    err "SHA-256 mismatch for ${archive}: expected ${expected}, got ${actual}"
  fi
  say "Verified SHA-256: ${actual}"

  dest_bin="${TERRANE_HOME}/toolchains/${ver}/bin"
  shim_dir="${TERRANE_HOME}/bin"
  mkdir -p "$dest_bin" "$shim_dir"
  tar -xzf "${tmp_dir}/${archive}" -C "$dest_bin"

  for bin_name in terrane terrane-build terrane-verify terrane-net terrane-mcp; do
    if [ -f "${dest_bin}/${bin_name}" ]; then
      chmod +x "${dest_bin}/${bin_name}"
    fi
  done

  if [ "$TERRANE_WITH_Z3" = "1" ]; then
    install_pinned_z3 "$dest_bin" "$triple" "$tmp_dir"
  elif [ -f "${TERRANE_HOME}/current" ]; then
    prev_ver="$(tr -d ' \t\r\n' < "${TERRANE_HOME}/current")"
    if [ -n "$prev_ver" ] && [ -x "${TERRANE_HOME}/toolchains/${prev_ver}/bin/z3" ] && [ ! -e "${dest_bin}/z3" ]; then
      cp "${TERRANE_HOME}/toolchains/${prev_ver}/bin/z3" "${dest_bin}/z3"
      chmod +x "${dest_bin}/z3"
    fi
  fi

  if [ -f "${TERRANE_HOME}/current" ]; then
    old_ver="$(tr -d ' \t\r\n' < "${TERRANE_HOME}/current")"
    if [ -n "$old_ver" ] && [ "$old_ver" != "$ver" ]; then
      printf '%s\n' "$old_ver" > "${TERRANE_HOME}/previous.tmp"
      mv -f "${TERRANE_HOME}/previous.tmp" "${TERRANE_HOME}/previous"
    fi
  fi

  # Atomically activate the new toolchain and refresh the tiny shim in bin/terrane.
  cp "${dest_bin}/terrane" "${shim_dir}/terrane.tmp"
  chmod +x "${shim_dir}/terrane.tmp"
  mv -f "${shim_dir}/terrane.tmp" "${shim_dir}/terrane"
  printf '%s\n' "$ver" > "${TERRANE_HOME}/current.tmp"
  mv -f "${TERRANE_HOME}/current.tmp" "${TERRANE_HOME}/current"

  say "Installed Terrane ${ver} -> ${dest_bin}"
  say "Shim active at ${shim_dir}/terrane"
  case ":${PATH}:" in
    *":${shim_dir}:"*) ;;
    *)
      say ""
      say "Add Terrane to your PATH:"
      say "  export PATH=\"${shim_dir}:\$PATH\""
      ;;
  esac
}

main "$@"
