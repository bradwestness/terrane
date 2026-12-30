#!/usr/bin/env python3
"""Plate-DAG affected-set analyzer and PR CI scope planner for Terrane.

Scans `plates/` manifests (`_plate.trn.v.md`) and module specs (`*.trn.v.md`) to
build the workspace Plate dependency DAG (`## Dependencies` and `## Includes`),
computes the reverse-dependency closure for changed files, and determines which
CI lanes should run (docs-only skip, fast host-only leaf-plate PRs, or full
4-platform Stage 1 == Stage 2 matrix).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from collections import deque
from pathlib import Path

DOCS_ONLY_FILES = {
    "README.md",
    "CHANGELOG.md",
    "ROADMAP.md",
    "AGENTS.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "LICENSE",
}

SITE_ONLY_PREFIXES = (
    "site/",
    "assets/",
    "editors/",
)

SITE_ONLY_EXACT = {
    "scripts/build-site.sh",
    "scripts/build-plate-indexes.py",
    ".github/workflows/publish-site.yml",
    ".github/workflows/publish-wiki.yml",
    ".github/workflows/publish-vscode.yml",
}

CROSS_PLATFORM_PREFIXES = (
    "plates/native/",
    "plates/runtime/",
    "plates/tools/",
    "plates/cli/",
    "plates/compiler/",
    "deploy/",
    ".github/workflows/",
    "scripts/",
)

CROSS_PLATFORM_EXACT = {
    "install.sh",
    "install.ps1",
}

DEP_ITEM_RE = re.compile(r"^\s*-\s+`([a-zA-Z0-9_./-]+)`")


def discover_plates(plates_root: Path) -> set[str]:
    """Discover all Plate namespaces (e.g. 'std/core', 'tools/common', 'examples')."""
    plates: set[str] = set()
    if not plates_root.is_dir():
        return plates
    for manifest in plates_root.rglob("_plate.trn.v.md"):
        if manifest.parent.name == "tests":
            continue
        rel_dir = manifest.parent.relative_to(plates_root).as_posix()
        if rel_dir and rel_dir != ".":
            plates.add(rel_dir)
    for child in plates_root.iterdir():
        if child.is_dir() and any(child.glob("*.trn.v.md")):
            plates.add(child.name)
    return plates


def parse_spec_deps(spec_path: Path) -> tuple[set[str], set[str]]:
    """Extract `## Dependencies` and `## Includes` plate names from a `.trn.v.md` file."""
    deps: set[str] = set()
    includes: set[str] = set()
    section = ""
    try:
        text = spec_path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return deps, includes
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("## "):
            section = stripped[3:].strip().lower()
            continue
        if stripped.startswith("#"):
            section = ""
            continue
        if section not in ("dependencies", "includes"):
            continue
        match = DEP_ITEM_RE.match(line)
        if not match:
            continue
        target = match.group(1).strip("/")
        if section == "dependencies":
            deps.add(target)
        else:
            includes.add(target)
    return deps, includes


def owner_plate_for_path(rel_path: str, known_plates: set[str]) -> str | None:
    """Map a workspace-relative path under `plates/` or `examples/` to its most specific Plate."""
    norm = rel_path.replace("\\", "/").lstrip("./")
    if norm.startswith("examples/"):
        parts = [p for p in norm[len("examples/") :].split("/") if p]
        return f"examples/{parts[0]}" if parts else "examples"
    if not norm.startswith("plates/"):
        return None
    sub = norm[len("plates/") :]
    parts = [p for p in sub.split("/") if p]
    for end in range(len(parts), 0, -1):
        cand = "/".join(parts[:end])
        if cand in known_plates:
            return cand
    return parts[0] if parts else None


def build_plate_dag(plates_root: Path) -> tuple[set[str], dict[str, set[str]]]:
    """Return `(plates, reverse_deps)` where `reverse_deps[dep]` lists dependent plates."""
    plates = discover_plates(plates_root)
    reverse_deps: dict[str, set[str]] = {p: set() for p in plates}

    def add_edge(dep: str, consumer: str) -> None:
        if dep == consumer:
            return
        if dep in reverse_deps:
            reverse_deps[dep].add(consumer)
        # Parent umbrella plate (e.g. `std`) covers all `std/*` sub-plates.
        prefix = dep + "/"
        for p in plates:
            if p.startswith(prefix) and p != consumer:
                reverse_deps[p].add(consumer)

    for spec in plates_root.rglob("*.trn.v.md"):
        rel = spec.relative_to(plates_root.parent).as_posix()
        if "/.trn/" in rel:
            continue
        owner = owner_plate_for_path(rel, plates)
        if not owner:
            continue
        deps, includes = parse_spec_deps(spec)
        for dep in deps:
            add_edge(dep, owner)
        for inc in includes:
            inc_plate = f"{owner}/{inc}" if f"{owner}/{inc}" in plates else inc
            add_edge(inc_plate, owner)

    return plates, reverse_deps


def compute_reverse_closure(
    seeds: set[str], reverse_deps: dict[str, set[str]]
) -> list[str]:
    """Compute transitive dependents of `seeds` in sorted deterministic order."""
    visited: set[str] = set(seeds)
    queue: deque[str] = deque(sorted(seeds))
    while queue:
        cur = queue.popleft()
        for dep_of in sorted(reverse_deps.get(cur, ())):
            if dep_of not in visited:
                visited.add(dep_of)
                queue.append(dep_of)
    return sorted(visited)


def is_docs_only_path(path: str) -> bool:
    norm = path.replace("\\", "/").lstrip("./")
    if norm.endswith(".v.md"):
        return False
    if norm in DOCS_ONLY_FILES or norm.startswith(("docs/", "advisories/", ".github/ISSUE_TEMPLATE/")):
        return True
    if norm.startswith(".github/") and norm.endswith(".md"):
        return True
    if (norm.startswith(("examples/", "benchmarks/"))) and norm.endswith("/README.md"):
        return True
    return False


def is_site_only_path(path: str) -> bool:
    norm = path.replace("\\", "/").lstrip("./")
    if norm in SITE_ONLY_EXACT:
        return True
    if norm.startswith("site/"):
        return True
    if norm.endswith(".v.md"):
        return False
    return any(norm.startswith(prefix) for prefix in SITE_ONLY_PREFIXES)


def triggers_cross_platform(path: str) -> bool:
    norm = path.replace("\\", "/").lstrip("./")
    if is_docs_only_path(norm) or is_site_only_path(norm):
        return False
    if norm in CROSS_PLATFORM_EXACT:
        return True
    return any(norm.startswith(prefix) for prefix in CROSS_PLATFORM_PREFIXES)


def plan_ci(
    repo_root: Path,
    event_name: str,
    changed_files: list[str],
) -> dict[str, object]:
    plates_root = repo_root / "plates"
    plates, reverse_deps = build_plate_dag(plates_root)

    if event_name not in ("pull_request", "push"):
        return {
            "run_ci": True,
            "run_site": False,
            "run_cross_platform": True,
            "scope": "full",
            "direct_plates": sorted(plates),
            "affected_plates": sorted(plates),
            "changed_count": len(changed_files),
        }

    cleaned = [p.strip() for p in changed_files if p.strip()]
    if not cleaned:
        return {
            "run_ci": True,
            "run_site": False,
            "run_cross_platform": True,
            "scope": "full",
            "direct_plates": [],
            "affected_plates": sorted(plates),
            "changed_count": 0,
        }

    if all(is_docs_only_path(p) for p in cleaned):
        return {
            "run_ci": False,
            "run_site": False,
            "run_cross_platform": False,
            "scope": "docs",
            "direct_plates": [],
            "affected_plates": [],
            "changed_count": len(cleaned),
        }

    if all(is_docs_only_path(p) or is_site_only_path(p) for p in cleaned):
        return {
            "run_ci": False,
            "run_site": True,
            "run_cross_platform": False,
            "scope": "site",
            "direct_plates": [],
            "affected_plates": [],
            "changed_count": len(cleaned),
        }

    if event_name == "push":
        return {
            "run_ci": True,
            "run_site": False,
            "run_cross_platform": True,
            "scope": "full",
            "direct_plates": sorted(plates),
            "affected_plates": sorted(plates),
            "changed_count": len(cleaned),
        }

    direct_plates: set[str] = set()
    cross_platform = False
    for path in cleaned:
        if is_docs_only_path(path) or is_site_only_path(path):
            continue
        if triggers_cross_platform(path):
            cross_platform = True
        owner = owner_plate_for_path(path, plates)
        if owner:
            direct_plates.add(owner)
        elif not path.startswith("plates/"):
            cross_platform = True

    affected = compute_reverse_closure(direct_plates, reverse_deps)
    if any(
        p.startswith(("native/", "tools/", "cli/", "compiler/"))
        or p in ("native", "tools", "cli", "compiler")
        for p in affected
    ):
        cross_platform = True

    scope = "full" if cross_platform else "plate-leaf"
    return {
        "run_ci": True,
        "run_site": False,
        "run_cross_platform": cross_platform,
        "scope": scope,
        "direct_plates": sorted(direct_plates),
        "affected_plates": affected,
        "changed_count": len(cleaned),
    }


def git_changed_files(repo_root: Path, base: str, head: str) -> list[str] | None:
    try:
        res = subprocess.run(
            ["git", "diff", "--name-only", f"{base}...{head}"],
            cwd=repo_root,
            check=True,
            capture_output=True,
            text=True,
        )
        return [line.strip() for line in res.stdout.splitlines() if line.strip()]
    except (OSError, subprocess.CalledProcessError):
        return None


def main() -> int:
    parser = argparse.ArgumentParser(description="Terrane Plate-DAG CI scope planner")
    parser.add_argument("--repo-root", default=".", help="Workspace root directory")
    parser.add_argument(
        "--event",
        default=os.environ.get("EVENT_NAME", "pull_request"),
        help="GitHub Actions event name (pull_request, push, schedule, workflow_dispatch)",
    )
    parser.add_argument("--base", default=os.environ.get("BASE_SHA", ""))
    parser.add_argument("--head", default=os.environ.get("HEAD_SHA", ""))
    parser.add_argument(
        "--changed-file",
        action="append",
        default=[],
        help="Explicit changed file path (repeatable; skips git diff)",
    )
    parser.add_argument("--json", action="store_true", help="Print JSON summary")
    parser.add_argument(
        "--github-output",
        default="",
        help="Write GitHub Actions outputs to the specified file path",
    )
    args = parser.parse_args()

    repo_root = Path(args.repo_root).resolve()
    zero_sha = "0" * 40
    if args.changed_file:
        changed = args.changed_file
    elif args.event in ("pull_request", "push") and args.base and args.head and args.base != zero_sha:
        diff_files = git_changed_files(repo_root, args.base, args.head)
        changed = diff_files if diff_files is not None else []
    else:
        changed = []

    plan = plan_ci(repo_root, args.event, changed)

    if args.github_output:
        out_path = Path(args.github_output)
        affected_dirs = " ".join(
            (p if p.startswith("examples/") else f"plates/{p}")
            for p in plan["affected_plates"]
            if isinstance(p, str)
        )
        lines = [
            f"run_ci={'true' if plan['run_ci'] else 'false'}",
            f"run_site={'true' if plan['run_site'] else 'false'}",
            f"run_cross_platform={'true' if plan['run_cross_platform'] else 'false'}",
            f"scope={plan['scope']}",
            f"affected_plates={affected_dirs}",
        ]
        with out_path.open("a", encoding="utf-8") as fh:
            fh.write("\n".join(lines) + "\n")

    if args.json or not args.github_output:
        print(json.dumps(plan, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
