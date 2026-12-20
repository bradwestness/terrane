#!/usr/bin/env python3
"""Cross-platform Streaming Wasm-to-Native AOT benchmark suite.

Compares Terrane's pure-Terrane Wasm interpreter (`terrane run`) against the
direct streaming Wasm-to-Native AOT compiler (`terrane build --native`) across
integer, inline linear-memory, and hardware IEEE-754 f64 compute kernels.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def uleb(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if n:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def sleb(n: int) -> bytes:
    out = bytearray()
    while True:
        b = n & 0x7F
        n >>= 7
        if (n == 0 and (b & 0x40) == 0) or (n == -1 and (b & 0x40) != 0):
            out.append(b)
            return bytes(out)
        out.append(b | 0x80)


def vec(items: list[bytes]) -> bytes:
    return uleb(len(items)) + b"".join(items)


def sec(sid: int, payload: bytes) -> bytes:
    return bytes([sid]) + uleb(len(payload)) + payload


def wname(s: str) -> bytes:
    b = s.encode("utf-8")
    return uleb(len(b)) + b


def fn_body(locals_b: bytes, code_b: bytes) -> bytes:
    body = locals_b + code_b + b"\x0b"
    return uleb(len(body)) + body


def f64c(v: float) -> bytes:
    return b"\x44" + struct.pack("<d", v)


def build_bench_wasm() -> bytes:
    t_sec = sec(1, vec([b"\x60\x01\x7e\x01\x7e"]))  # (i64) -> i64
    f_sec = sec(3, vec([uleb(0), uleb(0), uleb(0), uleb(0)]))
    m_sec = sec(5, vec([b"\x01\x01\x04"]))
    e_sec = sec(
        7,
        vec([
            wname("spin_i64") + b"\x00" + uleb(0),
            wname("mem_scan_i32") + b"\x00" + uleb(1),
            wname("leibniz_f64") + b"\x00" + uleb(2),
            wname("mandelbrot_f64") + b"\x00" + uleb(3),
        ]),
    )

    # 0: spin_i64(n): sum_{i=1..n} i
    b_spin = fn_body(
        b"\x01\x01\x7e",
        b"\x02\x40\x03\x40"
        b"\x20\x00\x50\x0d\x01"
        b"\x20\x01\x20\x00\x7c\x21\x01"
        b"\x20\x00\x42\x01\x7d\x21\x00"
        b"\x0c\x00\x0b\x0b\x20\x01",
    )

    # 1: mem_scan_i32(rounds): repeats 16,384-element (64 KiB) i32.store + i32.load sum `rounds` times
    # locals: p0=rounds, l1=r, l2=i, l3=acc
    b_scan = fn_body(
        b"\x01\x03\x7e",
        b"\x03\x40"
        b"\x42\x00\x21\x02"
        b"\x03\x40"
        b"\x20\x02\xa7\x41\x02\x74"
        b"\x20\x02\xa7\x41\x03\x6c\x41\x01\x6a\x36\x02\x00"
        b"\x20\x02\x42\x01\x7c\x22\x02\x42" + sleb(16384) + b"\x53\x0d\x00\x0b"
        b"\x42\x00\x21\x02"
        b"\x03\x40"
        b"\x20\x03\x20\x02\xa7\x41\x02\x74\x28\x02\x00\xad\x7c\x21\x03"
        b"\x20\x02\x42\x01\x7c\x22\x02\x42" + sleb(16384) + b"\x53\x0d\x00\x0b"
        b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"
        b"\x20\x03",
    )

    # 2: leibniz_f64(n): 4 * sum_{k=0}^{n-1} ((-1)^k / (2k+1)) * 1e6 -> 3141592
    # locals: p0=n, l1=k, l2=acc(f64), l3=sign(f64)
    b_pi = fn_body(
        b"\x02\x01\x7e\x02\x7c",
        f64c(0.0) + b"\x21\x02"
        + f64c(1.0) + b"\x21\x03"
        + b"\x03\x40"
        + b"\x20\x02\x20\x03\x20\x01\x42\x01\x86\x42\x01\x7c\xb9\xa3\xa0\x21\x02"
        + b"\x20\x03\x9a\x21\x03"
        + b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"
        + b"\x20\x02" + f64c(4000000.0) + b"\xa2\xb0",
    )

    # 3: mandelbrot_f64(size): size x size grid in [-2..0.5] x [-1.25..1.25], max 100 iters, returns total iterations
    # locals: p0=size, l1=y, l2=x, l3=tot, l4=it, l5=zr, l6=zi, l7=cr, l8=ci, l9=zr2, l10=zi2
    b_mandel = fn_body(
        b"\x02\x04\x7e\x06\x7c",
        b"\x03\x40"  # loop y
        # ci = -1.25 + 2.5 * f64(y) / f64(size)
        + f64c(-1.25) + f64c(2.5) + b"\x20\x01\xb9\xa2\x20\x00\xb9\xa3\xa0\x21\x08"
        + b"\x42\x00\x21\x02"
        + b"\x03\x40"  # loop x
        # cr = -2.0 + 2.5 * f64(x) / f64(size)
        + f64c(-2.0) + f64c(2.5) + b"\x20\x02\xb9\xa2\x20\x00\xb9\xa3\xa0\x21\x07"
        + f64c(0.0) + b"\x21\x05" + f64c(0.0) + b"\x21\x06" + b"\x42\x00\x21\x04"
        + b"\x02\x40\x03\x40"  # block + inner escape loop
        + b"\x20\x05\x20\x05\xa2\x22\x09"  # zr2 = zr*zr
        + b"\x20\x06\x20\x06\xa2\x22\x0a"  # zi2 = zi*zi
        + b"\xa0" + f64c(4.0) + b"\x64\x0d\x01"  # if zr2 + zi2 > 4.0: break
        # zi = 2.0 * zr * zi + ci; zr = zr2 - zi2 + cr
        + f64c(2.0) + b"\x20\x05\xa2\x20\x06\xa2\x20\x08\xa0\x21\x06"
        + b"\x20\x09\x20\x0a\xa1\x20\x07\xa0\x21\x05"
        + b"\x20\x04\x42\x01\x7c\x22\x04\x42" + sleb(100) + b"\x53\x0d\x00\x0b\x0b"
        + b"\x20\x03\x20\x04\x7c\x21\x03"  # tot += it
        + b"\x20\x02\x42\x01\x7c\x22\x02\x20\x00\x53\x0d\x00\x0b"  # next x
        + b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"  # next y
        + b"\x20\x03",
    )

    return b"\x00asm\x01\x00\x00\x00" + t_sec + f_sec + m_sec + e_sec + sec(10, vec([b_spin, b_scan, b_pi, b_mandel]))


def time_cmd(cmd: list[str], runs: int = 3) -> tuple[dict, float]:
    best = float("inf")
    last_json = {}
    for _ in range(runs):
        t0 = time.perf_counter()
        p = subprocess.run(cmd, capture_output=True, check=True)
        dt = time.perf_counter() - t0
        last_json = json.loads(p.stdout.decode("utf-8"))
        if dt < best:
            best = dt
    return last_json, best


def main() -> None:
    ap = argparse.ArgumentParser(description="Benchmark Terrane Wasm interpreter vs Streaming Native AOT")
    ap.add_argument("--terrane", default=".terrane/bootstrap/bin/terrane", help="Path to terrane binary")
    ap.add_argument("--runs", type=int, default=3, help="Number of timed repetitions (min taken)")
    args = ap.parse_args()
    terrane = str(Path(args.terrane).resolve())
    exe_ext = ".exe" if os.name == "nt" else ""

    with tempfile.TemporaryDirectory(prefix="terrane_bench_") as td:
        out_dir = Path(td)
        wasm_path = out_dir / "bench.wasm"
        aot_bin = out_dir / f"bench_aot{exe_ext}"
        wasm_path.write_bytes(build_bench_wasm())

        t0 = time.perf_counter()
        subprocess.run([terrane, "build", str(wasm_path), "--native", "--no-cache", "-o", str(aot_bin)], check=True)
        compile_ms = (time.perf_counter() - t0) * 1000.0
        aot_size = aot_bin.stat().st_size

        print(f"Host: {platform.system()} {platform.machine()} | AOT compile: {compile_ms:.1f} ms | AOT binary: {aot_size:,} B")
        print()
        print("| Kernel | Work | AOT (ms) | Interp (scaled ms) | Speedup | Exact Result |")
        print("| --- | --- | ---: | ---: | ---: | ---: |")

        # (fn_name, aot_arg, interp_arg, scale_factor, label)
        cases = [
            ("spin_i64", 100_000_000, 1_000_000, 100.0, "100M i64 iters"),
            ("mem_scan_i32", 1000, 2, 500.0, "32.8M inline i32 mem ops"),
            ("leibniz_f64", 50_000_000, 50_000, 1000.0, "50M f64 div/add iters"),
            ("mandelbrot_f64", 512, 64, 64.0, "512x512 f64 Mandelbrot"),
        ]
        for fn, a_arg, i_arg, scale, label in cases:
            # Verify exact agreement on the smaller input first
            a_chk, _ = time_cmd([str(aot_bin), "--__aot_fn", fn, "--__aot_args", str(i_arg), "--__aot_json"], runs=1)
            i_res, i_dt = time_cmd(
                [terrane, "run", str(wasm_path), "--fn", fn, "--args", str(i_arg), "--fuel", "2000000000", "--json"],
                runs=1,
            )
            assert a_chk["ok"] and i_res["ok"] and a_chk["return"] == i_res["return"], (
                f"mismatch on {fn}({i_arg}): aot={a_chk} vs interp={i_res}"
            )
            a_res, a_dt = time_cmd([str(aot_bin), "--__aot_fn", fn, "--__aot_args", str(a_arg), "--__aot_json"], runs=args.runs)
            assert a_res["ok"], f"AOT failed on {fn}({a_arg}): {a_res}"
            aot_ms = a_dt * 1000.0
            interp_scaled_ms = i_dt * 1000.0 * scale
            speedup = interp_scaled_ms / max(aot_ms, 1e-6)
            print(f"| `{fn}` | {label} | {aot_ms:.1f} | {interp_scaled_ms:.0f} | **{speedup:.0f}x** | `{a_res['return']}` |")


if __name__ == "__main__":
    main()
