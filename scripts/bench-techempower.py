#!/usr/bin/env python3
"""Reproducible TechEmpower Framework Benchmarks runner for Terrane (`examples/tfb_bench`).

Builds `examples/tfb_bench` to a self-contained native binary, starts the multi-core
`SO_REUSEPORT` + `poll()` server, validates all 6 TFB endpoints + headers + XSS escaping,
runs the built-in multi-threaded HTTP/1.1 keep-alive/pipelining benchmark suite, and
verifies graceful `SIGTERM` shutdown (exit code 0).
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import platform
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
                assert "フレームワークのベンチマーク" in body
                assert "Additional fortune added at request time." in body
                assert body.index("Additional fortune") < body.index("Computers make") < body.index("フレームワーク")
            elif path == "/updates?queries=20":
                assert len(json.loads(body)) == 20


def main() -> int:
    ap = argparse.ArgumentParser(description="Run Terrane TechEmpower Framework Benchmarks")
    cpus = os.cpu_count() or 4
    ap.add_argument("--server-threads", type=int, default=max(2, min(16, cpus)))
    ap.add_argument("--client-threads", type=int, default=max(2, min(8, cpus)))
    ap.add_argument("--duration-ms", type=int, default=3000)
    ap.add_argument("--conns", type=int, default=128)
    ap.add_argument("--db-conns", type=int, default=64)
    ap.add_argument("--json-out", type=str, default="")
    args = ap.parse_args()

    terrane = find_terrane_bin()
    with tempfile.TemporaryDirectory(prefix="terrane-tfb-") as td:
        bin_path = pathlib.Path(td) / "tfb_bench"
        print(f"Building examples/tfb_bench with {terrane} ...")
        t_b0 = time.monotonic()
        subprocess.run(
            [str(terrane), "build", "examples/tfb_bench", "--native", "-o", str(bin_path)],
            cwd=str(ROOT),
            check=True,
        )
        print(f"Built {bin_path.name} ({bin_path.stat().st_size:,d} B) in {time.monotonic() - t_b0:.2f}s")

        srv = subprocess.Popen(
            [
                str(bin_path),
                "--host", "127.0.0.1",
                "--port", "0",
                "--threads", str(args.server_threads),
                "--max-conns", "64",
            ],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            banner = srv.stdout.readline().strip()
            if not banner.startswith("TFB_READY http://127.0.0.1:"):
                raise RuntimeError(f"unexpected server banner: {banner!r}")
            port = int(banner.split(":")[2].split()[0])
            base = f"http://127.0.0.1:{port}"
            verify_endpoints(base)
            print(f"All 6 TechEmpower endpoints verified on {base} (workers={args.server_threads})")
            print(f"Host: {platform.system()} {platform.machine()} ({cpus} logical CPUs)\n")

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
            print(f"{'Benchmark':<18} {'Req/sec':>12} {'Requests':>12} {'Errors':>7} {'p50':>6} {'p99':>6}")
            print("-" * 66)
            for label, path, conns, pipe in cases:
                r = subprocess.run(
                    [
                        str(bin_path), "--bench",
                        "--host", "127.0.0.1",
                        "--port", str(port),
                        "--path", path,
                        "--threads", str(args.client_threads),
                        "--conns", str(conns),
                        "--pipeline", str(pipe),
                        "--duration", str(args.duration_ms),
                    ],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                d = json.loads(r.stdout.strip())
                d["label"] = label
                results.append(d)
                print(
                    f"{label:<18} {d['req_per_sec']:>12,d} {d['requests']:>12,d} "
                    f"{d['errors']:>7d} {d['p50_ms']:>4d}ms {d['p99_ms']:>4d}ms"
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
                pathlib.Path(args.json_out).write_text(json.dumps(results, indent=2) + "\n")
        finally:
            if srv.poll() is None:
                srv.kill()
                srv.wait()
    return 0


if __name__ == "__main__":
    sys.exit(main())
