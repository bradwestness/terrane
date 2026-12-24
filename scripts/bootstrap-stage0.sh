#!/usr/bin/env bash
# Self-hosted Stage-0 -> Stage-1 == Stage-2 fixed-point bootstrap for Terrane (Unix).
#
# Downloads the pinned GitHub Release native 5-tool toolchain (`vN-1`, verified
# against `scripts/stage0-toolchain.lock`), OR accepts `--stage0-dir <dir>` for
# local/airgapped verification. Builds all 5 capability-scoped tool binaries in
# Stage 1 and Stage 2 (`--no-cache`), verifies bit-exact Stage 1 == Stage 2
# equality, and runs `bootstrap --check` to verify the compact `.wasm` compiler
# seeds (`plates/compiler/.trn/bootstrap/*.wasm`).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOCK_FILE="${ROOT_DIR}/scripts/stage0-toolchain.lock"
OUT_DIR="${ROOT_DIR}/.terrane/bootstrap"
STAGE0_DIR=""
SKIP_WASM_CHECK=0

usage() {
  cat <<'EOF'
Usage: scripts/bootstrap-stage0.sh [OPTIONS]

Options:
  --out-dir <dir>       Output directory (default: .terrane/bootstrap; final tools in <dir>/bin)
  --stage0-dir <dir>    Use an existing local 5-tool directory as Stage-0 instead of downloading
  --lock-file <path>    Override stage0-toolchain.lock path
  --skip-wasm-check     Skip `terrane bootstrap --check` on the compact .wasm seeds
  -h, --help            Show this help
EOF
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    --stage0-dir) STAGE0_DIR="$2"; shift 2 ;;
    --lock-file) LOCK_FILE="$2"; shift 2 ;;
    --skip-wasm-check) SKIP_WASM_CHECK=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "error: unknown option '$1'" >&2; usage >&2; exit 2 ;;
  esac
done

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}:${arch}" in
    Linux:x86_64|Linux:amd64) echo "x86_64-unknown-linux-gnu" ;;
    Linux:aarch64|Linux:arm64) echo "aarch64-unknown-linux-gnu" ;;
    Darwin:arm64|Darwin:aarch64) echo "aarch64-apple-darwin" ;;
    *)
      echo "error: unsupported Unix bootstrap target '${os}:${arch}'" >&2
      exit 1
      ;;
  esac
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo "error: neither sha256sum nor shasum found on PATH" >&2
    exit 1
  fi
}

mkdir -p "${OUT_DIR}/stage1" "${OUT_DIR}/stage2" "${OUT_DIR}/stage3" "${OUT_DIR}/bin"

if [ -z "$STAGE0_DIR" ]; then
  if [ ! -f "$LOCK_FILE" ]; then
    echo "error: missing lockfile '$LOCK_FILE'" >&2
    exit 1
  fi
  # shellcheck disable=SC1090
  source "$LOCK_FILE"
  TARGET="$(detect_target)"
  TARGET_KEY="SHA256_${TARGET//-/_}"
  EXPECTED_SHA="${!TARGET_KEY:-}"
  if [ -z "$EXPECTED_SHA" ] || [[ ! "$EXPECTED_SHA" =~ ^[0-9a-f]{64}$ ]]; then
    echo "error: Stage-0 SHA-256 for '${TARGET}' is not pinned in '${LOCK_FILE}' (got '${EXPECTED_SHA}')" >&2
    echo "hint: cut v${STAGE0_VERSION} and pin SHA256SUMS.txt, or pass --stage0-dir <dir>" >&2
    exit 1
  fi
  ARCHIVE="terrane-native-${TARGET}.tar.gz"
  BASE_URL="${TERRANE_RELEASE_URL:-https://github.com/${STAGE0_REPO}/releases/download/v${STAGE0_VERSION}}"
  STAGE0_DIR="${OUT_DIR}/stage0"
  mkdir -p "$STAGE0_DIR"
  DL_PATH="${OUT_DIR}/${ARCHIVE}"
  echo "==> Downloading Stage-0 v${STAGE0_VERSION} (${TARGET}) from ${BASE_URL}/${ARCHIVE}"
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "$DL_PATH"
  ACTUAL_SHA="$(sha256_file "$DL_PATH")"
  if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
    echo "error: Stage-0 SHA-256 mismatch for ${ARCHIVE}: expected ${EXPECTED_SHA}, got ${ACTUAL_SHA}" >&2
    rm -f "$DL_PATH"
    exit 1
  fi
  tar -xzf "$DL_PATH" -C "$STAGE0_DIR"
  rm -f "$DL_PATH"
fi

if [ ! -x "${STAGE0_DIR}/terrane" ]; then
  echo "error: Stage-0 terrane executable not found at '${STAGE0_DIR}/terrane'" >&2
  exit 1
fi

STAGE0_WARM_TOOLS=(
  "terrane:terrane"
  "terrane_verify:terrane-verify"
)
STAGE0_BUILD_TOOLS=(
  "terrane_build:terrane-build"
)
TOOLS=(
  "terrane:terrane"
  "terrane_verify:terrane-verify"
  "terrane_build:terrane-build"
  "terrane_net:terrane-net"
  "terrane_mcp:terrane-mcp"
)

cd "$ROOT_DIR"
mkdir -p .terrane/cache/trno .terrane/cache/artifacts

build_parallel() {
  local cli="$1"
  local out_sub="$2"
  local extra_flags="$3"
  shift 3
  local pids=()
  local bins=()
  local spec plate bin
  for spec in "$@"; do
    plate="${spec%%:*}"
    bin="${spec##*:}"
    if [ -n "$extra_flags" ]; then
      # shellcheck disable=SC2086
      "$cli" build "plates/tools/${plate}" --native $extra_flags -o "${out_sub}/${bin}" &
    else
      "$cli" build "plates/tools/${plate}" --native -o "${out_sub}/${bin}" &
    fi
    pids+=("$!")
    bins+=("$bin")
  done
  local i
  for i in "${!pids[@]}"; do
    if ! wait "${pids[$i]}"; then
      echo "error: build failed for ${bins[$i]} in ${out_sub}" >&2
      exit 1
    fi
    chmod +x "${out_sub}/${bins[$i]}"
  done
}

echo "==> Stage 0 -> Stage 1a (terrane + terrane-verify to warm .terrane/cache/trno using ${STAGE0_DIR}/terrane, --no-verify)"
build_parallel "${STAGE0_DIR}/terrane" "${OUT_DIR}/stage1" "--no-verify" "${STAGE0_WARM_TOOLS[@]}"

echo "==> Stage 0 -> Stage 1b (terrane-build using warmed .trno cache, --no-verify)"
build_parallel "${STAGE0_DIR}/terrane" "${OUT_DIR}/stage1" "--no-verify" "${STAGE0_BUILD_TOOLS[@]}"

echo "==> Stage 1 -> Stage 2 (5 tools in parallel, --no-cache --no-verify)"
build_parallel "${OUT_DIR}/stage1/terrane" "${OUT_DIR}/stage2" "--no-cache --no-verify" "${TOOLS[@]}"

echo "==> Stage 2 -> Stage 3 (5 tools in parallel, --no-cache --no-verify, bit-exact fixed-point verification)"
build_parallel "${OUT_DIR}/stage2/terrane" "${OUT_DIR}/stage3" "--no-cache --no-verify" "${TOOLS[@]}"

for spec in "${TOOLS[@]}"; do
  bin="${spec##*:}"
  cmp "${OUT_DIR}/stage2/${bin}" "${OUT_DIR}/stage3/${bin}"
  cp "${OUT_DIR}/stage3/${bin}" "${OUT_DIR}/bin/${bin}"
  chmod +x "${OUT_DIR}/bin/${bin}"
  echo "  [OK] ${bin} Stage 2 == Stage 3 ($(sha256_file "${OUT_DIR}/bin/${bin}" | cut -c1-16)...)"
done

if [ "$SKIP_WASM_CHECK" -eq 0 ]; then
  echo "==> Verifying compact .wasm compiler seeds (architecture-neutral fallback)"
  "${OUT_DIR}/bin/terrane" bootstrap --check
fi

echo "bootstrap-stage0 ok: 5/5 native tools verified in ${OUT_DIR}/bin"
