#!/usr/bin/env python3
"""Builds static `plates/index.json` and `advisories/index.json` for `terrane outdated`,
`terrane update`, and `terrane audit`.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import pathlib
import subprocess
import sys


VALID_SEVERITIES = {"low", "medium", "high", "critical"}
OCI_REPO_PREFIX = "oci://ghcr.io/bradwestness/terrane"


def git_commit_meta(repo: pathlib.Path, rel_path: str) -> tuple[str, str]:
    """Returns `(iso8601_utc, short_sha)` for the latest commit touching `rel_path`."""
    try:
        out = subprocess.check_output(
            ["git", "log", "-n", "1", "--format=%cI %h", "--", rel_path],
            cwd=repo,
            stderr=subprocess.DEVNULL,
            text=True,
        ).strip()
        if out:
            parts = out.split()
            if len(parts) >= 2:
                # Normalize to UTC Z timestamp when possible for stable lex ordering.
                ts = dt.datetime.fromisoformat(parts[0].replace("Z", "+00:00")).astimezone(dt.timezone.utc)
                return ts.strftime("%Y-%m-%dT%H:%M:%SZ"), parts[1]
    except Exception:
        pass
    now_utc = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    return now_utc, "0000000"


def discover_first_party_plates(repo: pathlib.Path) -> list[str]:
    """Discovers all first-party `ext/*` and `ffi/*` Plates with `_plate.trn.v.md`."""
    found: list[str] = []
    for group in ("ext", "ffi"):
        base = repo / "plates" / group
        if not base.is_dir():
            continue
        for child in sorted(base.iterdir()):
            if child.is_dir() and (child / "_plate.trn.v.md").is_file():
                found.append(f"{group}/{child.name}")
    return found


def inspect_plate(terrane_bin: pathlib.Path, repo: pathlib.Path, plate: str) -> dict:
    proc = subprocess.run(
        [str(terrane_bin), "plate", "inspect", plate, "--json"],
        cwd=repo,
        capture_output=True,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"terrane plate inspect {plate} failed: {proc.stderr or proc.stdout}")
    return json.loads(proc.stdout)


def format_caps_from_inspect(info: dict) -> str:
    if "permissions" in info and info["permissions"] is not None:
        return str(info["permissions"]).strip()
    caps = info.get("allowed_effects")
    if caps is None:
        return "*"
    if not caps:
        return "pure"
    return ", ".join(str(c) for c in caps)


def build_plates_index(repo: pathlib.Path, terrane_bin: pathlib.Path) -> dict:
    entries: list[dict] = []
    for plate in discover_first_party_plates(repo):
        info = inspect_plate(terrane_bin, repo, plate)
        merkle = str(info.get("merkle_hash") or info.get("merkle_blake3") or "").strip()
        if not merkle:
            continue
        published, short_sha = git_commit_meta(repo, f"plates/{plate}")
        ymd = published[:10].replace("-", "")
        slug = plate.replace("/", "-")
        entries.append(
            {
                "name": plate,
                "track": "v1",
                "blake3": merkle,
                "tag": f"v1-{ymd}-{short_sha}",
                "published": published,
                "source": f"{OCI_REPO_PREFIX}/{slug}:v1",
                "caps": format_caps_from_inspect(info),
            }
        )
    return {
        "schema": "terrane-plates-index/1",
        "generated": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "plates": entries,
    }


def build_advisories_index(repo: pathlib.Path) -> dict:
    adv_dir = repo / "advisories"
    items: list[dict] = []
    if adv_dir.is_dir():
        for path in sorted(adv_dir.glob("TRN-*.json")):
            doc = json.loads(path.read_text(encoding="utf-8"))
            aid = str(doc.get("id", "")).strip()
            plate = str(doc.get("plate", "")).strip()
            sev = str(doc.get("severity", "medium")).strip().lower()
            summary = str(doc.get("summary", "")).strip()
            affected = doc.get("affected_blake3", [])
            if not aid or not plate or sev not in VALID_SEVERITIES or not isinstance(affected, list) or not affected:
                raise ValueError(f"invalid advisory entry in {path}")
            items.append(
                {
                    "id": aid,
                    "plate": plate,
                    "severity": sev,
                    "published": str(doc.get("published", "")),
                    "aliases": list(doc.get("aliases", [])),
                    "summary": summary,
                    "affected_blake3": [str(x).strip() for x in affected if str(x).strip()],
                    "fixed_blake3": str(doc.get("fixed_blake3", "")).strip(),
                    "fixed_source": str(doc.get("fixed_source", "")).strip(),
                }
            )
    return {
        "schema": "terrane-advisories/1",
        "generated": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "advisories": items,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Build plates/index.json and advisories/index.json")
    ap.add_argument("repo", help="Terrane repository root")
    ap.add_argument("out_dir", help="Output directory (e.g. site-dist)")
    ap.add_argument("--bin", default="", help="Path to terrane binary")
    args = ap.parse_args()

    repo = pathlib.Path(args.repo).resolve()
    out_dir = pathlib.Path(args.out_dir).resolve()
    terrane_bin = pathlib.Path(args.bin) if args.bin else (repo / ".terrane" / "bootstrap" / "bin" / "terrane")
    if not terrane_bin.is_file():
        raise SystemExit(f"error: terrane binary not found at {terrane_bin}")

    plates_idx = build_plates_index(repo, terrane_bin)
    adv_idx = build_advisories_index(repo)

    (out_dir / "plates").mkdir(parents=True, exist_ok=True)
    (out_dir / "advisories").mkdir(parents=True, exist_ok=True)
    (out_dir / "plates" / "index.json").write_text(json.dumps(plates_idx, indent=2) + "\n", encoding="utf-8")
    (out_dir / "advisories" / "index.json").write_text(json.dumps(adv_idx, indent=2) + "\n", encoding="utf-8")
    print(
        f"plate-indexes ok: {len(plates_idx['plates'])} plate(s), {len(adv_idx['advisories'])} advisory(ies) -> {out_dir}",
        flush=True,
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
