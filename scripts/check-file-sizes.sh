#!/usr/bin/env bash
# Self-hosted repository hygiene gate:
# 1. Ensures 100% Terrane Plates (no external Rust/Cargo host compiler sources).
# 2. Enforces strict unidirectional layering between `plates/std/` (+ toolchain) and `plates/ext/`.
# 3. Detects duplicate exported function signatures across `plates/std/` and `plates/ext/`.
# (Complexity and Wasm/Memory/Fuel budgets are enforced natively by `terrane verify`.)
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

stray_files=0
while IFS= read -r -d '' file; do
  echo "FAIL  unexpected non-self-hosted source file: ${file#"$ROOT_DIR/"}" >&2
  stray_files=$((stray_files + 1))
done < <(find "$ROOT_DIR" \
  \( -path "$ROOT_DIR/.git" -o -path "$ROOT_DIR/.terrane" -o -path "$ROOT_DIR/target" -o -path "$ROOT_DIR/site-dist" -o -path "$ROOT_DIR/_verifiedmark" \) -prune \
  -o -type f \( -name '*.rs' -o -name 'Cargo.toml' \) -print0)

if (( stray_files > 0 )); then
  echo "Self-hosted hygiene gate failed: found ${stray_files} disallowed host-compiler source file(s)." >&2
  exit 1
fi

python3 - "$ROOT_DIR" <<'PY'
import collections
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
plates = root / "plates"
errors: list[str] = []

def spec_deps(path: pathlib.Path) -> list[str]:
    in_deps = False
    out: list[str] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            in_deps = line.strip() == "## Dependencies"
            continue
        if in_deps:
            m = re.match(r"^\s*-\s+`([^`]+)`", line)
            if m:
                out.append(m.group(1).strip())
    return out

# 1. Unidirectional layering: std & toolchain must never depend on ext; ext must never depend on toolchain.
TOOLCHAIN_AND_STD = ("std", "compiler", "native", "cli", "runtime", "tools")
TOOLCHAIN_ONLY = ("compiler", "native", "cli", "runtime", "tools")

for top in TOOLCHAIN_AND_STD:
    d = plates / top
    if not d.exists():
        continue
    for spec in sorted(d.rglob("*.trn.v.md")):
        for dep in spec_deps(spec):
            if dep == "ext" or dep.startswith("ext/"):
                errors.append(
                    f"layering violation: {spec.relative_to(root)} depends on '{dep}' "
                    f"(std and toolchain plates must not depend on ext)"
                )

ext_dir = plates / "ext"
if ext_dir.exists():
    for spec in sorted(ext_dir.rglob("*.trn.v.md")):
        for dep in spec_deps(spec):
            if any(dep == t or dep.startswith(t + "/") for t in TOOLCHAIN_ONLY):
                errors.append(
                    f"layering violation: {spec.relative_to(root)} depends on '{dep}' "
                    f"(ext plates may only depend on std/* and sibling ext/*)"
                )

# 2. Cross-module exported signature overlap gate across plates/std/ and plates/ext/.
GENERIC_VERBS = {
    "get", "post", "put", "has", "delete", "close", "connect", "send", "recv",
    "read", "write", "write_all", "listen", "accept", "open", "flush", "reset",
    "clear", "new", "get_or_default", "request", "response",
}
LEGACY_ALLOWED_OVERLAPS = {
    ("bytes_eq", ("bytes", "bytes"), "bool"),
    ("starts_with", ("bytes", "bytes"), "bool"),
}

sigs: dict[tuple[str, tuple[str, ...], str], list[str]] = collections.defaultdict(list)
for top in ("std", "ext"):
    d = plates / top
    if not d.exists():
        continue
    for spec in sorted(d.rglob("*.trn.v.md")):
        rel = spec.relative_to(root).as_posix()
        if spec.name == "_plate.trn.v.md" or "/tests/" in rel:
            continue
        text = spec.read_text(encoding="utf-8")
        for m in re.finditer(r"^### `([a-zA-Z0-9_]+)\(([^)]*)\)\s*->\s*([^\s`]+)`", text, re.M):
            name = m.group(1)
            if name in GENERIC_VERBS:
                continue
            ptypes = tuple(
                part.split(":", 1)[1].strip()
                for part in m.group(2).split(",")
                if ":" in part
            )
            ret = m.group(3).strip()
            sigs[(name, ptypes, ret)].append(rel)

for sig, paths in sorted(sigs.items()):
    if len(paths) > 1 and sig not in LEGACY_ALLOWED_OVERLAPS:
        name, ptypes, ret = sig
        errors.append(
            f"duplicate exported signature across std/ext: `{name}({', '.join(ptypes)}) -> {ret}` "
            f"in {', '.join(paths)} (promote shared primitives to std/core or move opinionated wrappers to ext/)"
        )

# 3. VerifiedMark Core 0.5 spec-strength ratcheting baseline gate.
MAX_SPEC_STRENGTH_BASELINE = 2001
PROTECTED_SPECS = {
    "plates/std/core/sort.trn.v.md",
    "plates/std/crypto/ed25519.trn.v.md",
    "plates/std/crypto/rsa.trn.v.md",
    "plates/ext/tls/verify.trn.v.md",
}
baseline_path = root / ".terrane" / "spec-strength-baseline.txt"
if not baseline_path.exists():
    errors.append("missing .terrane/spec-strength-baseline.txt")
else:
    seen_entries: set[str] = set()
    for lineno, raw in enumerate(baseline_path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        m = re.match(r"^(prose|bool|vacuity) (plates/[a-zA-Z0-9_./-]+\.trn\.v\.md)::([a-zA-Z0-9_]+)$", line)
        if not m:
            errors.append(f"invalid .terrane/spec-strength-baseline.txt line {lineno}: {line!r}")
            continue
        spec_rel = m.group(2)
        if spec_rel in PROTECTED_SPECS:
            errors.append(f"protected security/core spec must not appear in spec-strength baseline: {line}")
        if line in seen_entries:
            errors.append(f"duplicate entry in .terrane/spec-strength-baseline.txt: {line}")
        seen_entries.add(line)
    if len(seen_entries) > MAX_SPEC_STRENGTH_BASELINE:
        errors.append(
            f".terrane/spec-strength-baseline.txt grew to {len(seen_entries)} entries "
            f"(ratchet ceiling {MAX_SPEC_STRENGTH_BASELINE}); strengthen specs instead of widening baseline"
        )

if errors:
    for e in errors:
        print(f"FAIL  {e}", file=sys.stderr)
    sys.exit(1)
PY

echo "Self-hosted hygiene gate passed (100% Terrane Plates; std/ext layering, export-overlap & spec-strength ratchet clean)."

python3 "$ROOT_DIR/scripts/check-api-compat.py"
