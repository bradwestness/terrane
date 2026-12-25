#!/usr/bin/env python3
"""Reproducible TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmark runner (`benchmarks/tfb_bench`).

Note: TechEmpower FrameworkBenchmarks was archived in March 2026, and the database endpoints here
query in-process, in-memory SQLite 3.55.0 over loopback rather than a separate networked DB server.

Features:
- Separate-core CPU pinning via `taskset -c` on Linux so the server and load generator run on
  disjoint logical CPUs by default (customizable via `--server-cpus` / `--client-cpus`, opt-out
  with `--no-pin`).
- External `wrk --latency` driver (with microsecond percentile parsing and Lua HTTP/1.1 pipelining
  script for `p=16`) when `wrk` is installed (`--driver auto|wrk|builtin`), with automatic fallback
  to Terrane's built-in `ext/bench/http` load generator (which reports microsecond `p50`/`p95`/`p99`
  latencies and counts all connect/EOF/protocol errors).
- Validates all 6 TFB-inspired endpoints, headers, XSS escaping, and graceful `SIGTERM` shutdown.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import platform
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import urllib.request


ROOT = pathlib.Path(__file__).resolve().parent.parent


def find_terrane_bin() -> pathlib.Path:
    for cand in [
        ROOT / ".terrane" / "bootstrap" / "bin" / "terrane",
        ROOT / ".terrane" / "bootstrap" / "bin" / "terrane.exe",
    ]:
        if cand.exists():
            return cand
    raise SystemExit("error: terrane native binary not found; run ./scripts/bootstrap-stage0.sh first")


def partition_cpu_sets(total_cpus: int, server_threads: int, client_threads: int) -> tuple[str, str]:
    """Return disjoint `(server_cpus, client_cpus)` taskset specs from `[0..total_cpus)`."""
    n = max(2, total_cpus)
    s_cnt = max(1, min(server_threads, n - 1))
    c_cnt = max(1, min(client_threads, n - s_cnt))
    s_spec = f"0-{s_cnt - 1}" if s_cnt > 1 else "0"
    c_start = s_cnt
    c_end = s_cnt + c_cnt - 1
    c_spec = f"{c_start}-{c_end}" if c_end > c_start else str(c_start)
    return s_spec, c_spec


def wrap_taskset(cmd: list[str], cpu_spec: str | None) -> list[str]:
    if cpu_spec and sys.platform.startswith("linux") and shutil.which("taskset"):
        return ["taskset", "-c", cpu_spec, *cmd]
    return cmd


def parse_duration_us(token: str) -> int:
    """Convert a `wrk` duration string (`142.30us`, `1.25ms`, `0.50s`) to integer microseconds."""
    m = re.match(r"^\s*([0-9]+(?:\.[0-9]+)?)\s*(us|µs|ms|s|m)\s*$", token)
    if not m:
        return 0
    val = float(m.group(1))
    unit = m.group(2)
    if unit in ("us", "µs"):
        return int(round(val))
    if unit == "ms":
        return int(round(val * 1000.0))
    if unit == "s":
        return int(round(val * 1_000_000.0))
    if unit == "m":
        return int(round(val * 60_000_000.0))
    return 0


def format_latency_us(us: int) -> str:
    if us >= 10_000:
        return f"{us / 1000.0:.2f}ms"
    if us >= 1_000:
        return f"{us / 1000.0:.2f}ms"
    return f"{us}us"


def parse_wrk_output(text: str, path: str, threads: int, conns: int, pipe: int, dur_ms: int) -> dict:
    """Parse `wrk --latency` stdout into the unified benchmark JSON result dict."""
    rps = 0
    requests = 0
    errors = 0
    p50_us = 0
    p90_us = 0
    p99_us = 0
    mean_us = 0

    m_rps = re.search(r"Requests/sec:\s*([0-9]+(?:\.[0-9]+)?)", text)
    if m_rps:
        rps = int(round(float(m_rps.group(1))))
    m_req = re.search(r"([0-9]+)\s+requests in\s+", text)
    if m_req:
        requests = int(m_req.group(1))
    m_lat = re.search(r"^\s*Latency\s+([0-9.]+(?:us|µs|ms|s|m))", text, re.M)
    if m_lat:
        mean_us = parse_duration_us(m_lat.group(1))
    m_p50 = re.search(r"^\s*50%\s+([0-9.]+(?:us|µs|ms|s|m))", text, re.M)
    if m_p50:
        p50_us = parse_duration_us(m_p50.group(1))
    m_p90 = re.search(r"^\s*90%\s+([0-9.]+(?:us|µs|ms|s|m))", text, re.M)
    if m_p90:
        p90_us = parse_duration_us(m_p90.group(1))
    m_p99 = re.search(r"^\s*99%\s+([0-9.]+(?:us|µs|ms|s|m))", text, re.M)
    if m_p99:
        p99_us = parse_duration_us(m_p99.group(1))

    m_sock = re.search(
        r"Socket errors:\s*connect\s*([0-9]+),\s*read\s*([0-9]+),\s*write\s*([0-9]+),\s*timeout\s*([0-9]+)",
        text,
    )
    if m_sock:
        errors += sum(int(m_sock.group(i)) for i in range(1, 5))
    m_non2 = re.search(r"Non-2xx or 3xx responses:\s*([0-9]+)", text)
    if m_non2:
        errors += int(m_non2.group(1))

    return {
        "driver": "wrk",
        "path": path,
        "threads": threads,
        "conns": conns,
        "pipeline": pipe,
        "elapsed_ms": dur_ms,
        "requests": requests,
        "errors": errors,
        "req_per_sec": rps,
        "p50_us": p50_us,
        "p90_us": p90_us,
        "p95_us": p90_us,
        "p99_us": p99_us,
        "mean_us": mean_us,
        "p50_ms": p50_us // 1000,
        "p99_ms": p99_us // 1000,
    }


def verify_endpoints(base: str) -> None:
    checks = [
        "/health",
        "/plaintext",
        "/json",
        "/db",
        "/queries?queries=20",
        "/queries?queries=foo",
        "/queries?queries=999",
        "/fortunes",
        "/updates?queries=20",
    ]
    for path in checks:
        with urllib.request.urlopen(base + path, timeout=5) as resp:
            body = resp.read().decode("utf-8")
            hdrs = dict(resp.headers)
            assert resp.status == 200, f"{path}: expected 200, got {resp.status}"
            assert hdrs.get("Server") == "Terrane", f"{path}: missing Server: Terrane"
            assert hdrs.get("Date", "").endswith(" GMT"), f"{path}: invalid Date header: {hdrs.get('Date')}"
            if path == "/plaintext":
                assert body == "Hello, World!" and hdrs.get("Content-Type") == "text/plain"
            elif path == "/json":
                assert json.loads(body) == {"message": "Hello, World!"}
            elif path == "/db":
                obj = json.loads(body)
                assert 1 <= obj["id"] <= 10000 and 1 <= obj["randomNumber"] <= 10000
            elif path == "/queries?queries=20":
                assert len(json.loads(body)) == 20
            elif path == "/queries?queries=foo":
                assert len(json.loads(body)) == 1
            elif path == "/queries?queries=999":
                assert len(json.loads(body)) == 500
            elif path == "/fortunes":
                assert "&lt;script&gt;alert(&quot;" in body
                assert "<script>" not in body
                assert "Tom Christiansen" in body
                assert "フレームワークのベンチマーク" in body
                assert "Additional fortune added at request time." in body
                assert body.index("Additional fortune") < body.index("Computers make") < body.index("フレームワーク")
            elif path == "/updates?queries=20":
                assert len(json.loads(body)) == 20


def run_single_case(
    *,
    driver: str,
    bin_path: pathlib.Path,
    td_path: pathlib.Path,
    port: int,
    path: str,
    client_threads: int,
    conns: int,
    pipe: int,
    duration_ms: int,
    client_cpus: str | None,
) -> dict:
    if driver == "wrk":
        dur_s = max(1, (duration_ms + 999) // 1000)
        cmd = [
            "wrk",
            "--latency",
            "-t", str(client_threads),
            "-c", str(conns),
            "-d", f"{dur_s}s",
        ]
        if pipe > 1:
            lua_path = td_path / f"pipe_{pipe}.lua"
            lua_path.write_text(
                f"init = function(args)\n"
                f"  local r = {{}}\n"
                f"  for i = 1, {pipe} do\n"
                f"    r[i] = wrk.format('GET', {json.dumps(path)})\n"
                f"  end\n"
                f"  req = table.concat(r)\n"
                f"end\n"
                f"request = function() return req end\n",
                encoding="utf-8",
            )
            cmd.extend(["-s", str(lua_path)])
        cmd.append(f"http://127.0.0.1:{port}{path}")
        r = subprocess.run(wrap_taskset(cmd, client_cpus), capture_output=True, text=True, check=True)
        return parse_wrk_output(r.stdout, path, client_threads, conns, pipe, dur_s * 1000)

    cmd = [
        str(bin_path), "--bench",
        "--host", "127.0.0.1",
        "--port", str(port),
        "--path", path,
        "--threads", str(client_threads),
        "--conns", str(conns),
        "--pipeline", str(pipe),
        "--duration", str(duration_ms),
    ]
    r = subprocess.run(wrap_taskset(cmd, client_cpus), capture_output=True, text=True, check=True)
    d = json.loads(r.stdout.strip())
    d["driver"] = "builtin"
    return d


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Run TFB-inspired HTTP/1.1 & embedded-SQLite loopback benchmarks (separate-core pinned)"
    )
    cpus = os.cpu_count() or 4
    default_srv = max(1, min(8, cpus // 2))
    default_cli = max(1, min(8, cpus - default_srv))
    ap.add_argument("--server-threads", type=int, default=default_srv)
    ap.add_argument("--client-threads", type=int, default=default_cli)
    ap.add_argument("--server-cpus", type=str, default="", help="Linux taskset CPU list for server (default: auto-partition)")
    ap.add_argument("--client-cpus", type=str, default="", help="Linux taskset CPU list for load generator (default: auto-partition)")
    ap.add_argument("--no-pin", action="store_true", help="Disable Linux taskset separate-core CPU pinning")
    ap.add_argument("--driver", choices=("auto", "wrk", "builtin"), default="auto", help="Load generator (default: wrk if installed, else builtin)")
    ap.add_argument("--uring", action="store_true", help="Enable Linux io_uring (PBUF ring + multishot recv + fixed files)")
    ap.add_argument("--max-conns", type=int, default=256)
    ap.add_argument("--duration-ms", type=int, default=3000)
    ap.add_argument("--conns", type=int, default=128)
    ap.add_argument("--db-conns", type=int, default=64)
    ap.add_argument("--json-out", type=str, default="")
    args = ap.parse_args()

    has_wrk = shutil.which("wrk") is not None
    if args.driver == "wrk" and not has_wrk:
        raise SystemExit("error: --driver wrk requested, but `wrk` is not installed in PATH")
    driver = "wrk" if (args.driver == "wrk" or (args.driver == "auto" and has_wrk)) else "builtin"

    auto_s, auto_c = partition_cpu_sets(cpus, args.server_threads, args.client_threads)
    can_pin = (not args.no_pin) and sys.platform.startswith("linux") and (shutil.which("taskset") is not None)
    server_cpus = (args.server_cpus or auto_s) if can_pin else None
    client_cpus = (args.client_cpus or auto_c) if can_pin else None

    terrane = find_terrane_bin()
    with tempfile.TemporaryDirectory(prefix="terrane-tfb-") as td:
        td_path = pathlib.Path(td)
        bin_path = td_path / "tfb_bench"
        print(f"Building benchmarks/tfb_bench with {terrane} ...")
        t_b0 = time.monotonic()
        subprocess.run(
            [str(terrane), "build", "benchmarks/tfb_bench", "--native", "-o", str(bin_path)],
            cwd=str(ROOT),
            check=True,
        )
        print(f"Built {bin_path.name} ({bin_path.stat().st_size:,d} B) in {time.monotonic() - t_b0:.2f}s")

        srv_cmd = [
            str(bin_path),
            "--host", "127.0.0.1",
            "--port", "0",
            "--threads", str(args.server_threads),
            "--max-conns", str(args.max_conns),
        ]
        if args.uring:
            srv_cmd.append("--uring")
        srv = subprocess.Popen(
            wrap_taskset(srv_cmd, server_cpus),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            assert srv.stdout is not None
            banner = srv.stdout.readline().strip()
            if not banner.startswith("TFB_READY http://127.0.0.1:"):
                raise RuntimeError(f"unexpected server banner: {banner!r}")
            port = int(banner.split(":")[2].split()[0])
            base = f"http://127.0.0.1:{port}"
            verify_endpoints(base)

            transport = "io_uring" if (args.uring and sys.platform.startswith("linux")) else (
                "epoll" if sys.platform.startswith("linux") else ("kqueue" if sys.platform == "darwin" else "WSAPoll")
            )
            pin_desc = f"server={server_cpus}, client={client_cpus}" if can_pin else "unpinned"
            print("TFB-inspired HTTP/1.1 & embedded-SQLite 3.55.0 loopback benchmark (TFB archived March 2026)")
            print(f"Host:      {platform.system()} {platform.machine()} ({cpus} logical CPUs)")
            print(f"Config:    transport={transport}, driver={driver}, workers={args.server_threads}, client_threads={args.client_threads}, cpus=({pin_desc})\n")

            cases = [
                ("Plaintext (p=16)", "/plaintext",          args.conns,    16),
                ("Plaintext (p=1)",  "/plaintext",          args.conns,     1),
                ("JSON (p=1)",       "/json",               args.conns,     1),
                ("Single DB",        "/db",                 args.db_conns,  1),
                ("20 Queries",       "/queries?queries=20", args.db_conns,  1),
                ("Fortunes (Pave)",  "/fortunes",           args.db_conns,  1),
                ("20 Updates",       "/updates?queries=20", args.db_conns,  1),
            ]
            results = []
            mid_col = "p90" if driver == "wrk" else "p95"
            print(f"{'Benchmark':<18} {'Req/sec':>12} {'Requests':>12} {'Errors':>7} {'p50':>9} {mid_col:>9} {'p99':>9}")
            print("-" * 82)
            for label, path, conns, pipe in cases:
                d = run_single_case(
                    driver=driver,
                    bin_path=bin_path,
                    td_path=td_path,
                    port=port,
                    path=path,
                    client_threads=args.client_threads,
                    conns=conns,
                    pipe=pipe,
                    duration_ms=args.duration_ms,
                    client_cpus=client_cpus,
                )
                d["label"] = label
                d["transport"] = transport
                d["server_cpus"] = server_cpus or ""
                d["client_cpus"] = client_cpus or ""
                d["methodology"] = "TFB-inspired, embedded SQLite 3.55.0, loopback (TFB archived March 2026)"
                results.append(d)
                p50_s = format_latency_us(int(d.get("p50_us", d.get("p50_ms", 0) * 1000)))
                pmid_s = format_latency_us(int(d.get("p90_us" if driver == "wrk" else "p95_us", 0)))
                p99_s = format_latency_us(int(d.get("p99_us", d.get("p99_ms", 0) * 1000)))
                print(
                    f"{label:<18} {d['req_per_sec']:>12,d} {d['requests']:>12,d} "
                    f"{d['errors']:>7d} {p50_s:>9} {pmid_s:>9} {p99_s:>9}"
                )
                if d["errors"] != 0:
                    raise RuntimeError(f"{label} reported {d['errors']} errors")

            t_sig = time.monotonic()
            srv.send_signal(signal.SIGTERM)
            rc = srv.wait(timeout=5)
            dt_ms = (time.monotonic() - t_sig) * 1000.0
            print(f"\nGraceful SIGTERM shutdown: exit={rc} in {dt_ms:.1f} ms")
            if rc != 0:
                raise RuntimeError(f"expected graceful exit 0, got {rc}")

            if args.json_out:
                payload = {
                    "methodology": "TFB-inspired, embedded SQLite 3.55.0, loopback (TFB archived March 2026)",
                    "host": {"system": platform.system(), "machine": platform.machine(), "cpus": cpus},
                    "config": {
                        "transport": transport,
                        "driver": driver,
                        "server_threads": args.server_threads,
                        "client_threads": args.client_threads,
                        "server_cpus": server_cpus or "",
                        "client_cpus": client_cpus or "",
                        "duration_ms": args.duration_ms,
                    },
                    "results": results,
                }
                pathlib.Path(args.json_out).write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
        finally:
            if srv.poll() is None:
                srv.kill()
                srv.wait()
    return 0


if __name__ == "__main__":
    sys.exit(main())
