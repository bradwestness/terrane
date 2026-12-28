#!/usr/bin/env python3
"""Terrane Pre-1.0 TCB Fuzzing, Differential Oracle & Parser Robustness Harness.

Runs three deterministic, seedable verification tracks against a Terrane toolchain:
  1. `diff`   : Randomized Wasm vs. Native AOT differential fuzzing + 4-target
                (linux-x86_64, linux-arm64, macos-arm64, windows-x86_64) emission
                & bit-exact determinism check.
  2. `opt_tv` : `ir_opt` Alive2-style `QF_BV` translation validation sweep across
                curated production modules and randomized optimizer-stressing IR.
  3. `parsers`: Untrusted-input crash/hang/OOM fuzzing across 11 parser families
                (HTTP/1.1, HTTP/2+HPACK, TLS/X.509, JSON, XML, TOML, Protobuf,
                Deflate/Zlib/Gzip/Zstd, OCI Tar/Manifest, ELF/Mach-O/PE symbolizer,
                SQLite corrupted DB files, and Compiler S-expr/Spec front-end).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import pathlib
import random
import subprocess
import sys
import tempfile
import time

ALL_NATIVE_TARGETS = (
    ("linux-x86_64", b"\x7fELF"),
    ("linux-arm64", b"\x7fELF"),
    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
    ("windows-x86_64", b"MZ"),
)

CURATED_OPT_TV_SPECS = [
    "plates/std/core/ascii.trn.v.md",
    "plates/std/core/cursor.trn.v.md",
    "plates/std/core/parse.trn.v.md",
    "plates/std/core/utf8.trn.v.md",
    "plates/ext/decision/core.trn.v.md",
]


def exe_name(base: str) -> str:
    return f"{base}.exe" if os.name == "nt" else base


def sha256_file(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_cmd(
    cmd: list[str],
    *,
    cwd: pathlib.Path,
    timeout: int = 120,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[bytes]:
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        capture_output=True,
        timeout=timeout,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"command failed (rc={proc.returncode}): {' '.join(cmd)}\n"
            f"stdout:\n{proc.stdout.decode('utf-8', 'replace')}\n"
            f"stderr:\n{proc.stderr.decode('utf-8', 'replace')}"
        )
    return proc


def _gen_arith_expr(rng: random.Random, var: str, depth: int) -> str:
    if depth <= 0:
        choice = rng.randint(0, 4)
        if choice == 0:
            return var
        if choice == 1:
            return str(rng.choice([-1024, -37, -7, -1, 0, 1, 7, 16, 37, 255, 1024, 65535]))
        if choice == 2:
            return f"(band {var} {rng.choice([7, 15, 63, 255, 1023])})"
        if choice == 3:
            sh = rng.choice([0, 1, 3, 7, 63, 64, 65, 66])
            op = rng.choice(["shl", "shr", "shr_u"])
            return f"({op} (band {var} 4095) {sh})"
        return f"(select (lt {var} 0) (sub 0 (band {var} 255)) (band {var} 255))"

    op = rng.choice(["add", "sub", "mul", "div", "rem", "bxor", "bor", "band"])
    a = _gen_arith_expr(rng, var, depth - 1)
    b = _gen_arith_expr(rng, var, depth - 1)
    if op in ("div", "rem"):
        # Ensure non-zero divisor and avoid i64::MIN / -1 trap.
        return f"({op} {a} (bor (band {b} 31) 1))"
    if op == "mul":
        return f"(mul (band {a} 4095) (band {b} 4095))"
    return f"({op} {a} {b})"


def _build_diff_module(rng: random.Random, count: int) -> tuple[str, str, list[tuple[str, int]]]:
    spec_lines = [
        "# diff_fuzz/main",
        "",
        "## Permissions",
        "- Only: `alloc, io`",
        "",
        "## Dependencies",
        "- `std/alloc` (allow: `alloc`)",
        "",
        "## Limits",
        "- Wasm size: <= 256 KB",
        "",
        "## Behavior",
        "",
    ]
    mod_lines = [
        "(module diff_fuzz/main",
        "  (use std/alloc/str_buf as sb)",
        "  (struct Boxed (field a i64) (field b i64))",
        "  (enum Tag (variant Empty) (variant Val i64) (variant Pair Boxed))",
        "  (fn_type MapFn (params i64) (eff) (ret i64))",
        "  (fn helper_mix (params (val x i64) (val k i64)) (eff) (ret i64)",
        "    (body (ret (bxor (add (mul (band x 1023) 17) k) (shr_u (band x 65535) 3)))))",
    ]
    cases: list[tuple[str, int]] = []
    main_pushes: list[str] = []

    for idx in range(count):
        fn_name = f"fuzz_{idx}"
        arg_val = rng.choice([-100000, -777, -37, -1, 0, 1, 7, 42, 1337, 99999])
        cases.append((fn_name, arg_val))
        spec_lines.append(f"### `{fn_name}(x: int) -> int`")
        spec_lines.append("- Unchecked: `differential fuzzer fixture`")
        kind = idx % 6
        e1 = _gen_arith_expr(rng, "x", 2)
        e2 = _gen_arith_expr(rng, "acc", 1)
        k_const = rng.randint(1, 250)
        iters = rng.randint(2, 8)
        if kind == 0:
            # Arithmetic, shifts, signed/unsigned div/rem, switch (br_table)
            body = (
                f"      (let_mut acc {e1})\n"
                f"      (switch (band x 7)\n"
                f"        (case 0 (set acc (add acc {k_const})))\n"
                f"        (case 1 (set acc (sub acc {k_const})))\n"
                f"        (case 2 (set acc (bxor acc {k_const})))\n"
                f"        (case 3 (set acc (call helper_mix acc {k_const})))\n"
                f"        (default (set acc {e2})))\n"
                f"      (ret acc)"
            )
            eff = "(eff)"
        elif kind == 1:
            # Bounded loop + arena_scope + buf load/store
            body = (
                f"      (let_mut acc {e1})\n"
                f"      (arena_scope\n"
                f"        (let b (alloc 8))\n"
                f"        (let_mut i 0)\n"
                f"        (while (inv (and (ge i 0) (le i {iters}))) (decreases (sub {iters} i)) (lt i {iters})\n"
                f"          (store b i (add (band acc 4095) (mul i {k_const})))\n"
                f"          (set acc (bxor acc (load b i)))\n"
                f"          (set i (add i 1))))\n"
                f"      (ret acc)"
            )
            eff = "(eff alloc)"
        elif kind == 2:
            # Struct mutation + enum + match
            body = (
                f"      (let p (new Boxed {e1} {k_const}))\n"
                f"      (set_field p a (add (get p a) (get p b)))\n"
                f"      (let_mut t (make Tag Empty))\n"
                f"      (if (eq (band x 1) 0)\n"
                f"        (then (set t (make Tag Pair p)))\n"
                f"        (else (set t (make Tag Val (get p a)))))\n"
                f"      (match t\n"
                f"        (case (Empty) (ret {k_const}))\n"
                f"        (case (Val v) (ret (add v 11)))\n"
                f"        (case (Pair q) (ret (sub (get q a) (get q b)))))"
            )
            eff = "(eff alloc)"
        elif kind == 3:
            # First-class closure capturing immutable local + call_fn
            body = (
                f"      (let base (band {e1} 4095))\n"
                f"      (let f (lambda MapFn (cap (base i64)) (params (val y i64))\n"
                f"        (ret (add (mul y 3) base))))\n"
                f"      (let r1 (call_fn f (band x 255)))\n"
                f"      (let r2 (call_fn f {k_const}))\n"
                f"      (ret (bxor r1 r2))"
            )
            eff = "(eff alloc)"
        elif kind == 4:
            # IEEE-754 f64 arithmetic with safe exact integer round-trip bounds
            body = (
                f"      (let fx (i64_to_f64 (band x 1023)))\n"
                f"      (let fk (i64_to_f64 {k_const}))\n"
                f"      (let s (fadd (fmul fx 3.0) (fsub fk 1.5)))\n"
                f"      (let q (f64_to_i64 (fadd s 0.5)))\n"
                f"      (ret (add q (band {e1} 1023)))"
            )
            eff = "(eff)"
        else:
            # 128-bit SIMD (Wasm v128 vs x86-64 SSE2 vs ARM64 NEON) + copy_bytes
            body = (
                f"      (let_mut acc 0)\n"
                f"      (arena_scope\n"
                f"        (let a (alloc_bytes 32))\n"
                f"        (let b (alloc_bytes 32))\n"
                f"        (let c (alloc_bytes 32))\n"
                f"        (for i 0 32\n"
                f"          (store_u8 a i (band (add x (mul i 7)) 255))\n"
                f"          (store_u8 b i (band (add {k_const} (mul i 13)) 255)))\n"
                f"        (simd_xor_bytes c a b 32)\n"
                f"        (let d (alloc_bytes 32))\n"
                f"        (copy_bytes d 0 c 0 32)\n"
                f"        (let vb (alloc 4))\n"
                f"        (for j 0 4\n"
                f"          (store vb j (add (load_u8 d j) (mul (load_u8 d (add j 16)) 256))))\n"
                f"        (set acc (simd_sum_i64 vb 4)))\n"
                f"      (ret (bxor acc (band {e1} 1023)))"
            )
            eff = "(eff alloc)"

        mod_lines.append(f"  (fn {fn_name} (params (val x i64)) {eff} (ret i64)")
        mod_lines.append("    (body")
        mod_lines.append(body + "))")
        if idx > 0:
            main_pushes.append("      (do (call sb::str_buf_push_u8 out 44))")
        main_pushes.append(f"      (do (call sb::str_buf_push_i64 out (call {fn_name} {arg_val})))")

    spec_lines.append("### `main(args: bytes) -> int`")
    spec_lines.append("- Unchecked: `differential fuzzer driver`")
    mod_lines.append("  (fn main (params (ref args bytes)) (eff alloc io) (ret i64)")
    mod_lines.append("    (body")
    mod_lines.append("      (let out (call sb::str_buf_new 512))")
    mod_lines.extend(main_pushes)
    mod_lines.append("      (do (host io.write_bytes (call sb::str_buf_finish out)))")
    mod_lines.append("      (ret 0)))")
    mod_lines.append(")")
    return "\n".join(spec_lines) + "\n", "\n".join(mod_lines) + "\n", cases


def run_track_diff(
    terrane_bin: pathlib.Path,
    plates_dir: pathlib.Path,
    seed: int,
    count: int,
) -> dict:
    t0 = time.monotonic()
    rng = random.Random(seed ^ 0xD1FF0001)
    spec_md, trn_src, cases = _build_diff_module(rng, count)

    with tempfile.TemporaryDirectory(prefix="trn_tcb_diff_") as td:
        ws = pathlib.Path(td)
        pdir = ws / "diff_fuzz"
        (pdir / ".trn").mkdir(parents=True)
        (pdir / "_plate.trn.v.md").write_text(
            "# diff_fuzz\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Wasm size: <= 256 KB\n",
            encoding="utf-8",
        )
        (pdir / "main.trn.v.md").write_text(spec_md, encoding="utf-8")
        (pdir / ".trn" / "main.trn").write_text(trn_src, encoding="utf-8")

        wasm_path = ws / "diff_fuzz.wasm"
        nat_path = ws / exe_name("diff_fuzz_host")
        pflag = ["--plates-dir", plates_dir.as_posix()]
        run_cmd([str(terrane_bin), "build", "diff_fuzz", *pflag, "--no-cache", "-o", "diff_fuzz.wasm"], cwd=ws)
        run_cmd([str(terrane_bin), "build", "diff_fuzz", *pflag, "--native", "--no-cache", "-o", nat_path.name], cwd=ws)

        r_nat = run_cmd([str(nat_path)], cwd=ws)
        nat_vals = [int(v) for v in r_nat.stdout.decode("utf-8").strip().split(",")]
        if len(nat_vals) != len(cases):
            raise AssertionError(f"native output length {len(nat_vals)} != {len(cases)}")

        for idx, (fn_name, arg_val) in enumerate(cases):
            r_w = run_cmd(
                [str(terrane_bin), "run", "diff_fuzz.wasm", *pflag, "--fn", fn_name, "--args", str(arg_val)],
                cwd=ws,
            )
            w_val = int(r_w.stdout.decode("utf-8").strip().splitlines()[-1].strip())
            if w_val != nat_vals[idx]:
                raise AssertionError(
                    f"Wasm vs Native divergence in {fn_name}({arg_val}) [seed={seed}]: "
                    f"wasm={w_val} != native={nat_vals[idx]}"
                )

        # Cross-compile determinism + binary format magic across all 4 native AOT targets.
        target_hashes: dict[str, str] = {}
        for target, magic in ALL_NATIVE_TARGETS:
            out1 = ws / f"diff_{target}_1"
            out2 = ws / f"diff_{target}_2"
            run_cmd(
                [str(terrane_bin), "build", "diff_fuzz", *pflag, "--target", target, "--no-cache", "--no-verify", "-o", out1.name],
                cwd=ws,
            )
            run_cmd(
                [str(terrane_bin), "build", "diff_fuzz", *pflag, "--target", target, "--no-cache", "--no-verify", "-o", out2.name],
                cwd=ws,
            )
            raw1 = out1.read_bytes()
            if not raw1.startswith(magic):
                raise AssertionError(f"target {target} emitted unexpected magic: {raw1[:8]!r}")
            h1, h2 = sha256_file(out1), sha256_file(out2)
            if h1 != h2:
                raise AssertionError(f"non-deterministic {target} emission: {h1} != {h2}")
            target_hashes[target] = h1[:16]

    return {
        "ok": True,
        "cases": len(cases),
        "targets_verified": list(target_hashes.keys()),
        "target_hashes": target_hashes,
        "elapsed_s": round(time.monotonic() - t0, 2),
    }


def _build_opt_tv_module(rng: random.Random, count: int) -> tuple[str, str]:
    spec_lines = [
        "# opt_tv_fuzz/alg",
        "",
        "Randomized ir_opt Alive2-style QF_BV translation validation module.",
        "",
        "## Limits",
        "- Overflow: checked",
        "",
        "## Behavior",
        "",
    ]
    mod_lines = [
        "(module opt_tv_fuzz/alg",
        "  (const K8 i64 8)",
        "  (struct Pair (field x i64) (field y i64))",
        "  (fn leaf_inc (params (val v i64)) (eff) (req (and (ge v -100000) (le v 100000))) (ens (eq result (add v 1))) (ret i64) (body (ret (add v 1))))",
    ]
    for idx in range(count):
        fn_name = f"opt_case_{idx}"
        pow2 = rng.choice([2, 4, 8, 16, 32])
        c1 = rng.randint(1, 15)
        c2 = rng.randint(1, 15)
        kind = idx % 3
        spec_lines.append(f"### `{fn_name}(a: int, b: int) -> int`")
        spec_lines.append("- Given `-1000 <= a <= 1000 and -1000 <= b <= 1000`")
        if kind == 0:
            # Constant folding + pow2 strength reduction + algebraic identities + dead let
            spec_lines.append(f"- Returns `result == a * {pow2} + b + {c1}`")
            spec_lines.append("")
            spec_lines.append("| a | b | returns |")
            spec_lines.append("| --- | --- | --- |")
            spec_lines.append(f"| 3 | 5 | {3 * pow2 + 5 + c1} |")
            spec_lines.append("")
            mod_lines.append(
                f"  (fn {fn_name} (params (val a i64) (val b i64)) (eff)\n"
                f"    (req (and (ge a -1000) (le a 1000) (ge b -1000) (le b 1000)))\n"
                f"    (ens (eq result (add (add (mul a {pow2}) b) {c1})))\n"
                f"    (ret i64)\n"
                f"    (body\n"
                f"      (let dead_tmp (add (mul a 3) {c2}))\n"
                f"      (let k (add {pow2 - 1} 1))\n"
                f"      (let scaled (add (mul a k) 0))\n"
                f"      (ret (add (add scaled (mul b 1)) {c1}))))"
            )
        elif kind == 1:
            # Local struct SRA + leaf inlining
            spec_lines.append(f"- Returns `result == a * {pow2} + b + 1`")
            spec_lines.append("")
            spec_lines.append("| a | b | returns |")
            spec_lines.append("| --- | --- | --- |")
            spec_lines.append(f"| 2 | 4 | {2 * pow2 + 4 + 1} |")
            spec_lines.append("")
            mod_lines.append(
                f"  (fn {fn_name} (params (val a i64) (val b i64)) (eff alloc)\n"
                f"    (req (and (ge a -1000) (le a 1000) (ge b -1000) (le b 1000)))\n"
                f"    (ens (eq result (add (add (mul a {pow2}) b) 1)))\n"
                f"    (ret i64)\n"
                f"    (body\n"
                f"      (let p (new Pair (mul a {pow2}) b))\n"
                f"      (set_field p y (call leaf_inc (get p y)))\n"
                f"      (ret (add (get p x) (get p y)))))"
            )
        else:
            # Constant switch folding + branch simplification
            spec_lines.append(f"- Returns `result >= {c1}`")
            spec_lines.append("")
            spec_lines.append("| a | b | returns |")
            spec_lines.append("| --- | --- | --- |")
            spec_lines.append(f"| 1 | 2 | {c1 + c2} |")
            spec_lines.append("")
            mod_lines.append(
                f"  (fn {fn_name} (params (val a i64) (val b i64)) (eff)\n"
                f"    (req (and (ge a -1000) (le a 1000) (ge b -1000) (le b 1000)))\n"
                f"    (ens (ge result {c1}))\n"
                f"    (ret i64)\n"
                f"    (body\n"
                f"      (let_mut base {c1})\n"
                f"      (switch (add 1 1) (case 2 (set base {c1 + c2})) (default (set base {c1})))\n"
                f"      (if (gt a 0) (then (ret base)) (else (ret {c1})))))"
            )
    mod_lines.append(")")
    return "\n".join(spec_lines) + "\n", "\n".join(mod_lines) + "\n"


def run_track_opt_tv(
    terrane_bin: pathlib.Path,
    repo_root: pathlib.Path,
    seed: int,
    count: int,
) -> dict:
    t0 = time.monotonic()
    curated_checked: list[str] = []
    for rel in CURATED_OPT_TV_SPECS:
        spec_p = repo_root / rel
        if not spec_p.exists():
            continue
        r = run_cmd(
            [str(terrane_bin), "verify", rel, "--validate-opt", "--no-cache", "--json"],
            cwd=repo_root,
            timeout=180,
        )
        rep = json.loads(r.stdout.decode("utf-8"))
        if not rep.get("passed"):
            raise AssertionError(f"ir_opt TV failed on {rel}: {rep}")
        curated_checked.append(rel)

    rng = random.Random(seed ^ 0x0B770002)
    spec_md, trn_src = _build_opt_tv_module(rng, count)
    with tempfile.TemporaryDirectory(prefix="trn_tcb_opttv_") as td:
        ws = pathlib.Path(td)
        pdir = ws / "opt_tv_fuzz"
        (pdir / ".trn").mkdir(parents=True)
        (pdir / "_plate.trn.v.md").write_text(
            "# opt_tv_fuzz\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Overflow: checked\n",
            encoding="utf-8",
        )
        spec_p = pdir / "alg.trn.v.md"
        spec_p.write_text(spec_md, encoding="utf-8")
        (pdir / ".trn" / "alg.trn").write_text(trn_src, encoding="utf-8")

        r = run_cmd(
            [
                str(terrane_bin),
                "verify",
                "opt_tv_fuzz/alg.trn.v.md",
                "--plates-dir",
                (repo_root / "plates").as_posix(),
                "--validate-opt",
                "--no-cache",
                "--json",
            ],
            cwd=ws,
            timeout=180,
        )
        rep = json.loads(r.stdout.decode("utf-8"))
        if not rep.get("passed"):
            raise AssertionError(f"randomized ir_opt TV failed [seed={seed}]: {rep}")

    return {
        "ok": True,
        "curated_specs": curated_checked,
        "generated_cases": count,
        "elapsed_s": round(time.monotonic() - t0, 2),
    }


PARSER_FUZZ_SPEC = """# parser_fuzz/main

Native untrusted-input crash/hang/OOM fuzz harness across 11 Terrane parser families.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc`)
- `ext/tls` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `cli/oci` (allow: `alloc, fs`)
- `tools/common` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 2048 KB

## Behavior

### `main(args: bytes) -> int`

Runs seeded adversarial mutation loops against HTTP/1.1, HTTP/2+HPACK, TLS/X.509, JSON, XML,
TOML, Protobuf, Deflate/Zlib/Gzip/Zstd, OCI Tar/Manifest, ELF/Mach-O/PE symbolizers, SQLite,
and the Terrane S-expr/VerifiedMark compiler front-end.

- Unchecked: `standalone native parser fuzz driver`
"""

PARSER_FUZZ_TRN = r"""(module parser_fuzz/main
  (use std/alloc/str_buf as sb)
  (use std/http/wire as h1)
  (use std/http/h2 as h2)
  (use std/http/hpack as hpk)
  (use std/crypto/x509 as x509)
  (use ext/tls/verify as tlsv)
  (use std/json/parser as jp)
  (use std/xml/doc as xml)
  (use std/toml/parser as toml)
  (use std/proto/wire as pb)
  (use std/compress/deflate as defl)
  (use std/compress/gzip as gz)
  (use std/compress/zstd as zstd)
  (use cli/oci/tar as otar)
  (use cli/oci/manifest as oman)
  (use cli/oci/ref_codec as oref)
  (use tools/common/symbolize as sym)
  (use ext/sqlite/db as sqldb)
  (use compiler/sexpr_lexer as lex)
  (use compiler/sexpr_parser as par)
  (use compiler/ir_checker as chk)
  (use compiler/spec_parser as sp)

  (fn rng_next (params (mut st buf)) (eff) (req (ge (len st) 1)) (ret i64)
    (body
      (let_mut x (load st 0))
      (set x (bxor x (shr_u x 12)))
      (set x (bxor x (shl x 25)))
      (set x (bxor x (shr_u x 27)))
      (store st 0 x)
      (ret (mul x 2685821657736338717))))

  (fn hex_nib (params (val c i64)) (eff) (ret i64)
    (body
      (if (and (ge c 48) (le c 57)) (then (ret (sub c 48))))
      (if (and (ge c 97) (le c 102)) (then (ret (add 10 (sub c 97)))))
      (if (and (ge c 65) (le c 70)) (then (ret (add 10 (sub c 65)))))
      (ret 0)))

  (fn from_hex (params (ref s bytes)) (eff alloc) (ret bytes)
    (body
      (let n (div (len s) 2))
      (let out (alloc_bytes n))
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
        (let hi (call hex_nib (load_u8 s (mul i 2))))
        (let lo (call hex_nib (load_u8 s (add (mul i 2) 1))))
        (store_u8 out i (bor (shl hi 4) lo))
        (set i (add i 1)))
      (ret out)))

  (fn seed_corpus (params (val fam i64) (val idx i64)) (eff alloc) (ret bytes)
    (body
      (let k (band idx 3))
      (if (eq fam 0) (then
        (if (eq k 0) (then (ret "GET /a?b=1 HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n4\r\ntest\r\n0\r\n\r\n")))
        (if (eq k 1) (then (ret "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 99999999999999\r\n\r\n")))
        (ret "PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n")))
      (if (eq fam 1) (then
        (if (eq k 0) (then (ret (call from_hex "0000080105000000018286418a0be25c0b"))))
        (ret (call from_hex "30820020020101040474657374"))))
      (if (eq fam 2) (then
        (if (eq k 0) (then (ret "-----BEGIN CERTIFICATE-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A\n-----END CERTIFICATE-----\n")))
        (ret (call from_hex "30820010300c0603550403130568656c6c6f"))))
      (if (eq fam 3) (then
        (if (eq k 0) (then (ret "{\"a\":[1,true,null,\"hi\\u0041\"],\"b\":-42}")))
        (ret "[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[0]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]")))
      (if (eq fam 4) (then
        (if (eq k 0) (then (ret "<?xml version=\"1.0\"?><root a=\"1\"><!--c--><![CDATA[x]]><b/></root>")))
        (ret "<a><b><c><d><e><f></f></e></d></c></b></a>")))
      (if (eq fam 5) (then
        (if (eq k 0) (then (ret "[sec]\nk = \"v\"\na = [1, 2, 3]\nb = true\n")))
        (ret "[[arr]]\nx = 0xdeadbeef\ny = '''multi'''\n")))
      (if (eq fam 6) (then
        (if (eq k 0) (then (ret (call from_hex "089601120774657374696e671a0308011002"))))
        (ret (call from_hex "0a040a0208011501020304190102030405060708"))))
      (if (eq fam 7) (then
        (if (eq k 0) (then (ret (call from_hex "1f8b080000000000000303000000000000000000"))))
        (if (eq k 1) (then (ret (call from_hex "789c030000000001"))))
        (ret (call from_hex "28b52ffd2000010000"))))
      (if (eq fam 8) (then
        (if (eq k 0) (then (ret "{\"schemaVersion\":2,\"layers\":[{\"digest\":\"sha256:0000\",\"size\":12}]}")))
        (ret (call from_hex "666f6f2f6261722e74787400303030303634340030303030303030003030303030303000"))))
      (if (eq fam 9) (then
        (if (eq k 0) (then (ret (call from_hex "7f454c4602010100000000000000000002003e00"))))
        (if (eq k 1) (then (ret (call from_hex "cffaedfe0c0000010000000002000000"))))
        (ret (call from_hex "4d5a90000300000004000000ffff0000"))))
      (if (eq fam 10) (then
        (if (eq k 0) (then (ret "(module a/b (fn f (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))")))
        (ret "# a/b\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `f(x: int) -> int`\n- Returns `result == x`\n")))
      (ret (call from_hex "53514c69746520666f726d617420330010000101004020200000000100000001"))))

  (fn mutate_bytes (params (ref base bytes) (mut st buf) (val iter i64)) (eff alloc) (req (ge (len st) 1)) (ret bytes)
    (body
      (let mode (band (call rng_next st) 3))
      (let bl (len base))
      (if (eq mode 0)
        (then
          ; Random length 0..256 completely synthetic bytes
          (let n (band (call rng_next st) 255))
          (let out (alloc_bytes n))
          (let_mut i 0)
          (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
            (store_u8 out i (band (call rng_next st) 255))
            (set i (add i 1)))
          (ret out)))
      (if (and (eq mode 1) (gt bl 0))
        (then
          ; Truncate seed at random offset
          (let n (rem (band (call rng_next st) 65535) bl))
          (ret (subslice_bytes base 0 n))))
      ; Copy seed and apply 1..8 random byte/bit flips (with optional extension)
      (let extra (select (eq mode 2) (band (call rng_next st) 63) 0))
      (let n (add bl extra))
      (let out (alloc_bytes n))
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i bl))) (decreases (sub bl i)) (lt i bl)
        (store_u8 out i (load_u8 base i))
        (set i (add i 1)))
      (let_mut j bl)
      (while (inv (and (ge j bl) (le j n))) (decreases (sub n j)) (lt j n)
        (store_u8 out j (band (call rng_next st) 255))
        (set j (add j 1)))
      (if (gt n 0)
        (then
          (let flips (add 1 (band (call rng_next st) 7)))
          (let_mut f 0)
          (while (inv (and (ge f 0) (le f flips))) (decreases (sub flips f)) (lt f flips)
            (let pos (rem (band (call rng_next st) 65535) n))
            (let mask (band (call rng_next st) 255))
            (store_u8 out pos (bxor (load_u8 out pos) mask))
            (set f (add f 1)))))
      (ret out)))

  (fn parse_i64_arg (params (ref s bytes) (val start i64) (val end i64) (val fallback i64)) (eff) (ret i64)
    (body
      (if (or (lt start 0) (ge start end) (gt end (len s))) (then (ret fallback)))
      (let_mut acc 0)
      (let_mut i start)
      (while (inv (and (ge i start) (le i end))) (decreases (sub end i)) (lt i end)
        (let c (load_u8 s i))
        (if (or (lt c 48) (gt c 57)) (then (ret fallback)))
        (set acc (add (mul acc 10) (sub c 48)))
        (set i (add i 1)))
      (ret acc)))

  (fn main (params (ref args bytes)) (eff alloc io fs) (ret i64)
    (body
      ; Args: "<iters>\0<seed>\0<tmpdir>"
      (let raw (host io.args))
      (let rn (len raw))
      (let_mut iters 64)
      (let_mut seed 20261227)
      (let_mut tmpdir "/tmp")
      (let_mut z1 -1)
      (let_mut z2 -1)
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i rn))) (decreases (sub rn i)) (lt i rn)
        (if (eq (load_u8 raw i) 0)
          (then
            (if (lt z1 0) (then (set z1 i))
              (elif (lt z2 0) (set z2 i)))))
        (set i (add i 1)))
      (if (gt z1 0)
        (then
          (set iters (call parse_i64_arg raw 0 z1 64))
          (if (gt z2 (add z1 1))
            (then
              (set seed (call parse_i64_arg raw (add z1 1) z2 20261227))
              (if (gt rn (add z2 1))
                (then (set tmpdir (subslice_bytes raw (add z2 1) (sub rn (add z2 1))))))))))
      (if (lt iters 1) (then (set iters 1)))
      (if (gt iters 10000) (then (set iters 10000)))
      (if (eq seed 0) (then (set seed 1)))

      (let st (alloc 1))
      (store st 0 seed)
      (let_mut sink 0)
      (let_mut k 0)
      (while (inv (and (ge k 0) (le k iters))) (decreases (sub iters k)) (lt k iters)
        (arena_scope
          ; 1. HTTP/1.1 wire + chunked decoder
          (let d0 (call mutate_bytes (call seed_corpus 0 k) st k))
          (let p0 (call h1::parse_request_head d0))
          (let cbuf (alloc 1))
          (let ch0 (call h1::decode_chunked_body d0 cbuf))
          (set sink (add sink (add (len p0) (len ch0))))

          ; 2. HTTP/2 frame + HPACK + Huffman
          (let d1 (call mutate_bytes (call seed_corpus 1 k) st k))
          (let hf (call h2::h2_parse_frame d1 0 16384))
          (let huf (call hpk::huffman_decode d1))
          (let tbl (call hpk::hpack_table_new 4096))
          (let hd (call hpk::hpack_decode tbl d1))
          (set sink (add sink (add (len (get huf data)) (add (len (get hd headers)) (get hf ftype)))))

          ; 3. X.509 + PEM + DER ECDSA + TLS cert chain verifier
          (let d2 (call mutate_bytes (call seed_corpus 2 k) st k))
          (let xc (call x509::x509_parse d2))
          (let pm (call x509::pem_decode_first d2 "CERTIFICATE"))
          (let ec (call x509::ecdsa_der_to_raw64 d2))
          (let vr (call tlsv::verify_cert_chain_detailed d2 d2 "example.com" "" 1700000000))
          (set sink (add sink (add (len pm) (add (len ec) (add (select (get xc ok) 1 0) (len (get vr err_msg)))))))

          ; 4. JSON
          (let d3 (call mutate_bytes (call seed_corpus 3 k) st k))
          (let jv (call jp::validate d3))
          (let js (call jp::skip_value d3 0 (len d3)))
          (let ji (call jp::get_i64_or d3 "a" 0))
          (set sink (add sink (add (select jv 1 0) (add js (band ji 15)))))

          ; 5. XML
          (let d4 (call mutate_bytes (call seed_corpus 4 k) st k))
          (let xv (call xml::xml_is_valid d4))
          (let xd (call xml::parse_xml d4))
          (set sink (add sink (add (select xv 1 0) (len xd))))

          ; 6. TOML
          (let d5 (call mutate_bytes (call seed_corpus 5 k) st k))
          (let td (call toml::toml_parse d5))
          (set sink (add sink (call toml::toml_key_count td)))

          ; 7. Protobuf wire
          (let d6 (call mutate_bytes (call seed_corpus 6 k) st k))
          (let pv (call pb::pb_validate d6 16))
          (let pf (call pb::pb_next_field d6 0))
          (let pvar (call pb::pb_decode_varint d6 0))
          (set sink (add sink (add (select pv 1 0) (add (get pf field_num) (band (get pvar value) 15)))))

          ; 8. Compression (Deflate, Zlib, Gzip, Zstd)
          (let d7 (call mutate_bytes (call seed_corpus 7 k) st k))
          (let r_def (call defl::deflate_decompress d7 8192))
          (let r_zlb (call defl::zlib_decompress d7 8192))
          (let r_gz (call gz::gzip_decompress d7 8192))
          (let r_zs (call zstd::zstd_decompress d7 8192))
          (set sink (add sink (add (len (get r_def data)) (add (len (get r_zlb data)) (add (len (get r_gz data)) (len (get r_zs data)))))))

          ; 9. OCI Tar + Manifest + Ref
          (let d8 (call mutate_bytes (call seed_corpus 8 k) st k))
          (let tv (call otar::validate_rel_path d8))
          (let tu (call otar::unpack_plate_tar d8))
          (let om (call oman::oci_parse_manifest d8 "repo/app" ""))
          (let ot (call oman::oci_parse_token_response d8))
          (let orf (call oref::parse_oci_ref d8))
          (set sink (add sink (add (select tv 1 0) (add (len tu) (add (len om) (add (len ot) (len orf)))))))

          ; 10. Binary symbolizers (ELF64, Mach-O 64, PE32+)
          (let d9 (call mutate_bytes (call seed_corpus 9 k) st k))
          (let sf (call sym::sym_detect_format d9))
          (let sl (call sym::sym_format_list d9 0 true))
          (let stc (call sym::sym_format_trace d9 "0x1000\nfoo+0x4\n" 0 false))
          (set sink (add sink (add sf (add (len sl) (len stc)))))

          ; 11a. Compiler front-end (S-expr lexer, parser, IR checker, VerifiedMark spec parser)
          (let d10 (call mutate_bytes (call seed_corpus 10 k) st k))
          (let toks (call lex::tokenize d10))
          (let ast (call par::parse_tokens toks))
          (let cr (call chk::check_module d10 ast))
          (let spr (call sp::parse_spec_md d10))
          (set sink (add sink (add (len toks) (add (len ast) (add (len cr) (len spr))))))

          ; 11b. SQLite corrupted DB resilience (every 4th iteration to keep disk I/O light)
          (if (eq (band k 3) 0)
            (then
              (let d11 (call mutate_bytes (call seed_corpus 11 k) st k))
              (let pb_name (call sb::str_buf_new 128))
              (do (call sb::str_buf_push_bytes pb_name tmpdir))
              (do (call sb::str_buf_push_bytes pb_name "/fuzz.db"))
              (let full_p (call sb::str_buf_finish pb_name))
              (let _w (host fs.write_bytes full_p d11))
              (let db (call sqldb::open_file_readonly tmpdir "fuzz.db"))
              (if (call sqldb::is_open db)
                (then
                  (let _q (call sqldb::exec db "SELECT name FROM sqlite_master;"))
                  (let _c (call sqldb::close db))
                  (set sink (add sink 1)))))))
        (set k (add k 1)))

      (let out (call sb::str_buf_new 128))
      (do (call sb::str_buf_push_bytes out "{\"ok\":true,\"iters\":"))
      (do (call sb::str_buf_push_i64 out iters))
      (do (call sb::str_buf_push_bytes out ",\"parsers\":12,\"checksum\":"))
      (do (call sb::str_buf_push_i64 out (band sink 2147483647)))
      (do (call sb::str_buf_push_bytes out "}\n"))
      (do (host io.write_bytes (call sb::str_buf_finish out)))
      (ret 0)))
)
"""


def run_track_parsers(
    terrane_bin: pathlib.Path,
    plates_dir: pathlib.Path,
    seed: int,
    iters: int,
) -> dict:
    t0 = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="trn_tcb_parsers_") as td:
        ws = pathlib.Path(td)
        pdir = ws / "parser_fuzz"
        (pdir / ".trn").mkdir(parents=True)
        (pdir / "_plate.trn.v.md").write_text(
            "# parser_fuzz\n\n## Permissions\n- Only: `alloc, io, fs`\n\n## Limits\n- Wasm size: <= 2048 KB\n",
            encoding="utf-8",
        )
        (pdir / "main.trn.v.md").write_text(PARSER_FUZZ_SPEC, encoding="utf-8")
        (pdir / ".trn" / "main.trn").write_text(PARSER_FUZZ_TRN, encoding="utf-8")
        sq_tmp = ws / "sq_tmp"
        sq_tmp.mkdir()
        tar_sandbox = ws / "tar_sandbox"
        tar_sandbox.mkdir()

        bin_path = ws / exe_name("parser_fuzz_bin")
        run_cmd(
            [
                str(terrane_bin),
                "build",
                "parser_fuzz",
                "--plates-dir",
                plates_dir.as_posix(),
                "--native",
                "--no-cache",
                "--no-verify",
                "-o",
                bin_path.name,
            ],
            cwd=ws,
            timeout=180,
        )
        r = run_cmd([str(bin_path), str(iters), str(seed), sq_tmp.as_posix()], cwd=tar_sandbox, timeout=180)
        res = json.loads(r.stdout.decode("utf-8").strip())
        if not res.get("ok"):
            raise AssertionError(f"parser fuzz binary reported failure: {res}")
        # Verify mutated tar archives never escaped tar_sandbox into parent ws.
        expected_ws = {"parser_fuzz", "sq_tmp", "tar_sandbox", bin_path.name}
        actual_ws = {p.name for p in ws.iterdir()}
        leaked = actual_ws - expected_ws
        if leaked:
            raise AssertionError(f"tar fuzzing escaped tar_sandbox: {sorted(leaked)}")
        res["elapsed_s"] = round(time.monotonic() - t0, 2)
        res["total_inputs"] = iters * int(res.get("parsers", 12))
        return res


def main() -> int:
    ap = argparse.ArgumentParser(description="Terrane Pre-1.0 TCB Fuzzing & Differential Oracle Harness")
    ap.add_argument("--bin", default=".terrane/bootstrap/bin/terrane", help="Path to terrane binary")
    ap.add_argument("--repo", default=".", help="Path to repository root")
    ap.add_argument("--seed", type=int, default=20261227, help="Deterministic PRNG seed")
    ap.add_argument("--quick", action="store_true", help="Fast PR smoke preset")
    ap.add_argument("--diff-cases", type=int, default=20, help="Wasm-vs-Native differential fuzz cases")
    ap.add_argument("--opt-tv-cases", type=int, default=12, help="Randomized ir_opt QF_BV TV cases")
    ap.add_argument("--parser-iters", type=int, default=512, help="Iterations per parser family")
    ap.add_argument("--tracks", default="diff,opt_tv,parsers", help="Comma-separated tracks to run")
    ap.add_argument("--json-out", default="", help="Optional path to write JSON summary")
    args = ap.parse_args()

    if args.quick:
        diff_cases = min(args.diff_cases, 6)
        opt_tv_cases = min(args.opt_tv_cases, 4)
        parser_iters = min(args.parser_iters, 64)
    else:
        diff_cases = args.diff_cases
        opt_tv_cases = args.opt_tv_cases
        parser_iters = args.parser_iters

    repo = pathlib.Path(args.repo).resolve()
    terrane_bin = pathlib.Path(args.bin)
    if not terrane_bin.is_absolute():
        terrane_bin = (repo / terrane_bin).resolve()
    plates_dir = repo / "plates"
    tracks = {t.strip() for t in args.tracks.split(",") if t.strip()}

    t0 = time.monotonic()
    report: dict = {
        "schema": "terrane-tcb-fuzz/1.0",
        "ok": True,
        "seed": args.seed,
        "quick": args.quick,
        "tracks": {},
    }

    if "diff" in tracks:
        print(f"==> [diff] Wasm vs. Native AOT ({diff_cases} cases) + 4-target determinism...", flush=True)
        res = run_track_diff(terrane_bin, plates_dir, args.seed, diff_cases)
        report["tracks"]["diff"] = res
        print(f"  [PASS] diff: {res['cases']} cases, 4/4 targets deterministic ({res['elapsed_s']}s)", flush=True)

    if "opt_tv" in tracks:
        print(f"==> [opt_tv] ir_opt QF_BV translation validation ({opt_tv_cases} generated + curated)...", flush=True)
        res = run_track_opt_tv(terrane_bin, repo, args.seed, opt_tv_cases)
        report["tracks"]["opt_tv"] = res
        print(
            f"  [PASS] opt_tv: {len(res['curated_specs'])} curated + {res['generated_cases']} generated ({res['elapsed_s']}s)",
            flush=True,
        )

    if "parsers" in tracks:
        print(f"==> [parsers] 12 untrusted-input parsers x {parser_iters} mutated inputs...", flush=True)
        res = run_track_parsers(terrane_bin, plates_dir, args.seed, parser_iters)
        report["tracks"]["parsers"] = res
        print(
            f"  [PASS] parsers: {res['total_inputs']} inputs, 0 crashes/hangs ({res['elapsed_s']}s)",
            flush=True,
        )

    report["elapsed_s"] = round(time.monotonic() - t0, 2)
    if args.json_out:
        pathlib.Path(args.json_out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"tcb-fuzz ok: all selected tracks passed in {report['elapsed_s']}s", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
