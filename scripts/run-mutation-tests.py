#!/usr/bin/env python3
"""Deterministic VerifiedMark §12 mutation testing runner for Terrane security/core Plates.

Applies deterministic AST-level return-stub and operator/condition mutations to target
modules inside an isolated temporary checkout, runs `terrane verify` (and optional plate
tests), and reports the kill rate.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import json
import pathlib
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import time

DEFAULT_SPECS = [
    "plates/std/core/sort.trn.v.md",
    "plates/std/crypto/ed25519.trn.v.md",
    "plates/std/crypto/rsa.trn.v.md",
    "plates/ext/tls/verify.trn.v.md",
]

OPERATOR_MUTATIONS = [
    ("(eq ", "(ne "),
    ("(ne ", "(eq "),
    ("(lt ", "(le "),
    ("(le ", "(lt "),
    ("(gt ", "(ge "),
    ("(ge ", "(gt "),
    ("(and ", "(or "),
]


def find_sexpr_end(src: str, start: int) -> int:
    depth = 0
    in_str = False
    i = start
    n = len(src)
    while i < n:
        c = src[i]
        if in_str:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c == ";":
            nl = src.find("\n", i)
            i = n if nl < 0 else nl + 1
            continue
        elif c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return n


def impl_files_for_spec(repo: pathlib.Path, spec_rel: str) -> list[pathlib.Path]:
    spec = repo / spec_rel
    stem = spec.name[: -len(".trn.v.md")]
    trn_dir = spec.parent / ".trn"
    single = trn_dir / f"{stem}.trn"
    if single.exists():
        return [single]
    multi = trn_dir / stem
    if multi.is_dir():
        return sorted(multi.glob("*.trn"))
    return []


def collect_mutants(repo: pathlib.Path, specs: list[str], max_per_spec: int) -> list[dict]:
    mutants: list[dict] = []
    for spec_rel in specs:
        spec_text = (repo / spec_rel).read_text(encoding="utf-8")
        exports = re.findall(r"^### `([a-zA-Z0-9_]+)\([^)]*\)\s*->\s*([^\s`]+)`", spec_text, re.M)
        files = impl_files_for_spec(repo, spec_rel)
        spec_mutants: list[dict] = []
        # 1. Trivial return stubs (must ALWAYS be 100% killed)
        stub_map = {
            "bool": ["(ret true)", "(ret false)"],
            "int": ["(ret 0)"],
            "bytes": ['(ret "")'],
            "string": ['(ret "")'],
            "unit": ["(ret unit)"],
        }
        for fn, rt in exports:
            if f"### `{fn}(" in spec_text:
                # Skip explicitly `- Unchecked:` exports
                m_sec = re.search(rf"^### `{re.escape(fn)}\(.*?(?=^### |\Z)", spec_text, re.S | re.M)
                if m_sec and "- Unchecked:" in m_sec.group(0):
                    continue
            for f in files:
                src = f.read_text(encoding="utf-8")
                m = re.search(rf"\(fn\s+{re.escape(fn)}\b", src)
                if not m:
                    continue
                b_idx = src.find("(body", m.start())
                if b_idx < 0:
                    continue
                b_end = find_sexpr_end(src, b_idx)
                for st in stub_map.get(rt, []):
                    spec_mutants.append({
                        "spec": spec_rel,
                        "file": str(f.relative_to(repo)),
                        "fn": fn,
                        "kind": f"stub:{st}",
                        "critical": True,
                        "start": b_idx,
                        "end": b_end,
                        "replacement": f"(body {st})",
                    })
                # 2. Deterministic operator mutations inside exported function bodies
                body_src = src[b_idx:b_end]
                for old_op, new_op in OPERATOR_MUTATIONS:
                    pos = body_src.find(old_op)
                    if pos >= 0:
                        spec_mutants.append({
                            "spec": spec_rel,
                            "file": str(f.relative_to(repo)),
                            "fn": fn,
                            "kind": f"op:{old_op.strip()}->{new_op.strip()}",
                            "critical": False,
                            "start": b_idx + pos,
                            "end": b_idx + pos + len(old_op),
                            "replacement": new_op,
                        })
                break
        mutants.extend(spec_mutants[:max_per_spec])
    return mutants


def main() -> int:
    ap = argparse.ArgumentParser(description="Run VerifiedMark §12 mutation testing on Terrane plates.")
    ap.add_argument("--bin", default=".terrane/bootstrap/bin/terrane", help="Path to terrane binary")
    ap.add_argument("--repo", default=".", help="Path to repository root")
    ap.add_argument("--workers", type=int, default=4, help="Parallel worker clones")
    ap.add_argument("--max-per-spec", type=int, default=20, help="Max mutants per spec")
    ap.add_argument("--min-kill-rate", type=float, default=0.80, help="Minimum overall kill rate (0.0-1.0)")
    ap.add_argument("--json-out", default="", help="Optional path to write JSON report")
    ap.add_argument("specs", nargs="*", default=DEFAULT_SPECS, help="Specs to mutate")
    args = ap.parse_args()

    repo = pathlib.Path(args.repo).resolve()
    terrane_bin = pathlib.Path(args.bin)
    if not terrane_bin.is_absolute():
        terrane_bin = (repo / terrane_bin).resolve()

    mutants = collect_mutants(repo, args.specs, args.max_per_spec)
    if not mutants:
        print("error: no mutants generated", file=sys.stderr)
        return 1

    t0 = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="trn_mutate_") as td:
        q: queue.Queue[pathlib.Path] = queue.Queue()
        for w in range(max(1, args.workers)):
            clone = pathlib.Path(td) / f"w{w}"
            shutil.copytree(repo / "plates", clone / "plates")
            q.put(clone)

        def run_one(m: dict) -> dict:
            clone = q.get()
            try:
                fp = clone / m["file"]
                orig = fp.read_text(encoding="utf-8")
                mutated = orig[: m["start"]] + m["replacement"] + orig[m["end"] :]
                try:
                    fp.write_text(mutated, encoding="utf-8")
                    p = subprocess.run(
                        [str(terrane_bin), "verify", m["spec"], "--no-cache"],
                        cwd=clone,
                        capture_output=True,
                        text=True,
                        timeout=60,
                    )
                    killed = p.returncode != 0
                    status = "killed" if killed else "survived"
                except subprocess.TimeoutExpired:
                    status = "timeout"
                finally:
                    fp.write_text(orig, encoding="utf-8")
                return {**{k: m[k] for k in ("spec", "fn", "kind", "critical")}, "status": status}
            finally:
                q.put(clone)

        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.workers)) as ex:
            results = list(ex.map(run_one, mutants))

    killed = sum(1 for r in results if r["status"] == "killed")
    survived = [r for r in results if r["status"] == "survived"]
    critical_survived = [r for r in survived if r["critical"]]
    total = len(results)
    kill_rate = killed / total if total else 0.0
    elapsed = time.monotonic() - t0

    report = {
        "schema": "verifiedmark-mutation/0.5",
        "total": total,
        "killed": killed,
        "survived": len(survived),
        "critical_stub_survivors": len(critical_survived),
        "kill_rate": round(kill_rate, 4),
        "elapsed_s": round(elapsed, 2),
        "survivors": survived,
    }
    if args.json_out:
        pathlib.Path(args.json_out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    print(
        f"mutation-test: {killed}/{total} killed ({kill_rate * 100:.1f}%), "
        f"{len(critical_survived)} critical stub survivors in {elapsed:.1f}s"
    )
    for s in survived:
        tag = "CRITICAL" if s["critical"] else "SURVIVED"
        print(f"  [{tag}] {s['spec']}::{s['fn']} ({s['kind']})")

    if critical_survived:
        print("error: one or more trivial return stubs survived!", file=sys.stderr)
        return 1
    if kill_rate < args.min_kill_rate:
        print(
            f"error: kill rate {kill_rate * 100:.1f}% below threshold {args.min_kill_rate * 100:.1f}%",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
