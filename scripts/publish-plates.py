#!/usr/bin/env python3
"""Publishes ONLY changed first-party `plates/ext/*` and `plates/ffi/*` Plates to GHCR
under immutable `:blake3-<12hex>`, human-sortable `:v1-<YYYYMMDD>-<shortsha>`, and
moving compatibility track `:v1` tags — with zero compiler release required.
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import json
import os
import pathlib
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request


DEFAULT_REGISTRY = "ghcr.io/bradwestness/terrane"


def detect_changed_plates(repo: pathlib.Path, base_ref: str, head_ref: str, all_plates: bool) -> list[str]:
    if all_plates:
        found: list[str] = []
        for group in ("ext", "ffi"):
            root = repo / "plates" / group
            if root.is_dir():
                for child in sorted(root.iterdir()):
                    if child.is_dir() and (child / "_plate.trn.v.md").is_file():
                        found.append(f"{group}/{child.name}")
        return found

    if not base_ref or base_ref == "0000000000000000000000000000000000000000":
        return []

    proc = subprocess.run(
        ["git", "diff", "--name-only", f"{base_ref}..{head_ref}"],
        cwd=repo,
        capture_output=True,
        text=True,
        check=True,
    )
    plates: set[str] = set()
    for line in proc.stdout.splitlines():
        parts = line.strip().split("/")
        if len(parts) >= 3 and parts[0] == "plates" and parts[1] in ("ext", "ffi"):
            cand = f"{parts[1]}/{parts[2]}"
            if (repo / "plates" / cand / "_plate.trn.v.md").is_file():
                plates.add(cand)
    return sorted(plates)


def fetch_remote_blake3(registry_prefix: str, slug: str, track: str) -> str:
    """Queries the OCI registry manifest for `<registry>/<slug>:<track>` and returns
    its `org.terrane.plate.blake3` annotation, or `""` if not yet published."""
    parts = registry_prefix.split("/", 1)
    if len(parts) != 2:
        return ""
    host, ns = parts
    repo = f"{ns}/{slug}"
    url = f"https://{host}/v2/{repo}/manifests/{track}"
    accept = "application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json"
    token = os.environ.get("TERRANE_OCI_TOKEN") or os.environ.get("GITHUB_TOKEN") or ""

    def _get(u: str, auth_hdr: str) -> tuple[int, dict, bytes]:
        req = urllib.request.Request(u, headers={"Accept": accept, **({"Authorization": auth_hdr} if auth_hdr else {})})
        try:
            with urllib.request.urlopen(req, timeout=15) as resp:
                return resp.status, dict(resp.headers), resp.read()
        except urllib.error.HTTPError as e:
            return e.code, dict(e.headers), e.read()
        except Exception:
            return 0, {}, b""

    st, hdrs, body = _get(url, f"Bearer {token}" if token else "")
    if st == 401:
        www = hdrs.get("WWW-Authenticate") or hdrs.get("www-authenticate") or ""
        if "Bearer " in www:
            kv = {}
            for tok in www.split("Bearer ", 1)[1].split(","):
                if "=" in tok:
                    k, v = tok.strip().split("=", 1)
                    kv[k.strip()] = v.strip().strip('"')
            realm = kv.get("realm", "")
            if realm:
                q = urllib.parse.urlencode({k: kv[k] for k in ("service", "scope") if k in kv})
                turl = f"{realm}{'&' if '?' in realm else '?'}{q}" if q else realm
                t_auth = ""
                if token:
                    user = os.environ.get("TERRANE_OCI_USER") or os.environ.get("GITHUB_ACTOR") or "terrane"
                    t_auth = "Basic " + base64.b64encode(f"{user}:{token}".encode("utf-8")).decode("ascii")
                tst, _, tbody = _get(turl, t_auth)
                if tst == 200:
                    bt = json.loads(tbody.decode("utf-8"))
                    tok_s = bt.get("token") or bt.get("access_token") or ""
                    if tok_s:
                        st, _, body = _get(url, f"Bearer {tok_s}")
    if st != 200 or not body:
        return ""
    try:
        man = json.loads(body.decode("utf-8"))
        ann = man.get("annotations", {}) or {}
        b3 = str(ann.get("org.terrane.plate.blake3", "")).strip()
        return b3[7:] if b3.startswith("blake3:") else b3
    except Exception:
        return ""


def main() -> int:
    ap = argparse.ArgumentParser(description="Publish changed Terrane ext/* & ffi/* Plates to OCI")
    ap.add_argument("--repo", default=".", help="Terrane repository root")
    ap.add_argument("--bin", default=".terrane/bootstrap/bin/terrane", help="Path to terrane binary")
    ap.add_argument("--registry", default=DEFAULT_REGISTRY, help="OCI registry prefix")
    ap.add_argument("--base", default="", help="Base commit SHA for git diff")
    ap.add_argument("--head", default="HEAD", help="Head commit SHA for git diff")
    ap.add_argument("--all", action="store_true", help="Inspect all ext/* and ffi/* plates")
    ap.add_argument("--plate", action="append", default=[], help="Explicit plate(s) to publish")
    ap.add_argument("--track", default="v1", help="Compatibility track tag (default: v1)")
    ap.add_argument("--dry-run", action="store_true", help="Inspect & plan without pushing to OCI")
    ap.add_argument("--json-out", default="", help="Write structured publish report JSON")
    args = ap.parse_args()

    repo = pathlib.Path(args.repo).resolve()
    terrane_bin = pathlib.Path(args.bin)
    if not terrane_bin.is_absolute():
        terrane_bin = (repo / terrane_bin).resolve()

    candidates = sorted(set(args.plate)) if args.plate else detect_changed_plates(repo, args.base, args.head, args.all)
    short_sha = subprocess.check_output(["git", "rev-parse", "--short=7", args.head], cwd=repo, text=True).strip()
    ymd = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%d")

    published: list[dict] = []
    skipped: list[dict] = []

    for plate in candidates:
        insp = subprocess.run(
            [str(terrane_bin), "plate", "inspect", plate, "--json"],
            cwd=repo,
            capture_output=True,
            text=True,
            check=True,
        )
        info = json.loads(insp.stdout)
        merkle = str(info.get("merkle_hash") or info.get("merkle_blake3") or "").strip()
        slug = plate.replace("/", "-")
        remote_b3 = "" if args.dry_run else fetch_remote_blake3(args.registry, slug, args.track)
        if remote_b3 and remote_b3 == merkle:
            skipped.append({"plate": plate, "blake3": merkle, "reason": "unchanged-remote-blake3"})
            print(f"  [SKIP] {plate} (BLAKE3 {merkle[:12]} unchanged on :{args.track})", flush=True)
            continue

        tags = [f"blake3-{merkle[:12]}", f"{args.track}-{ymd}-{short_sha}", args.track]
        refs = [f"{args.registry}/{slug}:{t}" for t in tags]

        if not args.dry_run:
            subprocess.run([str(terrane_bin), "plate", "verify", plate], cwd=repo, check=True)
            if (repo / "plates" / plate / "tests").is_dir():
                subprocess.run([str(terrane_bin), "test", f"plates/{plate}"], cwd=repo, check=True)
            push_env = dict(os.environ)
            if not push_env.get("TERRANE_OCI_SOURCE_URL") and args.registry.startswith("ghcr.io/bradwestness/terrane"):
                push_env["TERRANE_OCI_SOURCE_URL"] = "https://github.com/bradwestness/terrane"
            for ref in refs:
                subprocess.run([str(terrane_bin), "plate", "push", plate, ref, "--json"], cwd=repo, env=push_env, check=True)

        rec = {"plate": plate, "blake3": merkle, "track": args.track, "refs": refs, "dry_run": args.dry_run}
        published.append(rec)
        action = "PLAN" if args.dry_run else "PUSH"
        print(f"  [{action}] {plate} ({merkle[:12]}) -> {', '.join(refs)}", flush=True)

    report = {
        "schema": "terrane-publish-plates/1",
        "ok": True,
        "dry_run": args.dry_run,
        "candidates": len(candidates),
        "published": published,
        "skipped": skipped,
    }
    if args.json_out:
        pathlib.Path(args.json_out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"publish-plates ok: {len(published)} published, {len(skipped)} skipped", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
