#!/usr/bin/env python3
"""Terrane 1.0 API, CLI, VerifiedMark Profile, and MCP Schema Compatibility Ratchet.

Snapshots and enforces non-breaking evolution across:
  1. `plates/std/` public module exports, constants, and `## Permissions` ceilings
  2. `plates/cli/argv/.trn/router.trn` CLI commands, flags, flag-command bindings, and `--target` values
  3. `plates/cli/mcp/.trn/proto.trn` MCP tool names, parameter types/enums, and `required` lists
  4. `plates/compiler/.trn/spec_parser.trn` & `plates/cli/workspace/.trn/vm_report.trn` frozen
     Terrane 1.0 VerifiedMark profile binding (`##` sections, capabilities, `## Limits` directives,
     and canonical `verifiedmark-{core,wasm,report}/0.5` IDs)
  5. Documented CLI `--json` top-level response envelopes

Additive changes (new std modules/functions/constants, tightened permissions, new CLI commands/flags,
allowing an existing flag on additional commands, new MCP tools/optional params/enum values, new
VerifiedMark sections/capabilities/limit directives) pass.
Breaking changes (removed/changed signatures, widened permissions, removed flags/commands/targets,
removed MCP properties or newly required params on existing tools, removed spec sections/capabilities/
limit directives or silently altered VerifiedMark profile IDs) fail with exit code 1.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import sys
from typing import Any


ROOT_DIR = pathlib.Path(__file__).resolve().parent.parent
BASELINE_PATH = ROOT_DIR / ".terrane" / "api-compat-1.0-baseline.json"

CLI_JSON_ENVELOPES: dict[str, list[str]] = {
    "init": ["ok", "project", "mode", "dir", "files"],
    "std list": ["ok", "count", "modules"],
    "verify": ["passed"],
    "test": ["passed", "specs_run", "specs_passed", "tests_passed", "results"],
    "bundle": ["ok", "action", "id", "target", "out", "binary", "bytes"],
    "install": ["ok", "action", "id", "target", "out", "binary", "bytes"],
    "coverage": ["ok"],
    "symbolize": ["ok"],
    "profile": ["ok"],
    "clean": ["ok", "removed_files"],
    "doc": ["ok", "modules", "plates", "functions", "out"],
    "upgrade": ["ok", "action"],
    "fetch": ["ok", "lockfile"],
}


def trn_unescape(s: str) -> str:
    out: list[str] = []
    i = 0
    n = len(s)
    while i < n:
        if s[i] == "\\" and i + 1 < n:
            nxt = s[i + 1]
            if nxt == "n":
                out.append("\n")
                i += 2
            elif nxt == "r":
                out.append("\r")
                i += 2
            elif nxt == "t":
                out.append("\t")
                i += 2
            elif nxt == '"':
                out.append('"')
                i += 2
            elif nxt == "\\":
                out.append("\\")
                i += 2
            elif nxt == "x" and i + 3 < n:
                out.append(chr(int(s[i + 2 : i + 4], 16)))
                i += 4
            else:
                out.append(nxt)
                i += 2
        else:
            out.append(s[i])
            i += 1
    return "".join(out)


def parse_only_perms(text: str) -> set[str] | None:
    in_perms = False
    for ln in text.splitlines():
        if ln.startswith("## "):
            in_perms = ln.strip() == "## Permissions"
            continue
        if in_perms:
            m = re.match(r"^\s*-\s+Only:\s*`([^`]*)`", ln)
            if m:
                raw = [p.strip() for p in m.group(1).split(",") if p.strip()]
                return set([] if raw == ["pure"] else raw)
    return None


def effective_std_perms(root: pathlib.Path, spec: pathlib.Path, text: str) -> list[str]:
    eff = parse_only_perms(text)
    cur = spec.parent
    plates_root = root / "plates"
    while True:
        manifest = cur / "_plate.trn.v.md"
        if manifest.exists():
            mp = parse_only_perms(manifest.read_text(encoding="utf-8"))
            if mp is not None:
                eff = mp if eff is None else (eff & mp)
        if cur == plates_root or cur.parent == cur:
            break
        cur = cur.parent
    return sorted(eff) if eff is not None else ["unconstrained"]


def parse_std_surface(root: pathlib.Path) -> dict[str, Any]:
    std_dir = root / "plates" / "std"
    modules: dict[str, Any] = {}
    for spec in sorted(std_dir.rglob("*.trn.v.md")):
        rel = spec.relative_to(root).as_posix()
        if spec.name == "_plate.trn.v.md" or "/tests/" in rel:
            continue
        text = spec.read_text(encoding="utf-8")
        lines = text.splitlines()
        mod_name = rel.removeprefix("plates/").removesuffix(".trn.v.md")
        for ln in lines:
            if ln.startswith("# "):
                mod_name = ln[2:].strip()
                break

        in_consts = False
        constants: dict[str, str] = {}
        for ln in lines:
            if ln.startswith("## "):
                in_consts = ln.strip() == "## Constants"
                continue
            if in_consts:
                m = re.match(r"^\s*-\s+`([A-Z0-9_]+)\s*=\s*([^`]+)`", ln)
                if m:
                    constants[m.group(1)] = m.group(2).strip()

        exports: dict[str, str] = {}
        for m in re.finditer(
            r"^### `([a-zA-Z0-9_]+)\(([^)]*)\)\s*->\s*([^\s`]+)`",
            text,
            re.M,
        ):
            fn_name = m.group(1)
            raw_params = m.group(2).strip()
            ptypes = [
                part.split(":", 1)[1].strip()
                for part in raw_params.split(",")
                if ":" in part
            ]
            ret_t = m.group(3).strip()
            exports[fn_name] = f"({', '.join(ptypes)}) -> {ret_t}"

        modules[mod_name] = {
            "permissions": effective_std_perms(root, spec, text),
            "constants": dict(sorted(constants.items())),
            "exports": dict(sorted(exports.items())),
        }
    return dict(sorted(modules.items()))


def parse_cli_router(root: pathlib.Path) -> dict[str, Any]:
    rpath = root / "plates" / "cli" / "argv" / ".trn" / "router.trn"
    text = rpath.read_text(encoding="utf-8")

    consts: dict[str, int] = {}
    for m in re.finditer(r"\(const\s+([A-Z0-9_]+)\s+i64\s+(-?\d+)\)", text):
        consts[m.group(1)] = int(m.group(2))

    commands: dict[str, int] = {}
    cmd_block = re.search(r"\(fn build_cmd_map[\s\S]*?\(ret m\)\)\)", text)
    if cmd_block:
        for m in re.finditer(
            r'str_map_insert\s+m\s+"([^"]+)"\s+([A-Z0-9_]+)\)',
            cmd_block.group(0),
        ):
            name, sym = m.group(1), m.group(2)
            if sym in consts:
                commands[name] = consts[sym]

    flags: dict[str, Any] = {}
    for m in re.finditer(
        r'str_map_insert\s+m\s+"(-[^"]+)"\s+\(call\s+pack_flag\s+(\d+)\s+([A-Z0-9_]+)\s+([A-Z0-9_]+)\)',
        text,
    ):
        flag_name = m.group(1)
        takes_val = int(m.group(2))
        mask_sym = m.group(4)
        mask_val = consts.get(mask_sym, 0)
        allowed_cmds = [c for c in range(1, 48) if (mask_val >> c) & 1]
        flags[flag_name] = {
            "takes_val": takes_val,
            "commands": allowed_cmds,
        }

    targets: list[str] = []
    tgt_block = re.search(r"\(fn is_valid_native_target[\s\S]*?\(ret \(or is_short is_triple\)\)\)\)", text)
    if tgt_block:
        targets = sorted(set(re.findall(r'"([a-z0-9_-]+)"', tgt_block.group(0))))

    return {
        "commands": dict(sorted(commands.items())),
        "flags": dict(sorted(flags.items())),
        "targets": targets,
        "json_envelopes": CLI_JSON_ENVELOPES,
    }


def parse_mcp_tools(root: pathlib.Path) -> dict[str, Any]:
    mpath = root / "plates" / "cli" / "mcp" / ".trn" / "proto.trn"
    text = mpath.read_text(encoding="utf-8")
    m = re.search(r'\(const TOOLS_CATALOG_JSON bytes "((?:\\.|[^"\\])*)"\)', text)
    if not m:
        raise RuntimeError("TOOLS_CATALOG_JSON not found in plates/cli/mcp/.trn/proto.trn")
    catalog = json.loads(trn_unescape(m.group(1)))
    tools: dict[str, Any] = {}
    for tool in catalog.get("tools", []):
        schema = tool.get("inputSchema", {})
        props: dict[str, Any] = {}
        for pname, pdef in sorted(schema.get("properties", {}).items()):
            entry: dict[str, Any] = {"type": pdef.get("type", "")}
            if "enum" in pdef:
                entry["enum"] = list(pdef["enum"])
            props[pname] = entry
        tools[tool["name"]] = {
            "properties": props,
            "required": sorted(schema.get("required", [])),
        }
    return dict(sorted(tools.items()))


def parse_spec_profile(root: pathlib.Path) -> dict[str, Any]:
    spath = root / "plates" / "compiler" / ".trn" / "spec_parser.trn"
    stext = spath.read_text(encoding="utf-8")

    # 1. Canonical capabilities from parse_cap_token
    cap_block = re.search(r"\(fn parse_cap_token[\s\S]*?\n  \(fn ", stext)
    if not cap_block:
        raise RuntimeError("parse_cap_token not found in plates/compiler/.trn/spec_parser.trn")
    capabilities = sorted(
        set(re.findall(r'slice_eq_ci\s+src\s+a\s+b\s+"([^"]+)"', cap_block.group(0)))
    )
    if len(capabilities) < 10:
        raise RuntimeError(f"unexpectedly few capabilities parsed from parse_cap_token: {capabilities}")

    # 2. Top-level `## <section>` headings from handle_h2
    h2_block = re.search(r"\(fn handle_h2[\s\S]*?\n  \(fn ", stext)
    if not h2_block:
        raise RuntimeError("handle_h2 not found in plates/compiler/.trn/spec_parser.trn")
    h2_src = h2_block.group(0)
    sections: dict[str, dict[str, bool]] = {}
    matches = list(re.finditer(r'slice_eq_ci\s+src\s+a\s+b\s+"([^"]+)"', h2_src))
    for idx, m in enumerate(matches):
        name = m.group(1)
        end = matches[idx + 1].start() if idx + 1 < len(matches) else len(h2_src)
        chunk = h2_src[m.start() : end]
        core_allowed = "ST_CORE_ONLY" not in chunk
        sections[name] = {"core_allowed": core_allowed}

    # 3. `## Limits` directive keys, named profiles, and overflow modes
    lim_block = re.search(r'slice_eq_ci\s+src\s+ks\s+ke\s+"profile"[\s\S]*?max file lines"[\s\S]*?\(ret STATUS_OK\)\)\)', stext)
    if not lim_block:
        raise RuntimeError("limits parser block not found in plates/compiler/.trn/spec_parser.trn")
    lim_src = lim_block.group(0)
    limit_keys = sorted(set(re.findall(r'slice_eq_ci\s+src\s+ks\s+ke\s+"([^"]+)"', lim_src)))
    limit_vals = re.findall(r'slice_eq_ci\s+src\s+vs\s+ve\s+"([^"]+)"', lim_src)
    profiles = sorted(v for v in limit_vals if v in ("embedded", "standard", "heavy"))
    overflow_modes = sorted(v for v in limit_vals if v in ("unbounded", "checked", "bv"))

    # 4. VerifiedMark report/profile IDs from vm_report.trn
    rpath = root / "plates" / "cli" / "workspace" / ".trn" / "vm_report.trn"
    rtext = rpath.read_text(encoding="utf-8")
    core_m = re.search(r'verifiedmark-core/[0-9]+\.[0-9]+', rtext)
    wasm_m = re.search(r'verifiedmark-wasm/[0-9]+\.[0-9]+', rtext)
    rep_m = re.search(r'verifiedmark-report/[0-9]+\.[0-9]+', rtext)
    if not (core_m and wasm_m and rep_m):
        raise RuntimeError("VerifiedMark profile IDs not found in plates/cli/workspace/.trn/vm_report.trn")

    return {
        "profile_ids": {
            "core": core_m.group(0),
            "profile": wasm_m.group(0),
            "report": rep_m.group(0),
        },
        "capabilities": capabilities,
        "sections": dict(sorted(sections.items())),
        "limits": {
            "keys": limit_keys,
            "profiles": profiles,
            "overflow_modes": overflow_modes,
        },
    }


def collect_snapshot(root: pathlib.Path) -> dict[str, Any]:
    return {
        "schema_version": "terrane-api-compat/1.0",
        "std": parse_std_surface(root),
        "cli": parse_cli_router(root),
        "mcp": parse_mcp_tools(root),
        "spec_profile": parse_spec_profile(root),
    }


def diff_snapshots(base: dict[str, Any], cur: dict[str, Any]) -> list[str]:
    errors: list[str] = []

    # 1. std/ public surface
    cur_std = cur["std"]
    for mod, bmod in base["std"].items():
        if mod not in cur_std:
            errors.append(f"std BREAKING: removed module `{mod}`")
            continue
        cmod = cur_std[mod]
        bperms = set(bmod["permissions"])
        cperms = set(cmod["permissions"])
        if bperms != {"unconstrained"}:
            widened = sorted(cperms - bperms)
            if widened:
                errors.append(
                    f"std BREAKING: widened permissions on `{mod}` (added {widened}; baseline={sorted(bperms)})"
                )
        for cname, cval in bmod["constants"].items():
            if cname not in cmod["constants"]:
                errors.append(f"std BREAKING: removed constant `{mod}::{cname}`")
            elif cmod["constants"][cname] != cval:
                errors.append(
                    f"std BREAKING: changed constant `{mod}::{cname}` ({cval!r} -> {cmod['constants'][cname]!r})"
                )
        for fname, fsig in bmod["exports"].items():
            if fname not in cmod["exports"]:
                errors.append(f"std BREAKING: removed exported function `{mod}::{fname}`")
            elif cmod["exports"][fname] != fsig:
                errors.append(
                    f"std BREAKING: changed signature `{mod}::{fname}`: baseline `{fsig}` != current `{cmod['exports'][fname]}`"
                )

    # 2. CLI router contract
    bcli, ccli = base["cli"], cur["cli"]
    for cmd_name, cmd_id in bcli["commands"].items():
        if cmd_name not in ccli["commands"]:
            errors.append(f"cli BREAKING: removed command `{cmd_name}`")
        elif ccli["commands"][cmd_name] != cmd_id:
            errors.append(
                f"cli BREAKING: renumbered command `{cmd_name}` ({cmd_id} -> {ccli['commands'][cmd_name]})"
            )
    for flag, bflag in bcli["flags"].items():
        if flag not in ccli["flags"]:
            errors.append(f"cli BREAKING: removed flag `{flag}`")
            continue
        cflag = ccli["flags"][flag]
        if cflag["takes_val"] != bflag["takes_val"]:
            errors.append(
                f"cli BREAKING: changed arity for flag `{flag}` (takes_val {bflag['takes_val']} -> {cflag['takes_val']})"
            )
        removed_cmds = sorted(set(bflag["commands"]) - set(cflag["commands"]))
        if removed_cmds:
            errors.append(
                f"cli BREAKING: flag `{flag}` no longer accepted on command IDs {removed_cmds}"
            )
    for tgt in bcli["targets"]:
        if tgt not in ccli["targets"]:
            errors.append(f"cli BREAKING: removed supported --target `{tgt}`")
    for cmd_k, req_keys in bcli.get("json_envelopes", {}).items():
        cur_keys = set(ccli.get("json_envelopes", {}).get(cmd_k, []))
        missing = [k for k in req_keys if k not in cur_keys]
        if missing:
            errors.append(f"cli BREAKING: `--json` envelope for `{cmd_k}` dropped keys {missing}")

    # 3. MCP tool schemas
    bmcp, cmcp = base["mcp"], cur["mcp"]
    for tname, btool in bmcp.items():
        if tname not in cmcp:
            errors.append(f"mcp BREAKING: removed MCP tool `{tname}`")
            continue
        ctool = cmcp[tname]
        for pname, pdef in btool["properties"].items():
            if pname not in ctool["properties"]:
                errors.append(f"mcp BREAKING: removed parameter `{tname}.{pname}`")
                continue
            cdef = ctool["properties"][pname]
            if cdef["type"] != pdef["type"]:
                errors.append(
                    f"mcp BREAKING: changed parameter type `{tname}.{pname}` ({pdef['type']} -> {cdef['type']})"
                )
            if "enum" in pdef:
                cenum = set(cdef.get("enum", []))
                dropped_enum = [v for v in pdef["enum"] if v not in cenum]
                if dropped_enum:
                    errors.append(
                        f"mcp BREAKING: dropped enum values on `{tname}.{pname}`: {dropped_enum}"
                    )
        newly_required = sorted(set(ctool["required"]) - set(btool["required"]))
        if newly_required:
            errors.append(
                f"mcp BREAKING: added newly required parameter(s) to existing MCP tool `{tname}`: {newly_required}"
            )

    # 4. Terrane 1.0 VerifiedMark profile grammar & IDs
    bspec = base.get("spec_profile")
    cspec = cur.get("spec_profile", {})
    if bspec:
        for pid_k, pid_v in bspec.get("profile_ids", {}).items():
            cur_v = cspec.get("profile_ids", {}).get(pid_k)
            if cur_v != pid_v:
                errors.append(
                    f"spec_profile BREAKING: changed VerifiedMark `{pid_k}` ID (`{pid_v}` -> `{cur_v}`)"
                )
        cur_caps = set(cspec.get("capabilities", []))
        for cap in bspec.get("capabilities", []):
            if cap not in cur_caps:
                errors.append(f"spec_profile BREAKING: removed capability keyword `{cap}`")
        cur_secs = cspec.get("sections", {})
        for sec, bmeta in bspec.get("sections", {}).items():
            if sec not in cur_secs:
                errors.append(f"spec_profile BREAKING: removed top-level `## {sec}` section")
            elif bmeta.get("core_allowed") and not cur_secs[sec].get("core_allowed"):
                errors.append(
                    f"spec_profile BREAKING: section `## {sec}` is no longer allowed in `core` profile mode"
                )
        blim, clim = bspec.get("limits", {}), cspec.get("limits", {})
        for field in ("keys", "profiles", "overflow_modes"):
            cur_vals = set(clim.get(field, []))
            for val in blim.get(field, []):
                if val not in cur_vals:
                    errors.append(f"spec_profile BREAKING: removed `## Limits` {field} value `{val}`")

    return errors


def main() -> int:
    ap = argparse.ArgumentParser(description="Terrane 1.0 API/CLI/MCP compatibility ratchet")
    ap.add_argument("--baseline", type=pathlib.Path, default=BASELINE_PATH)
    ap.add_argument("--write-baseline", action="store_true", help="Write/refresh the 1.0 compatibility baseline JSON")
    args = ap.parse_args()

    cur = collect_snapshot(ROOT_DIR)
    if args.write_baseline:
        args.baseline.parent.mkdir(parents=True, exist_ok=True)
        args.baseline.write_text(json.dumps(cur, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        n_std_fns = sum(len(m["exports"]) for m in cur["std"].values())
        sp = cur["spec_profile"]
        print(
            f"Wrote {args.baseline.relative_to(ROOT_DIR)}: "
            f"{len(cur['std'])} std modules ({n_std_fns} exports), "
            f"{len(cur['cli']['commands'])} CLI commands, {len(cur['cli']['flags'])} flags, "
            f"{len(cur['mcp'])} MCP tools, "
            f"{len(sp['sections'])} spec sections / {len(sp['capabilities'])} caps."
        )
        return 0

    if not args.baseline.exists():
        print(f"FAIL  missing 1.0 compatibility baseline: {args.baseline}", file=sys.stderr)
        return 1

    base = json.loads(args.baseline.read_text(encoding="utf-8"))
    errors = diff_snapshots(base, cur)
    if errors:
        for e in errors:
            print(f"FAIL  {e}", file=sys.stderr)
        print(
            f"1.0 API compatibility ratchet failed with {len(errors)} breaking change(s).",
            file=sys.stderr,
        )
        return 1

    n_std_fns = sum(len(m["exports"]) for m in cur["std"].values())
    sp = cur["spec_profile"]
    print(
        f"1.0 API compatibility ratchet passed "
        f"({len(cur['std'])} std modules / {n_std_fns} exports, "
        f"{len(cur['cli']['commands'])} CLI cmds, {len(cur['cli']['flags'])} flags, "
        f"{len(cur['mcp'])} MCP tools, "
        f"{len(sp['sections'])} spec sections / {len(sp['capabilities'])} caps)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
