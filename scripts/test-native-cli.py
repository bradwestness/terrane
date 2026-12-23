#!/usr/bin/env python3
"""Standalone CLI & MCP integration test suite for Terrane.

Runs directly against a directory containing the five capability-scoped native
binaries (`terrane`, `terrane-verify`, `terrane-build`, `terrane-net`,
`terrane-mcp`) with zero external compiler dependencies. Designed to execute on
Linux x86-64, Linux ARM64, macOS ARM64, and Windows x86-64.
"""

from __future__ import annotations

import argparse
import hashlib
import http.server
import json
import os
import platform
import re
import shutil
import socket
import socketserver
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import zipfile
from pathlib import Path

IS_WINDOWS = os.name == "nt"


def exe(name: str) -> str:
    return f"{name}.exe" if IS_WINDOWS else name


def host_triple() -> str:
    sys_name = platform.system().lower()
    mach = platform.machine().lower()
    if sys_name == "windows":
        return "x86_64-pc-windows-msvc"
    if sys_name == "darwin":
        return "aarch64-apple-darwin"
    if mach in ("aarch64", "arm64"):
        return "aarch64-unknown-linux-gnu"
    return "x86_64-unknown-linux-gnu"


def run_cmd(
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str] | None = None,
    input_data: bytes | None = None,
    expect_ok: bool = True,
    timeout: int = 120,
) -> subprocess.CompletedProcess[bytes]:
    res = subprocess.run(
        cmd,
        cwd=str(cwd),
        env=env,
        input=input_data,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        timeout=timeout,
        check=False,
    )
    if expect_ok and res.returncode != 0:
        raise AssertionError(
            f"command failed ({res.returncode}): {cmd}\n"
            f"stdout:\n{res.stdout.decode('utf-8', 'replace')}\n"
            f"stderr:\n{res.stderr.decode('utf-8', 'replace')}"
        )
    return res


def run_pty_unix(
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str] | None = None,
    input_data: bytes = b"",
    timeout: float = 15.0,
) -> tuple[int, bytes]:
    """Run a command attached to a real Unix pseudo-terminal (Linux & macOS)."""
    import pty
    import select
    import termios

    master_fd, slave_fd = pty.openpty()
    try:
        attrs = termios.tcgetattr(slave_fd)
        attrs[3] &= ~termios.ECHO
        termios.tcsetattr(slave_fd, termios.TCSANOW, attrs)
        proc = subprocess.Popen(
            cmd,
            cwd=str(cwd),
            env=env,
            stdin=slave_fd,
            stdout=slave_fd,
            stderr=slave_fd,
            close_fds=True,
        )
        os.close(slave_fd)
        slave_fd = -1
        if input_data:
            os.write(master_fd, input_data)
        chunks: list[bytes] = []
        deadline = time.monotonic() + timeout
        while True:
            rem = deadline - time.monotonic()
            if rem <= 0:
                proc.kill()
                raise TimeoutError(f"PTY command timed out: {cmd}")
            r, _, _ = select.select([master_fd], [], [], min(0.1, rem))
            if r:
                try:
                    chunk = os.read(master_fd, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                chunks.append(chunk)
            elif proc.poll() is not None:
                # Drain any remaining buffered bytes after child exit
                while select.select([master_fd], [], [], 0.02)[0]:
                    try:
                        chunk = os.read(master_fd, 4096)
                    except OSError:
                        break
                    if not chunk:
                        break
                    chunks.append(chunk)
                break
        rc = proc.wait(timeout=5)
        return rc, b"".join(chunks)
    finally:
        if slave_fd >= 0:
            os.close(slave_fd)
        os.close(master_fd)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class MockReleaseServer:
    """Minimal threaded HTTP/1.1 fixture server on 127.0.0.1:0."""

    def __init__(self, routes: dict[str, bytes]) -> None:
        self._routes = routes
        routes_ref = routes

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802
                payload = routes_ref.get(self.path)
                if payload is None:
                    self.send_response(404)
                    self.end_headers()
                    return
                self.send_response(200)
                self.send_header("Content-Length", str(len(payload)))
                self.send_header("Content-Type", "application/octet-stream")
                self.end_headers()
                self.wfile.write(payload)

            def log_message(self, format: str, *args: object) -> None:  # noqa: A002
                pass

        self._httpd = socketserver.TCPServer(("127.0.0.1", 0), Handler)
        self.port = self._httpd.server_address[1]
        self.base_url = f"http://127.0.0.1:{self.port}"
        self._thread = threading.Thread(target=self._httpd.serve_forever, daemon=True)
        self._thread.start()

    def close(self) -> None:
        self._httpd.shutdown()
        self._httpd.server_close()


class NativeCliSuite:
    def __init__(self, bin_dir: Path, repo_root: Path) -> None:
        self.bin_dir = bin_dir.resolve()
        self.repo_root = repo_root.resolve()
        self.terrane = str(self.bin_dir / exe("terrane"))
        self.build_bin = str(self.bin_dir / exe("terrane-build"))
        self.verify_bin = str(self.bin_dir / exe("terrane-verify"))
        for tool in ("terrane", "terrane-verify", "terrane-build", "terrane-net", "terrane-mcp"):
            p = self.bin_dir / exe(tool)
            if not p.is_file():
                raise FileNotFoundError(f"missing native tool binary: {p}")

    def test_version_help_and_errors(self) -> None:
        v = run_cmd([self.terrane, "--version"], cwd=self.repo_root)
        assert v.stdout.decode().startswith("terrane "), v.stdout
        h = run_cmd([self.terrane, "--help"], cwd=self.repo_root)
        assert b"Usage: terrane <COMMAND>" in h.stdout
        bad = run_cmd([self.terrane, "not-a-real-cmd"], cwd=self.repo_root, expect_ok=False)
        assert bad.returncode == 2, bad.returncode

    def test_init_and_verify_scaffold(self) -> None:
        with tempfile.TemporaryDirectory(prefix="terrane_init_") as td:
            root = Path(td)
            run_cmd([self.terrane, "init", "demo_app"], cwd=root)
            assert (root / "demo_app" / "_plate.trn.v.md").is_file()
            run_cmd([self.terrane, "init", "demo_lib", "--lib"], cwd=root)
            assert (root / "demo_lib" / "_plate.trn.v.md").is_file()
            run_cmd([self.terrane, "init", "demo_ws", "--workspace"], cwd=root)
            assert (root / "demo_ws" / "plates").is_dir()

    def test_std_list_graph_lex_parse_check_prove(self) -> None:
        std_j = json.loads(
            run_cmd([self.terrane, "std", "list", "--json"], cwd=self.repo_root).stdout
        )
        assert isinstance(std_j, (list, dict)) and std_j
        ins = run_cmd([self.terrane, "plate", "inspect", "std", "--json"], cwd=self.repo_root)
        assert b"std" in ins.stdout

        fmt_trn = "plates/std/core/.trn/fmt.trn"
        lex_j = json.loads(
            run_cmd([self.terrane, "lex", fmt_trn, "--json"], cwd=self.repo_root).stdout
        )
        assert lex_j["ok"] is True and lex_j["tokens"] > 0
        parse_j = json.loads(
            run_cmd([self.terrane, "parse", fmt_trn, "--json"], cwd=self.repo_root).stdout
        )
        assert parse_j["ok"] is True and parse_j["nodes"] > 0
        chk_j = json.loads(
            run_cmd([self.terrane, "check", fmt_trn, "--json"], cwd=self.repo_root).stdout
        )
        assert chk_j["ok"] is True and chk_j["errors"] == 0
        prv_j = json.loads(
            run_cmd([self.terrane, "prove", fmt_trn, "--json"], cwd=self.repo_root).stdout
        )
        assert prv_j["passed"] is True and prv_j["proved"] == prv_j["total"]
        gr_j = json.loads(
            run_cmd([self.terrane, "graph", fmt_trn, "--json"], cwd=self.repo_root).stdout
        )
        assert gr_j

    def test_lint_verify_report_03_and_plate_tests(self) -> None:
        lint_j = json.loads(
            run_cmd(
                [self.terrane, "lint", "plates", "--profile", "wasm", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert lint_j["ok"] is True and lint_j["checked"] >= 180 and lint_j["failed"] == 0
        lint_ex = json.loads(
            run_cmd(
                [self.terrane, "lint", "examples", "--profile", "wasm", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert lint_ex["ok"] is True and lint_ex["checked"] >= 15 and lint_ex["failed"] == 0

        gr_j = json.loads(
            run_cmd(
                [self.terrane, "verify", "examples/snippets/caesar_cipher.trn.v.md", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert gr_j["schema_version"] == "verifiedmark-report/0.5"
        assert gr_j["profile"] == "verifiedmark-wasm/0.5"
        assert gr_j["passed"] is True
        assert gr_j["summary"]["examples_checked"] >= 1
        assert gr_j["evidence"] and gr_j["evidence"][0]["eligible"] is True

        ring_j = json.loads(
            run_cmd(
                [self.terrane, "verify", "examples/snippets/ring_math.trn.v.md", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert ring_j["passed"] is True and ring_j["summary"]["examples_checked"] == 105

        clk_j = json.loads(
            run_cmd(
                [self.terrane, "verify", "plates/std/alloc/clock_cache.trn.v.md", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert clk_j["passed"] is True
        assert clk_j["extensions"]["wasm_bytes"] == 5922
        assert clk_j["summary"]["examples_checked"] == 24

        run_cmd([self.terrane, "verify", "plates/std/core"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "plates/std/cli"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "plates/std/io"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "examples/snippets"], cwd=self.repo_root)
        run_cmd([self.terrane, "plate", "verify", "greeter"], cwd=self.repo_root)

        tst_j = json.loads(
            run_cmd([self.terrane, "test", "plates", "--json"], cwd=self.repo_root).stdout
        )
        assert tst_j["passed"] is True and tst_j["specs_passed"] == tst_j["specs_run"]
        assert tst_j["specs_run"] >= 30
        tst_ex = json.loads(
            run_cmd([self.terrane, "test", "examples", "--json"], cwd=self.repo_root).stdout
        )
        assert tst_ex["passed"] is True and tst_ex["specs_passed"] == tst_ex["specs_run"]
        assert tst_ex["specs_run"] >= 1

    def _write_routes_bindings_fixture(self, ws: Path) -> Path:
        """Creates a compact self-contained ## Routes + ## Bindings Plate fixture inside ws."""
        for sub in ("core", "alloc", "json", "http", "db", "cli", "io", "time"):
            dst = ws / "plates" / "std" / sub
            if not dst.exists():
                shutil.copytree(self.repo_root / "plates" / "std" / sub, dst)
        shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
        cli_http = ws / "plates" / "cli" / "http"
        if not cli_http.exists():
            shutil.copytree(self.repo_root / "plates" / "cli" / "http", cli_http)
            shutil.copy2(self.repo_root / "plates" / "cli" / "_plate.trn.v.md", ws / "plates" / "cli" / "_plate.trn.v.md")

        pay = ws / "plates" / "payments"
        (pay / ".trn").mkdir(parents=True, exist_ok=True)
        (pay / "_plate.trn.v.md").write_text(
            "# payments\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Overflow: checked\n",
            encoding="utf-8",
        )
        (pay / "gateway.trn.v.md").write_text(
            "# payments/gateway\n\n## Interface\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n",
            encoding="utf-8",
        )
        (pay / "stub_gateway.trn.v.md").write_text(
            "# payments/stub_gateway\n\n## Implements\n- `payments/gateway`\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `charge(cents: int) -> bool`\n",
            encoding="utf-8",
        )
        (pay / ".trn" / "stub_gateway.trn").write_text(
            "(module payments/stub_gateway (fn charge (params (val cents i64)) (eff alloc) (ret bool) (body (ret (and (gt cents 0) (le cents 1000000))))))\n",
            encoding="utf-8",
        )

        api = ws / "plates" / "orders_api"
        (api / ".trn").mkdir(parents=True, exist_ok=True)
        (api / "_plate.trn.v.md").write_text(
            "# orders_api\n\n## Permissions\n- Only: `alloc, db`\n\n## Bindings\n- `payments/gateway` = `payments/stub_gateway`\n\n## Limits\n- Overflow: checked\n",
            encoding="utf-8",
        )
        (api / "api.trn.v.md").write_text(
            "# orders_api/api\n\n## Dependencies\n- `std/http` (allow: `alloc`)\n- `std/db` (allow: `alloc, db`)\n- `payments/gateway` (allow: `alloc`)\n\n"
            "## Routes\n- `GET /health` -> `health`\n- `POST /orders` -> `create_order`\n- `GET /orders/:id` -> `get_order`\n- `DELETE /orders/:id` -> `delete_order`\n\n"
            "## Behavior\n\n"
            "### `health() -> bytes`\n\n#### Scenario: health ok\n- When `health()`\n- Then `status == 200`\n- Then `returns contains '\"status\":\"ok\"'`\n\n"
            "### `create_order(body: bytes) -> bytes`\n- Unchecked: `integration test fixture`\n\n### `get_order(id: bytes) -> bytes`\n- Unchecked: `integration test fixture`\n\n### `delete_order(id: bytes) -> bytes`\n- Unchecked: `integration test fixture`\n",
            encoding="utf-8",
        )
        (api / ".trn" / "api.trn").write_text(
            "(module orders_api/api\n"
            "  (use std/http/server as hs)\n"
            "  (use std/db/store as db)\n"
            "  (use payments/gateway as gw)\n"
            "  (fn health (params) (eff alloc) (ret bytes) (body (ret (call hs::response 200 \"application/json\" \"{\\\"status\\\":\\\"ok\\\"}\"))))\n"
            "  (fn create_order (params (ref body bytes)) (eff alloc db) (ret bytes) (body\n"
            "    (if (not (call gw::charge 2500)) (then (ret (call hs::response 402 \"application/json\" \"{\\\"error\\\":\\\"declined\\\"}\"))))\n"
            "    (let _p (call db::put \"ord-9\" body))\n"
            "    (ret (call hs::response 201 \"application/json\" body))))\n"
            "  (fn get_order (params (ref id bytes)) (eff alloc db) (ret bytes) (body\n"
            "    (if (not (call db::has id)) (then (ret (call hs::response 404 \"application/json\" \"{\\\"error\\\":\\\"missing\\\"}\"))))\n"
            "    (ret (call hs::response 200 \"application/json\" (call db::get id)))))\n"
            "  (fn delete_order (params (ref id bytes)) (eff alloc db) (ret bytes) (body\n"
            "    (let _d (call db::delete id))\n"
            "    (ret (call hs::response 204 \"\" \"\")))))\n",
            encoding="utf-8",
        )
        return api

    def test_wit_openapi_doc_and_components(self) -> None:
        wit = run_cmd(
            [self.terrane, "wit", "examples/snippets/ring_math.trn.v.md"],
            cwd=self.repo_root,
        )
        assert b"world ring-math" in wit.stdout

        with tempfile.TemporaryDirectory(prefix="terrane_artifacts_") as td:
            out_dir = Path(td)
            self._write_routes_bindings_fixture(out_dir)
            oa_path = out_dir / "openapi.json"
            run_cmd(
                [self.terrane, "openapi", "plates/orders_api", "-o", str(oa_path)],
                cwd=out_dir,
            )
            oa = json.loads(oa_path.read_text(encoding="utf-8"))
            assert oa["openapi"] == "3.1.0" and oa["paths"]

            doc_dir = out_dir / "docs"
            run_cmd(
                [self.terrane, "doc", "examples/greeter", "-o", str(doc_dir)],
                cwd=self.repo_root,
            )
            assert (doc_dir / "index.html").is_file()

            g_comp = out_dir / "greeter.comp.wasm"
            f_comp = out_dir / "fmt.comp.wasm"
            c_comp = out_dir / "composed.comp.wasm"
            run_cmd(
                [self.terrane, "build", "examples/greeter", "--component", "-o", str(g_comp)],
                cwd=self.repo_root,
            )
            run_cmd(
                [
                    self.terrane,
                    "emit",
                    "plates/std/core/.trn/fmt.trn",
                    "--component",
                    "-o",
                    str(f_comp),
                ],
                cwd=self.repo_root,
            )
            run_cmd(
                [
                    self.terrane,
                    "plate",
                    "compose",
                    str(g_comp),
                    "--dep",
                    f"fmt={f_comp}",
                    "--out",
                    str(c_comp),
                ],
                cwd=self.repo_root,
            )
            assert c_comp.read_bytes().startswith(b"\x00asm\x0d\x00\x01\x00")

            g1 = run_cmd([self.terrane, "run", "examples/greeter"], cwd=self.repo_root, input_data=b"")
            assert g1.stdout.decode() == "Hello, Terrane!\n"
            g1_in = run_cmd([self.terrane, "run", "examples/greeter"], cwd=self.repo_root, input_data=b"  Ada  \r\n")
            assert g1_in.stdout.decode() == "Hello, Ada!\n"
            g2 = run_cmd([self.terrane, "run", "examples/greeter", "--", "World"], cwd=self.repo_root)
            assert g2.stdout.decode().strip() == "Hello, World!"

            # Standalone single-file native CLI executable built from INSIDE examples/greeter/!
            greeter_dir = self.repo_root / "examples" / "greeter"
            run_cmd([self.terrane, "verify", "."], cwd=greeter_dir)
            g_bin = out_dir / exe("greeter_cli")
            run_cmd([self.terrane, "build", ".", "--native", "--no-cache", "-o", str(g_bin)], cwd=greeter_dir)
            r_def = run_cmd([str(g_bin)], cwd=out_dir, input_data=b"")
            assert r_def.stdout.decode() == "Hello, Terrane!\n"
            r_prompt = run_cmd([str(g_bin)], cwd=out_dir, input_data=b"Brad\n")
            assert r_prompt.stdout.decode() == "Hello, Brad!\n"
            r_prompt_flags = run_cmd([str(g_bin), "--greeting", "Howdy", "--loud"], cwd=out_dir, input_data=b"  Grace \r\n")
            assert r_prompt_flags.stdout.decode() == "HOWDY, GRACE!\n"
            r_ver = run_cmd([str(g_bin), "--version"], cwd=out_dir)
            assert r_ver.stdout.decode().strip() == "greeter 0.1.0"
            r_help = run_cmd([str(g_bin), "--help"], cwd=out_dir)
            assert b"Usage: greeter" in r_help.stdout
            r_rich = run_cmd([str(g_bin), "--greeting", "Howdy", "--loud", "-n", "2", "Alice"], cwd=out_dir)
            assert r_rich.stdout.decode().splitlines() == ["HOWDY, ALICE!", "HOWDY, ALICE!"]
            r_dd = run_cmd([str(g_bin), "--", "-Alice"], cwd=out_dir)
            assert r_dd.stdout.decode().strip() == "Hello, -Alice!"
            r_bad = run_cmd([str(g_bin), "--bogus"], cwd=out_dir, expect_ok=False)
            assert r_bad.returncode == 2 and b"unknown option '--bogus'" in r_bad.stderr
            assert b"\x1b[" not in r_bad.stderr and b"\x1b[" not in r_rich.stdout

            # Multi-line sequential `io.read_line` + `io.is_tty` native test (LF, CRLF, EOF, no over-buffering).
            rl_src = out_dir / "read_lines.trn"
            rl_src.write_text(
                "(module read_lines\n"
                "  (fn main (params (ref args bytes)) (eff io) (ret i64) (body\n"
                "    (let a (host io.read_line))\n"
                "    (let b (host io.read_line))\n"
                "    (let c (host io.read_line))\n"
                "    (let d (host io.read_line))\n"
                "    (do (host io.write_bytes \"1:\") (host io.write_bytes a) (host io.write_bytes \"|\"))\n"
                "    (do (host io.write_bytes \"2:\") (host io.write_bytes b) (host io.write_bytes \"|\"))\n"
                "    (do (host io.write_bytes \"3:\") (host io.write_bytes c) (host io.write_bytes \"|\"))\n"
                "    (do (host io.write_bytes \"4:\") (host io.write_bytes d) (host io.write_bytes \"|\"))\n"
                "    (do (host io.write_bytes \"tty:\"))\n"
                "    (do (host io.write_i64 (select (host io.is_tty 0) 1 0)))\n"
                "    (do (host io.write_i64 (select (host io.is_tty 1) 1 0)))\n"
                "    (do (host io.write_i64 (select (host io.is_tty 2) 1 0)))\n"
                "    (do (host io.write_i64 (select (host io.is_tty -1) 1 0)))\n"
                "    (do (host io.write_i64 (select (host io.is_tty 99) 1 0)))\n"
                "    (do (host io.write_bytes \"\\n\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            rl_bin = out_dir / exe("read_lines")
            run_cmd([self.terrane, "emit", str(rl_src), "--native", "--no-cache", "-o", str(rl_bin)], cwd=out_dir)
            r_rl = run_cmd([str(rl_bin)], cwd=out_dir, input_data=b"first line\r\n\nthird")
            assert r_rl.stdout.decode() == "1:first line|2:|3:third|4:|tty:00000\n", f"bad read_line: {r_rl.stdout!r}"

            # Environment variable lookup (`io.env_get`) + `NO_COLOR` / `CLICOLOR_FORCE` precedence on all 4 OSes!
            env_base = {k: v for k, v in os.environ.items() if k not in ("NO_COLOR", "CLICOLOR_FORCE", "TERM")}
            r_cf1 = run_cmd([str(g_bin), "Color"], cwd=out_dir, env={**env_base, "CLICOLOR_FORCE": "1"})
            assert r_cf1.stdout == b"\x1b[32mHello, Color!\x1b[0m\n", f"CLICOLOR_FORCE=1 failed: {r_cf1.stdout!r}"
            r_cf0 = run_cmd([str(g_bin), "Plain"], cwd=out_dir, env={**env_base, "CLICOLOR_FORCE": "0"})
            assert r_cf0.stdout == b"Hello, Plain!\n", f"CLICOLOR_FORCE=0 should stay plain: {r_cf0.stdout!r}"
            r_nc = run_cmd([str(g_bin), "NoColor"], cwd=out_dir, env={**env_base, "NO_COLOR": "1", "CLICOLOR_FORCE": "1"})
            assert r_nc.stdout == b"Hello, NoColor!\n", f"NO_COLOR should override CLICOLOR_FORCE: {r_nc.stdout!r}"

            env_src = out_dir / "env_probe.trn"
            env_src.write_text(
                "(module env_probe\n"
                "  (fn main (params (ref args bytes)) (eff io) (ret i64) (body\n"
                "    (do (host io.write_bytes \"v:\") (host io.write_bytes (host io.env_get \"TERRANE_TEST_ENV\")))\n"
                "    (do (host io.write_bytes \"|u:\") (host io.write_bytes (host io.env_get \"TERRANE_UNSET_XYZ\")))\n"
                "    (do (host io.write_bytes \"|e:\") (host io.write_bytes (host io.env_get \"\")))\n"
                "    (do (host io.write_bytes \"|q:\") (host io.write_bytes (host io.env_get \"A=B\")))\n"
                "    (do (host io.write_bytes \"\\n\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            env_bin = out_dir / exe("env_probe")
            run_cmd([self.terrane, "emit", str(env_src), "--native", "--no-cache", "-o", str(env_bin)], cwd=out_dir)
            r_ep = run_cmd([str(env_bin)], cwd=out_dir, env={**env_base, "TERRANE_TEST_ENV": "hello_world"})
            assert r_ep.stdout.decode() == "v:hello_world|u:|e:|q:\n", f"bad env_probe: {r_ep.stdout!r}"

            # Real PTY test on Linux & macOS: verify `io.is_tty` == true and `std/io/term` banner, prompt, confirm, & ANSI styling!
            if sys.platform != "win32":
                rc_p, out_p = run_pty_unix([str(g_bin)], cwd=out_dir, env=env_base, input_data=b"PtyUser\n\n")
                assert rc_p == 0, f"PTY greeter failed ({rc_p}): {out_p!r}"
                assert b"\x1b[2mgreeter interactive mode (TTY detected)\x1b[0m" in out_p, f"missing dim TTY banner: {out_p!r}"
                assert b"\x1b[36mWhat is your name? [Terrane]: \x1b[0m" in out_p, f"missing cyan PTY prompt: {out_p!r}"
                assert b"\x1b[36mShout it loud?\x1b[0m\x1b[2m [y/N]: \x1b[0m" in out_p, f"missing confirm PTY prompt: {out_p!r}"
                assert b"\x1b[32mHello, PtyUser!\x1b[0m" in out_p, f"missing green PTY greeting: {out_p!r}"
                rc_pl, out_pl = run_pty_unix([str(g_bin)], cwd=out_dir, env=env_base, input_data=b"PtyLoud\ny\n")
                assert rc_pl == 0 and b"\x1b[1mHELLO, PTYLOUD!\x1b[0m" in out_pl, f"missing bold loud PTY greeting ({rc_pl}): {out_pl!r}"
                rc_pnc, out_pnc = run_pty_unix([str(g_bin)], cwd=out_dir, env={**env_base, "NO_COLOR": "1"}, input_data=b"PlainPty\n\n")
                assert rc_pnc == 0 and b"Hello, PlainPty!" in out_pnc and b"\x1b[" not in out_pnc, f"NO_COLOR in PTY failed ({rc_pnc}): {out_pnc!r}"
                rc_pd, out_pd = run_pty_unix([str(g_bin), "DumbPty"], cwd=out_dir, env={**env_base, "TERM": "dumb"})
                assert rc_pd == 0 and b"Hello, DumbPty!" in out_pd and b"\x1b[" not in out_pd, f"TERM=dumb in PTY failed ({rc_pd}): {out_pd!r}"
                rc_e, out_e = run_pty_unix([str(g_bin), "--bogus"], cwd=out_dir, env=env_base)
                assert rc_e == 2 and b"\x1b[31merror: unknown option '\x1b[0m" in out_e, f"missing red PTY stderr: {out_e!r}"
                # Also verify `is_tty(0/1/2)=1` and `is_tty(-1/99)=0` on a live PTY!
                tty_src = out_dir / "tty_probe.trn"
                tty_src.write_text(
                    "(module tty_probe\n"
                    "  (fn main (params (ref args bytes)) (eff io) (ret i64) (body\n"
                    "    (do (host io.write_i64 (select (host io.is_tty 0) 1 0)))\n"
                    "    (do (host io.write_i64 (select (host io.is_tty 1) 1 0)))\n"
                    "    (do (host io.write_i64 (select (host io.is_tty 2) 1 0)))\n"
                    "    (do (host io.write_i64 (select (host io.is_tty -1) 1 0)))\n"
                    "    (do (host io.write_i64 (select (host io.is_tty 99) 1 0)))\n"
                    "    (do (host io.write_bytes \"\\n\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )
                tty_bin = out_dir / exe("tty_probe")
                run_cmd([self.terrane, "emit", str(tty_src), "--native", "--no-cache", "-o", str(tty_bin)], cwd=out_dir)
                rc_t, out_t = run_pty_unix([str(tty_bin)], cwd=out_dir)
                assert rc_t == 0 and b"11100" in out_t, f"unexpected PTY tty_probe ({rc_t}): {out_t!r}"

    def test_trno_and_proof_incremental_cache(self) -> None:
        with tempfile.TemporaryDirectory(prefix="terrane_cache_") as td:
            ws = Path(td)
            (ws / "plates/math/.trn").mkdir(parents=True)
            (ws / "plates/app/.trn").mkdir(parents=True)
            (ws / "plates/math/_plate.trn.v.md").write_text(
                "# math\n\n## Permissions\n- Only: `pure`\n", encoding="utf-8"
            )
            (ws / "plates/math/calc.trn.v.md").write_text(
                "# math/calc\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n### `magic(x: int) -> int`\n\n- Given `0 <= x <= 1000`\n- Returns `result >= 32`\n",
                encoding="utf-8",
            )
            (ws / "plates/math/.trn/calc.trn").write_text(
                "(module math/calc\n"
                "  (fn magic (params (val x i64)) (eff) (req (and (ge x 0) (le x 1000)))"
                " (ens (ge result 32)) (ret i64) (body (ret (add x 32)))))\n",
                encoding="utf-8",
            )
            (ws / "plates/app/_plate.trn.v.md").write_text(
                "# app\n\n## Permissions\n- Only: `io`\n\n## Entrypoint\n- `app/main::main`\n",
                encoding="utf-8",
            )
            (ws / "plates/app/main.trn.v.md").write_text(
                "# app/main\n\n## Permissions\n- Only: `io`\n\n## Dependencies\n- `math` (allow: `pure`)\n\n"
                "## Behavior\n\n### `main() -> int`\n\n- Returns `result == 0`\n",
                encoding="utf-8",
            )
            (ws / "plates/app/.trn/main.trn").write_text(
                '(module app/main\n  (fn main (params) (eff io) (ens (eq result 0)) (ret i64)\n'
                '    (body (do (host io.write_i64 (call math/calc::magic 10)) (host io.write_bytes "\\n")) (ret 0))))\n',
                encoding="utf-8",
            )

            out1 = ws / exe("app1")
            out2 = ws / exe("app2")
            out3 = ws / exe("app3")
            j1 = json.loads(
                run_cmd(
                    [self.terrane, "build", "plates/app", "--native", "-o", str(out1), "--json"],
                    cwd=ws,
                ).stdout
            )
            assert j1["cached"] is False
            assert run_cmd([str(out1)], cwd=ws).stdout.strip() == b"42"
            mods = list((ws / ".terrane/cache/trno").glob("*.trno"))
            arts = list((ws / ".terrane/cache/artifacts").glob("*.trno"))
            assert len(mods) == 1 and len(arts) == 1

            j2 = json.loads(
                run_cmd(
                    [self.terrane, "build", "plates/app", "--native", "-o", str(out2), "--json"],
                    cwd=ws,
                ).stdout
            )
            assert j2["cached"] is True
            assert out1.read_bytes() == out2.read_bytes()

            # Corrupt both caches -> must fail closed and recompile identically.
            mods[0].write_bytes(b"BAD_TRNO")
            arts[0].write_bytes(b"BAD_ART")
            j3 = json.loads(
                run_cmd(
                    [self.terrane, "build", "plates/app", "--native", "-o", str(out3), "--json"],
                    cwd=ws,
                ).stdout
            )
            assert j3["cached"] is False
            assert out1.read_bytes() == out3.read_bytes()

            # Proof cache check (Unix): failing sibling `z3` must never run on warm verify.
            if not IS_WINDOWS:
                tdir = ws / "vbin"
                tdir.mkdir()
                lv = tdir / "terrane-verify"
                shutil.copy2(self.verify_bin, lv)
                run_cmd([str(lv), "verify", "plates/math/calc.trn.v.md"], cwd=ws)
                assert list((ws / ".terrane/cache/proofs").glob("*.ok"))
                fake_z3 = tdir / "z3"
                fake_z3.write_text("#!/bin/sh\nexit 99\n", encoding="utf-8")
                fake_z3.chmod(0o755)
                run_cmd([str(lv), "verify", "plates/math/calc.trn.v.md"], cwd=ws)
                nc = run_cmd(
                    [str(lv), "verify", "plates/math/calc.trn.v.md", "--no-cache"],
                    cwd=ws,
                    expect_ok=False,
                )
                assert nc.returncode != 0

    def test_bootstrap_wasm_seeds(self) -> None:
        run_cmd([self.terrane, "bootstrap", "--check"], cwd=self.repo_root)

    def test_mcp_all_9_tools(self) -> None:
        sample_mod = (
            "(module demo\n"
            "  (fn inc (params (val x i64)) (eff) (req (and (ge x 0) (le x 100)))"
            " (ens (eq result (add x 1))) (ret i64) (body (ret (add x 1)))))\n"
        )
        reqs = [
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}},
            },
            {"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}},
            {
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {"name": "terrane_std_catalog", "arguments": {}},
            },
            {
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {"name": "terrane_graph_put", "arguments": {"source": sample_mod}},
            },
            {
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": {"name": "terrane_check", "arguments": {}},
            },
            {
                "jsonrpc": "2.0",
                "id": 6,
                "method": "tools/call",
                "params": {"name": "terrane_prove", "arguments": {}},
            },
            {
                "jsonrpc": "2.0",
                "id": 7,
                "method": "tools/call",
                "params": {"name": "terrane_verify_file", "arguments": {"spec_path": "examples/snippets/ring_math.trn.v.md"}},
            },
        ]
        payload = ("\n".join(json.dumps(r) for r in reqs) + "\n").encode("utf-8")
        res = run_cmd([self.terrane, "mcp"], cwd=self.repo_root, input_data=payload)
        lines = [ln for ln in res.stdout.decode("utf-8").splitlines() if ln.strip()]
        by_id = {json.loads(ln)["id"]: json.loads(ln) for ln in lines}
        tools = [t["name"] for t in by_id[2]["result"]["tools"]]
        assert len(tools) == 9, tools
        for expected in (
            "terrane_graph_put",
            "terrane_graph_snapshot",
            "terrane_check",
            "terrane_prove",
            "terrane_prove_fn",
            "terrane_verify_spec",
            "terrane_verify_file",
            "terrane_run",
            "terrane_std_catalog",
        ):
            assert expected in tools, f"missing MCP tool {expected}: {tools}"
        for rid in (3, 4, 5, 6, 7):
            assert not by_id[rid]["result"].get("isError", False), by_id[rid]

    def test_upgrade_check_and_rollback(self) -> None:
        chk = json.loads(
            run_cmd([self.terrane, "upgrade", "--check", "--json"], cwd=self.repo_root).stdout
        )
        assert chk["ok"] is True and chk["current_version"]

        triple = host_triple()
        with tempfile.TemporaryDirectory(prefix="terrane_upg_") as td:
            root = Path(td)
            home = root / "terrane_home"
            v06 = home / "toolchains" / "0.6.0" / "bin"
            shim_dir = home / "bin"
            v06.mkdir(parents=True)
            shim_dir.mkdir(parents=True)
            tool_names = ("terrane", "terrane-verify", "terrane-build", "terrane-net", "terrane-mcp")
            for t in tool_names:
                shutil.copy2(self.bin_dir / exe(t), v06 / exe(t))
            shutil.copy2(self.bin_dir / exe("terrane"), shim_dir / exe("terrane"))
            (home / "current").write_text("0.6.0\n", encoding="utf-8")

            # Package the 5 binaries into a mock 0.7.0 archive for the host target.
            if IS_WINDOWS:
                arch_name = f"terrane-native-{triple}.zip"
                arch_path = root / arch_name
                with zipfile.ZipFile(arch_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                    for t in tool_names:
                        zf.write(v06 / exe(t), arcname=exe(t))
            else:
                arch_name = f"terrane-native-{triple}.tar.gz"
                arch_path = root / arch_name
                with tarfile.open(arch_path, "w:gz") as tf:
                    for t in tool_names:
                        tf.add(v06 / exe(t), arcname=exe(t))

            arch_bytes = arch_path.read_bytes()
            sums = f"{sha256_bytes(arch_bytes)}  {arch_name}\n".encode("utf-8")
            srv = MockReleaseServer({
                f"/v0.7.0/{arch_name}": arch_bytes,
                "/v0.7.0/SHA256SUMS.txt": sums,
            })
            try:
                shim = str(shim_dir / exe("terrane"))
                run_cmd(
                    [shim, "upgrade", "--version", "0.7.0", "--source", srv.base_url],
                    cwd=root,
                )
                assert (home / "current").read_text(encoding="utf-8").strip() == "0.7.0"
                assert (home / "previous").read_text(encoding="utf-8").strip() == "0.6.0"
                run_cmd([shim, "upgrade", "--rollback"], cwd=root)
                assert (home / "current").read_text(encoding="utf-8").strip() == "0.6.0"

                # Verify bootstrap-stage0 script rejects tampered Stage-0 SHA-256 lockfiles.
                bad_lock = root / "bad.lock"
                bad_lock.write_text(
                    "STAGE0_VERSION=0.7.0\n"
                    "STAGE0_REPO=bradwestness/terrane\n"
                    f"SHA256_{triple.replace('-', '_')}={'0' * 64}\n",
                    encoding="utf-8",
                )
                env = dict(os.environ)
                env["TERRANE_RELEASE_URL"] = f"{srv.base_url}/v0.7.0"
                if IS_WINDOWS:
                    bad_boot = run_cmd(
                        [
                            "pwsh",
                            "-NoProfile",
                            "-File",
                            str(self.repo_root / "scripts/bootstrap-stage0.ps1"),
                            "-LockFile",
                            str(bad_lock),
                            "-OutDir",
                            str(root / "bad_boot"),
                        ],
                        cwd=self.repo_root,
                        env=env,
                        expect_ok=False,
                    )
                else:
                    bad_boot = run_cmd(
                        [
                            "bash",
                            str(self.repo_root / "scripts/bootstrap-stage0.sh"),
                            "--lock-file",
                            str(bad_lock),
                            "--out-dir",
                            str(root / "bad_boot"),
                        ],
                        cwd=self.repo_root,
                        env=env,
                        expect_ok=False,
                    )
                assert bad_boot.returncode != 0, "tampered Stage-0 SHA-256 must fail closed"
            finally:
                srv.close()

    def test_affected_plates_planner(self) -> None:
        py = sys.executable
        docs = json.loads(
            run_cmd(
                [py, "scripts/affected-plates.py", "--event", "pull_request", "--changed-file", "README.md", "--json"],
                cwd=self.repo_root,
            ).stdout
        )
        assert docs["scope"] == "docs" and docs["run_ci"] is False
        leaf = json.loads(
            run_cmd(
                [
                    py,
                    "scripts/affected-plates.py",
                    "--event",
                    "pull_request",
                    "--changed-file",
                    "examples/snippets/ring_math.trn.v.md",
                    "--json",
                ],
                cwd=self.repo_root,
            ).stdout
        )
        assert leaf["scope"] == "plate-leaf" and leaf["run_cross_platform"] is False

    def test_batched_z3_and_witness(self) -> None:
        with tempfile.TemporaryDirectory(prefix="terrane_batch_z3_") as td:
            ws = Path(td)
            (ws / ".trn").mkdir()
            (ws / "_plate.trn.v.md").write_text(
                "# batch_demo\n\n## Permissions\n- Only: `pure`\n", encoding="utf-8"
            )
            (ws / "mixed.trn.v.md").write_text(
                "# batch_demo/mixed\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `ok1(x: int) -> int`\n- Given `0 <= x <= 100`\n- Returns `result >= 1`\n\n"
                "### `ok2(x: int) -> int`\n- Given `0 <= x <= 100`\n- Returns `result >= 2`\n\n"
                "### `bad_mid(x: int) -> int`\n- Given `0 <= x <= 100`\n- Returns `result > 50`\n\n"
                "### `ok3(x: int) -> int`\n- Given `0 <= x <= 100`\n- Returns `result >= 3`\n",
                encoding="utf-8",
            )
            (ws / ".trn/mixed.trn").write_text(
                "(module batch_demo/mixed\n"
                "  (fn ok1 (params (val x i64)) (eff) (req (and (ge x 0) (le x 100))) (ens (ge result 1)) (ret i64) (body (ret (add x 1))))\n"
                "  (fn ok2 (params (val x i64)) (eff) (req (and (ge x 0) (le x 100))) (ens (ge result 2)) (ret i64) (body (ret (add x 2))))\n"
                "  (fn bad_mid (params (val x i64)) (eff) (req (and (ge x 0) (le x 100))) (ens (gt result 50)) (ret i64) (body (ret x)))\n"
                "  (fn ok3 (params (val x i64)) (eff) (req (and (ge x 0) (le x 100))) (ens (ge result 3)) (ret i64) (body (ret (add x 3)))))\n",
                encoding="utf-8",
            )
            # Verify with full absolute path (exercises Windows '\' companion resolution & JSON escaping).
            res = run_cmd(
                [self.terrane, "verify", str(ws / "mixed.trn.v.md"), "--no-cache", "--json"],
                cwd=ws,
                expect_ok=False,
            )
            assert res.returncode != 0
            rep = json.loads(res.stdout)
            assert rep["passed"] is False and rep["stage"] == "proof"
            assert rep["extensions"]["obligations_total"] >= 4
            assert rep["summary"]["proofs_proved"] == rep["extensions"]["obligations_total"] - 1
            diags = rep.get("diagnostics", [])
            assert diags and diags[0].get("witness"), f"expected counterexample witness in {rep}"

            # Multi-batch single-spec parallel Z3 proving (>=140 proofs = 5+ batches).
            big = json.loads(
                run_cmd(
                    [self.terrane, "verify", "plates/std/core/parse.trn.v.md", "-j", "4", "--no-cache", "--json"],
                    cwd=self.repo_root,
                ).stdout
            )
            assert big["passed"] is True and big["summary"]["proofs_proved"] >= 140

            # Syntax error diagnostics: `terrane parse` fails cleanly and `terrane build` preserves fragment parse error.
            bad_trn = ws / "bad_syntax.trn"
            bad_trn.write_text("(module bad/syn (fn f (params) (ret i64) (body (ret 1)))))\n", encoding="utf-8")
            p_err = run_cmd([self.terrane, "parse", str(bad_trn), "--json"], cwd=ws, expect_ok=False)
            assert p_err.returncode != 0
            pj = json.loads(p_err.stdout)
            assert pj["ok"] is False and pj["status"] != 0

            bad_plate = ws / "plates/badfrag/.trn/main"
            bad_plate.mkdir(parents=True)
            (ws / "plates/badfrag/_plate.trn.v.md").write_text(
                "# badfrag\n\n## Permissions\n- Only: `pure`\n\n## Entrypoint\n- `badfrag/main::main`\n",
                encoding="utf-8",
            )
            (ws / "plates/badfrag/main.trn.v.md").write_text(
                "# badfrag/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_plate / "00_bad.trn").write_text(
                "(module badfrag/main (fn main (params) (eff) (ret i64) (body (ret 0)))))\n",
                encoding="utf-8",
            )
            b_err = run_cmd(
                [self.terrane, "build", "plates/badfrag", "--native", "-o", str(ws / exe("badfrag"))],
                cwd=ws,
                expect_ok=False,
            )
            assert b_err.returncode != 0
            assert b"does not exist" not in b_err.stderr, f"masked resolver error: {b_err.stderr!r}"
            assert (b"parse" in b_err.stderr.lower() or b"syntax" in b_err.stderr.lower()), f"expected fragment parse/syntax error in {b_err.stderr!r}"

    def test_parallel_spawn_and_verify(self) -> None:
        with tempfile.TemporaryDirectory(prefix="terrane_par_") as td:
            ws = Path(td)
            exe_lit = self.terrane.replace("\\", "\\\\").replace('"', '\\"')
            src = ws / "spawn_par.trn"
            out_bin = ws / exe("spawn_par")
            src.write_text(
                "(module test/spawn_par\n"
                "  (fn main (params) (eff alloc io fs) (ret i64)\n"
                "    (body\n"
                f'      (let p1 (host fs.spawn_args "{exe_lit}" "--version"))\n'
                f'      (let p2 (host fs.spawn_args "{exe_lit}" "--version"))\n'
                f'      (let p3 (host fs.spawn_args "{exe_lit}" "--version"))\n'
                f'      (let p4 (host fs.spawn_args "{exe_lit}" "--version"))\n'
                "      (if (or (le p1 0) (le p2 0) (le p3 0) (le p4 0)) (then (ret 1)))\n"
                "      (let e1 (host fs.wait_pid p1))\n"
                "      (let e2 (host fs.wait_pid p2))\n"
                "      (let e3 (host fs.wait_pid p3))\n"
                "      (let e4 (host fs.wait_pid p4))\n"
                "      (if (and (eq e1 0) (eq e2 0) (eq e3 0) (eq e4 0)) (then (ret 0)))\n"
                "      (ret 2))))\n",
                encoding="utf-8",
            )
            run_cmd(
                [self.terrane, "emit", str(src), "--native", "--no-cache", "-o", str(out_bin)],
                cwd=ws,
            )
            run_cmd([str(out_bin)], cwd=ws)

            v_ser = json.loads(
                run_cmd(
                    [self.terrane, "verify", "plates/std/core", "-j", "1", "--json"],
                    cwd=self.repo_root,
                ).stdout
            )
            v_par = json.loads(
                run_cmd(
                    [self.terrane, "verify", "plates/std/core", "-j", "4", "--json"],
                    cwd=self.repo_root,
                ).stdout
            )
            assert v_ser["passed"] is True and v_par["passed"] is True
            assert v_ser["summary"] == v_par["summary"]

    def test_wasm_runtime_and_wasi(self) -> None:
        def uleb(n: int) -> bytes:
            out = bytearray()
            while True:
                b = n & 0x7F
                n >>= 7
                if n:
                    out.append(b | 0x80)
                else:
                    out.append(b)
                    break
            return bytes(out)

        def sleb(n: int) -> bytes:
            out = bytearray()
            while True:
                b = n & 0x7F
                n >>= 7
                if (n == 0 and (b & 0x40) == 0) or (n == -1 and (b & 0x40) != 0):
                    out.append(b)
                    break
                out.append(b | 0x80)
            return bytes(out)

        def sec(sid: int, payload: bytes) -> bytes:
            return bytes([sid]) + uleb(len(payload)) + payload

        def vec(items: list[bytes]) -> bytes:
            return uleb(len(items)) + b"".join(items)

        def wname(s: str) -> bytes:
            b = s.encode("utf-8")
            return uleb(len(b)) + b

        def fn_body(locals_vec: bytes, code: bytes) -> bytes:
            b = locals_vec + code + b"\x0b"
            return uleb(len(b)) + b

        with tempfile.TemporaryDirectory(prefix="terrane_wasm_rt_") as td:
            out_dir = Path(td)
            # 1. Terrane-emitted Plate `.wasm` (`examples/greeter`) running via pure-Terrane Wasm runtime.
            greeter_wasm = out_dir / "greeter.wasm"
            run_cmd([self.terrane, "build", "examples/greeter", "-o", str(greeter_wasm)], cwd=self.repo_root)
            gr1 = run_cmd([self.terrane, "run", str(greeter_wasm)], cwd=self.repo_root, input_data=b"")
            assert gr1.stdout == b"Hello, Terrane!\n"
            gr1_in = run_cmd([self.terrane, "run", str(greeter_wasm)], cwd=self.repo_root, input_data=b"WasmUser\r\n")
            assert gr1_in.stdout == b"Hello, WasmUser!\n"
            gr2 = run_cmd([self.terrane, "run", str(greeter_wasm), "--", "Wasm"], cwd=self.repo_root)
            assert gr2.stdout == b"Hello, Wasm!\n"

            # 2. Terrane-emitted pure `.wasm` export invocation (`--fn`, `--args`, `--json`).
            ring_wasm = out_dir / "ring_math.wasm"
            run_cmd(
                [self.terrane, "emit", "examples/snippets/.trn/ring_math.trn", "-o", str(ring_wasm)],
                cwd=self.repo_root,
            )
            rm = json.loads(
                run_cmd(
                    [self.terrane, "run", str(ring_wasm), "--fn", "clamp_add", "--args", "7,8,10", "--json"],
                    cwd=self.repo_root,
                ).stdout
            )
            assert rm["ok"] is True and rm["return"] == 10 and rm["fuel_used"] > 0

            # 3. Polyglot WASI Preview 1 + call_indirect + br_table + memory.grow/fill/copy + fuel trap.
            t_sec = sec(
                1,
                vec([
                    b"\x60\x04\x7f\x7f\x7f\x7f\x01\x7f",
                    b"\x60\x02\x7f\x7f\x01\x7f",
                    b"\x60\x01\x7f\x00",
                    b"\x60\x00\x00",
                    b"\x60\x02\x7e\x7e\x01\x7e",
                    b"\x60\x03\x7e\x7e\x7e\x01\x7e",
                    b"\x60\x01\x7e\x01\x7e",
                ]),
            )
            imp_sec = sec(
                2,
                vec([
                    wname("wasi_snapshot_preview1") + wname("fd_write") + b"\x00" + uleb(0),
                    wname("wasi_snapshot_preview1") + wname("args_sizes_get") + b"\x00" + uleb(1),
                    wname("wasi_snapshot_preview1") + wname("args_get") + b"\x00" + uleb(1),
                    wname("wasi_snapshot_preview1") + wname("proc_exit") + b"\x00" + uleb(2),
                ]),
            )
            fn_sec = sec(3, vec([uleb(3), uleb(4), uleb(4), uleb(5), uleb(6), uleb(6), uleb(6)]))
            tbl_sec = sec(4, vec([b"\x70\x00\x02"]))
            mem_sec = sec(5, vec([b"\x01\x01\x08"]))
            exp_sec = sec(
                7,
                vec([
                    wname("memory") + b"\x02" + uleb(0),
                    wname("_start") + b"\x00" + uleb(4),
                    wname("indirect_calc") + b"\x00" + uleb(7),
                    wname("spin") + b"\x00" + uleb(8),
                    wname("br_table_test") + b"\x00" + uleb(9),
                    wname("mem_ops_test") + b"\x00" + uleb(10),
                ]),
            )
            elem_sec = sec(9, vec([b"\x00\x41\x00\x0b" + vec([uleb(5), uleb(6)])]))
            b_start = fn_body(
                b"\x01\x03\x7f",
                b"\x41" + sleb(0x200) + b"\x41" + sleb(0x100) + b"\x36\x02\x00"
                + b"\x41" + sleb(0x204) + b"\x41" + sleb(5) + b"\x36\x02\x00"
                + b"\x41\x01\x41" + sleb(0x200) + b"\x41\x01\x41" + sleb(0x210) + b"\x10\x00\x1a"
                + b"\x41" + sleb(0x300) + b"\x41" + sleb(0x304) + b"\x10\x01\x1a"
                + b"\x41" + sleb(0x400) + b"\x41" + sleb(0x500) + b"\x10\x02\x1a"
                + b"\x41" + sleb(0x300) + b"\x28\x02\x00\x21\x02"
                + b"\x20\x02\x41\x02\x4e\x04\x40"
                + b"\x41" + sleb(0x404) + b"\x28\x02\x00\x21\x00"
                + b"\x41\x00\x21\x01"
                + b"\x02\x40\x03\x40"
                + b"\x20\x00\x20\x01\x6a\x2d\x00\x00\x45\x0d\x01"
                + b"\x20\x01\x41\x01\x6a\x21\x01\x0c\x00"
                + b"\x0b\x0b"
                + b"\x41" + sleb(0x200) + b"\x20\x00\x36\x02\x00"
                + b"\x41" + sleb(0x204) + b"\x20\x01\x36\x02\x00"
                + b"\x41\x01\x41" + sleb(0x200) + b"\x41\x01\x41" + sleb(0x210) + b"\x10\x00\x1a"
                + b"\x0b"
                + b"\x41" + sleb(42) + b"\x41\x00\x20\x02\x41\x03\x46\x1b\x10\x03",
            )
            b_add = fn_body(b"\x00", b"\x20\x00\x20\x01\x7c")
            b_mul = fn_body(b"\x00", b"\x20\x00\x20\x01\x7e")
            b_ind = fn_body(b"\x00", b"\x20\x01\x20\x02\x20\x00\xa7\x11" + uleb(4) + uleb(0))
            b_spin = fn_body(
                b"\x01\x01\x7e",
                b"\x02\x40\x03\x40\x20\x00\x50\x0d\x01\x20\x01\x20\x00\x7c\x21\x01\x20\x00\x42\x01\x7d\x21\x00\x0c\x00\x0b\x0b\x20\x01",
            )
            b_brt = fn_body(
                b"\x00",
                b"\x02\x40\x02\x40\x02\x40\x20\x00\xa7\x0e\x02\x00\x01\x02\x0b\x42"
                + sleb(100) + b"\x0f\x0b\x42" + sleb(200) + b"\x0f\x0b\x42" + sleb(300),
            )
            b_mem = fn_body(
                b"\x00",
                b"\x20\x00\xa7\x40\x00\x1a"
                + b"\x41" + sleb(0x1000) + b"\x41" + sleb(42) + b"\x41\x10\xfc\x0b\x00"
                + b"\x41" + sleb(0x1008) + b"\x41" + sleb(0x1000) + b"\x41\x10\xfc\x0a\x00\x00"
                + b"\x3f\x00\xad\x42" + sleb(1000) + b"\x7e"
                + b"\x41" + sleb(0x1017) + b"\x31\x00\x00\x7c",
            )
            code_sec = sec(10, vec([b_start, b_add, b_mul, b_ind, b_spin, b_brt, b_mem]))
            data_sec = sec(11, vec([b"\x00\x41" + sleb(0x100) + b"\x0b" + uleb(5) + b"WASI:"]))
            poly_wasm = out_dir / "poly_wasi.wasm"
            poly_wasm.write_bytes(
                b"\x00asm\x01\x00\x00\x00" + t_sec + imp_sec + fn_sec + tbl_sec + mem_sec + exp_sec + elem_sec + code_sec + data_sec
            )

            w1 = run_cmd([self.terrane, "run", str(poly_wasm), "--", "hello"], cwd=out_dir)
            assert w1.stdout == b"WASI:hello"
            w2 = run_cmd([self.terrane, "run", str(poly_wasm), "--", "alpha", "beta"], cwd=out_dir, expect_ok=False)
            assert w2.returncode == 42 and w2.stdout == b"WASI:alpha"

            ci0 = json.loads(run_cmd([self.terrane, "run", str(poly_wasm), "--fn", "indirect_calc", "--args", "0,19,23", "--json"], cwd=out_dir).stdout)
            ci1 = json.loads(run_cmd([self.terrane, "run", str(poly_wasm), "--fn", "indirect_calc", "--args", "1,6,7", "--json"], cwd=out_dir).stdout)
            assert ci0["return"] == 42 and ci1["return"] == 42

            for x, expected in [(0, 100), (1, 200), (99, 300)]:
                br = json.loads(run_cmd([self.terrane, "run", str(poly_wasm), "--fn", "br_table_test", "--args", str(x), "--json"], cwd=out_dir).stdout)
                assert br["return"] == expected

            mm = json.loads(run_cmd([self.terrane, "run", str(poly_wasm), "--fn", "mem_ops_test", "--args", "2", "--json"], cwd=out_dir).stdout)
            assert mm["return"] == 3042 and mm["memory_pages"] == 3

            sp_ok = json.loads(run_cmd([self.terrane, "run", str(poly_wasm), "--fn", "spin", "--args", "100", "--json"], cwd=out_dir).stdout)
            assert sp_ok["return"] == 5050
            sp_trap = run_cmd(
                [self.terrane, "run", str(poly_wasm), "--fn", "spin", "--args", "10000", "--fuel", "50", "--json"],
                cwd=out_dir,
                expect_ok=False,
            )
            assert sp_trap.returncode != 0
            dj = json.loads(sp_trap.stdout)
            assert dj["ok"] is False and "fuel" in dj["error"]

    def test_verify_diagnostics_and_prove_fn(self) -> None:
        with tempfile.TemporaryDirectory(prefix="terrane_diag_") as td:
            ws = Path(td)
            # 1. `terrane prove --fn` filtering, `first_failure`, missing fn, and clean stderr.
            p = ws / "p.trn"
            p.write_text(
                "(module p\n"
                "  (fn ok_fn (params (val x i64)) (eff) (req (and (ge x 0) (le x 10))) (ens (ge result 1)) (ret i64)\n"
                "    (body (ret (add x 1))))\n"
                "  (fn bad_fn (params (val x i64)) (eff) (req (ge x 0)) (ens (gt result 100)) (ret i64)\n"
                "    (body (ret x))))\n",
                encoding="utf-8",
            )
            r_ok = run_cmd([self.terrane, "prove", str(p), "--fn", "ok_fn", "--no-cache"], cwd=ws)
            assert b"prove ok: 1/1 proved" in r_ok.stdout

            r_bad = run_cmd([self.terrane, "prove", str(p), "--fn", "bad_fn", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_bad.returncode != 0 and r_bad.stdout == b"" and b"bad_fn|" in r_bad.stderr

            r_bad_j = json.loads(
                run_cmd(
                    [self.terrane, "prove", str(p), "--fn", "bad_fn", "--no-cache", "--json"],
                    cwd=ws,
                    expect_ok=False,
                ).stdout
            )
            assert r_bad_j["passed"] is False and r_bad_j["total"] == 1
            assert "bad_fn|" in r_bad_j.get("first_failure", "")

            r_miss = run_cmd([self.terrane, "prove", str(p), "--fn", "no_such_fn", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_miss.returncode != 0 and r_miss.stdout == b"" and b"not found" in r_miss.stderr

            # 2. `terrane verify` rich diagnostics for complexity (E0401), static check (E0101),
            #    capability ceiling, and proof failure location (no silent 0/0 proved or stdout/stderr mix).
            (ws / "plates/diag/.trn").mkdir(parents=True)
            (ws / "plates/diag/_plate.trn.v.md").write_text(
                "# diag\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Max fn params: <= 2\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/comp.trn.v.md").write_text(
                "# diag/comp\n\n## Behavior\n\n### `f(a: int, b: int, c: int) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/comp.trn").write_text(
                "(module diag/comp\n  (fn f (params (val a i64) (val b i64) (val c i64)) (eff) (ret i64) (body (ret a))))\n",
                encoding="utf-8",
            )
            rc = run_cmd([self.terrane, "verify", "plates/diag/comp.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rc.returncode != 0 and rc.stdout == b"" and b"E0401" in rc.stderr and b"3 > 2" in rc.stderr

            (ws / "plates/diag/undef.trn.v.md").write_text(
                "# diag/undef\n\n## Behavior\n\n### `g(a: int) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/undef.trn").write_text(
                "(module diag/undef\n  (fn g (params (val a i64)) (eff) (ret i64) (body (ret missing_var))))\n",
                encoding="utf-8",
            )
            ru = run_cmd([self.terrane, "verify", "plates/diag/undef.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert ru.returncode != 0 and ru.stdout == b"" and b"E0101" in ru.stderr

            (ws / "plates/diag/reslit.trn.v.md").write_text(
                "# diag/reslit\n\n## Behavior\n\n### `r(unit: int) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/reslit.trn").write_text(
                "(module diag/reslit\n  (fn r (params (val unit i64)) (eff) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            rrl = run_cmd([self.terrane, "verify", "plates/diag/reslit.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rrl.returncode != 0 and rrl.stdout == b"" and b"reserved literal name" in rrl.stderr

            (ws / "plates/diag/cap.trn.v.md").write_text(
                "# diag/cap\n\n## Behavior\n\n### `h() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/cap.trn").write_text(
                "(module diag/cap\n  (fn h (params) (eff alloc) (ret i64) (body (let b (alloc 1)) (ret (len b)))))\n",
                encoding="utf-8",
            )
            rcap = run_cmd([self.terrane, "verify", "plates/diag/cap.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rcap.returncode != 0 and rcap.stdout == b"" and b"capability ceiling violated" in rcap.stderr

            (ws / "plates/diag/pf.trn.v.md").write_text(
                "# diag/pf\n\n## Behavior\n\n### `bad_mid(x: int) -> int`\n- Given `0 <= x <= 10`\n- Returns `result > 50`\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/pf.trn").write_text(
                "(module diag/pf\n  (fn bad_mid (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            rpf = run_cmd([self.terrane, "verify", "plates/diag/pf.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rpf.returncode != 0 and rpf.stdout == b"" and b"proof failed in bad_mid" in rpf.stderr

            # 4. Self-plate missing sibling reports exact missing implementation (not misleading dep error).
            (ws / "plates/sib/.trn").mkdir(parents=True, exist_ok=True)
            (ws / "plates/sib/_plate.trn.v.md").write_text("# sib\n\n## Permissions\n- Only: `pure`\n", encoding="utf-8")
            (ws / "plates/sib/helper.trn.v.md").write_text("# sib/helper\n\n## Behavior\n\n### `id(x: int) -> int`\n- Unchecked: `integration test fixture`\n", encoding="utf-8")
            (ws / "plates/sib/.trn/helper.trn").write_text("(module sib/helper\n  (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))\n", encoding="utf-8")
            (ws / "plates/sib/unimpl.trn.v.md").write_text("# sib/unimpl\n\n## Behavior\n\n### `todo() -> int`\n- Unchecked: `integration test fixture`\n", encoding="utf-8")
            (ws / "plates/sib/caller.trn.v.md").write_text("# sib/caller\n\n## Behavior\n\n### `go(x: int) -> int`\n- Unchecked: `integration test fixture`\n", encoding="utf-8")
            (ws / "plates/sib/.trn/caller.trn").write_text(
                "(module sib/caller\n  (use sib/helper as h)\n  (fn go (params (val x i64)) (eff) (ret i64) (body (ret (call h::id x)))))\n",
                encoding="utf-8",
            )
            rsib = run_cmd([self.terrane, "verify", "plates/sib/caller.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rsib.returncode != 0 and b"missing implementation" in rsib.stderr and b"sib/unimpl" in rsib.stderr, f"unexpected sib stderr: {rsib.stderr!r}"

            # 5. Multi-file module static-check error preserves line breaks and reports enclosing fn name.
            (ws / "plates/diag/.trn/multi").mkdir(parents=True, exist_ok=True)
            (ws / "plates/diag/multi.trn.v.md").write_text("# diag/multi\n\n## Behavior\n\n### `bad_op_fn(x: int) -> int`\n- Unchecked: `integration test fixture`\n", encoding="utf-8")
            (ws / "plates/diag/.trn/multi/00_a.trn").write_text(
                "(module diag/multi\n  (fn ok_first\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body\n      (let a (add x 1))\n      (let b (add a 2))\n      (ret b))))\n",
                encoding="utf-8",
            )
            (ws / "plates/diag/.trn/multi/10_b.trn").write_text(
                "(module diag/multi\n  (fn bad_op_fn\n    (params (val x i64))\n    (eff)\n    (ret i64)\n    (body\n      (let a (add x 1))\n      (ret (shr_s a 1)))))\n",
                encoding="utf-8",
            )
            rmul = run_cmd([self.terrane, "verify", "plates/diag/multi.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rmul.returncode != 0 and b"E0103 (invalid operator) in bad_op_fn" in rmul.stderr, f"unexpected multi stderr: {rmul.stderr!r}"
            assert b"line=1" not in rmul.stderr.split(b"line=")[1][:2] or int(rmul.stderr.split(b"line=")[1].split(b"]")[0]) >= 10, f"expected preserved line >= 10: {rmul.stderr!r}"

            # 6. Short-circuit mut/mv call reports distinct E0204 message with `in <fn>` in both verify and prove.
            (ws / "plates/sc/.trn").mkdir(parents=True, exist_ok=True)
            (ws / "plates/sc/_plate.trn.v.md").write_text("# sc\n\n## Permissions\n- Only: `alloc`\n", encoding="utf-8")
            (ws / "plates/sc/short.trn.v.md").write_text("# sc/short\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `sc_bad(flag: bool) -> bool`\n- Unchecked: `integration test fixture`\n", encoding="utf-8")
            (ws / "plates/sc/.trn/short.trn").write_text(
                "(module sc/short\n"
                "  (fn bump (params (mut b buf)) (eff) (req (ge (len b) 1)) (ret bool) (body (store b 0 1) (ret true)))\n"
                "  (fn sc_bad (params (val flag bool)) (eff alloc) (ret bool) (body (let b (alloc 1)) (ret (or flag (call bump b))))))\n",
                encoding="utf-8",
            )
            rsc_v = run_cmd([self.terrane, "verify", "plates/sc/short.trn.v.md", "--no-cache"], cwd=ws, expect_ok=False)
            assert rsc_v.returncode != 0 and b"E0204 (mut/mv call inside short-circuit and/or) in sc_bad" in rsc_v.stderr, f"unexpected sc verify stderr: {rsc_v.stderr!r}"

            # 7. Single-file `terrane lint` and `terrane emit` static-check errors emit full `code=... line=...`
            #    on stderr with zero stdout leakage.
            bad_spec = ws / "bad.trn.v.md"
            bad_spec.write_text("# bad\n\n## Limits\n- NotARealLimit: 99\n", encoding="utf-8")
            rl_single = run_cmd([self.terrane, "lint", str(bad_spec), "--profile", "wasm"], cwd=ws, expect_ok=False)
            assert rl_single.returncode != 0 and rl_single.stdout == b"", f"unexpected lint stdout: {rl_single.stdout!r}"
            assert b"lint failed:" in rl_single.stderr and b"code=" in rl_single.stderr and b"line=" in rl_single.stderr, (
                f"expected code/line on stderr: {rl_single.stderr!r}"
            )
            bad_mod = ws / "bad_arity.trn"
            bad_mod.write_text("(module bad_arity\n  (fn g (params (val x i64)) (eff) (ret i64) (body (ret x)))\n  (fn f (params (val x i64)) (eff) (ret i64) (body (ret (call g x 2)))))\n", encoding="utf-8")
            re_bad = run_cmd([self.terrane, "emit", str(bad_mod), "-o", str(ws / "bad.wasm")], cwd=ws, expect_ok=False)
            assert re_bad.returncode != 0 and re_bad.stdout == b"", f"unexpected emit stdout: {re_bad.stdout!r}"
            assert b"diag: code=" in re_bad.stderr and b"line=" in re_bad.stderr, f"expected diag code/line on stderr: {re_bad.stderr!r}"
            rsc_p = run_cmd([self.terrane, "prove", "plates/sc/.trn/short.trn", "--no-cache"], cwd=ws, expect_ok=False)
            assert rsc_p.returncode != 0 and b"E0204 (mut/mv call inside short-circuit and/or) in sc_bad" in rsc_p.stderr, f"unexpected sc prove stderr: {rsc_p.stderr!r}"

    def test_wasm_float_wasi_fs_and_components(self) -> None:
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

        with tempfile.TemporaryDirectory(prefix="terrane_wasm_v2_") as td:
            out_dir = Path(td)

            # 1. IEEE-754 f32/f64 arithmetic, globals, load/store, comparisons, trunc_sat, trapping trunc.
            f64_3 = struct.pack("<d", 3.0)
            f64_4 = struct.pack("<d", 4.0)
            f64_25 = struct.pack("<d", 2.5)
            f32_9 = struct.pack("<f", 9.0)
            f64_nan = struct.pack("<Q", 0x7FF8000000000000)
            f64_neg0 = struct.pack("<Q", 0x8000000000000000)
            f64_pos0 = struct.pack("<Q", 0)
            f64_big = struct.pack("<d", 1e20)

            ft_sec = sec(
                1,
                vec([
                    b"\x60\x00\x01\x7e",  # 0: () -> i64
                ]),
            )
            ffn_sec = sec(3, vec([uleb(0), uleb(0), uleb(0)]))
            fmem_sec = sec(5, vec([b"\x00\x01"]))
            # Global 0: f64 = 4.0 (const), Global 1: f32 = 9.0 (const)
            fglob_sec = sec(
                6,
                vec([
                    b"\x7c\x00\x44" + f64_4 + b"\x0b",
                    b"\x7d\x00\x43" + f32_9 + b"\x0b",
                ]),
            )
            fexp_sec = sec(
                7,
                vec([
                    wname("hypot_and_mem") + b"\x00" + uleb(0),
                    wname("cmp_and_sat") + b"\x00" + uleb(1),
                    wname("trap_nan") + b"\x00" + uleb(2),
                ]),
            )
            # hypot_and_mem: store f64 3.0 at [0], reload, compute sqrt(3^2 + g0^2) (=5.0),
            # add f64.promote_f32(f32.sqrt(g1)) (=3.0) -> 8.0, add f64.nearest(2.5) (=2.0) -> 10.0,
            # trunc to i64 -> 10!
            fb0 = fn_body(
                b"\x00",
                b"\x41\x00\x44" + f64_3 + b"\x39\x03\x00"  # f64.store [0] = 3.0
                + b"\x41\x00\x2b\x03\x00\x41\x00\x2b\x03\x00\xa2"  # 3.0 * 3.0
                + b"\x23\x00\x23\x00\xa2\xa0\x9f"  # + 4.0 * 4.0 -> sqrt -> 5.0
                + b"\x23\x01\x91\xbb\xa0"  # + promote(sqrt(9.0f)) = 8.0
                + b"\x44" + f64_25 + b"\x9e\xa0"  # + nearest(2.5)=2.0 -> 10.0
                + b"\xb0",  # i64.trunc_f64_s -> 10
            )
            # cmp_and_sat:
            # (-0.0 == +0.0) [1] + (NaN != NaN) [1]*2 + (NaN < 3.0 == 0) [1]*4
            # + (i32.trunc_sat_f64_s(NaN) == 0) [1]*8 + (i32.trunc_sat_f64_s(1e20) == 2147483647) [1]*16
            # -> expected bitmask 31
            fb1 = fn_body(
                b"\x00",
                b"\x44" + f64_neg0 + b"\x44" + f64_pos0 + b"\x61"  # 1
                + b"\x44" + f64_nan + b"\x44" + f64_nan + b"\x62\x41\x02\x6c\x6a"  # +2
                + b"\x44" + f64_nan + b"\x44" + f64_3 + b"\x63\x45\x41\x04\x6c\x6a"  # +4
                + b"\x44" + f64_nan + b"\xfc\x02\x45\x41\x08\x6c\x6a"  # +8
                + b"\x44" + f64_big + b"\xfc\x02\x41" + sleb(2147483647) + b"\x46\x41\x10\x6c\x6a"  # +16
                + b"\xad",  # i64.extend_i32_u -> 31
            )
            # trap_nan: i64.trunc_f64_s(NaN) -> must trap with integer overflow
            fb2 = fn_body(b"\x00", b"\x44" + f64_nan + b"\xb0")
            fcode_sec = sec(10, vec([fb0, fb1, fb2]))
            flt_wasm = out_dir / "float_test.wasm"
            flt_wasm.write_bytes(b"\x00asm\x01\x00\x00\x00" + ft_sec + ffn_sec + fmem_sec + fglob_sec + fexp_sec + fcode_sec)

            r_hyp = json.loads(run_cmd([self.terrane, "run", str(flt_wasm), "--fn", "hypot_and_mem", "--json"], cwd=out_dir).stdout)
            assert r_hyp["ok"] is True and r_hyp["return"] == 10, f"unexpected hypot: {r_hyp}"
            r_cmp = json.loads(run_cmd([self.terrane, "run", str(flt_wasm), "--fn", "cmp_and_sat", "--json"], cwd=out_dir).stdout)
            assert r_cmp["ok"] is True and r_cmp["return"] == 31, f"unexpected cmp_sat: {r_cmp}"
            r_trp = run_cmd([self.terrane, "run", str(flt_wasm), "--fn", "trap_nan", "--json"], cwd=out_dir, expect_ok=False)
            assert r_trp.returncode != 0 and json.loads(r_trp.stdout)["ok"] is False

            # 2. Full WASI Preview 1 filesystem sandbox (--fs-root and --fs-read-only + traversal block).
            # Imports:
            # 0: fd_prestat_get(i32,i32)->i32
            # 1: fd_prestat_dir_name(i32,i32,i32)->i32
            # 2: path_open(i32,i32,i32,i32,i32,i64,i64,i32,i32)->i32
            # 3: fd_write(i32,i32,i32,i32)->i32
            # 4: fd_seek(i32,i64,i32,i32)->i32
            # 5: fd_read(i32,i32,i32,i32)->i32
            # 6: fd_filestat_get(i32,i32)->i32
            # 7: fd_readdir(i32,i32,i32,i64,i32)->i32
            # 8: fd_close(i32)->i32
            wt_sec = sec(
                1,
                vec([
                    b"\x60\x02\x7f\x7f\x01\x7f",  # 0: (i32,i32)->i32
                    b"\x60\x03\x7f\x7f\x7f\x01\x7f",  # 1: (i32,i32,i32)->i32
                    b"\x60\x09\x7f\x7f\x7f\x7f\x7f\x7e\x7e\x7f\x7f\x01\x7f",  # 2: path_open
                    b"\x60\x04\x7f\x7f\x7f\x7f\x01\x7f",  # 3: fd_write / fd_read
                    b"\x60\x04\x7f\x7e\x7f\x7f\x01\x7f",  # 4: fd_seek
                    b"\x60\x05\x7f\x7f\x7f\x7e\x7f\x01\x7f",  # 5: fd_readdir
                    b"\x60\x01\x7f\x01\x7f",  # 6: fd_close
                    b"\x60\x00\x01\x7e",  # 7: exported test fn () -> i64
                ]),
            )
            wimp_sec = sec(
                2,
                vec([
                    wname("wasi_snapshot_preview1") + wname("fd_prestat_get") + b"\x00" + uleb(0),
                    wname("wasi_snapshot_preview1") + wname("fd_prestat_dir_name") + b"\x00" + uleb(1),
                    wname("wasi_snapshot_preview1") + wname("path_open") + b"\x00" + uleb(2),
                    wname("wasi_snapshot_preview1") + wname("fd_write") + b"\x00" + uleb(3),
                    wname("wasi_snapshot_preview1") + wname("fd_seek") + b"\x00" + uleb(4),
                    wname("wasi_snapshot_preview1") + wname("fd_read") + b"\x00" + uleb(3),
                    wname("wasi_snapshot_preview1") + wname("fd_filestat_get") + b"\x00" + uleb(0),
                    wname("wasi_snapshot_preview1") + wname("fd_readdir") + b"\x00" + uleb(5),
                    wname("wasi_snapshot_preview1") + wname("fd_close") + b"\x00" + uleb(6),
                ]),
            )
            wfn_sec = sec(3, vec([uleb(7), uleb(7), uleb(7)]))
            wmem_sec = sec(5, vec([b"\x00\x01"]))
            wexp_sec = sec(
                7,
                vec([
                    wname("memory") + b"\x02" + uleb(0),
                    wname("fs_roundtrip") + b"\x00" + uleb(9),
                    wname("fs_traversal") + b"\x00" + uleb(10),
                    wname("fs_read_only_check") + b"\x00" + uleb(11),
                ]),
            )
            # Data: 0x100 = "note.txt" (8), 0x110 = "hello-fs!" (9), 0x120 = "../escape.txt" (13)
            # fs_roundtrip:
            # - prestat_get(3, 0x200) == 0, prestat_dir_name(3, 0x210, 1) == 0
            # - path_open(3, 0, 0x100, 8, 9 (CREAT|TRUNC), 0, 0, 0, 0x220) == 0
            # - fd = [0x220]; write "hello-fs!" (9 B) -> seek(fd, 0, 0, 0x240) -> read into 0x300
            # - filestat_get(fd, 0x400) -> size at [0x420] == 9
            # - fd_readdir(3, 0x500, 256, 0, 0x260) -> bufused > 24
            # - fd_close(fd)
            # returns (nread * 1000 + size * 10 + (first_byte == 'h') + (readdir_used > 24) * 2) => 9093
            wb_rt = fn_body(
                b"\x01\x01\x7f",  # local 0: fd
                b"\x41\x03\x41" + sleb(0x200) + b"\x10\x00\x1a"
                + b"\x41\x03\x41" + sleb(0x210) + b"\x41\x01\x10\x01\x1a"
                + b"\x41\x03\x41\x00\x41" + sleb(0x100) + b"\x41\x08\x41\x09\x42\x00\x42\x00\x41\x00\x41" + sleb(0x220) + b"\x10\x02\x1a"
                + b"\x41" + sleb(0x220) + b"\x28\x02\x00\x21\x00"  # local0 = fd
                + b"\x41" + sleb(0x230) + b"\x41" + sleb(0x110) + b"\x36\x02\x00"
                + b"\x41" + sleb(0x234) + b"\x41\x09\x36\x02\x00"
                + b"\x20\x00\x41" + sleb(0x230) + b"\x41\x01\x41" + sleb(0x238) + b"\x10\x03\x1a"  # fd_write
                + b"\x20\x00\x42\x00\x41\x00\x41" + sleb(0x240) + b"\x10\x04\x1a"  # fd_seek(0, SET)
                + b"\x41" + sleb(0x250) + b"\x41" + sleb(0x300) + b"\x36\x02\x00"
                + b"\x41" + sleb(0x254) + b"\x41\x10\x36\x02\x00"
                + b"\x20\x00\x41" + sleb(0x250) + b"\x41\x01\x41" + sleb(0x258) + b"\x10\x05\x1a"  # fd_read
                + b"\x20\x00\x41" + sleb(0x400) + b"\x10\x06\x1a"  # fd_filestat_get
                + b"\x41\x03\x41" + sleb(0x500) + b"\x41" + sleb(256) + b"\x42\x00\x41" + sleb(0x260) + b"\x10\x07\x1a"  # fd_readdir
                + b"\x20\x00\x10\x08\x1a"  # fd_close
                + b"\x41" + sleb(0x258) + b"\x28\x02\x00\xad\x42" + sleb(1000) + b"\x7e"  # nread * 1000
                + b"\x41" + sleb(0x420) + b"\x29\x03\x00\x42\x0a\x7e\x7c"  # + size * 10
                + b"\x41" + sleb(0x300) + b"\x2d\x00\x00\x41" + sleb(ord("h")) + b"\x46\xad\x7c"  # + (buf[0]=='h')
                + b"\x41" + sleb(0x260) + b"\x28\x02\x00\x41\x18\x4a\xad\x42\x02\x7e\x7c",  # + (bufused > 24) * 2
            )
            # fs_traversal: path_open(3, "../escape.txt", O_CREAT) -> returns errno (expect 76 ENOTCAPABLE)
            wb_tr = fn_body(
                b"\x00",
                b"\x41\x03\x41\x00\x41" + sleb(0x120) + b"\x41\x0d\x41\x01\x42\x00\x42\x00\x41\x00\x41" + sleb(0x220) + b"\x10\x02\xad",
            )
            # fs_read_only_check: path_open("note.txt", O_CREAT) -> EROFS(69), then path_open("note.txt", 0) -> 0
            # returns (err_creat * 100 + err_ro) -> 6900
            wb_ro = fn_body(
                b"\x00",
                b"\x41\x03\x41\x00\x41" + sleb(0x100) + b"\x41\x08\x41\x01\x42\x00\x42\x00\x41\x00\x41" + sleb(0x220) + b"\x10\x02\xad\x42" + sleb(100) + b"\x7e"
                + b"\x41\x03\x41\x00\x41" + sleb(0x100) + b"\x41\x08\x41\x00\x42\x00\x42\x00\x41\x00\x41" + sleb(0x224) + b"\x10\x02\xad\x7c",
            )
            wcode_sec = sec(10, vec([wb_rt, wb_tr, wb_ro]))
            wdata_sec = sec(
                11,
                vec([
                    b"\x00\x41" + sleb(0x100) + b"\x0b" + uleb(8) + b"note.txt",
                    b"\x00\x41" + sleb(0x110) + b"\x0b" + uleb(9) + b"hello-fs!",
                    b"\x00\x41" + sleb(0x120) + b"\x0b" + uleb(13) + b"../escape.txt",
                ]),
            )
            fs_wasm = out_dir / "wasi_fs.wasm"
            fs_wasm.write_bytes(b"\x00asm\x01\x00\x00\x00" + wt_sec + wimp_sec + wfn_sec + wmem_sec + wexp_sec + wcode_sec + wdata_sec)

            sandbox = out_dir / "sandbox"
            sandbox.mkdir()
            r_fs = json.loads(
                run_cmd([self.terrane, "run", str(fs_wasm), "--fn", "fs_roundtrip", "--fs-root", str(sandbox), "--json"], cwd=out_dir).stdout
            )
            assert r_fs["ok"] is True and r_fs["return"] == 9093, f"unexpected fs_roundtrip: {r_fs}"
            assert (sandbox / "note.txt").read_bytes() == b"hello-fs!"

            r_tr = json.loads(
                run_cmd([self.terrane, "run", str(fs_wasm), "--fn", "fs_traversal", "--fs-root", str(sandbox), "--json"], cwd=out_dir).stdout
            )
            assert r_tr["ok"] is True and r_tr["return"] == 76, f"expected ENOTCAPABLE(76): {r_tr}"
            assert not (out_dir / "escape.txt").exists()

            r_ro = json.loads(
                run_cmd([self.terrane, "run", str(fs_wasm), "--fn", "fs_read_only_check", "--fs-root", str(sandbox), "--fs-read-only", "--json"], cwd=out_dir).stdout
            )
            assert r_ro["ok"] is True and r_ro["return"] == 6900, f"expected EROFS*100+0=6900: {r_ro}"

            # 3. WebAssembly Component Model execution (standalone, kebab-case, composed, & isolated cross-call).
            greeter_comp = out_dir / "greeter.comp.wasm"
            run_cmd([self.terrane, "build", "examples/greeter", "--component", "--no-cache", "-o", str(greeter_comp)], cwd=self.repo_root)
            rc1 = run_cmd([self.terrane, "run", str(greeter_comp), "--", "Component"], cwd=self.repo_root)
            assert rc1.stdout.strip() == b"Hello, Component!", f"unexpected component output: {rc1.stdout!r}"

            ring_comp = out_dir / "ring.comp.wasm"
            run_cmd([self.terrane, "emit", "examples/snippets/.trn/ring_math.trn", "--component", "--no-cache", "-o", str(ring_comp)], cwd=self.repo_root)
            rc2 = json.loads(
                run_cmd([self.terrane, "run", str(ring_comp), "--fn", "clamp-add", "--args", "7,8,10", "--json"], cwd=self.repo_root).stdout
            )
            assert rc2["ok"] is True and rc2["return"] == 10, f"unexpected kebab-case component call: {rc2}"

            # Cross-component isolated-memory composed Component:
            # Provider core module: writes 999 to its own mem[0], returns a * 10 + b
            prov_core = (
                b"\x00asm\x01\x00\x00\x00"
                + sec(1, vec([b"\x60\x02\x7e\x7e\x01\x7e"]))
                + sec(3, vec([uleb(0)]))
                + sec(5, vec([b"\x00\x01"]))
                + sec(7, vec([wname("add_scaled") + b"\x00" + uleb(0)]))
                + sec(10, vec([fn_body(b"\x00", b"\x41\x00\x42" + sleb(999) + b"\x37\x03\x00\x20\x00\x42\x0a\x7e\x20\x01\x7c")]))
            )
            # Consumer core module: imports prov::add-scaled, writes 10000 to its own mem[0], calls add-scaled(4, 2) -> 42,
            # reloads its own mem[0] (must still be 10000!) and returns 10000 + 42 = 10042!
            cons_core = (
                b"\x00asm\x01\x00\x00\x00"
                + sec(1, vec([b"\x60\x02\x7e\x7e\x01\x7e", b"\x60\x00\x01\x7e"]))
                + sec(2, vec([wname("prov") + wname("add-scaled") + b"\x00" + uleb(0)]))
                + sec(3, vec([uleb(1)]))
                + sec(5, vec([b"\x00\x01"]))
                + sec(7, vec([wname("run_cross") + b"\x00" + uleb(1)]))
                + sec(10, vec([fn_body(b"\x00", b"\x41\x00\x42" + sleb(10000) + b"\x37\x03\x00\x42\x04\x42\x02\x10\x00\x41\x00\x29\x03\x00\x7c")]))
            )
            prov_comp = b"\x00asm\x0d\x00\x01\x00" + sec(1, prov_core)
            cons_comp = b"\x00asm\x0d\x00\x01\x00" + sec(1, cons_core)
            composed = b"\x00asm\x0d\x00\x01\x00" + sec(4, prov_comp) + sec(4, cons_comp)
            cross_wasm = out_dir / "cross.comp.wasm"
            cross_wasm.write_bytes(composed)
            rc3 = json.loads(
                run_cmd([self.terrane, "run", str(cross_wasm), "--fn", "run-cross", "--json"], cwd=out_dir).stdout
            )
            assert rc3["ok"] is True and rc3["return"] == 10042, f"unexpected isolated cross-component result: {rc3}"

    def test_wasm_aot_and_z3_wasm(self) -> None:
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

        exe_ext = ".exe" if os.name == "nt" else ""
        with tempfile.TemporaryDirectory(prefix="terrane_aot_z3_") as td:
            out_dir = Path(td)

            # 1. Standalone native AOT build from Core .wasm and Component .wasm + cached `terrane run --aot`.
            greeter_wasm = out_dir / "greeter.wasm"
            run_cmd([self.terrane, "build", "examples/greeter", "--no-cache", "-o", str(greeter_wasm)], cwd=self.repo_root)
            greeter_aot = out_dir / f"greeter_aot{exe_ext}"
            run_cmd([self.terrane, "build", str(greeter_wasm), "--native", "--no-cache", "-o", str(greeter_aot)], cwd=out_dir)
            r_dir = run_cmd([str(greeter_aot), "NativeAOT"], cwd=out_dir)
            assert r_dir.stdout.strip() == b"Hello, NativeAOT!", f"unexpected direct AOT output: {r_dir.stdout!r}"
            r_aot_help = run_cmd([str(greeter_aot), "--__aot_help"], cwd=out_dir)
            assert b"--__aot_fn" in r_aot_help.stdout and b"--__aot_json" in r_aot_help.stdout, f"unexpected --__aot_help: {r_aot_help.stdout!r}"
            r_dir_in = run_cmd([str(greeter_aot)], cwd=out_dir, input_data=b"AotUser\n")
            assert r_dir_in.stdout == b"Hello, AotUser!\n", f"unexpected interactive AOT output: {r_dir_in.stdout!r}"

            r_cached1 = run_cmd([self.terrane, "run", str(greeter_wasm), "--aot", "--", "CachedAOT"], cwd=out_dir)
            assert r_cached1.stdout.strip() == b"Hello, CachedAOT!"
            r_cached2 = run_cmd([self.terrane, "run", str(greeter_wasm), "--aot", "--", "CacheHit"], cwd=out_dir)
            assert r_cached2.stdout.strip() == b"Hello, CacheHit!"

            ring_comp = out_dir / "ring.comp.wasm"
            run_cmd([self.terrane, "emit", "examples/snippets/.trn/ring_math.trn", "--component", "--no-cache", "-o", str(ring_comp)], cwd=self.repo_root)
            r_comp = json.loads(
                run_cmd([self.terrane, "run", str(ring_comp), "--aot", "--fn", "clamp-add", "--args", "7,8,10", "--json"], cwd=out_dir).stdout
            )
            assert r_comp["ok"] is True and r_comp["aot"] is True and r_comp["return"] == 10, f"unexpected AOT comp: {r_comp}"

            # 2. Polyglot AOT: 100k-iteration native loop, call_indirect, br_table, memory ops, and IEEE-754 f32/f64.
            f64_3 = struct.pack("<d", 3.0)
            f64_4 = struct.pack("<d", 4.0)
            f32_9 = struct.pack("<f", 9.0)
            t_sec = sec(
                1,
                vec([
                    b"\x60\x02\x7e\x7e\x01\x7e",  # 0: (i64,i64)->i64
                    b"\x60\x03\x7e\x7e\x7e\x01\x7e",  # 1: (i64,i64,i64)->i64
                    b"\x60\x01\x7e\x01\x7e",  # 2: (i64)->i64
                    b"\x60\x00\x01\x7e",  # 3: ()->i64
                ]),
            )
            fn_sec = sec(3, vec([uleb(0), uleb(0), uleb(1), uleb(2), uleb(2), uleb(2), uleb(3)]))
            tbl_sec = sec(4, vec([b"\x70\x00\x02"]))
            mem_sec = sec(5, vec([b"\x01\x01\x08"]))
            glob_sec = sec(6, vec([b"\x7c\x00\x44" + f64_4 + b"\x0b", b"\x7d\x00\x43" + f32_9 + b"\x0b"]))
            exp_sec = sec(
                7,
                vec([
                    wname("indirect_calc") + b"\x00" + uleb(2),
                    wname("spin") + b"\x00" + uleb(3),
                    wname("br_table_test") + b"\x00" + uleb(4),
                    wname("mem_ops_test") + b"\x00" + uleb(5),
                    wname("float_hypot") + b"\x00" + uleb(6),
                ]),
            )
            elem_sec = sec(9, vec([b"\x00\x41\x00\x0b" + vec([uleb(0), uleb(1)])]))
            b_add = fn_body(b"\x00", b"\x20\x00\x20\x01\x7c")
            b_mul = fn_body(b"\x00", b"\x20\x00\x20\x01\x7e")
            b_ind = fn_body(b"\x00", b"\x20\x01\x20\x02\x20\x00\xa7\x11" + uleb(0) + uleb(0))
            b_spin = fn_body(
                b"\x01\x01\x7e",
                b"\x02\x40\x03\x40\x20\x00\x50\x0d\x01\x20\x01\x20\x00\x7c\x21\x01\x20\x00\x42\x01\x7d\x21\x00\x0c\x00\x0b\x0b\x20\x01",
            )
            b_brt = fn_body(
                b"\x00",
                b"\x02\x40\x02\x40\x02\x40\x20\x00\xa7\x0e\x02\x00\x01\x02\x0b\x42"
                + sleb(100) + b"\x0f\x0b\x42" + sleb(200) + b"\x0f\x0b\x42" + sleb(300),
            )
            b_mem = fn_body(
                b"\x00",
                b"\x20\x00\xa7\x40\x00\x1a"
                + b"\x41" + sleb(0x1000) + b"\x41" + sleb(42) + b"\x41\x10\xfc\x0b\x00"
                + b"\x41" + sleb(0x1008) + b"\x41" + sleb(0x1000) + b"\x41\x10\xfc\x0a\x00\x00"
                + b"\x3f\x00\xad\x42" + sleb(1000) + b"\x7e"
                + b"\x41" + sleb(0x1017) + b"\x31\x00\x00\x7c",
            )
            b_flt = fn_body(
                b"\x00",
                b"\x44" + f64_3 + b"\x44" + f64_3 + b"\xa2\x23\x00\x23\x00\xa2\xa0\x9f"
                + b"\x23\x01\x91\xbb\xa0\xb0",  # sqrt(3^2+4^2)=5 + sqrt(9f)=3 -> 8
            )
            code_sec = sec(10, vec([b_add, b_mul, b_ind, b_spin, b_brt, b_mem, b_flt]))
            poly_aot_wasm = out_dir / "poly_aot.wasm"
            poly_aot_wasm.write_bytes(b"\x00asm\x01\x00\x00\x00" + t_sec + fn_sec + tbl_sec + mem_sec + glob_sec + exp_sec + elem_sec + code_sec)

            a_spin = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "spin", "--args", "10000000", "--json"], cwd=out_dir).stdout)
            assert a_spin["ok"] is True and a_spin["aot"] is True and a_spin["return"] == 50000005000000, f"unexpected AOT spin: {a_spin}"
            a_ci0 = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "indirect_calc", "--args", "0,19,23", "--json"], cwd=out_dir).stdout)
            a_ci1 = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "indirect_calc", "--args", "1,6,7", "--json"], cwd=out_dir).stdout)
            assert a_ci0["return"] == 42 and a_ci1["return"] == 42
            for xv, ev in [(0, 100), (1, 200), (99, 300)]:
                a_br = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "br_table_test", "--args", str(xv), "--json"], cwd=out_dir).stdout)
                assert a_br["return"] == ev
            a_mm = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "mem_ops_test", "--args", "2", "--json"], cwd=out_dir).stdout)
            assert a_mm["return"] == 3042 and a_mm["memory_pages"] == 3
            a_fl = json.loads(run_cmd([self.terrane, "run", str(poly_aot_wasm), "--aot", "--fn", "float_hypot", "--json"], cwd=out_dir).stdout)
            assert a_fl["return"] == 8, f"unexpected AOT float_hypot: {a_fl}"

            # 2b. Streaming AOT scale test: 5,000 functions (exceeding the old 4,096 MAX_FNS ceiling!)
            #     + direct native calls, local.tee, i32/i64 div/rem/rot/shift/select, and >16 locals.
            n_many = 5000
            m_tsec = sec(1, vec([b"\x60\x01\x7e\x01\x7e"]))
            m_fsec = sec(3, vec([uleb(0)] * n_many))
            m_esec = sec(7, vec([wname("entry") + b"\x00" + uleb(n_many - 1)]))
            m_bodies = [fn_body(b"\x00", b"\x20\x00\x42" + sleb(i) + b"\x7c") for i in range(n_many - 1)]
            # entry(x): 20 extra locals (tests loop zero-init >16 locals), tee l1 = x+1, call f_10(l1) + f_4998(x) + l1 + (100/7) + (100%7)
            m_entry = fn_body(
                b"\x01\x14\x7e",
                b"\x20\x00\x42\x01\x7c\x22\x01\x10" + uleb(10)
                + b"\x20\x00\x10" + uleb(4998) + b"\x7c\x20\x01\x7c"
                + b"\x42" + sleb(100) + b"\x42\x07\x7f\x7c"
                + b"\x42" + sleb(100) + b"\x42\x07\x81\x7c"
                + b"\x20\x14\x7c",
            )
            m_bodies.append(m_entry)
            many_wasm = out_dir / "many_fns.wasm"
            many_wasm.write_bytes(b"\x00asm\x01\x00\x00\x00" + m_tsec + m_fsec + m_esec + sec(10, vec(m_bodies)))
            a_many = json.loads(run_cmd([self.terrane, "run", str(many_wasm), "--aot", "--fn", "entry", "--args", "40", "--json"], cwd=out_dir).stdout)
            # l1=41; f_10(41)=51; f_4998(40)=5038; l1=41; 100/7=14; 100%7=2; l20=0 -> 5146
            assert a_many["ok"] is True and a_many["aot"] is True and a_many["return"] == 5146, f"unexpected 5000-fn streaming AOT result: {a_many}"

            # 2c. Streaming AOT Phase 2 tests: inline bounds-checked loads/stores (all widths & signedness),
            #     OOB traps (including 32-bit wrap-around), memory.grow cache refresh across calls,
            #     VStack VK_LOCAL aliasing on local.set/tee, nested VK_ACC spilling, immediate shifts/ALU,
            #     and tight inline linear-memory scan kernel.
            p2_tsec = sec(
                1,
                vec([
                    b"\x60\x00\x01\x7e",  # 0: () -> i64
                    b"\x60\x01\x7e\x01\x7e",  # 1: (i64) -> i64
                    b"\x60\x01\x7f\x01\x7f",  # 2: (i32) -> i32
                    b"\x60\x04\x7e\x7e\x7e\x7e\x01\x7e",  # 3: (i64,i64,i64,i64) -> i64
                ]),
            )
            p2_fsec = sec(3, vec([uleb(0), uleb(1), uleb(1), uleb(2), uleb(0), uleb(3), uleb(1)]))
            p2_msec = sec(5, vec([b"\x01\x01\x08"]))  # 1 page min, 8 max
            p2_esec = sec(
                7,
                vec([
                    wname("mem_widths") + b"\x00" + uleb(0),
                    wname("mem_oob_load") + b"\x00" + uleb(1),
                    wname("mem_oob_store") + b"\x00" + uleb(2),
                    wname("grow_via_callee") + b"\x00" + uleb(4),
                    wname("vstack_alias") + b"\x00" + uleb(5),
                    wname("mem_scan") + b"\x00" + uleb(6),
                ]),
            )
            # fn 0: mem_widths() -> exercises i32/i64 load8_s/u, load16_s/u, load32_s/u, load64, store8/16/32/64 with non-zero offsets
            b_p2_widths = fn_body(
                b"\x00",
                # store8 0x85 at 0x100 + off=3
                b"\x41" + sleb(0x100) + b"\x41" + sleb(0x85) + b"\x3a\x00" + uleb(3)
                # store16 0x8002 at 0x100 + off=8
                + b"\x41" + sleb(0x100) + b"\x41" + sleb(0x8002) + b"\x3b\x01" + uleb(8)
                # store32 -2147483643 (0x80000005) at 0x100 + off=16
                + b"\x41" + sleb(0x100) + b"\x41" + sleb(-2147483643) + b"\x36\x02" + uleb(16)
                # store64 0x0102030405060708 at 0x100 + off=24
                + b"\x41" + sleb(0x100) + b"\x42" + sleb(0x0102030405060708) + b"\x37\x03" + uleb(24)
                # sum: i32.load8_s(sext64) + i32.load8_u(zext64) + i64.load8_s + i64.load8_u
                + b"\x41" + sleb(0x100) + b"\x2c\x00" + uleb(3) + b"\xac"
                + b"\x41" + sleb(0x100) + b"\x2d\x00" + uleb(3) + b"\xad\x7c"
                + b"\x41" + sleb(0x100) + b"\x30\x00" + uleb(3) + b"\x7c"
                + b"\x41" + sleb(0x100) + b"\x31\x00" + uleb(3) + b"\x7c"
                # + i32.load16_s(sext64) + i32.load16_u(zext64) + i64.load16_s + i64.load16_u
                + b"\x41" + sleb(0x100) + b"\x2e\x01" + uleb(8) + b"\xac\x7c"
                + b"\x41" + sleb(0x100) + b"\x2f\x01" + uleb(8) + b"\xad\x7c"
                + b"\x41" + sleb(0x100) + b"\x32\x01" + uleb(8) + b"\x7c"
                + b"\x41" + sleb(0x100) + b"\x33\x01" + uleb(8) + b"\x7c"
                # + i64.load32_s + i64.load32_u + i64.load
                + b"\x41" + sleb(0x100) + b"\x34\x02" + uleb(16) + b"\x7c"
                + b"\x41" + sleb(0x100) + b"\x35\x02" + uleb(16) + b"\x7c"
                + b"\x41" + sleb(0x100) + b"\x29\x03" + uleb(24) + b"\x7c",
            )
            # fn 1: mem_oob_load(addr: i64) -> i64: i32.load(wrap(addr), off=0) zext64
            b_p2_oob_ld = fn_body(b"\x00", b"\x20\x00\xa7\x28\x02\x00\xad")
            # fn 2: mem_oob_store(addr: i64) -> i64: i32.store(wrap(addr), off=8, 77); return 77
            b_p2_oob_st = fn_body(b"\x00", b"\x20\x00\xa7\x41" + sleb(77) + b"\x36\x02" + uleb(8) + b"\x42" + sleb(77))
            # fn 3: do_grow(pages: i32) -> i32: memory.grow(pages)
            b_p2_dogrow = fn_body(b"\x00", b"\x20\x00\x40\x00")
            # fn 4: grow_via_callee() -> calls do_grow(2) then inline stores/loads at page 2 (0x20000)
            b_p2_growcall = fn_body(
                b"\x00",
                b"\x41\x02\x10" + uleb(3) + b"\x1a"
                + b"\x41" + sleb(0x20000) + b"\x42" + sleb(987654321) + b"\x37\x03\x00"
                + b"\x41" + sleb(0x20000) + b"\x29\x03\x00",
            )
            # fn 5: vstack_alias(a, b, c, d) -> tests VK_LOCAL aliasing on set/tee, nested VK_ACC spill, & imm shifts/ALU
            # locals: p0=a, p1=b, p2=c, p3=d, l4, l5
            b_p2_alias = fn_body(
                b"\x01\x02\x7e",
                # l4 = old_a + (set a = 99) -> actually: push a; a=99; push a -> old_a*100 + 99
                b"\x20\x00\x42" + sleb(99) + b"\x21\x00\x42" + sleb(100) + b"\x7e\x20\x00\x7c\x21\x04"
                # l5 = old_b + (tee b = 7) -> old_b + 7, and b is now 7
                + b"\x20\x01\x42\x07\x22\x01\x7c\x21\x05"
                # nested VK_ACC: ((c + 3) * (d - 2)) + ((l4 << 1) ^ 5) + l5 + b
                + b"\x20\x02\x42\x03\x7c\x20\x03\x42\x02\x7d\x7e"
                + b"\x20\x04\x42\x01\x86\x42\x05\x85\x7c"
                + b"\x20\x05\x7c\x20\x01\x7c",
            )
            # fn 6: mem_scan(cnt: i64) -> writes a[i]=i*3+1 (i32.store) and sums a[0..cnt-1] (i32.load)
            # locals: p0=cnt, l1=i, l2=sum
            b_p2_scan = fn_body(
                b"\x01\x02\x7e",
                b"\x03\x40"
                + b"\x20\x01\xa7\x41\x02\x74"
                + b"\x20\x01\xa7\x41\x03\x6c\x41\x01\x6a\x36\x02\x00"
                + b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"
                + b"\x42\x00\x21\x01"
                + b"\x03\x40"
                + b"\x20\x02\x20\x01\xa7\x41\x02\x74\x28\x02\x00\xad\x7c\x21\x02"
                + b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"
                + b"\x20\x02",
            )
            p2_wasm = out_dir / "phase2_aot.wasm"
            p2_wasm.write_bytes(
                b"\x00asm\x01\x00\x00\x00"
                + p2_tsec + p2_fsec + p2_msec + p2_esec
                + sec(10, vec([b_p2_widths, b_p2_oob_ld, b_p2_oob_st, b_p2_dogrow, b_p2_growcall, b_p2_alias, b_p2_scan]))
            )
            # Check all 23 load/store width & signedness results:
            # (-123+133)*2 + (-32766+32770)*2 + (-2147483643+2147483653) + 0x0102030405060708
            exp_widths = 20 + 8 + 10 + 0x0102030405060708
            r_w = json.loads(run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", "mem_widths", "--json"], cwd=out_dir).stdout)
            assert r_w["ok"] is True and r_w["return"] == exp_widths, f"unexpected mem_widths: {r_w} vs {exp_widths}"
            # Check exact boundary valid vs OOB traps (including 0xffffffff wrap-around!)
            r_ok_edge = json.loads(run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", "mem_oob_load", "--args", "65532", "--json"], cwd=out_dir).stdout)
            assert r_ok_edge["ok"] is True and r_ok_edge["return"] == 0
            for oob_fn, oob_arg in [("mem_oob_load", "65533"), ("mem_oob_store", "65525"), ("mem_oob_store", "4294967295")]:
                r_oob = run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", oob_fn, "--args", oob_arg, "--json"], cwd=out_dir, expect_ok=False)
                assert r_oob.returncode != 0, f"expected OOB trap for {oob_fn}({oob_arg}), got {r_oob.stdout}"
                dj = json.loads(r_oob.stdout)
                assert dj["ok"] is False and dj["trap"] == 2, f"expected trap=2 for {oob_fn}({oob_arg}), got {dj}"
            # Check memory.grow inside callee refreshes caller's pinned (mem_base, mem_len) cache
            r_gc = json.loads(run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", "grow_via_callee", "--json"], cwd=out_dir).stdout)
            assert r_gc["ok"] is True and r_gc["return"] == 987654321 and r_gc["memory_pages"] == 3, f"unexpected grow_via_callee: {r_gc}"
            # Check VStack VK_LOCAL aliasing & nested VK_ACC spilling: a=10, b=20, c=5, d=9
            # l4 = 10*100+99 = 1099; l5 = 20+7 = 27; b=7; ((5+3)*(9-2)) + ((1099<<1)^5) + 27 + 7 = 56 + (2198^5) + 34 = 56 + 2195 + 34 = 2285
            r_al = json.loads(run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", "vstack_alias", "--args", "10,20,5,9", "--json"], cwd=out_dir).stdout)
            assert r_al["ok"] is True and r_al["return"] == 2285, f"unexpected vstack_alias: {r_al}"
            # Check tight inline linear-memory scan kernel (16,384 i32s = 64 KiB full page!)
            exp_scan = sum(i * 3 + 1 for i in range(16384))
            r_sc = json.loads(run_cmd([self.terrane, "run", str(p2_wasm), "--aot", "--fn", "mem_scan", "--args", "16384", "--json"], cwd=out_dir).stdout)
            assert r_sc["ok"] is True and r_sc["return"] == exp_scan, f"unexpected mem_scan: {r_sc} vs {exp_scan}"

            # 2d. Cross-target native builds (`--target linux-x86_64|linux-arm64|macos-arm64|windows-x86_64`)
            #     for both .wasm streaming AOT binaries and Terrane Plates, verifying exact executable headers.
            target_checks = [
                ("linux-x86_64", lambda b: b[:4] == b"\x7fELF" and b[18] == 62 and b[19] == 0),
                ("linux-arm64", lambda b: b[:4] == b"\x7fELF" and b[18] == 183 and b[19] == 0),
                ("macos-arm64", lambda b: b[:4] == b"\xcf\xfa\xed\xfe" and b[4:8] == b"\x0c\x00\x00\x01"),
                ("windows-x86_64", lambda b: b[:2] == b"MZ"),
            ]
            for tgt_name, hdr_ok in target_checks:
                w_out = out_dir / f"p2_{tgt_name}.bin"
                run_cmd([self.terrane, "build", str(p2_wasm), "--target", tgt_name, "-o", str(w_out)], cwd=out_dir)
                wb = w_out.read_bytes()
                assert len(wb) > 4096 and hdr_ok(wb), f"bad wasm AOT header for --target {tgt_name}: {wb[:20]!r}"
                g_out = out_dir / f"greeter_{tgt_name}.bin"
                run_cmd([self.terrane, "build", "examples/greeter", "--target", tgt_name, "--no-cache", "-o", str(g_out)], cwd=self.repo_root)
                gb = g_out.read_bytes()
                assert len(gb) > 4096 and hdr_ok(gb), f"bad Plate header for --target {tgt_name}: {gb[:20]!r}"
            bad_tgt = run_cmd([self.terrane, "build", str(p2_wasm), "--target", "bogus", "-o", str(out_dir / "bad.bin")], cwd=out_dir, expect_ok=False)
            assert bad_tgt.returncode == 2 and b"invalid --target 'bogus'" in bad_tgt.stderr

            # 2e. Streaming AOT Phase 3 tests: hardware SSE2 / ARM64 FP across all 70 IEEE-754 f32/f64 +
            #     trunc_sat opcodes (exact NaN, -0.0/+0.0, min/max, 4 rounding modes, sticky-bit u64->float,
            #     trapping trunc bounds & trap=4, saturating trunc_sat, and 10M-iter native f64 loop).
            def f32c(v: float) -> bytes:
                return b"\x43" + struct.pack("<f", v)

            def f32b(bits: int) -> bytes:
                return b"\x43" + struct.pack("<I", bits)

            def f64c(v: float) -> bytes:
                return b"\x44" + struct.pack("<d", v)

            def f64b(bits: int) -> bytes:
                return b"\x44" + struct.pack("<Q", bits)

            # Helper: push i64 1 if cond_i32 != 0 else 0, add to running bitmask at bit `bit_idx`
            def check_bit(cond_bytes: bytes, bit_idx: int) -> bytes:
                return cond_bytes + b"\x45\x45\xad\x42" + sleb(bit_idx) + b"\x86\x84"

            p3_tsec = sec(
                1,
                vec([
                    b"\x60\x00\x01\x7e",  # 0: () -> i64
                    b"\x60\x01\x7e\x01\x7e",  # 1: (i64) -> i64
                ]),
            )
            p3_fsec = sec(3, vec([uleb(0), uleb(0), uleb(0), uleb(1), uleb(1)]))
            p3_esec = sec(
                7,
                vec([
                    wname("fp_arith_minmax") + b"\x00" + uleb(0),
                    wname("fp_rounding") + b"\x00" + uleb(1),
                    wname("fp_cmp_conv_sat") + b"\x00" + uleb(2),
                    wname("fp_trunc_trap") + b"\x00" + uleb(3),
                    wname("fp_leibniz_pi") + b"\x00" + uleb(4),
                ]),
            )
            qnan32 = 0x7FC00000
            qnan64 = 0x7FF8000000000000
            neg0_32 = 0x80000000
            neg0_64 = 0x8000000000000000

            # fn 0: fp_arith_minmax() -> 18-bit mask (all bits must be 1 => (1 << 18) - 1)
            c0 = b"\x42\x00"
            # bit 0: f32 add/sub/mul/div/sqrt: sqrt((6.0f - 2.0f) * 4.0f + 9.0f) / 2.0f == 2.5f
            c0 += check_bit(f32c(6.0) + f32c(2.0) + b"\x93" + f32c(4.0) + b"\x94" + f32c(9.0) + b"\x92\x91" + f32c(2.0) + b"\x95" + f32c(2.5) + b"\x5b", 0)
            # bit 1: f64 add/sub/mul/div/sqrt: sqrt((10.0 - 4.0) * 6.0 + 13.0) / 2.0 == 3.5
            c0 += check_bit(f64c(10.0) + f64c(4.0) + b"\xa1" + f64c(6.0) + b"\xa2" + f64c(13.0) + b"\xa0\x9f" + f64c(2.0) + b"\xa3" + f64c(3.5) + b"\x61", 1)
            # bit 2: f32.abs(-0.0f) bits == 0x00000000
            c0 += check_bit(f32b(neg0_32) + b"\x8b\xbc\x45", 2)
            # bit 3: f32.neg(+0.0f) bits == 0x80000000
            c0 += check_bit(f32b(0) + b"\x8c\xbc\x41" + sleb(-2147483648) + b"\x46", 3)
            # bit 4: f32.copysign(+3.5f, -0.0f) == -3.5f (bits check)
            c0 += check_bit(f32c(3.5) + f32b(neg0_32) + b"\x98\xbc\x41" + sleb(struct.unpack("<i", struct.pack("<f", -3.5))[0]) + b"\x46", 4)
            # bit 5: f64.abs(-0.0) bits == 0
            c0 += check_bit(f64b(neg0_64) + b"\x99\xbd\x50", 5)
            # bit 6: f64.neg(+0.0) bits == 0x8000000000000000
            c0 += check_bit(f64b(0) + b"\x9a\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 6)
            # bit 7: f64.copysign(+7.25, -0.0) bits == bits(-7.25)
            c0 += check_bit(f64c(7.25) + f64b(neg0_64) + b"\xa6\xbd\x42" + sleb(struct.unpack("<q", struct.pack("<d", -7.25))[0]) + b"\x51", 7)
            # bit 8..11: f32 min/max on (-0.0, +0.0) both orders
            c0 += check_bit(f32b(neg0_32) + f32b(0) + b"\x96\xbc\x41" + sleb(-2147483648) + b"\x46", 8)
            c0 += check_bit(f32b(0) + f32b(neg0_32) + b"\x96\xbc\x41" + sleb(-2147483648) + b"\x46", 9)
            c0 += check_bit(f32b(neg0_32) + f32b(0) + b"\x97\xbc\x45", 10)
            c0 += check_bit(f32b(0) + f32b(neg0_32) + b"\x97\xbc\x45", 11)
            # bit 12..15: f64 min/max on (-0.0, +0.0) both orders
            c0 += check_bit(f64b(neg0_64) + f64b(0) + b"\xa4\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 12)
            c0 += check_bit(f64b(0) + f64b(neg0_64) + b"\xa4\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 13)
            c0 += check_bit(f64b(neg0_64) + f64b(0) + b"\xa5\xbd\x50", 14)
            c0 += check_bit(f64b(0) + f64b(neg0_64) + b"\xa5\xbd\x50", 15)
            # bit 16..17: f32 & f64 min/max NaN propagation (both operand orders -> result != result)
            c0 += check_bit(
                f32c(1.0) + f32b(qnan32) + b"\x96\x22\x00\x20\x00\x5c"
                + f32b(qnan32) + f32c(1.0) + b"\x97\x22\x00\x20\x00\x5c\x71",
                16,
            )
            c0 += check_bit(
                f64c(1.0) + f64b(qnan64) + b"\xa4\x22\x01\x20\x01\x62"
                + f64b(qnan64) + f64c(1.0) + b"\xa5\x22\x01\x20\x01\x62\x71",
                17,
            )
            # bit 18: nested VK_FACC spill & chained FP expr:
            # sqrt(3.0*3.0 + 4.0*4.0) + promote(demote(1.5 + 2.5)) + select(2.0*3.0, 9.0*9.0, 1) == 5.0 + 4.0 + 6.0 == 15.0
            c0 += check_bit(
                f64c(3.0) + f64c(3.0) + b"\xa2"
                + f64c(4.0) + f64c(4.0) + b"\xa2\xa0\x9f"
                + f64c(1.5) + f64c(2.5) + b"\xa0\xb6\xbb\xa0"
                + f64c(2.0) + f64c(3.0) + b"\xa2"
                + f64c(9.0) + f64c(9.0) + b"\xa2\x41\x01\x1b\xa0"
                + f64c(15.0) + b"\x61",
                18,
            )
            b_p3_arith = fn_body(b"\x02\x01\x7d\x01\x7c", c0)

            # fn 1: fp_rounding() -> 18-bit mask covering f32 & f64 ceil/floor/trunc/nearest + -0.0 + ties-to-even + Inf/NaN/large
            c1 = b"\x42\x00"
            c1 += check_bit(f64c(1.25) + b"\x9b" + f64c(2.0) + b"\x61", 0)  # f64.ceil(1.25) == 2.0
            c1 += check_bit(f64c(-0.5) + b"\x9b\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 1)  # f64.ceil(-0.5) == -0.0
            c1 += check_bit(f64c(-1.25) + b"\x9c" + f64c(-2.0) + b"\x61", 2)  # f64.floor(-1.25) == -2.0
            c1 += check_bit(f64b(neg0_64) + b"\x9c\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 3)  # f64.floor(-0.0) == -0.0
            c1 += check_bit(f64c(-1.75) + b"\x9d" + f64c(-1.0) + b"\x61", 4)  # f64.trunc(-1.75) == -1.0
            c1 += check_bit(f64c(-0.5) + b"\x9d\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 5)  # f64.trunc(-0.5) == -0.0
            c1 += check_bit(f64c(0.5) + b"\x9e\xbd\x50", 6)  # f64.nearest(0.5) == +0.0
            c1 += check_bit(f64c(-0.5) + b"\x9e\xbd\x42" + sleb(-9223372036854775808) + b"\x51", 7)  # f64.nearest(-0.5) == -0.0
            c1 += check_bit(f64c(1.5) + b"\x9e" + f64c(2.0) + b"\x61", 8)  # f64.nearest(1.5) == 2.0
            c1 += check_bit(f64c(2.5) + b"\x9e" + f64c(2.0) + b"\x61", 9)  # f64.nearest(2.5) == 2.0 (ties to even)
            c1 += check_bit(f64c(-2.5) + b"\x9e" + f64c(-2.0) + b"\x61", 10)  # f64.nearest(-2.5) == -2.0 (ties to even)
            c1 += check_bit(f64c(float(1 << 52) + 3.0) + b"\x9d" + f64c(float(1 << 52) + 3.0) + b"\x61", 11)  # |x| >= 2^52 unchanged
            c1 += check_bit(f64c(float("inf")) + b"\x9b" + f64c(float("inf")) + b"\x61", 12)  # ceil(+Inf) == +Inf
            c1 += check_bit(f64b(qnan64) + b"\x9e\x22\x00\x20\x00\x62", 13)  # nearest(NaN) is NaN
            c1 += check_bit(f32c(-0.5) + b"\x8d\xbc\x41" + sleb(-2147483648) + b"\x46", 14)  # f32.ceil(-0.5f) == -0.0f
            c1 += check_bit(f32c(-0.5) + b"\x8e" + f32c(-1.0) + b"\x5b", 15)  # f32.floor(-0.5f) == -1.0f
            c1 += check_bit(f32c(-1.75) + b"\x8f" + f32c(-1.0) + b"\x5b", 16)  # f32.trunc(-1.75f) == -1.0f
            c1 += check_bit(f32c(2.5) + b"\x90" + f32c(2.0) + b"\x5b", 17)  # f32.nearest(2.5f) == 2.0f
            b_p3_round = fn_body(b"\x01\x01\x7c", c1)

            # fn 2: fp_cmp_conv_sat() -> 24-bit mask covering all 12 cmps (ordered + NaN), all 10 int<->float/promote/demote,
            #       all 8 valid boundary trapping truncs, and all 8 trunc_sat opcodes!
            c2 = b"\x42\x00"
            # bit 0: f32 ordered comparisons: (1<2) & (2>1) & (1<=1) & (2>=2) & (1!=2) & (-0==+0)
            c2 += check_bit(
                f32c(1.0) + f32c(2.0) + b"\x5d"
                + f32c(2.0) + f32c(1.0) + b"\x5e\x71"
                + f32c(1.0) + f32c(1.0) + b"\x5f\x71"
                + f32c(2.0) + f32c(2.0) + b"\x60\x71"
                + f32c(1.0) + f32c(2.0) + b"\x5c\x71"
                + f32b(neg0_32) + f32b(0) + b"\x5b\x71",
                0,
            )
            # bit 1: f32 NaN comparisons: ne=1, eq/lt/gt/le/ge all 0
            c2 += check_bit(
                f32b(qnan32) + f32b(qnan32) + b"\x5c"
                + f32b(qnan32) + f32b(qnan32) + b"\x5b\x45\x71"
                + f32b(qnan32) + f32c(1.0) + b"\x5d\x45\x71"
                + f32b(qnan32) + f32c(1.0) + b"\x5e\x45\x71"
                + f32b(qnan32) + f32c(1.0) + b"\x5f\x45\x71"
                + f32b(qnan32) + f32c(1.0) + b"\x60\x45\x71",
                1,
            )
            # bit 2: f64 ordered comparisons
            c2 += check_bit(
                f64c(1.0) + f64c(2.0) + b"\x63"
                + f64c(2.0) + f64c(1.0) + b"\x64\x71"
                + f64c(1.0) + f64c(1.0) + b"\x65\x71"
                + f64c(2.0) + f64c(2.0) + b"\x66\x71"
                + f64c(1.0) + f64c(2.0) + b"\x62\x71"
                + f64b(neg0_64) + f64b(0) + b"\x61\x71",
                2,
            )
            # bit 3: f64 NaN comparisons
            c2 += check_bit(
                f64b(qnan64) + f64b(qnan64) + b"\x62"
                + f64b(qnan64) + f64b(qnan64) + b"\x61\x45\x71"
                + f64b(qnan64) + f64c(1.0) + b"\x63\x45\x71"
                + f64b(qnan64) + f64c(1.0) + b"\x64\x45\x71"
                + f64b(qnan64) + f64c(1.0) + b"\x65\x45\x71"
                + f64b(qnan64) + f64c(1.0) + b"\x66\x45\x71",
                3,
            )
            # bit 4..7: f32.convert_{i32_s,i32_u,i64_s,i64_u} including >=2^63 u64
            c2 += check_bit(b"\x41" + sleb(-42) + b"\xb2" + f32c(-42.0) + b"\x5b", 4)
            c2 += check_bit(b"\x41" + sleb(-2147483648) + b"\xb3" + f32c(2147483648.0) + b"\x5b", 5)
            c2 += check_bit(b"\x42" + sleb(-1000000) + b"\xb4" + f32c(-1000000.0) + b"\x5b", 6)
            c2 += check_bit(b"\x42" + sleb(-1) + b"\xb5\xbc\x41" + sleb(0x5F800000) + b"\x46", 7)
            # bit 8..11: f64.convert_{i32_s,i32_u,i64_s,i64_u} including sticky-bit rounding above 2^63!
            c2 += check_bit(b"\x41" + sleb(-42) + b"\xb7" + f64c(-42.0) + b"\x61", 8)
            c2 += check_bit(b"\x41" + sleb(-1) + b"\xb8" + f64c(4294967295.0) + b"\x61", 9)
            c2 += check_bit(b"\x42" + sleb(-1000000000000) + b"\xb9" + f64c(-1000000000000.0) + b"\x61", 10)
            # 0x8000000000000401 signed is -9223372036854774783; must round UP (sticky bit 1!) to 0x43e0000000000001
            c2 += check_bit(b"\x42" + sleb(-9223372036854774783) + b"\xba\xbd\x42" + sleb(0x43E0000000000001) + b"\x51", 11)
            # bit 12: f32.demote_f64 + f64.promote_f32 + reinterpret roundtrips
            c2 += check_bit(
                f64c(1.5) + b"\xb6\xbb" + f64c(1.5) + b"\x61"
                + b"\x41" + sleb(0x3FC00000) + b"\xbe" + f32c(1.5) + b"\x5b\x71"
                + b"\x42" + sleb(0x3FF8000000000000) + b"\xbf" + f64c(1.5) + b"\x61\x71",
                12,
            )
            # bit 13..16: valid boundary trapping truncs (i32_s, i32_u, i64_s, i64_u) for f64
            c2 += check_bit(f64c(-2147483648.9) + b"\xaa\x41" + sleb(-2147483648) + b"\x46", 13)
            c2 += check_bit(f64c(4294967295.9) + b"\xab\x41" + sleb(-1) + b"\x46", 14)
            c2 += check_bit(f64c(-9223372036854775808.0) + b"\xb0\x42" + sleb(-9223372036854775808) + b"\x51", 15)
            c2 += check_bit(f64c(9223372036854775808.0 + 2048.0) + b"\xb1\x42" + sleb(-9223372036854773760) + b"\x51", 16)
            # bit 17..18: valid boundary trapping truncs for f32 (i32_s/u, i64_s/u)
            c2 += check_bit(
                f32c(-2147483648.0) + b"\xa8\x41" + sleb(-2147483648) + b"\x46"
                + f32c(4294967040.0) + b"\xa9\x41" + sleb(-256) + b"\x46\x71",
                17,
            )
            c2 += check_bit(
                f32c(-9223372036854775808.0) + b"\xae\x42" + sleb(-9223372036854775808) + b"\x51"
                + f32c(9223372036854775808.0) + b"\xaf\x42" + sleb(-9223372036854775808) + b"\x51\x71",
                18,
            )
            # bit 19..22: all 8 saturating truncations (0xfc 0..7): NaN->0, -Inf->min, +Inf->max
            c2 += check_bit(
                f32b(qnan32) + b"\xfc\x00\x45"
                + f32c(float("-inf")) + b"\xfc\x00\x41" + sleb(-2147483648) + b"\x46\x71"
                + f32c(float("inf")) + b"\xfc\x00\x41" + sleb(2147483647) + b"\x46\x71"
                + f32c(-5.0) + b"\xfc\x01\x45\x71"
                + f32c(float("inf")) + b"\xfc\x01\x41" + sleb(-1) + b"\x46\x71",
                19,
            )
            c2 += check_bit(
                f64b(qnan64) + b"\xfc\x02\x45"
                + f64c(float("-inf")) + b"\xfc\x02\x41" + sleb(-2147483648) + b"\x46\x71"
                + f64c(float("inf")) + b"\xfc\x02\x41" + sleb(2147483647) + b"\x46\x71"
                + f64c(-1.0) + b"\xfc\x03\x45\x71"
                + f64c(1e30) + b"\xfc\x03\x41" + sleb(-1) + b"\x46\x71",
                20,
            )
            c2 += check_bit(
                f32b(qnan32) + b"\xfc\x04\x50"
                + f32c(float("-inf")) + b"\xfc\x04\x42" + sleb(-9223372036854775808) + b"\x51\x71"
                + f32c(float("inf")) + b"\xfc\x04\x42" + sleb(9223372036854775807) + b"\x51\x71"
                + f32c(-1.0) + b"\xfc\x05\x50\x71"
                + f32c(float("inf")) + b"\xfc\x05\x42" + sleb(-1) + b"\x51\x71",
                21,
            )
            c2 += check_bit(
                f64b(qnan64) + b"\xfc\x06\x50"
                + f64c(float("-inf")) + b"\xfc\x06\x42" + sleb(-9223372036854775808) + b"\x51\x71"
                + f64c(float("inf")) + b"\xfc\x06\x42" + sleb(9223372036854775807) + b"\x51\x71"
                + f64c(-1.0) + b"\xfc\x07\x50\x71"
                + f64c(1e30) + b"\xfc\x07\x42" + sleb(-1) + b"\x51\x71",
                22,
            )
            # bit 23: f64.trunc_sat_u on large valid in-range > 2^63 (9223372036854775808.0 + 4096.0)
            c2 += check_bit(f64c(9223372036854775808.0 + 4096.0) + b"\xfc\x07\x42" + sleb(-9223372036854771712) + b"\x51", 23)
            b_p3_cmp = fn_body(b"\x00", c2)

            # fn 3: fp_trunc_trap(which: i64) -> i64 (must trap with code 4 for each invalid truncation case 0..7)
            c3 = (
                b"\x20\x00\x42\x00\x51\x04\x40" + f64b(qnan64) + b"\xb0\x0f\x0b"  # 0: i64_s(NaN)
                + b"\x20\x00\x42\x01\x51\x04\x40" + f64c(float("inf")) + b"\xb0\x0f\x0b"  # 1: i64_s(+Inf)
                + b"\x20\x00\x42\x02\x51\x04\x40" + f64c(-2147483649.0) + b"\xaa\xad\x0f\x0b"  # 2: i32_s(-2^31-1)
                + b"\x20\x00\x42\x03\x51\x04\x40" + f64c(2147483648.0) + b"\xaa\xad\x0f\x0b"  # 3: i32_s(2^31)
                + b"\x20\x00\x42\x04\x51\x04\x40" + f64c(-1.0) + b"\xab\xad\x0f\x0b"  # 4: i32_u(-1.0)
                + b"\x20\x00\x42\x05\x51\x04\x40" + f64c(4294967296.0) + b"\xab\xad\x0f\x0b"  # 5: i32_u(2^32)
                + b"\x20\x00\x42\x06\x51\x04\x40" + f64c(9223372036854775808.0) + b"\xb0\x0f\x0b"  # 6: i64_s(2^63)
                + b"\x20\x00\x42\x07\x51\x04\x40" + f64c(-1.0) + b"\xb1\x0f\x0b"  # 7: i64_u(-1.0)
                + b"\x42\x00"
            )
            b_p3_trap = fn_body(b"\x00", c3)

            # fn 4: fp_leibniz_pi(iters: i64) -> i64: leaf f64 loop with 4 register-pinned locals (p0=n, l1=k, l2=acc, l3=sign)
            # returns trunc(4.0 * sum_{k=0}^{n-1} (sign / (2k+1)) * 1_000_000.0) -> 3141592 for n=10_000_000!
            b_p3_pi = fn_body(
                b"\x02\x01\x7e\x02\x7c",  # l1: i64, l2: f64, l3: f64
                f64c(0.0) + b"\x21\x02"
                + f64c(1.0) + b"\x21\x03"
                + b"\x03\x40"
                # acc = acc + sign / (f64(k*2 + 1))
                + b"\x20\x02\x20\x03\x20\x01\x42\x01\x86\x42\x01\x7c\xb9\xa3\xa0\x21\x02"
                # sign = -sign
                + b"\x20\x03\x9a\x21\x03"
                # k += 1; br_if 0 (k < n)
                + b"\x20\x01\x42\x01\x7c\x22\x01\x20\x00\x53\x0d\x00\x0b"
                + b"\x20\x02" + f64c(4000000.0) + b"\xa2\xb0",
            )
            p3_wasm = out_dir / "phase3_hw_fp.wasm"
            p3_wasm.write_bytes(
                b"\x00asm\x01\x00\x00\x00"
                + p3_tsec + p3_fsec + p3_esec
                + sec(10, vec([b_p3_arith, b_p3_round, b_p3_cmp, b_p3_trap, b_p3_pi]))
            )
            r_p3a = json.loads(run_cmd([self.terrane, "run", str(p3_wasm), "--aot", "--fn", "fp_arith_minmax", "--json"], cwd=out_dir).stdout)
            assert r_p3a["ok"] is True and r_p3a["return"] == (1 << 19) - 1, f"fp_arith_minmax mismatch: {r_p3a} (bin={bin(r_p3a.get('return', 0))})"
            r_p3r = json.loads(run_cmd([self.terrane, "run", str(p3_wasm), "--aot", "--fn", "fp_rounding", "--json"], cwd=out_dir).stdout)
            assert r_p3r["ok"] is True and r_p3r["return"] == (1 << 18) - 1, f"fp_rounding mismatch: {r_p3r} (bin={bin(r_p3r.get('return', 0))})"
            r_p3c = json.loads(run_cmd([self.terrane, "run", str(p3_wasm), "--aot", "--fn", "fp_cmp_conv_sat", "--json"], cwd=out_dir).stdout)
            assert r_p3c["ok"] is True and r_p3c["return"] == (1 << 24) - 1, f"fp_cmp_conv_sat mismatch: {r_p3c} (bin={bin(r_p3c.get('return', 0))})"
            for case_i in range(8):
                r_pt = run_cmd([self.terrane, "run", str(p3_wasm), "--aot", "--fn", "fp_trunc_trap", "--args", str(case_i), "--json"], cwd=out_dir, expect_ok=False)
                assert r_pt.returncode != 0, f"expected trap=4 for fp_trunc_trap({case_i}), got {r_pt.stdout}"
                tj = json.loads(r_pt.stdout)
                assert tj["ok"] is False and tj["trap"] == 4, f"expected trap=4 for fp_trunc_trap({case_i}), got {tj}"
            r_pi = json.loads(run_cmd([self.terrane, "run", str(p3_wasm), "--aot", "--fn", "fp_leibniz_pi", "--args", "10000000", "--json"], cwd=out_dir).stdout)
            assert r_pi["ok"] is True and r_pi["return"] == 3141592, f"unexpected fp_leibniz_pi(10M): {r_pi}"
            # Also verify cross-target compilation of hardware FP module for all 4 OS/arch targets
            for tgt_name, hdr_ok in target_checks:
                fp_out = out_dir / f"p3_fp_{tgt_name}.bin"
                run_cmd([self.terrane, "build", str(p3_wasm), "--target", tgt_name, "-o", str(fp_out)], cwd=out_dir)
                fb = fp_out.read_bytes()
                assert len(fb) > 4096 and hdr_ok(fb), f"bad FP wasm AOT header for --target {tgt_name}"

            # 3. `--z3 <solver.wasm>` & `--z3 wasm` end-to-end WASI Preview 1 SMT solver fallback.
            # Build a WASI P1 solver .wasm that reads stdin via fd_read(0), counts `(reset)` occurrences
            # (so total queries = resets + 1), and emits `<verdict>\n` once per query on fd_write(1).
            def make_wasi_smt_solver(verdict: bytes) -> bytes:
                st_sec = sec(1, vec([b"\x60\x04\x7f\x7f\x7f\x7f\x01\x7f", b"\x60\x00\x00"]))
                simp_sec = sec(
                    2,
                    vec([
                        wname("wasi_snapshot_preview1") + wname("fd_read") + b"\x00" + uleb(0),
                        wname("wasi_snapshot_preview1") + wname("fd_write") + b"\x00" + uleb(0),
                    ]),
                )
                sfn_sec = sec(3, vec([uleb(1)]))
                smem_sec = sec(5, vec([b"\x00\x02"]))
                sexp_sec = sec(7, vec([wname("memory") + b"\x02" + uleb(0), wname("_start") + b"\x00" + uleb(2)]))
                # local 0 = nread, local 1 = idx, local 2 = qcnt (starts at 1)
                # Read up to 65536 bytes into 0x1000, count '(' 'r' 'e' 's' 'e' 't' ')' occurrences -> qcnt += 1,
                # then write `verdict` qcnt times to stdout.
                sb_start = fn_body(
                    b"\x01\x03\x7f",
                    b"\x41" + sleb(0x200) + b"\x41" + sleb(0x1000) + b"\x36\x02\x00"
                    + b"\x41" + sleb(0x204) + b"\x41" + sleb(60000) + b"\x36\x02\x00"
                    + b"\x41\x00\x41" + sleb(0x200) + b"\x41\x01\x41" + sleb(0x210) + b"\x10\x00\x1a"
                    + b"\x41" + sleb(0x210) + b"\x28\x02\x00\x21\x00"  # local0 = nread
                    + b"\x41\x00\x21\x01\x41\x01\x21\x02"  # i=0, qcnt=1
                    + b"\x02\x40\x03\x40"
                    + b"\x20\x01\x41\x07\x6a\x20\x00\x4a\x0d\x01"  # if i+7 > nread break
                    + b"\x20\x01\x41" + sleb(0x1000) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("(")) + b"\x46"
                    + b"\x20\x01\x41" + sleb(0x1001) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("r")) + b"\x46\x71"
                    + b"\x20\x01\x41" + sleb(0x1002) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("e")) + b"\x46\x71"
                    + b"\x20\x01\x41" + sleb(0x1003) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("s")) + b"\x46\x71"
                    + b"\x20\x01\x41" + sleb(0x1004) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("e")) + b"\x46\x71"
                    + b"\x20\x01\x41" + sleb(0x1005) + b"\x6a\x2d\x00\x00\x41" + sleb(ord("t")) + b"\x46\x71"
                    + b"\x20\x01\x41" + sleb(0x1006) + b"\x6a\x2d\x00\x00\x41" + sleb(ord(")")) + b"\x46\x71"
                    + b"\x04\x40\x20\x02\x41\x01\x6a\x21\x02\x0b"
                    + b"\x20\x01\x41\x01\x6a\x21\x01\x0c\x00\x0b\x0b"
                    + b"\x41" + sleb(0x200) + b"\x41" + sleb(0x100) + b"\x36\x02\x00"
                    + b"\x41" + sleb(0x204) + b"\x41" + sleb(len(verdict)) + b"\x36\x02\x00"
                    + b"\x02\x40\x03\x40\x20\x02\x45\x0d\x01"
                    + b"\x41\x01\x41" + sleb(0x200) + b"\x41\x01\x41" + sleb(0x210) + b"\x10\x01\x1a"
                    + b"\x20\x02\x41\x01\x6b\x21\x02\x0c\x00\x0b\x0b",
                )
                scode_sec = sec(10, vec([sb_start]))
                sdata_sec = sec(11, vec([b"\x00\x41" + sleb(0x100) + b"\x0b" + uleb(len(verdict)) + verdict]))
                return b"\x00asm\x01\x00\x00\x00" + st_sec + simp_sec + sfn_sec + smem_sec + sexp_sec + scode_sec + sdata_sec

            unsat_wasm = out_dir / "unsat_solver.wasm"
            sat_wasm = out_dir / "sat_solver.wasm"
            unsat_wasm.write_bytes(make_wasi_smt_solver(b"unsat\n"))
            sat_wasm.write_bytes(make_wasi_smt_solver(b"sat\n"))

            p_trn = out_dir / "p.trn"
            p_trn.write_text(
                "(module p\n  (fn inc (params (val x i64)) (eff) (req (and (ge x 0) (le x 10))) (ens (ge result 1)) (ret i64) (body (ret (add x 1)))))\n",
                encoding="utf-8",
            )
            rz_ok = json.loads(
                run_cmd([self.terrane, "prove", str(p_trn), "--z3", str(unsat_wasm), "--no-cache", "--json"], cwd=out_dir).stdout
            )
            assert rz_ok["passed"] is True and rz_ok["proved"] == rz_ok["total"] and rz_ok["total"] >= 1, f"unexpected --z3 <wasm>: {rz_ok}"

            rz_sat = run_cmd([self.terrane, "prove", str(p_trn), "--z3", str(sat_wasm), "--no-cache", "--json"], cwd=out_dir, expect_ok=False)
            assert rz_sat.returncode != 0 and json.loads(rz_sat.stdout)["passed"] is False

            # Auto-discovery of `.terrane/z3.wasm` when `--z3 wasm` is passed on `terrane verify`:
            (out_dir / ".terrane").mkdir(exist_ok=True)
            (out_dir / ".terrane/z3.wasm").write_bytes(unsat_wasm.read_bytes())
            (out_dir / "plates/z3w/.trn").mkdir(parents=True, exist_ok=True)
            (out_dir / "plates/z3w/_plate.trn.v.md").write_text("# z3w\n\n## Permissions\n- Only: `pure`\n", encoding="utf-8")
            (out_dir / "plates/z3w/demo.trn.v.md").write_text(
                "# z3w/demo\n\n## Behavior\n\n### `inc(x: int) -> int`\n- Given `0 <= x <= 10`\n- Returns `result >= 1`\n\n| x | returns |\n| --- | --- |\n| 5 | 6 |\n",
                encoding="utf-8",
            )
            (out_dir / "plates/z3w/.trn/demo.trn").write_text(
                "(module z3w/demo\n  (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))\n",
                encoding="utf-8",
            )
            rz_v = run_cmd([self.terrane, "verify", "plates/z3w/demo.trn.v.md", "--z3", "wasm", "--no-cache"], cwd=out_dir)
            assert b"verify ok:" in rz_v.stdout, f"unexpected --z3 wasm verify: {rz_v.stdout!r} {rz_v.stderr!r}"

            rz_miss = run_cmd([self.terrane, "prove", str(p_trn), "--z3", str(out_dir / "missing.wasm")], cwd=out_dir, expect_ok=False)
            assert rz_miss.returncode != 0 and b"wasm SMT solver not found" in rz_miss.stderr

    def test_native_clock_rng_and_fs_rename(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_clk_rng_ren_") as td:
            out_dir = Path(td)
            mod_trn = out_dir / "prim_probe.trn"
            mod_trn.write_text(
                """(module prim_probe
  (fn print_kv (params (ref k bytes) (val v i64)) (eff io) (ret unit) (body
    (do (host io.write_bytes k))
    (do (host io.write_bytes "="))
    (do (host io.write_i64 v))
    (do (host io.write_bytes "\\n"))))
  (fn main (params (ref args bytes)) (eff io clock rng alloc fs) (ret i64) (body
    (let t0 (host clock.now))
    (do (host clock.sleep_ms 0))
    (do (host clock.sleep_ms -5))
    (do (host clock.sleep_ms 30))
    (let t1 (host clock.now))
    (let r0 (host rng.next_i64))
    (let r1 (host rng.next_i64))
    (let r2 (host rng.next_i64))
    (let w1 (host fs.write_bytes "a.txt" "hello-v1"))
    (let rn1 (host fs.rename "a.txt" "b.txt"))
    (let ex_a (host fs.exists "a.txt"))
    (let b1 (host fs.read_bytes "b.txt"))
    ; Atomic overwrite: write b.txt.tmp -> rename over existing b.txt
    (let w2 (host fs.write_bytes "b.txt.tmp" "hello-v2-atomic"))
    (let rn2 (host fs.rename "b.txt.tmp" "b.txt"))
    (let ex_tmp (host fs.exists "b.txt.tmp"))
    (let b2 (host fs.read_bytes "b.txt"))
    (let rn_miss (host fs.rename "missing.txt" "c.txt"))
    (let rn_empty1 (host fs.rename "" "c.txt"))
    (let rn_empty2 (host fs.rename "b.txt" ""))
    (let rn_nul (host fs.rename "b.txt\\x00bad" "c.txt"))
    (do (call print_kv "t0" t0))
    (do (call print_kv "t1" t1))
    (do (call print_kv "r0" r0))
    (do (call print_kv "r1" r1))
    (do (call print_kv "r2" r2))
    (do (call print_kv "w1" (select w1 1 0)))
    (do (call print_kv "rn1" (select rn1 1 0)))
    (do (call print_kv "ex_a" (select ex_a 1 0)))
    (do (call print_kv "w2" (select w2 1 0)))
    (do (call print_kv "rn2" (select rn2 1 0)))
    (do (call print_kv "ex_tmp" (select ex_tmp 1 0)))
    (do (call print_kv "rn_miss" (select rn_miss 1 0)))
    (do (call print_kv "rn_empty1" (select rn_empty1 1 0)))
    (do (call print_kv "rn_empty2" (select rn_empty2 1 0)))
    (do (call print_kv "rn_nul" (select rn_nul 1 0)))
    (do (host io.write_bytes "b1=")) (do (host io.write_bytes b1)) (do (host io.write_bytes "\\n"))
    (do (host io.write_bytes "b2=")) (do (host io.write_bytes b2)) (do (host io.write_bytes "\\n"))
    (ret 0))))
""",
                encoding="utf-8",
            )
            bin_path = out_dir / ("prim_probe.exe" if IS_WINDOWS else "prim_probe")
            run_cmd([self.terrane, "emit", str(mod_trn), "--native", "-o", str(bin_path)], cwd=out_dir)
            res = run_cmd([str(bin_path)], cwd=out_dir)
            kv: dict[str, str] = {}
            for line in res.stdout.decode("utf-8").splitlines():
                if "=" in line:
                    k, v = line.split("=", 1)
                    kv[k] = v
            t0 = int(kv["t0"])
            t1 = int(kv["t1"])
            assert t0 >= 1_700_000_000_000, f"expected real Unix epoch ms, got t0={t0}"
            assert t1 - t0 >= 15, f"expected sleep_ms(30) to advance clock >= 15ms, got delta={t1 - t0} (t0={t0}, t1={t1})"
            rvals = {int(kv["r0"]), int(kv["r1"]), int(kv["r2"])}
            assert len(rvals) >= 2, f"expected CSPRNG entropy across 3 calls, got {rvals}"
            assert kv["w1"] == "1" and kv["rn1"] == "1" and kv["ex_a"] == "0", f"rename failed: {kv}"
            assert kv["b1"] == "hello-v1", f"unexpected b1: {kv}"
            assert kv["w2"] == "1" and kv["rn2"] == "1" and kv["ex_tmp"] == "0", f"atomic replace failed: {kv}"
            assert kv["b2"] == "hello-v2-atomic", f"unexpected b2: {kv}"
            assert kv["rn_miss"] == "0" and kv["rn_empty1"] == "0" and kv["rn_empty2"] == "0" and kv["rn_nul"] == "0", (
                f"invalid rename should fail: {kv}"
            )
            assert (out_dir / "b.txt").read_text(encoding="utf-8") == "hello-v2-atomic"
            assert not (out_dir / "a.txt").exists() and not (out_dir / "b.txt.tmp").exists()

            # Cross-compile for all 4 OS/arch targets and verify executable headers
            target_checks = [
                ("linux-x86_64", lambda b: b[:4] == b"\x7fELF" and b[18] == 62 and b[19] == 0),
                ("linux-arm64", lambda b: b[:4] == b"\x7fELF" and b[18] == 183 and b[19] == 0),
                ("macos-arm64", lambda b: b[:4] == b"\xcf\xfa\xed\xfe" and b[4:8] == b"\x0c\x00\x00\x01"),
                ("windows-x86_64", lambda b: b[:2] == b"MZ"),
            ]
            for tgt_name, hdr_ok in target_checks:
                t_out = out_dir / f"prim_{tgt_name}.bin"
                run_cmd([self.terrane, "emit", str(mod_trn), "--target", tgt_name, "-o", str(t_out)], cwd=out_dir)
                tb = t_out.read_bytes()
                assert len(tb) > 2048 and hdr_ok(tb), f"bad header for {tgt_name}: {tb[:16]!r}"

            # Also verify std/fs/file::write_atomic & std/time/clock::sleep_ms via a real linked Plate
            ws_dir = out_dir / "ws"
            for sub in ("core", "time", "rand", "fs"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws_dir / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws_dir / "plates" / "std" / "_plate.trn.v.md")
            plate_dir = ws_dir / "plates" / "app_plate"
            (plate_dir / ".trn").mkdir(parents=True)
            (plate_dir / "_plate.trn.v.md").write_text(
                "# app_plate\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs`\n",
                encoding="utf-8",
            )
            (plate_dir / "main.trn.v.md").write_text(
                "# app_plate/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs`\n\n"
                "## Dependencies\n- `std/time` (allow: `clock`)\n- `std/rand` (allow: `rng`)\n- `std/fs` (allow: `alloc, fs`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Returns `result >= 0`\n",
                encoding="utf-8",
            )
            (plate_dir / ".trn/main.trn").write_text(
                """(module app_plate/main
  (use std/time/clock as clk)
  (use std/rand/prng as prng)
  (use std/fs/file as fs)
  (fn main (params (ref args bytes)) (eff alloc io clock rng fs) (ret i64) (body
    (let t0 (call clk::now_ms))
    (do (call clk::sleep_ms 20))
    (let el (call clk::elapsed_ms t0))
    (let b (call prng::next_bounded 1000))
    (let ok1 (call fs::write_atomic "state.dat" "atomic-ok"))
    (let got (call fs::read_bytes "state.dat"))
    (if (and ok1 (ge el 10) (ge b 0) (lt b 1000) (eq (len got) 9))
      (then (do (host io.write_bytes got)) (ret 0)))
    (ret 1))))
""",
                encoding="utf-8",
            )
            p_bin = out_dir / exe("app_plate_bin")
            run_cmd([self.terrane, "build", "plates/app_plate", "--native", "--no-cache", "-o", str(p_bin)], cwd=ws_dir)
            p_res = run_cmd([str(p_bin)], cwd=out_dir)
            assert p_res.stdout == b"atomic-ok", f"unexpected app_plate output: {p_res.stdout!r}"
            assert (out_dir / "state.dat").read_text(encoding="utf-8") == "atomic-ok"
            assert not (out_dir / "state.dat.tmp").exists()

    def test_std_text_and_durable_file_store(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_text_fstore_") as td:
            out_dir = Path(td)
            ws_dir = out_dir / "ws"
            for sub in ("core", "alloc", "cli", "time", "fs", "text", "db"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws_dir / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws_dir / "plates" / "std" / "_plate.trn.v.md")
            plate_dir = ws_dir / "plates" / "kv_cli"
            (plate_dir / ".trn").mkdir(parents=True)
            (plate_dir / "_plate.trn.v.md").write_text(
                "# kv_cli\n\n## Permissions\n- Only: `alloc, io, clock, fs`\n",
                encoding="utf-8",
            )
            (plate_dir / "main.trn.v.md").write_text(
                "# kv_cli/main\n\n## Permissions\n- Only: `alloc, io, clock, fs`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/cli` (allow: `alloc`)\n"
                "- `std/time` (allow: `clock`)\n"
                "- `std/text` (allow: `alloc`)\n"
                "- `std/db` (allow: `alloc, fs`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Returns `result >= 0`\n",
                encoding="utf-8",
            )
            (plate_dir / ".trn/main.trn").write_text(
                """(module kv_cli/main
  (use std/core/cursor as cur)
  (use std/cli/args as cli)
  (use std/time/clock as clk)
  (use std/text/str as str)
  (use std/db/file_store as store)

  (fn main (params (ref args bytes)) (eff alloc io clock fs) (ret i64) (body
    (let vflags "--db\\x00-d")
    (let cmd (call cli::positional_at args 0 vflags))
    (let db_path (call cli::option_str args "--db" "-d" "store.tkv"))
    (if (call cur::bytes_eq cmd "put")
      (then
        (let k (call cli::positional_at args 1 vflags))
        (let v_raw (call cli::positional_at args 2 vflags))
        (let v (call str::url_decode v_raw))
        (if (call store::put db_path k v)
          (then (do (host io.write_bytes "ok\\n")) (ret 0)))
        (ret 1)))
    (if (call cur::bytes_eq cmd "get")
      (then
        (let k (call cli::positional_at args 1 vflags))
        (let v (call store::get_or_default db_path k "<missing>"))
        (do (host io.write_bytes v) (host io.write_bytes "\\n"))
        (ret 0)))
    (if (call cur::bytes_eq cmd "del")
      (then
        (let k (call cli::positional_at args 1 vflags))
        (if (call store::delete db_path k)
          (then (do (host io.write_bytes "deleted\\n")) (ret 0)))
        (ret 1)))
    (if (call cur::bytes_eq cmd "list")
      (then
        (let pfx (call cli::positional_at args 1 vflags))
        (let cnt (call store::count_prefix db_path pfx))
        (let keys (call store::list_prefix db_path pfx))
        (do (host io.write_bytes (call str::format_i64 cnt)) (host io.write_bytes "\\n"))
        (if (gt (len keys) 0) (then (do (host io.write_bytes keys) (host io.write_bytes "\\n"))))
        (ret 0)))
    (if (call cur::bytes_eq cmd "now")
      (then
        (let iso (call str::format_iso8601_utc (call clk::now_ms)))
        (do (host io.write_bytes iso) (host io.write_bytes "\\n"))
        (ret 0)))
    (ret 2))))
""",
                encoding="utf-8",
            )
            bin_path = out_dir / exe("kv_cli_bin")
            run_cmd([self.terrane, "build", "plates/kv_cli", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws_dir)
            db_file = out_dir / "todos.tkv"

            # Process 1: create entries (including URL-decoded spaces + newlines)
            assert run_cmd([str(bin_path), "--db", str(db_file), "put", "todo:1", "Buy+milk%0A2%25"], cwd=out_dir).stdout == b"ok\n"
            assert run_cmd([str(bin_path), "--db", str(db_file), "put", "todo:2", "Ship+Terrane%21"], cwd=out_dir).stdout == b"ok\n"
            assert run_cmd([str(bin_path), "--db", str(db_file), "put", "meta:ver", "1"], cwd=out_dir).stdout == b"ok\n"

            # Process 2 (fresh restart): update todo:1, delete todo:2, verify prefix list
            assert run_cmd([str(bin_path), "--db", str(db_file), "put", "todo:1", "Buy+oat+milk%0Aupdated"], cwd=out_dir).stdout == b"ok\n"
            assert run_cmd([str(bin_path), "--db", str(db_file), "del", "todo:2"], cwd=out_dir).stdout == b"deleted\n"
            lst = run_cmd([str(bin_path), "--db", str(db_file), "list", "todo:"], cwd=out_dir).stdout.decode("utf-8")
            assert lst == "1\ntodo:1\n", f"unexpected list output: {lst!r}"

            # Process 3 (fresh restart): read back persisted value + missing fallback + live ISO-8601 UTC timestamp
            assert run_cmd([str(bin_path), "--db", str(db_file), "get", "todo:1"], cwd=out_dir).stdout == b"Buy oat milk\nupdated\n"
            assert run_cmd([str(bin_path), "--db", str(db_file), "get", "todo:2"], cwd=out_dir).stdout == b"<missing>\n"
            assert run_cmd([str(bin_path), "--db", str(db_file), "get", "meta:ver"], cwd=out_dir).stdout == b"1\n"
            iso = run_cmd([str(bin_path), "now"], cwd=out_dir).stdout.decode("utf-8").strip()
            assert len(iso) == 20 and iso[4] == "-" and iso[7] == "-" and iso[10] == "T" and iso[19] == "Z", f"bad ISO-8601: {iso!r}"
            assert int(iso[:4]) >= 2024, f"unexpected UTC year in {iso!r}"
            assert db_file.is_file() and not (out_dir / "todos.tkv.tmp").exists()

    def test_std_http_serve_keepalive_and_chunked(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_http_srv_") as td:
            out_dir = Path(td)
            ws_dir = out_dir / "ws"
            for sub in ("core", "alloc", "json", "http"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws_dir / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws_dir / "plates" / "std" / "_plate.trn.v.md")
            plate_dir = ws_dir / "plates" / "echo_srv"
            (plate_dir / ".trn").mkdir(parents=True)
            (plate_dir / "_plate.trn.v.md").write_text(
                "# echo_srv\n\n## Permissions\n- Only: `alloc, io, net`\n",
                encoding="utf-8",
            )
            (plate_dir / "main.trn.v.md").write_text(
                "# echo_srv/main\n\n## Permissions\n- Only: `alloc, io, net`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/http` (allow: `alloc, net`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Returns `result >= 0`\n",
                encoding="utf-8",
            )
            (plate_dir / ".trn/main.trn").write_text(
                """(module echo_srv/main
  (use std/core/cursor as cur)
  (use std/http/server as http)
  (use std/http/serve as srv)

  (fn main (params (ref args bytes)) (eff alloc io net) (ret i64) (body
    (let packed (call srv::listen "127.0.0.1" 0))
    (if (lt packed 0) (then (ret 1)))
    (let lfd (call srv::listener_fd packed))
    (let port (call srv::listener_port packed))
    (do (host io.write_bytes "PORT="))
    (do (host io.write_i64 port))
    (do (host io.write_bytes "\\n"))
    (let_mut running true)
    (while (inv true) running
      (let cfd (call srv::accept lfd))
      (if (lt cfd 0) (then (break)))
      (arena_scope
        (let_mut leftover (alloc_bytes 0))
        (let_mut reqs 0)
        (while (inv (and (ge reqs 0) (le reqs 32))) (decreases (sub 32 reqs)) (lt reqs 32)
          (let req (call srv::read_request cfd leftover))
          (if (get req eof) (then (break)))
          (if (not (get req ok))
            (then
              (let _e (call srv::write_error cfd (get req status) false "bad request"))
              (break)))
          (let ka (and (get req keep_alive) (lt reqs 31)))
          (let meth (get req method))
          (let targ (get req target))
          (if (call http::path_match "/quit" targ)
            (then
              (let _w (call srv::write_envelope cfd (call http::ok_json "{\\"bye\\":true}") false))
              (set running false)
              (break)))
          (if (call http::path_match "/chunked" targ)
            (then
              (if (not (call srv::write_chunked cfd 200 "text/plain; charset=utf-8" "streamed-ok" ka))
                (then (break))))
            (elif (call http::path_match "/redirect" targ)
              (if (not (call srv::write_envelope cfd (call http::see_other "/health") ka))
                (then (break))))
            (elif (and (call cur::bytes_eq meth "POST") (call http::path_match "/echo" targ))
              (if (not (call srv::write_envelope cfd (call http::text_response 200 (get req body)) ka))
                (then (break))))
            (elif (call http::path_match "/health" targ)
              (if (not (call srv::write_envelope cfd (call http::ok_json "{\\"ok\\":true}") ka))
                (then (break))))
            (else
              (if (not (call srv::write_envelope cfd (call http::not_found "no route") ka))
                (then (break)))))
          (if (not ka) (then (break)))
          (set leftover (get req leftover))
          (set reqs (add reqs 1))))
      (do (call srv::close cfd)))
    (do (call srv::close lfd))
    (ret 0))))
""",
                encoding="utf-8",
            )
            bin_path = out_dir / exe("echo_srv_bin")
            run_cmd([self.terrane, "build", "plates/echo_srv", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws_dir)
            proc = subprocess.Popen(
                [str(bin_path)],
                cwd=out_dir,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                assert proc.stdout is not None
                first_line = proc.stdout.readline().decode("utf-8").strip()
                assert first_line.startswith("PORT="), f"expected PORT= line, got {first_line!r}"
                port = int(first_line.split("=", 1)[1])

                def recv_one_http(sock: socket.socket, buf: bytearray) -> tuple[bytes, bytes]:
                    while b"\r\n\r\n" not in buf:
                        ch = sock.recv(4096)
                        if not ch:
                            break
                        buf.extend(ch)
                    sep = buf.index(b"\r\n\r\n") + 4
                    head = bytes(buf[:sep])
                    del buf[:sep]
                    hl = head.lower()
                    if b"transfer-encoding: chunked" in hl:
                        out = bytearray()
                        while True:
                            while b"\r\n" not in buf:
                                buf.extend(sock.recv(4096))
                            nl = buf.index(b"\r\n")
                            sz = int(bytes(buf[:nl]), 16)
                            del buf[: nl + 2]
                            if sz == 0:
                                while len(buf) < 2:
                                    buf.extend(sock.recv(4096))
                                del buf[:2]
                                break
                            while len(buf) < sz + 2:
                                buf.extend(sock.recv(4096))
                            out.extend(buf[:sz])
                            del buf[: sz + 2]
                        return head, bytes(out)
                    cl = 0
                    for line in head.split(b"\r\n")[1:]:
                        if line.lower().startswith(b"content-length:"):
                            cl = int(line.split(b":", 1)[1].strip())
                    while len(buf) < cl:
                        buf.extend(sock.recv(4096))
                    body = bytes(buf[:cl])
                    del buf[:cl]
                    return head, body

                # 1. Single persistent keep-alive TCP socket: 5 sequential requests (incl. chunked req + chunked resp + pipelining!)
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    rbuf = bytearray()
                    # Req 1: GET /health
                    s.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    h1, b1 = recv_one_http(s, rbuf)
                    assert b"200 OK" in h1 and b"Connection: keep-alive" in h1 and b1 == b'{"ok":true}'
                    # Req 2: POST /echo with Content-Length
                    s.sendall(b"POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 11\r\n\r\nhello-fixed")
                    h2, b2 = recv_one_http(s, rbuf)
                    assert b"200 OK" in h2 and b2 == b"hello-fixed"
                    # Req 3: POST /echo with Transfer-Encoding: chunked
                    s.sendall(b"POST /echo HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nchunk\r\n4\r\n-req\r\n0\r\n\r\n")
                    h3, b3 = recv_one_http(s, rbuf)
                    assert b"200 OK" in h3 and b3 == b"chunk-req"
                    # Req 4 + 5 pipelined in ONE TCP write: GET /chunked + GET /redirect (Connection: close)
                    s.sendall(
                        b"GET /chunked HTTP/1.1\r\nHost: localhost\r\n\r\n"
                        b"GET /redirect HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
                    )
                    h4, b4 = recv_one_http(s, rbuf)
                    assert b"200 OK" in h4 and b"Transfer-Encoding: chunked" in h4 and b4 == b"streamed-ok"
                    h5, b5 = recv_one_http(s, rbuf)
                    assert b"303 See Other" in h5 and b"Location: /health" in h5 and b"Connection: close" in h5 and b5 == b""

                # 2. Request-smuggling rejection (conflicting TE + CL -> 400 Bad Request)
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    rbuf = bytearray()
                    s.sendall(b"POST /echo HTTP/1.1\r\nTransfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n")
                    hb, bb = recv_one_http(s, rbuf)
                    assert b"400 Bad Request" in hb and b'"error":' in bb

                # 3. Graceful shutdown via /quit
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    rbuf = bytearray()
                    s.sendall(b"GET /quit HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                    hq, bq = recv_one_http(s, rbuf)
                    assert b"200 OK" in hq and bq == b'{"bye":true}'
                proc.wait(timeout=5.0)
                assert proc.returncode == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5.0)

    def test_examples_todo_and_orders_native_servers(self) -> None:
        def recv_http(sock: socket.socket, buf: bytearray) -> tuple[bytes, bytes]:
            while b"\r\n\r\n" not in buf:
                chunk = sock.recv(4096)
                if not chunk:
                    raise AssertionError(f"EOF before HTTP headers: {bytes(buf)!r}")
                buf.extend(chunk)
            sep = buf.index(b"\r\n\r\n")
            head = bytes(buf[:sep])
            del buf[: sep + 4]
            cl = 0
            for hl in head.split(b"\r\n")[1:]:
                if hl.lower().startswith(b"content-length:"):
                    cl = int(hl.split(b":", 1)[1].strip())
            while len(buf) < cl:
                chunk = sock.recv(4096)
                if not chunk:
                    raise AssertionError("EOF mid HTTP body")
                buf.extend(chunk)
            body = bytes(buf[:cl])
            del buf[:cl]
            return head, body

        with tempfile.TemporaryDirectory(prefix="terrane_ex_srv_") as td:
            ws = Path(td)
            # 1. Verify and build upgraded dual-mode `examples/notes` binary (CLI + Pave Wasm HATEOAS + JSON REST API + SQLite).
            run_cmd([self.terrane, "verify", "examples/notes"], cwd=self.repo_root)
            notes_bin = ws / exe("notes")
            run_cmd(
                [self.terrane, "build", "examples/notes", "--native", "--no-cache", "-o", str(notes_bin)],
                cwd=self.repo_root,
            )
            db_dir = ws / "notes_db"
            db_dir.mkdir()
            run_cmd([str(notes_bin), "add", "Buy milk", "--tag", "home", "--db-dir", str(db_dir)], cwd=ws)
            run_cmd([str(notes_bin), "add", "Check <script>xss</script>", "--tag", "sec", "--db-dir", str(db_dir)], cwd=ws)
            lst1 = run_cmd([str(notes_bin), "list", "--db-dir", str(db_dir)], cwd=ws).stdout.decode("utf-8")
            assert "Buy milk" in lst1 and "Check <script>xss</script>" in lst1

            proc = subprocess.Popen(
                [str(notes_bin), "--db-dir", str(db_dir), "--host", "127.0.0.1", "--port", "0"],
                cwd=ws,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                assert proc.stdout is not None
                banner = proc.stdout.readline()
                m = re.search(rb"http://127\.0\.0\.1:(\d+)", banner)
                assert m, f"missing notes server port in banner: {banner!r}"
                port = int(m.group(1))
                def notes_req(raw: bytes) -> tuple[bytes, bytes]:
                    with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                        s.sendall(raw)
                        return recv_http(s, bytearray())

                h1, b1 = notes_req(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
                assert b"200 OK" in h1 and b"text/html" in h1 and b"Connection: close" in h1
                assert b'pave-post="/notes"' in b1 and b'stroke="currentColor"' in b1 and b"window.TerraneWasm=" in b1
                assert b"&lt;script&gt;xss&lt;/script&gt;" in b1 and b"<script>xss</script>" not in b1
                m_css = re.search(rb'href="(/static/app\.[0-9a-f]{8}\.css)"', b1)
                assert m_css, f"missing fingerprinted Pave CSS link in notes index: {b1[:600]!r}"
                h_css, b_css = notes_req(b"GET " + m_css.group(1) + b" HTTP/1.1\r\nHost: localhost\r\n\r\n")
                assert b"200 OK" in h_css and b"text/css" in h_css and b"immutable" in h_css

                form = b"title=Added+via+Pave&tag=web"
                h2, b2 = notes_req(
                    f"POST /notes HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(form)}\r\n\r\n".encode() + form
                )
                assert b"200 OK" in h2 and b"Added via Pave" in b2

                api_form = b"title=Added+via+API&tag=api"
                h3, b3 = notes_req(
                    f"POST /api/notes HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(api_form)}\r\n\r\n".encode() + api_form
                )
                assert b"201 Created" in h3 and json.loads(b3)["id"] == 4

                h4, b4 = notes_req(b"DELETE /api/notes/2 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert b"200 OK" in h4 and json.loads(b4)["deleted"] is True
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=5.0)

            lst2 = run_cmd([str(notes_bin), "list", "--db-dir", str(db_dir)], cwd=ws).stdout.decode("utf-8")
            assert "Buy milk" in lst2 and "Added via Pave" in lst2 and "Added via API" in lst2
            assert "<script>xss</script>" not in lst2

            # 2. Standalone `--native` server build for pure `## Routes` + `## Bindings` Plate fixture.
            self._write_routes_bindings_fixture(ws)
            run_cmd([self.terrane, "verify", "plates/orders_api/api.trn.v.md"], cwd=ws)
            orders_bin = ws / exe("orders_api")
            run_cmd(
                [self.terrane, "build", "plates/orders_api", "--native", "--no-cache", "-o", str(orders_bin)],
                cwd=ws,
            )
            help_out = run_cmd([str(orders_bin), "--help"], cwd=ws).stdout.decode("utf-8")
            assert "POST /orders -> create_order" in help_out and "DELETE /orders/:id -> delete_order" in help_out

            oproc = subprocess.Popen(
                [str(orders_bin), "--host", "127.0.0.1", "--port", "0"],
                cwd=ws,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                assert oproc.stdout is not None
                obanner = oproc.stdout.readline()
                om = re.search(rb"http://127\.0\.0\.1:(\d+)", obanner)
                assert om, f"missing orders_api port in banner: {obanner!r}"
                oport = int(om.group(1))
                def orders_req(raw: bytes) -> tuple[bytes, bytes]:
                    with socket.create_connection(("127.0.0.1", oport), timeout=5.0) as s:
                        s.sendall(raw)
                        return recv_http(s, bytearray())

                oh1, ob1 = orders_req(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
                assert b"200 OK" in oh1 and b"Connection: close" in oh1 and b'"status":"ok"' in ob1

                obody = b'{"id":"ord-9","cents":4200}'
                oh2, ob2 = orders_req(
                    f"POST /orders HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(obody)}\r\n\r\n".encode() + obody
                )
                assert b"201 Created" in oh2 and json.loads(ob2)["cents"] == 4200

                # Subsequent TCP connections (after `(arena_scope ...)` reset!) prove persistent KV storage.
                oh2b, ob2b = orders_req(b"GET /orders/ord-9 HTTP/1.1\r\nHost: localhost\r\n\r\n")
                assert b"200 OK" in oh2b and json.loads(ob2b)["cents"] == 4200

                oh4, _ = orders_req(b"DELETE /orders/ord-9 HTTP/1.1\r\nHost: localhost\r\n\r\n")
                assert b"204 No Content" in oh4

                oh5, _ = orders_req(b"GET /orders/ord-9 HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert b"404 Not Found" in oh5
            finally:
                oproc.terminate()
                try:
                    oproc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    oproc.kill()
                    oproc.wait(timeout=5.0)

            # 3. Direct native `db.put` persistence across `(arena_scope ...)` arena reuse + scrubbing.
            db_arena_src = ws / "db_arena.trn"
            db_arena_bin = ws / exe("db_arena")
            db_arena_src.write_text(
                "(module test/db_arena\n"
                "  (fn scrub (params) (eff alloc) (ret unit) (body\n"
                "    (let b (alloc_bytes 4096))\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 4096))) (decreases (sub 4096 i)) (lt i 4096)\n"
                "      (store_u8 b i 88)\n"
                "      (set i (add i 1)))\n"
                "    (ret unit)))\n"
                "  (fn main (params) (eff alloc db) (ret i64) (body\n"
                "    (let_mut ok1 false)\n"
                "    (arena_scope\n"
                "      (let k (alloc_bytes 5))\n"
                "      (copy_bytes k 0 \"alpha\" 0 5)\n"
                "      (let v (alloc_bytes 5))\n"
                "      (copy_bytes v 0 \"hello\" 0 5)\n"
                "      (set ok1 (host db.put k v)))\n"
                "    (if (not ok1) (then (ret 1)))\n"
                "    (arena_scope (do (call scrub)))\n"
                "    (let got (host db.get \"alpha\"))\n"
                "    (if (or (ne (len got) 5) (ne (load_u8 got 0) 104) (ne (load_u8 got 4) 111)) (then (ret 2)))\n"
                "    (let_mut ok2 false)\n"
                "    (arena_scope\n"
                "      (let v2 (alloc_bytes 5))\n"
                "      (copy_bytes v2 0 \"world\" 0 5)\n"
                "      (set ok2 (host db.put \"alpha\" v2)))\n"
                "    (if (not ok2) (then (ret 3)))\n"
                "    (arena_scope (do (call scrub)))\n"
                "    (let got2 (host db.get \"alpha\"))\n"
                "    (if (or (ne (len got2) 5) (ne (load_u8 got2 0) 119) (ne (load_u8 got2 4) 100)) (then (ret 4)))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(db_arena_src), "--native", "--no-cache", "-o", str(db_arena_bin)], cwd=ws)
            run_cmd([str(db_arena_bin)], cwd=ws)

            # 4. CRLF spec hydration + `terrane test` skipped host-cap diagnostic.
            crlf_dir = ws / "crlf_proj"
            (crlf_dir / "tests" / ".trn").mkdir(parents=True)
            (crlf_dir / "_plate.trn.v.md").write_bytes(
                b"# crlf_proj\r\n\r\n## Permissions\r\n- Only: `alloc, fs`\r\n\r\n## Limits\r\n- Overflow: checked\r\n"
            )
            (crlf_dir / "tests" / "host_suite.trn.v.md").write_bytes(
                b"# crlf_proj/tests/host_suite\r\n\r\n"
                b"## Permissions\r\n- Only: `alloc, fs`\r\n\r\n"
                b"## Limits\r\n- Overflow: checked\r\n\r\n"
                b"## Tests\r\n\r\n### `test_host_only() -> bool`\r\n\r\nChecks skipped reporting.\r\n"
            )
            (crlf_dir / "tests" / ".trn" / "host_suite.trn").write_text(
                "(module crlf_proj/tests/host_suite\n"
                "  (fn test_host_only (params) (eff fs) (ret bool) (body (ret (not (host fs.exists \"/nonexistent_terrane_xyz\"))))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "verify", str(crlf_dir / "tests" / "host_suite.trn.v.md"), "--no-cache"], cwd=self.repo_root)
            t_txt = run_cmd([self.terrane, "test", str(crlf_dir)], cwd=self.repo_root).stdout.decode("utf-8")
            assert "[skipped 1: host caps]" in t_txt, f"expected skipped host-caps note in {t_txt!r}"
            t_js = json.loads(run_cmd([self.terrane, "test", str(crlf_dir), "--json"], cwd=self.repo_root).stdout)
            assert t_js["passed"] is True and t_js["results"][0].get("native_tests_skipped") == 1

    def test_native_tcp_connect_and_udp_dns(self) -> None:
        import threading

        # 1. Start local loopback UDP RFC 1035 DNS responder returning 127.0.0.1 for any A query.
        dns_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        dns_sock.bind(("127.0.0.1", 0))
        dns_sock.settimeout(5.0)
        dns_port = dns_sock.getsockname()[1]

        def run_dns() -> None:
            try:
                data, addr = dns_sock.recvfrom(512)
                if len(data) >= 12:
                    txid = data[:2]
                    qsec = data[12:]
                    # Header: txid, flags=0x8180, QD=1, AN=1, NS=0, AR=0 + question + pointer(0xC00C) A IN TTL=60 127.0.0.1
                    resp = (
                        txid
                        + b"\x81\x80\x00\x01\x00\x01\x00\x00\x00\x00"
                        + qsec
                        + b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x00\x3c\x00\x04\x7f\x00\x00\x01"
                    )
                    dns_sock.sendto(resp, addr)
            except OSError:
                pass

        # 2. Start local loopback TCP echo server.
        tcp_srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcp_srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        tcp_srv.bind(("127.0.0.1", 0))
        tcp_srv.listen(4)
        tcp_srv.settimeout(5.0)
        tcp_port = tcp_srv.getsockname()[1]

        def run_echo() -> None:
            try:
                conn, _ = tcp_srv.accept()
                with conn:
                    conn.settimeout(5.0)
                    msg = conn.recv(1024)
                    if msg:
                        conn.sendall(b"ECHO:" + msg)
            except OSError:
                pass

        t_dns = threading.Thread(target=run_dns, daemon=True)
        t_tcp = threading.Thread(target=run_echo, daemon=True)
        t_dns.start()
        t_tcp.start()

        try:
            with tempfile.TemporaryDirectory(prefix="trn_net_") as td:
                ws = Path(td)
                for sub in ("core", "alloc", "net"):
                    shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
                shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
                proj = ws / "plates" / "net_probe"
                (proj / ".trn").mkdir(parents=True)
                (proj / "_plate.trn.v.md").write_text(
                    "# net_probe\n\n## Permissions\n- Only: `alloc, io, fs, net`\n\n## Limits\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (proj / "main.trn.v.md").write_text(
                    "# net_probe/main\n\n## Permissions\n- Only: `alloc, io, fs, net`\n\n"
                    "## Dependencies\n- `std/net` (allow: `alloc, fs, net`)\n\n"
                    "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (proj / ".trn" / "main.trn").write_text(
                    "(module net_probe/main\n"
                    "  (use std/net/dns as dns)\n"
                    "  (use std/net/tcp as tcp)\n"
                    "  (fn main (params) (eff alloc io fs net) (ret i64) (body\n"
                    "    (if (ne (call dns::resolve_ipv4 \"localhost\") 2130706433) (then (ret 1)))\n"
                    f"    (let ip (call dns::resolve_ipv4_via \"echo.terrane.test\" 2130706433 {dns_port}))\n"
                    "    (if (ne ip 2130706433) (then (ret 2)))\n"
                    "    (if (ne (call tcp::connect_ip ip 0) -1) (then (ret 3)))\n"
                    f"    (let fd (call tcp::connect_ip ip {tcp_port}))\n"
                    "    (if (lt fd 0) (then (ret 4)))\n"
                    "    (if (not (call tcp::write_all fd \"hello-tcp\")) (then (do (call tcp::close fd)) (ret 5)))\n"
                    "    (let reply (call tcp::read fd 256))\n"
                    "    (do (call tcp::close fd))\n"
                    "    (do (host io.write_bytes reply))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )
                bin_path = ws / exe("net_probe_bin")
                run_cmd(
                    [self.terrane, "build", "net_probe", "--native", "--no-cache", "-o", str(bin_path)],
                    cwd=ws,
                )
                res = run_cmd([str(bin_path)], cwd=ws)
                assert res.stdout == b"ECHO:hello-tcp", f"unexpected echo reply: {res.stdout!r}"

                # Cross-compile verification across all 4 targets
                for tgt, out_name in [
                    ("linux-x86_64", "p_lin64"),
                    ("linux-arm64", "p_arm64"),
                    ("macos-arm64", "p_mac64"),
                    ("windows-x86_64", "p_win64.exe"),
                ]:
                    run_cmd(
                        [self.terrane, "build", "net_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                        cwd=ws,
                    )
        finally:
            dns_sock.close()
            tcp_srv.close()
            t_dns.join(timeout=2.0)
            t_tcp.join(timeout=2.0)

    def test_native_http_client_keepalive_chunked_retry_and_tls(self) -> None:
        """End-to-end native std/http/fetch test: keep-alive reuse, chunked decoding, redirects, retries, and TLS."""
        import http.server
        import ssl

        ka_conns = 0
        ka_lock = threading.Lock()
        flaky_hits = 0

        # Raw TCP HTTP/1.1 server for exact keep-alive connection counting + chunked + redirect + retry
        http_srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        http_srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        http_srv.bind(("127.0.0.1", 0))
        http_srv.listen(16)
        http_srv.settimeout(10.0)
        http_port = http_srv.getsockname()[1]
        stop_ev = threading.Event()

        def handle_http_conn(conn: socket.socket) -> None:
            nonlocal ka_conns, flaky_hits
            counted_ka = False
            buf = b""
            with conn:
                conn.settimeout(5.0)
                while not stop_ev.is_set():
                    while b"\r\n\r\n" not in buf:
                        ch = conn.recv(4096)
                        if not ch:
                            return
                        buf += ch
                    hend = buf.index(b"\r\n\r\n") + 4
                    head_txt = buf[:hend].decode("latin1")
                    buf = buf[hend:]
                    lines = head_txt.split("\r\n")
                    parts = lines[0].split(" ")
                    method, target = parts[0], parts[1]
                    hdrs: dict[str, str] = {}
                    for ln in lines[1:]:
                        if ":" in ln:
                            k, v = ln.split(":", 1)
                            hdrs[k.strip().lower()] = v.strip()
                    cl = int(hdrs.get("content-length", "0"))
                    while len(buf) < cl:
                        ch = conn.recv(4096)
                        if not ch:
                            return
                        buf += ch
                    req_body = buf[:cl]
                    buf = buf[cl:]
                    close_after = hdrs.get("connection", "").lower() == "close"
                    if target.startswith("/ka/") and not counted_ka:
                        counted_ka = True
                        with ka_lock:
                            ka_conns += 1

                    if target == "/ka/1":
                        body = b"one"
                        resp = (
                            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n"
                            + f"Content-Length: {len(body)}\r\nConnection: keep-alive\r\n\r\n".encode()
                            + body
                        )
                    elif target == "/ka/2":
                        trace = hdrs.get("x-trace", "").encode()
                        body = b"POST:" + trace + b":" + req_body
                        resp = (
                            b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n"
                            + f"Content-Length: {len(body)}\r\nConnection: keep-alive\r\n\r\n".encode()
                            + body
                        )
                    elif target == "/ka/chunked":
                        resp = (
                            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: keep-alive\r\n\r\n"
                            b"6\r\nhello \r\n7\r\nchunked\r\n0\r\n\r\n"
                        )
                    elif target == "/ka/head":
                        resp = b"HTTP/1.1 200 OK\r\nContent-Length: 999\r\nX-Head: ok\r\nConnection: keep-alive\r\n\r\n"
                    elif target == "/redir":
                        resp = (
                            b"HTTP/1.1 302 Found\r\nLocation: /final?ok=1#frag\r\n"
                            b"Content-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                        close_after = True
                    elif target == "/final?ok=1":
                        body = b"arrived:" + method.encode()
                        resp = (
                            b"HTTP/1.1 200 OK\r\nX-Final: yes\r\n"
                            + f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
                            + body
                        )
                        close_after = True
                    elif target == "/flaky":
                        with ka_lock:
                            flaky_hits += 1
                            hit = flaky_hits
                        if hit < 3:
                            resp = b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbusy"
                        else:
                            resp = b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\nConnection: close\r\n\r\nrecovered"
                        close_after = True
                    else:
                        resp = b"HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnope"
                        close_after = True
                    conn.sendall(resp)
                    if close_after:
                        return

        def accept_http() -> None:
            while not stop_ev.is_set():
                try:
                    c, _ = http_srv.accept()
                except OSError:
                    return
                threading.Thread(target=handle_http_conn, args=(c,), daemon=True).start()

        t_http = threading.Thread(target=accept_http, daemon=True)
        t_http.start()

        tls_srv = None
        t_tls = None
        try:
            with tempfile.TemporaryDirectory(prefix="trn_httpc_") as td:
                ws = Path(td)
                for sub in ("core", "alloc", "json", "net", "time", "http"):
                    shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
                shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

                # Spin up an ephemeral HTTPS TLS server if openssl is available
                tls_port = 0
                cert_path = ws / "cert.pem"
                key_path = ws / "key.pem"
                openssl_bin = shutil.which("openssl")
                if openssl_bin:
                    og = subprocess.run(
                        [
                            openssl_bin, "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                            "-keyout", str(key_path), "-out", str(cert_path),
                            "-days", "1", "-subj", "/CN=127.0.0.1",
                            "-addext", "subjectAltName=IP:127.0.0.1",
                        ],
                        capture_output=True,
                    )
                    if og.returncode == 0 and cert_path.exists():
                        class TlsHandler(http.server.BaseHTTPRequestHandler):
                            protocol_version = "HTTP/1.1"
                            def do_GET(self) -> None:
                                if self.path == "/tls-chunked":
                                    sec = self.headers.get("X-Secret", "")
                                    self.send_response(200)
                                    self.send_header("X-Echo", sec)
                                    self.send_header("Transfer-Encoding", "chunked")
                                    self.end_headers()
                                    self.wfile.write(b"6\r\nhello \r\n3\r\ntls\r\n0\r\n\r\n")
                                else:
                                    self.send_response(404)
                                    self.send_header("Content-Length", "0")
                                    self.end_headers()
                            def do_POST(self) -> None:
                                cl = int(self.headers.get("Content-Length", "0"))
                                data = self.rfile.read(cl) if cl > 0 else b""
                                out = b"TLSPOST:" + data
                                self.send_response(200)
                                self.send_header("Content-Length", str(len(out)))
                                self.end_headers()
                                self.wfile.write(out)
                            def log_message(self, *args: object) -> None:
                                pass

                        class QuietTlsServer(http.server.ThreadingHTTPServer):
                            def handle_error(self, request: object, client_address: object) -> None:
                                pass

                        tls_srv = QuietTlsServer(("127.0.0.1", 0), TlsHandler)
                        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
                        ctx.load_cert_chain(certfile=str(cert_path), keyfile=str(key_path))
                        tls_srv.socket = ctx.wrap_socket(tls_srv.socket, server_side=True)
                        tls_port = tls_srv.server_address[1]
                        t_tls = threading.Thread(target=tls_srv.serve_forever, daemon=True)
                        t_tls.start()

                # Check if host curl honors CURL_CA_BUNDLE (OpenSSL/LibreSSL/GnuTLS do; pure Schannel may not)
                can_verify_custom_ca = False
                if tls_port > 0:
                    curl_bin = "C:\\Windows\\System32\\curl.exe" if IS_WINDOWS else "/usr/bin/curl"
                    if Path(curl_bin).exists():
                        env_probe = dict(os.environ)
                        env_probe["CURL_CA_BUNDLE"] = str(cert_path)
                        cp = subprocess.run(
                            [curl_bin, "-s", "-i", "--raw", "--http1.1", "--proto", "=https",
                             "--max-time", "5", f"https://127.0.0.1:{tls_port}/tls-chunked"],
                            env=env_probe,
                            capture_output=True,
                        )
                        if cp.returncode == 0 and b"hello " in cp.stdout:
                            can_verify_custom_ca = True

                proj = ws / "plates" / "http_probe"
                (proj / ".trn").mkdir(parents=True)
                (proj / "_plate.trn.v.md").write_text(
                    "# http_probe\n\n## Permissions\n- Only: `alloc, clock, fs, http, io, net`\n\n## Limits\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (proj / "main.trn.v.md").write_text(
                    "# http_probe/main\n\n## Permissions\n- Only: `alloc, clock, fs, http, io, net`\n\n"
                    "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/http` (allow: `alloc, clock, fs, http, net`)\n\n"
                    "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (proj / ".trn" / "main.trn").write_text(
                    "(module http_probe/main\n"
                    "  (use std/core/cursor as cur)\n"
                    "  (use std/http/fetch as hf)\n"
                    "  (fn main (params (ref args bytes)) (eff alloc clock fs http io net) (ret i64) (body\n"
                    "    (let mode_tls (gt (len args) 0))\n"
                    "    (if mode_tls (then\n"
                    f"      (let t1 (call hf::request \"GET\" \"https://127.0.0.1:{tls_port}/tls-chunked\" \"X-Secret: top\" \"\"))\n"
                    "      (if (or (not (get t1 ok)) (ne (get t1 status) 200)) (then (ret 21)))\n"
                    "      (if (not (call cur::bytes_eq (get t1 body) \"hello tls\")) (then (ret 22)))\n"
                    "      (if (not (call cur::bytes_eq (call hf::response_header t1 \"x-echo\") \"top\")) (then (ret 23)))\n"
                    f"      (let t2 (call hf::post \"https://127.0.0.1:{tls_port}/tls-echo\" \"payload-tls\"))\n"
                    "      (if (or (not (get t2 ok)) (ne (get t2 status) 200)) (then (ret 24)))\n"
                    "      (if (not (call cur::bytes_eq (get t2 body) \"TLSPOST:payload-tls\")) (then (ret 25)))\n"
                    "      (do (host io.write_bytes \"TLS_OK\"))\n"
                    "      (ret 0)))\n"
                    "    ; 1. Persistent keep-alive HttpConn across 4 sequential requests (GET, POST, chunked, HEAD)\n"
                    f"    (let conn (call hf::connect_http \"127.0.0.1\" {http_port}))\n"
                    "    (if (not (call hf::conn_is_open conn)) (then (ret 1)))\n"
                    "    (let r1 (call hf::conn_request conn \"GET\" \"/ka/1\" \"\" \"\" true))\n"
                    "    (if (or (not (get r1 ok)) (ne (get r1 status) 200) (not (call cur::bytes_eq (get r1 body) \"one\"))) (then (ret 2)))\n"
                    "    (if (not (call hf::conn_is_open conn)) (then (ret 3)))\n"
                    "    (let r2 (call hf::conn_request conn \"POST\" \"/ka/2\" \"X-Trace: tr1\" \"body2\" true))\n"
                    "    (if (or (not (get r2 ok)) (ne (get r2 status) 200) (not (call cur::bytes_eq (get r2 body) \"POST:tr1:body2\"))) (then (ret 4)))\n"
                    "    (let r3 (call hf::conn_request conn \"GET\" \"/ka/chunked\" \"\" \"\" true))\n"
                    "    (if (or (not (get r3 ok)) (ne (get r3 status) 200) (not (call cur::bytes_eq (get r3 body) \"hello chunked\"))) (then (ret 5)))\n"
                    "    (let r4 (call hf::conn_request conn \"HEAD\" \"/ka/head\" \"\" \"\" true))\n"
                    "    (if (or (not (get r4 ok)) (ne (get r4 status) 200) (ne (len (get r4 body)) 0)) (then (ret 6)))\n"
                    "    (if (not (call cur::bytes_eq (call hf::response_header r4 \"x-head\") \"ok\")) (then (ret 7)))\n"
                    "    (do (call hf::conn_close conn))\n"
                    "    (if (call hf::conn_is_open conn) (then (ret 8)))\n"
                    "    ; 2. Redirect follow (302 -> /final?ok=1#frag, POST -> GET)\n"
                    f"    (let r5 (call hf::post \"http://127.0.0.1:{http_port}/redir\" \"dropped\"))\n"
                    "    (if (or (not (get r5 ok)) (ne (get r5 status) 200) (not (call cur::bytes_eq (get r5 body) \"arrived:GET\"))) (then (ret 9)))\n"
                    "    (if (not (call cur::bytes_eq (call hf::response_header r5 \"x-final\") \"yes\")) (then (ret 10)))\n"
                    "    ; 3. Retry with exponential clock.sleep_ms backoff (503 x2 -> 200)\n"
                    f"    (let r6 (call hf::request_with_retry \"GET\" \"http://127.0.0.1:{http_port}/flaky\" \"\" \"\" 4 15))\n"
                    "    (if (or (not (get r6 ok)) (ne (get r6 status) 200) (not (call cur::bytes_eq (get r6 body) \"recovered\"))) (then (ret 11)))\n"
                    "    ; 4. Fail-closed TLS checks (disallowed schemes + untrusted self-signed cert)\n"
                    "    (let b1 (host http.tls_fetch \"GET\\x00file:///etc/passwd\\x00\" \"\"))\n"
                    "    (if (ne (len b1) 0) (then (ret 12)))\n"
                    f"    (let b2 (host http.tls_fetch \"GET\\x00http://127.0.0.1:{http_port}/ka/1\\x00\" \"\"))\n"
                    "    (if (ne (len b2) 0) (then (ret 13)))\n"
                    + (
                        f"    (let b3 (call hf::tls_request \"GET\" \"https://127.0.0.1:{tls_port}/tls-chunked\" \"\" \"\"))\n"
                        "    (if (get b3 ok) (then (ret 14)))\n"
                        if tls_port > 0
                        else ""
                    )
                    + "    (do (host io.write_bytes \"HTTP_OK\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

                bin_path = ws / exe("http_probe_bin")
                run_cmd(
                    [self.terrane, "build", "http_probe", "--native", "--no-cache", "-o", str(bin_path)],
                    cwd=ws,
                )
                t0 = time.monotonic()
                res = run_cmd([str(bin_path)], cwd=ws)
                elapsed = time.monotonic() - t0
                assert res.stdout == b"HTTP_OK", f"unexpected HTTP probe stdout: {res.stdout!r}"
                assert ka_conns == 1, f"expected keep-alive reuse (1 TCP conn), got {ka_conns}"
                assert flaky_hits == 3, f"expected 3 retry attempts, got {flaky_hits}"
                assert elapsed >= 0.03, f"expected real sleep_ms backoff (>=30ms), elapsed={elapsed:.3f}s"

                if can_verify_custom_ca:
                    env_tls = dict(os.environ)
                    env_tls["CURL_CA_BUNDLE"] = str(cert_path)
                    res_tls = run_cmd([str(bin_path), "tls"], cwd=ws, env=env_tls)
                    assert res_tls.stdout == b"TLS_OK", f"unexpected TLS probe stdout: {res_tls.stdout!r}"

                # Cross-compile verification across all 4 targets
                for tgt, out_name in [
                    ("linux-x86_64", "hp_lin64"),
                    ("linux-arm64", "hp_arm64"),
                    ("macos-arm64", "hp_mac64"),
                    ("windows-x86_64", "hp_win64.exe"),
                ]:
                    run_cmd(
                        [self.terrane, "build", "http_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                        cwd=ws,
                    )
        finally:
            stop_ev.set()
            http_srv.close()
            t_http.join(timeout=2.0)
            if tls_srv is not None:
                tls_srv.shutdown()
                tls_srv.server_close()
            if t_tls is not None:
                t_tls.join(timeout=2.0)

    def test_native_direct_fs_pwritev_fallocate_and_log_arena(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_direct_") as td:
            ws = Path(td)
            for sub in ("core", "fs"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            proj = ws / "plates" / "direct_probe"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# direct_probe\n\n## Permissions\n- Only: `alloc, fs, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# direct_probe/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/fs` (allow: `alloc, fs`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module direct_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/fs/direct as df)\n"
                "  (use std/fs/log_arena as la)\n"
                "  (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body\n"
                "    (let path (select (gt (len args) 0) args \"data.log\"))\n"
                "    ; 1. Fail-closed invalid handle & missing file checks\n"
                "    (if (ne (call df::open_ro_direct \"no_such_direct_file.log\") -1) (then (ret 1)))\n"
                "    (if (ne (call df::pwrite -1 0 \"abc\") -1) (then (ret 2)))\n"
                "    (if (call df::preallocate -1 4096) (then (ret 3)))\n"
                "    (if (call df::close_fd -1) (then (ret 4)))\n"
                "    ; 2. Open direct RW + preallocate 6 x 4 KB = 24576 bytes\n"
                "    (let fd (call df::open_rw_direct path true))\n"
                "    (if (lt fd 0) (then (ret 5)))\n"
                "    (if (not (call df::preallocate fd 24576)) (then (ret 6)))\n"
                "    ; 3. Coalesce two 4 KB LogArenas and submit both in one vectored pwritev2 at offset 0\n"
                "    (let a0 (call la::arena_new 1))\n"
                "    (if (not (call la::arena_append a0 1 10 \"alpha-payload\")) (then (ret 7)))\n"
                "    (if (not (call la::arena_append a0 2 11 \"beta-frame\")) (then (ret 8)))\n"
                "    (if (ne (call la::arena_seal_aligned a0) 4096) (then (ret 9)))\n"
                "    (let a1 (call la::arena_new 1))\n"
                "    (if (not (call la::arena_append a1 1 12 \"gamma-vectored\")) (then (ret 10)))\n"
                "    (if (ne (call la::arena_seal_aligned a1) 4096) (then (ret 11)))\n"
                "    (let v0 (call la::arena_as_view a0))\n"
                "    (let v1 (call la::arena_as_view a1))\n"
                "    (let w01 (call df::pwritev2 fd 0 v0 v1))\n"
                "    (if (ne w01 8192) (then (ret 12)))\n"
                "    ; 4. Leave block 2 (8192..12288) unwritten (simulated stalled-writer hole) & pwrite block 3 at 12288\n"
                "    (let a3 (call la::arena_new 1))\n"
                "    (if (not (call la::arena_append a3 7 99 \"delta-after-hole\")) (then (ret 13)))\n"
                "    (if (ne (call la::arena_seal_aligned a3) 4096) (then (ret 14)))\n"
                "    (let w3 (call df::pwrite fd 12288 (call la::arena_as_view a3)))\n"
                "    (if (ne w3 4096) (then (ret 15)))\n"
                "    (if (not (call df::fdatasync fd)) (then (ret 16)))\n"
                "    (if (not (call df::close_fd fd)) (then (ret 17)))\n"
                "    ; 5. Reopen direct read-only, pread full 24 KB image, verify crash/hole recovery report\n"
                "    (let rfd (call df::open_ro_direct path))\n"
                "    (if (lt rfd 0) (then (ret 18)))\n"
                "    (let full (call df::pread rfd 0 24576))\n"
                "    (if (ne (len full) 24576) (then (ret 19)))\n"
                "    (let rep (call la::scan_log_recovery full))\n"
                "    (if (ne (get rep committed_watermark) 8192) (then (ret 20)))\n"
                "    (if (ne (get rep valid_frames_before_hole) 3) (then (ret 21)))\n"
                "    (if (ne (get rep total_valid_frames) 4) (then (ret 22)))\n"
                "    (if (ne (get rep hole_blocks) 1) (then (ret 23)))\n"
                "    (if (ne (get rep corrupt_blocks) 0) (then (ret 24)))\n"
                "    (if (ne (get rep last_valid_end) 16384) (then (ret 25)))\n"
                "    ; 6. Positional pread of block 3 directly at offset 12288 and verify CRC-32C + payload\n"
                "    (let blk3 (call df::pread rfd 12288 4096))\n"
                "    (if (ne (len blk3) 4096) (then (ret 26)))\n"
                "    (let fr (call la::read_frame_at blk3 0))\n"
                "    (if (or (not (get fr ok)) (not (get fr is_data))) (then (ret 27)))\n"
                "    (if (or (ne (get fr stream_id) 7) (ne (get fr seq_no) 99)) (then (ret 28)))\n"
                "    (if (not (call cur::bytes_eq (get fr payload) \"delta-after-hole\")) (then (ret 29)))\n"
                "    (if (not (call df::close_fd rfd)) (then (ret 30)))\n"
                "    (do (host io.write_bytes \"DIRECT_IO_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            bin_path = ws / exe("direct_probe_bin")
            run_cmd(
                [self.terrane, "build", "direct_probe", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=ws,
            )
            res = run_cmd([str(bin_path)], cwd=ws)
            assert res.stdout == b"DIRECT_IO_OK", f"unexpected direct probe stdout: {res.stdout!r}"
            log_file = ws / "data.log"
            assert log_file.exists() and log_file.stat().st_size == 24576, (
                f"expected 24576-byte preallocated file, got {log_file.stat().st_size if log_file.exists() else 'missing'}"
            )

            # Cross-compile verification across all 4 native targets
            for tgt, out_name in [
                ("linux-x86_64", "dp_lin64"),
                ("linux-arm64", "dp_arm64"),
                ("macos-arm64", "dp_mac64"),
                ("windows-x86_64", "dp_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "direct_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_native_tree_shaking_and_rodata_dedup(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_shake_") as td:
            ws = Path(td)
            src = ws / "hello_shake.trn"
            src.write_text(
                "(module hello_shake\n"
                '  (const UNUSED_BIG bytes "' + ("Q" * 4096) + '")\n'
                '  (const USED_TAG bytes "TAG_OK")\n'
                "  (fn dead_helper (params (val x i64)) (eff fs net http) (ret i64) (body\n"
                '    (let _f (host fs.exists "never_referenced"))\n'
                "    (let _n (host net.tcp_connect 0 80))\n"
                '    (let _h (host http.tls_fetch "never" ""))\n'
                "    (ret (add x 1))))\n"
                "  (fn main (params (ref args bytes)) (eff io) (ret i64) (body\n"
                '    (do (host io.write_bytes "Hello, Terrane!\\n"))\n'
                '    (do (host io.write_bytes "Hello, Terrane!\\n"))\n'
                "    (do (host io.write_bytes USED_TAG))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            host_bin = ws / exe("hello_shake_host")
            run_cmd([self.terrane, "emit", str(src), "--native", "--no-cache", "-o", str(host_bin)], cwd=ws)
            res = run_cmd([str(host_bin)], cwd=ws)
            assert res.stdout == b"Hello, Terrane!\nHello, Terrane!\nTAG_OK", f"unexpected stdout: {res.stdout!r}"

            expected_max = {
                "linux-x86_64": 2560,
                "linux-arm64": 6656,
                "macos-arm64": 20480,
                "windows-x86_64": 6144,
            }
            for tgt, name in [
                ("linux-x86_64", "hs_lin64"),
                ("linux-arm64", "hs_arm64"),
                ("macos-arm64", "hs_mac64"),
                ("windows-x86_64", "hs_win64.exe"),
            ]:
                out = ws / name
                run_cmd([self.terrane, "emit", str(src), "--target", tgt, "--no-cache", "-o", str(out)], cwd=ws)
                raw = out.read_bytes()
                assert len(raw) <= expected_max[tgt], f"{tgt} binary too large ({len(raw)} > {expected_max[tgt]})"
                assert b"QQQQ" not in raw, f"{tgt}: unused 4KB const bytes leaked into binary"
                assert b"never_referenced" not in raw, f"{tgt}: unreachable fn literal leaked into binary"
                assert raw.count(b"Hello, Terrane!\n") == 1, f"{tgt}: duplicate string literal not deduplicated"
                assert raw.count(b"TAG_OK") == 1, f"{tgt}: used const bytes missing"
                if tgt == "linux-x86_64":
                    # mov r10d, 0x4022 (MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE)
                    assert b"\x41\xba\x22\x40\x00\x00" in raw, "linux-x86_64 missing MAP_NORESERVE mmap flag"
                if tgt == "linux-arm64":
                    # movz x3, #0x4022 (MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE)
                    assert b"\x43\x04\x88\xd2" in raw, "linux-arm64 missing MAP_NORESERVE mmap flag"

    def test_native_io_uring_registered_dma_and_fallback(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_uring_") as td:
            ws = Path(td)
            for sub in ("core", "fs"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            proj = ws / "plates" / "uring_probe"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# uring_probe\n\n## Permissions\n- Only: `alloc, fs, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# uring_probe/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/fs` (allow: `alloc, fs`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module uring_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/fs/direct as df)\n"
                "  (use std/fs/log_arena as la)\n"
                "  (use std/fs/io_uring as ur)\n"
                "  (fn run_round (params (mut r ur::IoRing) (ref path bytes)) (eff alloc fs) (ret i64) (body\n"
                "    (let fd (call df::open_rw_direct path true))\n"
                "    (if (lt fd 0) (then (ret 1)))\n"
                "    (if (not (call df::preallocate fd 16384)) (then (ret 2)))\n"
                "    (let a0 (call la::arena_new 1))\n"
                "    (if (not (call la::arena_append a0 1 1 \"uring-block-zero\")) (then (ret 3)))\n"
                "    (if (not (call la::arena_append a0 2 2 \"coalesced-zero\")) (then (ret 4)))\n"
                "    (if (ne (call la::arena_seal_aligned a0) 4096) (then (ret 5)))\n"
                "    (let a1 (call la::arena_new 1))\n"
                "    (if (not (call la::arena_append a1 3 3 \"uring-block-one\")) (then (ret 6)))\n"
                "    (if (ne (call la::arena_seal_aligned a1) 4096) (then (ret 7)))\n"
                "    ; Register both 4 KB-aligned LogArena DMA buffers (buf_index 0 and 1)\n"
                "    (let nreg (call ur::ring_register_bufs r (call la::arena_as_view a0) (call la::arena_as_view a1)))\n"
                "    (if (ne nreg 2) (then (ret 8)))\n"
                "    ; Submit linked batch: WRITE_FIXED(0) -> WRITE_FIXED(1) -> FDATASYNC -> NOP in ONE syscall\n"
                "    (let b (call ur::batch_new 8))\n"
                "    (if (not (call ur::batch_push_write_fixed b fd 0 0 0 4096 true)) (then (ret 9)))\n"
                "    (if (not (call ur::batch_push_write_fixed b fd 4096 1 0 4096 true)) (then (ret 10)))\n"
                "    (if (not (call ur::batch_push_fdatasync b fd true)) (then (ret 11)))\n"
                "    (if (not (call ur::batch_push_nop b false)) (then (ret 12)))\n"
                "    (let dummy (alloc_bytes 4096))\n"
                "    (let done (call ur::ring_submit_batch r b dummy))\n"
                "    (if (ne done 4) (then (ret 13)))\n"
                "    (if (ne (call ur::batch_result_at b 0) 4096) (then (ret 14)))\n"
                "    (if (ne (call ur::batch_result_at b 1) 4096) (then (ret 15)))\n"
                "    (if (ne (call ur::batch_result_at b 2) 0) (then (ret 16)))\n"
                "    (if (ne (call ur::batch_result_at b 3) 0) (then (ret 17)))\n"
                "    ; Re-register a fresh 8 KB 4 KB-aligned DMA read buffer (tests unregister + register)\n"
                "    (let rbuf (alloc_bytes 8192))\n"
                "    (if (ne (call ur::ring_register_bufs r rbuf \"\") 1) (then (ret 18)))\n"
                "    (do (call ur::batch_reset b))\n"
                "    (if (not (call ur::batch_push_read_fixed b fd 0 0 0 8192 false)) (then (ret 19)))\n"
                "    (if (not (call ur::batch_push_read b fd 4096 0 4096 false)) (then (ret 20)))\n"
                "    (let rdone (call ur::ring_submit_batch r b dummy))\n"
                "    (if (ne rdone 2) (then (ret 21)))\n"
                "    (if (ne (call ur::batch_result_at b 0) 8192) (then (ret 22)))\n"
                "    (if (ne (call ur::batch_result_at b 1) 4096) (then (ret 23)))\n"
                "    (let rep (call la::scan_log_recovery rbuf))\n"
                "    (if (ne (get rep committed_watermark) 8192) (then (ret 24)))\n"
                "    (if (ne (get rep valid_frames_before_hole) 3) (then (ret 25)))\n"
                "    (if (ne (get rep corrupt_blocks) 0) (then (ret 26)))\n"
                "    (let fr1 (call la::read_frame_at dummy 0))\n"
                "    (if (or (not (get fr1 ok)) (ne (get fr1 stream_id) 3) (ne (get fr1 seq_no) 3)) (then (ret 27)))\n"
                "    (if (not (call cur::bytes_eq (get fr1 payload) \"uring-block-one\")) (then (ret 28)))\n"
                "    (if (not (call df::close_fd fd)) (then (ret 29)))\n"
                "    (if (not (call ur::ring_close r)) (then (ret 30)))\n"
                "    (ret 0)))\n"
                "  (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body\n"
                "    (let r_live (call ur::ring_open 16))\n"
                "    (let is_k (call ur::ring_is_kernel_uring r_live))\n"
                "    (let rc1 (call run_round r_live \"uring_live.log\"))\n"
                "    (if (ne rc1 0) (then (ret rc1)))\n"
                "    (let r_fb (call ur::ring_open_fallback 16))\n"
                "    (if (call ur::ring_is_kernel_uring r_fb) (then (ret 40)))\n"
                "    (let rc2 (call run_round r_fb \"uring_fb.log\"))\n"
                "    (if (ne rc2 0) (then (if (and (ge rc2 0) (le rc2 100)) (then (ret (add 50 rc2))) (else (ret 99)))))\n"
                "    (if is_k (then (do (host io.write_bytes \"KERNEL_URING_OK\"))) (else (do (host io.write_bytes \"FALLBACK_URING_OK\"))))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            bin_path = ws / exe("uring_probe_bin")
            run_cmd(
                [self.terrane, "build", "uring_probe", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=ws,
            )
            res = run_cmd([str(bin_path)], cwd=ws)
            assert res.stdout in (b"KERNEL_URING_OK", b"FALLBACK_URING_OK"), f"unexpected uring stdout: {res.stdout!r}"
            # On Linux, if the host kernel permits io_uring_setup, verify we actually hit the live kernel path!
            if sys.platform.startswith("linux"):
                import ctypes
                libc = ctypes.CDLL("libc.so.6", use_errno=True)
                probe_p = (ctypes.c_byte * 120)()
                pfd = libc.syscall(425, 8, ctypes.byref(probe_p))
                if pfd >= 0:
                    os.close(pfd)
                    assert res.stdout == b"KERNEL_URING_OK", f"host supports io_uring but got {res.stdout!r}"
            else:
                assert res.stdout == b"FALLBACK_URING_OK", f"non-Linux host expected fallback, got {res.stdout!r}"

            # Cross-compile verification across all 4 native targets
            for tgt, out_name in [
                ("linux-x86_64", "up_lin64"),
                ("linux-arm64", "up_arm64"),
                ("macos-arm64", "up_mac64"),
                ("windows-x86_64", "up_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "uring_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_native_os_threads_atomics_and_wal_bench(self) -> None:
        """End-to-end native OS threads, hardware atomics (fetch_add/CAS/fetch_max), per-thread arenas, and examples/wal_bench."""
        with tempfile.TemporaryDirectory(prefix="trn_thr_") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std" / "async", ws / "plates" / "std" / "async")
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            proj = ws / "plates" / "thr_probe"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# thr_probe\n\n## Permissions\n- Only: `alloc, async, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# thr_probe/main\n\n## Permissions\n- Only: `alloc, async, io`\n\n"
                "## Dependencies\n- `std/async` (allow: `alloc, async`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module thr_probe/main\n"
                "  (use std/async/atomic as at)\n"
                "  (struct Shared\n"
                "    (field fa at::AtomicI64)\n"
                "    (field cas_cnt at::AtomicI64)\n"
                "    (field hi at::AtomicI64))\n"
                "  (struct Arg\n"
                "    (field sh Shared)\n"
                "    (field tid i64))\n"
                "  (fn worker (params (ref a Arg)) (eff alloc async) (ret i64) (body\n"
                "    (let sh (get a sh))\n"
                "    (let tid0 (get a tid))\n"
                "    (let tid (select (and (ge tid0 0) (le tid0 100)) tid0 0))\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 5000))) (decreases (sub 5000 i)) (lt i 5000)\n"
                "      (let _p (call at::atomic_fetch_add (get sh fa) 1))\n"
                "      (set i (add i 1)))\n"
                "    (let_mut j 0)\n"
                "    (while (inv (and (ge j 0) (le j 1000))) (decreases (sub 1000 j)) (lt j 1000)\n"
                "      ; Exercise per-thread lock-free bump arena allocation concurrently\n"
                "      (let scratch (alloc_bytes 64))\n"
                "      (if (ne (len scratch) 64) (then (ret -1)))\n"
                "      (let_mut done false)\n"
                "      (while (inv true) (not done)\n"
                "        (let cur (call at::atomic_load (get sh cas_cnt)))\n"
                "        (if (lt cur 1000000)\n"
                "          (then (if (call at::atomic_cas (get sh cas_cnt) cur (add cur 1)) (then (set done true))))\n"
                "          (else (set done true))))\n"
                "      (set j (add j 1)))\n"
                "    (let _m (call at::atomic_fetch_max (get sh hi) (mul tid 100)))\n"
                "    (ret (add tid 10))))\n"
                "  (fn main (params) (eff alloc async io) (ret i64) (body\n"
                "    ; Single-threaded atomic sanity checks\n"
                "    (let a0 (call at::atomic_new 41))\n"
                "    (if (ne (call at::atomic_load a0) 41) (then (ret 1)))\n"
                "    (if (ne (call at::atomic_fetch_add a0 1) 41) (then (ret 2)))\n"
                "    (if (ne (call at::atomic_load a0) 42) (then (ret 3)))\n"
                "    (if (call at::atomic_cas a0 99 100) (then (ret 4)))\n"
                "    (if (not (call at::atomic_cas a0 42 77)) (then (ret 5)))\n"
                "    (do (call at::atomic_store a0 0))\n"
                "    (if (ne (call at::atomic_reserve_aligned a0 4096) 0) (then (ret 6)))\n"
                "    (if (ne (call at::atomic_reserve_aligned a0 4096) 4096) (then (ret 7)))\n"
                "    ; 4 concurrent OS threads contending on fetch_add + CAS + fetch_max + per-thread arenas\n"
                "    (let sh (new Shared (call at::atomic_new 0) (call at::atomic_new 0) (call at::atomic_new 0)))\n"
                "    (let h1 (host thread.spawn worker (new Arg sh 1)))\n"
                "    (let h2 (host thread.spawn worker (new Arg sh 2)))\n"
                "    (let h3 (host thread.spawn worker (new Arg sh 3)))\n"
                "    (let h4 (host thread.spawn worker (new Arg sh 4)))\n"
                "    (if (or (le h1 0) (le h2 0) (le h3 0) (le h4 0)) (then (ret 8)))\n"
                "    (let r1 (call at::thread_join h1))\n"
                "    (let r2 (call at::thread_join h2))\n"
                "    (let r3 (call at::thread_join h3))\n"
                "    (let r4 (call at::thread_join h4))\n"
                "    (if (or (ne r1 11) (ne r2 12) (ne r3 13) (ne r4 14)) (then (ret 9)))\n"
                "    (if (ne (call at::atomic_load (get sh fa)) 20000) (then (ret 10)))\n"
                "    (if (ne (call at::atomic_load (get sh cas_cnt)) 4000) (then (ret 11)))\n"
                "    (if (ne (call at::atomic_load (get sh hi)) 400) (then (ret 12)))\n"
                "    (do (host io.write_bytes \"THREADS_ATOMICS_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            bin_path = ws / exe("thr_probe_bin")
            run_cmd(
                [self.terrane, "build", "thr_probe", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=ws,
            )
            res = run_cmd([str(bin_path)], cwd=ws)
            assert res.stdout == b"THREADS_ATOMICS_OK", f"unexpected thr_probe stdout: {res.stdout!r}"

            # Build and run an inline multi-writer lock-free WAL fixture (std/async/atomic + std/fs/{log_arena,direct,io_uring})
            for sub in ("core", "alloc", "async", "fs", "time", "compress"):
                dst = ws / "plates" / "std" / sub
                if not dst.exists():
                    shutil.copytree(self.repo_root / "plates" / "std" / sub, dst)
            wb_dir = ws / "plates" / "wal_bench"
            (wb_dir / ".trn").mkdir(parents=True, exist_ok=True)
            (wb_dir / "_plate.trn.v.md").write_text(
                "# wal_bench\n\n## Permissions\n- Only: `alloc, async, clock, fs, io`\n\n"
                "## Dependencies\n- `std/async` (allow: `alloc, async`)\n- `std/fs` (allow: `alloc, fs`)\n- `std/time` (allow: `clock`)\n\n"
                "## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (wb_dir / "main.trn.v.md").write_text(
                "# wal_bench/main\n\n## Permissions\n- Only: `alloc, async, clock, fs, io`\n\n"
                "## Dependencies\n- `std/async` (allow: `alloc, async`)\n- `std/fs` (allow: `alloc, fs`)\n- `std/time` (allow: `clock`)\n\n"
                "## Behavior\n\n### `main(args: string) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (wb_dir / ".trn" / "main.trn").write_text(
                "(module wal_bench/main\n"
                "  (use std/async/atomic as at)\n  (use std/fs/direct as df)\n  (use std/fs/log_arena as la)\n  (use std/fs/io_uring as ur)\n  (use std/time/clock as clk)\n"
                "  (struct WalShared (field fd i64) (field cursor at::AtomicI64) (field total_frames at::AtomicI64) (field total_bytes at::AtomicI64))\n"
                "  (struct WorkerArg (field shared WalShared) (field stream_id i64) (field is_timer bool))\n"
                "  (fn wal_worker (params (ref warg WorkerArg)) (eff alloc async clock fs) (ret i64) (body\n"
                "    (let sh (get warg shared)) (let fd (get sh fd)) (let sid (get warg stream_id)) (let is_t (get warg is_timer))\n"
                "    (let ring (call ur::ring_open 8)) (let arena (call la::arena_new 1)) (let batch (call ur::batch_new 4)) (let dummy (alloc_bytes 0))\n"
                "    (if (ne (call ur::ring_register_bufs ring (get arena data) \"\") 1) (then (let _c (call ur::ring_close ring)) (ret -1)))\n"
                "    (let_mut seq 0) (let_mut ff 0) (let_mut fb 0) (let_mut bi 0)\n"
                "    (while (inv (and (ge bi 0) (le bi 4) (ge seq 0) (le seq 1024) (ge ff 0) (le ff 1024) (ge fb 0) (le fb 65536))) (decreases (sub 4 bi)) (lt bi 4)\n"
                "      (do (call la::arena_reset arena))\n"
                "      (let recs (select is_t 2 16))\n"
                "      (let_mut r 0)\n"
                "      (while (inv (and (ge r 0) (le r 16) (ge seq 0) (le seq 1024))) (decreases (sub 16 r)) (and (lt r recs) (lt seq 1000))\n"
                "        (let _ok (call la::arena_append arena sid seq \"wal-event-payload-0123456789abcdef\"))\n"
                "        (set seq (add seq 1)) (set r (add r 1)))\n"
                "      (let flen (call la::arena_seal_aligned arena))\n"
                "      (if (ne flen 4096) (then (let _c (call ur::ring_close ring)) (ret -2)))\n"
                "      (let off (call at::atomic_reserve_aligned (get sh cursor) flen))\n"
                "      (if (or (lt off 0) (gt off 61440)) (then (let _c (call ur::ring_close ring)) (ret -3)))\n"
                "      (do (call ur::batch_reset batch))\n"
                "      (let _p1 (call ur::batch_push_write_fixed batch fd off 0 0 flen false))\n"
                "      (if (ne (call ur::ring_submit_batch ring batch dummy) 1) (then (let _c (call ur::ring_close ring)) (ret -4)))\n"
                "      (if (le ff 900) (then (set ff (add ff r))))\n"
                "      (if (le fb 61440) (then (set fb (add fb flen))))\n"
                "      (set bi (add bi 1)))\n"
                "    (let _tf (call at::atomic_fetch_add (get sh total_frames) ff))\n"
                "    (let _tb (call at::atomic_fetch_add (get sh total_bytes) fb))\n"
                "    (let _rc (call ur::ring_close ring)) (ret ff)))\n"
                "  (fn main (params (ref args bytes)) (eff alloc async clock fs io) (ret i64) (body\n"
                "    (let fd (call df::open_rw_direct args true))\n"
                "    (if (lt fd 0) (then (ret 1)))\n"
                "    (if (not (call df::preallocate fd 65536)) (then (let _c (call df::close_fd fd)) (ret 2)))\n"
                "    (let sh (new WalShared fd (call at::atomic_new 0) (call at::atomic_new 0) (call at::atomic_new 0)))\n"
                "    (let t0 (host thread.spawn wal_worker (new WorkerArg sh 1 false)))\n"
                "    (let t1 (host thread.spawn wal_worker (new WorkerArg sh 2 false)))\n"
                "    (let t2 (host thread.spawn wal_worker (new WorkerArg sh 3 false)))\n"
                "    (let t3 (host thread.spawn wal_worker (new WorkerArg sh 4 true)))\n"
                "    (let r0 (call at::thread_join t0)) (let r1 (call at::thread_join t1)) (let r2 (call at::thread_join t2)) (let r3 (call at::thread_join t3))\n"
                "    (let _fs (call df::fdatasync fd)) (let _cl (call df::close_fd fd))\n"
                "    (if (or (ne r0 64) (ne r1 64) (ne r2 64) (ne r3 8)) (then (ret 4)))\n"
                "    (let rfd (call df::open_ro_direct args)) (let img (call df::pread rfd 0 65536)) (let _c2 (call df::close_fd rfd))\n"
                "    (let rep (call la::scan_log_recovery img))\n"
                "    (if (or (ne (get rep committed_watermark) 65536) (ne (get rep total_valid_frames) 200)) (then (ret 8)))\n"
                "    (do (host io.write_bytes \"WAL_BENCH_OK threads=4 frames=200 bytes=65536\\n\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            wal_bin = ws / exe("wal_bench_bin")
            wal_log = ws / "bench.wal"
            run_cmd(
                [self.terrane, "build", "wal_bench", "--native", "--no-cache", "-o", str(wal_bin)],
                cwd=ws,
            )
            wres = run_cmd([str(wal_bin), str(wal_log)], cwd=ws)
            wout = wres.stdout.decode("utf-8", errors="replace")
            assert "WAL_BENCH_OK threads=4 frames=200 bytes=65536" in wout, f"unexpected wal_bench output: {wout!r}"
            assert wal_log.exists() and wal_log.stat().st_size == 65536, (
                f"unexpected WAL size: {wal_log.stat().st_size if wal_log.exists() else -1}"
            )

            # Cross-compile verification across all 4 native targets (including macOS __DATA/__got pthreads & Win32 CreateThread)
            for tgt, out_name in [
                ("linux-x86_64", "wb_lin64"),
                ("linux-arm64", "wb_arm64"),
                ("macos-arm64", "wb_mac64"),
                ("windows-x86_64", "wb_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "wal_bench", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_std_compress_deflate_zlib_gzip_interop(self) -> None:
        """Bidirectional Python zlib/gzip <-> native Terrane std/compress/{deflate,gzip} interop & bomb-cap test."""
        import gzip
        import zlib

        with tempfile.TemporaryDirectory(prefix="trn_cmp_") as td:
            ws = Path(td)
            for sub in ("core", "compress"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            proj = ws / "plates" / "cmp_probe"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# cmp_probe\n\n## Permissions\n- Only: `alloc, fs, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# cmp_probe/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/compress` (allow: `alloc`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module cmp_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/compress/deflate as def)\n"
                "  (use std/compress/gzip as gz)\n"
                "  (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body\n"
                "    (let src (host fs.read_bytes \"in.bin\"))\n"
                "    (if (call cur::bytes_eq args \"dc\") (then\n"
                "      (let r (call def::deflate_compress src))\n"
                "      (if (not (get r ok)) (then (ret 11)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"dd\") (then\n"
                "      (let r (call def::deflate_decompress src 262144))\n"
                "      (if (not (get r ok)) (then (ret 12)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"zc\") (then\n"
                "      (let r (call def::zlib_compress src))\n"
                "      (if (not (get r ok)) (then (ret 13)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"zd\") (then\n"
                "      (let r (call def::zlib_decompress src 262144))\n"
                "      (if (not (get r ok)) (then (ret 14)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"gc\") (then\n"
                "      (let r (call gz::gzip_compress src))\n"
                "      (if (not (get r ok)) (then (ret 15)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"gd\") (then\n"
                "      (let r (call gz::gzip_decompress src 262144))\n"
                "      (if (not (get r ok)) (then (ret 16)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"bomb\") (then\n"
                "      (let r (call gz::gzip_decompress src 4096))\n"
                "      (if (and (not (get r ok)) (eq (get r err) def::ERR_LIMIT)) (then (ret 0)) (else (ret 99)))))\n"
                "    (ret 2))))\n",
                encoding="utf-8",
            )

            bin_path = ws / exe("cmp_probe_bin")
            run_cmd(
                [self.terrane, "build", "cmp_probe", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=ws,
            )

            # Deterministic pseudo-random incompressible payload (8 KB)
            st = 0x123456789ABCDEF0
            rand_buf = bytearray()
            for _ in range(8192):
                st = (st * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
                rand_buf.append((st >> 33) & 0xFF)

            # Realistic JSON (triggers dynamic Huffman BTYPE=2 in Python zlib/gzip) + 48 KB sliding-window log
            json_payload = (
                b'{"service":"terrane-http","compression":["deflate","gzip"],"items":['
                + b",".join(
                    f'{{"id":{i},"path":"/api/v1/items/{i % 17}","ok":true,"note":"alpha beta gamma delta {i % 7}"}}'.encode()
                    for i in range(60)
                )
                + b"]}"
            )
            log_48k = (
                b"2026-12-20T14:00:00Z INFO request_id=abc12345 status=200 latency_ms=3 path=/v1/orders\n"
                b"2026-12-20T14:00:01Z WARN request_id=def67890 status=429 retry_after=2 path=/v1/items\n"
            ) * 280

            payloads = [
                ("empty", b""),
                ("tiny", b"hi!"),
                ("json_dynamic", json_payload),
                ("log_48k", log_48k),
                ("incompressible_8k", bytes(rand_buf)),
            ]

            for label, raw in payloads:
                # 1. Terrane compress -> Python decompress (raw deflate, zlib, gzip)
                (ws / "in.bin").write_bytes(raw)
                run_cmd([str(bin_path), "dc"], cwd=ws)
                t_def = (ws / "out.bin").read_bytes()
                assert zlib.decompress(t_def, -15) == raw, f"Terrane->Python raw deflate mismatch on {label}"

                run_cmd([str(bin_path), "zc"], cwd=ws)
                t_zlib = (ws / "out.bin").read_bytes()
                assert zlib.decompress(t_zlib) == raw, f"Terrane->Python zlib mismatch on {label}"

                run_cmd([str(bin_path), "gc"], cwd=ws)
                t_gz = (ws / "out.bin").read_bytes()
                assert gzip.decompress(t_gz) == raw, f"Terrane->Python gzip mismatch on {label}"
                if label in ("json_dynamic", "log_48k"):
                    assert len(t_gz) < len(raw) * 0.45, f"expected strong compression on {label}: {len(t_gz)} vs {len(raw)}"

                # 2. Python compress (level 9 dynamic Huffman!) -> Terrane decompress
                co = zlib.compressobj(9, zlib.DEFLATED, -15)
                p_def = co.compress(raw) + co.flush()
                (ws / "in.bin").write_bytes(p_def)
                run_cmd([str(bin_path), "dd"], cwd=ws)
                assert (ws / "out.bin").read_bytes() == raw, f"Python->Terrane raw deflate mismatch on {label}"

                p_zlib = zlib.compress(raw, 9)
                (ws / "in.bin").write_bytes(p_zlib)
                run_cmd([str(bin_path), "zd"], cwd=ws)
                assert (ws / "out.bin").read_bytes() == raw, f"Python->Terrane zlib mismatch on {label}"

                p_gz = gzip.compress(raw, compresslevel=9)
                (ws / "in.bin").write_bytes(p_gz)
                run_cmd([str(bin_path), "gd"], cwd=ws)
                assert (ws / "out.bin").read_bytes() == raw, f"Python->Terrane gzip mismatch on {label}"

            # 3. 1 MiB GZIP decompression bomb (~1 KB compressed) MUST fail closed at max_out=4096
            bomb_gz = gzip.compress(b"\x00" * (1024 * 1024), compresslevel=9)
            assert len(bomb_gz) < 2048
            (ws / "in.bin").write_bytes(bomb_gz)
            run_cmd([str(bin_path), "bomb"], cwd=ws)

            # 4. Cross-compile across all 4 targets
            for tgt, out_name in [
                ("linux-x86_64", "cp_lin64"),
                ("linux-arm64", "cp_arm64"),
                ("macos-arm64", "cp_mac64"),
                ("windows-x86_64", "cp_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "cmp_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_std_compress_zstd_interop(self) -> None:
        """Bidirectional RFC 8878 Zstandard (std/compress/{zstd,zstd_enc}) roundtrip, live zstd CLI interop, and bomb-cap test."""
        with tempfile.TemporaryDirectory(prefix="trn_zst_") as td:
            ws = Path(td)
            for sub in ("core", "compress"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            proj = ws / "plates" / "zst_probe"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# zst_probe\n\n## Permissions\n- Only: `alloc, fs, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# zst_probe/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/compress` (allow: `alloc`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module zst_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/compress/zstd_fse as zf)\n"
                "  (use std/compress/zstd as zd)\n"
                "  (use std/compress/zstd_enc as ze)\n"
                "  (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body\n"
                "    (let src (host fs.read_bytes \"in.bin\"))\n"
                "    (if (call cur::bytes_eq args \"enc\") (then\n"
                "      (let r (call ze::zstd_compress src))\n"
                "      (if (not (get r ok)) (then (ret 11)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"dec\") (then\n"
                "      (let r (call zd::zstd_decompress src 262144))\n"
                "      (if (not (get r ok)) (then (ret 12)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"bomb\") (then\n"
                "      (let r (call zd::zstd_decompress src 4096))\n"
                "      (if (and (not (get r ok)) (eq (get r err) zf::ERR_LIMIT)) (then (ret 0)) (else (ret 99)))))\n"
                "    (ret 2))))\n",
                encoding="utf-8",
            )

            bin_path = ws / exe("zst_probe_bin")
            run_cmd(
                [self.terrane, "build", "zst_probe", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=ws,
            )

            st = 0xCAFEBABE12345678
            rand_buf = bytearray()
            for _ in range(8192):
                st = (st * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
                rand_buf.append((st >> 33) & 0xFF)

            json_payload = (
                b'{"service":"terrane-http","codec":"zstd","items":['
                + b",".join(
                    f'{{"id":{i},"path":"/api/v1/items/{i % 17}","ok":true,"note":"alpha beta gamma delta {i % 7}"}}'.encode()
                    for i in range(60)
                )
                + b"]}"
            )
            log_48k = (
                b"2026-12-20T15:00:00Z INFO request_id=abc12345 status=200 latency_ms=2 path=/v1/orders\n"
                b"2026-12-20T15:00:01Z WARN request_id=def67890 status=429 retry_after=1 path=/v1/items\n"
            ) * 280

            payloads = [
                ("empty", b""),
                ("tiny", b"hi zstd!"),
                ("rle", b"Z" * 10000),
                ("json", json_payload),
                ("log_48k", log_48k),
                ("incompressible_8k", bytes(rand_buf)),
            ]

            zstd_cli = shutil.which("zstd")
            for label, raw in payloads:
                # 1. Terrane compress -> Terrane decompress (and live zstd -d when installed!)
                (ws / "in.bin").write_bytes(raw)
                run_cmd([str(bin_path), "enc"], cwd=ws)
                t_zst = (ws / "out.bin").read_bytes()
                if label in ("rle", "json", "log_48k"):
                    assert len(t_zst) < len(raw) * 0.45, f"expected strong Zstd compression on {label}: {len(t_zst)} vs {len(raw)}"

                (ws / "in.bin").write_bytes(t_zst)
                run_cmd([str(bin_path), "dec"], cwd=ws)
                assert (ws / "out.bin").read_bytes() == raw, f"Terrane Zstd self-roundtrip mismatch on {label}"

                if zstd_cli:
                    cli_dec = subprocess.check_output([zstd_cli, "-d", "-c"], input=t_zst)
                    assert cli_dec == raw, f"Terrane->zstd CLI mismatch on {label}"

                    # 2. Live zstd CLI (-1, -3, -19 with --check and --no-check) -> Terrane decompress!
                    for flags in (["-1", "--no-check", "-c"], ["-3", "--check", "-c"], ["-19", "--check", "-c"]):
                        p_zst = subprocess.check_output([zstd_cli, *flags], input=raw)
                        (ws / "in.bin").write_bytes(p_zst)
                        run_cmd([str(bin_path), "dec"], cwd=ws)
                        assert (ws / "out.bin").read_bytes() == raw, f"zstd CLI {flags} -> Terrane mismatch on {label}"

            # 3. 1 MiB RLE Zstd bomb (~20 bytes!) MUST fail closed at max_out=4096 via early FCS check
            (ws / "in.bin").write_bytes(b"\x00" * (1024 * 1024))
            run_cmd([str(bin_path), "enc"], cwd=ws)
            bomb_zst = (ws / "out.bin").read_bytes()
            assert len(bomb_zst) < 64, f"expected compact RLE zstd bomb, got {len(bomb_zst)} bytes"
            (ws / "in.bin").write_bytes(bomb_zst)
            run_cmd([str(bin_path), "bomb"], cwd=ws)

            # 4. Cross-compile across all 4 targets
            for tgt, out_name in [
                ("linux-x86_64", "zp_lin64"),
                ("linux-arm64", "zp_arm64"),
                ("macos-arm64", "zp_mac64"),
                ("windows-x86_64", "zp_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "zst_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_std_http_encoding_and_optin_brotli(self) -> None:
        """End-to-end std/http/encoding negotiation + dead-code-stripped Brotli dict + bidirectional brotli CLI interop."""
        with tempfile.TemporaryDirectory(prefix="trn_br_") as td:
            ws = Path(td)
            for sub in ("core", "alloc", "compress", "http", "json", "net", "time"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")

            # 1. Non-Brotli HTTP encoding binary: verify 122 KB Brotli static dictionary is completely absent (< 95 KB)!
            neg_proj = ws / "plates" / "neg_probe"
            (neg_proj / ".trn").mkdir(parents=True)
            (neg_proj / "_plate.trn.v.md").write_text(
                "# neg_probe\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (neg_proj / "main.trn.v.md").write_text(
                "# neg_probe/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/http` (allow: `alloc`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (neg_proj / ".trn" / "main.trn").write_text(
                "(module neg_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/http/encoding as enc)\n"
                "  (fn main (params) (eff alloc io) (ret i64) (body\n"
                "    (if (ne (call enc::negotiate_encoding \"gzip, deflate, br, zstd\" enc::ALLOW_ALL) enc::ENC_ZSTD) (then (ret 1)))\n"
                "    (if (ne (call enc::negotiate_encoding \"gzip, deflate, br\" enc::ALLOW_ALL) enc::ENC_BROTLI) (then (ret 2)))\n"
                "    (if (ne (call enc::negotiate_encoding \"gzip, deflate, br\" enc::ALLOW_STANDARD) enc::ENC_GZIP) (then (ret 3)))\n"
                "    (if (ne (call enc::negotiate_encoding \"zstd;q=0, br;q=0.5, deflate;q=0.9\" enc::ALLOW_ALL) enc::ENC_DEFLATE) (then (ret 4)))\n"
                "    (if (ne (call enc::negotiate_encoding \"*;q=0\" enc::ALLOW_ALL) enc::ENC_UNKNOWN) (then (ret 5)))\n"
                "    (if (not (call cur::bytes_eq (call enc::vary_accept_encoding \"Origin\") \"Origin, Accept-Encoding\")) (then (ret 6)))\n"
                "    (if (not (call enc::is_compressible_content_type \"application/problem+json\")) (then (ret 7)))\n"
                "    (if (call enc::is_compressible_content_type \"image/png\") (then (ret 8)))\n"
                "    (if (ne (call enc::compute_bomb_limit 100 1048576 100) 10000) (then (ret 9)))\n"
                "    (do (host io.write_bytes \"ENC_NEG_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            neg_bin = ws / exe("neg_probe_bin")
            run_cmd([self.terrane, "build", "neg_probe", "--native", "--no-cache", "-o", str(neg_bin)], cwd=ws)
            neg_sz = neg_bin.stat().st_size
            assert neg_sz < 40000, f"non-Brotli HTTP encoding binary unexpectedly large ({neg_sz} B); dict leaked?"
            nres = run_cmd([str(neg_bin)], cwd=ws)
            assert nres.stdout == b"ENC_NEG_OK", f"unexpected neg_probe output: {nres.stdout!r}"

            # 2. Opt-in ext/brotli/codec bidirectional interop + bomb defense + 4-target cross-compile
            br_proj = ws / "plates" / "br_probe"
            (br_proj / ".trn").mkdir(parents=True)
            (br_proj / "_plate.trn.v.md").write_text(
                "# br_probe\n\n## Permissions\n- Only: `alloc, fs, io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (br_proj / "main.trn.v.md").write_text(
                "# br_probe/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `ext/brotli` (allow: `alloc`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (br_proj / ".trn" / "main.trn").write_text(
                "(module br_probe/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use ext/brotli/codec as br)\n"
                "  (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body\n"
                "    (let src (host fs.read_bytes \"in.bin\"))\n"
                "    (if (call cur::bytes_eq args \"enc\") (then\n"
                "      (let r (call br::brotli_compress src))\n"
                "      (if (not (get r ok)) (then (ret 11)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"dec\") (then\n"
                "      (let r (call br::brotli_decompress src 262144))\n"
                "      (if (not (get r ok)) (then (ret 12)))\n"
                "      (do (host fs.write_bytes \"out.bin\" (get r data)))\n"
                "      (ret 0)))\n"
                "    (if (call cur::bytes_eq args \"bomb\") (then\n"
                "      (let r (call br::brotli_decompress src 4096))\n"
                "      (if (and (not (get r ok)) (eq (get r err) br::ERR_LIMIT)) (then (ret 0)) (else (ret 99)))))\n"
                "    (ret 2))))\n",
                encoding="utf-8",
            )
            br_bin = ws / exe("br_probe_bin")
            run_cmd([self.terrane, "build", "br_probe", "--native", "--no-cache", "-o", str(br_bin)], cwd=ws)

            st = 0xDEADBEEF01234567
            rand_buf = bytearray()
            for _ in range(8192):
                st = (st * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF
                rand_buf.append((st >> 33) & 0xFF)

            html_payload = (
                b'<!DOCTYPE html><html lang="en"><head><title>Terrane HTTP Brotli</title></head><body>'
                b"<p>The time for verified information, government, development, application, and system software is now.</p>"
                + b"".join(
                    f'<div><span>item {i}: alpha beta gamma delta ({i % 7})</span></div>'.encode()
                    for i in range(60)
                )
                + b"</body></html>"
            )
            payloads = [
                ("empty", b""),
                ("tiny", b"hello brotli!"),
                ("rle", b"B" * 4096),
                ("html_dict", html_payload),
                ("incompressible_8k", bytes(rand_buf)),
            ]
            br_cli = shutil.which("brotli")
            for label, raw in payloads:
                (ws / "in.bin").write_bytes(raw)
                run_cmd([str(br_bin), "enc"], cwd=ws)
                t_br = (ws / "out.bin").read_bytes()
                if label in ("rle", "html_dict"):
                    assert len(t_br) < len(raw) * 0.45, f"expected strong Brotli compression on {label}: {len(t_br)} vs {len(raw)}"

                (ws / "in.bin").write_bytes(t_br)
                run_cmd([str(br_bin), "dec"], cwd=ws)
                assert (ws / "out.bin").read_bytes() == raw, f"Terrane Brotli self-roundtrip mismatch on {label}"

                if br_cli:
                    cli_dec = subprocess.check_output([br_cli, "-d", "-c"], input=t_br)
                    assert cli_dec == raw, f"Terrane->brotli CLI mismatch on {label}"
                    for q in ("0", "1", "6", "11"):
                        p_br = subprocess.check_output([br_cli, "-q", q, "-c"], input=raw)
                        (ws / "in.bin").write_bytes(p_br)
                        run_cmd([str(br_bin), "dec"], cwd=ws)
                        assert (ws / "out.bin").read_bytes() == raw, f"brotli CLI -q {q} -> Terrane mismatch on {label}"

            # 3. 32 KB RLE Brotli bomb (< 32 bytes compressed!) MUST fail closed at max_out=4096 via early MLEN check
            (ws / "in.bin").write_bytes(b"A" * 32768)
            run_cmd([str(br_bin), "enc"], cwd=ws)
            bomb_br = (ws / "out.bin").read_bytes()
            assert len(bomb_br) < 40, f"expected compact RLE brotli bomb, got {len(bomb_br)} bytes"
            (ws / "in.bin").write_bytes(bomb_br)
            run_cmd([str(br_bin), "bomb"], cwd=ws)

            # 4. Cross-compile opt-in Brotli across all 4 native targets
            for tgt, out_name in [
                ("linux-x86_64", "bp_lin64"),
                ("linux-arm64", "bp_arm64"),
                ("macos-arm64", "bp_mac64"),
                ("windows-x86_64", "bp_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", "br_probe", "--target", tgt, "--no-cache", "-o", str(ws / out_name)],
                    cwd=ws,
                )

    def test_example_weather_dashboard_and_compression(self) -> None:
        import gzip
        import http.server
        import threading
        import zlib

        def recv_http(sock: socket.socket, buf: bytearray) -> tuple[bytes, bytes]:
            while b"\r\n\r\n" not in buf:
                chunk = sock.recv(4096)
                if not chunk:
                    raise AssertionError(f"EOF waiting for headers; got {bytes(buf)!r}")
                buf.extend(chunk)
            sep = buf.index(b"\r\n\r\n")
            hdrs = bytes(buf[:sep])
            del buf[: sep + 4]
            cl = 0
            for line in hdrs.split(b"\r\n")[1:]:
                if line.lower().startswith(b"content-length:"):
                    cl = int(line.split(b":", 1)[1].strip())
            while len(buf) < cl:
                chunk = sock.recv(4096)
                if not chunk:
                    raise AssertionError(f"EOF waiting for body ({len(buf)}/{cl})")
                buf.extend(chunk)
            body = bytes(buf[:cl])
            del buf[:cl]
            return hdrs, body

        state_lock = threading.Lock()
        counters = {"geo_hits": 0, "forecast_hits": 0, "saw_accept_enc": False}

        geo_json = json.dumps(
            {
                "results": [
                    {
                        "id": 5809844,
                        "name": "Seattle",
                        "latitude": 47.6062,
                        "longitude": -122.3321,
                        "country": "United States",
                        "admin1": "Washington",
                    },
                    {
                        "id": 9999,
                        "name": "<script>alert(1)</script>",
                        "latitude": 10.0,
                        "longitude": 20.0,
                        "country": "Testland",
                        "admin1": "Xss",
                    },
                ]
            }
        ).encode("utf-8")

        forecast_json = json.dumps(
            {
                "latitude": 47.61,
                "longitude": -122.33,
                "timezone": "America/Los_Angeles",
                "current": {
                    "time": "2026-12-20T12:00",
                    "temperature_2m": 54.5,
                    "relative_humidity_2m": 78,
                    "apparent_temperature": 51.2,
                    "weather_code": 2,
                    "wind_speed_10m": 8.4,
                    "is_day": 1,
                },
                "daily": {
                    "time": [
                        "2026-12-20",
                        "2026-12-21",
                        "2026-12-22",
                        "2026-12-23",
                        "2026-12-24",
                        "2026-12-25",
                        "2026-12-26",
                    ],
                    "weather_code": [2, 61, 3, 0, 71, 3, 95],
                    "temperature_2m_max": [56.0, 52.1, 50.4, 49.0, 44.2, 48.5, 51.0],
                    "temperature_2m_min": [43.2, 41.0, 39.8, 36.5, 33.1, 37.0, 40.2],
                    "precipitation_probability_max": [20, 85, 30, 5, 70, 25, 90],
                },
            }
        ).encode("utf-8")

        class MockOpenMeteo(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_GET(self) -> None:
                ae = self.headers.get("Accept-Encoding", "")
                if "gzip" in ae and "deflate" in ae:
                    with state_lock:
                        counters["saw_accept_enc"] = True
                if self.path.startswith("/v1/search"):
                    with state_lock:
                        counters["geo_hits"] += 1
                    payload = gzip.compress(geo_json)
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Encoding", "gzip")
                    self.send_header("Content-Length", str(len(payload)))
                    self.send_header("Connection", "close")
                    self.end_headers()
                    self.wfile.write(payload)
                elif self.path.startswith("/v1/forecast"):
                    with state_lock:
                        counters["forecast_hits"] += 1
                        hit = counters["forecast_hits"]
                    if hit == 1:
                        # Inject transient 503 on first call to prove request_with_retry recovery
                        msg = b"temporarily overloaded"
                        self.send_response(503)
                        self.send_header("Content-Length", str(len(msg)))
                        self.send_header("Connection", "close")
                        self.end_headers()
                        self.wfile.write(msg)
                        return
                    payload = zlib.compress(forecast_json)
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Encoding", "deflate")
                    self.send_header("Content-Length", str(len(payload)))
                    self.send_header("Connection", "close")
                    self.end_headers()
                    self.wfile.write(payload)
                else:
                    self.send_response(404)
                    self.send_header("Content-Length", "0")
                    self.send_header("Connection", "close")
                    self.end_headers()

            def log_message(self, *args: object) -> None:
                pass

        mock_srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), MockOpenMeteo)
        mock_port = mock_srv.server_address[1]
        mock_base = f"http://127.0.0.1:{mock_port}"
        t_mock = threading.Thread(target=mock_srv.serve_forever, daemon=True)
        t_mock.start()

        try:
            with tempfile.TemporaryDirectory(prefix="trn_weather_") as td:
                ws = Path(td)
                db_path = ws / "weather.tkv"
                w_bin = ws / exe("weather")

                # 1. Verify Plate specs and compile standalone native weather binary
                run_cmd([self.terrane, "verify", "examples/weather"], cwd=self.repo_root)
                run_cmd(
                    [self.terrane, "build", "examples/weather", "--native", "--no-cache", "-o", str(w_bin)],
                    cwd=self.repo_root,
                )

                # 2. CLI `now Seattle` mode: retries 503, decompresses gzip + deflate, caches locally
                cli_out = run_cmd(
                    [
                        str(w_bin),
                        "--db", str(db_path),
                        "--geo-base", mock_base,
                        "--api-base", mock_base,
                        "now", "Seattle",
                    ],
                    cwd=ws,
                ).stdout.decode("utf-8")
                assert "Seattle, United States" in cli_out, f"unexpected CLI output: {cli_out!r}"
                assert "Now: 54.5 F | Partly cloudy" in cli_out, f"missing current weather: {cli_out!r}"
                assert "2026-12-21: Light rain" in cli_out, f"missing outlook: {cli_out!r}"
                assert counters["saw_accept_enc"], "client did not send Accept-Encoding: gzip, deflate"
                assert counters["forecast_hits"] == 2, f"expected 503 + retry = 2 hits, got {counters['forecast_hits']}"

                # 3. Live Pave Dashboard server mode with zstd/gzip/deflate response compression + caching + favorites
                proc = subprocess.Popen(
                    [
                        str(w_bin),
                        "serve",
                        "--host", "127.0.0.1",
                        "--port", "0",
                        "--db", str(db_path),
                        "--geo-base", mock_base,
                        "--api-base", mock_base,
                    ],
                    cwd=ws,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                try:
                    assert proc.stdout is not None
                    banner = proc.stdout.readline()
                    m = re.search(rb"http://127\.0\.0\.1:(\d+)", banner)
                    assert m, f"missing weather server port in banner: {banner!r}"
                    port = int(m.group(1))

                    def w_req(raw: bytes, p_num: int = port) -> tuple[bytes, bytes]:
                        with socket.create_connection(("127.0.0.1", p_num), timeout=5.0) as s:
                            s.sendall(raw)
                            return recv_http(s, bytearray())

                    # 3a. /health + security headers + browser-safe parallel socket check (keep-alive doesn't block socket 2)
                    with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s1:
                        s1.sendall(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n")
                        h0, b0 = recv_http(s1, bytearray())
                        assert b"200 OK" in h0 and json.loads(b0) == {"service": "weather", "status": "ok"}
                        assert b"Connection: close" in h0
                        assert b"X-Content-Type-Options: nosniff" in h0
                        assert b"Referrer-Policy: no-referrer" in h0
                        assert b"X-Frame-Options: DENY" in h0
                        assert b"Vary: Accept-Encoding" in h0
                        # While s1 is still open on the client side, a parallel socket (/favicon.ico) must respond immediately
                        hfav, _ = w_req(b"GET /favicon.ico HTTP/1.1\r\nHost: localhost\r\n\r\n")
                        assert b"204 No Content" in hfav

                    # 3a2. 0-byte speculative preconnect socket must time out via SO_RCVTIMEO (~2s) without wedging server
                    with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s_idle:
                        h_after_idle, _ = w_req(b"GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n")
                        assert b"200 OK" in h_after_idle
                        _ = s_idle

                    # 3b. GET / with Accept-Encoding: gzip, deflate, zstd -> zstd response + MISS -> populates cache
                    h1, b1 = w_req(
                        b"GET / HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip, deflate, zstd\r\n\r\n"
                    )
                    assert b"200 OK" in h1 and b"Content-Encoding: zstd" in h1
                    assert b"X-Cache: MISS" in h1 and b"Vary: Accept-Encoding" in h1
                    assert b1[:4] == b"\x28\xb5\x2f\xfd", f"expected Zstd frame magic, got {b1[:4]!r}"
                    zstd_cli = shutil.which("zstd")
                    if zstd_cli:
                        html1 = subprocess.check_output([zstd_cli, "-d", "-c"], input=b1)
                        assert b"Terrane Weather" in html1 and b"Minneapolis" in html1 and b"7-Day Forecast" in html1
                    hits_after_root = counters["forecast_hits"]
                    assert hits_after_root == 3

                    # 3c. Repeat GET / with Accept-Encoding: gzip -> gzip response + X-Cache: HIT (no upstream call!)
                    h2, b2 = w_req(b"GET / HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n")
                    assert b"200 OK" in h2 and b"Content-Encoding: gzip" in h2 and b"X-Cache: HIT" in h2
                    assert counters["forecast_hits"] == hits_after_root, "TTL cache HIT should not hit upstream"
                    html2 = gzip.decompress(b2)
                    assert b"Terrane Weather" in html2 and b"Cached" in html2
                    assert b'stroke="currentColor"' in html2 and b'pave-get="/search"' in html2 and b"window.TerraneWasm=" in html2

                    # 3c2. Compile-time verified static assets (`## Assets` + `weather/assets`):
                    # fingerprinted URL, immutable caching, ETag + 304 Not Modified, gzip compression, and inline SVGs
                    m_css = re.search(rb'href="(/static/app\.([0-9a-f]{8})\.css)"', html2)
                    assert m_css, f"expected fingerprinted /static/app.<hash8>.css link in HTML: {html2[:1000]!r}"
                    css_url = m_css.group(1)
                    css_hash = m_css.group(2)
                    expected_etag = b'"' + css_hash + b'"'
                    expected_css = (self.repo_root / "examples" / "weather" / "assets" / "app.css").read_bytes()

                    hc1, bc1 = w_req(
                        b"GET " + css_url + b" HTTP/1.1\r\nHost: localhost\r\nAccept-Encoding: gzip\r\n\r\n"
                    )
                    assert b"200 OK" in hc1, f"expected 200 for {css_url!r}, got {hc1!r}"
                    assert b"Content-Type: text/css; charset=utf-8" in hc1
                    assert b"Cache-Control: public, max-age=31536000, immutable" in hc1
                    assert b"ETag: " + expected_etag in hc1
                    assert b"Content-Encoding: gzip" in hc1
                    assert gzip.decompress(bc1) == expected_css

                    # Conditional GET with matching If-None-Match -> 304 Not Modified with empty body
                    hc304, bc304 = w_req(
                        b"GET " + css_url + b" HTTP/1.1\r\nHost: localhost\r\nIf-None-Match: "
                        + expected_etag + b"\r\n\r\n"
                    )
                    assert b"304 Not Modified" in hc304, f"expected 304, got {hc304!r}"
                    assert b"ETag: " + expected_etag in hc304
                    assert bc304 == b"", f"304 response must have empty body, got {bc304!r}"

                    # Un-fingerprinted asset URL works with no-cache revalidation + ETag
                    hc_raw, bc_raw = w_req(b"GET /static/app.css HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    assert b"200 OK" in hc_raw and b"Cache-Control: public, no-cache" in hc_raw
                    assert b"ETag: " + expected_etag in hc_raw and bc_raw == expected_css

                    # SVG asset serves with image/svg+xml and unknown asset falls through to 404
                    h_svg, b_svg = w_req(b"GET /static/icons/sun.svg HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    assert b"200 OK" in h_svg and b"Content-Type: image/svg+xml" in h_svg
                    assert b_svg == (self.repo_root / "examples" / "weather" / "assets" / "icons" / "sun.svg").read_bytes()
                    h_404, _ = w_req(b"GET /static/does-not-exist.css HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    assert b"404 Not Found" in h_404

                    # 3d. Pave HATEOAS /search with Accept-Encoding: deflate -> verifies zlib response + XSS escaping
                    h3, b3 = w_req(
                        b"GET /search?q=Seattle&unit=f HTTP/1.1\r\nHost: localhost\r\n"
                        b"Pave-Request: true\r\nAccept-Encoding: deflate\r\n\r\n"
                    )
                    assert b"200 OK" in h3 and b"Content-Encoding: deflate" in h3
                    html3 = zlib.decompress(b3)
                    assert b"Seattle" in html3 and b"Washington, United States" in html3
                    assert b"&lt;script&gt;alert(1)&lt;/script&gt;" in html3
                    assert b"<script>alert(1)</script>" not in html3

                    # 3e. Pave HATEOAS partial /forecast for Seattle -> cached from CLI `now Seattle`, no <!DOCTYPE html>
                    h4, b4 = w_req(
                        b"GET /forecast?lat=47.6062&lon=-122.3321&name=Seattle&region=Washington&unit=f HTTP/1.1\r\n"
                        b"Host: localhost\r\nPave-Request: true\r\n\r\n"
                    )
                    assert b"200 OK" in h4 and b"X-Cache: HIT" in h4
                    assert b'<article id="forecast-panel">' in b4 and b"<!DOCTYPE html>" not in b4
                    assert b"54.5 F" in b4 and b"Partly cloudy" in b4

                    # 3f. POST /favorites adds Seattle; POST /favorites/remove removes London
                    add_body = b"lat=47.6062&lon=-122.3321&name=Seattle&region=Washington&unit=f"
                    h5, b5 = w_req(
                        f"POST /favorites HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(add_body)}\r\n\r\n".encode()
                        + add_body
                    )
                    assert b"200 OK" in h5 and b"Seattle" in b5 and b"Minneapolis" in b5

                    rm_body = b"lat=51.51&lon=-0.13&unit=f"
                    h6, b6 = w_req(
                        f"POST /favorites/remove HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(rm_body)}\r\n\r\n".encode()
                        + rm_body
                    )
                    assert b"200 OK" in h6 and b"Seattle" in b6 and b"London" not in b6

                    # 3g. /api/forecast JSON endpoint + /feed.xml RSS 2.0 XML template + confirm /__dev/boot is 404
                    h_rss, b_rss = w_req(
                        b"GET /feed.xml?lat=47.6062&lon=-122.3321&name=St.%20Paul%20%26%20Mpls&region=MN&unit=f HTTP/1.1\r\n"
                        b"Host: localhost\r\n\r\n"
                    )
                    assert b"200 OK" in h_rss and b"Content-Type: application/rss+xml; charset=utf-8" in h_rss
                    assert b'<?xml version="1.0" encoding="UTF-8"?>' in b_rss
                    assert b'<rss version="2.0">' in b_rss and b"</rss>" in b_rss
                    assert b"<title>Terrane Weather - St. Paul &amp; Mpls</title>" in b_rss
                    assert b"<item>" in b_rss and b"2026-12-21: Light rain" in b_rss
                    h_dev_off, _ = w_req(b"GET /__dev/boot HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    assert b"404 Not Found" in h_dev_off
                    assert b"/__dev/boot" not in html2

                    h7, b7 = w_req(
                        b"GET /api/forecast?lat=44.98&lon=-93.26&unit=f HTTP/1.1\r\n"
                        b"Host: localhost\r\nConnection: close\r\n\r\n"
                    )
                    assert b"200 OK" in h7 and b"X-Cache: HIT" in h7
                    j7 = json.loads(b7)
                    assert j7["current"]["temperature_2m"] == 54.5
                finally:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5.0)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(timeout=5.0)

                # 4. --dev live-reload mode exposes /__dev/boot and injects auto-reload script
                dproc = subprocess.Popen(
                    [
                        str(w_bin),
                        "serve",
                        "--host", "127.0.0.1",
                        "--port", "0",
                        "--dev",
                        "--db", str(db_path),
                        "--geo-base", mock_base,
                        "--api-base", mock_base,
                    ],
                    cwd=ws,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                try:
                    assert dproc.stdout is not None
                    dban = dproc.stdout.readline()
                    dm = re.search(rb"http://127\.0\.0\.1:(\d+)", dban)
                    assert dm and b"dev-reload=on" in dban, f"unexpected --dev banner: {dban!r}"
                    dport = int(dm.group(1))
                    dh0, db0 = w_req(b"GET /__dev/boot HTTP/1.1\r\nHost: localhost\r\n\r\n", dport)
                    assert b"200 OK" in dh0 and b"Cache-Control: no-store" in dh0
                    assert db0.isdigit(), f"expected numeric boot_id, got {db0!r}"
                    dh1, db1 = w_req(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n", dport)
                    assert b"200 OK" in dh1 and b"fetch('/__dev/boot'" in db1
                finally:
                    dproc.terminate()
                    try:
                        dproc.wait(timeout=5.0)
                    except subprocess.TimeoutExpired:
                        dproc.kill()
                        dproc.wait(timeout=5.0)
        finally:
            mock_srv.shutdown()
            mock_srv.server_close()

    def test_fs_kill_pid_and_terrane_dev_hot_reload(self) -> None:
        import threading

        with tempfile.TemporaryDirectory(prefix="trn_dev_") as td:
            ws = Path(td)

            # 1. Direct `(host fs.kill_pid pid)` + `(host fs.wait_pid pid)` test + 4-target cross-compile
            slp_src = ws / "sleeper.trn"
            slp_bin = ws / exe("sleeper")
            slp_src.write_text(
                "(module test/sleeper\n"
                "  (fn main (params) (eff clock) (ret i64) (body\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 200))) (decreases (sub 200 i)) (lt i 200)\n"
                "      (do (host clock.sleep_ms 50))\n"
                "      (set i (add i 1)))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(slp_src), "--native", "--no-cache", "-o", str(slp_bin)], cwd=ws)

            slp_lit = str(slp_bin).replace("\\", "\\\\").replace('"', '\\"')
            kil_src = ws / "killer.trn"
            kil_bin = ws / exe("killer")
            kil_src.write_text(
                "(module test/killer\n"
                "  (fn main (params) (eff alloc clock fs io) (ret i64) (body\n"
                "    (if (ne (host fs.kill_pid -1) -1) (then (ret 1)))\n"
                f"    (let pid (host fs.spawn_args \"{slp_lit}\" \"\"))\n"
                "    (if (le pid 0) (then (ret 2)))\n"
                "    (do (host clock.sleep_ms 60))\n"
                "    (if (ne (host fs.kill_pid pid) 0) (then (ret 3)))\n"
                "    (let _w (host fs.wait_pid pid))\n"
                "    (do (host io.write_bytes \"KILL_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(kil_src), "--native", "--no-cache", "-o", str(kil_bin)], cwd=ws)
            t0 = time.monotonic()
            kres = run_cmd([str(kil_bin)], cwd=ws)
            assert kres.stdout == b"KILL_OK", f"unexpected killer stdout: {kres.stdout!r}"
            assert time.monotonic() - t0 < 5.0, "sleeper was not terminated promptly by fs.kill_pid"

            for tgt, out_name in [
                ("linux-x86_64", "k_lin64"),
                ("linux-arm64", "k_arm64"),
                ("macos-arm64", "k_mac64"),
                ("windows-x86_64", "k_win64.exe"),
            ]:
                run_cmd([self.terrane, "emit", str(kil_src), "--target", tgt, "--no-cache", "-o", str(ws / out_name)], cwd=ws)

            # 2. Live `terrane dev` hot-reload against a minimal HTTP/1.1 server Plate
            for sub in ("core", "alloc", "json", "net", "time", "http"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            app_dir = ws / "plates" / "live_app"
            (app_dir / ".trn").mkdir(parents=True)
            (app_dir / "_plate.trn.v.md").write_text(
                "# live_app\n\n## Permissions\n- Only: `alloc, io, net`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (app_dir / "main.trn.v.md").write_text(
                "# live_app/main\n\n## Permissions\n- Only: `alloc, io, net`\n\n"
                "## Dependencies\n- `std/http` (allow: `alloc, net`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )

            # Reserve an ephemeral port for the watched server
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as ps:
                ps.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                ps.bind(("127.0.0.1", 0))
                port = ps.getsockname()[1]

            def write_app_src(reply: str, broken: bool = False) -> None:
                body_expr = "undefined_var_boom" if broken else f'"{reply}"'
                (app_dir / ".trn" / "main.trn").write_text(
                    "(module live_app/main\n"
                    "  (use std/http/server as srv)\n"
                    "  (use std/http/serve as http)\n"
                    "  (fn main (params (ref args bytes)) (eff alloc io net) (ret i64) (body\n"
                    f"    (let lres (call http::listen \"127.0.0.1\" {port}))\n"
                    "    (if (lt lres 0) (then (ret 1)))\n"
                    "    (let lfd (call http::listener_fd lres))\n"
                    "    (while (inv true) true\n"
                    "      (let cfd (call http::accept lfd))\n"
                    "      (if (lt cfd 0) (then (break)))\n"
                    "      (arena_scope\n"
                    "        (let req (call http::read_request cfd \"\"))\n"
                    "        (if (get req ok)\n"
                    "          (then\n"
                    f"            (let env (call srv::text_response 200 {body_expr}))\n"
                    "            (let _w (call http::write_envelope cfd env false)))))\n"
                    "      (do (call http::close cfd)))\n"
                    "    (do (call http::close lfd))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

            def poll_http_body(expected: bytes, timeout_s: float = 12.0) -> None:
                deadline = time.monotonic() + timeout_s
                last_got = b""
                while time.monotonic() < deadline:
                    try:
                        with socket.create_connection(("127.0.0.1", port), timeout=0.5) as s:
                            s.sendall(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                            chunks = []
                            while True:
                                d = s.recv(4096)
                                if not d:
                                    break
                                chunks.append(d)
                            raw = b"".join(chunks)
                            if b"\r\n\r\n" in raw:
                                last_got = raw.split(b"\r\n\r\n", 1)[1]
                                if last_got == expected:
                                    return
                    except OSError:
                        pass
                    time.sleep(0.05)
                raise AssertionError(f"timed out waiting for HTTP body {expected!r}; last got {last_got!r}")

            write_app_src("HELLO_V1")

            stderr_lines: list[bytes] = []
            stderr_lock = threading.Lock()
            proc = subprocess.Popen(
                [
                    self.terrane,
                    "dev",
                    "plates/live_app",
                    "--interval", "80",
                    "--max-reloads", "3",
                ],
                cwd=ws,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )

            def drain(pipe: object, sink: list[bytes] | None = None) -> None:
                assert pipe is not None
                for ln in pipe:  # type: ignore[union-attr]
                    if sink is not None:
                        with stderr_lock:
                            sink.append(ln)

            t_out = threading.Thread(target=drain, args=(proc.stdout, None), daemon=True)
            t_err = threading.Thread(target=drain, args=(proc.stderr, stderr_lines), daemon=True)
            t_out.start()
            t_err.start()

            try:
                # 2a. Initial v1 live
                poll_http_body(b"HELLO_V1")

                # 2b. Edit -> automatic hot reload to v2 on the same port
                write_app_src("HELLO_V2")
                poll_http_body(b"HELLO_V2")

                # 2c. Broken edit -> rebuild fails cleanly while keeping v2 alive
                write_app_src("BROKEN", broken=True)
                deadline = time.monotonic() + 10.0
                saw_fail = False
                while time.monotonic() < deadline:
                    with stderr_lock:
                        if any(b"keeping previous process running" in ln for ln in stderr_lines):
                            saw_fail = True
                            break
                    time.sleep(0.05)
                assert saw_fail, f"expected rebuild-failed message; stderr={stderr_lines!r}"
                poll_http_body(b"HELLO_V2", timeout_s=3.0)

                # 2d. Fix edit -> automatic hot reload to v3
                write_app_src("HELLO_V3")
                poll_http_body(b"HELLO_V3")

                # 2e. Trigger 3rd reload -> hits `--max-reloads 3`, cleanly kills child, and exits 0
                write_app_src("HELLO_V4")
                rc = proc.wait(timeout=12.0)
                assert rc == 0, f"expected terrane dev exit 0 on --max-reloads, got {rc}; stderr={stderr_lines!r}"
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5.0)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(timeout=5.0)

    def test_ext_http_client_server_middleware_and_breaker(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_ext_http_") as td:
            ws = Path(td)
            for sub in ("core", "alloc", "text", "json", "io", "rand", "time", "net", "compress", "http", "crypto"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            for sub in ("resilience", "tls", "http"):
                shutil.copytree(self.repo_root / "plates" / "ext" / sub, ws / "plates" / "ext" / sub)
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", ws / "plates" / "ext" / "_plate.trn.v.md")

            # 1. Build a Terrane HTTP/1.1 server powered by ext/http/{middleware,server}
            srv_dir = ws / "plates" / "ext_srv"
            (srv_dir / ".trn").mkdir(parents=True)
            (srv_dir / "_plate.trn.v.md").write_text(
                "# ext_srv\n\n## Permissions\n- Only: `alloc, io, clock, net`\n\n## Limits\n- Wasm size: <= 160 KB\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (srv_dir / "main.trn.v.md").write_text(
                "# ext_srv/main\n\n## Permissions\n- Only: `alloc, io, clock, net`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n"
                "- `std/http` (allow: `alloc, net`)\n- `ext/http` (allow: `alloc, io, clock, net`)\n\n"
                "## Limits\n- Wasm size: <= 160 KB\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (srv_dir / ".trn" / "main.trn").write_text(
                "(module ext_srv/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use std/http/server as srv)\n"
                "  (use std/http/serve as http)\n"
                "  (use ext/http/middleware as mw)\n"
                "  (use ext/http/server as xsrv)\n"
                "  (fn main (params (ref args bytes)) (eff alloc io clock net) (ret i64) (body\n"
                "    (let lst (call xsrv::bind_server \"127.0.0.1\" 0))\n"
                "    (if (not (get lst ok)) (then (ret 1)))\n"
                "    (let b (call sb::str_buf_new 64))\n"
                "    (do (call sb::str_buf_push_bytes b \"READY http://127.0.0.1:\"))\n"
                "    (do (call sb::str_buf_push_i64 b (get lst port)))\n"
                "    (do (call sb::str_buf_push_u8 b 10))\n"
                "    (do (host io.write_bytes (call sb::str_buf_finish b)))\n"
                "    (let cfg0 (call mw::server_mw_new mw::MW_DEFAULT_SERVER))\n"
                "    (let cfg (call mw::server_mw_with_cors (call mw::server_mw_with_min_compress cfg0 64) \"https://demo.test\"))\n"
                "    (let_mut flaky_n 0)\n"
                "    (let_mut down_n 0)\n"
                "    (while (inv true) true\n"
                "      (let cfd (call http::accept (get lst fd)))\n"
                "      (if (lt cfd 0) (then (break)))\n"
                "      (let req (call http::read_request cfd \"\"))\n"
                "      (if (get req ok)\n"
                "        (then\n"
                "          (let m (get req method))\n"
                "          (let t (get req target))\n"
                "          (let h (get req headers))\n"
                "          (let body (get req body))\n"
                "          (let_mut env (call srv::not_found \"nope\"))\n"
                "          (if (call cur::bytes_eq m \"OPTIONS\")\n"
                "            (then (set env (call mw::cors_preflight_response cfg)))\n"
                "            (elif (call cur::bytes_eq t \"/json\")\n"
                "              (set env (call srv::ok_json \"{\\\"msg\\\":\\\"hello compressed json payload payload payload payload payload payload payload payload payload payload\\\"}\")))\n"
                "            (elif (call cur::bytes_eq t \"/echo\")\n"
                "              (let ce (call srv::header_value h \"Content-Encoding\"))\n"
                "              (let dec (call mw::decompress_http_body body ce 65536 100))\n"
                "              (if (get dec ok)\n"
                "                (then (set env (call srv::ok_json (get dec data))))\n"
                "                (else (set env (call srv::bad_request (get dec err_msg))))))\n"
                "            (elif (call cur::bytes_eq t \"/secret\")\n"
                "              (if (call mw::check_bearer_auth h \"s3cr3t\")\n"
                "                (then (set env (call srv::ok_json \"{\\\"auth\\\":true}\")))\n"
                "                (else (set env (call srv::error_json 401 \"unauthorized\")))))\n"
                "            (elif (call cur::bytes_eq t \"/flaky\")\n"
                "              (if (lt flaky_n 1000000) (then (set flaky_n (add flaky_n 1))))\n"
                "              (if (eq flaky_n 1)\n"
                "                (then (set env (call srv::with_header (call srv::error_json 503 \"retry\") \"Retry-After\" \"0\")))\n"
                "                (else (set env (call srv::ok_json \"{\\\"flaky\\\":\\\"recovered\\\"}\")))))\n"
                "            (elif (call cur::bytes_eq t \"/down\")\n"
                "              (if (lt down_n 1000000) (then (set down_n (add down_n 1))))\n"
                "              (if (le down_n 2)\n"
                "                (then (set env (call srv::error_json 503 \"down\")))\n"
                "                (else (set env (call srv::ok_json \"{\\\"down\\\":\\\"healed\\\"}\"))))))\n"
                "          (let _w (call xsrv::send_with_middleware cfd cfg h env false))))\n"
                "      (do (call http::close cfd)))\n"
                "    (do (call xsrv::close_server lst))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            srv_bin = ws / exe("ext_srv")
            run_cmd([self.terrane, "build", "plates/ext_srv", "--native", "--no-cache", "-o", str(srv_bin)], cwd=ws)

            # 2. Launch the Terrane server
            sproc = subprocess.Popen([str(srv_bin)], cwd=ws, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                assert sproc.stdout is not None
                banner = sproc.stdout.readline()
                m = re.search(rb"http://127\.0\.0\.1:(\d+)", banner)
                assert m, f"missing ext_srv port in banner: {banner!r}"
                base_url = f"http://127.0.0.1:{int(m.group(1))}"

                # 3. Build and run a Terrane ext/http/client + CircuitBreaker driver against ext_srv
                cli_dir = ws / "plates" / "ext_cli"
                (cli_dir / ".trn").mkdir(parents=True)
                (cli_dir / "_plate.trn.v.md").write_text(
                    "# ext_cli\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n## Limits\n- Wasm size: <= 384 KB\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (cli_dir / "main.trn.v.md").write_text(
                    "# ext_cli/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n"
                    "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/time` (allow: `clock`)\n"
                    "- `std/http` (allow: `alloc`)\n- `ext/resilience` (allow: `alloc, clock, rng`)\n"
                    "- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)\n\n"
                    "## Limits\n- Wasm size: <= 384 KB\n- Overflow: checked\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (cli_dir / ".trn" / "main.trn").write_text(
                    "(module ext_cli/main\n"
                    "  (use std/core/cursor as cur)\n"
                    "  (use std/time/clock as clk)\n"
                    "  (use std/http/encoding as enc)\n"
                    "  (use std/http/server as srv)\n"
                    "  (use ext/resilience/breaker as br)\n"
                    "  (use ext/http/client as hc)\n"
                    "  (fn main (params (ref args bytes)) (eff alloc io clock rng fs http net) (ret i64) (body\n"
                    f"    (let c0 (call hc::client_new \"{base_url}\"))\n"
                    "    (let c (call hc::client_with_retry c0 3 15 200 false))\n"
                    "    ; a) GET /json -> zstd compressed on wire, decoded transparently + security/CORS headers\n"
                    "    (let r1 (call hc::client_get_json c \"/json\"))\n"
                    "    (if (or (not (get r1 ok)) (ne (get r1 status) 200)) (then (ret 1)))\n"
                    "    (if (not (call cur::bytes_eq (call srv::header_value (get r1 headers) \"content-encoding\") \"zstd\")) (then (ret 2)))\n"
                    "    (if (not (call cur::bytes_eq (call srv::header_value (get r1 headers) \"access-control-allow-origin\") \"https://demo.test\")) (then (ret 3)))\n"
                    "    (if (not (call cur::bytes_eq (call srv::header_value (get r1 headers) \"x-frame-options\") \"DENY\")) (then (ret 4)))\n"
                    "    ; b) POST /echo with outbound GZIP request compression\n"
                    "    (let cg (call hc::client_with_request_compression c enc::ENC_GZIP))\n"
                    "    (let payload \"{\\\"zipped\\\":\\\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\\\"}\")\n"
                    "    (let r2 (call hc::client_post_json cg \"/echo\" payload))\n"
                    "    (if (or (not (get r2 ok)) (ne (get r2 status) 200) (not (call cur::bytes_eq (get r2 body) payload))) (then (ret 5)))\n"
                    "    ; c) Bearer auth: unauthenticated 401 -> authenticated 200\n"
                    "    (let r3 (call hc::client_get c \"/secret\"))\n"
                    "    (if (ne (get r3 status) 401) (then (ret 6)))\n"
                    "    (let ca (call hc::client_with_bearer c \"s3cr3t\"))\n"
                    "    (let r4 (call hc::client_get_json ca \"/secret\"))\n"
                    "    (if (or (not (get r4 ok)) (ne (get r4 status) 200)) (then (ret 7)))\n"
                    "    ; d) CORS preflight OPTIONS\n"
                    "    (let r5 (call hc::client_send c \"OPTIONS\" \"/secret\" \"\" \"\"))\n"
                    "    (if (ne (get r5 status) 204) (then (ret 8)))\n"
                    "    ; e) Retry-After + jitter recovery on /flaky (attempts == 2)\n"
                    "    (let r6 (call hc::client_get_json c \"/flaky\"))\n"
                    "    (if (or (not (get r6 ok)) (ne (get r6 status) 200) (ne (get r6 attempts) 2)) (then (ret 9)))\n"
                    "    ; f) CircuitBreaker: 2 failures trip OPEN -> 3rd fails fast (attempts == 0) -> cooldown -> recovers!\n"
                    "    (let c1 (call hc::client_with_retry c 1 10 50 false))\n"
                    "    (let cb (call br::breaker_new 2 100))\n"
                    "    (let d1 (call hc::client_send_with_breaker c1 cb \"GET\" \"/down\" \"\" \"\"))\n"
                    "    (if (ne (get d1 status) 503) (then (ret 10)))\n"
                    "    (let d2 (call hc::client_send_with_breaker c1 cb \"GET\" \"/down\" \"\" \"\"))\n"
                    "    (if (or (ne (get d2 status) 503) (ne (call br::breaker_state cb) br::STATE_OPEN)) (then (ret 11)))\n"
                    "    (let d3 (call hc::client_send_with_breaker c1 cb \"GET\" \"/down\" \"\" \"\"))\n"
                    "    (if (or (get d3 ok) (ne (get d3 attempts) 0)) (then (ret 12)))\n"
                    "    (do (call clk::sleep_ms 130))\n"
                    "    (let d4 (call hc::client_send_with_breaker c1 cb \"GET\" \"/down\" \"\" \"\"))\n"
                    "    (if (or (not (get d4 ok)) (ne (get d4 status) 200) (ne (call br::breaker_state cb) br::STATE_CLOSED)) (then (ret 13)))\n"
                    "    (do (host io.write_bytes \"EXT_HTTP_OK\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )
                cli_bin = ws / exe("ext_cli")
                run_cmd([self.terrane, "build", "plates/ext_cli", "--native", "--no-cache", "-o", str(cli_bin)], cwd=ws)
                res = run_cmd([str(cli_bin)], cwd=ws)
                assert res.stdout == b"EXT_HTTP_OK", f"unexpected ext_cli stdout: {res.stdout!r}"
            finally:
                sproc.terminate()
                try:
                    sproc.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    sproc.kill()
                    sproc.wait(timeout=5.0)

    def test_compile_time_html_views_and_rejections(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_views_") as td:
            ws = Path(td)
            pdir = ws / "plates" / "demo_ui"
            (pdir / ".trn").mkdir(parents=True)
            (pdir / "assets" / "icons").mkdir(parents=True)
            (pdir / "views").mkdir(parents=True)

            (pdir / "_plate.trn.v.md").write_text(
                "# demo_ui\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Assets\n- `/static/` <- `assets/`\n\n"
                "## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (pdir / "assets" / "app.css").write_text("body { color: #111; }\n", encoding="utf-8")
            (pdir / "assets" / "icons" / "logo.svg").write_text(
                '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8"/></svg>',
                encoding="utf-8",
            )
            (pdir / "assets" / "icons" / "bad.svg").write_text(
                "<svg><script>alert(1)</script></svg>",
                encoding="utf-8",
            )
            (pdir / "views" / "card.html").write_text(
                "<!-- @params title: bytes, link: bytes, count: int, active: bool, extra: raw -->\n"
                "<section>\n"
                '  <link rel="stylesheet" href="@asset(\'app.css\')">\n'
                '  <span class="state">@if (active)<span>on</span>@else<span>off</span>@endif</span>\n'
                "  <h1>@svg('icons/logo.svg'){{ title }} ({{ count }})</h1>\n"
                '  <a href="{{ link }}">Go</a>\n'
                "  <div>@raw(extra)</div>\n"
                "</section>\n",
                encoding="utf-8",
            )
            (pdir / "views" / "feed.xml").write_text(
                "<!-- @params title: bytes, link: bytes -->\n"
                '<?xml version="1.0" encoding="UTF-8"?>\n'
                '<rss version="2.0"><channel><title>{{ title }}</title>'
                "<link>{{ link }}</link><note><![CDATA[<raw & xml>]]></note></channel></rss>\n",
                encoding="utf-8",
            )
            (pdir / "views" / "note.txt").write_text(
                "@params who: bytes, n: int\nHello {{ who }} #{{ n }}\n",
                encoding="utf-8",
            )
            (pdir / "views" / "payload.json").write_text(
                '@params msg: bytes, count: int\n{"msg":"{{ msg }}","count":{{ count }}}\n',
                encoding="utf-8",
            )
            (pdir / "main.trn.v.md").write_text(
                "# demo_ui/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (pdir / ".trn" / "main.trn").write_text(
                "(module demo_ui/main\n"
                "  (use demo_ui/views/card as v_card)\n"
                "  (use demo_ui/views/feed as v_feed)\n"
                "  (use demo_ui/views/note as v_note)\n"
                "  (use demo_ui/views/payload as v_json)\n"
                "  (fn main (params) (eff alloc io) (ret i64) (body\n"
                '    (let ok (call v_card::render "A < B & C" "https://example.com/x?a=1&b=2" 42 true "<em>ok</em>"))\n'
                '    (let bad (call v_card::render "X" "javascript:alert(1)" -7 false ""))\n'
                '    (let xml (call v_feed::render "O\'Hare & <Sky>" "https://example.com/rss"))\n'
                '    (let txt (call v_note::render "A < B" 9))\n'
                '    (let js (call v_json::render "hi \\"there\\"\\nline2" 3))\n'
                "    (do (host io.write_bytes ok))\n"
                '    (do (host io.write_bytes "\\n---\\n"))\n'
                "    (do (host io.write_bytes bad))\n"
                '    (do (host io.write_bytes "\\n---\\n"))\n'
                "    (do (host io.write_bytes xml))\n"
                '    (do (host io.write_bytes "\\n---\\n"))\n'
                "    (do (host io.write_bytes txt))\n"
                '    (do (host io.write_bytes "\\n---\\n"))\n'
                "    (do (host io.write_bytes js))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            # 1. Verify Z3 proofs and build + run native binary
            run_cmd([self.terrane, "verify", "plates/demo_ui"], cwd=ws)
            bin_path = ws / exe("demo_ui")
            run_cmd([self.terrane, "build", "plates/demo_ui", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)
            out = run_cmd([str(bin_path)], cwd=ws).stdout.decode("utf-8")
            part_ok, part_bad, part_xml, part_txt, part_json = out.split("\n---\n", 4)
            assert '<span class="state"><span>on</span></span>' in part_ok, f"expected @if true branch: {part_ok!r}"
            assert re.search(r'href="/static/app\.[0-9a-f]{8}\.css"', part_ok), f"missing @asset URL: {part_ok!r}"
            assert '<svg viewBox="0 0 24 24">' in part_ok, f"missing @svg content: {part_ok!r}"
            assert "A &lt; B &amp; C (42)" in part_ok, f"missing escaped text + int: {part_ok!r}"
            assert 'href="https://example.com/x?a=1&amp;b=2"' in part_ok, f"bad safe href: {part_ok!r}"
            assert "<div><em>ok</em></div>" in part_ok, f"missing @raw HTML: {part_ok!r}"
            assert '<span class="state"><span>off</span></span>' in part_bad, f"expected @else branch: {part_bad!r}"
            assert "(-7)" in part_bad, f"expected negative int formatting: {part_bad!r}"
            assert 'href="#"' in part_bad and "javascript:" not in part_bad, f"unsafe URL not neutralized: {part_bad!r}"
            assert "<title>O&apos;Hare &amp; &lt;Sky&gt;</title>" in part_xml, f"bad XML escaping: {part_xml!r}"
            assert "<![CDATA[<raw & xml>]]>" in part_xml, f"missing CDATA: {part_xml!r}"
            assert part_txt.strip() == "Hello A < B #9", f"unexpected plain text output: {part_txt!r}"
            assert json.loads(part_json) == {"msg": 'hi "there"\nline2', "count": 3}, f"bad JSON template: {part_json!r}"

            # 2. Compile-time template rejection checks (all must fail before emitting any binary)
            bad_templates = [
                ("bad_view.html", "mismatched closing tag", "<!-- @params x: bytes -->\n<div><span>{{ x }}</div></span>\n"),
                ("bad_view.html", "unclosed HTML/XML tag", "<!-- @params x: bytes -->\n<div><p>{{ x }}</p>\n"),
                ("bad_view.html", "unknown template variable", "<!-- @params x: bytes -->\n<p>{{ typo }}</p>\n"),
                ("bad_view.html", "missing static asset", "<!-- @params x: bytes -->\n<link rel=\"stylesheet\" href=\"@asset('nope.css')\">\n"),
                ("bad_view.html", "disallowed <script", "<!-- @params x: bytes -->\n<div>@svg('icons/bad.svg')</div>\n"),
                ("bad_view.html", "unbalanced HTML tags", "<!-- @params ok: bool -->\n@if (ok)<div>@endif\n"),
                ("bad_view.xml", "mismatched closing tag", "<!-- @params x: bytes -->\n<Item>{{ x }}</item>\n"),
                ("bad_view.xml", "mismatched closing tag '</channel>'", "<!-- @params x: bytes -->\n<channel><link>{{ x }}</channel>\n"),
                ("bad_view.svg", "disallowed <script> tag", "<!-- @params x: bytes -->\n<svg><script>{{ x }}</script></svg>\n"),
                ("feed.html", "duplicate view namespace", "<!-- @params x: bytes -->\n<p>{{ x }}</p>\n"),
            ]
            for fname, expected_err, bad_src in bad_templates:
                bad_path = pdir / "views" / fname
                bad_path.write_text(bad_src, encoding="utf-8")
                try:
                    res = subprocess.run(
                        [self.terrane, "build", "plates/demo_ui", "--native", "--no-cache", "-o", str(bin_path)],
                        cwd=ws,
                        capture_output=True,
                    )
                    combined = (res.stdout + res.stderr).decode("utf-8", errors="replace")
                    assert res.returncode != 0, f"expected compile failure for {fname} ({expected_err!r}), got rc=0"
                    assert expected_err in combined, f"expected {expected_err!r} in diagnostics, got: {combined!r}"
                finally:
                    bad_path.unlink(missing_ok=True)

    def test_wasm_library_imports(self) -> None:
        """Verify ## Wasm polyglot library imports: AOT Rust fst+Snowball+BM25 search engine, BLAKE3 pins, & capability ceilings."""
        import re
        import urllib.request

        # 1. Verify examples/polyglot specs (pure Only: alloc Rust search_engine.wasm + full CLI/Pave main)
        run_cmd([self.terrane, "verify", "examples/polyglot/engine.trn.v.md"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "examples/polyglot/main.trn.v.md"], cwd=self.repo_root)
        t_out = run_cmd([self.terrane, "test", "examples/polyglot"], cwd=self.repo_root).stdout.decode("utf-8")
        assert "native_tests=1" in t_out and "1/1 test suite(s) passed" in t_out, f"unexpected polyglot test output: {t_out!r}"

        with tempfile.TemporaryDirectory() as tmp:
            td = Path(tmp)
            # 2. Build examples/polyglot to a standalone native binary and exercise CLI + real docs/ indexing + Pave web server
            pg_bin = td / exe("polyglot")
            run_cmd([self.terrane, "build", "examples/polyglot", "--native", "--no-cache", "-o", str(pg_bin)], cwd=self.repo_root)
            out_stem = run_cmd([str(pg_bin), "stem", "compiling"], cwd=self.repo_root).stdout.decode("utf-8").strip()
            assert out_stem == "compil", f"unexpected Snowball stem output: {out_stem!r}"

            out_search = run_cmd(
                [str(pg_bin), "search", "--dir", "docs", "--json", "formal verification proofs"],
                cwd=self.repo_root,
            ).stdout.decode("utf-8").strip()
            hits = json.loads(out_search)
            assert len(hits) >= 2 and hits[0]["score"] > 0 and hits[0]["title"].endswith(".md"), f"unexpected BM25 hits: {hits!r}"

            out_sug = run_cmd(
                [str(pg_bin), "suggest", "--dir", "docs", "webassemby"],
                cwd=self.repo_root,
            ).stdout.decode("utf-8").strip()
            assert "webassembly" in json.loads(out_sug), f"expected fuzzy FST suggestion 'webassembly', got: {out_sug!r}"

            # Exercise live Pave search server over docs/
            sproc = subprocess.Popen(
                [str(pg_bin), "serve", "--dir", "docs", "--host", "127.0.0.1", "--port", "0"],
                cwd=self.repo_root,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                assert sproc.stdout is not None
                banner = sproc.stdout.readline().strip()
                m = re.search(r"POLYGLOT_SEARCH_READY http://127\.0\.0\.1:(\d+)", banner)
                assert m, f"unexpected polyglot serve banner: {banner!r}"
                port = int(m.group(1))
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/?q=verification", timeout=5) as r:
                    html = r.read().decode("utf-8")
                    assert r.status == 200 and "Terrane Polyglot Search" in html and "BM25" in html
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/search?q=proving+memory", timeout=5) as r:
                    api_hits = json.loads(r.read().decode("utf-8"))
                    assert len(api_hits) >= 1 and api_hits[0]["score"] > 0
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/suggest?q=verificaton", timeout=5) as r:
                    api_sug = json.loads(r.read().decode("utf-8"))
                    assert "verification" in api_sug
            finally:
                sproc.terminate()
                sproc.wait(timeout=5)

            # 3. Cross-compile examples/polyglot to all 4 native targets and check executable headers
            for tgt_name, hdr_ok in [
                ("linux-x86_64", lambda b: b[:4] == b"\x7fELF" and b[18] == 62 and b[19] == 0),
                ("linux-arm64", lambda b: b[:4] == b"\x7fELF" and b[18] == 183 and b[19] == 0),
                ("macos-arm64", lambda b: b[:4] == b"\xcf\xfa\xed\xfe" and b[4:8] == b"\x0c\x00\x00\x01"),
                ("windows-x86_64", lambda b: b[:2] == b"MZ"),
            ]:
                x_out = td / f"polyglot_{tgt_name}.bin"
                run_cmd([self.terrane, "build", "examples/polyglot", "--native", "--target", tgt_name, "-o", str(x_out)], cwd=self.repo_root)
                xb = x_out.read_bytes()
                assert len(xb) > 4096 and hdr_ok(xb), f"bad header for polyglot --target {tgt_name}: {xb[:20]!r}"

            # 4. Fail-closed BLAKE3 pin mismatch rejection
            bad_pin_ws = td / "bad_pin"
            pdir = bad_pin_ws / "plates" / "badpin"
            (pdir / "wasm").mkdir(parents=True)
            (pdir / ".trn").mkdir(parents=True)
            shutil.copy2(self.repo_root / "examples/polyglot/wasm/search_engine.wasm", pdir / "wasm/search_engine.wasm")
            (pdir / "_plate.trn.v.md").write_text(
                "# badpin\n\n## Permissions\n- Only: `alloc`\n\n## Wasm\n"
                f"- `se` <- `wasm/search_engine.wasm` (blake3: `{'0' * 64}`)\n\n## Entrypoint\n- `main`\n",
                encoding="utf-8",
            )
            (pdir / "main.trn.v.md").write_text(
                "# badpin/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (pdir / ".trn/main.trn").write_text(
                "(module badpin/main (use badpin/wasm/se as se) (fn main (params) (eff alloc) (ret i64) (body (let rt (call se::open \"\" false)) (ret (call se::doc_count rt)))))\n",
                encoding="utf-8",
            )
            r_pin = run_cmd([self.terrane, "build", "plates/badpin", "--native", "-o", str(td / "noop")], cwd=bad_pin_ws, expect_ok=False)
            assert r_pin.returncode != 0 and b"blake3 hash mismatch" in (r_pin.stdout + r_pin.stderr), (
                f"expected blake3 mismatch failure, got: {r_pin.stdout + r_pin.stderr!r}"
            )

            # 5. Fail-closed capability ceiling rejection (alloc-only Plate cannot import WASI sqlite3.wasm)
            cap_ws = td / "bad_cap"
            cdir = cap_ws / "plates" / "badcap"
            (cdir / "wasm").mkdir(parents=True)
            (cdir / ".trn").mkdir(parents=True)
            shutil.copy2(self.repo_root / "plates/ext/sqlite/wasm/sqlite3.wasm", cdir / "wasm/sqlite3.wasm")
            (cdir / "_plate.trn.v.md").write_text(
                "# badcap\n\n## Permissions\n- Only: `alloc`\n\n## Wasm\n"
                "- `sq` <- `wasm/sqlite3.wasm`\n\n## Entrypoint\n- `main`\n",
                encoding="utf-8",
            )
            (cdir / "main.trn.v.md").write_text(
                "# badcap/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (cdir / ".trn/main.trn").write_text(
                "(module badcap/main (use badcap/wasm/sq as sq) (fn main (params) (eff alloc) (ret i64) (body (let rt (call sq::open \"\" false)) (ret 0))))\n",
                encoding="utf-8",
            )
            r_cap = run_cmd([self.terrane, "build", "plates/badcap", "--native", "-o", str(td / "noop2")], cwd=cap_ws, expect_ok=False)
            assert r_cap.returncode != 0 and b"capability" in (r_cap.stdout + r_cap.stderr).lower(), (
                f"expected capability ceiling failure, got: {r_cap.stdout + r_cap.stderr!r}"
            )

    def test_ext_sqlite_and_pave_notes_app(self) -> None:
        """Verify ext/sqlite (streaming AOT SQLite 3.55.0) and examples/notes (Pave + SQLite web app)."""
        # 1. Verify ext/sqlite and examples/notes Z3 contracts & templates
        run_cmd([self.terrane, "verify", "plates/ext/sqlite/db.trn.v.md"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "examples/notes"], cwd=self.repo_root)

        with tempfile.TemporaryDirectory() as tmp:
            td = Path(tmp)
            notes_bin = td / exe("notes")
            run_cmd([self.terrane, "build", "examples/notes", "--native", "--no-cache", "-o", str(notes_bin)], cwd=self.repo_root)

            # 2. Cross-compile examples/notes (with streaming SQLite 3.55.0) to all 4 native targets
            for tgt_name, hdr_ok in [
                ("linux-x86_64", lambda b: b[:4] == b"\x7fELF" and b[18] == 62 and b[19] == 0),
                ("linux-arm64", lambda b: b[:4] == b"\x7fELF" and b[18] == 183 and b[19] == 0),
                ("macos-arm64", lambda b: b[:4] == b"\xcf\xfa\xed\xfe" and b[4:8] == b"\x0c\x00\x00\x01"),
                ("windows-x86_64", lambda b: b[:2] == b"MZ"),
            ]:
                x_out = td / f"notes_{tgt_name}.bin"
                run_cmd([self.terrane, "build", "examples/notes", "--native", "--target", tgt_name, "-o", str(x_out)], cwd=self.repo_root)
                xb = x_out.read_bytes()
                assert len(xb) > 1000000 and hdr_ok(xb), f"bad header for notes --target {tgt_name}: {xb[:20]!r}"

            # 3. Deterministic --selftest verifying file-backed SQLite persistence across handles
            st_dir = td / "selftest_db"
            st_out = run_cmd([str(notes_bin), "--selftest", str(st_dir)], cwd=td).stdout.decode("utf-8")
            assert "selftest ok: id1=1 id2=2 cnt=2 reopened=2 after_del=1" in st_out, f"unexpected selftest: {st_out!r}"
            assert (st_dir / "notes.db").exists() and (st_dir / "notes.db").stat().st_size >= 4096

            # 4. Live HTTP/1.1 Pave + SQLite server test across a restart (proves file persistence!)
            live_dir = td / "live_db"
            live_dir.mkdir()

            def start_notes_server():
                proc = subprocess.Popen(
                    [str(notes_bin), "--port", "0", "--db-dir", str(live_dir)],
                    cwd=td,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                assert proc.stdout is not None
                line = proc.stdout.readline().decode("utf-8", errors="replace")
                m = re.search(r"http://127\.0\.0\.1:(\d+)", line)
                assert m, f"failed to read bound port from notes server banner: {line!r}"
                return proc, int(m.group(1))

            def http_req(port: int, method: str, path: str, headers: dict[str, str] | None = None, body: bytes = b""):
                conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
                try:
                    conn.request(method, path, body=body, headers=headers or {})
                    resp = conn.getresponse()
                    return resp.status, {k.lower(): v for k, v in resp.getheaders()}, resp.read()
                finally:
                    conn.close()

            proc1, port1 = start_notes_server()
            try:
                st, _, hb = http_req(port1, "GET", "/health")
                assert st == 200 and json.loads(hb) == {"ok": True, "engine": "sqlite-3.55"}

                st, _, page_b = http_req(port1, "GET", "/")
                page = page_b.decode("utf-8")
                assert st == 200 and "<!doctype html>" in page.lower() and "Terrane Notes" in page
                css_m = re.search(r'href="(/static/app\.[0-9a-f]{8}\.css)"', page)
                assert css_m, f"missing fingerprinted CSS link in page: {page[:400]!r}"
                st_css, hdr_css, css_b = http_req(port1, "GET", css_m.group(1))
                assert st_css == 200 and b"--accent" in css_b and "immutable" in hdr_css.get("cache-control", "")

                # Create note via Pave HATEOAS POST -> receives partial with auto-escaped HTML
                form = b"title=Buy+Milk&body=2%25+%3Cb%3Eorganic%3C%2Fb%3E&tag=errands"
                st, _, part_b = http_req(
                    port1, "POST", "/notes",
                    headers={"Pave-Request": "true", "Content-Type": "application/x-www-form-urlencoded"},
                    body=form,
                )
                part = part_b.decode("utf-8")
                assert st == 200 and "<!doctype html>" not in part.lower()
                assert "Buy Milk" in part and "&lt;b&gt;organic&lt;/b&gt;" in part and "<b>organic</b>" not in part

                # Search via Pave HATEOAS GET
                st, _, q_b = http_req(port1, "GET", "/notes?q=Milk", headers={"Pave-Request": "true"})
                assert st == 200 and b"Buy Milk" in q_b

                # JSON API + pin toggle
                st, _, api_b = http_req(port1, "GET", "/api/notes")
                rows = json.loads(api_b)
                assert st == 200 and len(rows) == 1 and rows[0]["title"] == "Buy Milk" and rows[0]["pinned"] == 0
                nid = rows[0]["id"]
                st, _, pin_b = http_req(port1, "POST", f"/notes/{nid}/pin", headers={"Pave-Request": "true"})
                assert st == 200 and b"Pinned" in pin_b
            finally:
                proc1.terminate()
                try:
                    proc1.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc1.kill()

            # Restart server pointing at the same SQLite directory and verify persistence + delete
            proc2, port2 = start_notes_server()
            try:
                st, _, api2_b = http_req(port2, "GET", "/api/notes")
                rows2 = json.loads(api2_b)
                assert st == 200 and len(rows2) == 1 and rows2[0]["title"] == "Buy Milk" and rows2[0]["pinned"] == 1
                st, _, del_b = http_req(port2, "POST", f"/notes/{rows2[0]['id']}/delete", headers={"Pave-Request": "true"})
                assert st == 200 and b"Showing 0 note(s)" in del_b
            finally:
                proc2.terminate()
                try:
                    proc2.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    proc2.kill()

    def test_multicore_http_and_techempower_suite(self) -> None:
        """Suite #36: Multi-core SO_REUSEPORT + poll() HTTP/1.1 pipelining, all 6 TechEmpower endpoints, SIGTERM shutdown, and 4-target cross-compilation."""
        import signal
        import urllib.request

        # 1. Lint & Z3 verify examples/tfb_bench
        run_cmd(
            [self.terrane, "lint", "examples/tfb_bench", "--profile", "wasm"],
            cwd=self.repo_root,
        )
        ver = run_cmd(
            [self.terrane, "verify", "examples/tfb_bench/db.trn.v.md"],
            cwd=self.repo_root,
        )
        assert b"verify ok" in ver.stdout, ver.stdout

        with tempfile.TemporaryDirectory(prefix="terrane-tfb-e2e-") as td:
            td_path = Path(td)
            tfb_bin = td_path / exe("tfb_bench")
            run_cmd(
                [self.terrane, "build", "examples/tfb_bench", "--native", "-o", str(tfb_bin)],
                cwd=self.repo_root,
            )
            assert tfb_bin.exists() and tfb_bin.stat().st_size > 100000

            # 2. Cross-compilation check across all 4 native targets (ELF x64/arm64, Mach-O arm64, PE64 x64)
            target_checks = [
                ("linux-x86_64", td_path / "tfb_x64_linux", lambda b: b[:4] == b"\x7fELF" and b[18] == 62 and b[19] == 0),
                ("linux-arm64", td_path / "tfb_a64_linux", lambda b: b[:4] == b"\x7fELF" and b[18] == 183 and b[19] == 0),
                ("macos-arm64", td_path / "tfb_a64_macos", lambda b: b[:4] == b"\xcf\xfa\xed\xfe" and b[4:8] == b"\x0c\x00\x00\x01"),
                ("windows-x86_64", td_path / "tfb_x64_win.exe", lambda b: b[:2] == b"MZ"),
            ]
            for tgt, out_p, hdr_ok in target_checks:
                run_cmd(
                    [self.terrane, "build", "examples/tfb_bench", "--native", "--target", tgt, "-o", str(out_p)],
                    cwd=self.repo_root,
                )
                xb = out_p.read_bytes()
                assert len(xb) > 1000000 and hdr_ok(xb), f"{tgt}: unexpected header {xb[:20]!r}"

            # 3. Start multi-core SO_REUSEPORT + poll() server and validate all 6 TFB endpoints + headers
            srv = subprocess.Popen(
                [str(tfb_bin), "--host", "127.0.0.1", "--port", "0", "--threads", "4", "--max-conns", "32"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                assert srv.stdout is not None
                banner = srv.stdout.readline().strip()
                assert banner.startswith("TFB_READY http://127.0.0.1:"), f"unexpected banner: {banner!r}"
                port = int(banner.split(":")[2].split()[0])
                base = f"http://127.0.0.1:{port}"

                with urllib.request.urlopen(base + "/health", timeout=5) as r:
                    assert r.status == 200
                    assert r.headers.get("Server") == "Terrane"
                    assert (r.headers.get("Date") or "").endswith(" GMT")
                    h_obj = json.loads(r.read().decode("utf-8"))
                    assert h_obj["ok"] is True and h_obj["workers"] == 4

                with urllib.request.urlopen(base + "/plaintext", timeout=5) as r:
                    assert r.status == 200 and r.headers.get("Content-Type") == "text/plain"
                    assert r.read() == b"Hello, World!"

                with urllib.request.urlopen(base + "/json", timeout=5) as r:
                    assert r.status == 200 and r.headers.get("Content-Type") == "application/json"
                    assert json.loads(r.read().decode("utf-8")) == {"message": "Hello, World!"}

                with urllib.request.urlopen(base + "/db", timeout=5) as r:
                    obj = json.loads(r.read().decode("utf-8"))
                    assert 1 <= obj["id"] <= 10000 and 1 <= obj["randomNumber"] <= 10000

                for q_arg, expect_n in [("20", 20), ("0", 1), ("foo", 1), ("999", 500)]:
                    with urllib.request.urlopen(f"{base}/queries?queries={q_arg}", timeout=5) as r:
                        arr = json.loads(r.read().decode("utf-8"))
                        assert len(arr) == expect_n, (q_arg, len(arr))

                with urllib.request.urlopen(base + "/fortunes", timeout=5) as r:
                    assert r.status == 200 and "text/html" in (r.headers.get("Content-Type") or "")
                    html = r.read().decode("utf-8")
                    assert "&lt;script&gt;alert(&quot;" in html and "<script>" not in html
                    assert "フレームワークのベンチマーク" in html
                    assert "Additional fortune added at request time." in html
                    assert html.index("Additional fortune") < html.index("Computers make") < html.index("フレームワーク")

                with urllib.request.urlopen(base + "/updates?queries=10", timeout=5) as r:
                    arr = json.loads(r.read().decode("utf-8"))
                    assert len(arr) == 10

                # 4. Exercise built-in multi-threaded HTTP/1.1 keep-alive & 16-deep pipelining loadgen
                for path, pipe in [("/plaintext", 16), ("/json", 1), ("/db", 1), ("/fortunes", 1), ("/updates?queries=5", 1)]:
                    br = subprocess.run(
                        [
                            str(tfb_bin), "--bench",
                            "--host", "127.0.0.1", "--port", str(port),
                            "--path", path,
                            "--threads", "2", "--conns", "16",
                            "--pipeline", str(pipe), "--duration", "250",
                        ],
                        capture_output=True,
                        text=True,
                        timeout=20,
                    )
                    assert br.returncode == 0, f"bench {path} failed: rc={br.returncode} out={br.stdout!r} err={br.stderr!r}"
                    stat = json.loads(br.stdout.strip())
                    assert stat["requests"] > 0 and stat["errors"] == 0, stat

                # 5. Graceful SIGTERM shutdown -> exit 0 on POSIX
                if os.name != "nt":
                    srv.send_signal(signal.SIGTERM)
                    rc = srv.wait(timeout=5)
                    assert rc == 0, f"expected graceful SIGTERM exit 0, got {rc}"
                else:
                    srv.terminate()
                    srv.wait(timeout=5)
            finally:
                if srv.poll() is None:
                    srv.kill()
                    srv.wait()

    def test_std_proc_piped_subprocesses_and_z3_pipes(self) -> None:
        exe_ext = ".exe" if os.name == "nt" else ""
        with tempfile.TemporaryDirectory(prefix="terrane_proc_") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")

            # 1. Build a standalone Terrane child helper supporting --echo <tag>, --stream, and --sleep.
            child_dir = ws / "plates" / "proc_child"
            (child_dir / ".trn").mkdir(parents=True)
            (child_dir / "_plate.trn.v.md").write_text(
                "# proc_child\n\n## Permissions\n- Only: `alloc, io, clock`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (child_dir / "main.trn.v.md").write_text(
                "# proc_child/main\n\n## Permissions\n- Only: `alloc, io, clock`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (child_dir / ".trn" / "main.trn").write_text(
                "(module proc_child/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (fn main\n"
                "    (params)\n"
                "    (eff alloc io clock)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let argv (host io.args))\n"
                "      (let n (len argv))\n"
                "      (if (and (ge n 7) (call cur::slices_eq argv 0 7 \"--sleep\" 0 7))\n"
                "        (then\n"
                "          (let_mut i 0)\n"
                "          (while (inv (and (ge i 0) (le i 200))) (decreases (sub 200 i)) (lt i 200)\n"
                "            (do (host clock.sleep_ms 50))\n"
                "            (set i (add i 1)))\n"
                "          (ret 0)))\n"
                "      (if (and (ge n 8) (call cur::slices_eq argv 0 8 \"--stream\" 0 8))\n"
                "        (then\n"
                "          (let inp (host io.read_stdin))\n"
                "          (do (host io.write_bytes \"LEN:\"))\n"
                "          (do (host io.write_i64 (len inp)))\n"
                "          (do (host io.write_err \"STREAM_ERR\"))\n"
                "          (ret 0)))\n"
                "      (if (and (ge n 8) (call cur::slices_eq argv 0 6 \"--echo\" 0 6))\n"
                "        (then\n"
                "          (let tag (subslice_bytes argv 7 (sub n 7)))\n"
                "          (let inp (host io.read_stdin))\n"
                "          (do (host io.write_bytes \"OUT:\"))\n"
                "          (do (host io.write_bytes tag))\n"
                "          (do (host io.write_bytes \":\"))\n"
                "          (do (host io.write_bytes inp))\n"
                "          (do (host io.write_err \"ERR:\"))\n"
                "          (do (host io.write_err tag))\n"
                "          (do (host io.write_err \"\\n\"))\n"
                "          (ret 42)))\n"
                "      (ret 1))))\n",
                encoding="utf-8",
            )
            child_bin = ws / f"proc_child{exe_ext}"
            run_cmd([self.terrane, "build", "plates/proc_child", "--native", "--no-cache", "-o", str(child_bin)], cwd=ws)

            # 2. Build a parent plate with ONLY `alloc, io, proc` (NO `fs`!) exercising run_capture,
            #    streaming spawn_piped/write_stdin/close_stdin/read_stdout_chunk/read_stderr_chunk/wait, and kill.
            parent_dir = ws / "plates" / "proc_parent"
            (parent_dir / ".trn").mkdir(parents=True)
            (parent_dir / "_plate.trn.v.md").write_text(
                "# proc_parent\n\n## Permissions\n- Only: `alloc, io, proc`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (parent_dir / "main.trn.v.md").write_text(
                "# proc_parent/main\n\n## Permissions\n- Only: `alloc, io, proc`\n\n"
                "## Dependencies\n- `std` (allow: `alloc, proc`)\n\n"
                "## Limits\n- Overflow: checked\n\n## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (parent_dir / ".trn" / "main.trn").write_text(
                "(module proc_parent/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/proc/cmd as cmd)\n"
                "  (fn main\n"
                "    (params)\n"
                "    (eff alloc io proc)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let child (host io.args))\n"
                "      (if (eq (len child) 0) (then (ret 10)))\n"
                "      ; Test A: run_capture with 12 KB stdin, separate stdout/stderr, and exit code 42\n"
                "      (let payload (alloc_bytes 12000))\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i 12000))) (decreases (sub 12000 i)) (lt i 12000)\n"
                "        (store_u8 payload i (add 65 (rem i 26)))\n"
                "        (set i (add i 1)))\n"
                "      (let out (call cmd::run_capture child (call cmd::argv_join2 \"--echo\" \"hello\") payload))\n"
                "      (if (not (get out ok)) (then (ret 11)))\n"
                "      (if (ne (get out exit_code) 42) (then (ret 12)))\n"
                "      (let so (get out stdout))\n"
                "      (if (ne (len so) 12010) (then (ret 13)))\n"
                "      (if (not (call cur::slices_eq so 0 10 \"OUT:hello:\" 0 10)) (then (ret 14)))\n"
                "      (if (ne (load_u8 so 10) 65) (then (ret 15)))\n"
                "      (if (ne (load_u8 so 12009) (add 65 (rem 11999 26))) (then (ret 16)))\n"
                "      (if (not (call cur::bytes_eq (get out stderr) \"ERR:hello\\n\")) (then (ret 17)))\n"
                "      ; Test B: streaming spawn_piped + multi-chunk write_stdin + close_stdin + chunked reads\n"
                "      (let c (call cmd::spawn_piped child \"--stream\"))\n"
                "      (if (not (get c ok)) (then (ret 20)))\n"
                "      (if (ne (call cmd::write_stdin c \"aaaa\") 4) (then (ret 21)))\n"
                "      (if (ne (call cmd::write_stdin c \"bbbb\") 4) (then (ret 22)))\n"
                "      (if (not (call cmd::write_stdin_all c \"cccc\")) (then (ret 23)))\n"
                "      (do (call cmd::close_stdin c))\n"
                "      (let s_out (call cmd::read_all_pipe (get c stdout_fd) 4096))\n"
                "      (let s_err (call cmd::read_all_pipe (get c stderr_fd) 4096))\n"
                "      (let s_rc (call cmd::wait c))\n"
                "      (if (ne s_rc 0) (then (ret 24)))\n"
                "      (if (not (call cur::bytes_eq s_out \"LEN:12\")) (then (ret 25)))\n"
                "      (if (not (call cur::bytes_eq s_err \"STREAM_ERR\")) (then (ret 26)))\n"
                "      ; Test C: spawn_piped + kill + wait terminates sleeping child promptly\n"
                "      (let slp (call cmd::spawn_piped child \"--sleep\"))\n"
                "      (if (not (get slp ok)) (then (ret 30)))\n"
                "      (if (not (call cmd::kill slp)) (then (ret 31)))\n"
                "      (let k_rc (call cmd::wait slp))\n"
                "      (if (eq k_rc 0) (then (ret 32)))\n"
                "      (do (host io.write_bytes \"PROC_OK\\n\"))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )
            parent_bin = ws / f"proc_parent{exe_ext}"
            run_cmd([self.terrane, "build", "plates/proc_parent", "--native", "--no-cache", "-o", str(parent_bin)], cwd=ws)

            t0 = time.monotonic()
            pr = run_cmd([str(parent_bin), str(child_bin)], cwd=ws)
            elapsed = time.monotonic() - t0
            assert pr.stdout.strip() == b"PROC_OK", f"unexpected output: {pr.stdout!r} err={pr.stderr!r}"
            assert elapsed < 5.0, f"kill+wait took too long: {elapsed:.2f}s"

            # 3. Verify all 4 native cross-compilation targets + Windows PE64 IAT relocation alignment.
            for triple, magic in [
                ("x86_64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-apple-darwin", b"\xcf\xfa\xed\xfe"),
                ("x86_64-pc-windows-msvc", b"MZ"),
            ]:
                out_p = ws / f"parent_{triple.replace('-', '_')}.bin"
                run_cmd(
                    [self.terrane, "build", "plates/proc_parent", "--native", "--no-cache", "--target", triple, "-o", str(out_p)],
                    cwd=ws,
                )
                raw = out_p.read_bytes()
                assert raw[:len(magic)] == magic, f"bad magic for {triple}"
                if triple == "x86_64-pc-windows-msvc":
                    pe_off = struct.unpack_from("<I", raw, 0x3C)[0]
                    n_secs = struct.unpack_from("<H", raw, pe_off + 6)[0]
                    opt_sz = struct.unpack_from("<H", raw, pe_off + 20)[0]
                    sec_off = pe_off + 24 + opt_sz
                    secs = {}
                    for si in range(n_secs):
                        sh = sec_off + si * 40
                        sname = raw[sh : sh + 8].rstrip(b"\x00")
                        vsize, vaddr, rsz, roff = struct.unpack_from("<IIII", raw, sh + 8)
                        secs[sname] = (vsize, vaddr, rsz, roff)
                    assert b".text" in secs and b".idata" in secs
                    t_vsz, t_va, t_rsz, t_roff = secs[b".text"]
                    i_vsz, i_va, _, _ = secs[b".idata"]
                    iat_hits = 0
                    text_end = t_roff + min(t_vsz, t_rsz)
                    pos = t_roff
                    while pos + 6 <= text_end:
                        if raw[pos] == 0xFF and raw[pos + 1] == 0x15:
                            disp = struct.unpack_from("<i", raw, pos + 2)[0]
                            target_rva = t_va + (pos - t_roff) + 6 + disp
                            if i_va <= target_rva < i_va + i_vsz:
                                off_in_iat = target_rva - (i_va + 656)
                                assert off_in_iat >= 0 and off_in_iat % 8 == 0 and off_in_iat < 64 * 8, (
                                    f"misaligned PE64 IAT call at text+{pos - t_roff}: target_rva=0x{target_rva:x}, i_va=0x{i_va:x}"
                                )
                                iat_hits += 1
                        pos += 1
                    assert iat_hits >= 6, f"expected >= 6 Win32 IAT calls in proc_parent, found {iat_hits}"

            # 4. Negative capability attenuation: `Only: alloc, fs` (no `proc`) cannot call std/proc/cmd or raw proc.* ops.
            neg_dir = ws / "plates" / "deny_proc"
            (neg_dir / ".trn").mkdir(parents=True)
            (neg_dir / "_plate.trn.v.md").write_text(
                "# deny_proc\n\n## Permissions\n- Only: `alloc, fs`\n",
                encoding="utf-8",
            )
            (neg_dir / "bad_std.trn.v.md").write_text(
                "# deny_proc/bad_std\n\n## Permissions\n- Only: `alloc, fs`\n\n"
                "## Dependencies\n- `std` (allow: `alloc, fs`)\n\n"
                "## Behavior\n\n### `nope() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (neg_dir / ".trn" / "bad_std.trn").write_text(
                "(module deny_proc/bad_std\n"
                "  (fn nope (params) (eff alloc fs) (ret i64)\n"
                "    (body (ret (call std/proc/cmd::spawn_inherit \"/bin/true\" \"\")))))\n",
                encoding="utf-8",
            )
            r_neg1 = run_cmd([self.terrane, "verify", "plates/deny_proc/bad_std.trn.v.md"], cwd=ws, expect_ok=False)
            assert r_neg1.returncode != 0 and b"std/proc" in (r_neg1.stdout + r_neg1.stderr), (
                f"expected std/proc attenuation rejection, got: {r_neg1.stdout!r} {r_neg1.stderr!r}"
            )

            (neg_dir / "bad_raw.trn.v.md").write_text(
                "# deny_proc/bad_raw\n\n## Permissions\n- Only: `alloc, fs`\n\n"
                "## Behavior\n\n### `nope() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (neg_dir / ".trn" / "bad_raw.trn").write_text(
                "(module deny_proc/bad_raw\n"
                "  (fn nope (params) (eff alloc fs proc) (ret i64)\n"
                "    (body (ret (host proc.spawn \"/bin/true\" \"\")))))\n",
                encoding="utf-8",
            )
            r_neg2 = run_cmd([self.terrane, "verify", "plates/deny_proc/bad_raw.trn.v.md"], cwd=ws, expect_ok=False)
            assert r_neg2.returncode != 0 and b"capability ceiling violated" in (r_neg2.stdout + r_neg2.stderr), (
                f"expected capability ceiling rejection, got: {r_neg2.stdout!r} {r_neg2.stderr!r}"
            )

    def test_clock_now_ns_and_ext_otel_stack(self) -> None:
        import gzip
        import http.server
        import threading

        captured: dict[str, list[dict]] = {"traces": [], "metrics": [], "logs": [], "upstream": []}
        lock = threading.Lock()

        class OtlpCollectorHandler(http.server.BaseHTTPRequestHandler):
            def log_message(self, format: str, *args) -> None:
                pass

            def do_GET(self) -> None:
                if self.path == "/upstream":
                    with lock:
                        captured["upstream"].append({"traceparent": self.headers.get("traceparent", "")})
                    body = b'{"upstream":"ok"}'
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                else:
                    self.send_response(404)
                    self.end_headers()

            def do_POST(self) -> None:
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length)
                ce = (self.headers.get("Content-Encoding") or "").lower()
                if ce == "gzip":
                    raw = gzip.decompress(raw)
                payload = json.loads(raw.decode("utf-8"))
                rec = {
                    "content_type": self.headers.get("Content-Type", ""),
                    "content_encoding": ce,
                    "token": self.headers.get("X-Otel-Token", ""),
                    "body": payload,
                }
                with lock:
                    if self.path == "/v1/traces":
                        captured["traces"].append(rec)
                    elif self.path == "/v1/metrics":
                        captured["metrics"].append(rec)
                    elif self.path == "/v1/logs":
                        captured["logs"].append(rec)
                resp = b"{}"
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(resp)))
                self.end_headers()
                self.wfile.write(resp)

        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), OtlpCollectorHandler)
        port = srv.server_address[1]
        t_srv = threading.Thread(target=srv.serve_forever, daemon=True)
        t_srv.start()

        try:
            with tempfile.TemporaryDirectory(prefix="trn_otel_") as td:
                ws = Path(td)
                shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
                shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")

                demo_dir = ws / "plates" / "otel_demo"
                (demo_dir / ".trn").mkdir(parents=True)
                (demo_dir / "_plate.trn.v.md").write_text(
                    "# otel_demo\n\n## Permissions\n- Only: `alloc, async, clock, rng, fs, http, io, net`\n",
                    encoding="utf-8",
                )
                (demo_dir / "main.trn.v.md").write_text(
                    "# otel_demo/main\n\n## Permissions\n- Only: `alloc, async, clock, rng, fs, http, io, net`\n\n"
                    "## Dependencies\n- `std` (allow: `alloc, async, clock, rng, fs, http, io, net`)\n"
                    "- `ext` (allow: `alloc, async, clock, rng, fs, http, io, net`)\n\n"
                    "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 4 MB\n- Fuel: <= 4,000,000\n- Overflow: checked\n\n"
                    "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (demo_dir / ".trn" / "main.trn").write_text(
                    "(module otel_demo/main\n"
                    "  (use std/core/cursor as cur)\n"
                    "  (use std/alloc/str_buf as sb)\n"
                    "  (use std/time/clock as clk)\n"
                    "  (use std/http/server as hs)\n"
                    "  (use ext/bench/runner as br)\n"
                    "  (use ext/http/client as hc)\n"
                    "  (use ext/otel/context as tc)\n"
                    "  (use ext/otel/span as sp)\n"
                    "  (use ext/otel/log as lg)\n"
                    "  (use ext/otel/metrics as met)\n"
                    "  (use ext/otel/otlp as otlp)\n"
                    "  (use ext/otel/export as oexp)\n"
                    "  (use ext/otel/http as ohttp)\n"
                    "  (fn main (params (ref args bytes)) (eff alloc async clock rng fs http io net) (ret i64) (body\n"
                    "    ; 1. Verify clock.now_ns real epoch precision & monotonicity + ext/bench/runner nanosecond timing\n"
                    "    (let t0 (call clk::now_ns))\n"
                    "    (let t1 (call clk::now_ns))\n"
                    "    (if (lt t0 1700000000000000000) (then (ret 10)))\n"
                    "    (if (lt t1 t0) (then (ret 11)))\n"
                    "    (let bt (call br::timer_start \"ns_probe\"))\n"
                    "    (let brep (call br::timer_finish bt 1))\n"
                    "    (if (lt (get brep elapsed_ns) 0) (then (ret 12)))\n"
                    "    ; 2. Read OTEL_* env config\n"
                    "    (let cfg (call oexp::config_from_env \"fallback-svc\"))\n"
                    "    (let batch (call sp::span_batch_new (get cfg service_name) 32))\n"
                    "    (let req_cnt (call met::counter_new \"http_requests_total\" \"Total HTTP requests\"))\n"
                    "    (let active_g (call met::gauge_new \"http_active_requests\" \"Active HTTP requests\"))\n"
                    "    (let dur_h (call met::hist_default_ms \"http_req_ms\" \"Request latency ms\"))\n"
                    "    (do (call met::gauge_set active_g 1))\n"
                    "    ; 3. Trace an inbound Pave HATEOAS HTTP request -> DB span -> outbound HTTP client span\n"
                    "    (let in_hdrs \"traceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01\\nPave-Request: true\\nPave-Target: #notes\\n\")\n"
                    "    (let s_req (call ohttp::begin_http_request in_hdrs \"GET\" \"/notes\"))\n"
                    "    (let s_db (call ohttp::begin_db_span (get s_req ctx) \"sqlite\" \"SELECT notes\"))\n"
                    "    (let db_st (call ohttp::finish_db_span s_db batch true \"\"))\n"
                    "    (let c (call hc::client_new (get cfg endpoint)))\n"
                    "    (let cres (call ohttp::traced_client_send c (get s_req ctx) batch \"GET\" \"/upstream\" \"\" \"\"))\n"
                    "    (if (or (not (get cres ok)) (ne (get cres status) 200)) (then (ret 20)))\n"
                    "    (let raw_resp (call hs::response hs::STATUS_OK \"text/html; charset=utf-8\" \"<div>ok</div>\"))\n"
                    "    (let resp (call ohttp::finish_http_response s_req raw_resp batch req_cnt dur_h db_st))\n"
                    "    (if (lt (call cur::index_of_slice resp 0 \"Server-Timing\") 0) (then (ret 21)))\n"
                    "    (if (lt (call cur::index_of_slice resp 0 \"app;dur=\") 0) (then (ret 211)))\n"
                    "    (if (lt (call cur::index_of_slice resp 0 \"db;dur=\") 0) (then (ret 22)))\n"
                    "    (if (lt (call cur::index_of_slice resp 0 \"traceparent\") 0) (then (ret 231)))\n"
                    "    (if (lt (call cur::index_of_slice resp 0 \"4bf92f3577b34da6a3ce929d0e0e4736\") 0) (then (ret 23)))\n"
                    "    ; 4. Render Prometheus /metrics exposition & wrap in HTTP response\n"
                    "    (let pb (call sb::str_buf_new 512))\n"
                    "    (do (call met::prom_push_counter pb req_cnt))\n"
                    "    (do (call met::prom_push_gauge pb active_g))\n"
                    "    (do (call met::prom_push_hist pb dur_h))\n"
                    "    (let ptxt (call sb::str_buf_finish pb))\n"
                    "    (let penv (call ohttp::prometheus_metrics_response ptxt))\n"
                    "    (if (ne (call hs::response_status penv) 200) (then (ret 24)))\n"
                    "    (if (lt (call cur::index_of_slice ptxt 0 \"# TYPE http_requests_total counter\\nhttp_requests_total 1\\n\") 0) (then (ret 25)))\n"
                    "    (if (lt (call cur::index_of_slice ptxt 0 \"http_req_ms_bucket{le=\\\"+Inf\\\"} 1\\n\") 0) (then (ret 26)))\n"
                    "    ; 5. CLI span inheriting TRACEPARENT env var\n"
                    "    (let s_cli (call ohttp::begin_cli_span \"deploy\"))\n"
                    "    (let _ec (call ohttp::finish_cli_span s_cli batch 0))\n"
                    "    ; 6. Export traces, metrics, and logs over OTLP/HTTP JSON (gzipped)\n"
                    "    (if (not (call oexp::export_traces_http cfg batch)) (then (ret 30)))\n"
                    "    (let met_js (call otlp::encode_counter_metric_json (get cfg service_name) t1 \"http_requests_total\" \"Total HTTP requests\" (call met::counter_get req_cnt)))\n"
                    "    (if (not (call oexp::export_metrics_json_http cfg met_js)) (then (ret 31)))\n"
                    "    (let lrec (call lg::format_otlp_log_record t1 lg::SEV_INFO (get s_req ctx) \"handled /notes\"))\n"
                    "    (let log_js (call otlp::encode_logs_json (get cfg service_name) lrec))\n"
                    "    (if (not (call oexp::export_logs_json_http cfg log_js)) (then (ret 32)))\n"
                    "    (do (host io.write_bytes \"OTEL_STACK_OK\\n\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

                exe_ext = ".exe" if os.name == "nt" else ""
                bin_path = ws / f"otel_demo{exe_ext}"
                run_cmd(
                    [self.terrane, "build", "plates/otel_demo", "--native", "--no-cache", "-o", str(bin_path)],
                    cwd=ws,
                )
                env = dict(os.environ)
                env["OTEL_SERVICE_NAME"] = "terrane-otel-e2e"
                env["OTEL_EXPORTER_OTLP_ENDPOINT"] = f"http://127.0.0.1:{port}"
                env["OTEL_EXPORTER_OTLP_HEADERS"] = "X-Otel-Token=secret%20token"
                env["OTEL_EXPORTER_OTLP_COMPRESSION"] = "gzip"
                env["TRACEPARENT"] = "00-4bf92f3577b34da6a3ce929d0e0e4736-1122334455667788-01"
                res = run_cmd([str(bin_path)], cwd=ws, env=env)
                assert res.stdout.strip() == b"OTEL_STACK_OK", f"unexpected stdout: {res.stdout!r} err={res.stderr!r}"

                # Validate upstream W3C traceparent propagation
                assert len(captured["upstream"]) == 1, f"expected 1 upstream call, got {captured['upstream']}"
                up_tp = captured["upstream"][0]["traceparent"]
                assert up_tp.startswith("00-4bf92f3577b34da6a3ce929d0e0e4736-") and up_tp.endswith("-01"), (
                    f"unexpected propagated traceparent: {up_tp!r}"
                )
                assert up_tp != "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"

                # Validate OTLP/HTTP JSON traces (gzipped + auth header + 4 correlated spans)
                assert len(captured["traces"]) == 1
                tr = captured["traces"][0]
                assert tr["content_encoding"] == "gzip", f"expected gzip OTLP traces, got {tr['content_encoding']!r}"
                assert tr["token"] == "secret token", f"expected percent-decoded header, got {tr['token']!r}"
                rspan = tr["body"]["resourceSpans"][0]
                svc_attrs = {a["key"]: a["value"]["stringValue"] for a in rspan["resource"]["attributes"]}
                assert svc_attrs.get("service.name") == "terrane-otel-e2e"
                spans = rspan["scopeSpans"][0]["spans"]
                assert len(spans) == 4, f"expected 4 spans (db, client, server, cli), got {len(spans)}: {[s['name'] for s in spans]}"
                by_name = {s["name"]: s for s in spans}
                assert set(by_name.keys()) == {"SELECT notes", "HTTP GET", "GET /notes", "deploy"}
                for s in spans:
                    assert s["traceId"] == "4bf92f3577b34da6a3ce929d0e0e4736"
                    assert int(s["startTimeUnixNano"]) >= 1700000000000000000
                    assert int(s["endTimeUnixNano"]) >= int(s["startTimeUnixNano"])
                srv_attrs = {a["key"]: a["value"] for a in by_name["GET /notes"]["attributes"]}
                assert srv_attrs["http.request.method"] == {"stringValue": "GET"}
                assert srv_attrs["pave.request"] == {"boolValue": True}
                assert srv_attrs["pave.target"] == {"stringValue": "#notes"}
                assert srv_attrs["http.response.status_code"] == {"intValue": "200"}
                assert by_name["GET /notes"]["parentSpanId"] == "00f067aa0ba902b7"
                assert by_name["deploy"]["parentSpanId"] == "1122334455667788"

                # Validate OTLP/HTTP JSON metrics & logs
                assert len(captured["metrics"]) == 1 and captured["metrics"][0]["content_encoding"] == "gzip"
                rm = captured["metrics"][0]["body"]["resourceMetrics"][0]
                m0 = rm["scopeMetrics"][0]["metrics"][0]
                assert m0["name"] == "http_requests_total"
                assert m0["sum"]["dataPoints"][0]["asInt"] == "1"

                assert len(captured["logs"]) == 1 and captured["logs"][0]["content_encoding"] == "gzip"
                rl = captured["logs"][0]["body"]["resourceLogs"][0]
                lr0 = rl["scopeLogs"][0]["logRecords"][0]
                assert lr0["traceId"] == "4bf92f3577b34da6a3ce929d0e0e4736"
                assert lr0["body"]["stringValue"] == "handled /notes"

                # Verify 4-target cross-compilation + Windows PE64 IAT relocation alignment (clock.now_ns + http + net)
                for triple, magic in [
                    ("x86_64-unknown-linux-gnu", b"\x7fELF"),
                    ("aarch64-unknown-linux-gnu", b"\x7fELF"),
                    ("aarch64-apple-darwin", b"\xcf\xfa\xed\xfe"),
                    ("x86_64-pc-windows-msvc", b"MZ"),
                ]:
                    out_p = ws / f"otel_demo_{triple.replace('-', '_')}.bin"
                    run_cmd(
                        [self.terrane, "build", "plates/otel_demo", "--native", "--no-cache", "--target", triple, "-o", str(out_p)],
                        cwd=ws,
                    )
                    raw = out_p.read_bytes()
                    assert raw[:len(magic)] == magic, f"bad magic for {triple}"
                    if triple == "x86_64-pc-windows-msvc":
                        pe_off = struct.unpack_from("<I", raw, 0x3C)[0]
                        n_secs = struct.unpack_from("<H", raw, pe_off + 6)[0]
                        opt_sz = struct.unpack_from("<H", raw, pe_off + 20)[0]
                        sec_off = pe_off + 24 + opt_sz
                        secs = {}
                        for si in range(n_secs):
                            sh = sec_off + si * 40
                            sname = raw[sh : sh + 8].rstrip(b"\x00")
                            vsize, vaddr, rsz, roff = struct.unpack_from("<IIII", raw, sh + 8)
                            secs[sname] = (vsize, vaddr, rsz, roff)
                        t_vsz, t_va, t_rsz, t_roff = secs[b".text"]
                        i_vsz, i_va, _, _ = secs[b".idata"]
                        iat_hits = 0
                        text_end = t_roff + min(t_vsz, t_rsz)
                        pos = t_roff
                        while pos + 6 <= text_end:
                            if raw[pos] == 0xFF and raw[pos + 1] == 0x15:
                                disp = struct.unpack_from("<i", raw, pos + 2)[0]
                                target_rva = t_va + (pos - t_roff) + 6 + disp
                                if i_va <= target_rva < i_va + i_vsz:
                                    off_in_iat = target_rva - (i_va + 656)
                                    assert off_in_iat >= 0 and off_in_iat % 8 == 0 and off_in_iat < 64 * 8, (
                                        f"misaligned PE64 IAT call at text+{pos - t_roff}: target_rva=0x{target_rva:x}, i_va=0x{i_va:x}"
                                    )
                                    iat_hits += 1
                            pos += 1
                        assert iat_hits >= 10, f"expected >= 10 Win32 IAT calls in otel_demo, found {iat_hits}"
        finally:
            srv.shutdown()
            srv.server_close()
            t_srv.join(timeout=2.0)

    def test_native_codegen_optimizer_and_4target_parity(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_opt_") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")

            proj = ws / "plates" / "opt_verify"
            (proj / ".trn").mkdir(parents=True)
            (proj / "_plate.trn.v.md").write_text(
                "# opt_verify\n\n## Permissions\n- Only: `alloc, clock, io`\n",
                encoding="utf-8",
            )
            (proj / "main.trn.v.md").write_text(
                "# opt_verify/main\n\n## Permissions\n- Only: `alloc, clock, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/time` (allow: `clock`)\n\n"
                "## Limits\n- Overflow: unbounded\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (proj / ".trn" / "main.trn").write_text(
                "(module opt_verify/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/time/clock as clk)\n"
                "  (const TAG bytes \"TERRANE_STATIC_RO_TAG\")\n"
                "  (enum Box (variant Empty) (variant Val i64))\n"
                "  ; 0-param, 2-param (with colliding local names), and 4-param pure leaf helpers\n"
                "  (fn leaf_const (params) (eff) (ret i64) (body (ret 17)))\n"
                "  (fn mix (params (val acc i64) (val i i64)) (eff)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let t (add (mul acc 31) i))\n"
                "      (ret (bxor t (shr_u acc 7)))))\n"
                "  (fn blend4 (params (val a i64) (val b i64) (val c i64) (val d i64)) (eff)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let x (add a b))\n"
                "      (let y (sub c d))\n"
                "      (ret (add (mul x 3) y))))\n"
                "  (fn fib (params (val n i64)) (eff) (decreases (select (gt n 0) n 0)) (ret i64)\n"
                "    (body\n"
                "      (if (le n 1) (then (ret n)))\n"
                "      (ret (add (call fib (sub n 1)) (call fib (sub n 2))))))\n"
                "  (fn main (params (ref args bytes)) (eff alloc clock io) (ret i64)\n"
                "    (body\n"
                "      ; 1. Pinned loop locals + direct leaf inlining + nested inline + name-collision hygiene\n"
                "      (let_mut acc 0)\n"
                "      (let_mut i 0)\n"
                "      (while (lt i 10000)\n"
                "        (set acc (call mix (call mix acc i) (call leaf_const)))\n"
                "        (set i (add i 1)))\n"
                "      (if (ne i 10000) (then (ret 10)))\n"
                "      (let b4 (call blend4 10 20 50 8))\n"
                "      (if (ne b4 132) (then (ret 11)))\n"
                "      ; 2. Callee-saved regs preserved across deep recursion, host calls, and match\n"
                "      (let_mut keep1 1234567)\n"
                "      (let_mut keep2 7654321)\n"
                "      (let_mut k 0)\n"
                "      (while (lt k 10)\n"
                "        (let f (call fib 12))\n"
                "        (if (ne f 144) (then (ret 12)))\n"
                "        (let _ts (call clk::now_ns))\n"
                "        (let bx (make Box Val (add k 5)))\n"
                "        (match bx\n"
                "          (case (Empty) (ret 13))\n"
                "          (case (Val v) (set keep1 (add keep1 v))))\n"
                "        (set keep2 (sub keep2 1))\n"
                "        (set k (add k 1)))\n"
                "      (if (ne keep1 1234662) (then (ret 14)))\n"
                "      (if (ne keep2 7654311) (then (ret 15)))\n"
                "      ; 3. Shadowed locals must NOT clobber outer variable\n"
                "      (let outer 42)\n"
                "      (let_mut inner_sum 0)\n"
                "      (let_mut s 0)\n"
                "      (while (lt s 4)\n"
                "        (if (ge s 2)\n"
                "          (then (let outer 99) (set inner_sum (add inner_sum outer)))\n"
                "          (else (set inner_sum (add inner_sum outer))))\n"
                "        (set s (add s 1)))\n"
                "      (if (or (ne outer 42) (ne inner_sum 282)) (then (ret 16)))\n"
                "      ; 4. Static .rodata string & const bytes descriptors (500k iters, zero arena allocs)\n"
                "      (let_mut slen 0)\n"
                "      (let_mut j 0)\n"
                "      (while (lt j 500000)\n"
                "        (let lit \"TERRANE_STATIC_RO_LIT\")\n"
                "        (set slen (add slen (add (len lit) (len TAG))))\n"
                "        (set j (add j 1)))\n"
                "      (if (ne slen 21000000) (then (ret 17)))\n"
                "      (if (not (call cur::bytes_eq TAG \"TERRANE_STATIC_RO_TAG\")) (then (ret 18)))\n"
                "      ; 5. Fused comparison branches (eq/ne/lt/le/gt/ge) across if/elif/select + load_u8\n"
                "      (let sel_v (select (gt (load_u8 TAG 0) 64) 100 200))\n"
                "      (if (ne sel_v 100) (then (ret 19)))\n"
                "      (let_mut cmp_ok 0)\n"
                "      (if (eq sel_v 99) (then (ret 20))\n"
                "        (elif (le sel_v 100) (set cmp_ok 1))\n"
                "        (else (ret 21)))\n"
                "      (if (ne cmp_ok 1) (then (ret 22)))\n"
                "      (do (host io.write_bytes \"OPT_VERIFY_OK\\n\"))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )
            exe_ext = ".exe" if os.name == "nt" else ""
            bin_path = ws / f"opt_verify{exe_ext}"
            run_cmd([self.terrane, "build", "plates/opt_verify", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)
            res = run_cmd([str(bin_path)], cwd=ws)
            assert res.stdout.strip() == b"OPT_VERIFY_OK", f"unexpected output: {res.stdout!r} err={res.stderr!r}"

            # 6. Streaming Wasm-AOT leaf-inlining test (0-arg, 2-arg, 4-arg pure & memory-load leaves)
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

            def wsec(sid: int, payload: bytes) -> bytes:
                return bytes([sid]) + uleb(len(payload)) + payload

            def wvec(items: list[bytes]) -> bytes:
                return uleb(len(items)) + b"".join(items)

            def wbody(code_b: bytes, locs: bytes = b"\x00") -> bytes:
                b = locs + code_b + b"\x0b"
                return uleb(len(b)) + b

            # Types: t0=() -> i32, t1=(i32,i32) -> i32, t2=(i32,i32,i32,i32) -> i32, t3=(i32) -> i32
            types = wvec([
                b"\x60\x00\x01\x7f",
                b"\x60\x02\x7f\x7f\x01\x7f",
                b"\x60\x04\x7f\x7f\x7f\x7f\x01\x7f",
                b"\x60\x01\x7f\x01\x7f",
            ])
            # f0: () -> 7 (0-arg INLINE_LEAF)
            # f1: (a, b) -> (a * 3 + b) (2-arg INLINE_LEAF)
            # f2: (a, b, c, d) -> ((a + b) - (c - d)) (4-arg INLINE_LEAF)
            # f3: (addr) -> i32.load(addr) (1-arg mem-load INLINE_LEAF)
            # f4: export "run"(n) -> store 100 at [0], loop n times accumulating f1(acc, f0()) + f2(i, 2, 5, 1) + f3(0)
            funcs = wvec([b"\x00", b"\x01", b"\x02", b"\x03", b"\x03"])
            mems = wvec([b"\x00\x01"])
            exps = wvec([b"\x03run\x00\x04"])
            f0_b = wbody(b"\x41\x07")
            f1_b = wbody(b"\x20\x00\x41\x03\x6c\x20\x01\x6a")
            f2_b = wbody(b"\x20\x00\x20\x01\x6a\x20\x02\x20\x03\x6b\x6b")
            f3_b = wbody(b"\x20\x00\x28\x02\x00")
            # f4(p0=n): locals l1=i(i32), l2=acc(i32); [0]=100; loop while i < n: acc += f1(i, f0()) + f2(i, 2, 5, 1) + f3(0); i++
            f4_code = (
                b"\x41\x00\x41" + sleb(100) + b"\x36\x02\x00"  # i32.store(0, 100)
                b"\x03\x40"  # loop
                b"\x20\x01\x20\x00\x48"  # i < n (i32.lt_s)
                b"\x04\x40"  # if
                b"\x20\x02"  # acc
                b"\x20\x01\x10\x00\x10\x01"  # f1(i, f0()) = 3*i + 7
                b"\x20\x01\x41\x02\x41\x05\x41\x01\x10\x02"  # f2(i,2,5,1) = (i+2)-(5-1) = i - 2
                b"\x6a"  # +
                b"\x41\x00\x10\x03"  # f3(0) = 100
                b"\x6a\x6a"  # + +
                b"\x21\x02"  # local.set acc
                b"\x20\x01\x41\x01\x6a\x21\x01"  # i += 1
                b"\x0c\x01"  # br 1 (loop)
                b"\x0b\x0b"  # end if, end loop
                b"\x20\x02"  # return acc
            )
            f4_b = wbody(f4_code, b"\x01\x02\x7f")
            # Pad with dummy data section >32KB so streaming AOT path (`x64_stream`/`a64_stream`) is forced!
            data_sec = wvec([b"\x00\x41\x10\x0b" + uleb(34000) + (b"\x00" * 34000)])
            wasm_bytes = (
                b"\x00asm\x01\x00\x00\x00"
                + wsec(1, types)
                + wsec(3, funcs)
                + wsec(5, mems)
                + wsec(7, exps)
                + wsec(10, wvec([f0_b, f1_b, f2_b, f3_b, f4_b]))
                + wsec(11, data_sec)
            )
            wpath = ws / "leaf_stream.wasm"
            wpath.write_bytes(wasm_bytes)
            wbin = ws / f"leaf_stream{exe_ext}"
            run_cmd([self.terrane, "build", str(wpath), "--native", "--no-cache", "-o", str(wbin)], cwd=ws)
            wr = json.loads(run_cmd([str(wbin), "--__aot_fn", "run", "--__aot_args", "1000", "--__aot_json"], cwd=ws).stdout)
            # Expected: sum_{i=0..999} (3*i + 7 + i - 2 + 100) = sum (4*i + 105) = 4*499500 + 105000 = 2103000
            assert wr["ok"] is True and wr["return"] == 2103000, f"unexpected streaming leaf-inline result: {wr}"

            # 7. Verify all 4 native targets + rodata deduplication + Windows PE64 IAT alignment
            for triple, magic in [
                ("x86_64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-apple-darwin", b"\xcf\xfa\xed\xfe"),
                ("x86_64-pc-windows-msvc", b"MZ"),
            ]:
                out_p = ws / f"opt_verify_{triple.replace('-', '_')}.bin"
                run_cmd(
                    [self.terrane, "build", "plates/opt_verify", "--native", "--no-cache", "--target", triple, "-o", str(out_p)],
                    cwd=ws,
                )
                raw = out_p.read_bytes()
                assert raw[:len(magic)] == magic, f"bad magic for {triple}"
                assert raw.count(b"TERRANE_STATIC_RO_TAG") == 1, f"{triple}: TAG not deduplicated"
                assert raw.count(b"TERRANE_STATIC_RO_LIT") == 1, f"{triple}: LIT not deduplicated"
                if triple == "x86_64-pc-windows-msvc":
                    pe_off = struct.unpack_from("<I", raw, 0x3C)[0]
                    n_secs = struct.unpack_from("<H", raw, pe_off + 6)[0]
                    opt_sz = struct.unpack_from("<H", raw, pe_off + 20)[0]
                    sec_off = pe_off + 24 + opt_sz
                    secs = {}
                    for si in range(n_secs):
                        sh = sec_off + si * 40
                        sname = raw[sh : sh + 8].rstrip(b"\x00")
                        vsize, vaddr, rsz, roff = struct.unpack_from("<IIII", raw, sh + 8)
                        secs[sname] = (vsize, vaddr, rsz, roff)
                    t_vsz, t_va, t_rsz, t_roff = secs[b".text"]
                    i_vsz, i_va, _, _ = secs[b".idata"]
                    text_end = t_roff + min(t_vsz, t_rsz)
                    pos = t_roff
                    while pos + 6 <= text_end:
                        if raw[pos] == 0xFF and raw[pos + 1] == 0x15:
                            disp = struct.unpack_from("<i", raw, pos + 2)[0]
                            target_rva = t_va + (pos - t_roff) + 6 + disp
                            if i_va <= target_rva < i_va + i_vsz:
                                off_in_iat = target_rva - (i_va + 656)
                                assert off_in_iat >= 0 and off_in_iat % 8 == 0 and off_in_iat < 64 * 8
                        pos += 1

    def test_app_framework_phase1_config_log_host(self) -> None:
        """Suite #40: std/toml, ext/config (Secret + layered loader), ext/log, and ext/host."""
        for spec in (
            "plates/std/toml/parser.trn.v.md",
            "plates/std/toml/tests/toml_suite.trn.v.md",
            "plates/ext/config/secret.trn.v.md",
            "plates/ext/config/dotenv.trn.v.md",
            "plates/ext/config/loader.trn.v.md",
            "plates/ext/config/tests/config_suite.trn.v.md",
            "plates/ext/log/record.trn.v.md",
            "plates/ext/log/logger.trn.v.md",
            "plates/ext/log/tests/log_suite.trn.v.md",
            "plates/ext/host/lifecycle.trn.v.md",
            "plates/ext/host/scope.trn.v.md",
            "plates/ext/host/tests/host_suite.trn.v.md",
        ):
            r = run_cmd([self.terrane, "verify", spec], cwd=self.repo_root)
            assert b"verify ok" in r.stdout, f"verify failed for {spec}:\n{r.stdout}\n{r.stderr}"

        with tempfile.TemporaryDirectory(prefix="terrane-phase1-") as td:
            root = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", root / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", root / "plates" / "ext")
            plate = root / "plates" / "demo_app"
            (plate / ".trn").mkdir(parents=True)
            (plate / "_plate.trn.v.md").write_text(
                "# demo_app\n\nPhase 1 framework end-to-end integration test.\n\n"
                "## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n",
                encoding="utf-8",
            )
            (plate / "main.trn.v.md").write_text(
                "# demo_app/main\n\nRuns layered config, secret hygiene, structured logging, and host lifecycle.\n\n"
                "## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n\n"
                "## Dependencies\n"
                "- `std` (allow: `alloc, async, clock, fs, http, io, net, rng`)\n"
                "- `ext` (allow: `alloc, async, clock, fs, http, io, net, rng`)\n\n"
                "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 4 MB\n- Fuel: <= 4,000,000\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\nRuns assertions and returns `0`.\n",
                encoding="utf-8",
            )
            (plate / ".trn" / "main.trn").write_text(
                """(module demo_app/main
  (use std/core/slice as sl)
  (use std/text/str as ts)
  (use std/http/server as hs)
  (use std/io/console as con)
  (use ext/http/middleware as mw)
  (use ext/config/secret as sec)
  (use ext/config/loader as cfg)
  (use ext/log/record as lrec)
  (use ext/log/logger as llog)
  (use ext/host/lifecycle as life)
  (use ext/host/scope as hsc)

  (fn check_config_phase1
    (params (ref args bytes))
    (eff alloc fs io)
    (ret i64)
    (body
      (let c (call cfg::config_new args "APP_"))
      (let tpath (call con::env_get "DEMO_TOML"))
      (let epath (call con::env_get "DEMO_DOTENV"))
      (if (not (call cfg::config_load_toml_file c tpath true)) (then (ret 10)))
      (if (not (call cfg::config_load_dotenv_file c epath)) (then (ret 11)))
      ; Precedence checks: CLI --host > ENV > .env > toml > default
      (let host (call cfg::config_get_str c "server.host" "HOST" "--host" "0.0.0.0"))
      (if (not (call sl::bytes_eq host "127.0.0.1")) (then (ret 12)))
      ; ENV overrides .env and toml for port
      (let port (call cfg::config_get_int c "server.port" "PORT" "--port" 8080 1 65535))
      (if (ne port 9123) (then (ret 13)))
      ; .env overrides toml for mode
      (let mode (call cfg::config_get_str c "app.mode" "MODE" "--mode" "dev"))
      (if (not (call sl::bytes_eq mode "staging")) (then (ret 14)))
      ; toml provides tls=true
      (let tls (call cfg::config_get_bool c "server.tls" "TLS" "--tls" false))
      (if (not tls) (then (ret 15)))
      ; Secret from *_FILE
      (let api_key (call cfg::config_get_secret c "auth.api_key" "API_KEY" "" true))
      (if (not (call sec::secret_eq_bytes api_key "file_secret_xyz")) (then (ret 16)))
      (if (not (call sl::bytes_eq (call sec::secret_redacted api_key) "[REDACTED]")) (then (ret 17)))
      ; Secret from $CREDENTIALS_DIRECTORY/db_pass
      (let db_pass (call cfg::config_get_secret c "db.pass" "DB_PASS" "db_pass" true))
      (if (not (call sec::secret_eq_bytes db_pass "systemd_cred_99")) (then (ret 18)))
      (if (not (call cfg::config_is_ok c)) (then (ret 19)))
      (do (call sec::secret_zeroize api_key))
      (do (call sec::secret_zeroize db_pass))
      (if (not (call sec::secret_is_empty api_key)) (then (ret 39)))

      ; Fail-fast validation: plaintext secret in toml + out-of-range int
      (let bad (call cfg::config_new "" ""))
      (do (call cfg::config_load_toml_str bad "port = 99999\\nsecret_tok = \\"leaked\\"\\n"))
      (let _bp (call cfg::config_get_int bad "port" "" "" 8080 1 65535))
      (let _bs (call cfg::config_get_secret bad "secret_tok" "NO_ENV" "" true))
      (if (call cfg::config_is_ok bad) (then (ret 20)))
      (if (lt (call cfg::config_error_count bad) 2) (then (ret 21)))
      (let rep (call cfg::config_error_report bad))
      (if (not (call ts::contains rep "plaintext config.toml")) (then (ret 22)))
      (ret 0)))

  (fn check_host_phase1
    (params (ref args bytes))
    (eff alloc async clock fs http io net rng)
    (ret i64)
    (body
      (let c (call cfg::config_new args "APP_"))
      (let api_key (call cfg::config_get_secret c "auth.api_key" "API_KEY" "" true))
      ; Host lifecycle + memory logger + RequestScope
      (let rt (call hsc::host_runtime_new "demo-svc" 2000 (call mw::server_mw_new mw::MW_DEFAULT_SERVER)))
      (let mlog (call llog::logger_new lrec::LVL_INFO llog::SINK_MEMORY "demo-svc" "demo"))
      (do (call hsc::host_runtime_with_logger rt mlog))
      (let st (get rt state))
      (if (ne (call hs::response_status (call life::readyz_response st)) 503) (then (ret 23)))
      (if (not (call life::host_begin_start st)) (then (ret 24)))
      (do (call life::host_service_started st))
      (if (not (call life::host_mark_started st)) (then (ret 25)))
      (if (ne (call hs::response_status (call life::readyz_response st)) 200) (then (ret 26)))

      ; RequestScope with inbound traceparent, Bearer secret auth, pure-alloc LogBuf, Server-Timing
      (let hdrs "authorization: Bearer file_secret_xyz\\ntraceparent: 00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01\\n")
      (let sc (call hsc::scope_begin rt "GET" "/items" hdrs 5000))
      (if (not (call hsc::scope_authenticate_bearer sc api_key "alice")) (then (ret 27)))
      (do (call hsc::scope_log_debug sc "handler" "filtered_debug"))
      (do (call hsc::scope_log_info sc "handler" "loaded_items"))
      (do (call hsc::scope_add_timing sc "db;dur=0.75"))
      (let resp (call hsc::scope_end rt sc (call hs::ok_json "{\\"ok\\":true}")))
      (if (ne (call hs::response_status resp) 200) (then (ret 28)))
      (if (not (call sl::bytes_eq (call hs::response_header resp "X-Request-Id") "req-1")) (then (ret 29)))
      (let st_hdr (call hs::response_header resp "Server-Timing"))
      (if (not (call ts::contains st_hdr "db;dur=0.75")) (then (ret 30)))
      (let tp_hdr (call hs::response_header resp "traceparent"))
      (if (not (call ts::contains tp_hdr "4bf92f3577b34da6a3ce929d0e0e4736")) (then (ret 31)))

      ; Verify captured memory logs (debug filtered, info + access log emitted with trace & principal)
      (let lg (get rt log))
      (let mem (call llog::logger_memory_output lg))
      (if (call ts::contains mem "filtered_debug") (then (ret 32)))
      (if (not (call ts::contains mem "loaded_items")) (then (ret 33)))
      (if (not (call ts::contains mem "\\"principal\\":\\"alice\\"")) (then (ret 34)))
      (if (not (call ts::contains mem "4bf92f3577b34da6a3ce929d0e0e4736")) (then (ret 35)))
      (if (ne (call llog::logger_dropped_count lg) 1) (then (ret 36)))
      (if (ne (call llog::logger_emitted_count lg) 2) (then (ret 37)))

      ; Prometheus metrics & shutdown + secret zeroize
      (let met (call hsc::host_metrics_response rt))
      (if (not (call ts::contains (call hs::response_body met) "http_requests_total 1")) (then (ret 38)))
      (do (call sec::secret_zeroize api_key))
      (if (not (call hsc::host_shutdown_flush rt)) (then (ret 40)))
      (if (ne (call hs::response_status (call life::healthz_response (get rt state))) 503) (then (ret 41)))
      (ret 0)))

  (fn main
    (params (ref args bytes))
    (eff alloc async clock fs http io net rng)
    (ret i64)
    (body
      (let rc1 (call check_config_phase1 args))
      (if (ne rc1 0) (then (ret rc1)))
      (let rc2 (call check_host_phase1 args))
      (if (ne rc2 0) (then (ret rc2)))
      (do (call con::println "PHASE1_E2E_OK"))
      (ret 0))))
""",
                encoding="utf-8",
            )

            toml_path = root / "config.toml"
            toml_path.write_text(
                '[server]\nhost = "10.0.0.1"\nport = 7000\ntls = true\n[app]\nmode = "prod"\n',
                encoding="utf-8",
            )
            dotenv_path = root / ".env"
            dotenv_path.write_text(
                'APP_PORT=7777\nAPP_MODE="staging"\n',
                encoding="utf-8",
            )
            sec_file = root / "api.secret"
            sec_file.write_text("  file_secret_xyz\n", encoding="utf-8")
            cred_dir = root / "creds"
            cred_dir.mkdir()
            (cred_dir / "db_pass").write_text("systemd_cred_99\n", encoding="utf-8")

            out_bin = root / ("demo_app.exe" if os.name == "nt" else "demo_app")
            run_cmd(
                [self.terrane, "build", "plates/demo_app", "--native", "--no-cache", "-o", str(out_bin)],
                cwd=root,
            )
            env = os.environ.copy()
            env["DEMO_TOML"] = str(toml_path)
            env["DEMO_DOTENV"] = str(dotenv_path)
            env["APP_PORT"] = "9123"
            env["APP_API_KEY_FILE"] = str(sec_file)
            env["CREDENTIALS_DIRECTORY"] = str(cred_dir)
            r = run_cmd([str(out_bin), "--host", "127.0.0.1"], cwd=root, env=env)
            assert b"PHASE1_E2E_OK" in r.stdout, f"unexpected output:\n{r.stdout}\n{r.stderr}"

            # Cross-target emit smoke check across all 4 targets
            for tgt, magic in (
                ("x86_64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-apple-darwin", b"\xcf\xfa\xed\xfe"),
                ("x86_64-pc-windows-msvc", b"MZ"),
            ):
                tbin = root / f"demo_{tgt}"
                run_cmd(
                    [self.terrane, "build", "plates/demo_app", "--native", "--no-cache", "--target", tgt, "-o", str(tbin)],
                    cwd=root,
                )
                assert tbin.read_bytes()[: len(magic)] == magic, f"bad magic for {tgt}"

    def test_declarative_app_wiring_phase2(self) -> None:
        """Suite #41: Phase 2 declarative ## Config / ## Services / ## Routes compile-time wiring."""
        r = run_cmd([self.terrane, "verify", "plates/cli/plate/app_synth.trn.v.md"], cwd=self.repo_root)
        assert b"verify ok" in r.stdout

        with tempfile.TemporaryDirectory(prefix="terrane-phase2-") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")

            # 1. Compile-time secret guardrail MUST reject hardcoded default on secret config key
            bad_sec = ws / "plates" / "bad_sec"
            (bad_sec / ".trn").mkdir(parents=True)
            (bad_sec / "_plate.trn.v.md").write_text(
                "# bad_sec\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std` (allow: `alloc, fs, io`)\n- `ext` (allow: `alloc, fs, io`)\n\n"
                "## Config\n"
                "| Key | Type | Default | Env | Flag | Constraints |\n"
                "| --- | --- | --- | --- | --- | --- |\n"
                "| `api_key` | `secret` | `\"sk_leaked\"` | `API_KEY` | | |\n",
                encoding="utf-8",
            )
            (bad_sec / "main.trn.v.md").write_text(
                "# bad_sec/main\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_sec / ".trn" / "main.trn").write_text(
                "(module bad_sec/main (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            rb1 = run_cmd([self.terrane, "build", "plates/bad_sec", "--native", "-o", str(ws / "b1")], cwd=ws, expect_ok=False)
            assert rb1.returncode != 0 and b"compile-time secret guardrail" in (rb1.stdout + rb1.stderr), (
                f"expected secret guardrail rejection, got rc={rb1.returncode} out={rb1.stdout!r} err={rb1.stderr!r}"
            )

            # 2. Compile-time int bounds guardrail MUST reject out-of-range default
            bad_bnd = ws / "plates" / "bad_bnd"
            (bad_bnd / ".trn").mkdir(parents=True)
            (bad_bnd / "_plate.trn.v.md").write_text(
                "# bad_bnd\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Config\n"
                "| Key | Type | Default | Env | Flag | Constraints |\n"
                "| --- | --- | --- | --- | --- | --- |\n"
                "| `port` | `int` | `99999` | `PORT` | `--port` | `1..=65535` |\n",
                encoding="utf-8",
            )
            (bad_bnd / "main.trn.v.md").write_text(
                "# bad_bnd/main\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_bnd / ".trn" / "main.trn").write_text(
                "(module bad_bnd/main (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            rb2 = run_cmd([self.terrane, "build", "plates/bad_bnd", "--native", "-o", str(ws / "b2")], cwd=ws, expect_ok=False)
            assert rb2.returncode != 0 and b"out of declared bounds" in (rb2.stdout + rb2.stderr), (
                f"expected bounds rejection, got rc={rb2.returncode} out={rb2.stdout!r} err={rb2.stderr!r}"
            )

            # 3. Compile-time unknown cfg.<field> in ## Services MUST be rejected
            bad_svc = ws / "plates" / "bad_svc"
            (bad_svc / ".trn").mkdir(parents=True)
            (bad_svc / "_plate.trn.v.md").write_text(
                "# bad_svc\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Config\n"
                "| Key | Type | Default | Env | Flag | Constraints |\n"
                "| --- | --- | --- | --- | --- | --- |\n"
                "| `port` | `int` | `8080` | `PORT` | `--port` | `1..=65535` |\n\n"
                "## Services\n"
                "- `db`: `ext/sqlite/db::SqliteDb` (init: `bad_svc/main::open_it(cfg.missing_key)`)\n",
                encoding="utf-8",
            )
            (bad_svc / "main.trn.v.md").write_text(
                "# bad_svc/main\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_svc / ".trn" / "main.trn").write_text(
                "(module bad_svc/main (fn main (params (ref args bytes)) (eff alloc fs io) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            rb3 = run_cmd([self.terrane, "build", "plates/bad_svc", "--native", "-o", str(ws / "b3")], cwd=ws, expect_ok=False)
            assert rb3.returncode != 0 and b"unknown config key" in (rb3.stdout + rb3.stderr), (
                f"expected unknown config key rejection, got rc={rb3.returncode} out={rb3.stdout!r} err={rb3.stderr!r}"
            )

            # 4. Full happy-path declarative app wiring: Config + Secret + Ordered Services + Routes + Probes
            wired = ws / "plates" / "wired_app"
            (wired / ".trn").mkdir(parents=True)
            (wired / "_plate.trn.v.md").write_text(
                "# wired_app\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n"
                "- `std` (allow: `alloc, fs, io`)\n"
                "- `ext/config` (allow: `alloc, fs, io`)\n"
                "- `ext/host` (allow: `alloc`)\n\n"
                "## Config\n"
                "| Key | Type | Default | Env | Flag | Constraints |\n"
                "| --- | --- | --- | --- | --- | --- |\n"
                "| `host` | `bytes` | `\"127.0.0.1\"` | `WIRED_HOST` | `--host` | non-empty |\n"
                "| `port` | `int` | `8080` | `WIRED_PORT` | `--port` | `1..=65535` |\n"
                "| `debug` | `bool` | `false` | `WIRED_DEBUG` | `--debug` | |\n"
                "| `api_key` | `secret` | *(required)* | `WIRED_API_KEY` | | `cred:api_key` |\n\n"
                "## Services\n"
                "- `alpha`: `wired_app/svc::SvcHandle` (init: `wired_app/svc::start_alpha(cfg.host)`, ready: `wired_app/svc::is_ready`, stop: `wired_app/svc::stop_svc`)\n"
                "- `beta`: `wired_app/svc::SvcHandle` (init: `wired_app/svc::start_beta(cfg.port)`, ready: `wired_app/svc::is_ready`, stop: `wired_app/svc::stop_svc`)\n\n"
                "## Routes\n"
                "- `GET /health` -> `main`\n"
                "- `POST /orders/:id/pay` -> `main`\n",
                encoding="utf-8",
            )
            (wired / "svc.trn.v.md").write_text(
                "# wired_app/svc\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n- `std` (allow: `alloc, io`)\n\n"
                "## Behavior\n\n"
                "### `start_alpha(host: bytes) -> SvcHandle`\n- Unchecked: `integration test fixture`\n\nStarts alpha.\n\n"
                "### `start_beta(port: int) -> SvcHandle`\n- Unchecked: `integration test fixture`\n\nStarts beta.\n\n"
                "### `is_ready(s: SvcHandle) -> bool`\n- Unchecked: `integration test fixture`\n\nChecks readiness.\n\n"
                "### `stop_svc(s: SvcHandle) -> bool`\n- Unchecked: `integration test fixture`\n\nStops service.\n",
                encoding="utf-8",
            )
            (wired / ".trn" / "svc.trn").write_text(
                """(module wired_app/svc
  (use std/io/console as con)
  (struct SvcHandle (field name bytes) (field ok bool))
  (fn start_alpha (params (ref host bytes)) (eff alloc io) (ret SvcHandle)
    (body (do (call con::println "START:alpha")) (ret (new SvcHandle "alpha" (gt (len host) 0)))))
  (fn start_beta (params (val port i64)) (eff alloc io) (ret SvcHandle)
    (body (do (call con::println "START:beta")) (ret (new SvcHandle "beta" (gt port 0)))))
  (fn is_ready (params (ref s SvcHandle)) (eff) (ret bool) (body (ret (get s ok))))
  (fn stop_svc (params (ref s SvcHandle)) (eff alloc io) (ret bool)
    (body (do (call con::print "STOP:")) (do (call con::println (get s name))) (ret true)))
)
""",
                encoding="utf-8",
            )
            (wired / "main.trn.v.md").write_text(
                "# wired_app/main\n\n## Permissions\n- Only: `alloc, fs, io`\n\n"
                "## Dependencies\n"
                "- `std` (allow: `alloc, fs, io`)\n"
                "- `ext/config` (allow: `alloc, fs, io`)\n"
                "- `ext/host` (allow: `alloc`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (wired / ".trn" / "main.trn").write_text(
                """(module wired_app/main
  (use std/core/slice as sl)
  (use std/text/str as ts)
  (use std/http/server as hs)
  (use std/io/console as con)
  (use ext/config/secret as sec)
  (use wired_app/app as wapp)

  (fn main
    (params (ref args bytes))
    (eff alloc fs io)
    (ret i64)
    (body
      (let cfg (call wapp::load_config args))
      (if (not (get cfg ok)) (then (do (call con::eprintln (get cfg error_report))) (ret 10)))
      (if (not (call sl::bytes_eq (get cfg host) "127.0.0.1")) (then (ret 11)))
      (if (ne (get cfg port) 9443) (then (ret 12)))
      (if (not (get cfg debug)) (then (ret 13)))
      (if (not (call sec::secret_eq_bytes (get cfg api_key) "wired_secret_42")) (then (ret 14)))
      (let summ (call wapp::config_summary_json cfg))
      (if (call ts::contains summ "wired_secret_42") (then (ret 15)))
      (if (not (call ts::contains summ "\\"[REDACTED]\\"")) (then (ret 16)))

      (let host (call wapp::create_host_state 1000))
      (if (ne (call hs::response_status (call wapp::probe_response host "GET" "/readyz")) 503) (then (ret 17)))
      (let svcs (call wapp::start_services host cfg))
      (if (not (get svcs ok)) (then (ret 18)))
      (if (ne (call hs::response_status (call wapp::probe_response host "GET" "/readyz")) 200) (then (ret 19)))
      (if (ne (call hs::response_status (call wapp::probe_response host "GET" "/healthz")) 200) (then (ret 20)))

      (if (ne (call wapp::route_count) 2) (then (ret 21)))
      (if (ne (call wapp::match_route_id "GET" "/health") 1) (then (ret 22)))
      (if (ne (call wapp::match_route_id "POST" "/orders/ord-9/pay") 2) (then (ret 23)))
      (if (ne (call wapp::match_route_id "DELETE" "/nope") 0) (then (ret 24)))

      (do (call wapp::stop_services host svcs cfg))
      (if (not (call sec::secret_is_empty (get cfg api_key))) (then (ret 25)))
      (if (ne (call hs::response_status (call wapp::probe_response host "GET" "/healthz")) 503) (then (ret 26)))
      (do (call con::println "PHASE2_WIRING_OK"))
      (ret 0))))
""",
                encoding="utf-8",
            )
            (ws / "config.toml").write_text('host = "10.0.0.2"\nport = 8081\n', encoding="utf-8")
            (ws / ".env").write_text("WIRED_DEBUG=true\n", encoding="utf-8")
            sec_f = ws / "wired.key"
            sec_f.write_text("wired_secret_42\n", encoding="utf-8")

            run_cmd([self.terrane, "verify", "plates/wired_app"], cwd=ws)
            out_bin = ws / ("wired_app.exe" if os.name == "nt" else "wired_app")
            run_cmd([self.terrane, "build", "plates/wired_app", "--native", "--no-cache", "-o", str(out_bin)], cwd=ws)
            env = os.environ.copy()
            env["WIRED_PORT"] = "9443"
            env["WIRED_API_KEY_FILE"] = str(sec_f)
            res = run_cmd([str(out_bin), "--host", "127.0.0.1"], cwd=ws, env=env)
            lines = [ln.strip() for ln in res.stdout.decode("utf-8").splitlines() if ln.strip()]
            assert lines == ["START:alpha", "START:beta", "STOP:beta", "STOP:alpha", "PHASE2_WIRING_OK"], (
                f"unexpected lifecycle order/output: {lines!r}\nstderr={res.stderr!r}"
            )

    def test_high_concurrency_event_loop_and_write_slice(self) -> None:
        """Suite #42: O(ready) epoll/kqueue mux + Windows WSAPoll fallback, zero-copy write_slice, O(1) ConnPool, and 4-target parity."""
        import signal as _signal
        import socket as _sock
        import struct as _struct

        with tempfile.TemporaryDirectory(prefix="terrane-mux-e2e-") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")
            pdir = ws / "plates" / "mux_demo"
            (pdir / ".trn").mkdir(parents=True, exist_ok=True)
            (pdir / "_plate.trn.v.md").write_text(
                "# mux_demo\n\n"
                "## Permissions\n"
                "- Only: `alloc, io, clock, fs, net`\n\n"
                "## Entrypoint\n"
                "- `main`\n\n"
                "## Limits\n"
                "- Wasm size: <= 256 KB\n"
                "- Memory: <= 4 MB\n"
                "- Fuel: <= 10,000,000\n"
                "- Overflow: checked\n",
                encoding="utf-8",
            )
            (pdir / "main.trn.v.md").write_text(
                "# mux_demo/main\n\n"
                "## Permissions\n"
                "- Only: `alloc, io, clock, fs, net`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `std/http` (allow: `alloc, net`)\n"
                "- `ext/http` (allow: `alloc, io, clock, fs, net`)\n\n"
                "## Behavior\n\n"
                "### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\n"
                "Runs an O(ready) ConnPool HTTP server testing write_slice bounds, queued slice flushes, and concurrent sockets.\n",
                encoding="utf-8",
            )
            (pdir / ".trn" / "main.trn").write_text(
                "(module mux_demo/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use std/http/serve as http)\n"
                "  (use ext/http/server as xsrv)\n"
                "  (fn main (params (ref args bytes)) (eff alloc io net) (ret i64) (body\n"
                "    (let sample \"PREFIX_HELLO_SLICE_SUFFIX\")\n"
                "    (if (ne (call http::write_slice -1 sample 0 5) -1) (then (ret 10)))\n"
                "    (if (ne (call http::write_slice 1 sample -1 5) -1) (then (ret 11)))\n"
                "    (if (ne (call http::write_slice 1 sample 0 -1) -1) (then (ret 12)))\n"
                "    (if (ne (call http::write_slice 1 sample 20 10) -1) (then (ret 13)))\n"
                "    (if (ne (call http::write_slice 1 sample 0 0) 0) (then (ret 14)))\n"
                "    (let lst (call xsrv::bind_reuseport \"127.0.0.1\" 0))\n"
                "    (if (not (get lst ok)) (then (ret 15)))\n"
                "    (let sig_fd (call http::signal_fd))\n"
                "    (let pool (call xsrv::pool_new_sized (get lst fd) sig_fd 1024 2048 4096))\n"
                "    (let b (call sb::str_buf_new 96))\n"
                "    (do (call sb::str_buf_push_bytes b \"MUX_READY http://127.0.0.1:\"))\n"
                "    (do (call sb::str_buf_push_i64 b (get lst port)))\n"
                "    (do (call sb::str_buf_push_bytes b \" mux=\"))\n"
                "    (do (call sb::str_buf_push_i64 b (select (call xsrv::pool_using_mux pool) 1 0)))\n"
                "    (do (call sb::str_buf_push_u8 b 10))\n"
                "    (do (host io.write_bytes (call sb::str_buf_finish b)))\n"
                "    (let rx (alloc_bytes 2048))\n"
                "    (let resp_frame \"XXXXHTTP/1.1 200 OK\\r\\nContent-Length: 11\\r\\nConnection: keep-alive\\r\\n\\r\\nHELLO_SLICEYYYY\")\n"
                "    (let_mut stop false)\n"
                "    (let_mut tick 0)\n"
                "    (while (inv (and (ge tick 0) (le tick 100000))) (decreases (sub 100000 tick)) (and (not stop) (lt tick 100000))\n"
                "      (let n (call xsrv::pool_wait pool 100))\n"
                "      (if (gt n 0)\n"
                "        (then\n"
                "          (let lim (select (gt n 128) 128 n))\n"
                "          (let_mut i 0)\n"
                "          (while (inv (and (ge i 0) (le i lim))) (decreases (sub lim i)) (lt i lim)\n"
                "            (let slot (call xsrv::pool_ready_slot pool i))\n"
                "            (let rev (call xsrv::pool_ready_events pool i))\n"
                "            (if (eq slot -2) (then (set stop true) (break)))\n"
                "            (if (eq slot -1)\n"
                "              (then (let _a (call xsrv::pool_accept_all pool)))\n"
                "              (else\n"
                "                (if (ne (band rev 24) 0)\n"
                "                  (then (do (call xsrv::pool_close_slot pool slot)))\n"
                "                  (else\n"
                "                    (if (ne (band rev 4) 0)\n"
                "                      (then\n"
                "                        (let fl (call xsrv::pool_flush_out pool slot))\n"
                "                        (if (lt fl 0) (then (do (call xsrv::pool_close_slot pool slot))))))\n"
                "                    (if (ne (band rev 1) 0)\n"
                "                      (then\n"
                "                        (let fds (get pool fds))\n"
                "                        (if (and (ge slot 0) (lt slot (len fds)))\n"
                "                          (then\n"
                "                            (let cfd (load fds slot))\n"
                "                            (let nr (call http::recv_into cfd rx))\n"
                "                            (if (eq nr 0)\n"
                "                              (then (do (call xsrv::pool_close_slot pool slot)))\n"
                "                              (elif (gt nr 0)\n"
                "                                (if (and (ge nr 9) (eq (load_u8 rx 5) 113))\n"
                "                                  (then\n"
                "                                    (let _w0 (call http::write_slice cfd resp_frame 4 74))\n"
                "                                    (set stop true)\n"
                "                                    (break))\n"
                "                                  (elif (and (ge nr 9) (eq (load_u8 rx 5) 102))\n"
                "                                    (let _q (call xsrv::pool_queue_out_slice pool slot resp_frame 4 74)))\n"
                "                                  (else\n"
                "                                    (let _w1 (call http::write_slice cfd resp_frame 4 74))))))))))))))\n"
                "            (set i (add i 1)))))\n"
                "      (set tick (add tick 1)))\n"
                "    (do (call xsrv::pool_close_all pool))\n"
                "    (do (call xsrv::close_server lst))\n"
                "    (if (ge sig_fd 0) (then (do (call http::close sig_fd))))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            exe = ws / ("mux_demo.exe" if sys.platform == "win32" else "mux_demo")
            run_cmd([self.terrane, "build", "plates/mux_demo", "--native", "-o", str(exe)], cwd=ws)
            proc = subprocess.Popen(
                [str(exe)],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                cwd=str(ws),
            )
            socks = []
            try:
                assert proc.stdout is not None
                ready = proc.stdout.readline().strip()
                assert ready.startswith("MUX_READY http://127.0.0.1:"), f"unexpected banner: {ready!r}"
                parts = ready.split()
                port = int(parts[1].rsplit(":", 1)[1])
                using_mux = int(parts[2].split("=")[1])
                if sys.platform == "win32":
                    assert using_mux == 0, f"expected WSAPoll fallback on Windows, got {ready!r}"
                else:
                    assert using_mux == 1, f"expected epoll/kqueue mux on POSIX, got {ready!r}"
                # Open 96 simultaneous keep-alive connections and verify direct write_slice + queued POLL_OUT flush!
                for _ in range(96):
                    s = _sock.create_connection(("127.0.0.1", port), timeout=5)
                    s.settimeout(5)
                    socks.append(s)
                # Direct write_slice on first, middle, last sockets while all 96 stay open
                for idx in (0, 47, 95):
                    socks[idx].sendall(b"GET /ping HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    data = socks[idx].recv(4096)
                    assert b"200 OK" in data and data.endswith(b"HELLO_SLICE"), (idx, data)
                # Queued pool_queue_out_slice + POLL_OUT mux_ctl arm/flush/disarm path (`/flush`)
                socks[12].sendall(b"GET /flush HTTP/1.1\r\nHost: localhost\r\n\r\n")
                data_f = socks[12].recv(4096)
                assert b"200 OK" in data_f and data_f.endswith(b"HELLO_SLICE"), data_f
                # Clean shutdown via SIGTERM on POSIX (tests sig_fd inside epoll/kqueue) or /quit on Windows
                if sys.platform == "win32":
                    socks[0].sendall(b"GET /quit HTTP/1.1\r\nHost: localhost\r\n\r\n")
                    _ = socks[0].recv(4096)
                else:
                    proc.send_signal(_signal.SIGTERM)
                for s in socks:
                    s.close()
                socks.clear()
                proc.wait(timeout=10)
                assert proc.returncode == 0, f"mux_demo exited with {proc.returncode}"
            finally:
                for s in socks:
                    try:
                        s.close()
                    except Exception:
                        pass
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5)

            # 4-target cross-compilation parity + Windows PE64 ws2_32.dll IAT check
            for target, magic in [
                ("x86_64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-unknown-linux-gnu", b"\x7fELF"),
                ("aarch64-apple-darwin", b"\xcf\xfa\xed\xfe"),
                ("x86_64-pc-windows-msvc", b"MZ"),
            ]:
                out_bin = ws / f"mux_{target}"
                run_cmd(
                    [self.terrane, "build", "plates/mux_demo", "--native", "--target", target, "-o", str(out_bin)],
                    cwd=ws,
                )
                raw = out_bin.read_bytes()
                assert raw[:len(magic)] == magic, f"bad magic for {target}"
                if target == "x86_64-pc-windows-msvc":
                    assert b"ws2_32.dll" in raw, "PE64 binary missing ws2_32.dll import for tcp_write_slice"
                    # Verify PE header sanity
                    pe_off = _struct.unpack_from("<I", raw, 0x3C)[0]
                    assert raw[pe_off:pe_off + 4] == b"PE\x00\x00"

    # 43. Optional LLVM IR backend (`--target llvm`) + Z3 annotations + -O3 SIMD vectorization
    def test_llvm_ir_backend_and_o3_vectorization(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_llvm_") as td:
            ws = Path(td)
            # 1. Single-file `terrane emit --target llvm` covering compute kernel, structs, enums, switch, arena_scope, fs, io.args, and bv wrapping
            src = ws / "llvm_demo.trn"
            out_ll = ws / "llvm_demo.ll"
            tmp_file = ws / "roundtrip.txt"
            src.write_text(
                "(module llvm_demo\n"
                "  (struct Pair (field a i64) (field b bytes))\n"
                "  (enum Outcome (variant Ok i64) (variant Err bytes))\n"
                "  (fn saxpy_sum\n"
                "    (params (mut out buf) (ref a buf) (ref b buf) (val n i64))\n"
                "    (eff)\n"
                "    (req (and (ge n 0) (le n (len out)) (le n (len a)) (le n (len b))))\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let_mut i 0)\n"
                "      (let_mut acc 0)\n"
                "      (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "        (let v (add (mul (load a i) 3) (load b i)))\n"
                "        (store out i v)\n"
                "        (set acc (add acc v))\n"
                "        (set i (add i 1)))\n"
                "      (ret acc)))\n"
                "  (fn fnv1a64\n"
                "    (params (ref s bytes))\n"
                "    (eff)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let n (len s))\n"
                "      (let_mut h -3750763034362895579)\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "        (set h (mul (bxor h (load_u8 s i)) 1099511628211))\n"
                "        (set i (add i 1)))\n"
                "      (ret h)))\n"
                "  (fn classify\n"
                "    (params (val x i64))\n"
                "    (eff alloc)\n"
                "    (ret Outcome)\n"
                "    (body\n"
                "      (switch x\n"
                "        (case 1 (ret (make Outcome Ok 100)))\n"
                "        (case 2 (ret (make Outcome Ok 200)))\n"
                "        (default (ret (make Outcome Err \"bad\"))))))\n"
                "  (fn main\n"
                "    (params (ref args bytes))\n"
                "    (eff alloc io fs)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let n 256)\n"
                "      (let a (alloc n))\n"
                "      (let b (alloc n))\n"
                "      (let out (alloc n))\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "        (store a i i)\n"
                "        (store b i 2)\n"
                "        (set i (add i 1)))\n"
                "      (let s (call saxpy_sum out a b n))\n"
                "      (let p (new Pair 40 \"hi\"))\n"
                "      (set_field p a (add (get p a) 2))\n"
                "      (let_mut mval 0)\n"
                "      (match (call classify 2)\n"
                "        (case (Ok v) (set mval v))\n"
                "        (case (Err _e) (set mval -1)))\n"
                "      (arena_scope\n"
                "        (let tmp (alloc_bytes 8))\n"
                "        (copy_bytes tmp 0 \"ok\" 0 2))\n"
                "      (let h (call fnv1a64 \"terrane\"))\n"
                "      (let path (subslice_bytes args 0 (len args)))\n"
                "      (let _w (host fs.write_bytes path \"LLVM_OK\"))\n"
                "      (let ex (host fs.exists path))\n"
                "      (let rd (host fs.read_bytes path))\n"
                "      (let _d (host fs.delete path))\n"
                "      (do (host io.write_bytes \"sum=\"))\n"
                "      (do (host io.write_i64 s))\n"
                "      (do (host io.write_bytes \" pair=\"))\n"
                "      (do (host io.write_i64 (get p a)))\n"
                "      (do (host io.write_bytes \" match=\"))\n"
                "      (do (host io.write_i64 mval))\n"
                "      (do (host io.write_bytes \" fs=\"))\n"
                "      (do (host io.write_bytes rd))\n"
                "      (do (host io.write_bytes \" ex=\"))\n"
                "      (do (host io.write_i64 (select ex 1 0)))\n"
                "      (do (host io.write_bytes \" hash=\"))\n"
                "      (do (host io.write_i64 (band h 65535)))\n"
                "      (do (host io.write_bytes \"\\n\"))\n"
                "      (ret 0)))\n"
                ")\n",
                encoding="utf-8",
            )
            emit_r = run_cmd([self.terrane, "emit", str(src), "--target", "llvm", "--no-cache", "-o", str(out_ll)], cwd=ws)
            assert b"llvm ir emit ok:" in emit_r.stdout, emit_r.stdout
            ir = out_ll.read_text(encoding="utf-8")
            # Verify Z3-proved LLVM metadata & attributes
            assert "define internal i64 @trn_fn_saxpy_sum(ptr noalias noundef nonnull align 8 dereferenceable(16) %p0, ptr readonly noundef nonnull align 8 dereferenceable(16) %p1, ptr readonly noundef nonnull align 8 dereferenceable(16) %p2, i64 noundef %p3)" in ir, "missing sound noalias/readonly/dereferenceable(16) on saxpy_sum"
            assert "add nsw i64" in ir and "mul nsw i64" in ir, "missing Z3-proved nsw annotations"
            assert "getelementptr inbounds i64, ptr" in ir, "missing inbounds GEP"
            assert "!invariant.load !0" in ir, "missing !invariant.load metadata on immutable descriptors"
            assert "call void @llvm.assume(" in ir, "missing @llvm.assume on buffer length"
            assert "switch i64 " in ir, "missing native LLVM switch instruction"
            # Verify Overflow: bv fnv1a64 omits nsw on wrapping multiply
            fnv_sec = ir.split("define internal i64 @trn_fn_fnv1a64(", 1)[1].split("\n}\n", 1)[0]
            assert "mul i64 " in fnv_sec and "mul nsw i64" not in fnv_sec, f"fnv1a64 should omit nsw:\n{fnv_sec}"

            # 2. Multi-plate `terrane build examples/greeter --target llvm --json`
            greeter_ll = ws / "greeter.ll"
            bld_r = run_cmd(
                [self.terrane, "build", "examples/greeter", "--target", "llvm", "--json", "--no-cache", "-o", str(greeter_ll)],
                cwd=self.repo_root,
            )
            bjson = json.loads(bld_r.stdout.decode("utf-8").strip())
            assert bjson["llvm"] is True and bjson["native"] is False and bjson["bytes"] > 10000, bjson
            assert "@trn_fn_main(" in greeter_ll.read_text(encoding="utf-8")

            # 3. Validate + compile with clang -O3 + execute + verify SIMD auto-vectorization (when clang is installed on POSIX)
            clang_bin = shutil.which("clang")
            if clang_bin and sys.platform != "win32":
                demo_bin = ws / "llvm_demo"
                greeter_bin = ws / "greeter_llvm"
                opt_ll = ws / "llvm_demo_opt.ll"
                run_cmd([clang_bin, "-O3", str(out_ll), "-o", str(demo_bin)], cwd=ws)
                run_cmd([clang_bin, "-O3", str(greeter_ll), "-o", str(greeter_bin)], cwd=ws)
                run_cmd([clang_bin, "-O3", "-S", "-emit-llvm", str(out_ll), "-o", str(opt_ll)], cwd=ws)

                demo_out = run_cmd([str(demo_bin), str(tmp_file)], cwd=ws).stdout.decode("utf-8").strip()
                # sum_{i=0..255} (3*i + 2) = 3*(255*256/2) + 2*256 = 97920 + 512 = 98432
                assert demo_out.startswith("sum=98432 pair=42 match=200 fs=LLVM_OK ex=1 hash="), demo_out
                assert not tmp_file.exists(), "fs.delete did not remove temp file"

                g_out = run_cmd([str(greeter_bin), "--loud", "Terrane"], cwd=ws).stdout.decode("utf-8").strip()
                assert g_out == "HELLO, TERRANE!", f"unexpected greeter output: {g_out!r}"

                opt_text = opt_ll.read_text(encoding="utf-8")
                assert ("vector.body" in opt_text or "<2 x i64>" in opt_text or "<4 x i64>" in opt_text), "expected LLVM -O3 SIMD vectorization on saxpy_sum"

    def test_socket_io_uring_multishot_and_fallback(self) -> None:
        """Opt-in Linux socket io_uring multishot accept/recv/send/close + transparent cross-platform fallback + 4-target build."""
        import concurrent.futures
        import re
        import signal
        import urllib.request

        with tempfile.TemporaryDirectory(prefix="trn_net_uring_") as td:
            ws = Path(td)
            # 1. Cross-compile examples/tfb_bench across all 4 native targets (verifying st[95..98] emission & fallbacks)
            tfb_native = ws / exe("tfb_uring")
            run_cmd(
                [self.terrane, "build", "examples/tfb_bench", "--native", "--no-cache", "-o", str(tfb_native)],
                cwd=self.repo_root,
            )
            for tgt, name in [
                ("linux-x86_64", "tfb_u_lin64"),
                ("linux-arm64", "tfb_u_arm64"),
                ("macos-arm64", "tfb_u_mac64"),
                ("windows-x86_64", "tfb_u_win64.exe"),
            ]:
                out_p = ws / name
                run_cmd(
                    [self.terrane, "build", "examples/tfb_bench", "--native", "--target", tgt, "--no-cache", "-o", str(out_p)],
                    cwd=self.repo_root,
                )
                assert out_p.stat().st_size > 1_000_000, f"unexpectedly small {tgt} binary: {out_p.stat().st_size}"

            # 2. Launch tfb_bench --uring: exercises real multishot io_uring on permitted Linux kernels,
            #    and transparent epoll/kqueue/WSAPoll fallback on macOS, Windows, or restricted Linux sandboxes.
            proc = subprocess.Popen(
                [str(tfb_native), "--host", "127.0.0.1", "--port", "0", "--threads", "2", "--max-conns", "128", "--uring"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                cwd=ws,
            )
            try:
                assert proc.stdout is not None
                banner = proc.stdout.readline().strip()
                m = re.search(r"TFB_READY http://127\.0\.0\.1:(\d+) workers=2 io=(\S+)", banner)
                assert m, f"unexpected --uring banner: {banner!r} stderr={proc.stderr.read() if proc.stderr else ''!r}"
                port = int(m.group(1))
                io_mode = m.group(2)
                if sys.platform != "linux":
                    assert io_mode == "mux", f"expected mux fallback on {sys.platform}, got {io_mode}"
                else:
                    assert io_mode in ("io_uring", "mux"), f"unexpected Linux io_mode: {io_mode}"

                # Verify core HTTP + SQLite + Pave routes under --uring
                for path, expected in [
                    ("/plaintext", "Hello, World!"),
                    ("/json", '"Hello, World!"'),
                    ("/db", '"randomNumber"'),
                    ("/fortunes", "Additional fortune added at request time."),
                    ("/health", '"ok":true'),
                ]:
                    with urllib.request.urlopen(f"http://127.0.0.1:{port}{path}", timeout=5) as resp:
                        body = resp.read().decode("utf-8")
                        assert resp.status == 200 and expected in body, f"{path}: {resp.status} {body!r}"

                # Verify 32 concurrent pipelined keep-alive + Connection: close sockets
                def _hammer(cid: int) -> int:
                    s = socket.create_connection(("127.0.0.1", port), timeout=5)
                    try:
                        req = b"GET /plaintext HTTP/1.1\r\nHost: localhost\r\nConnection: keep-alive\r\n\r\n" * 4
                        for _ in range(3):
                            s.sendall(req)
                            got = b""
                            while got.count(b"Hello, World!") < 4:
                                ch = s.recv(4096)
                                assert ch, f"early EOF on socket {cid}: {got!r}"
                                got += ch
                        s.sendall(b"GET /json HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                        tail = b""
                        while True:
                            ch = s.recv(4096)
                            if not ch:
                                break
                            tail += ch
                        assert b'"Hello, World!"' in tail, f"missing /json close body on socket {cid}: {tail!r}"
                        return 13
                    finally:
                        s.close()

                with concurrent.futures.ThreadPoolExecutor(max_workers=32) as ex:
                    total = sum(ex.map(_hammer, range(32)))
                assert total == 32 * 13
            finally:
                if sys.platform != "win32":
                    proc.send_signal(signal.SIGTERM)
                    rc = proc.wait(timeout=5)
                    assert rc == 0, f"expected clean SIGTERM exit 0 under --uring, got {rc}"
                else:
                    proc.terminate()
                    proc.wait(timeout=5)

    def test_reclaimable_slab_heap_and_os_rss_reclamation(self) -> None:
        """Suite #45: proves real OS page reclamation (6.4 GiB churn > 2 GiB bump arena) across
        std/alloc/{slab,heap_map,vec}, 4-target cross-compilation, and --target llvm parity."""
        with tempfile.TemporaryDirectory(prefix="terrane_slab_heap_") as td:
            ws = Path(td)
            (ws / "plates" / "std").mkdir(parents=True, exist_ok=True)
            for sub in ("core", "alloc"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            app = ws / "plates" / "heap_probe"
            (app / ".trn").mkdir(parents=True, exist_ok=True)
            (app / "_plate.trn.v.md").write_text(
                "# heap_probe\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/alloc` (allow: `alloc`)\n\n"
                "## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (app / "main.trn.v.md").write_text(
                "# heap_probe/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/alloc` (allow: `alloc`)\n\n"
                "## Behavior\n\n### `main(args: string) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (app / ".trn" / "main.trn").write_text(
                "(module heap_probe/main\n"
                "  (use std/alloc/slab as sl)\n"
                "  (use std/alloc/vec as vc)\n"
                "  (use std/alloc/heap_map as hm)\n"
                "  (fn main (params (ref args bytes)) (eff alloc io) (ret i64) (body\n"
                "    ; 1. 6.4 GiB OS-reclaimable churn (100 x 64 MiB): impossible without munmap/VirtualFree\n"
                "    (let_mut r 0)\n"
                "    (while (inv (and (ge r 0) (le r 100))) (decreases (sub 100 r)) (lt r 100)\n"
                "      (let_mut big (call sl::heap_alloc_bytes 67108864))\n"
                "      (store_u8 big 0 (rem r 251))\n"
                "      (store_u8 big 67108863 77)\n"
                "      (if (or (ne (load_u8 big 0) (rem r 251)) (ne (load_u8 big 67108863) 77)) (then (ret 1)))\n"
                "      (if (not (call sl::heap_free_bytes big)) (then (ret 2)))\n"
                "      (set r (add r 1)))\n"
                "    ; 2. Bump-arena safe no-op free check (ab is linearly consumed by heap_free_buf)\n"
                "    (let_mut ab (alloc 4))\n"
                "    (store ab 0 1234)\n"
                "    (if (ne (load ab 0) 1234) (then (ret 4)))\n"
                "    (if (call sl::heap_free_buf ab) (then (ret 3)))\n"
                "    ; 3. SlabPool multi-class churn + trim + drop\n"
                "    (let p (call sl::slab_pool_new))\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 200))) (decreases (sub 200 i)) (lt i 200)\n"
                "      (let h (call sl::slab_alloc p 512))\n"
                "      (if (eq h 0) (then (ret 5)))\n"
                "      (if (not (call sl::slab_write_i64 p h 0 (mul i 13))) (then (ret 6)))\n"
                "      (if (ne (call sl::slab_read_i64 p h 0 -1) (mul i 13)) (then (ret 7)))\n"
                "      (if (not (call sl::slab_free p h)) (then (ret 8)))\n"
                "      (if (call sl::slab_is_valid p h) (then (ret 9)))\n"
                "      (set i (add i 1)))\n"
                "    (if (lt (call sl::slab_trim p) 4096) (then (ret 10)))\n"
                "    (if (ne (call sl::slab_mapped_bytes p) 0) (then (ret 11)))\n"
                "    (let _drp (call sl::slab_pool_drop p))\n"
                "    ; 4. Heap-backed VecI64 + HeapStrMap growth & drop\n"
                "    (let v (call vc::vec_new_heap 4))\n"
                "    (set i 0)\n"
                "    (while (inv (and (ge i 0) (le i 4096) (eq (get v count) i))) (decreases (sub 4096 i)) (lt i 4096)\n"
                "      (let _l (call vc::vec_push v i))\n"
                "      (set i (add i 1)))\n"
                "    (if (ne (call vc::vec_get v 4095) 4095) (then (ret 12)))\n"
                "    (if (ne (call vc::vec_drop v) 1) (then (ret 13)))\n"
                "    (let m (call hm::heap_map_new 8))\n"
                "    (set i 0)\n"
                "    (while (inv (and (ge i 0) (le i 128))) (decreases (sub 128 i)) (lt i 128)\n"
                "      (let kb (alloc_bytes 4))\n"
                "      (store_u8 kb 0 104)\n"
                "      (store_u8 kb 1 (add 48 (div i 100)))\n"
                "      (store_u8 kb 2 (add 48 (rem (div i 10) 10)))\n"
                "      (store_u8 kb 3 (add 48 (rem i 10)))\n"
                "      (if (not (call hm::heap_map_insert m kb (mul i 17))) (then (ret 14)))\n"
                "      (set i (add i 1)))\n"
                "    (if (ne (call hm::heap_map_get_or m \"h099\" -1) 1683) (then (ret 15)))\n"
                "    (if (ne (call hm::heap_map_drop m) 6) (then (ret 16)))\n"
                "    (do (host io.write_bytes \"SLAB_HEAP_RECLAIM_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            # Verify Z3 proofs + build & execute native binary
            run_cmd([self.terrane, "verify", "plates/heap_probe/main.trn.v.md", "--no-cache"], cwd=ws)
            bin_path = ws / exe("heap_probe_bin")
            run_cmd([self.terrane, "build", "heap_probe", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)
            res = run_cmd([str(bin_path)], cwd=ws)
            assert res.stdout == b"SLAB_HEAP_RECLAIM_OK", f"unexpected heap_probe stdout: {res.stdout!r}"

            # Cross-compile across all 4 native targets
            for tgt, fname, magic in [
                ("linux-x86_64", "hp_lin64", b"\x7fELF"),
                ("linux-arm64", "hp_arm64", b"\x7fELF"),
                ("macos-arm64", "hp_mac64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", "hp_win64.exe", b"MZ"),
            ]:
                out_p = ws / fname
                run_cmd([self.terrane, "build", "heap_probe", "--target", tgt, "--no-cache", "-o", str(out_p)], cwd=ws)
                hdr = out_p.read_bytes()[:4]
                assert hdr.startswith(magic), f"bad magic for {tgt}: {hdr!r}"

            # Verify --target llvm lowering & execution when clang is present
            ll_path = ws / "heap_probe.ll"
            run_cmd([self.terrane, "build", "heap_probe", "--target", "llvm", "--no-cache", "-o", str(ll_path)], cwd=ws)
            ll_txt = ll_path.read_text(encoding="utf-8")
            assert "@trn_rt_mem_alloc_bytes" in ll_txt and "@trn_rt_mem_free" in ll_txt
            clang = shutil.which("clang")
            if clang and platform.system() == "Linux":
                ll_bin = ws / "heap_probe_llvm"
                run_cmd([clang, "-O2", "-Wno-override-module", str(ll_path), "-o", str(ll_bin)], cwd=ws)
                lres = run_cmd([str(ll_bin)], cwd=ws)
                assert lres.stdout == b"SLAB_HEAP_RECLAIM_OK", f"unexpected llvm heap_probe stdout: {lres.stdout!r}"

    def test_monotonic_clock_socket_deadlines_panic_backtrace_and_dwarf(self) -> None:
        """Suite #46: clock.mono_ns, per-op TCP/UDP/HTTP deadlines, .rodata panic backtraces, sys.mem_stats -> OTel Prometheus, & LLVM DWARF -g."""
        with tempfile.TemporaryDirectory() as td:
            ws = Path(td)
            plates = ws / "plates"
            (plates / "std").mkdir(parents=True)
            (plates / "ext").mkdir(parents=True)
            for sub in ("core", "alloc", "time", "io", "net", "http", "async", "compress", "json", "rand", "crypto"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, plates / "std" / sub)
            for sub in ("otel", "tls", "http", "resilience", "pave"):
                shutil.copytree(self.repo_root / "plates" / "ext" / sub, plates / "ext" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", plates / "std" / "_plate.trn.v.md")
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", plates / "ext" / "_plate.trn.v.md")

            # 1. Silent TCP server (accepts and stalls) + live TCP echo server + silent UDP server
            silent_tcp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            silent_tcp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            silent_tcp.bind(("127.0.0.1", 0))
            silent_tcp.listen(4)
            silent_tcp_port = silent_tcp.getsockname()[1]

            live_tcp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            live_tcp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            live_tcp.bind(("127.0.0.1", 0))
            live_tcp.listen(4)
            live_tcp_port = live_tcp.getsockname()[1]

            silent_udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            silent_udp.bind(("127.0.0.1", 0))
            silent_udp_port = silent_udp.getsockname()[1]

            stop_ev = threading.Event()
            held_conns: list[socket.socket] = []

            def silent_accept_loop() -> None:
                silent_tcp.settimeout(0.1)
                while not stop_ev.is_set():
                    try:
                        c, _ = silent_tcp.accept()
                        held_conns.append(c)
                    except OSError:
                        pass

            def live_http_loop() -> None:
                live_tcp.settimeout(0.1)
                while not stop_ev.is_set():
                    try:
                        c, _ = live_tcp.accept()
                        c.settimeout(2.0)
                        try:
                            c.recv(1024)
                            c.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nPONG")
                        finally:
                            c.close()
                    except OSError:
                        pass

            t_sil = threading.Thread(target=silent_accept_loop, daemon=True)
            t_liv = threading.Thread(target=live_http_loop, daemon=True)
            t_sil.start()
            t_liv.start()

            try:
                # Plate A: monotonic clock + TCP/UDP/HTTP deadlines + sys.mem_stats + Prometheus gauges
                p_dir = plates / "diag_probe"
                (p_dir / ".trn").mkdir(parents=True)
                diag_deps = (
                    "## Dependencies\n"
                    "- `std/core` (allow: `pure`)\n"
                    "- `std/alloc` (allow: `alloc`)\n"
                    "- `std/time` (allow: `clock`)\n"
                    "- `std/io` (allow: `alloc, io`)\n"
                    "- `std/net` (allow: `alloc, fs, net`)\n"
                    "- `std/http` (allow: `alloc, clock, fs, http, net`)\n"
                    "- `ext/otel` (allow: `alloc, async, io`)\n"
                    "- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)\n\n"
                )
                (p_dir / "_plate.trn.v.md").write_text(
                    "# diag_probe\n\n## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n\n"
                    + diag_deps
                    + "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 4 MB\n- Fuel: <= 10,000,000\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (p_dir / "main.trn.v.md").write_text(
                    "# diag_probe/main\n\n## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n\n"
                    + diag_deps
                    + "## Behavior\n\n### `main(args: string) -> int`\n- Unchecked: `integration test fixture`\n\nRuns monotonic clock, socket deadline, and mem_stats checks.\n",
                    encoding="utf-8",
                )
                (p_dir / ".trn" / "main.trn").write_text(
                    f"""(module diag_probe/main
  (use std/core/cursor as cur)
  (use std/alloc/str_buf as sb)
  (use std/time/clock as clk)
  (use std/io/sys as rsys)
  (use std/net/tcp as tcp)
  (use std/net/dns as dns)
  (use std/http/fetch as hf)
  (use ext/otel/metrics as omet)

  (fn main
    (params (ref _args bytes))
    (eff alloc async clock fs http io net rng)
    (ret i64)
    (body
      ; 1. Monotonic clock advances across sleep_ms
      (let t0 (call clk::mono_ns))
      (let m0 (call clk::mono_ms))
      (do (call clk::sleep_ms 30))
      (let t1 (call clk::mono_ns))
      (let el_ns (call clk::mono_elapsed_ns t0))
      (if (or (le t0 0) (lt t1 t0) (lt el_ns 15000000)) (then (ret 10)))
      (if (not (call clk::mono_deadline_reached m0 15)) (then (ret 11)))

      ; 2. Live HTTP request with explicit deadlines succeeds
      (let ok_r (call hf::request_timeout "GET" "http://127.0.0.1:{live_tcp_port}/ping" "" "" 1000 1000))
      (if (or (not (get ok_r ok)) (ne (get ok_r status) 200) (ne (len (get ok_r body)) 4)) (then (ret 12)))

      ; 3. Stalled TCP read deadline aborts cleanly (does not hang!)
      (let sfd (call tcp::connect_ip_timeout 2130706433 {silent_tcp_port} 1000))
      (if (lt sfd 0) (then (ret 13)))
      (let r_stalled (call tcp::read_timeout sfd 64 120))
      (do (call tcp::close sfd))
      (if (ne (len r_stalled) 0) (then (ret 14)))

      ; 4. Stalled HTTP server deadline aborts cleanly
      (let hung_r (call hf::request_timeout "GET" "http://127.0.0.1:{silent_tcp_port}/hang" "" "" 500 150))
      (if (get hung_r ok) (then (ret 15)))

      ; 5. Stalled UDP DNS timeout aborts cleanly
      (let dns_res (call dns::resolve_ipv4_via_timeout "timeout.test" 2130706433 {silent_udp_port} 120))
      (if (ne dns_res -1) (then (ret 16)))

      ; 6. sys.mem_stats tracks live OS heap + arena + peak RSS + open FDs and formats Prometheus gauges
      (let ms0 (call rsys::read_mem_stats))
      (let hb0 (get ms0 heap_live_bytes))
      (let hc0 (get ms0 heap_alloc_count))
      (if (or (not (get ms0 ok)) (le (get ms0 arena_cap_bytes) 1000000000) (le (get ms0 peak_rss_bytes) 0)
              (lt hb0 0) (lt hc0 0) (gt hb0 1000000000000) (gt hc0 1000000000))
        (then (ret 17)))
      (let_mut hbuf (host mem.alloc_bytes 1048576))
      (store_u8 hbuf 0 77)
      (store_u8 hbuf 1048575 88)
      (let ms1 (call rsys::read_mem_stats))
      (let hb1 (get ms1 heap_live_bytes))
      (let hc1 (get ms1 heap_alloc_count))
      (if (or (lt hb1 hb0) (lt hc1 hc0)
              (lt (sub hb1 hb0) 1048576)
              (ne (sub hc1 hc0) 1))
        (then (let _f (host mem.free_bytes hbuf)) (ret 18)))
      (let prom_sb (call sb::str_buf_new 512))
      (do (call omet::prom_push_runtime_metrics prom_sb))
      (let prom (call sb::str_buf_finish prom_sb))
      (let freed (host mem.free_bytes hbuf))
      (let ms2 (call rsys::read_mem_stats))
      (if (or (ne freed 1)
              (ne (get ms2 heap_live_bytes) hb0)
              (ne (get ms2 heap_alloc_count) hc0))
        (then (ret 19)))
      (do (host io.write_bytes prom))
      (do (host io.write_bytes "DIAG_RUNTIME_OK"))
      (ret 0)))
)
""",
                    encoding="utf-8",
                )

                run_cmd([self.terrane, "verify", "plates/diag_probe/main.trn.v.md", "--no-cache"], cwd=ws)
                bin_a = ws / exe("diag_probe_bin")
                run_cmd([self.terrane, "build", "diag_probe", "--native", "--no-cache", "-o", str(bin_a)], cwd=ws)
                t0 = time.monotonic()
                res_a = run_cmd([str(bin_a)], cwd=ws, timeout=15)
                dt_a = time.monotonic() - t0
                out_a = res_a.stdout.decode("utf-8", errors="replace")
                for needle in (
                    "process_arena_used_bytes ",
                    "process_heap_live_bytes ",
                    "process_resident_memory_peak_bytes ",
                    "process_open_fds ",
                    "DIAG_RUNTIME_OK",
                ):
                    assert needle in out_a, f"missing {needle!r} in diag_probe stdout:\n{out_a}"
                assert dt_a < 10.0, f"socket deadlines took too long ({dt_a:.2f}s)"

                # Plate B: .rodata symbolicated panic backtrace + LLVM DWARF -g
                p_pan = plates / "panic_probe"
                (p_pan / ".trn").mkdir(parents=True)
                panic_deps = "## Dependencies\n- `std/time` (allow: `clock`)\n- `std/io` (allow: `alloc, io`)\n\n"
                (p_pan / "_plate.trn.v.md").write_text(
                    "# panic_probe\n\n## Permissions\n- Only: `alloc, clock, io`\n\n"
                    + panic_deps
                    + "## Limits\n- Wasm size: <= 64 KB\n- Memory: <= 1 MB\n- Fuel: <= 1,000,000\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (p_pan / "main.trn.v.md").write_text(
                    "# panic_probe/main\n\n## Permissions\n- Only: `alloc, clock, io`\n\n"
                    + panic_deps
                    + "## Behavior\n\n### `main(args: string) -> int`\n- Unchecked: `integration test fixture`\n\nTriggers a nested panic backtrace.\n",
                    encoding="utf-8",
                )
                (p_pan / ".trn" / "main.trn").write_text(
                    """(module panic_probe/main
  (use std/time/clock as clk)
  (use std/io/sys as rsys)

  (fn inner_crash_frame
    (params (val tag i64))
    (eff alloc clock io)
    (ret i64)
    (body
      (let _t (call clk::mono_ns))
      (let _ms (call rsys::read_mem_stats))
      (if (eq tag 42)
        (then (do (call rsys::panic "invariant boom"))))
      (ret tag)))

  (fn outer_caller_frame
    (params (val x i64))
    (eff alloc clock io)
    (req (le x 1000))
    (ret i64)
    (body
      (ret (call inner_crash_frame (add x 1)))))

  (fn main
    (params (ref _args bytes))
    (eff alloc clock io)
    (ret i64)
    (body
      (ret (call outer_caller_frame 41))))
)
""",
                    encoding="utf-8",
                )

                run_cmd([self.terrane, "verify", "plates/panic_probe/main.trn.v.md", "--no-cache"], cwd=ws)
                bin_b = ws / exe("panic_probe_bin")
                run_cmd([self.terrane, "build", "panic_probe", "--native", "--no-cache", "-o", str(bin_b)], cwd=ws)
                pres = subprocess.run([str(bin_b)], cwd=ws, capture_output=True, timeout=10)
                assert pres.returncode == 101, f"expected exit 101 from sys.panic, got {pres.returncode}; stderr={pres.stderr!r}"
                err_txt = pres.stderr.decode("utf-8", errors="replace")
                for needle in ("panic: invariant boom", "stack backtrace:", "inner_crash_frame", "outer_caller_frame", "main"):
                    assert needle in err_txt, f"missing {needle!r} in native panic backtrace:\n{err_txt}"

                # Cross-compile panic_probe & diag_probe across all 4 native targets
                for tgt, fname, magic in [
                    ("linux-x86_64", "pp_lin64", b"\x7fELF"),
                    ("linux-arm64", "pp_arm64", b"\x7fELF"),
                    ("macos-arm64", "pp_mac64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", "pp_win64.exe", b"MZ"),
                ]:
                    out_p = ws / fname
                    run_cmd([self.terrane, "build", "panic_probe", "--target", tgt, "--no-cache", "-o", str(out_p)], cwd=ws)
                    assert out_p.read_bytes()[:4].startswith(magic), f"bad magic for {tgt}"

                # Verify --target llvm emits valid DWARF -g metadata and compiles/runs cleanly with clang -O2 -g
                ll_path = ws / "panic_probe.ll"
                run_cmd([self.terrane, "build", "panic_probe", "--target", "llvm", "--no-cache", "-o", str(ll_path)], cwd=ws)
                ll_txt = ll_path.read_text(encoding="utf-8")
                assert "!llvm.dbg.cu = !{!1}" in ll_txt and "!DISubprogram(" in ll_txt and "inner_crash_frame" in ll_txt
                clang = shutil.which("clang")
                if clang and platform.system() == "Linux":
                    ll_bin = ws / "panic_probe_llvm"
                    cres = run_cmd([clang, "-O2", "-g", "-Wno-override-module", str(ll_path), "-o", str(ll_bin)], cwd=ws)
                    assert b"ignoring invalid debug info" not in cres.stderr, f"invalid LLVM DWARF: {cres.stderr!r}"
                    lpres = subprocess.run([str(ll_bin)], cwd=ws, capture_output=True, timeout=10)
                    assert lpres.returncode == 101 and b"panic: invariant boom" in lpres.stderr
                    dd = shutil.which("llvm-dwarfdump")
                    if dd:
                        dres = run_cmd([dd, "--debug-info", str(ll_bin)], cwd=ws)
                        dtxt = dres.stdout.decode("utf-8", errors="replace")
                        assert 'DW_AT_producer\t("terrane")' in dtxt and 'DW_AT_name\t("main")' in dtxt
            finally:
                stop_ev.set()
                for c in held_conns:
                    try:
                        c.close()
                    except OSError:
                        pass
                silent_tcp.close()
                live_tcp.close()
                silent_udp.close()

    # 47. std/crypto + ext/auth live OS CSPRNG, Python hashlib/hmac interop, mock OIDC HTTP flow & 4-target build
    def test_std_crypto_and_ext_auth_interop(self) -> None:
        import base64
        import hashlib
        import hmac as py_hmac
        import re
        import urllib.parse

        # Pre-signed Ed25519 ID token (signed with RFC 8032 test1 seed, kid="ed-1", nonce="oidc-nonce-77")
        # Wait: our Terrane probe itself will sign the EdDSA ID token first or we serve a real OpenSSL ES256 ID token!
        es_id_token = (
            "eyJhbGciOiJFUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImVjLTEifQ."
            "eyJzdWIiOiJ1c2VyLWVjIiwiaXNzIjoiaHR0cHM6Ly9hdXRoLmV4YW1wbGUiLCJhdWQiOlsiYXBpIiwid2ViIl0sImV4cCI6MjAwMDAwMDAwMCwibmJmIjoxNzAwMDAwMDAwLCJub25jZSI6Im4tNDIifQ."
            "obcMz9KJow6ZX1AkB_agTiqgcX3j6fDUKGCGNow8QFF2BCfT8sXRW6Mzv2OMgU0ot3i95-PJ_Hr0tnCRVAs0uA"
        )
        jwks_payload = (
            '{"keys":['
            '{"kty":"OKP","crv":"Ed25519","alg":"EdDSA","kid":"ed-1","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"},'
            '{"kty":"EC","crv":"P-256","alg":"ES256","kid":"ec-1","x":"6oUuq9y0v5Ftq5_lpNpdw0Rk9e58xYSB_v2NEuXHFAQ","y":"uqP0ir9O1VHF3MJldhFeSpORGR_PBuejHsIo5GZ_s10"}'
            ']}'
        ).encode("utf-8")
        token_requests: list[dict[str, list[str]]] = []

        class MockOidcHandler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, format: str, *args: object) -> None:
                pass

            def do_GET(self) -> None:
                if self.path == "/.well-known/jwks.json":
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(jwks_payload)))
                    self.send_header("Connection", "close")
                    self.end_headers()
                    self.wfile.write(jwks_payload)
                else:
                    self.send_response(404)
                    self.send_header("Content-Length", "0")
                    self.send_header("Connection", "close")
                    self.end_headers()

            def do_POST(self) -> None:
                cl = int(self.headers.get("Content-Length", "0"))
                body = self.rfile.read(cl).decode("utf-8", errors="replace")
                if self.path == "/oauth/token":
                    form = urllib.parse.parse_qs(body)
                    token_requests.append(form)
                    resp_obj = {
                        "access_token": "at_live_987654",
                        "id_token": es_id_token,
                        "refresh_token": "rt_live_111",
                        "token_type": "Bearer",
                        "expires_in": 3600,
                    }
                    payload = json.dumps(resp_obj, separators=(",", ":")).encode("utf-8")
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(payload)))
                    self.send_header("Connection", "close")
                    self.end_headers()
                    self.wfile.write(payload)
                else:
                    self.send_response(404)
                    self.send_header("Content-Length", "0")
                    self.send_header("Connection", "close")
                    self.end_headers()

        oidc_srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), MockOidcHandler)
        oidc_port = oidc_srv.server_address[1]
        t_oidc = threading.Thread(target=oidc_srv.serve_forever, daemon=True)
        t_oidc.start()

        try:
            with tempfile.TemporaryDirectory(prefix="trn_crypto_auth_") as td:
                ws = Path(td)
                shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
                shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")
                probe = ws / "plates" / "auth_probe"
                (probe / ".trn").mkdir(parents=True)
                probe_deps = (
                    "## Dependencies\n"
                    "- `std/io` (allow: `alloc, io`)\n"
                    "- `std/crypto` (allow: `alloc, clock, rng`)\n"
                    "- `ext/auth` (allow: `alloc, clock, rng, fs, http, net`)\n\n"
                )
                (probe / "_plate.trn.v.md").write_text(
                    "# auth_probe\n\n"
                    "## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n"
                    + probe_deps
                    + "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 4 MB\n- Fuel: <= 2000000\n- Overflow: bv\n",
                    encoding="utf-8",
                )
                (probe / "main.trn.v.md").write_text(
                    "# auth_probe/main\n\n"
                    "## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n"
                    + probe_deps
                    + "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n\n"
                    "Exercises live CSPRNG, std/crypto interop, encrypted cookies, CSRF, and mock OIDC flow.\n",
                    encoding="utf-8",
                )
                (probe / ".trn" / "main.trn").write_text(
                    f"""(module auth_probe/main
  (use std/crypto/encoding as enc)
  (use std/crypto/rand as crand)
  (use std/crypto/ulid as ulid)
  (use std/crypto/mac as mac)
  (use std/crypto/kdf as kdf)
  (use std/crypto/sha512 as sha512)
  (use ext/auth/session as sess)
  (use ext/auth/csrf as csrf)
  (use ext/auth/oauth2 as oauth)

  (fn main
    (params)
    (eff alloc io clock rng fs http net)
    (ret i64)
    (body
      (let u1 (call crand::uuid_v4))
      (let u2 (call crand::uuid_v4))
      (if (call enc::ct_eq u1 u2) (then (ret 10)))
      (let ul (call ulid::ulid))
      (let tok (call crand::url_token 32))
      ; Live CSPRNG session seal/open + rotation
      (let sk1 "master-key-v1-0123456789abcdef")
      (let sk2 "master-key-v2-fedcba9876543210")
      (let scookie (call sess::session_seal sk1 "sid" "user=brad" 1750000000 3600))
      (let sopen (call sess::session_open_rotated sk2 sk1 "sid" scookie 1750000100))
      (if (or (not (get sopen ok)) (not (call enc::ct_eq (get sopen payload) "user=brad"))) (then (ret 11)))
      ; Live CSPRNG CSRF mint/verify
      (let ctok (call csrf::csrf_mint sk1 "sess-live-1" 1750000000))
      (if (not (call csrf::csrf_verify sk1 "sess-live-1" ctok 1750000050 3600)) (then (ret 12)))
      ; Live CSPRNG PKCE + OAuth2 token exchange + JWKS fetch + OIDC ID token verification
      (let pkce (call oauth::pkce_generate))
      (let ch_chk (call oauth::pkce_challenge_s256 (get pkce code_verifier)))
      (if (not (call enc::ct_eq ch_chk (get pkce code_challenge))) (then (ret 13)))
      (let st (call oauth::oauth2_generate_state))
      (if (not (call oauth::oauth2_validate_state st st)) (then (ret 14)))
      (let tres (call oauth::oauth2_exchange_code "http://127.0.0.1:{oidc_port}/oauth/token" "cli-app" "sec-1" "code-xyz" "https://app.test/cb" (get pkce code_verifier)))
      (if (or (not (get tres ok)) (not (call enc::ct_eq (get tres access_token) "at_live_987654"))) (then (ret 15)))
      (let jwks (call oauth::oidc_fetch_jwks "http://127.0.0.1:{oidc_port}/.well-known/jwks.json"))
      (if (eq (len jwks) 0) (then (ret 16)))
      (let idr (call oauth::oidc_verify_id_token (get tres id_token) jwks "https://auth.example" "api" "n-42" 1750000000 30))
      (if (not (get idr ok)) (then (ret 17)))
      (let idr_bad (call oauth::oidc_verify_id_token (get tres id_token) jwks "https://auth.example" "api" "wrong" 1750000000 30))
      (if (get idr_bad ok) (then (ret 18)))
      ; Print interop outputs for Python stdlib cross-verification
      (do (host io.write_bytes (call enc::hex_encode (call mac::hmac_sha256 "interop-key" "interop-msg"))))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes (call enc::hex_encode (call kdf::pbkdf2_hmac_sha256 "pass" "salt1234" 100 32))))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes (call enc::hex_encode (call kdf::blake2b "terrane-crypto" 32))))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes (call sha512::sha512_hex "terrane-crypto")))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes u1))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes ul))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes tok))
      (do (host io.write_bytes "\n"))
      (do (host io.write_bytes (get idr sub)))
      (do (host io.write_bytes "\n"))
      (ret 0)))
)
""",
                    encoding="utf-8",
                )
                bin_path = ws / exe("auth_probe")
                run_cmd([self.terrane, "build", "auth_probe", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)
                res = run_cmd([str(bin_path)], cwd=ws)
                lines = res.stdout.decode("utf-8").strip().splitlines()
                assert len(lines) == 8, f"expected 8 lines, got {lines!r}"
                assert lines[0] == py_hmac.new(b"interop-key", b"interop-msg", hashlib.sha256).hexdigest()
                assert lines[1] == hashlib.pbkdf2_hmac("sha256", b"pass", b"salt1234", 100, 32).hex()
                assert lines[2] == hashlib.blake2b(b"terrane-crypto", digest_size=32).hexdigest()
                assert lines[3] == hashlib.sha512(b"terrane-crypto").hexdigest()
                assert re.fullmatch(r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}", lines[4]), lines[4]
                assert re.fullmatch(r"[0-9A-HJKMNP-TV-Z]{26}", lines[5]), lines[5]
                assert len(base64.urlsafe_b64decode(lines[6] + "=" * ((-len(lines[6])) % 4))) == 32
                assert lines[7] == "user-ec"
                assert len(token_requests) == 1
                assert token_requests[0]["grant_type"] == ["authorization_code"]
                assert token_requests[0]["code"] == ["code-xyz"]
                assert len(token_requests[0]["code_verifier"][0]) == 43

                # Cross-compile auth_probe to all 4 native targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    out_t = ws / f"auth_probe_{tgt}"
                    run_cmd([self.terrane, "build", "auth_probe", "--target", tgt, "-o", str(out_t)], cwd=ws)
                    assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"
        finally:
            oidc_srv.shutdown()
            oidc_srv.server_close()

    def test_native_tls13_alpn_mtls_and_ipv6(self) -> None:
        import ssl

        # 1. Verify std/net & ext/tls unit tests natively
        run_cmd([self.terrane, "test", "plates/std/net"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/tls"], cwd=self.repo_root)

        openssl_bin = shutil.which("openssl")
        assert openssl_bin, "openssl CLI required for live TLS 1.3 interop test"

        # Check whether host OS supports IPv6 loopback (::1)
        has_ipv6 = False
        try:
            s6 = socket.socket(socket.AF_INET6, socket.SOCK_STREAM)
            s6.bind(("::1", 0))
            s6.close()
            has_ipv6 = True
        except OSError:
            has_ipv6 = False

        # 2. Local UDP mock AAAA DNS server answering v6.terrane.test -> 2001:db8::42
        dns_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        dns_sock.bind(("127.0.0.1", 0))
        dns_port = dns_sock.getsockname()[1]
        dns_sock.settimeout(0.2)
        stop_ev = threading.Event()

        def dns_loop() -> None:
            while not stop_ev.is_set():
                try:
                    pkt, addr = dns_sock.recvfrom(512)
                except socket.timeout:
                    continue
                except OSError:
                    break
                if len(pkt) < 12:
                    continue
                txid = pkt[:2]
                # Echo question and append compressed AAAA answer (2001:db8::42)
                q = pkt[12:]
                resp = (
                    txid
                    + b"\x81\x80\x00\x01\x00\x01\x00\x00\x00\x00"
                    + q
                    + b"\xc0\x0c\x00\x1c\x00\x01\x00\x00\x00\x3c\x00\x10"
                    + bytes.fromhex("20010db8000000000000000000000042")
                )
                dns_sock.sendto(resp, addr)

        t_dns = threading.Thread(target=dns_loop, daemon=True)
        t_dns.start()

        # 3. Generate CA + P-256 server cert + RSA-2048 server cert + Ed25519 server & client certs
        with tempfile.TemporaryDirectory(prefix="trn_tls13_") as td:
            ws = Path(td)
            certs = ws / "certs"
            certs.mkdir()

            def ossl(*a: str) -> None:
                subprocess.check_call([openssl_bin, *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

            ca_key, ca_crt = certs / "ca.key", certs / "ca.crt"
            ossl("genpkey", "-algorithm", "ED25519", "-out", str(ca_key))
            ossl(
                "req", "-new", "-x509", "-key", str(ca_key),
                "-subj", "/CN=Terrane Interop Root CA", "-days", "365",
                "-addext", "basicConstraints=critical,CA:TRUE",
                "-out", str(ca_crt),
            )
            ext_srv = certs / "srv.ext"
            ext_srv.write_text(
                "basicConstraints=CA:FALSE\n"
                "subjectAltName=DNS:localhost,IP:127.0.0.1,IP:::1\n",
                encoding="utf-8",
            )
            ext_cli = certs / "cli.ext"
            ext_cli.write_text(
                "basicConstraints=CA:FALSE\n"
                "extendedKeyUsage=clientAuth\n",
                encoding="utf-8",
            )

            # ECDSA P-256 server cert (for Python OpenSSL TLS 1.3 AES-128-GCM server)
            p256_key, p256_csr, p256_crt = certs / "p256.key", certs / "p256.csr", certs / "p256.crt"
            ossl("ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", str(p256_key))
            ossl("req", "-new", "-key", str(p256_key), "-subj", "/CN=localhost", "-out", str(p256_csr))
            ossl("x509", "-req", "-in", str(p256_csr), "-CA", str(ca_crt), "-CAkey", str(ca_key),
                 "-CAcreateserial", "-days", "365", "-extfile", str(ext_srv), "-out", str(p256_crt))

            # RSA-2048 server cert (for Python OpenSSL TLS 1.3 ChaCha20-Poly1305 server)
            rsa_key, rsa_csr, rsa_crt = certs / "rsa.key", certs / "rsa.csr", certs / "rsa.crt"
            ossl("genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(rsa_key))
            ossl("req", "-new", "-key", str(rsa_key), "-subj", "/CN=localhost", "-out", str(rsa_csr))
            ossl("x509", "-req", "-in", str(rsa_csr), "-CA", str(ca_crt), "-CAkey", str(ca_key),
                 "-CAcreateserial", "-days", "365", "-extfile", str(ext_srv), "-out", str(rsa_crt))

            # Ed25519 server & client certs (for Terrane native TLS 1.3 mTLS server)
            ed_s_key, ed_s_csr, ed_s_crt = certs / "ed_srv.key", certs / "ed_srv.csr", certs / "ed_srv.crt"
            ossl("genpkey", "-algorithm", "ED25519", "-out", str(ed_s_key))
            ossl("req", "-new", "-key", str(ed_s_key), "-subj", "/CN=localhost", "-out", str(ed_s_csr))
            ossl("x509", "-req", "-in", str(ed_s_csr), "-CA", str(ca_crt), "-CAkey", str(ca_key),
                 "-CAcreateserial", "-days", "365", "-extfile", str(ext_srv), "-out", str(ed_s_crt))

            ed_c_key, ed_c_csr, ed_c_crt = certs / "ed_cli.key", certs / "ed_cli.csr", certs / "ed_cli.crt"
            ossl("genpkey", "-algorithm", "ED25519", "-out", str(ed_c_key))
            ossl("req", "-new", "-key", str(ed_c_key), "-subj", "/CN=client.terrane.test", "-out", str(ed_c_csr))
            ossl("x509", "-req", "-in", str(ed_c_csr), "-CA", str(ca_crt), "-CAkey", str(ca_key),
                 "-CAcreateserial", "-days", "365", "-extfile", str(ext_cli), "-out", str(ed_c_crt))

            # 4. Launch two Python SSL (OpenSSL) TLS 1.3 servers:
            #    (A) P-256 + AES-128-GCM + ALPN ["h2", "http/1.1"] + HTTP/1.1 keep-alive
            #    (B) RSA-2048 + ChaCha20-Poly1305 + HTTP/1.1
            ctx_aes = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx_aes.minimum_version = ssl.TLSVersion.TLSv1_3
            ctx_aes.maximum_version = ssl.TLSVersion.TLSv1_3
            ctx_aes.load_cert_chain(str(p256_crt), str(p256_key))
            ctx_aes.set_alpn_protocols(["h2", "http/1.1"])

            ctx_chacha = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            ctx_chacha.minimum_version = ssl.TLSVersion.TLSv1_3
            ctx_chacha.maximum_version = ssl.TLSVersion.TLSv1_3
            ctx_chacha.load_cert_chain(str(rsa_crt), str(rsa_key))
            ctx_chacha.set_alpn_protocols(["http/1.1"])

            aes_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            aes_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            aes_sock.bind(("127.0.0.1", 0))
            aes_sock.listen(16)
            aes_sock.settimeout(0.2)
            aes_port = aes_sock.getsockname()[1]

            chacha_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            chacha_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            chacha_sock.bind(("127.0.0.1", 0))
            chacha_sock.listen(16)
            chacha_sock.settimeout(0.2)
            chacha_port = chacha_sock.getsockname()[1]

            aes_ka_conns = 0
            aes_req_count = 0

            def serve_tls(lsock: socket.socket, ctx: ssl.SSLContext, is_aes: bool) -> None:
                nonlocal aes_ka_conns, aes_req_count
                while not stop_ev.is_set():
                    try:
                        raw_c, _ = lsock.accept()
                    except socket.timeout:
                        continue
                    except OSError:
                        break
                    try:
                        with ctx.wrap_socket(raw_c, server_side=True) as tls_c:
                            proto = tls_c.selected_alpn_protocol() or ""
                            if proto == "h2":
                                data = tls_c.recv(4096)
                                if data:
                                    tls_c.sendall(b"H2_ECHO:" + data)
                                continue
                            if is_aes:
                                aes_ka_conns += 1
                            while True:
                                buf = b""
                                while b"\r\n\r\n" not in buf:
                                    chunk = tls_c.recv(4096)
                                    if not chunk:
                                        break
                                    buf += chunk
                                if not buf:
                                    break
                                first = buf.split(b"\r\n", 1)[0].decode("ascii", "replace")
                                path = first.split(" ")[1] if len(first.split(" ")) >= 2 else "/"
                                if is_aes:
                                    aes_req_count += 1
                                if path == "/ka1":
                                    body = b"KEEPALIVE_ONE"
                                elif path == "/ka2":
                                    body = b"KEEPALIVE_TWO"
                                elif path == "/json":
                                    body = b'{"tls":"1.3","ok":true}'
                                elif path == "/rsa":
                                    body = b"RSA_PSS_OK"
                                else:
                                    body = b"OK"
                                ct = b"application/json" if path == "/json" else b"text/plain"
                                resp = (
                                    b"HTTP/1.1 200 OK\r\n"
                                    + b"Content-Type: " + ct + b"\r\n"
                                    + b"Content-Length: " + str(len(body)).encode() + b"\r\n"
                                    + b"Connection: keep-alive\r\n\r\n"
                                    + body
                                )
                                tls_c.sendall(resp)
                                if b"Connection: close" in buf:
                                    break
                    except OSError:
                        pass

            t_aes = threading.Thread(target=serve_tls, args=(aes_sock, ctx_aes, True), daemon=True)
            t_chacha = threading.Thread(target=serve_tls, args=(chacha_sock, ctx_chacha, False), daemon=True)
            t_aes.start()
            t_chacha.start()

            # 5. Build isolated workspace & Terrane TLS 1.3 + IPv6 probe binary
            try:
                for sub in ("core", "alloc", "time", "rand", "crypto", "net", "http", "compress", "json", "text"):
                    shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
                shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
                for sub in ("resilience", "tls", "http"):
                    shutil.copytree(self.repo_root / "plates" / "ext" / sub, ws / "plates" / "ext" / sub)
                shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", ws / "plates" / "ext" / "_plate.trn.v.md")

                probe = ws / "plates" / "tls_probe"
                (probe / ".trn").mkdir(parents=True)
                probe_deps = (
                    "## Dependencies\n"
                    "- `std/core` (allow: `pure`)\n"
                    "- `std/alloc` (allow: `alloc`)\n"
                    "- `std/net` (allow: `alloc, fs, net`)\n"
                    "- `std/http` (allow: `alloc, clock, fs, http, net`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                    "- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)\n\n"
                    "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 2 MB\n- Fuel: <= 2,000,000\n- Overflow: checked\n\n"
                )
                (probe / "_plate.trn.v.md").write_text(
                    "# tls_probe\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n" + probe_deps,
                    encoding="utf-8",
                )
                (probe / "main.trn.v.md").write_text(
                    "# tls_probe/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n"
                    + probe_deps
                    + "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )

                # Pick free ports for Terrane's native TLS 1.3 mTLS server and dual-stack IPv6 listener
                def free_port(family: int = socket.AF_INET) -> int:
                    s = socket.socket(family, socket.SOCK_STREAM)
                    s.bind(("::1" if family == socket.AF_INET6 else "127.0.0.1", 0))
                    p = s.getsockname()[1]
                    s.close()
                    return p

                mtls_port = free_port(socket.AF_INET)
                v6_port = free_port(socket.AF_INET6) if has_ipv6 else 0

                (probe / ".trn" / "main.trn").write_text(
                    f"""(module tls_probe/main
  (use std/core/cursor as cur)
  (use std/alloc/str_buf as sb)
  (use std/net/dns as dns)
  (use std/net/tcp as tcp)
  (use ext/tls/conn as tls)
  (use ext/tls/https as https)
  (use ext/http/client as hc)

  (fn run_server
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let ca_pem (host fs.read_bytes "certs/ca.crt"))
      (let srv_crt (host fs.read_bytes "certs/ed_srv.crt"))
      (let srv_key (host fs.read_bytes "certs/ed_srv.key"))
      (let c0 (call tls::tls_config_with_alpn (call tls::tls_config_default) "h2,http/1.1"))
      (let c1 (call tls::tls_config_with_ca_pem c0 ca_pem))
      (let c2 (call tls::tls_config_with_identity c1 srv_crt srv_key))
      (let cfg (call tls::tls_config_with_require_client_cert c2 true))
      (let packed_lfd (host net.tcp_listen 2130706433 port))
      (if (lt packed_lfd 0) (then (ret 40)))
      (let lfd (band packed_lfd 4294967295))
      (do (host io.write_bytes "READY\\n"))
      ; Accept 3 connections: (1) OpenSSL w/o client cert (must fail handshake),
      ; (2) Terrane mTLS client (ALPN h2), (3) OpenSSL mTLS client (ALPN http/1.1)
      (let_mut handled 0)
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i 3) (ge handled 0) (le handled i))) (decreases (sub 3 i)) (lt i 3)
        (let tc (call tls::tls_accept lfd cfg))
        (if (get tc ok)
          (then
            (let req (call tls::tls_read tc 4096))
            (if (gt (len req) 0)
              (then
                (let alpn (call tls::tls_alpn tc))
                (let rsb (call sb::str_buf_new 128))
                (do (call sb::str_buf_push_bytes rsb "MTLS_OK:"))
                (do (call sb::str_buf_push_bytes rsb alpn))
                (do (call sb::str_buf_push_bytes rsb ":"))
                (do (call sb::str_buf_push_bytes rsb req))
                (let _w1 (call tls::tls_write_all tc (call sb::str_buf_finish rsb)))
                (set handled (add handled 1))))
            (do (call tls::tls_close tc))))
        (set i (add i 1)))
      (do (call tcp::close lfd))
      (ret (select (eq handled 2) 0 41))))

  (fn run_dual_stack_server
    (params (val port i64))
    (eff alloc io net)
    (ret i64)
    (body
      (let lfd (call tcp::listen_dual_stack port))
      (if (lt lfd 0) (then (ret 50)))
      (do (host io.write_bytes "V6_READY\\n"))
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i 2))) (decreases (sub 2 i)) (lt i 2)
        (let cfd (call tcp::accept lfd))
        (if (lt cfd 0) (then (ret 51)))
        (let msg (call tcp::read cfd 1024))
        (let _w (call tcp::write_all cfd msg))
        (do (call tcp::close cfd))
        (set i (add i 1)))
      (do (call tcp::close lfd))
      (ret 0)))

  (fn run_client_checks
    (params)
    (eff alloc io clock rng fs http net)
    (ret i64)
    (body
      (let ca_pem (host fs.read_bytes "certs/ca.crt"))
      (let cli_crt (host fs.read_bytes "certs/ed_cli.crt"))
      (let cli_key (host fs.read_bytes "certs/ed_cli.key"))
      ; 1. Live UDP AAAA DNS resolution against local mock DNS server
      (let ip6 (call dns::resolve_ipv6_via_timeout "v6.terrane.test" 2130706433 {dns_port} 3000))
      (if (or (ne (len ip6) 16) (ne (load_u8 ip6 0) 32) (ne (load_u8 ip6 15) 66)) (then (ret 10)))
      ; 2. Persistent HTTPS/1.1 keep-alive (2 requests on 1 TLS 1.3 connection to OpenSSL P-256 server)
      (let cfg (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_pem))
      (let hc1 (call https::https_connect "127.0.0.1" {aes_port} cfg))
      (if (not (get hc1 ok)) (then (ret 11)))
      (let r1 (call https::https_request hc1 "GET" "/ka1" "" ""))
      (if (or (not (get r1 ok)) (ne (get r1 status) 200) (not (call cur::bytes_eq (get r1 body) "KEEPALIVE_ONE")))
        (then (ret 12)))
      (let r2 (call https::https_request hc1 "GET" "/ka2" "" ""))
      (if (or (not (get r2 ok)) (ne (get r2 status) 200) (not (call cur::bytes_eq (get r2 body) "KEEPALIVE_TWO")))
        (then (ret 13)))
      (do (call https::https_close hc1))
      ; 3. ALPN "h2" negotiation over TLS 1.3 with OpenSSL
      (let cfg_h2 (call tls::tls_config_with_alpn cfg "h2,http/1.1"))
      (let tc_h2 (call tls::tls_connect_with_config "127.0.0.1" {aes_port} cfg_h2))
      (if (or (not (get tc_h2 ok)) (not (call cur::bytes_eq (call tls::tls_alpn tc_h2) "h2"))) (then (ret 14)))
      (if (not (call tls::tls_write_all tc_h2 "ping-h2")) (then (ret 15)))
      (let h2_resp (call tls::tls_read tc_h2 1024))
      (if (not (call cur::bytes_eq h2_resp "H2_ECHO:ping-h2")) (then (ret 16)))
      (do (call tls::tls_close tc_h2))
      ; 4. ext/http/client native TLS 1.3 JSON GET (HTTP/1.1 mode against mock ALPN echo server)
      (let cli0 (call hc::client_with_ca_pem (call hc::client_new "https://127.0.0.1:{aes_port}") ca_pem))
      (let cli (call hc::client_with_http2 cli0 false))
      (let jres (call hc::client_get_json cli "/json"))
      (if (or (not (get jres ok)) (ne (get jres status) 200)) (then (ret 17)))
      ; 5. RSA-2048 RSA-PSS-SHA256 CertificateVerify interop against OpenSSL server
      (let r_rsa (call https::https_fetch "GET" "https://127.0.0.1:{chacha_port}/rsa" "" "" cfg))
      (if (or (not (get r_rsa ok)) (not (call cur::bytes_eq (get r_rsa body) "RSA_PSS_OK"))) (then (ret 18)))
      ; 6. Reject untrusted CA / wrong hostname
      (let bad_ca (call https::https_fetch "GET" "https://127.0.0.1:{aes_port}/ka1" "" "" (call tls::tls_config_with_ca_pem (call tls::tls_config_default) cli_crt)))
      (if (get bad_ca ok) (then (ret 19)))
      (do (host io.write_bytes "CLIENT_OK"))
      (ret 0)))

  (fn run_mtls_client
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let ca_pem (host fs.read_bytes "certs/ca.crt"))
      (let cli_crt (host fs.read_bytes "certs/ed_cli.crt"))
      (let cli_key (host fs.read_bytes "certs/ed_cli.key"))
      (let c0 (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_pem))
      (let c1 (call tls::tls_config_with_identity c0 cli_crt cli_key))
      (let c2 (call tls::tls_config_with_alpn c1 "h2,http/1.1"))
      (let tc (call tls::tls_connect_with_config "127.0.0.1" port c2))
      (if (or (not (get tc ok)) (not (call cur::bytes_eq (call tls::tls_alpn tc) "h2"))) (then (ret 20)))
      (if (not (call tls::tls_write_all tc "hello-mtls")) (then (ret 21)))
      (let r (call tls::tls_read tc 1024))
      (do (call tls::tls_close tc))
      (if (not (call cur::bytes_eq r "MTLS_OK:h2:hello-mtls")) (then (ret 22)))
      (do (host io.write_bytes "MTLS_CLIENT_OK"))
      (ret 0)))

  (fn main
    (params (ref args bytes))
    (eff alloc io clock rng fs http net)
    (ret i64)
    (body
      (if (call cur::bytes_eq args "server") (then (ret (call run_server {mtls_port}))))
      (if (call cur::bytes_eq args "mtls_client") (then (ret (call run_mtls_client {mtls_port}))))
      (if (call cur::bytes_eq args "v6_server") (then (ret (call run_dual_stack_server {v6_port}))))
      (ret (call run_client_checks))))
)
""",
                    encoding="utf-8",
                )

                bin_path = ws / exe("tls_probe")
                run_cmd([self.terrane, "build", "tls_probe", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)

                # Run client checks against OpenSSL P-256 & RSA-2048 servers + mock AAAA DNS
                res_cli = run_cmd([str(bin_path)], cwd=ws)
                assert res_cli.stdout == b"CLIENT_OK", f"tls client probe failed: {res_cli.stdout!r}"
                assert aes_ka_conns == 2, f"expected 2 HTTP/1.1 TLS connections (1 keep-alive + 1 client_get_json), got {aes_ka_conns}"
                assert aes_req_count == 3, f"expected 3 HTTPS requests (/ka1, /ka2, /json), got {aes_req_count}"

                # Launch Terrane native TLS 1.3 mTLS Server
                srv_proc = subprocess.Popen(
                    [str(bin_path), "server"],
                    cwd=ws,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                try:
                    assert srv_proc.stdout is not None
                    ready_line = srv_proc.stdout.readline()
                    assert ready_line.strip() == b"READY", f"mTLS server did not become ready: {ready_line!r}"

                    # (a) OpenSSL client WITHOUT client cert MUST fail mTLS handshake
                    ctx_no_cli = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
                    ctx_no_cli.minimum_version = ssl.TLSVersion.TLSv1_3
                    ctx_no_cli.load_verify_locations(str(ca_crt))
                    failed_no_cli = False
                    try:
                        with socket.create_connection(("127.0.0.1", mtls_port), timeout=3.0) as s:
                            with ctx_no_cli.wrap_socket(s, server_hostname="localhost") as ts:
                                ts.sendall(b"should-reject")
                                resp = ts.recv(1024)
                                if not resp:
                                    failed_no_cli = True
                    except OSError:
                        failed_no_cli = True
                    assert failed_no_cli, "mTLS server unexpectedly accepted client without certificate"

                    # (b) Terrane mTLS client <-> Terrane mTLS server (ALPN h2)
                    res_mc = run_cmd([str(bin_path), "mtls_client"], cwd=ws)
                    assert res_mc.stdout == b"MTLS_CLIENT_OK", f"mTLS client failed: {res_mc.stdout!r}"

                    # (c) OpenSSL mTLS client <-> Terrane mTLS server (ALPN http/1.1)
                    ctx_ossl_cli = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
                    ctx_ossl_cli.minimum_version = ssl.TLSVersion.TLSv1_3
                    ctx_ossl_cli.load_verify_locations(str(ca_crt))
                    ctx_ossl_cli.load_cert_chain(str(ed_c_crt), str(ed_c_key))
                    ctx_ossl_cli.set_alpn_protocols(["http/1.1"])
                    with socket.create_connection(("127.0.0.1", mtls_port), timeout=5.0) as s:
                        with ctx_ossl_cli.wrap_socket(s, server_hostname="localhost") as ts:
                            assert ts.selected_alpn_protocol() == "http/1.1", ts.selected_alpn_protocol()
                            ts.sendall(b"ossl-mtls")
                            got = ts.recv(1024)
                            assert got == b"MTLS_OK:http/1.1:ossl-mtls", f"unexpected mTLS echo: {got!r}"

                    srv_rc = srv_proc.wait(timeout=5.0)
                    assert srv_rc == 0, f"mTLS server exited with {srv_rc}: {srv_proc.stderr.read() if srv_proc.stderr else b''!r}"
                finally:
                    if srv_proc.poll() is None:
                        srv_proc.kill()
                        srv_proc.wait(timeout=3.0)

                # Dual-stack IPv6 listener check (accepts BOTH ::1 and 127.0.0.1 on one socket!)
                if has_ipv6 and v6_port > 0:
                    v6_proc = subprocess.Popen(
                        [str(bin_path), "v6_server"],
                        cwd=ws,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                    )
                    try:
                        assert v6_proc.stdout is not None
                        v6_ready = v6_proc.stdout.readline()
                        assert v6_ready.strip() == b"V6_READY", f"v6 server not ready: {v6_ready!r}"
                        with socket.create_connection(("::1", v6_port), timeout=3.0) as s6:
                            s6.sendall(b"HELLO_V6")
                            assert s6.recv(64) == b"HELLO_V6"
                        with socket.create_connection(("127.0.0.1", v6_port), timeout=3.0) as s4:
                            s4.sendall(b"HELLO_V4_MAPPED")
                            assert s4.recv(64) == b"HELLO_V4_MAPPED"
                        assert v6_proc.wait(timeout=5.0) == 0
                    finally:
                        if v6_proc.poll() is None:
                            v6_proc.kill()
                            v6_proc.wait(timeout=3.0)

                # Cross-compile tls_probe to all 4 native targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    out_t = ws / f"tls_probe_{tgt}"
                    run_cmd([self.terrane, "build", "tls_probe", "--target", tgt, "-o", str(out_t)], cwd=ws)
                    assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"
            finally:
                stop_ev.set()
                dns_sock.close()
                aes_sock.close()
                chacha_sock.close()
                t_dns.join(timeout=2.0)
                t_aes.join(timeout=2.0)
                t_chacha.join(timeout=2.0)

    def test_native_http2_hpack_h2c_and_alpn(self) -> None:
        """End-to-end RFC 7541 HPACK + RFC 9113 HTTP/2 test: h2c prior knowledge, Upgrade: h2c,
        TLS 1.3 ALPN 'h2', concurrent multiplexed out-of-order streams, >64 KB WINDOW_UPDATE
        flow control, response trailers, PING, RST_STREAM, automatic HTTP/1.1 fallback, and
        4-target cross-compilation."""
        import ssl

        # 1. Verify std/http native unit suites (including hpack_suite + h2_suite)
        run_cmd([self.terrane, "test", "plates/std/http"], cwd=self.repo_root)

        openssl_bin = shutil.which("openssl")
        assert openssl_bin is not None, "openssl binary required for TLS 1.3 ALPN h2 test"

        def pick_free_port() -> int:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind(("127.0.0.1", 0))
                return int(s.getsockname()[1])

        curl_bin = shutil.which("curl")
        curl_has_h2 = False
        curl_supports_ed25519_tls = False
        if curl_bin:
            cv = subprocess.run([curl_bin, "--version"], capture_output=True, text=True)
            curl_has_h2 = cv.returncode == 0 and ("HTTP2" in cv.stdout)
            curl_supports_ed25519_tls = cv.returncode == 0 and any(
                lib in cv.stdout for lib in ("OpenSSL", "GnuTLS", "BoringSSL")
            )

        with tempfile.TemporaryDirectory(prefix="trn_h2_") as td:
            ws = Path(td)
            for sub in ("core", "alloc", "text", "json", "io", "time", "rand", "compress", "crypto", "net", "http"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            for sub in ("resilience", "tls", "http"):
                shutil.copytree(self.repo_root / "plates" / "ext" / sub, ws / "plates" / "ext" / sub)
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", ws / "plates" / "ext" / "_plate.trn.v.md")

            # Generate ephemeral Ed25519 Root CA + localhost Leaf cert for TLS 1.3 ALPN "h2" & HTTP/1.1 fallback
            ca_key = ws / "ca.key"
            ca_crt = ws / "ca.crt"
            srv_key = ws / "srv.key"
            srv_csr = ws / "srv.csr"
            srv_crt = ws / "srv.crt"
            srv_ext = ws / "srv.ext"
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(ca_key)], cwd=ws)
            run_cmd(
                [
                    openssl_bin, "req", "-x509", "-new", "-key", str(ca_key),
                    "-days", "2", "-subj", "/CN=TerraneH2TestCA",
                    "-addext", "basicConstraints=critical,CA:TRUE",
                    "-addext", "keyUsage=critical,keyCertSign,cRLSign",
                    "-out", str(ca_crt),
                ],
                cwd=ws,
            )
            srv_ext.write_text(
                "basicConstraints=CA:FALSE\n"
                "keyUsage=digitalSignature\n"
                "extendedKeyUsage=serverAuth\n"
                "subjectAltName=DNS:localhost,IP:127.0.0.1\n",
                encoding="utf-8",
            )
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(srv_key)], cwd=ws)
            run_cmd(
                [openssl_bin, "req", "-new", "-key", str(srv_key), "-subj", "/CN=localhost", "-out", str(srv_csr)],
                cwd=ws,
            )
            run_cmd(
                [
                    openssl_bin, "x509", "-req", "-in", str(srv_csr),
                    "-CA", str(ca_crt), "-CAkey", str(ca_key), "-CAcreateserial",
                    "-days", "2", "-extfile", str(srv_ext), "-out", str(srv_crt),
                ],
                cwd=ws,
            )

            # Spin up a Python TLS 1.3 server advertising ONLY ALPN "http/1.1" to verify automatic fallback
            h1_conns = 0
            h1_lock = threading.Lock()
            h1_stop = threading.Event()
            h1_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            h1_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            h1_sock.bind(("127.0.0.1", 0))
            h1_sock.listen(8)
            h1_sock.settimeout(0.5)
            h1_port = int(h1_sock.getsockname()[1])

            h1_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            h1_ctx.minimum_version = ssl.TLSVersion.TLSv1_3
            h1_ctx.load_cert_chain(str(srv_crt), str(srv_key))
            h1_ctx.set_alpn_protocols(["http/1.1"])

            def serve_h1_tls() -> None:
                nonlocal h1_conns
                while not h1_stop.is_set():
                    try:
                        c, _ = h1_sock.accept()
                    except socket.timeout:
                        continue
                    except OSError:
                        return
                    try:
                        with h1_ctx.wrap_socket(c, server_side=True) as ts:
                            with h1_lock:
                                h1_conns += 1
                            ts.settimeout(5.0)
                            buf = b""
                            while b"\r\n\r\n" not in buf:
                                ch = ts.recv(4096)
                                if not ch:
                                    break
                                buf += ch
                            body = b'{"proto":"h1-fallback","ok":true}'
                            resp = (
                                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"
                                + f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
                                + body
                            )
                            ts.sendall(resp)
                            # Drain until client closes cleanly so peer close_notify never hits SIGPIPE on macOS
                            try:
                                ts.recv(64)
                            except OSError:
                                pass
                    except OSError:
                        pass

            t_h1 = threading.Thread(target=serve_h1_tls, daemon=True)
            t_h1.start()

            try:
                p_curl_h2c = pick_free_port()
                p_curl_upg = pick_free_port()
                p_mux_h2c = pick_free_port()
                p_tls_curl = pick_free_port()
                p_tls_cli = pick_free_port()

                proj = ws / "plates" / "h2_probe"
                (proj / ".trn").mkdir(parents=True)
                probe_deps = (
                    "## Dependencies\n"
                    "- `std/core` (allow: `pure`)\n"
                    "- `std/alloc` (allow: `alloc`)\n"
                    "- `std/net` (allow: `alloc, fs, net`)\n"
                    "- `std/http` (allow: `alloc, clock, fs, http, net`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                    "- `ext/http` (allow: `alloc, io, clock, rng, fs, http, net`)\n\n"
                    "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 4 MB\n- Fuel: <= 5,000,000\n"
                    "- Max fn branches: <= 60\n- Overflow: checked\n\n"
                )
                (proj / "_plate.trn.v.md").write_text(
                    "# h2_probe\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n" + probe_deps,
                    encoding="utf-8",
                )
                (proj / "main.trn.v.md").write_text(
                    "# h2_probe/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, http, net`\n\n"
                    + probe_deps
                    + "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\nRuns HTTP/2 client/server interop probes.\n",
                    encoding="utf-8",
                )
                (proj / ".trn" / "main.trn").write_text(
                    f"""(module h2_probe/main
  (use std/core/cursor as cur)
  (use std/alloc/str_buf as sb)
  (use std/net/tcp as tcp)
  (use std/http/server as srv)
  (use ext/tls/conn as tls)
  (use ext/http/h2_client as h2c)
  (use ext/http/h2_server as h2s)
  (use ext/http/client as hc)

  (fn make_big_body
    (params (val n i64))
    (eff alloc)
    (req (and (ge n 0) (le n 262144)))
    (ret bytes)
    (body
      (let b (alloc_bytes n))
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
        (store_u8 b i (add 65 (rem i 26)))
        (set i (add i 1)))
      (ret b)))

  ; Single-connection h2c server (handles both prior-knowledge h2c AND Upgrade: h2c!)
  (fn run_h2c_single
    (params (val port i64))
    (eff alloc io net)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 10)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let sc (call h2s::h2_accept_h2c lfd))
      (if (or (not (get sc ok)) (not (get sc is_h2)))
        (then (do (call tcp::close lfd)) (ret 11)))
      (let req (call h2s::h2_server_next_request sc))
      (if (not (get req ok))
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 12)))
      (let out (call sb::str_buf_new 128))
      (do (call sb::str_buf_push_bytes out "H2C:"))
      (do (call sb::str_buf_push_bytes out (get req method)))
      (do (call sb::str_buf_push_u8 out 58))
      (do (call sb::str_buf_push_bytes out (get req path)))
      (if (gt (len (get req body)) 0)
        (then
          (do (call sb::str_buf_push_u8 out 58))
          (do (call sb::str_buf_push_bytes out (get req body)))))
      (let ok_s (call h2s::h2_server_send_response sc (get req stream_id) 200
                  "content-type: text/plain\\nx-proto: h2" (call sb::str_buf_finish out) "x-trailer: verified"))
      ; Drain client SETTINGS ACK / GOAWAY / FIN before closing so kernel never emits TCP RST
      (let _eof (call h2s::h2_server_next_request sc))
      (do (call h2s::h2_server_close sc))
      (do (call tcp::close lfd))
      (ret (select ok_s 0 13))))

  ; Multiplexed + flow-control (>64 KB) + trailers + PING + RST_STREAM h2c server
  (fn run_h2c_mux_server
    (params (val port i64))
    (eff alloc io net)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 20)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let sc (call h2s::h2_accept_h2c lfd))
      (if (or (not (get sc ok)) (not (get sc is_h2)))
        (then (do (call tcp::close lfd)) (ret 21)))
      ; Receive 3 concurrent streams back-to-back before replying out-of-order (s3, s2, s1)
      (let r1 (call h2s::h2_server_next_request sc))
      (let r2 (call h2s::h2_server_next_request sc))
      (let r3 (call h2s::h2_server_next_request sc))
      (if (or (not (get r1 ok)) (not (get r2 ok)) (not (get r3 ok)))
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 22)))
      (let _o3 (call h2s::h2_server_send_response sc (get r3 stream_id) 200 "content-type: text/plain" (get r3 path) ""))
      (let _o2 (call h2s::h2_server_send_response sc (get r2 stream_id) 200 "content-type: text/plain" (get r2 path) ""))
      (let _o1 (call h2s::h2_server_send_response sc (get r1 stream_id) 200 "content-type: text/plain" (get r1 path) ""))
      ; Receive /big request -> send 100,000-byte payload (> 65,535 window) + gRPC trailers
      (let rbig (call h2s::h2_server_next_request sc))
      (if (not (get rbig ok))
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 23)))
      (let big (call make_big_body 100000))
      (let ok_b (call h2s::h2_server_send_response sc (get rbig stream_id) 200
                  "content-type: application/grpc" big "grpc-status: 0\\ngrpc-message: ok"))
      (if (not ok_b)
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 24)))
      ; Receive /rst request -> reply with RST_STREAM(CANCEL = 8)
      (let rrst (call h2s::h2_server_next_request sc))
      (if (not (get rrst ok))
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 25)))
      (let _rst (call h2s::h2_server_send_rst sc (get rrst stream_id) 8))
      (let _eof (call h2s::h2_server_next_request sc))
      (do (call h2s::h2_server_close sc))
      (do (call tcp::close lfd))
      (ret 0)))

  (fn run_h2c_mux_client
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let conn (call h2c::h2_connect_h2c "127.0.0.1" port 5000 10000))
      (if (or (not (get conn ok)) (not (get conn is_h2))) (then (ret 30)))
      ; 1. PING / PONG
      (if (not (call h2c::h2_ping conn "TRNPING8"))
        (then (do (call h2c::h2_close conn)) (ret 31)))
      ; 2. Send 3 concurrent multiplexed requests before reading any response
      (let s1 (call h2c::h2_send_request conn "GET" "/mux/1" "X-Stream: one" ""))
      (let s2 (call h2c::h2_send_request conn "GET" "/mux/2" "X-Stream: two" ""))
      (let s3 (call h2c::h2_send_request conn "GET" "/mux/3" "X-Stream: three" ""))
      (if (or (le s1 0) (le s2 0) (le s3 0))
        (then (do (call h2c::h2_close conn)) (ret 32)))
      ; Read in order s1, s2, s3 while server replies s3, s2, s1 (tests spooling!)
      (let resp1 (call h2c::h2_read_response conn s1))
      (let resp2 (call h2c::h2_read_response conn s2))
      (let resp3 (call h2c::h2_read_response conn s3))
      (if (or (not (get resp1 ok)) (not (call cur::bytes_eq (get resp1 body) "/mux/1")))
        (then (do (call h2c::h2_close conn)) (ret 33)))
      (if (or (not (get resp2 ok)) (not (call cur::bytes_eq (get resp2 body) "/mux/2")))
        (then (do (call h2c::h2_close conn)) (ret 34)))
      (if (or (not (get resp3 ok)) (not (call cur::bytes_eq (get resp3 body) "/mux/3")))
        (then (do (call h2c::h2_close conn)) (ret 35)))
      ; 3. 100,000-byte flow-controlled response + gRPC trailers
      (let rbig (call h2c::h2_request conn "POST" "/big" "Content-Type: application/grpc" "ping-req"))
      (if (or (not (get rbig ok)) (ne (get rbig status) 200) (ne (len (get rbig body)) 100000))
        (then (do (call h2c::h2_close conn)) (ret 36)))
      (if (or (ne (load_u8 (get rbig body) 0) 65) (ne (load_u8 (get rbig body) 99999) (add 65 (rem 99999 26))))
        (then (do (call h2c::h2_close conn)) (ret 37)))
      (let gs (call srv::header_value (get rbig trailers) "grpc-status"))
      (let gm (call srv::header_value (get rbig trailers) "grpc-message"))
      (if (or (not (call cur::bytes_eq gs "0")) (not (call cur::bytes_eq gm "ok")))
        (then (do (call h2c::h2_close conn)) (ret 38)))
      ; 4. RST_STREAM handling
      (let rrst (call h2c::h2_request conn "GET" "/rst" "" ""))
      (if (or (get rrst ok) (ne (get rrst rst_error) 8))
        (then (do (call h2c::h2_close conn)) (ret 39)))
      (do (call h2c::h2_close conn))
      (do (host io.write_bytes "H2C_MUX_OK"))
      (ret 0)))

  ; TLS 1.3 ALPN "h2" server (single connection)
  (fn run_tls_h2_single
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let cert (host fs.read_bytes "srv.crt"))
      (let key (host fs.read_bytes "srv.key"))
      (let cfg0 (call tls::tls_config_with_identity (call tls::tls_config_default) cert key))
      (let cfg (call tls::tls_config_with_alpn cfg0 "h2,http/1.1"))
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 40)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let sc (call h2s::h2_accept_tls lfd cfg))
      (if (or (not (get sc ok)) (not (get sc is_h2)))
        (then (do (call tcp::close lfd)) (ret 41)))
      (let req (call h2s::h2_server_next_request sc))
      (if (not (get req ok))
        (then (do (call h2s::h2_server_close sc)) (do (call tcp::close lfd)) (ret 42)))
      (let ok_s (call h2s::h2_server_send_response sc (get req stream_id) 200
                  "content-type: application/json" "{{\\"proto\\":\\"h2\\",\\"ok\\":true}}" ""))
      ; Drain client GOAWAY / close_notify before closing socket (avoids TCP RST / macOS SIGPIPE)
      (let _eof (call h2s::h2_server_next_request sc))
      (do (call h2s::h2_server_close sc))
      (do (call tcp::close lfd))
      (ret (select ok_s 0 43))))

  ; ext/http/client ALPN "h2" + zero-reconnect HTTP/1.1 fallback checks
  (fn run_tls_client_checks
    (params)
    (eff alloc io clock rng fs http net)
    (ret i64)
    (body
      (let ca (host fs.read_bytes "ca.crt"))
      ; (a) HTTPS against Terrane TLS 1.3 ALPN "h2" server
      (let c2_0 (call hc::client_new "https://localhost:{p_tls_cli}"))
      (let c2_1 (call hc::client_with_ca_pem c2_0 ca))
      (let c2 (call hc::client_with_retry c2_1 1 10 50 false))
      (let r2 (call hc::client_get_json c2 "/api/v2"))
      (if (or (not (get r2 ok)) (ne (get r2 status) 200)) (then (ret 50)))
      (if (not (call cur::bytes_eq (get r2 body) "{{\\"proto\\":\\"h2\\",\\"ok\\":true}}")) (then (ret 51)))
      ; (b) HTTPS against OpenSSL HTTP/1.1-only server -> zero-reconnect automatic fallback!
      (let c1_0 (call hc::client_new "https://localhost:{h1_port}"))
      (let c1_1 (call hc::client_with_ca_pem c1_0 ca))
      (let c1 (call hc::client_with_retry c1_1 1 10 50 false))
      (let r1 (call hc::client_get_json c1 "/api/v1"))
      (if (or (not (get r1 ok)) (ne (get r1 status) 200)) (then (ret 52)))
      (if (not (call cur::bytes_eq (get r1 body) "{{\\"proto\\":\\"h1-fallback\\",\\"ok\\":true}}")) (then (ret 53)))
      (do (host io.write_bytes "TLS_ALPN_AND_FALLBACK_OK"))
      (ret 0)))

  (fn main
    (params (ref args bytes))
    (eff alloc io clock rng fs http net)
    (ret i64)
    (body
      (if (call cur::bytes_eq args "srv_h2c_curl") (then (ret (call run_h2c_single {p_curl_h2c}))))
      (if (call cur::bytes_eq args "srv_h2c_upg") (then (ret (call run_h2c_single {p_curl_upg}))))
      (if (call cur::bytes_eq args "srv_h2c_mux") (then (ret (call run_h2c_mux_server {p_mux_h2c}))))
      (if (call cur::bytes_eq args "cli_h2c_mux") (then (ret (call run_h2c_mux_client {p_mux_h2c}))))
      (if (call cur::bytes_eq args "srv_tls_curl") (then (ret (call run_tls_h2_single {p_tls_curl}))))
      (if (call cur::bytes_eq args "srv_tls_cli") (then (ret (call run_tls_h2_single {p_tls_cli}))))
      (ret (call run_tls_client_checks))))
)
""",
                    encoding="utf-8",
                )

                bin_path = ws / exe("h2_probe")
                run_cmd([self.terrane, "build", "h2_probe", "--native", "--no-cache", "-o", str(bin_path)], cwd=ws)

                def start_server(mode: str) -> subprocess.Popen:
                    p = subprocess.Popen(
                        [str(bin_path), mode],
                        cwd=ws,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                    )
                    assert p.stdout is not None
                    rl = p.stdout.readline()
                    assert rl.strip() == b"READY", f"h2_probe {mode} not ready: {rl!r} stderr={p.stderr.read() if p.stderr else b''!r}"
                    return p

                # 2. Terrane h2_client <-> Terrane h2_server (PING, 3 concurrent out-of-order streams,
                #    100 KB WINDOW_UPDATE flow control, gRPC trailers, RST_STREAM)
                p_mux = start_server("srv_h2c_mux")
                try:
                    res_mux = run_cmd([str(bin_path), "cli_h2c_mux"], cwd=ws)
                    assert res_mux.stdout == b"H2C_MUX_OK", f"h2c mux client failed: {res_mux.stdout!r}"
                    assert p_mux.wait(timeout=5.0) == 0, f"srv_h2c_mux failed: {p_mux.stderr.read() if p_mux.stderr else b''!r}"
                finally:
                    if p_mux.poll() is None:
                        p_mux.kill()
                        p_mux.wait(timeout=3.0)

                # 3. Terrane ext/http/client ALPN "h2" <-> Terrane TLS 1.3 h2_server + HTTP/1.1 zero-reconnect fallback
                p_tc = start_server("srv_tls_cli")
                try:
                    res_tc = run_cmd([str(bin_path)], cwd=ws)
                    assert res_tc.stdout == b"TLS_ALPN_AND_FALLBACK_OK", f"tls alpn client failed: {res_tc.stdout!r}"
                    assert p_tc.wait(timeout=5.0) == 0, f"srv_tls_cli failed: {p_tc.stderr.read() if p_tc.stderr else b''!r}"
                    assert h1_conns == 1, f"expected exactly 1 TLS connection for HTTP/1.1 fallback (zero reconnect), got {h1_conns}"
                finally:
                    if p_tc.poll() is None:
                        p_tc.kill()
                        p_tc.wait(timeout=3.0)

                # 4. Live curl/nghttp2 interop (prior-knowledge h2c, Upgrade: h2c, and TLS 1.3 ALPN "h2")
                if curl_bin and curl_has_h2:
                    # (a) curl --http2-prior-knowledge POST
                    p_hc = start_server("srv_h2c_curl")
                    try:
                        c1 = subprocess.run(
                            [
                                curl_bin, "-sS", "--http2-prior-knowledge", "--max-time", "8",
                                "-X", "POST", "-d", "hello-h2c",
                                "-w", "\n%{http_version}",
                                f"http://127.0.0.1:{p_curl_h2c}/echo",
                            ],
                            capture_output=True,
                            text=True,
                        )
                        assert c1.returncode == 0, f"curl h2c prior knowledge failed: {c1.stderr!r}"
                        assert c1.stdout == "H2C:POST:/echo:hello-h2c\n2", f"unexpected curl h2c output: {c1.stdout!r}"
                        assert p_hc.wait(timeout=5.0) == 0
                    finally:
                        if p_hc.poll() is None:
                            p_hc.kill()
                            p_hc.wait(timeout=3.0)

                    # (b) curl --http2 cleartext Upgrade: h2c (101 Switching Protocols -> Stream 1)
                    p_hu = start_server("srv_h2c_upg")
                    try:
                        c2 = subprocess.run(
                            [
                                curl_bin, "-sS", "--http2", "--max-time", "8",
                                "-w", "\n%{http_version}",
                                f"http://127.0.0.1:{p_curl_upg}/upgrade",
                            ],
                            capture_output=True,
                            text=True,
                        )
                        assert c2.returncode == 0, f"curl Upgrade: h2c failed: {c2.stderr!r}"
                        assert c2.stdout == "H2C:GET:/upgrade\n2", f"unexpected curl upgrade output: {c2.stdout!r}"
                        assert p_hu.wait(timeout=5.0) == 0
                    finally:
                        if p_hu.poll() is None:
                            p_hu.kill()
                            p_hu.wait(timeout=3.0)

                    # (c) curl --http2 --cacert ... over real TLS 1.3 ALPN "h2" (requires OpenSSL/GnuTLS/BoringSSL for Ed25519 certs)
                    if not IS_WINDOWS and curl_supports_ed25519_tls:
                        p_ht = start_server("srv_tls_curl")
                        try:
                            c3 = subprocess.run(
                                [
                                    curl_bin, "-sS", "--http2", "--max-time", "8",
                                    "--cacert", str(ca_crt),
                                    "--resolve", f"localhost:{p_tls_curl}:127.0.0.1",
                                    "-w", "\n%{http_version}",
                                    f"https://localhost:{p_tls_curl}/alpn",
                                ],
                                capture_output=True,
                                text=True,
                            )
                            assert c3.returncode == 0, f"curl TLS ALPN h2 failed: {c3.stderr!r}"
                            assert c3.stdout == '{"proto":"h2","ok":true}\n2', f"unexpected curl TLS h2 output: {c3.stdout!r}"
                            assert p_ht.wait(timeout=5.0) == 0
                        finally:
                            if p_ht.poll() is None:
                                p_ht.kill()
                                p_ht.wait(timeout=3.0)

                # 5. Cross-compile h2_probe to all 4 native targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    out_t = ws / f"h2_probe_{tgt}"
                    run_cmd([self.terrane, "build", "h2_probe", "--target", tgt, "-o", str(out_t)], cwd=ws)
                    assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"
            finally:
                h1_stop.set()
                h1_sock.close()
                t_h1.join(timeout=2.0)

    def test_native_protobuf_and_grpc_e2e(self) -> None:
        """Suite #50: std/proto wire codec, ext/grpc (h2c + TLS 1.3 ALPN h2, unary + all 3 streaming modes,
        gzip/zstd, deadlines, W3C traceparent, Health, Reflection), and compile-time ## Grpc / .proto synthesis."""
        openssl_bin = shutil.which("openssl")
        assert openssl_bin, "openssl binary required for gRPC TLS 1.3 ALPN tests"

        # 1. Run native unit suites for plates/std/proto and plates/ext/grpc
        for target_plate in ("plates/std/proto", "plates/ext/grpc"):
            res = run_cmd([self.terrane, "test", target_plate], cwd=self.repo_root)
            assert b"test ok:" in res.stdout, f"terrane test {target_plate} failed:\n{res.stdout}\n{res.stderr}"

        proto_src = (
            'syntax = "proto3";\n'
            "package greeter;\n\n"
            "message HelloRequest {\n"
            "  string name = 1;\n"
            "  int64 count = 2;\n"
            "  sint64 delta = 3;\n"
            "  bool loud = 4;\n"
            "  fixed32 tag = 5;\n"
            "}\n\n"
            "message HelloReply {\n"
            "  string message = 1;\n"
            "  int64 seq = 2;\n"
            "}\n\n"
            "service Greeter {\n"
            "  rpc SayHello (HelloRequest) returns (HelloReply);\n"
            "  rpc StreamReplies (HelloRequest) returns (stream HelloReply);\n"
            "  rpc CollectNames (stream HelloRequest) returns (HelloReply);\n"
            "  rpc Chat (stream HelloRequest) returns (stream HelloReply);\n"
            "}\n"
        )

        with tempfile.TemporaryDirectory(prefix="trn_grpc_") as td:
            ws = Path(td)
            for sub in ("core", "alloc", "text", "json", "io", "time", "rand", "compress", "crypto", "net", "http", "proto"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            for sub in ("resilience", "tls", "http", "otel", "grpc"):
                shutil.copytree(self.repo_root / "plates" / "ext" / sub, ws / "plates" / "ext" / sub)
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", ws / "plates" / "ext" / "_plate.trn.v.md")

            # 2. Compile-time rejections: (a) path traversal in ## Grpc, (b) handler binding without ext/grpc dep
            bad_trav = ws / "plates" / "bad_trav"
            (bad_trav / ".trn").mkdir(parents=True)
            (bad_trav / "_plate.trn.v.md").write_text(
                "# bad_trav\n\n## Permissions\n- Only: `alloc`\n\n## Grpc\n- `../evil.proto`\n",
                encoding="utf-8",
            )
            (bad_trav / "main.trn.v.md").write_text(
                "# bad_trav/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_trav / ".trn" / "main.trn").write_text(
                "(module bad_trav/main (fn main (params (ref args bytes)) (eff alloc) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            r_trav = run_cmd([self.terrane, "build", "bad_trav", "--native", "-o", str(ws / exe("bad_trav"))], cwd=ws, expect_ok=False)
            assert r_trav.returncode != 0, "expected path-traversal .proto to be rejected"
            assert b"unsafe .proto" in (r_trav.stdout + r_trav.stderr)

            bad_dep = ws / "plates" / "bad_dep"
            (bad_dep / "proto").mkdir(parents=True)
            (bad_dep / ".trn").mkdir(parents=True)
            (bad_dep / "proto" / "greeter.proto").write_text(proto_src, encoding="utf-8")
            (bad_dep / "_plate.trn.v.md").write_text(
                "# bad_dep\n\n## Permissions\n- Only: `alloc`\n\n"
                "## Grpc\n- `proto/greeter.proto`\n- `greeter.Greeter/SayHello` -> `handlers::say_hello`\n",
                encoding="utf-8",
            )
            (bad_dep / "main.trn.v.md").write_text(
                "# bad_dep/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_dep / ".trn" / "main.trn").write_text(
                "(module bad_dep/main (fn main (params (ref args bytes)) (eff alloc) (ret i64) (body (ret 0))))\n",
                encoding="utf-8",
            )
            r_dep = run_cmd([self.terrane, "build", "bad_dep", "--native", "-o", str(ws / exe("bad_dep"))], cwd=ws, expect_ok=False)
            assert r_dep.returncode != 0, "expected handler binding without ext/grpc to be rejected"
            assert b"ext/grpc" in (r_dep.stdout + r_dep.stderr)

            # 3. Pure Only: alloc Plate with ## Grpc (capability-attenuated codecs only; zero net/fs!)
            pure_pb = ws / "plates" / "pure_pb"
            (pure_pb / "proto").mkdir(parents=True)
            (pure_pb / ".trn").mkdir(parents=True)
            (pure_pb / "proto" / "greeter.proto").write_text(proto_src, encoding="utf-8")
            (pure_pb / "_plate.trn.v.md").write_text(
                "# pure_pb\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n- `std/proto` (allow: `alloc`)\n\n"
                "## Grpc\n- `proto/greeter.proto`\n",
                encoding="utf-8",
            )
            (pure_pb / "main.trn.v.md").write_text(
                "# pure_pb/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n- `std/proto` (allow: `alloc`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (pure_pb / ".trn" / "main.trn").write_text(
                "(module pure_pb/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use std/proto/wire as pb)\n"
                "  (use pure_pb/grpc as gpb)\n"
                "  (fn main (params (ref args bytes)) (eff alloc io) (ret i64) (body\n"
                "    (let ub (call sb::str_buf_new 16))\n"
                "    (let _u (call pb::pb_put_varint ub 99 777))\n"
                "    (let unk (call sb::str_buf_finish ub))\n"
                "    (let req (new gpb::HelloRequest \"Terrane\" 42 -7 true 305419896 unk))\n"
                "    (let wire (call gpb::encode_HelloRequest req))\n"
                "    (let dec (call gpb::decode_HelloRequest wire))\n"
                "    (if (not (call cur::bytes_eq (get dec name) \"Terrane\")) (then (ret 10)))\n"
                "    (if (ne (get dec count) 42) (then (ret 11)))\n"
                "    (if (ne (get dec delta) -7) (then (ret 12)))\n"
                "    (if (not (get dec loud)) (then (ret 13)))\n"
                "    (if (ne (get dec tag) 305419896) (then (ret 14)))\n"
                "    (if (not (call cur::bytes_eq (get dec unknown_fields) unk)) (then (ret 15)))\n"
                "    (let wire2 (call gpb::encode_HelloRequest dec))\n"
                "    (if (not (call cur::bytes_eq wire wire2)) (then (ret 16)))\n"
                "    (do (host io.write_bytes wire))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            pure_bin = ws / exe("pure_pb")
            run_cmd([self.terrane, "build", "pure_pb", "--native", "--no-cache", "-o", str(pure_bin)], cwd=ws)
            pure_res = run_cmd([str(pure_bin)], cwd=ws)
            # Canonical Protobuf v3 wire encoding check:
            # field 1 string "Terrane": 0x0a 0x07 "Terrane"
            # field 2 varint 42: 0x10 0x2a
            # field 3 sint64 -7 (zigzag = 13): 0x18 0x0d
            # field 4 bool true: 0x20 0x01
            # field 5 fixed32 0x12345678: 0x2d 0x78 0x56 0x34 0x12
            # unknown field 99 varint 777: key=(99<<3)|0=792=(0x98,0x06), val=777=(0x89,0x06)
            expected_wire = (
                b"\x0a\x07Terrane"
                b"\x10\x2a"
                b"\x18\x0d"
                b"\x20\x01"
                b"\x2d\x78\x56\x34\x12"
                b"\x98\x06\x89\x06"
            )
            assert pure_res.stdout == expected_wire, f"protobuf wire mismatch: got {pure_res.stdout.hex()} expected {expected_wire.hex()}"

            # 4. Generate ephemeral Ed25519 Root CA + localhost cert for TLS 1.3 ALPN "h2" gRPC channel
            ca_key = ws / "ca.key"
            ca_crt = ws / "ca.crt"
            srv_key = ws / "srv.key"
            srv_csr = ws / "srv.csr"
            srv_crt = ws / "srv.crt"
            srv_ext = ws / "srv.ext"
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(ca_key)], cwd=ws)
            run_cmd(
                [
                    openssl_bin, "req", "-x509", "-new", "-key", str(ca_key),
                    "-days", "2", "-subj", "/CN=TerraneGrpcTestCA",
                    "-addext", "basicConstraints=critical,CA:TRUE",
                    "-addext", "keyUsage=critical,keyCertSign,cRLSign",
                    "-out", str(ca_crt),
                ],
                cwd=ws,
            )
            srv_ext.write_text(
                "basicConstraints=CA:FALSE\n"
                "keyUsage=digitalSignature\n"
                "extendedKeyUsage=serverAuth\n"
                "subjectAltName=DNS:localhost,IP:127.0.0.1\n",
                encoding="utf-8",
            )
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(srv_key)], cwd=ws)
            run_cmd([openssl_bin, "req", "-new", "-key", str(srv_key), "-subj", "/CN=localhost", "-out", str(srv_csr)], cwd=ws)
            run_cmd(
                [
                    openssl_bin, "x509", "-req", "-in", str(srv_csr),
                    "-CA", str(ca_crt), "-CAkey", str(ca_key), "-CAcreateserial",
                    "-days", "2", "-extfile", str(srv_ext), "-out", str(srv_crt),
                ],
                cwd=ws,
            )

            # 5. Full gRPC Plate `grpc_demo` with ## Grpc handler wiring (`handlers.trn` is Only: alloc!)
            def pick_free_port() -> int:
                with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                    s.bind(("127.0.0.1", 0))
                    return int(s.getsockname()[1])

            p_h2c = pick_free_port()
            p_tls = pick_free_port()
            demo = ws / "plates" / "grpc_demo"
            (demo / "proto").mkdir(parents=True)
            (demo / ".trn").mkdir(parents=True)
            (demo / "proto" / "greeter.proto").write_text(proto_src, encoding="utf-8")
            demo_deps = (
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `std/proto` (allow: `alloc`)\n"
                "- `std/net` (allow: `alloc, fs, net`)\n"
                "- `std/http` (allow: `alloc`)\n"
                "- `ext/otel` (allow: `alloc`)\n"
                "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                "- `ext/http` (allow: `alloc, clock, fs, net, rng`)\n"
                "- `ext/grpc` (allow: `alloc, clock, fs, net, rng`)\n\n"
                "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 4 MB\n- Fuel: <= 5,000,000\n"
                "- Max fn branches: <= 60\n- Overflow: checked\n\n"
            )
            (demo / "_plate.trn.v.md").write_text(
                "# grpc_demo\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, net`\n\n"
                + demo_deps
                + "## Grpc\n"
                "- `proto/greeter.proto`\n"
                "- `greeter.Greeter/SayHello` -> `handlers::say_hello`\n",
                encoding="utf-8",
            )
            (demo / "handlers.trn.v.md").write_text(
                "# grpc_demo/handlers\n\nPure alloc gRPC handler module.\n\n"
                "## Permissions\n- Only: `alloc`\n\n"
                "## Dependencies\n- `std/alloc` (allow: `alloc`)\n- `std/proto` (allow: `alloc`)\n\n"
                "## Limits\n- Wasm size: <= 320 KB\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `say_hello(req: grpc_demo/grpc::HelloRequest) -> grpc_demo/grpc::HelloReply`\n- Unchecked: `integration test fixture`\n\n"
                "Builds a typed HelloReply from HelloRequest.\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "handlers.trn").write_text(
                "(module grpc_demo/handlers\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use grpc_demo/grpc as gpb)\n"
                "  (fn say_hello\n"
                "    (params (ref req gpb::HelloRequest))\n"
                "    (eff alloc)\n"
                "    (ret gpb::HelloReply)\n"
                "    (body\n"
                "      (let out (call sb::str_buf_new 64))\n"
                "      (do (call sb::str_buf_push_bytes out (select (get req loud) \"HELLO \" \"hello \")))\n"
                "      (do (call sb::str_buf_push_bytes out (get req name)))\n"
                "      (ret (new gpb::HelloReply (call sb::str_buf_finish out) (add (get req count) (get req delta)) (alloc_bytes 0)))))\n"
                ")\n",
                encoding="utf-8",
            )
            (demo / "main.trn.v.md").write_text(
                "# grpc_demo/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, net`\n\n"
                + demo_deps
                + "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\nRuns gRPC E2E client & server modes.\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "main.trn").write_text(
                f"""(module grpc_demo/main
  (use std/core/cursor as cur)
  (use std/alloc/str_buf as sb)
  (use std/net/tcp as tcp)
  (use std/http/server as srv)
  (use ext/otel/context as otel)
  (use ext/tls/conn as tls)
  (use ext/grpc/frame as gf)
  (use ext/grpc/client as gcli)
  (use ext/grpc/server as gsrv)
  (use grpc_demo/grpc as gpb)
  (use grpc_demo/grpc_server as gdisp)

  (fn handle_call
    (params (mut gs gsrv::GrpcServerConn) (ref call gsrv::GrpcCall))
    (eff alloc net)
    (ret bool)
    (body
      (let m (get call method))
      (let sid (get call stream_id))
      ; Check server-streaming: 1 request -> 3 replies
      (if (call cur::bytes_eq m "/greeter.Greeter/StreamReplies")
        (then
          (let req (call gpb::decode_HelloRequest (get call payload)))
          (let fsb (call sb::str_buf_new 128))
          (let base_c (select (and (ge (get req count) -100000) (le (get req count) 100000)) (get req count) 0))
          (let_mut k 1)
          (while (inv (and (ge k 1) (le k 4))) (decreases (sub 4 k)) (le k 3)
            (let rep (new gpb::HelloReply (get req name) (add base_c k) (alloc_bytes 0)))
            (let _p (call gf::grpc_frames_push fsb (call gpb::encode_HelloReply rep) 0))
            (set k (add k 1)))
          (ret (call gsrv::grpc_server_send_stream gs sid (call sb::str_buf_finish fsb) 0 "" 0))))
      ; Check client-streaming: 3 requests -> 1 aggregated reply
      (if (call cur::bytes_eq m "/greeter.Greeter/CollectNames")
        (then
          (let nsb (call sb::str_buf_new 64))
          (let_mut sum_c 0)
          (let_mut off 0)
          (let_mut guard 0)
          (while (inv (and (ge off 0) (ge guard 0) (le guard 16) (ge sum_c 0) (le sum_c (mul guard 10000)))) (decreases (sub 16 guard)) (lt guard 16)
            (let fr (call gsrv::grpc_call_stream_next call off))
            (if (or (get fr eof) (not (get fr ok))) (then (break)))
            (let r (call gpb::decode_HelloRequest (get fr payload)))
            (if (lt (get fr next_off) 0) (then (break)))
            (if (gt guard 0) (then (do (call sb::str_buf_push_u8 nsb 44))))
            (do (call sb::str_buf_push_bytes nsb (get r name)))
            (let rc_c (select (and (ge (get r count) 0) (le (get r count) 10000)) (get r count) 0))
            (set sum_c (add sum_c rc_c))
            (set off (get fr next_off))
            (set guard (add guard 1)))
          (let wire (call gpb::encode_HelloReply (new gpb::HelloReply (call sb::str_buf_finish nsb) sum_c (alloc_bytes 0))))
          (ret (call gsrv::grpc_server_send_unary gs sid wire 0 "" 0))))
      ; Check bidirectional streaming: 3 requests -> 3 echoed replies
      (if (call cur::bytes_eq m "/greeter.Greeter/Chat")
        (then
          (let fsb (call sb::str_buf_new 128))
          (let_mut off 0)
          (let_mut guard 0)
          (while (inv (and (ge off 0) (ge guard 0) (le guard 16))) (decreases (sub 16 guard)) (lt guard 16)
            (let fr (call gsrv::grpc_call_stream_next call off))
            (if (or (get fr eof) (not (get fr ok))) (then (break)))
            (let r (call gpb::decode_HelloRequest (get fr payload)))
            (let rc_b (select (and (ge (get r count) -100000) (le (get r count) 100000)) (get r count) 0))
            (let rep (new gpb::HelloReply (get r name) (mul rc_b 10) (alloc_bytes 0)))
            (let _p (call gf::grpc_frames_push fsb (call gpb::encode_HelloReply rep) 0))
            (if (lt (get fr next_off) 0) (then (break)))
            (set off (get fr next_off))
            (set guard (add guard 1)))
          (ret (call gsrv::grpc_server_send_stream gs sid (call sb::str_buf_finish fsb) 0 "" 0))))
      ; Verify W3C traceparent propagation & metadata when x-check-trace is set
      (let chk (call srv::header_value (get call headers) "x-check-trace"))
      (if (call cur::bytes_eq chk "1")
        (then
          (let tc (get call trace))
          (let tid (call otel::format_trace_id tc))
          (if (or (not (get tc valid))
                  (not (call cur::bytes_eq tid "4bf92f3577b34da6a3ce929d0e0e4736"))
                  (ne (get call timeout_ms) 5000))
            (then (ret (call gsrv::grpc_server_send_error gs sid 3 "bad trace or timeout"))))))
      ; Delegate Health, Reflection, and SayHello to synthesized `grpc_server::grpc_dispatch`!
      (ret (call gdisp::grpc_dispatch gs call true))))

  (fn run_server_loop
    (params (mut gs gsrv::GrpcServerConn))
    (eff alloc net)
    (ret i64)
    (body
      (let_mut iters 0)
      (while (inv (and (ge iters 0) (le iters 64))) (decreases (sub 64 iters)) (lt iters 64)
        (let c (call gsrv::grpc_server_next_call gs))
        (if (get c eof) (then (break)))
        (if (not (get c ok)) (then (ret 19)))
        (if (not (call handle_call gs c)) (then (ret 18)))
        (set iters (add iters 1)))
      (ret 0)))

  (fn run_srv_h2c
    (params (val port i64))
    (eff alloc io net)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 10)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let gs (call gsrv::grpc_accept_h2c lfd))
      (if (not (get gs ok)) (then (do (call tcp::close lfd)) (ret 11)))
      (let rc (call run_server_loop gs))
      (do (call gsrv::grpc_server_close gs))
      (do (call tcp::close lfd))
      (ret rc)))

  (fn run_srv_tls
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let cert (host fs.read_bytes "srv.crt"))
      (let key (host fs.read_bytes "srv.key"))
      (let cfg0 (call tls::tls_config_with_identity (call tls::tls_config_default) cert key))
      (let cfg (call tls::tls_config_with_alpn cfg0 "h2"))
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 40)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let gs (call gsrv::grpc_accept_tls lfd cfg))
      (if (not (get gs ok)) (then (do (call tcp::close lfd)) (ret 41)))
      (let rc (call run_server_loop gs))
      (do (call gsrv::grpc_server_close gs))
      (do (call tcp::close lfd))
      (ret rc)))

  (fn run_cli_h2c
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let gc (call gcli::grpc_connect_h2c "127.0.0.1" port 5000 10000))
      (if (not (get gc ok)) (then (ret 20)))
      (let empty (alloc_bytes 0))
      ; 1. Synthesized typed unary stub: identity + W3C traceparent + grpc-timeout + custom metadata
      (let tctx (call otel::parse_traceparent "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"))
      (let o0 (call gcli::grpc_opts_with_timeout (call gcli::grpc_opts_default) 5000))
      (let o1 (call gcli::grpc_opts_with_metadata o0 "x-check-trace: 1"))
      (let o_id (call gcli::grpc_opts_with_trace o1 tctx))
      (let r1 (call gpb::call_SayHello gc (new gpb::HelloRequest "World" 10 -3 false 0 empty) o_id))
      (let v1 (get r1 value))
      (if (or (not (get r1 ok)) (ne (get r1 status_code) 0)
              (not (call cur::bytes_eq (get v1 message) "hello World"))
              (ne (get v1 seq) 7))
        (then (do (call gcli::grpc_close gc)) (ret 21)))
      ; 2. Unary with gzip compression (comp=1)
      (let o_gz (call gcli::grpc_opts_with_compression (call gcli::grpc_opts_default) 1))
      (let r2 (call gpb::call_SayHello gc (new gpb::HelloRequest "GzipUser" 100 5 true 0 empty) o_gz))
      (let v2 (get r2 value))
      (if (or (not (get r2 ok)) (not (call cur::bytes_eq (get v2 message) "HELLO GzipUser"))
              (ne (get v2 seq) 105))
        (then (do (call gcli::grpc_close gc)) (ret 22)))
      ; 3. Unary with zstd compression (comp=2)
      (let o_zs (call gcli::grpc_opts_with_compression (call gcli::grpc_opts_default) 2))
      (let r3 (call gpb::call_SayHello gc (new gpb::HelloRequest "ZstdUser" 50 -10 true 0 empty) o_zs))
      (let v3 (get r3 value))
      (if (or (not (get r3 ok)) (not (call cur::bytes_eq (get v3 message) "HELLO ZstdUser"))
              (ne (get v3 seq) 40))
        (then (do (call gcli::grpc_close gc)) (ret 23)))
      ; 4. Built-in gRPC Health Checking (overall, named service, unknown service)
      (if (ne (call gcli::grpc_health_check gc "") 1) (then (do (call gcli::grpc_close gc)) (ret 24)))
      (if (ne (call gcli::grpc_health_check gc "greeter.Greeter") 1) (then (do (call gcli::grpc_close gc)) (ret 25)))
      (if (ne (call gcli::grpc_health_check gc "unknown.Svc") -1) (then (do (call gcli::grpc_close gc)) (ret 26)))
      ; 5. Built-in gRPC Server Reflection
      (let svcs (call gcli::grpc_reflect_list_services gc))
      (if (not (call cur::bytes_eq svcs "greeter.Greeter")) (then (do (call gcli::grpc_close gc)) (ret 27)))
      ; 6. Server-streaming (1 req -> 3 replies)
      (let sreq (call gpb::encode_HelloRequest (new gpb::HelloRequest "stream" 20 0 false 0 empty)))
      (let sresp (call gcli::grpc_call_server_stream gc "/greeter.Greeter/StreamReplies" sreq (call gcli::grpc_opts_default)))
      (if (or (not (get sresp ok)) (ne (get sresp status_code) 0)) (then (do (call gcli::grpc_close gc)) (ret 28)))
      (let sf1 (call gcli::grpc_stream_next sresp 0))
      (let sf2 (call gcli::grpc_stream_next sresp (get sf1 next_off)))
      (let sf3 (call gcli::grpc_stream_next sresp (get sf2 next_off)))
      (let sf4 (call gcli::grpc_stream_next sresp (get sf3 next_off)))
      (if (or (not (get sf1 ok)) (not (get sf2 ok)) (not (get sf3 ok)) (not (get sf4 eof)))
        (then (do (call gcli::grpc_close gc)) (ret 29)))
      (let sv1 (call gpb::decode_HelloReply (get sf1 payload)))
      (let sv3 (call gpb::decode_HelloReply (get sf3 payload)))
      (if (or (ne (get sv1 seq) 21) (ne (get sv3 seq) 23))
        (then (do (call gcli::grpc_close gc)) (ret 30)))
      ; 7. Client-streaming (3 reqs -> 1 aggregated reply)
      (let csb (call sb::str_buf_new 128))
      (let _c1 (call gf::grpc_frames_push csb (call gpb::encode_HelloRequest (new gpb::HelloRequest "a" 1 0 false 0 empty)) 0))
      (let _c2 (call gf::grpc_frames_push csb (call gpb::encode_HelloRequest (new gpb::HelloRequest "b" 2 0 false 0 empty)) 0))
      (let _c3 (call gf::grpc_frames_push csb (call gpb::encode_HelloRequest (new gpb::HelloRequest "c" 3 0 false 0 empty)) 0))
      (let cresp (call gcli::grpc_call_client_stream gc "/greeter.Greeter/CollectNames" (call sb::str_buf_finish csb) (call gcli::grpc_opts_default)))
      (let cval (call gpb::decode_HelloReply (get cresp payload)))
      (if (or (not (get cresp ok)) (not (call cur::bytes_eq (get cval message) "a,b,c")) (ne (get cval seq) 6))
        (then (do (call gcli::grpc_close gc)) (ret 31)))
      ; 8. Bidirectional streaming (3 reqs -> 3 replies)
      (let bsb (call sb::str_buf_new 128))
      (let _b1 (call gf::grpc_frames_push bsb (call gpb::encode_HelloRequest (new gpb::HelloRequest "x" 4 0 false 0 empty)) 0))
      (let _b2 (call gf::grpc_frames_push bsb (call gpb::encode_HelloRequest (new gpb::HelloRequest "y" 5 0 false 0 empty)) 0))
      (let _b3 (call gf::grpc_frames_push bsb (call gpb::encode_HelloRequest (new gpb::HelloRequest "z" 6 0 false 0 empty)) 0))
      (let bresp (call gcli::grpc_call_bidi_stream gc "/greeter.Greeter/Chat" (call sb::str_buf_finish bsb) (call gcli::grpc_opts_default)))
      (let bf1 (call gcli::grpc_stream_next bresp 0))
      (let bf2 (call gcli::grpc_stream_next bresp (get bf1 next_off)))
      (let bf3 (call gcli::grpc_stream_next bresp (get bf2 next_off)))
      (let bv1 (call gpb::decode_HelloReply (get bf1 payload)))
      (let bv3 (call gpb::decode_HelloReply (get bf3 payload)))
      (if (or (not (get bresp ok)) (not (get bf3 ok))
              (ne (get bv1 seq) 40)
              (ne (get bv3 seq) 60))
        (then (do (call gcli::grpc_close gc)) (ret 32)))
      ; 9. Concurrent multiplexed unary RPCs (3 in-flight over ONE HTTP/2 channel!)
      (let defo (call gcli::grpc_opts_default))
      (let m1 (call gcli::grpc_send_raw gc "/greeter.Greeter/SayHello" (call gf::grpc_frame_encode (call gpb::encode_HelloRequest (new gpb::HelloRequest "m1" 1 0 false 0 empty)) 0) defo))
      (let m2 (call gcli::grpc_send_raw gc "/greeter.Greeter/SayHello" (call gf::grpc_frame_encode (call gpb::encode_HelloRequest (new gpb::HelloRequest "m2" 2 0 false 0 empty)) 0) defo))
      (let m3 (call gcli::grpc_send_raw gc "/greeter.Greeter/SayHello" (call gf::grpc_frame_encode (call gpb::encode_HelloRequest (new gpb::HelloRequest "m3" 3 0 false 0 empty)) 0) defo))
      (let mr1 (call gcli::grpc_read_raw gc m1 false 4194304))
      (let mr2 (call gcli::grpc_read_raw gc m2 false 4194304))
      (let mr3 (call gcli::grpc_read_raw gc m3 false 4194304))
      (let mv1 (call gpb::decode_HelloReply (get mr1 payload)))
      (let mv2 (call gpb::decode_HelloReply (get mr2 payload)))
      (let mv3 (call gpb::decode_HelloReply (get mr3 payload)))
      (if (or (not (get mr1 ok)) (not (get mr2 ok)) (not (get mr3 ok))
              (not (call cur::bytes_eq (get mv1 message) "hello m1"))
              (not (call cur::bytes_eq (get mv2 message) "hello m2"))
              (not (call cur::bytes_eq (get mv3 message) "hello m3")))
        (then (do (call gcli::grpc_close gc)) (ret 33)))
      ; 10. Trailers-Only UNIMPLEMENTED error (status 12)
      (let uerr (call gcli::grpc_call_unary gc "/greeter.Greeter/Missing" empty defo))
      (if (or (get uerr ok) (ne (get uerr status_code) 12)
              (not (call cur::bytes_eq (get uerr status_message) "method not implemented")))
        (then (do (call gcli::grpc_close gc)) (ret 34)))
      (do (call gcli::grpc_close gc))
      (do (host io.write_bytes "GRPC_H2C_ALL_OK"))
      (ret 0)))

  (fn run_cli_tls
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let ca (host fs.read_bytes "ca.crt"))
      (let cfg0 (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca))
      (let cfg (call tls::tls_config_with_alpn cfg0 "h2"))
      (let gc (call gcli::grpc_connect_tls "localhost" port cfg))
      (if (not (get gc ok)) (then (ret 50)))
      (let empty (alloc_bytes 0))
      (let r (call gpb::call_SayHello gc (new gpb::HelloRequest "TlsClient" 7 3 true 0 empty) (call gcli::grpc_opts_default)))
      (let rv (get r value))
      (if (or (not (get r ok)) (not (call cur::bytes_eq (get rv message) "HELLO TlsClient"))
              (ne (get rv seq) 10))
        (then (do (call gcli::grpc_close gc)) (ret 51)))
      (if (ne (call gcli::grpc_health_check gc "greeter.Greeter") 1)
        (then (do (call gcli::grpc_close gc)) (ret 52)))
      (if (not (call cur::bytes_eq (call gcli::grpc_reflect_list_services gc) "greeter.Greeter"))
        (then (do (call gcli::grpc_close gc)) (ret 53)))
      (do (call gcli::grpc_close gc))
      (do (host io.write_bytes "GRPC_TLS_H2_OK"))
      (ret 0)))

  (fn main
    (params (ref args bytes))
    (eff alloc io clock rng fs net)
    (ret i64)
    (body
      (if (call cur::bytes_eq args "srv_h2c") (then (ret (call run_srv_h2c {p_h2c}))))
      (if (call cur::bytes_eq args "cli_h2c") (then (ret (call run_cli_h2c {p_h2c}))))
      (if (call cur::bytes_eq args "srv_tls") (then (ret (call run_srv_tls {p_tls}))))
      (ret (call run_cli_tls {p_tls}))))
)
""",
                encoding="utf-8",
            )

            demo_bin = ws / exe("grpc_demo")
            run_cmd([self.terrane, "build", "grpc_demo", "--native", "--no-cache", "-o", str(demo_bin)], cwd=ws)

            def start_srv(mode: str) -> subprocess.Popen:
                p = subprocess.Popen([str(demo_bin), mode], cwd=ws, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                assert p.stdout is not None
                rl = p.stdout.readline()
                assert rl.strip() == b"READY", f"grpc_demo {mode} failed to start: {rl!r} stderr={p.stderr.read() if p.stderr else b''!r}"
                return p

            # 6. Run live h2c E2E (unary + gzip + zstd + traceparent + Health + Reflection + 3 streaming modes + mux + error)
            ph = start_srv("srv_h2c")
            try:
                rh = run_cmd([str(demo_bin), "cli_h2c"], cwd=ws)
                assert rh.stdout == b"GRPC_H2C_ALL_OK", f"cli_h2c failed: {rh.stdout!r} err={rh.stderr!r}"
                assert ph.wait(timeout=5.0) == 0, f"srv_h2c failed: {ph.stderr.read() if ph.stderr else b''!r}"
            finally:
                if ph.poll() is None:
                    ph.kill()
                    ph.wait(timeout=3.0)

            # 7. Run live TLS 1.3 ALPN "h2" E2E
            pt = start_srv("srv_tls")
            try:
                rt = run_cmd([str(demo_bin), "cli_tls"], cwd=ws)
                assert rt.stdout == b"GRPC_TLS_H2_OK", f"cli_tls failed: {rt.stdout!r} err={rt.stderr!r}"
                assert pt.wait(timeout=5.0) == 0, f"srv_tls failed: {pt.stderr.read() if pt.stderr else b''!r}"
            finally:
                if pt.poll() is None:
                    pt.kill()
                    pt.wait(timeout=3.0)

            # 8. Cross-compile grpc_demo to all 4 native targets
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                out_t = ws / f"grpc_demo_{tgt}"
                run_cmd([self.terrane, "build", "grpc_demo", "--target", tgt, "-o", str(out_t)], cwd=ws)
                assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"

    def test_native_streaming_sse_ws_and_static_assets(self) -> None:
        """Suite #51: Streaming HTTP/1.1 bodies, SSE server & client, RFC 7578 multipart/form-data,
        RFC 6455 WebSockets over ws:// and TLS 1.3 wss://, ext/pave/static (ETag/304, 206 Range,
        traversal rejection), and ## Assets (embed)/(disk)/(external) modes."""
        openssl_bin = shutil.which("openssl")
        assert openssl_bin, "openssl binary required for wss:// TLS 1.3 WebSocket tests"

        for target_plate in ("plates/ext/http", "plates/ext/pave"):
            res = run_cmd([self.terrane, "test", target_plate], cwd=self.repo_root)
            assert b"test ok:" in res.stdout, f"terrane test {target_plate} failed:\n{res.stdout}\n{res.stderr}"

        with tempfile.TemporaryDirectory(prefix="trn_stream_") as td:
            ws = Path(td)
            for sub in ("core", "alloc", "text", "json", "io", "time", "rand", "compress", "crypto", "fs", "net", "http", "html"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            for sub in ("resilience", "tls", "http", "pave"):
                shutil.copytree(self.repo_root / "plates" / "ext" / sub, ws / "plates" / "ext" / sub)
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", ws / "plates" / "ext" / "_plate.trn.v.md")

            # 1. Compile-time rejections for ## Assets modes: unknown mode, disk traversal, non-http external URL
            for idx, bad_line in enumerate([
                "- `/a/` <- `assets/` (bogus)",
                "- `/m/` <- `../escape/` (disk)",
                "- `/c/` <- `javascript:alert(1)` (external)",
            ]):
                bp = ws / "plates" / f"bad_asset_{idx}"
                (bp / ".trn").mkdir(parents=True)
                (bp / "_plate.trn.v.md").write_text(
                    f"# bad_asset_{idx}\n\n## Permissions\n- Only: `alloc`\n\n## Assets\n{bad_line}\n",
                    encoding="utf-8",
                )
                (bp / "main.trn.v.md").write_text(
                    f"# bad_asset_{idx}/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (bp / ".trn" / "main.trn").write_text(
                    f"(module bad_asset_{idx}/main (fn main (params (ref args bytes)) (eff alloc) (ret i64) (body (ret 0))))\n",
                    encoding="utf-8",
                )
                rb = run_cmd([self.terrane, "build", f"bad_asset_{idx}", "--native", "-o", str(ws / exe(f"bad_{idx}"))], cwd=ws, expect_ok=False)
                assert rb.returncode != 0, f"expected invalid ## Assets line to be rejected: {bad_line}"

            # 2. Generate ephemeral Ed25519 CA + localhost leaf cert for wss:// TLS 1.3 WebSocket test
            ca_key, ca_crt = ws / "ca.key", ws / "ca.crt"
            srv_key, srv_csr, srv_crt, srv_ext = ws / "srv.key", ws / "srv.csr", ws / "srv.crt", ws / "srv.ext"
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(ca_key)], cwd=ws)
            run_cmd(
                [
                    openssl_bin, "req", "-x509", "-new", "-key", str(ca_key),
                    "-days", "2", "-subj", "/CN=TerraneWsTestCA",
                    "-addext", "basicConstraints=critical,CA:TRUE",
                    "-addext", "keyUsage=critical,keyCertSign,cRLSign",
                    "-out", str(ca_crt),
                ],
                cwd=ws,
            )
            srv_ext.write_text(
                "basicConstraints=CA:FALSE\nkeyUsage=digitalSignature\n"
                "extendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n",
                encoding="utf-8",
            )
            run_cmd([openssl_bin, "genpkey", "-algorithm", "ED25519", "-out", str(srv_key)], cwd=ws)
            run_cmd([openssl_bin, "req", "-new", "-key", str(srv_key), "-subj", "/CN=localhost", "-out", str(srv_csr)], cwd=ws)
            run_cmd(
                [
                    openssl_bin, "x509", "-req", "-in", str(srv_csr),
                    "-CA", str(ca_crt), "-CAkey", str(ca_key), "-CAcreateserial",
                    "-days", "2", "-extfile", str(srv_ext), "-out", str(srv_crt),
                ],
                cwd=ws,
            )

            def pick_free_port() -> int:
                with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                    s.bind(("127.0.0.1", 0))
                    return int(s.getsockname()[1])

            p_http = pick_free_port()
            p_sse = pick_free_port()
            p_ws = pick_free_port()
            p_wss = pick_free_port()

            # 3. Build `stream_demo` with all 3 ## Assets modes: (embed), (disk), (external)
            demo = ws / "plates" / "stream_demo"
            (demo / "assets").mkdir(parents=True)
            (demo / "public_media").mkdir(parents=True)
            (demo / ".trn").mkdir(parents=True)
            (demo / "assets" / "app.css").write_text("body{color:#fff}", encoding="utf-8")

            # Place a 300 KB media file on disk in ws/public_media (served at runtime, NEVER embedded in binary!)
            disk_dir = ws / "public_media"
            disk_dir.mkdir(parents=True, exist_ok=True)
            disk_marker = b"TERRANE_RUNTIME_DISK_ONLY_MARKER_9876543210"
            media_bytes = disk_marker + bytes((i * 37 + 11) % 251 for i in range(300_000 - len(disk_marker)))
            (disk_dir / "clip.bin").write_bytes(media_bytes)
            (disk_dir / ".hidden").write_bytes(b"SECRET_DOTFILE")
            (ws / "secret.txt").write_bytes(b"OUTSIDE_SANDBOX_SECRET")
            # Also put a dummy file in demo/public_media to confirm (disk) does NOT embed compile-time files either
            (demo / "public_media" / "not_embedded.bin").write_bytes(disk_marker * 100)

            demo_deps = (
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `std/fs` (allow: `alloc, fs`)\n"
                "- `std/net` (allow: `alloc, fs, net`)\n"
                "- `std/http` (allow: `alloc, net`)\n"
                "- `std/crypto` (allow: `alloc, rng`)\n"
                "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                "- `ext/http` (allow: `alloc, clock, fs, net, rng`)\n"
                "- `ext/pave` (allow: `alloc, fs, net`)\n\n"
                "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 4 MB\n- Fuel: <= 5,000,000\n"
                "- Max fn branches: <= 60\n- Overflow: checked\n\n"
            )
            (demo / "_plate.trn.v.md").write_text(
                "# stream_demo\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, net`\n\n"
                + demo_deps
                + "## Assets\n"
                "- `/static/` <- `assets/` (embed)\n"
                "- `/media/` <- `public_media/` (disk)\n"
                "- `/cdn/` <- `https://cdn.example.com/v1/` (external)\n",
                encoding="utf-8",
            )
            (demo / "main.trn.v.md").write_text(
                "# stream_demo/main\n\n## Permissions\n- Only: `alloc, io, clock, rng, fs, net`\n\n"
                + demo_deps
                + "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\nRuns streaming HTTP/SSE/WS/static probes.\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "main.trn").write_text(
                f"""(module stream_demo/main
  (use std/core/cursor as cur)
  (use std/alloc/str_buf as sb)
  (use std/net/tcp as tcp)
  (use std/http/server as hs)
  (use std/http/serve as serve)
  (use ext/tls/conn as tls)
  (use ext/http/stream as st)
  (use ext/http/ws as ws)
  (use ext/pave/static as pstat)
  (use stream_demo/assets as ast)

  ; Verify ## Assets (embed), (disk), (external) URL & mount_root resolution
  (fn check_assets
    (params)
    (eff alloc io)
    (ret i64)
    (body
      (let u_emb (call ast::url "app.css"))
      (if (lt (call cur::index_of_slice u_emb 0 "/static/app.") 0) (then (ret 10)))
      (let u_ext (call ast::url "/cdn/hero.webp"))
      (if (not (call cur::bytes_eq u_ext "https://cdn.example.com/v1/hero.webp")) (then (ret 11)))
      (let u_dsk (call ast::url "/media/clip.bin"))
      (if (not (call cur::bytes_eq u_dsk "/media/clip.bin")) (then (ret 12)))
      (if (not (call cur::bytes_eq (call ast::mount_root "/media/") "public_media")) (then (ret 13)))
      (if (not (call cur::bytes_eq (call ast::mount_root "/cdn/") "https://cdn.example.com/v1/")) (then (ret 14)))
      (let emb_env (call ast::serve u_emb ""))
      (if (ne (call hs::response_status emb_env) 200) (then (ret 15)))
      (do (host io.write_bytes "ASSETS_MODES_OK"))
      (ret 0)))

  ; Streaming HTTP/1.1 server: /upload (streaming body), /multipart, /media/* (ext/pave/static)
  (fn run_http_srv
    (params (val port i64))
    (eff alloc io fs net)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 20)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let_mut conns 0)
      (while (inv (and (ge conns 0) (le conns 12))) (decreases (sub 12 conns)) (lt conns 12)
        (let cfd (call serve::accept lfd))
        (if (lt cfd 0) (then (break)))
        (let req (call st::stream_read_headers cfd ""))
        (if (get req ok)
          (then
            (let tgt (get req target))
            (let hdrs (get req headers))
            (if (call cur::bytes_eq tgt "/upload")
              (then
                ; Stream body in 16 KB chunks without full-body RAM buffer; sum bytes & count chunks
                (let_mut total 0)
                (let_mut sum_b 0)
                (let_mut guard 0)
                (while (inv (and (ge guard 0) (le guard 512) (ge total 0) (le total (mul guard 16384)) (ge sum_b 0) (le sum_b 65520))) (decreases (sub 512 guard)) (lt guard 512)
                  (let ch (call st::stream_req_next_chunk req 16384))
                  (if (get ch eof) (then (break)))
                  (if (not (get ch ok)) (then (break)))
                  (let d (get ch data))
                  (let dn (len d))
                  (if (le dn 16384) (then (set total (add total dn))))
                  (let_mut i 0)
                  (while (inv (and (ge i 0) (le i dn) (ge sum_b 0) (le sum_b 65520))) (decreases (sub dn i)) (lt i dn)
                    (set sum_b (rem (add sum_b (load_u8 d i)) 65521))
                    (set i (add i 1)))
                  (set guard (add guard 1)))
                (let rsb (call sb::str_buf_new 64))
                (do (call sb::str_buf_push_bytes rsb "total="))
                (let _t1 (call sb::str_buf_push_u64 rsb total))
                (do (call sb::str_buf_push_bytes rsb ",sum="))
                (let _t2 (call sb::str_buf_push_u64 rsb sum_b))
                (let _w (call serve::write_envelope cfd (call hs::response 200 "text/plain" (call sb::str_buf_finish rsb)) false)))
              (elif (call cur::bytes_eq tgt "/multipart")
                (let body_sb (call sb::str_buf_new 256))
                (let_mut g2 0)
                (while (inv (and (ge g2 0) (le g2 64) (ge (get body_sb count) 0) (le (get body_sb count) (len (get body_sb data)))))
                  (decreases (sub 64 g2)) (lt g2 64)
                  (let ch (call st::stream_req_next_chunk req 16384))
                  (if (or (get ch eof) (not (get ch ok))) (then (break)))
                  (do (call sb::str_buf_push_bytes body_sb (get ch data)))
                  (set g2 (add g2 1)))
                (let body (call sb::str_buf_finish body_sb))
                (let bnd (call st::multipart_boundary (call hs::header_value (get req headers) "content-type")))
                (let p1 (call st::multipart_next_part body bnd 0))
                (let p2 (call st::multipart_next_part body bnd (get p1 next_off)))
                (let out (call sb::str_buf_new 128))
                (do (call sb::str_buf_push_bytes out (get p1 name)))
                (do (call sb::str_buf_push_u8 out 61))
                (do (call sb::str_buf_push_bytes out (get p1 data)))
                (do (call sb::str_buf_push_u8 out 59))
                (do (call sb::str_buf_push_bytes out (get p2 filename)))
                (do (call sb::str_buf_push_u8 out 61))
                (do (call sb::str_buf_push_bytes out (get p2 data)))
                (let _w (call serve::write_envelope cfd (call hs::response 200 "text/plain" (call sb::str_buf_finish out)) false)))
              (elif (call cur::bytes_eq tgt "/quit")
                (let _w (call serve::write_envelope cfd (call hs::response 200 "text/plain" "BYE") false))
                (do (call tcp::close cfd))
                (break))
              (else
                (let root_d (call ast::mount_root "/media/"))
                (let sc (call pstat::static_serve_file cfd root_d "/media/" tgt hdrs "public, max-age=60" false))
                (if (eq sc 0)
                  (then (let _w404 (call serve::write_envelope cfd (call hs::response 404 "text/plain" "no route") false))))))))
        (do (call tcp::close cfd))
        (set conns (add conns 1)))
      (do (call tcp::close lfd))
      (ret 0)))

  ; SSE server: sends 2 multi-line events + heartbeat comment + closes cleanly
  (fn run_sse_srv
    (params (val port i64))
    (eff alloc io net)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 30)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let cfd (call serve::accept lfd))
      (if (lt cfd 0) (then (do (call tcp::close lfd)) (ret 31)))
      (let req (call st::stream_read_headers cfd ""))
      (if (not (get req ok)) (then (do (call tcp::close cfd)) (do (call tcp::close lfd)) (ret 32)))
      (let sr (call st::sse_begin cfd "X-Stream: terrane-sse"))
      (let _c (call st::sse_send_comment sr "ping"))
      (let _e1 (call st::sse_send sr "post" "<div>hello\\nworld</div>" "1" 2500))
      (let _e2 (call st::sse_send sr "post" "second-event" "2" 0))
      (let _fin (call st::stream_resp_finish sr))
      ; Drain client FIN before closing to avoid TCP RST / macOS SIGPIPE
      (let _dr (call tcp::read cfd 64))
      (do (call tcp::close cfd))
      (do (call tcp::close lfd))
      (ret 0)))

  (fn run_sse_cli
    (params (val port i64))
    (eff alloc io fs net)
    (ret i64)
    (body
      (let sc (call st::sse_client_open "127.0.0.1" port "/events" "" 5000 5000))
      (if (not (get sc ok)) (then (ret 35)))
      (let c0 (call st::sse_client_next sc))
      (let e1 (call st::sse_client_next sc))
      (let e2 (call st::sse_client_next sc))
      (let e3 (call st::sse_client_next sc))
      (do (call st::sse_client_close sc))
      (if (or (not (get c0 ok)) (not (get e1 ok)) (not (get e2 ok)) (not (get e3 eof))) (then (ret 36)))
      (if (or (not (call cur::bytes_eq (get e1 event_name) "post"))
              (not (call cur::bytes_eq (get e1 data) "<div>hello\\nworld</div>"))
              (not (call cur::bytes_eq (get e1 id) "1"))
              (ne (get e1 retry_ms) 2500))
        (then (ret 37)))
      (if (or (not (call cur::bytes_eq (get e2 data) "second-event"))
              (not (call cur::bytes_eq (get e2 id) "2")))
        (then (ret 38)))
      (do (host io.write_bytes "SSE_E2E_OK"))
      (ret 0)))

  ; Full-duplex WebSocket echo loop (used for both ws:// and wss://)
  (fn ws_echo_loop
    (params (mut conn ws::WsConn))
    (eff alloc net rng)
    (ret i64)
    (body
      (let_mut i 0)
      (while (inv (and (ge i 0) (le i 16))) (decreases (sub 16 i)) (lt i 16)
        (let m (call ws::ws_recv conn 65536))
        (if (get m closed) (then (break)))
        (if (not (get m ok)) (then (ret 45)))
        (if (eq (get m opcode) ws::WS_OP_TEXT)
          (then (if (not (call ws::ws_send_text conn (get m data))) (then (ret 46))))
          (else (if (not (call ws::ws_send_binary conn (get m data))) (then (ret 47)))))
        (set i (add i 1)))
      (ret 0)))

  (fn run_ws_srv
    (params (val port i64))
    (eff alloc io net rng)
    (ret i64)
    (body
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 40)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let cfd (call serve::accept lfd))
      (if (lt cfd 0) (then (do (call tcp::close lfd)) (ret 41)))
      (let req (call st::stream_read_headers cfd ""))
      (if (or (not (get req ok)) (not (call ws::ws_is_upgrade_request (get req method) (get req headers))))
        (then (do (call tcp::close cfd)) (do (call tcp::close lfd)) (ret 42)))
      (let conn (call ws::ws_accept_upgrade cfd (get req headers) (call st::stream_req_leftover req) "chat"))
      (if (not (get conn ok)) (then (do (call tcp::close cfd)) (do (call tcp::close lfd)) (ret 43)))
      (let rc (call ws_echo_loop conn))
      (do (call ws::ws_close conn))
      (do (call tcp::close lfd))
      (ret rc)))

  (fn run_wss_srv
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let cert (host fs.read_bytes "srv.crt"))
      (let key (host fs.read_bytes "srv.key"))
      (let cfg (call tls::tls_config_with_identity (call tls::tls_config_default) cert key))
      (let packed (host net.tcp_listen 2130706433 port))
      (if (lt packed 0) (then (ret 60)))
      (let lfd (band packed 4294967295))
      (do (host io.write_bytes "READY\\n"))
      (let conn (call ws::ws_accept_tls lfd cfg ""))
      (if (not (get conn ok)) (then (do (call tcp::close lfd)) (ret 61)))
      (let rc (call ws_echo_loop conn))
      (do (call ws::ws_close conn))
      (do (call tcp::close lfd))
      (ret rc)))

  (fn run_ws_checks
    (params (mut conn ws::WsConn))
    (eff alloc net rng)
    (ret i64)
    (body
      ; 1. Text message echo
      (if (not (call ws::ws_send_text conn "hello-websocket")) (then (ret 51)))
      (let m1 (call ws::ws_recv conn 65536))
      (if (or (not (get m1 ok)) (ne (get m1 opcode) ws::WS_OP_TEXT)
              (not (call cur::bytes_eq (get m1 data) "hello-websocket")))
        (then (ret 52)))
      ; 2. Ping -> server auto-PONG (transparently skipped by ws_recv) + 16-bit extended binary echo (500 bytes)
      (if (not (call ws::ws_send_ping conn "hb1")) (then (ret 53)))
      (let bin (alloc_bytes 500))
      (let_mut bi 0)
      (while (inv (and (ge bi 0) (le bi 500))) (decreases (sub 500 bi)) (lt bi 500)
        (store_u8 bin bi (rem (mul bi 7) 251))
        (set bi (add bi 1)))
      (if (not (call ws::ws_send_binary conn bin)) (then (ret 54)))
      (let m2 (call ws::ws_recv conn 65536))
      (if (or (not (get m2 ok)) (ne (get m2 opcode) ws::WS_OP_BIN)
              (not (call cur::bytes_eq (get m2 data) bin)))
        (then (ret 55)))
      (let _cl (call ws::ws_send_close conn 1000 "done"))
      ; Read server's close reply before closing transport
      (let _mc (call ws::ws_recv conn 65536))
      (ret 0)))

  (fn run_ws_cli
    (params (val port i64))
    (eff alloc io fs net rng)
    (ret i64)
    (body
      (let conn (call ws::ws_connect "127.0.0.1" port "/ws" "Sec-WebSocket-Protocol: chat" 5000 5000))
      (if (not (get conn ok)) (then (ret 50)))
      (let rc (call run_ws_checks conn))
      (do (call ws::ws_close conn))
      (if (eq rc 0) (then (do (host io.write_bytes "WS_PLAIN_OK"))))
      (ret rc)))

  (fn run_wss_cli
    (params (val port i64))
    (eff alloc io clock fs net rng)
    (ret i64)
    (body
      (let ca (host fs.read_bytes "ca.crt"))
      (let cfg (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca))
      (let conn (call ws::ws_connect_tls "localhost" port "/wss" "" cfg))
      (if (not (get conn ok)) (then (ret 70)))
      (let rc (call run_ws_checks conn))
      (do (call ws::ws_close conn))
      (if (eq rc 0) (then (do (host io.write_bytes "WSS_TLS13_OK"))))
      (ret rc)))

  (fn main
    (params (ref args bytes))
    (eff alloc io clock rng fs net)
    (ret i64)
    (body
      (if (call cur::bytes_eq args "check_assets") (then (ret (call check_assets))))
      (if (call cur::bytes_eq args "srv_http") (then (ret (call run_http_srv {p_http}))))
      (if (call cur::bytes_eq args "srv_sse") (then (ret (call run_sse_srv {p_sse}))))
      (if (call cur::bytes_eq args "cli_sse") (then (ret (call run_sse_cli {p_sse}))))
      (if (call cur::bytes_eq args "srv_ws") (then (ret (call run_ws_srv {p_ws}))))
      (if (call cur::bytes_eq args "cli_ws") (then (ret (call run_ws_cli {p_ws}))))
      (if (call cur::bytes_eq args "srv_wss") (then (ret (call run_wss_srv {p_wss}))))
      (ret (call run_wss_cli {p_wss}))))
)
""",
                encoding="utf-8",
            )

            demo_bin = ws / exe("stream_demo")
            run_cmd([self.terrane, "build", "stream_demo", "--native", "--no-cache", "-o", str(demo_bin)], cwd=ws)

            # Verify (disk) assets were NOT embedded into the compiled executable!
            assert disk_marker not in demo_bin.read_bytes(), "disk-mode asset marker leaked into binary!"
            r_ast = run_cmd([str(demo_bin), "check_assets"], cwd=ws)
            assert r_ast.stdout == b"ASSETS_MODES_OK", f"check_assets failed: {r_ast.stdout!r} err={r_ast.stderr!r}"

            def start_srv(mode: str) -> subprocess.Popen:
                p = subprocess.Popen([str(demo_bin), mode], cwd=ws, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                assert p.stdout is not None
                rl = p.stdout.readline()
                assert rl.strip() == b"READY", f"stream_demo {mode} not ready: {rl!r} err={p.stderr.read() if p.stderr else b''!r}"
                return p

            def raw_http(port: int, payload: bytes) -> tuple[int, dict[str, str], bytes]:
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    s.sendall(payload)
                    chunks = []
                    while True:
                        d = s.recv(65536)
                        if not d:
                            break
                        chunks.append(d)
                raw = b"".join(chunks)
                head, _, body = raw.partition(b"\r\n\r\n")
                lines = head.decode("latin1").split("\r\n")
                status = int(lines[0].split(" ")[1])
                hdrs = {}
                for ln in lines[1:]:
                    if ":" in ln:
                        k, v = ln.split(":", 1)
                        hdrs[k.strip().lower()] = v.strip()
                return status, hdrs, body

            # 4. Streaming HTTP/1.1 bodies (Content-Length + chunked), multipart/form-data, and ext/pave/static
            p_h = start_srv("srv_http")
            try:
                # (a) 200 KB Content-Length streaming upload
                up_data = bytes((i * 13 + 5) % 251 for i in range(200_000))
                up_sum = sum(up_data) % 65521
                st1, _, b1 = raw_http(
                    p_http,
                    f"POST /upload HTTP/1.1\r\nHost: localhost\r\nContent-Length: {len(up_data)}\r\nConnection: close\r\n\r\n".encode()
                    + up_data,
                )
                assert st1 == 200 and b1 == f"total={len(up_data)},sum={up_sum}".encode(), f"CL upload failed: {st1} {b1!r}"

                # (b) 200 KB Transfer-Encoding: chunked streaming upload
                chunked_wire = bytearray(b"POST /upload HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n")
                for off in range(0, len(up_data), 25_000):
                    part = up_data[off : off + 25_000]
                    chunked_wire += f"{len(part):x}\r\n".encode() + part + b"\r\n"
                chunked_wire += b"0\r\n\r\n"
                st2, _, b2 = raw_http(p_http, bytes(chunked_wire))
                assert st2 == 200 and b2 == f"total={len(up_data)},sum={up_sum}".encode(), f"chunked upload failed: {st2} {b2!r}"

                # (c) RFC 7578 multipart/form-data upload
                mp = (
                    b"------WebKitTrn\r\nContent-Disposition: form-data; name=\"author\"\r\n\r\nBrad\r\n"
                    b"------WebKitTrn\r\nContent-Disposition: form-data; name=\"blob\"; filename=\"demo.txt\"\r\n"
                    b"Content-Type: text/plain\r\n\r\nTerraneMultipart!\r\n------WebKitTrn--\r\n"
                )
                st3, _, b3 = raw_http(
                    p_http,
                    f"POST /multipart HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary=----WebKitTrn\r\nContent-Length: {len(mp)}\r\nConnection: close\r\n\r\n".encode()
                    + mp,
                )
                assert st3 == 200 and b3 == b"author=Brad;demo.txt=TerraneMultipart!", f"multipart failed: {st3} {b3!r}"

                # (d) ext/pave/static: 200 full 300 KB streamed disk asset + ETag + Accept-Ranges
                st4, h4, b4 = raw_http(p_http, b"GET /media/clip.bin HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert st4 == 200 and b4 == media_bytes, f"static 200 failed: {st4} len={len(b4)}"
                assert h4.get("accept-ranges") == "bytes" and "etag" in h4, f"missing static headers: {h4}"
                etag = h4["etag"]

                # (e) 304 Not Modified via If-None-Match
                st5, _, b5 = raw_http(
                    p_http,
                    f"GET /media/clip.bin HTTP/1.1\r\nHost: localhost\r\nIf-None-Match: {etag}\r\nConnection: close\r\n\r\n".encode(),
                )
                assert st5 == 304 and b5 == b"", f"expected 304, got {st5} {b5!r}"

                # (f) 206 Partial Content (middle 100 KB slice + suffix 1024 B)
                st6, h6, b6 = raw_http(
                    p_http,
                    b"GET /media/clip.bin HTTP/1.1\r\nHost: localhost\r\nRange: bytes=100000-199999\r\nConnection: close\r\n\r\n",
                )
                assert st6 == 206 and h6.get("content-range") == f"bytes 100000-199999/{len(media_bytes)}"
                assert b6 == media_bytes[100000:200000], f"206 middle range mismatch: len={len(b6)}"

                st7, h7, b7 = raw_http(
                    p_http,
                    b"GET /media/clip.bin HTTP/1.1\r\nHost: localhost\r\nRange: bytes=-1024\r\nConnection: close\r\n\r\n",
                )
                assert st7 == 206 and b7 == media_bytes[-1024:], f"206 suffix mismatch: {st7} {h7}"

                # (g) 416 Range Not Satisfiable
                st8, h8, _ = raw_http(
                    p_http,
                    b"GET /media/clip.bin HTTP/1.1\r\nHost: localhost\r\nRange: bytes=999999-1000000\r\nConnection: close\r\n\r\n",
                )
                assert st8 == 416 and h8.get("content-range") == f"bytes */{len(media_bytes)}", f"expected 416: {st8} {h8}"

                # (h) 403 path traversal & dotfile rejection + 404 missing file
                st9, _, _ = raw_http(p_http, b"GET /media/..%2fsecret.txt HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert st9 == 403, f"expected 403 traversal, got {st9}"
                st10, _, _ = raw_http(p_http, b"GET /media/.hidden HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert st10 == 403, f"expected 403 dotfile, got {st10}"
                st11, _, _ = raw_http(p_http, b"GET /media/missing.bin HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert st11 == 404, f"expected 404 missing, got {st11}"
                raw_http(p_http, b"GET /quit HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                assert p_h.wait(timeout=5.0) == 0
            finally:
                if p_h.poll() is None:
                    p_h.kill()
                    p_h.wait(timeout=3.0)

            # 5. Live SSE server <-> Terrane SSE client
            p_s = start_srv("srv_sse")
            try:
                r_sse = run_cmd([str(demo_bin), "cli_sse"], cwd=ws)
                assert r_sse.stdout == b"SSE_E2E_OK", f"cli_sse failed: {r_sse.stdout!r} err={r_sse.stderr!r}"
                assert p_s.wait(timeout=5.0) == 0
            finally:
                if p_s.poll() is None:
                    p_s.kill()
                    p_s.wait(timeout=3.0)

            # 6. Live RFC 6455 WebSocket over cleartext ws://
            p_w = start_srv("srv_ws")
            try:
                r_ws = run_cmd([str(demo_bin), "cli_ws"], cwd=ws)
                assert r_ws.stdout == b"WS_PLAIN_OK", f"cli_ws failed: {r_ws.stdout!r} err={r_ws.stderr!r}"
                assert p_w.wait(timeout=5.0) == 0
            finally:
                if p_w.poll() is None:
                    p_w.kill()
                    p_w.wait(timeout=3.0)

            # 7. Live RFC 6455 WebSocket over pure-Terrane TLS 1.3 wss://
            p_wt = start_srv("srv_wss")
            try:
                r_wss = run_cmd([str(demo_bin), "cli_wss"], cwd=ws)
                assert r_wss.stdout == b"WSS_TLS13_OK", f"cli_wss failed: {r_wss.stdout!r} err={r_wss.stderr!r}"
                assert p_wt.wait(timeout=5.0) == 0
            finally:
                if p_wt.poll() is None:
                    p_wt.kill()
                    p_wt.wait(timeout=3.0)

            # 8. Cross-compile stream_demo to all 4 native targets
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                out_t = ws / f"stream_demo_{tgt}"
                run_cmd([self.terrane, "build", "stream_demo", "--target", tgt, "-o", str(out_t)], cwd=ws)
                assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"

    def test_example_skypulse_sse_and_browser_wasm(self) -> None:
        """Suite #52: ext/browser bridge + examples/skypulse (unified client.wasm with
        isomorphic radar SVG scrubbing + bidirectional JS <-> Terrane 3D word-cloud closure,
        Pave declarative SSE/HATEOAS /stream swaps, probe --mock, and 4-target cross-compilation)."""
        res_ww = run_cmd([self.terrane, "test", "plates/ext/browser"], cwd=self.repo_root)
        assert b"test ok:" in res_ww.stdout, f"ext/browser test failed:\n{res_ww.stdout}\n{res_ww.stderr}"

        # Verify unified client/app.trn.v.md emits deterministically and no checked-in assets/client.wasm remains
        assert not (self.repo_root / "examples" / "skypulse" / "assets" / "client.wasm").exists(), (
            "examples/skypulse/assets/client.wasm should not be checked in (auto-built from client/app.trn.v.md)"
        )
        with tempfile.TemporaryDirectory(prefix="trn_skypulse_") as td:
            out_dir = Path(td)
            re_client = out_dir / "app.wasm"
            run_cmd(
                [self.terrane, "emit", "examples/skypulse/client/app.trn.v.md", "-o", str(re_client), "--no-cache"],
                cwd=self.repo_root,
            )
            checked_client = re_client.read_bytes()
            assert checked_client.startswith(b"\x00asm\x01\x00\x00\x00") and len(checked_client) < 32768
            assert b"js.call" in checked_client and b"js.fn" in checked_client and b"__indirect_function_table" in checked_client

            # Verify client.wasm bidirectional JS <-> Terrane closure + SVG sparkline + Pave /stream fetch live in V8!
            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                bridge_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
                m_src = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', bridge_trn)
                assert m_src
                bridge_js = m_src.group(1).replace('\\"', '"').replace("\\n", "\n")
                ch = out_dir / "client_v8_test.mjs"
                ch.write_text(
                    "import fs from 'node:fs';\n"
                    "function mkEl(id) {\n"
                    "  const ls = {}, classes = new Set();\n"
                    "  return {\n"
                    "    id, textContent: '', innerHTML: '', outerHTML: '', value: id === '#lang-select' ? 'en' : '',\n"
                    "    attrs: {}, classes,\n"
                    "    setAttribute(k, v) { this.attrs[k] = v; }, getAttribute(k) { return this.attrs[k] ?? null; },\n"
                    "    classList: { add(c) { classes.add(c); }, remove(c) { classes.delete(c); } },\n"
                    "    addEventListener(ev, fn) { (ls[ev] = ls[ev] || []).push(fn); },\n"
                    "    dispatch(ev, e) { for (const fn of (ls[ev] || [])) fn(e || {}); },\n"
                    "    getBoundingClientRect() { return { left: 0, width: 100 }; },\n"
                    "  };\n"
                    "}\n"
                    "const els = {};\n"
                    "for (const id of ['#wasm-badge', '#burst-badge', '#conn-badge', '#conn-txt', '#pause-btn', '#radar-wrap', '#cloud-status', '#lang-select', '#spotlight-panel']) els[id] = mkEl(id);\n"
                    "const esHandlers = {};\n"
                    "globalThis.EventSource = class MockES {\n"
                    "  constructor(u) { this.url = u; }\n"
                    "  addEventListener(ev, fn) { (esHandlers[ev] = esHandlers[ev] || []).push(fn); }\n"
                    "  close() {}\n"
                    "};\n"
                    "const fetched = [];\n"
                    "globalThis.fetch = async (url, init) => {\n"
                    "  fetched.push({ url, init });\n"
                    "  return { ok: true, status: 200, headers: { get() { return null; } }, async text() { return '<section id=\"spotlight-panel\" pave-sse=\"/events?q=rust\">LOCKED</section>'; } };\n"
                    "};\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.document = { querySelector: (s) => els[s] || null, addEventListener() {} };\n"
                    "globalThis.history = { pushState() {} };\n"
                    f"{bridge_js}\n"
                    "let savedCb = null, lastLayout = '';\n"
                    f"const wasmBytes = new Uint8Array(fs.readFileSync({json.dumps(str(re_client))}));\n"
                    "const mod = await window.TerraneWasm.load(wasmBytes, {\n"
                    "  js: {\n"
                    "    bindWordCloud3D: (_sel, cb) => { savedCb = cb; return '3D ready'; },\n"
                    "    renderWordCloud3D: (layout) => { lastLayout = layout; return 'ok'; },\n"
                    "  }\n"
                    "});\n"
                    "function eq(a, b, m) { if (a !== b) { console.error('FAIL', m, a, '!==', b); process.exit(1); } }\n"
                    "eq(els['#wasm-badge'].textContent, 'Terrane Browser Wasm Active', 'wasm badge');\n"
                    "eq(els['#cloud-status'].textContent, '3D ready', 'mount status');\n"
                    "for (const fn of (esHandlers['series'] || [])) fn({ data: '10,20,30,40,80|5,8,12,15,30' });\n"
                    "if (!els['#radar-wrap'].innerHTML.includes('<svg')) { console.error('FAIL svg'); process.exit(1); }\n"
                    "eq(els['#burst-badge'].textContent, 'SURGE!', 'burst level');\n"
                    "for (const fn of (esHandlers['terms'] || [])) fn({ data: '#rust:12,#wasm:6,bsky.app:3' });\n"
                    "if (!lastLayout.includes('#rust|100|2|12')) { console.error('FAIL layout', lastLayout); process.exit(1); }\n"
                    "const r1 = savedCb('#rust');\n"
                    "eq(r1, 'Terrane closure locked: #rust (pick #1)', 'JS -> Terrane closure #1');\n"
                    "await new Promise((r) => setTimeout(r, 20));\n"
                    "eq(fetched.length, 1, 'closure fetched /stream');\n"
                    "eq(fetched[0].url, '/stream?q=%23rust&lang=en', 'closure url encoded');\n"
                    "if (!els['#spotlight-panel'].outerHTML.includes('LOCKED')) { console.error('FAIL swap'); process.exit(1); }\n"
                    "const r2 = savedCb('#wasm');\n"
                    "eq(r2, 'Terrane closure locked: #wasm (pick #2)', 'JS -> Terrane closure #2 persistent cap');\n"
                    "els['#pause-btn'].dispatch('click');\n"
                    "eq(els['#conn-txt'].textContent, 'PAUSED', 'pause toggle');\n"
                    "console.log('SKYPULSE_CLIENT_V8_OK');\n",
                    encoding="utf-8",
                )
                jcmd = [js_rt, str(ch)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(ch)]
                cres = run_cmd(jcmd, cwd=out_dir)
                assert cres.stdout.strip() == b"SKYPULSE_CLIENT_V8_OK", f"client.wasm V8 test failed: {cres.stdout!r} {cres.stderr!r}"

            bin_path = out_dir / exe("skypulse")
            run_cmd(
                [self.terrane, "build", "examples/skypulse", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=self.repo_root,
            )
            auto_wasm = self.repo_root / "examples" / "skypulse" / ".trn" / "build" / "client" / "app.wasm"
            assert auto_wasm.exists() and auto_wasm.read_bytes() == checked_client, (
                "auto-built examples/skypulse/.trn/build/client/app.wasm missing or out of sync"
            )

            # 1. CLI probe --mock
            rp = run_cmd([str(bin_path), "probe", "--mock"], cwd=self.repo_root)
            assert b"SkyPulse probe ok: events=25 posts=12" in rp.stdout, f"unexpected probe output: {rp.stdout!r}"

            # 2. Live serve --mock: GET /, GET /stream, GET /static/client.<hash>.wasm, GET /healthz, live SSE /events
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind(("127.0.0.1", 0))
                port = int(s.getsockname()[1])

            proc = subprocess.Popen(
                [str(bin_path), "serve", "--mock", "--host", "127.0.0.1", "--port", str(port)],
                cwd=self.repo_root,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                assert proc.stdout is not None
                banner = proc.stdout.readline()
                assert b"SkyPulse listening on http://127.0.0.1:" in banner, (
                    f"skypulse failed to start: {banner!r} err={proc.stderr.read() if proc.stderr else b''!r}"
                )

                def http_get(path: str) -> tuple[int, dict[str, str], bytes]:
                    with socket.create_connection(("127.0.0.1", port), timeout=5.0) as sock:
                        sock.sendall(f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n".encode())
                        chunks = []
                        while True:
                            d = sock.recv(65536)
                            if not d:
                                break
                            chunks.append(d)
                    raw = b"".join(chunks)
                    head, _, body = raw.partition(b"\r\n\r\n")
                    lines = head.decode("latin1").split("\r\n")
                    hdrs = {}
                    for ln in lines[1:]:
                        if ":" in ln:
                            k, v = ln.split(":", 1)
                            hdrs[k.strip().lower()] = v.strip()
                    return int(lines[0].split(" ")[1]), hdrs, body

                st_idx, _, html = http_get("/")
                assert st_idx == 200 and b"SkyPulse" in html and b"window.TerraneWasm=" in html
                assert b'pave-sse="/events?lang=all"' in html and b'pave-get="/stream"' in html
                assert b"SkyPulseWordCloud.createBridge()" not in html, (
                    "SkyPulse should boot app.wasm via @wasm module tag, not inline TerraneWasm.load"
                )
                m_tag = re.search(
                    rb'<script type="module" src="(/static/terrane\.boot\.[0-9a-f]{8}\.mjs)" '
                    rb'data-wasm="(/static/app\.[0-9a-f]{8}\.wasm)" '
                    rb'data-bridge="SkyPulseWordCloud\.createBridge"></script>',
                    html,
                )
                assert m_tag is not None, f"missing @wasm module tag in SkyPulse HTML"
                st_b, h_b, b_b = http_get(m_tag.group(1).decode())
                assert st_b == 200 and "javascript" in h_b.get("content-type", "")
                assert b"WebAssembly.instantiateStreaming" in b_b and b"export const load=" in b_b
                st_w, h_w, b_w = http_get(m_tag.group(2).decode())
                assert st_w == 200 and h_w.get("content-type") == "application/wasm" and b_w == checked_client

                # Pave /stream partial updates pave-sse URL & filter input cleanly
                st_st, _, spot_html = http_get("/stream?q=%23rust&lang=en")
                assert st_st == 200 and b'pave-sse="/events?lang=en&amp;q=%23rust"' in spot_html and b"Locked: #rust" in spot_html

                # Connect to live SSE /events and verify stats, series, trends, terms, and post events!
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as ssock:
                    ssock.settimeout(5.0)
                    ssock.sendall(
                        b"GET /events?lang=all HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/event-stream\r\n\r\n"
                    )
                    sse_buf = b""
                    deadline = time.monotonic() + 5.0
                    while time.monotonic() < deadline:
                        chunk = ssock.recv(8192)
                        if not chunk:
                            break
                        sse_buf += chunk
                        if (
                            b"event: stats" in sse_buf
                            and b"event: series" in sse_buf
                            and b"event: trends" in sse_buf
                            and b"event: terms" in sse_buf
                            and b"event: post" in sse_buf
                        ):
                            break
                    assert b"text/event-stream" in sse_buf, f"missing SSE header: {sse_buf[:200]!r}"
                    assert b"event: stats" in sse_buf and b"event: series" in sse_buf, f"missing stats/series: {sse_buf[:400]!r}"
                    assert b"event: trends" in sse_buf and b"event: terms" in sse_buf, f"missing trends/terms: {sse_buf[:400]!r}"
                    assert b"event: post" in sse_buf and b"bsky.app/profile/" in sse_buf, f"missing post event: {sse_buf[:400]!r}"

                st_h, _, b_h = http_get("/healthz")
                assert st_h == 200 and b'"ok":true' in b_h
            finally:
                proc.terminate()
                try:
                    proc.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=3.0)

            # 3. 4-target cross-compilation
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                out_t = out_dir / f"skypulse_{tgt}"
                run_cmd([self.terrane, "build", "examples/skypulse", "--target", tgt, "-o", str(out_t)], cwd=self.repo_root)
                assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"

    def test_first_class_closures_all_targets(self) -> None:
        """Suite #53: First-class function pointers & capturing closures across Z3, Wasm, Native x64/arm64, LLVM, and cross-Plate linking."""
        with tempfile.TemporaryDirectory(prefix="trn_closures_") as td:
            ws = Path(td)
            lib_dir = ws / "plates" / "ho_lib"
            app_dir = ws / "plates" / "ho_app"
            (lib_dir / ".trn").mkdir(parents=True)
            (app_dir / ".trn").mkdir(parents=True)

            (lib_dir / "_plate.trn.v.md").write_text(
                "# ho_lib\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Wasm size: <= 32 KB\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (lib_dir / "ops.trn.v.md").write_text(
                "# ho_lib/ops\n\nHigher-order closure helpers.\n\n"
                "## Permissions\n- Only: `alloc`\n\n"
                "## Limits\n- Wasm size: <= 32 KB\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `apply_twice(op: IntOp, x: int) -> int`\n- Unchecked: `integration test fixture`\n\nApplies `op` twice to `x`.\n",
                encoding="utf-8",
            )
            (lib_dir / ".trn" / "ops.trn").write_text(
                "(module ho_lib/ops\n"
                "  (fn_type IntOp (params i64) (eff) (ret i64))\n"
                "  (fn apply_twice (params (val op IntOp) (val x i64)) (eff) (ret i64)\n"
                "    (body (ret (call_fn op (call_fn op x)))))\n"
                ")\n",
                encoding="utf-8",
            )

            (app_dir / "_plate.trn.v.md").write_text(
                "# ho_app\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Wasm size: <= 64 KB\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (app_dir / "main.trn.v.md").write_text(
                "# ho_app/main\n\nClosure end-to-end verification.\n\n"
                "## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `ho_lib` (allow: `alloc`)\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `pure_fn_ref_test(x: int) -> int`\n\nUses zero-alloc fn_ref in pure function.\n\n"
                "- Given `0 <= x <= 1000`\n\n"
                "| x | returns |\n"
                "| --- | --- |\n"
                "| 7 | 28 |\n\n"
                "### `run_suite() -> int`\n\nRuns all closure scenarios and returns checksum 1083.\n\n"
                "| returns |\n"
                "| --- |\n"
                "| 1083 |\n\n"
                "### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n\nPrints suite checksum.\n",
                encoding="utf-8",
            )
            (app_dir / ".trn" / "main.trn").write_text(
                "(module ho_app/main\n"
                "  (use ho_lib/ops as ho)\n"
                "  (fn_type IntPred (params i64) (eff) (ret bool))\n"
                "  (fn_type MutStep (params i64) (eff alloc) (ret i64))\n"
                "  (struct Counter (field n i64))\n"
                "  (struct Pipeline (field step ho::IntOp))\n"
                "  (fn double_val (params (val x i64)) (eff) (ret i64)\n"
                "    (body\n"
                "      (if (or (lt x -1000000) (gt x 1000000)) (then (ret 0)))\n"
                "      (ret (mul x 2))))\n"
                "  (fn add_with_env (params (val env i64) (val x i64)) (eff) (ret i64)\n"
                "    (body\n"
                "      (if (or (lt env -1000000) (gt env 1000000) (lt x -1000000) (gt x 1000000)) (then (ret 0)))\n"
                "      (ret (add env x))))\n"
                "  (fn make_adder (params (val k i64)) (eff alloc) (ret ho::IntOp)\n"
                "    (body (ret (closure ho::IntOp add_with_env k))))\n"
                "  (fn pure_fn_ref_test (params (val x i64)) (eff) (ret i64)\n"
                "    (body\n"
                "      (let f (fn_ref ho::IntOp double_val))\n"
                "      (ret (call ho::apply_twice f x))))\n"
                "  (fn run_suite (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      ; 1. Pure fn_ref + cross-plate apply_twice: 7 -> 14 -> 28\n"
                "      (let r1 (call pure_fn_ref_test 7))\n"
                "      ; 2. Explicit scalar-env closure factory: 100 + 23 = 123\n"
                "      (let add100 (call make_adder 100))\n"
                "      (let r2 (call_fn add100 23))\n"
                "      ; 3. Zero-capture inline lambda: (x * 3) applied twice on 5 -> 45\n"
                "      (let triple (lambda ho::IntOp (params (val x i64))\n"
                "        (if (or (lt x -1000000) (gt x 1000000)) (then (ret 0)))\n"
                "        (ret (mul x 3))))\n"
                "      (let r3 (call ho::apply_twice triple 5))\n"
                "      ; 4. Capturing inline lambda (multi-var cap) stored in struct field: (10 * 4 + 7) = 47\n"
                "      (let base 7)\n"
                "      (let scale 4)\n"
                "      (let affine (lambda ho::IntOp (cap (base i64) (scale i64)) (params (val x i64))\n"
                "        (if (or (lt x -10000) (gt x 10000) (lt scale -1000) (gt scale 1000) (lt base -10000) (gt base 10000)) (then (ret 0)))\n"
                "        (ret (add (mul x scale) base))))\n"
                "      (let pipe (new Pipeline affine))\n"
                "      (let r4 (call_fn (get pipe step) 10))\n"
                "      ; 5. Stateful mutable-struct capturing lambda (UI callback pattern): 0 + 30 + 10 = 40\n"
                "      (let ctr (new Counter 0))\n"
                "      (let bump (lambda MutStep (cap (ctr Counter)) (params (val d i64))\n"
                "        (let cur (get ctr n))\n"
                "        (if (or (lt cur -1000000) (gt cur 1000000) (lt d -1000000) (gt d 1000000)) (then (ret cur)))\n"
                "        (let nxt (add cur d))\n"
                "        (set_field ctr n nxt)\n"
                "        (ret nxt)))\n"
                "      (let _b1 (call_fn bump 30))\n"
                "      (let r5 (call_fn bump 10))\n"
                "      ; 6. Bool-returning predicate closure inside `if`: 800\n"
                "      (let thresh 10)\n"
                "      (let gt_t (lambda IntPred (cap (thresh i64)) (params (val x i64)) (ret (gt x thresh))))\n"
                "      (let_mut r6 0)\n"
                "      (if (and (call_fn gt_t 15) (not (call_fn gt_t 5))) (then (set r6 800)))\n"
                "      ; Sum: 28 + 123 + 45 + 47 + 40 + 800 = 1083\n"
                "      (if (or (lt r1 0) (gt r1 10000) (lt r2 0) (gt r2 10000) (lt r3 0) (gt r3 10000)\n"
                "              (lt r4 0) (gt r4 10000) (lt r5 0) (gt r5 10000)) (then (ret -1)))\n"
                "      (ret (add (add (add r1 r2) (add r3 r4)) (add r5 r6)))))\n"
                "  (fn main (params (ref args bytes)) (eff alloc io) (ret i64)\n"
                "    (body\n"
                "      (do (host io.write_i64 (call run_suite)))\n"
                "      (ret 0)))\n"
                ")\n",
                encoding="utf-8",
            )

            # 1. Verify both Plates with Z3 + spec examples (checks Pure fn_ref, capturing lambdas, bool closure in if)
            run_cmd([self.terrane, "verify", "plates/ho_lib/ops.trn.v.md"], cwd=ws)
            run_cmd([self.terrane, "verify", "plates/ho_app/main.trn.v.md"], cwd=ws)

            # 2. Wasm emission + __indirect_function_table export + live execution via built-in Wasm interpreter
            wasm_out = ws / "ho_app.wasm"
            run_cmd([self.terrane, "build", "plates/ho_app", "--no-cache", "-o", str(wasm_out)], cwd=ws)
            wbytes = wasm_out.read_bytes()
            assert wbytes[:4] == b"\x00asm", "invalid Wasm magic"
            assert b"__indirect_function_table" in wbytes, "missing __indirect_function_table export in Wasm"
            wres = run_cmd([self.terrane, "run", str(wasm_out), "--fn", "run_suite"], cwd=ws)
            assert b"1083" in wres.stdout, f"unexpected Wasm run_suite output: {wres.stdout!r}"

            # 3. Native host build & execution
            nat_bin = ws / exe("ho_app_nat")
            run_cmd([self.terrane, "build", "plates/ho_app", "--native", "--no-cache", "-o", str(nat_bin)], cwd=ws)
            nres = run_cmd([str(nat_bin)], cwd=ws)
            assert nres.stdout.strip() == b"1083", f"unexpected native stdout: {nres.stdout!r}"

            # 4. LLVM IR emission (+ clang native compile & execute when clang is available)
            ll_out = ws / "ho_app.ll"
            run_cmd([self.terrane, "build", "plates/ho_app", "--target", "llvm", "--no-cache", "-o", str(ll_out)], cwd=ws)
            ll_txt = ll_out.read_text(encoding="utf-8")
            assert "@__trn_clos_" in ll_txt and "@__trn_fref_" in ll_txt, "missing LLVM closure thunks"
            clang = shutil.which("clang")
            if clang and os.name != "nt":
                ll_bin = ws / "ho_app_llvm"
                run_cmd([clang, "-O2", str(ll_out), "-o", str(ll_bin)], cwd=ws)
                lres = run_cmd([str(ll_bin)], cwd=ws)
                assert lres.stdout.strip() == b"1083", f"unexpected LLVM native stdout: {lres.stdout!r}"

            # 5. 4-target cross-compilation
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                out_t = ws / f"ho_app_{tgt}"
                run_cmd([self.terrane, "build", "plates/ho_app", "--target", tgt, "--no-cache", "-o", str(out_t)], cwd=ws)
                assert out_t.read_bytes().startswith(magic), f"bad magic for {tgt}"

            # 6. Negative static capability/arity rejection tests
            bad_eff = ws / "bad_eff.trn"
            bad_eff.write_text(
                "(module bad_eff\n"
                "  (fn_type PureOp (params i64) (eff) (ret i64))\n"
                "  (fn loud (params (val x i64)) (eff io) (ret i64) (body (do (host io.write_i64 x)) (ret x)))\n"
                "  (fn f (params) (eff) (ret PureOp) (body (ret (fn_ref PureOp loud))))\n"
                ")\n",
                encoding="utf-8",
            )
            r_bad1 = run_cmd([self.terrane, "check", str(bad_eff)], cwd=ws, expect_ok=False)
            assert r_bad1.returncode != 0, "expected effect-subtyping violation on fn_ref to fail check"

            bad_call_eff = ws / "bad_call_eff.trn"
            bad_call_eff.write_text(
                "(module bad_call_eff\n"
                "  (fn_type AllocOp (params i64) (eff alloc) (ret i64))\n"
                "  (fn f (params (val cb AllocOp)) (eff) (ret i64) (body (ret (call_fn cb 1))))\n"
                ")\n",
                encoding="utf-8",
            )
            r_bad2 = run_cmd([self.terrane, "check", str(bad_call_eff)], cwd=ws, expect_ok=False)
            assert r_bad2.returncode != 0, "expected calling alloc closure from pure fn to fail check"

            bad_arity = ws / "bad_arity.trn"
            bad_arity.write_text(
                "(module bad_arity\n"
                "  (fn_type PureOp (params i64) (eff) (ret i64))\n"
                "  (fn f (params (val cb PureOp)) (eff) (ret i64) (body (ret (call_fn cb 1 2))))\n"
                ")\n",
                encoding="utf-8",
            )
            r_bad3 = run_cmd([self.terrane, "check", str(bad_arity)], cwd=ws, expect_ok=False)
            assert r_bad3.returncode != 0, "expected wrong-arity call_fn to fail check"

    def test_ext_closure_ergonomics(self) -> None:
        """Suite #54: End-to-end native verification of closure-powered ext/ APIs (sqlite with_tx, http middleware, grpc interceptors, resilience retry_with/breaker_call, host with_scope/startup)."""
        with tempfile.TemporaryDirectory(prefix="trn_ext_clos_") as td:
            root = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", root / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", root / "plates" / "ext")

            plate = root / "plates" / "ext_clos_demo"
            (plate / ".trn").mkdir(parents=True)
            (plate / "_plate.trn.v.md").write_text(
                "# ext_clos_demo\n\n"
                "## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n\n"
                "## Limits\n- Wasm size: <= 640 KB\n- Memory: <= 4 MB\n- Fuel: <= 5,000,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (plate / "main.trn.v.md").write_text(
                "# ext_clos_demo/main\n\n"
                "## Permissions\n- Only: `alloc, async, clock, fs, http, io, net, rng`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/http` (allow: `alloc`)\n"
                "- `ext/sqlite` (allow: `alloc, io, fs`)\n"
                "- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)\n"
                "- `ext/grpc` (allow: `alloc, clock, fs, net, rng`)\n"
                "- `ext/otel` (allow: `alloc`)\n"
                "- `ext/log` (allow: `alloc, async, clock, fs, http, io, net, rng`)\n"
                "- `ext/resilience` (allow: `alloc, clock, rng`)\n"
                "- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)\n\n"
                "## Limits\n- Wasm size: <= 640 KB\n- Memory: <= 4 MB\n- Fuel: <= 5,000,000\n- Overflow: checked\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (plate / ".trn" / "main.trn").write_text(
                "(module ext_clos_demo/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/http/server as srv)\n"
                "  (use ext/sqlite/db as sq)\n"
                "  (use ext/http/middleware as mw)\n"
                "  (use ext/grpc/server as gs)\n"
                "  (use ext/otel/context as otel)\n"
                "  (use ext/log/logger as lg)\n"
                "  (use ext/resilience/backoff as bo)\n"
                "  (use ext/resilience/breaker as br)\n"
                "  (use ext/host/lifecycle as life)\n"
                "  (use ext/host/scope as sc)\n"
                "  (fn main (params (ref args bytes)) (eff alloc async clock fs http io net rng) (ret i64)\n"
                "    (body\n"
                "      ; 1. ext/sqlite/db::with_tx — commit & automatic rollback on negative return\n"
                "      (let db (call sq::open_memory))\n"
                "      (if (not (call sq::is_open db)) (then (ret 10)))\n"
                "      (if (not (call sq::exec db \"CREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT);\")) (then (ret 11)))\n"
                "      (let tag \"alpha\")\n"
                "      (let rc_ok (call sq::with_tx db\n"
                "        (lambda sq::TxFn (cap (tag bytes)) (params (mut tx sq::SqliteDb))\n"
                "          (if (not (call sq::exec_one_text tx \"INSERT INTO items(name) VALUES(?1)\" tag)) (then (ret -1)))\n"
                "          (if (not (call sq::exec_one_text tx \"INSERT INTO items(name) VALUES(?1)\" \"beta\")) (then (ret -2)))\n"
                "          (ret 2))))\n"
                "      (if (ne rc_ok 2) (then (ret 12)))\n"
                "      (if (ne (call sq::query_scalar_int db \"SELECT count(*) FROM items\") 2) (then (ret 13)))\n"
                "      (let rc_rb (call sq::with_tx db\n"
                "        (lambda sq::TxFn (params (mut tx sq::SqliteDb))\n"
                "          (let _ins (call sq::exec_one_text tx \"INSERT INTO items(name) VALUES(?1)\" \"ghost\"))\n"
                "          (ret -7))))\n"
                "      (if (ne rc_rb -7) (then (ret 14)))\n"
                "      (if (ne (call sq::query_scalar_int db \"SELECT count(*) FROM items\") 2) (then (ret 15)))\n"
                "      (let _cl (call sq::close db))\n"
                "      ; 2. ext/http/middleware closure pipeline\n"
                "      (let mcfg (call mw::server_mw_with_cors (call mw::server_mw_new mw::MW_SECURITY_HEADERS) \"https://demo.test\"))\n"
                "      (let base_h (lambda mw::HttpHandler (params (ref m bytes) (ref t bytes) (ref h bytes) (ref b bytes))\n"
                "        (ret (call srv::ok_json \"{\\\"v\\\":1}\"))))\n"
                "      (let hdr_mw (lambda mw::HttpMiddleware (params (ref m bytes) (ref t bytes) (ref h bytes) (ref b bytes) (val next mw::HttpHandler))\n"
                "        (let r (call_fn next m t h b))\n"
                "        (if (le (len r) 1048576) (then (ret (call srv::with_header r \"X-Demo-Mw\" \"ok\"))))\n"
                "        (ret r)))\n"
                "      (let pipe (call mw::wrap_server_mw mcfg (call mw::wrap_bearer_auth \"tok99\" (call mw::chain_middleware hdr_mw base_h))))\n"
                "      (let r401 (call_fn pipe \"GET\" \"/x\" \"\" \"\"))\n"
                "      (if (ne (call srv::response_status r401) 401) (then (ret 20)))\n"
                "      (let r200 (call_fn pipe \"GET\" \"/x\" \"authorization: Bearer tok99\\n\" \"\"))\n"
                "      (if (ne (call srv::response_status r200) 200) (then (ret 21)))\n"
                "      (if (not (call cur::bytes_eq (call srv::response_header r200 \"X-Demo-Mw\") \"ok\")) (then (ret 22)))\n"
                "      ; 3. ext/grpc/server unary interceptor chain\n"
                "      (let g_base (lambda gs::UnaryHandler (params (ref c gs::GrpcCall))\n"
                "        (ret (call gs::grpc_unary_ok (get c payload)))))\n"
                "      (let g_auth (lambda gs::UnaryInterceptor (params (ref c gs::GrpcCall) (val next gs::UnaryHandler))\n"
                "        (if (not (call cur::bytes_eq (call srv::header_value (get c headers) \"x-api-key\") \"k42\"))\n"
                "          (then (ret (call gs::grpc_unary_err 16 \"unauthenticated\"))))\n"
                "        (ret (call_fn next c))))\n"
                "      (let g_svc (call gs::grpc_chain_interceptor g_auth g_base))\n"
                "      (let c_bad (new gs::GrpcCall true false 1 \"/demo.Svc/Echo\" \"hi\" \"\" 0 -1 \"\" (call otel::trace_ctx_empty)))\n"
                "      (let gr_bad (call_fn g_svc c_bad))\n"
                "      (if (ne (get gr_bad status_code) 16) (then (ret 30)))\n"
                "      (let c_ok (new gs::GrpcCall true false 3 \"/demo.Svc/Echo\" \"hello\" \"\" 0 -1 \"x-api-key: k42\\n\" (call otel::trace_ctx_empty)))\n"
                "      (let gr_ok (call_fn g_svc c_ok))\n"
                "      (if (or (ne (get gr_ok status_code) 0) (not (call cur::bytes_eq (get gr_ok payload) \"hello\"))) (then (ret 31)))\n"
                "      ; 4. ext/resilience retry_with + breaker_call\n"
                "      (let tries (alloc 1))\n"
                "      (store tries 0 0)\n"
                "      (let r_retry (call bo::retry_with 4 1 2\n"
                "        (lambda bo::RetryOp (cap (tries buf)) (params (val attempt i64))\n"
                "          (if (ge (len tries) 1)\n"
                "            (then\n"
                "              (let cur_t (load tries 0))\n"
                "              (if (and (ge cur_t 0) (lt cur_t 100)) (then (store tries 0 (add cur_t 1))))))\n"
                "          (if (lt attempt 2) (then (ret -1)))\n"
                "          (ret 99))))\n"
                "      (if (or (ne r_retry 99) (ne (load tries 0) 3)) (then (ret 40)))\n"
                "      (let cb (call br::breaker_new 1 1000))\n"
                "      (let fail_g (lambda br::GuardedOp (params) (ret -1)))\n"
                "      (if (ne (call br::breaker_call cb 100 fail_g) -1) (then (ret 41)))\n"
                "      (if (ne (call br::breaker_call cb 200 fail_g) br::ERR_REJECTED) (then (ret 42)))\n"
                "      ; 5. ext/host/scope host_run_startup + with_scope\n"
                "      (let rt (call sc::host_runtime_new \"clos-demo\" 1000 mcfg))\n"
                "      (do (call sc::host_runtime_with_logger rt (call lg::logger_new 0 lg::SINK_MEMORY \"clos-demo\" \"demo\")))\n"
                "      (let started (call sc::host_run_startup rt (lambda sc::LifecycleHook (params) (ret true))))\n"
                "      (if (or (not started) (not (call life::host_is_ready (get rt state)))) (then (ret 50)))\n"
                "      (let s_resp (call sc::with_scope rt \"GET\" \"/ping\" \"\" 5000\n"
                "        (lambda sc::ScopedHandler (params (mut req sc::RequestScope))\n"
                "          (if (and (ge (get (get (get req logs) data) count) 0)\n"
                "                   (le (get (get (get req logs) data) count) (len (get (get (get req logs) data) data)))\n"
                "                   (ge (get (get (get req span) attrs_sb) count) 0)\n"
                "                   (le (get (get (get req span) attrs_sb) count) (len (get (get (get req span) attrs_sb) data))))\n"
                "            (then\n"
                "              (do (call sc::scope_add_timing req \"db;dur=0.1\"))\n"
                "              (do (call sc::scope_log_info req \"demo\" \"handled\"))))\n"
                "          (ret (call srv::ok_json \"{\\\"pong\\\":true}\")))))\n"
                "      (if (ne (call srv::response_status s_resp) 200) (then (ret 51)))\n"
                "      (if (eq (len (call srv::response_header s_resp \"X-Request-Id\")) 0) (then (ret 52)))\n"
                "      (if (ne (get (get rt state) in_flight) 0) (then (ret 53)))\n"
                "      (let _fl (call sc::host_shutdown_flush rt))\n"
                "      (do (host io.write_bytes \"EXT_CLOSURES_OK\\n\"))\n"
                "      (ret 0)))\n"
                ")\n",
                encoding="utf-8",
            )

            nat_bin = root / exe("ext_clos_demo")
            run_cmd([self.terrane, "build", "plates/ext_clos_demo", "--native", "--no-cache", "-o", str(nat_bin)], cwd=root)
            res = run_cmd([str(nat_bin)], cwd=root)
            assert res.stdout.strip() == b"EXT_CLOSURES_OK", f"unexpected output: {res.stdout!r} {res.stderr!r}"

    def test_dom_capability_and_js_interop(self) -> None:
        """Suite #55: End-to-end `dom` capability (`ext/browser/dom`), `ext/browser/bridge`
        JS runtime execution in V8 (`node`/`deno`), capturing DOM closure callbacks via
        `__indirect_function_table`, bidirectional JS <-> Terrane interop, and capability denial."""
        run_cmd([self.terrane, "verify", "plates/ext/browser/dom.trn.v.md"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/browser"], cwd=self.repo_root)

        with tempfile.TemporaryDirectory(prefix="trn_dom_interop_") as td:
            root = Path(td)
            for sub in ("core", "alloc", "http"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, root / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", root / "plates" / "std" / "_plate.trn.v.md")
            shutil.copytree(self.repo_root / "plates" / "ext" / "browser", root / "plates" / "ext" / "browser")
            shutil.copy2(self.repo_root / "plates" / "ext" / "_plate.trn.v.md", root / "plates" / "ext" / "_plate.trn.v.md")

            plate = root / "plates" / "dom_demo"
            (plate / ".trn").mkdir(parents=True)
            (plate / "_plate.trn.v.md").write_text(
                "# dom_demo\n\n"
                "## Permissions\n- Only: `alloc, dom`\n\n"
                "## Entrypoint\n- `main::mount`\n\n"
                "## Dependencies\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Memory: <= 512 KB\n- Fuel: <= 500,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (plate / "main.trn.v.md").write_text(
                "# dom_demo/main\n\n"
                "## Dependencies\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Behavior\n\n"
                "### `mount() -> unit`\n- Unchecked: `integration test fixture`\n\n"
                "### `greet(name: bytes) -> bytes`\n- Unchecked: `integration test fixture`\n\n"
                "### `mul_check(a: int, b: int) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (plate / ".trn" / "main.trn").write_text(
                "(module dom_demo/main\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use ext/browser/dom as dom)\n"
                "  (fn greet (params (ref name bytes)) (eff alloc) (ret bytes)\n"
                "    (body\n"
                "      (let b (call sb::str_buf_new 32))\n"
                "      (do (call sb::str_buf_push_bytes b \"Hello, \"))\n"
                "      (do (call sb::str_buf_push_bytes b name))\n"
                "      (do (call sb::str_buf_push_bytes b \"!\"))\n"
                "      (ret (call sb::str_buf_finish b))))\n"
                "  (fn mul_check (params (val a i64) (val b i64)) (eff dom) (ret i64)\n"
                "    (body (ret (call dom::js_call_i64 \"jsMul\" a b))))\n"
                "  (fn mount (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (do (call dom::set_text \"#title\" \"Terrane Browser Ready\"))\n"
                "      ; 1. Terrane -> JS string interop\n"
                "      (let usd (call dom::js_call \"formatUsd\" \"1234.5\"))\n"
                "      (do (call dom::set_text \"#price\" usd))\n"
                "      ; 2. Explicit capability boundary: ungranted JS fn returns empty string safely\n"
                "      (let blocked (call dom::js_call \"eval\" \"1+1\"))\n"
                "      (do (call dom::set_text \"#blocked\" blocked))\n"
                "      ; 3. Stateful capturing closure registered on DOM click via __indirect_function_table\n"
                "      (let clicks (alloc 1))\n"
                "      (store clicks 0 0)\n"
                "      (do (call dom::on \"#btn\" \"click\"\n"
                "        (lambda dom::EventHandler (cap (clicks buf)) (params (ref ev bytes))\n"
                "          (if (ge (len clicks) 1)\n"
                "            (then\n"
                "              (let n (load clicks 0))\n"
                "              (if (and (ge n 0) (lt n 1000))\n"
                "                (then\n"
                "                  (let next (add n 1))\n"
                "                  (store clicks 0 next)\n"
                "                  (let b (call sb::str_buf_new 24))\n"
                "                  (do (call sb::str_buf_push_bytes b \"clicks=\"))\n"
                "                  (do (call sb::str_buf_push_i64 b next))\n"
                "                  (do (call dom::set_text \"#count\" (call sb::str_buf_finish b)))))))\n"
                "          (ret unit))))\n"
                "      ; 4. Bidirectional Terrane -> JS -> capturing Terrane closure -> JS -> Terrane\n"
                "      (let prefix \"TRN:\")\n"
                "      (let rt (call dom::js_call_cb \"roundtrip\" \"ping\"\n"
                "        (lambda dom::JsCallback (cap (prefix bytes)) (params (ref msg bytes))\n"
                "          (let b (call sb::str_buf_new 32))\n"
                "          (do (call sb::str_buf_push_bytes b prefix))\n"
                "          (do (call sb::str_buf_push_bytes b msg))\n"
                "          (ret (call sb::str_buf_finish b)))))\n"
                "      (do (call dom::set_text \"#rt\" rt))\n"
                "      (ret unit)))\n"
                ")\n",
                encoding="utf-8",
            )

            # 1. Z3 verify + emit browser .wasm
            run_cmd([self.terrane, "verify", "plates/dom_demo/main.trn.v.md"], cwd=root)
            wasm_out = root / "dom_demo.wasm"
            run_cmd([self.terrane, "build", "plates/dom_demo", "--no-cache", "-o", str(wasm_out)], cwd=root)
            wbytes = wasm_out.read_bytes()
            assert b"__indirect_function_table" in wbytes, "missing closure table export"
            assert b"js.call" in wbytes and b"js.fn" in wbytes, "missing js.call/js.fn micro-kernel imports"

            # 2. Negative capability check: Only: alloc module cannot invoke dom.*
            bad_plate = root / "plates" / "dom_denied"
            (bad_plate / ".trn").mkdir(parents=True)
            (bad_plate / "_plate.trn.v.md").write_text(
                "# dom_denied\n\n## Permissions\n- Only: `alloc`\n",
                encoding="utf-8",
            )
            (bad_plate / "main.trn.v.md").write_text(
                "# dom_denied/main\n\n## Behavior\n\n### `f() -> unit`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (bad_plate / ".trn" / "main.trn").write_text(
                "(module dom_denied/main\n"
                "  (fn f (params) (eff dom) (ret unit) (body (do (host dom.log \"nope\")) (ret unit)))\n"
                ")\n",
                encoding="utf-8",
            )
            r_deny = run_cmd([self.terrane, "verify", "plates/dom_denied/main.trn.v.md"], cwd=root, expect_ok=False)
            assert r_deny.returncode != 0, "expected Only: alloc module using dom capability to be rejected"

            # 3. Execute compiled dom_demo.wasm against actual ext/browser/bridge JS in Node/Deno!
            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                bridge_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
                m_src = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', bridge_trn)
                assert m_src, "could not extract BRIDGE_SRC from ext/browser/bridge.trn"
                bridge_js = m_src.group(1).replace('\\"', '"').replace("\\n", "\n")

                harness = root / "run_dom_test.mjs"
                harness.write_text(
                    "import fs from 'node:fs';\n"
                    "const els = {};\n"
                    "function mkEl(id) {\n"
                    "  const ls = {};\n"
                    "  return {\n"
                    "    id, textContent: '', innerHTML: '', value: '', attrs: {}, classes: new Set(),\n"
                    "    setAttribute(k, v) { this.attrs[k] = v; },\n"
                    "    getAttribute(k) { return this.attrs[k] ?? null; },\n"
                    "    classList: { add(c) { this.classes?.add(c); }, remove(c) { this.classes?.delete(c); } },\n"
                    "    addEventListener(ev, fn) { (ls[ev] = ls[ev] || []).push(fn); },\n"
                    "    dispatch(ev, payload) { for (const fn of (ls[ev] || [])) fn(payload || {}); },\n"
                    "  };\n"
                    "}\n"
                    "for (const id of ['#title', '#price', '#blocked', '#btn', '#count', '#rt']) els[id] = mkEl(id);\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.document = { querySelector: (s) => els[s] || null, addEventListener() {} };\n"
                    "globalThis.history = { pushState() {} };\n"
                    f"{bridge_js}\n"
                    f"const wasmBytes = new Uint8Array(fs.readFileSync({json.dumps(str(wasm_out))}));\n"
                    "const mod = await window.TerraneWasm.load(wasmBytes, {\n"
                    "  js: {\n"
                    "    formatUsd: (s) => '$' + Number(s).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 }),\n"
                    "    jsMul: (a, b) => a * b,\n"
                    "    roundtrip: (arg, cb) => 'JS[' + cb(arg + '-1') + ' | ' + cb(arg + '-2') + ']',\n"
                    "  }\n"
                    "});\n"
                    "function eq(a, b, msg) { if (a !== b) { console.error('FAIL', msg, a, '!==', b); process.exit(1); } }\n"
                    "eq(els['#title'].textContent, 'Terrane Browser Ready', 'mount set_text');\n"
                    "eq(els['#price'].textContent, '$1,234.50', 'Terrane -> JS formatUsd');\n"
                    "eq(els['#blocked'].textContent, '', 'ungranted JS fn blocked');\n"
                    "eq(mod.callI64('mul_check', 6, 7), 42, 'Terrane -> JS jsMul');\n"
                    "eq(mod.callText('greet', 'Brad'), 'Hello, Brad!', 'JS -> Terrane export');\n"
                    "eq(els['#rt'].textContent, 'JS[TRN:ping-1 | TRN:ping-2]', 'Bidirectional JS <-> Terrane closure');\n"
                    "els['#btn'].dispatch('click');\n"
                    "eq(els['#count'].textContent, 'clicks=1', 'DOM closure click #1');\n"
                    "els['#btn'].dispatch('click');\n"
                    "eq(els['#count'].textContent, 'clicks=2', 'DOM closure click #2');\n"
                    "console.log('DOM_INTEROP_V8_OK');\n",
                    encoding="utf-8",
                )
                cmd = [js_rt, str(harness)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(harness)]
                jres = run_cmd(cmd, cwd=root)
                assert jres.stdout.strip() == b"DOM_INTEROP_V8_OK", f"V8 DOM interop failed: {jres.stdout!r} {jres.stderr!r}"

                # 4. Verify embedded ext/pave/client.wasm matches freshly emitted plate-linked wasm
                #    AND executes delegated HATEOAS fetch + swap + OOB swap in live V8!
                import base64

                pave_wasm = root / "pave_client.wasm"
                run_cmd(
                    [self.terrane, "emit", "plates/ext/pave/client.trn.v.md", "-o", str(pave_wasm)],
                    cwd=self.repo_root,
                )
                hyper_trn = (self.repo_root / "plates" / "ext" / "pave" / ".trn" / "hyper.trn").read_text(encoding="utf-8")
                m_b64 = re.search(r'\(const PAVE_CLIENT_WASM_B64 bytes "([^"]+)"\)', hyper_trn)
                assert m_b64, "missing PAVE_CLIENT_WASM_B64 in ext/pave/hyper.trn"
                assert base64.b64decode(m_b64.group(1)) == pave_wasm.read_bytes(), (
                    "embedded PAVE_CLIENT_WASM_B64 drifted from plates/ext/pave/client.trn.v.md"
                )

                pave_harness = root / "run_pave_client_test.mjs"
                pave_harness.write_text(
                    "import fs from 'node:fs';\n"
                    "const docLs = {};\n"
                    "const outEl = { id: 'out', innerHTML: '', outerHTML: '', attrs: {}, getAttribute(k){ return this.attrs[k] ?? null; }, insertAdjacentHTML() {} };\n"
                    "const oobEl = { id: 'oob', innerHTML: '', outerHTML: '', attrs: {}, getAttribute(k){ return this.attrs[k] ?? null; }, insertAdjacentHTML() {} };\n"
                    "const btnEl = {\n"
                    "  id: 'go', tagName: 'BUTTON',\n"
                    "  attrs: { 'pave-post': '/items', 'pave-target': '#out', 'pave-swap': 'innerHTML', 'pave-vals': '{\"k\":\"v\"}' },\n"
                    "  getAttribute(k) { return this.attrs[k] ?? null; },\n"
                    "  hasAttribute(k) { return Object.prototype.hasOwnProperty.call(this.attrs, k); },\n"
                    "  closest(sel) { return sel.includes('pave-post') ? this : null; },\n"
                    "};\n"
                    "const els = { '#out': outEl, '#oob': oobEl, '#go': btnEl };\n"
                    "const fetchCalls = [];\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.history = { pushState() {} };\n"
                    "globalThis.document = {\n"
                    "  querySelector: (s) => els[s] || null,\n"
                    "  getElementById: (id) => els['#' + id] || null,\n"
                    "  addEventListener(ev, fn) { (docLs[ev] = docLs[ev] || []).push(fn); },\n"
                    "  createElement() {\n"
                    "    return {\n"
                    "      _html: '',\n"
                    "      set innerHTML(v) { this._html = v; },\n"
                    "      get innerHTML() { return this._html; },\n"
                    "      content: {\n"
                    "        querySelectorAll() {\n"
                    "          return [{ id: 'oob', outerHTML: '<div id=\"oob\">OOB_OK</div>', getAttribute(k) { return k === 'id' ? 'oob' : 'true'; }, removeAttribute() {}, remove() {} }];\n"
                    "        }\n"
                    "      }\n"
                    "    };\n"
                    "  }\n"
                    "};\n"
                    "globalThis.fetch = async (url, init) => {\n"
                    "  fetchCalls.push({ url, init });\n"
                    "  return {\n"
                    "    status: 200,\n"
                    "    headers: { get() { return null; } },\n"
                    "    async text() { return '<p>SWAPPED_OK</p><div id=\"oob\" pave-swap-oob=\"true\">OOB_OK</div>'; }\n"
                    "  };\n"
                    "};\n"
                    f"{bridge_js}\n"
                    f"const wasmBytes = new Uint8Array(fs.readFileSync({json.dumps(str(pave_wasm))}));\n"
                    "await window.TerraneWasm.load(wasmBytes);\n"
                    "for (const fn of (docLs['click'] || [])) fn({ target: btnEl, preventDefault() {} });\n"
                    "await new Promise((r) => setTimeout(r, 20));\n"
                    "function eq(a, b, msg) { if (a !== b) { console.error('FAIL', msg, a, '!==', b); process.exit(1); } }\n"
                    "eq(fetchCalls.length, 1, 'fetch called once');\n"
                    "eq(fetchCalls[0].url, '/items', 'fetch url');\n"
                    "eq(fetchCalls[0].init.method, 'POST', 'fetch method');\n"
                    "eq(fetchCalls[0].init.headers['Pave-Request'], 'true', 'Pave-Request header');\n"
                    "eq(fetchCalls[0].init.body, 'k=v', 'pave-vals encoded body');\n"
                    "eq(outEl.innerHTML.includes('SWAPPED_OK'), true, 'target swapped');\n"
                    "eq(oobEl.outerHTML, '<div id=\"oob\">OOB_OK</div>', 'OOB target swapped');\n"
                    "console.log('PAVE_CLIENT_V8_OK');\n",
                    encoding="utf-8",
                )
                pcmd = [js_rt, str(pave_harness)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(pave_harness)]
                pres = run_cmd(pcmd, cwd=root)
                assert pres.stdout.strip() == b"PAVE_CLIENT_V8_OK", f"V8 Pave client failed: {pres.stdout!r} {pres.stderr!r}"

    def test_db_drivers_postgres_redis_sqlite(self) -> None:
        """Suite #56: End-to-end live verification of ext/sqlite (migrations + WAL + SqlitePool),
        ext/redis (RESP3 over TCP & TLS 1.3, HELLO 3 AUTH, pipelining, Pub/Sub, RedisPool + rate limiter),
        and ext/postgres (v3 wire + SSLRequest TLS 1.3 STARTTLS + SCRAM-SHA-256 + Extended Queries +
        pg_with_tx + schema migrations + PgPool) plus 4-target cross-compilation."""
        import base64
        import hashlib
        import hmac
        import sqlite3
        import ssl
        import struct
        import threading

        # 1. Verify all 3 plates & run unit test suites
        run_cmd([self.terrane, "verify", "plates/ext/sqlite"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "plates/ext/redis"], cwd=self.repo_root)
        run_cmd([self.terrane, "verify", "plates/ext/postgres"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/redis"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/postgres"], cwd=self.repo_root)

        openssl_bin = shutil.which("openssl")
        assert openssl_bin, "openssl CLI required for TLS 1.3 DB interop test"

        with tempfile.TemporaryDirectory(prefix="trn_db_e2e_") as td:
            ws = Path(td)
            certs = ws / "certs"
            certs.mkdir()

            def ossl(*a: str) -> None:
                subprocess.check_call([openssl_bin, *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

            ca_key, ca_crt = certs / "ca.key", certs / "ca.crt"
            ossl("genpkey", "-algorithm", "ED25519", "-out", str(ca_key))
            ossl(
                "req", "-new", "-x509", "-key", str(ca_key),
                "-subj", "/CN=Terrane DB Root CA", "-days", "365",
                "-addext", "basicConstraints=critical,CA:TRUE",
                "-out", str(ca_crt),
            )
            ext_srv = certs / "srv.ext"
            ext_srv.write_text("basicConstraints=CA:FALSE\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n", encoding="utf-8")
            srv_key, srv_csr, srv_crt = certs / "srv.key", certs / "srv.csr", certs / "srv.crt"
            ossl("ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", str(srv_key))
            ossl("req", "-new", "-key", str(srv_key), "-subj", "/CN=127.0.0.1", "-out", str(srv_csr))
            ossl(
                "x509", "-req", "-in", str(srv_csr), "-CA", str(ca_crt), "-CAkey", str(ca_key),
                "-CAcreateserial", "-days", "365", "-extfile", str(ext_srv), "-out", str(srv_crt),
            )

            tls_ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            tls_ctx.minimum_version = ssl.TLSVersion.TLSv1_3
            tls_ctx.load_cert_chain(certfile=str(srv_crt), keyfile=str(srv_key))

            stop_ev = threading.Event()

            # 2. In-process RESP3 server (TCP + TLS 1.3) supporting HELLO 3 AUTH, KV, Hash, List, Pipelining, Pub/Sub
            r_lock = threading.Lock()
            r_kv: dict[str, str] = {}
            r_hash: dict[tuple[str, str], str] = {}
            r_list: dict[str, list[str]] = {}
            r_subs: dict[str, list[socket.socket]] = {}
            r_metrics = {"hello3": 0, "tls_conns": 0}

            def r_bulk(val: str | None) -> bytes:
                if val is None:
                    return b"_\r\n"
                b = val.encode("utf-8")
                return f"${len(b)}\r\n".encode() + b + b"\r\n"

            def r_read_cmd(sock: socket.socket, buf: bytearray) -> list[str] | None:
                def read_line() -> bytes | None:
                    while True:
                        idx = buf.find(b"\r\n")
                        if idx >= 0:
                            ln = bytes(buf[:idx])
                            del buf[: idx + 2]
                            return ln
                        chunk = sock.recv(4096)
                        if not chunk:
                            return None
                        buf.extend(chunk)

                hdr = read_line()
                if hdr is None or not hdr.startswith(b"*"):
                    return None
                n = int(hdr[1:])
                parts: list[str] = []
                for _ in range(n):
                    bh = read_line()
                    if bh is None or not bh.startswith(b"$"):
                        return None
                    blen = int(bh[1:])
                    while len(buf) < blen + 2:
                        chunk = sock.recv(4096)
                        if not chunk:
                            return None
                        buf.extend(chunk)
                    parts.append(bytes(buf[:blen]).decode("utf-8"))
                    del buf[: blen + 2]
                return parts

            def handle_redis_client(conn: socket.socket, is_tls: bool) -> None:
                buf = bytearray()
                subscribed: list[str] = []
                try:
                    if is_tls:
                        conn = tls_ctx.wrap_socket(conn, server_side=True)
                        with r_lock:
                            r_metrics["tls_conns"] += 1
                    conn.settimeout(5.0)
                    while not stop_ev.is_set():
                        cmd = r_read_cmd(conn, buf)
                        if not cmd:
                            break
                        op = cmd[0].upper()
                        if op == "HELLO":
                            if len(cmd) >= 5 and cmd[2].upper() == "AUTH" and cmd[4] != "s3cret":
                                conn.sendall(b"-WRONGPASS invalid password\r\n")
                            else:
                                with r_lock:
                                    r_metrics["hello3"] += 1
                                conn.sendall(b"%2\r\n$5\r\nproto\r\n:3\r\n$4\r\nrole\r\n$6\r\nmaster\r\n")
                        elif op == "PING":
                            conn.sendall(b"+PONG\r\n")
                        elif op == "SELECT":
                            conn.sendall(b"+OK\r\n")
                        elif op == "SET":
                            with r_lock:
                                r_kv[cmd[1]] = cmd[2]
                            conn.sendall(b"+OK\r\n")
                        elif op == "GET":
                            with r_lock:
                                val = r_kv.get(cmd[1])
                            conn.sendall(r_bulk(val))
                        elif op == "DEL":
                            with r_lock:
                                d = 1 if cmd[1] in r_kv else 0
                                r_kv.pop(cmd[1], None)
                            conn.sendall(f":{d}\r\n".encode())
                        elif op == "INCR":
                            with r_lock:
                                nv = int(r_kv.get(cmd[1], "0")) + 1
                                r_kv[cmd[1]] = str(nv)
                            conn.sendall(f":{nv}\r\n".encode())
                        elif op == "INCRBY":
                            with r_lock:
                                nv = int(r_kv.get(cmd[1], "0")) + int(cmd[2])
                                r_kv[cmd[1]] = str(nv)
                            conn.sendall(f":{nv}\r\n".encode())
                        elif op == "EXPIRE":
                            conn.sendall(b":1\r\n")
                        elif op == "TTL":
                            conn.sendall(b":60\r\n")
                        elif op == "HSET":
                            with r_lock:
                                r_hash[(cmd[1], cmd[2])] = cmd[3]
                            conn.sendall(b":1\r\n")
                        elif op == "HGET":
                            with r_lock:
                                val = r_hash.get((cmd[1], cmd[2]))
                            conn.sendall(r_bulk(val))
                        elif op == "LPUSH":
                            with r_lock:
                                lst = r_list.setdefault(cmd[1], [])
                                lst.insert(0, cmd[2])
                                ln = len(lst)
                            conn.sendall(f":{ln}\r\n".encode())
                        elif op == "RPOP":
                            with r_lock:
                                lst = r_list.get(cmd[1], [])
                                val = lst.pop() if lst else None
                            conn.sendall(r_bulk(val))
                        elif op == "SUBSCRIBE":
                            ch = cmd[1]
                            with r_lock:
                                r_subs.setdefault(ch, []).append(conn)
                            subscribed.append(ch)
                            conn.sendall(b">3\r\n$9\r\nsubscribe\r\n" + r_bulk(ch) + b":1\r\n")
                        elif op == "PUBLISH":
                            ch, msg = cmd[1], cmd[2]
                            pkt = b">3\r\n$7\r\nmessage\r\n" + r_bulk(ch) + r_bulk(msg)
                            with r_lock:
                                targets = list(r_subs.get(ch, []))
                            delivered = 0
                            for s in targets:
                                try:
                                    s.sendall(pkt)
                                    delivered += 1
                                except OSError:
                                    pass
                            conn.sendall(f":{delivered}\r\n".encode())
                        else:
                            conn.sendall(b"-ERR unknown command\r\n")
                except (OSError, ssl.SSLError):
                    pass
                finally:
                    with r_lock:
                        for ch in subscribed:
                            if conn in r_subs.get(ch, []):
                                r_subs[ch].remove(conn)
                    try:
                        conn.close()
                    except OSError:
                        pass

            def start_listener(handler_fn) -> tuple[socket.socket, int]:
                ls = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                ls.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                ls.bind(("127.0.0.1", 0))
                ls.listen(16)
                ls.settimeout(0.2)
                port = ls.getsockname()[1]

                def loop() -> None:
                    while not stop_ev.is_set():
                        try:
                            c, _ = ls.accept()
                        except socket.timeout:
                            continue
                        except OSError:
                            break
                        threading.Thread(target=handler_fn, args=(c,), daemon=True).start()

                threading.Thread(target=loop, daemon=True).start()
                return ls, port

            r_tcp_ls, r_tcp_port = start_listener(lambda c: handle_redis_client(c, False))
            r_tls_ls, r_tls_port = start_listener(lambda c: handle_redis_client(c, True))

            # 3. In-process PostgreSQL v3.0 server (SSLRequest TLS 1.3 STARTTLS + SCRAM-SHA-256 + SQLite backend)
            pg_lock = threading.Lock()
            pg_db = sqlite3.connect(":memory:", check_same_thread=False, isolation_level=None)
            pg_metrics = {"ssl_upgrades": 0, "scram_ok": 0, "conns": 0}

            def pg_frame(tag: bytes, body: bytes) -> bytes:
                return tag + struct.pack("!I", len(body) + 4) + body

            def pg_recv_exact(sock: socket.socket, n: int) -> bytes | None:
                out = bytearray()
                while len(out) < n:
                    chunk = sock.recv(n - len(out))
                    if not chunk:
                        return None
                    out.extend(chunk)
                return bytes(out)

            def pg_exec_sql(sql_txt: str, params: list[str | None] | None, in_tx: list[bool]) -> bytes:
                out = bytearray()
                up = sql_txt.strip().upper()
                if up == "BEGIN":
                    with pg_lock:
                        pg_db.execute("BEGIN")
                    in_tx[0] = True
                    out += pg_frame(b"C", b"BEGIN\x00")
                    return bytes(out)
                if up == "COMMIT":
                    with pg_lock:
                        pg_db.execute("COMMIT")
                    in_tx[0] = False
                    out += pg_frame(b"C", b"COMMIT\x00")
                    return bytes(out)
                if up == "ROLLBACK":
                    with pg_lock:
                        if pg_db.in_transaction:
                            pg_db.execute("ROLLBACK")
                    in_tx[0] = False
                    out += pg_frame(b"C", b"ROLLBACK\x00")
                    return bytes(out)
                # Translate PostgreSQL $1,$2,... placeholders to SQLite ?1,?2,...
                q_sql = re.sub(r"\$(\d+)", r"?\1", sql_txt)
                try:
                    with pg_lock:
                        cur_c = pg_db.cursor()
                        if params is not None:
                            cur_c.execute(q_sql, params)
                        else:
                            cur_c.execute(q_sql)
                        if cur_c.description:
                            cols = [d[0] for d in cur_c.description]
                            rd = bytearray(struct.pack("!H", len(cols)))
                            for cn in cols:
                                rd += cn.encode("utf-8") + b"\x00" + struct.pack("!IHHIHI", 0, 0, 25, 65535, 0, 0)
                            out += pg_frame(b"T", bytes(rd))
                            rows = cur_c.fetchall()
                            for row in rows:
                                dr = bytearray(struct.pack("!H", len(row)))
                                for cell in row:
                                    if cell is None:
                                        dr += struct.pack("!i", -1)
                                    else:
                                        cb = str(cell).encode("utf-8")
                                        dr += struct.pack("!i", len(cb)) + cb
                                out += pg_frame(b"D", bytes(dr))
                            out += pg_frame(b"C", f"SELECT {len(rows)}\x00".encode())
                        else:
                            rc = cur_c.rowcount if cur_c.rowcount >= 0 else 0
                            cmd_word = up.split()[0] if up else "OK"
                            tag_s = f"INSERT 0 {rc}" if cmd_word == "INSERT" else f"{cmd_word} {rc}"
                            out += pg_frame(b"C", tag_s.encode() + b"\x00")
                except sqlite3.Error as exc:
                    err = b"SERROR\x00C42000\x00M" + str(exc).encode("utf-8") + b"\x00\x00"
                    out += pg_frame(b"E", err)
                return bytes(out)

            def handle_pg_client(conn: socket.socket) -> None:
                try:
                    conn.settimeout(5.0)
                    # Startup / SSLRequest loop
                    while True:
                        hdr = pg_recv_exact(conn, 8)
                        if not hdr:
                            return
                        mlen, code = struct.unpack("!II", hdr)
                        if mlen == 8 and code == 80877103:
                            conn.sendall(b"S")
                            conn = tls_ctx.wrap_socket(conn, server_side=True)
                            with pg_lock:
                                pg_metrics["ssl_upgrades"] += 1
                            continue
                        rest = pg_recv_exact(conn, mlen - 8)
                        if rest is None:
                            return
                        break

                    with pg_lock:
                        pg_metrics["conns"] += 1

                    # SCRAM-SHA-256 SASL handshake (password = "pgpass123")
                    conn.sendall(pg_frame(b"R", struct.pack("!I", 10) + b"SCRAM-SHA-256\x00\x00"))
                    m_hdr = pg_recv_exact(conn, 5)
                    if not m_hdr or m_hdr[0:1] != b"p":
                        return
                    m_len = struct.unpack("!I", m_hdr[1:])[0]
                    m_body = pg_recv_exact(conn, m_len - 4)
                    if not m_body:
                        return
                    z = m_body.index(0)
                    mech = m_body[:z].decode()
                    assert mech == "SCRAM-SHA-256"
                    cf_len = struct.unpack("!I", m_body[z + 1 : z + 5])[0]
                    c_first = m_body[z + 5 : z + 5 + cf_len].decode()
                    c_bare = c_first[3:]  # strip "n,,"
                    c_nonce = c_bare.split("r=")[1]
                    full_nonce = c_nonce + "SrvNonce99"
                    salt = b"0123456789abcdef"
                    iters = 4096
                    s_first = f"r={full_nonce},s={base64.b64encode(salt).decode()},i={iters}"
                    conn.sendall(pg_frame(b"R", struct.pack("!I", 11) + s_first.encode()))

                    m2_hdr = pg_recv_exact(conn, 5)
                    if not m2_hdr or m2_hdr[0:1] != b"p":
                        return
                    m2_len = struct.unpack("!I", m2_hdr[1:])[0]
                    c_final = (pg_recv_exact(conn, m2_len - 4) or b"").decode()
                    parts = dict(kv.split("=", 1) for kv in c_final.split(","))
                    salted = hashlib.pbkdf2_hmac("sha256", b"pgpass123", salt, iters, dklen=32)
                    c_key = hmac.new(salted, b"Client Key", hashlib.sha256).digest()
                    s_key = hmac.new(salted, b"Server Key", hashlib.sha256).digest()
                    stored = hashlib.sha256(c_key).digest()
                    auth_msg = f"{c_bare},{s_first},c=biws,r={full_nonce}".encode()
                    c_sig = hmac.new(stored, auth_msg, hashlib.sha256).digest()
                    exp_proof = bytes(a ^ b for a, b in zip(c_key, c_sig))
                    if base64.b64decode(parts["p"]) != exp_proof:
                        conn.sendall(pg_frame(b"E", b"SFATAL\x00C28P01\x00Mpassword auth failed\x00\x00"))
                        return
                    srv_sig = hmac.new(s_key, auth_msg, hashlib.sha256).digest()
                    with pg_lock:
                        pg_metrics["scram_ok"] += 1
                    conn.sendall(pg_frame(b"R", struct.pack("!I", 12) + f"v={base64.b64encode(srv_sig).decode()}".encode()))
                    conn.sendall(pg_frame(b"R", struct.pack("!I", 0)))
                    conn.sendall(pg_frame(b"Z", b"I"))

                    # Query loop (Simple Query 'Q' and Extended Query 'P'/'B'/'D'/'E'/'S')
                    in_tx = [False]
                    parsed_sql = ""
                    bound_params: list[str | None] = []
                    ext_out = bytearray()
                    while not stop_ev.is_set():
                        qh = pg_recv_exact(conn, 5)
                        if not qh:
                            break
                        qtag = qh[0:1]
                        qlen = struct.unpack("!I", qh[1:])[0]
                        qbody = pg_recv_exact(conn, qlen - 4) if qlen > 4 else b""
                        if qbody is None:
                            break
                        if qtag == b"X":
                            break
                        elif qtag == b"Q":
                            sql_s = qbody.rstrip(b"\x00").decode("utf-8")
                            resp = pg_exec_sql(sql_s, None, in_tx)
                            conn.sendall(resp + pg_frame(b"Z", b"T" if in_tx[0] else b"I"))
                        elif qtag == b"P":
                            z1 = qbody.index(0)
                            z2 = qbody.index(0, z1 + 1)
                            parsed_sql = qbody[z1 + 1 : z2].decode("utf-8")
                            ext_out += pg_frame(b"1", b"")
                        elif qtag == b"B":
                            z1 = qbody.index(0)
                            z2 = qbody.index(0, z1 + 1)
                            off = z2 + 1
                            n_fmt = struct.unpack("!H", qbody[off : off + 2])[0]
                            off += 2 + 2 * n_fmt
                            n_par = struct.unpack("!H", qbody[off : off + 2])[0]
                            off += 2
                            bound_params = []
                            for _ in range(n_par):
                                plen = struct.unpack("!i", qbody[off : off + 4])[0]
                                off += 4
                                if plen < 0:
                                    bound_params.append(None)
                                else:
                                    bound_params.append(qbody[off : off + plen].decode("utf-8"))
                                    off += plen
                            ext_out += pg_frame(b"2", b"")
                        elif qtag == b"D":
                            pass
                        elif qtag == b"E":
                            ext_out += pg_exec_sql(parsed_sql, bound_params, in_tx)
                        elif qtag == b"S":
                            conn.sendall(bytes(ext_out) + pg_frame(b"Z", b"T" if in_tx[0] else b"I"))
                            ext_out.clear()
                except (OSError, ssl.SSLError):
                    pass
                finally:
                    try:
                        conn.close()
                    except OSError:
                        pass

            pg_ls, pg_port = start_listener(handle_pg_client)

            try:
                # 4. Build and run native Terrane E2E binary exercising SQLite + Redis + Postgres!
                app_dir = ws / "plates" / "db_e2e"
                (app_dir / ".trn").mkdir(parents=True)
                sq_dir = ws / "sq_data"
                sq_dir.mkdir()
                shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
                shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")
                db_deps = (
                    "## Dependencies\n"
                    "- `std` (allow: `alloc, io, clock, fs, net, rng`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                    "- `ext/sqlite` (allow: `alloc, io, fs`)\n"
                    "- `ext/redis` (allow: `alloc, clock, fs, net, rng`)\n"
                    "- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)\n\n"
                )
                (app_dir / "_plate.trn.v.md").write_text(
                    "# db_e2e\n\n## Permissions\n- Only: `alloc, io, clock, fs, net, rng`\n\n"
                    + db_deps
                    + "## Entrypoint\n- `main`\n\n"
                    "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 8 MB\n- Fuel: <= 50,000,000\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (app_dir / "main.trn.v.md").write_text(
                    "# db_e2e/main\n\n## Permissions\n- Only: `alloc, io, clock, fs, net, rng`\n\n"
                    + db_deps
                    + "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                sq_lit = str(sq_dir).replace("\\", "\\\\").replace('"', '\\"')
                ca_lit = str(ca_crt).replace("\\", "\\\\").replace('"', '\\"')
                (app_dir / ".trn" / "main.trn").write_text(
                    "(module db_e2e/main\n"
                    "  (use std/core/cursor as cur)\n"
                    "  (use ext/tls/conn as tls)\n"
                    "  (use ext/sqlite/db as sq)\n"
                    "  (use ext/sqlite/migrate as sqmig)\n"
                    "  (use ext/sqlite/pool as sqpool)\n"
                    "  (use ext/redis/resp as resp)\n"
                    "  (use ext/redis/client as rc)\n"
                    "  (use ext/redis/pool as rpool)\n"
                    "  (use ext/postgres/wire as pgw)\n"
                    "  (use ext/postgres/client as pg)\n"
                    "  (use ext/postgres/migrate as pgmig)\n"
                    "  (use ext/postgres/pool as pgpool)\n\n"
                    "  (fn run_sqlite (params) (eff alloc io fs) (ret i64) (body\n"
                    f"    (let sp (call sqpool::pool_open \"{sq_lit}\" \"app.db\" 2 5000))\n"
                    "    (if (or (not (call sqpool::pool_is_open sp)) (ne (call sqpool::pool_reader_count sp) 2)) (then (ret 10)))\n"
                    "    (let m_rc (call sqmig::apply_migrations_pack (get sp writer)\n"
                    "      \"1\\x1finit\\x1fCREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT NOT NULL);\\x1e2\\x1fseed\\x1fINSERT INTO items(id,name) VALUES(1,'alpha');\"))\n"
                    "    (if (ne m_rc 2) (then (ret 11)))\n"
                    "    (if (ne (call sqmig::current_version (get sp writer)) 2) (then (ret 12)))\n"
                    "    (if (ne (call sqmig::apply_migration (get sp writer) 1 \"init\" \"CREATE TABLE items(id INTEGER PRIMARY KEY, name TEXT NOT NULL);\") sqmig::MIGRATE_ALREADY_APPLIED) (then (ret 13)))\n"
                    "    (if (ne (call sqmig::apply_migration (get sp writer) 1 \"init\" \"CREATE TABLE tampered(id INT);\") sqmig::MIGRATE_ERR_CHECKSUM) (then (ret 14)))\n"
                    "    (let fn_w1 (lambda sq::TxFn (cap) (params (mut db sq::SqliteDb))\n"
                    "      (if (not (call sq::exec_one_text db \"INSERT INTO items(id,name) VALUES(2,?1);\" \"beta\")) (then (ret -1)))\n"
                    "      (ret 1)))\n"
                    "    (let wr_ok (call sqpool::pool_with_write sp fn_w1))\n"
                    "    (if (ne wr_ok 1) (then (ret 15)))\n"
                    "    (let fn_w2 (lambda sq::TxFn (cap) (params (mut db sq::SqliteDb))\n"
                    "      (let _i (call sq::exec_one_text db \"INSERT INTO items(id,name) VALUES(3,?1);\" \"rolledback\"))\n"
                    "      (ret -5)))\n"
                    "    (let wr_rb (call sqpool::pool_with_write sp fn_w2))\n"
                    "    (if (ne wr_rb -5) (then (ret 16)))\n"
                    "    (let fn_rd (lambda sqpool::ReadFn (cap) (params (mut db sq::SqliteDb))\n"
                    "      (ret (call sq::query_scalar_int db \"SELECT count(*) FROM items;\"))))\n"
                    "    (let rd1 (call sqpool::pool_with_read sp fn_rd))\n"
                    "    (let rd2 (call sqpool::pool_with_read sp fn_rd))\n"
                    "    (if (or (ne rd1 2) (ne rd2 2)) (then (ret 17)))\n"
                    "    (let _sp_c (call sqpool::pool_close sp))\n"
                    "    (ret 0)))\n\n"
                    "  (fn run_redis (params (ref ca_pem bytes)) (eff alloc clock fs net rng) (ret i64) (body\n"
                    "    (let tcfg (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_pem))\n"
                    f"    (let rcfg_tls (call rc::redis_config_with_auth (call rc::redis_config_tls \"127.0.0.1\" {r_tls_port} tcfg) \"default\" \"s3cret\" 0))\n"
                    "    (let rconn (call rc::redis_connect rcfg_tls))\n"
                    "    (if (or (not (call rc::redis_is_open rconn)) (ne (get rconn proto_ver) 3)) (then (ret 20)))\n"
                    "    (if (not (call rc::redis_ping rconn)) (then (ret 21)))\n"
                    "    (if (not (call rc::redis_set_ex rconn \"greet\" \"terrane\" 60)) (then (ret 22)))\n"
                    "    (let gv (call rc::redis_get rconn \"greet\"))\n"
                    "    (if (not (call cur::bytes_eq (get gv str_val) \"terrane\")) (then (ret 23)))\n"
                    "    (if (ne (call rc::redis_hset rconn \"u:1\" \"role\" \"admin\") 1) (then (ret 24)))\n"
                    "    (let hv (call rc::redis_hget rconn \"u:1\" \"role\"))\n"
                    "    (if (not (call cur::bytes_eq (get hv str_val) \"admin\")) (then (ret 25)))\n"
                    "    (if (ne (call rc::redis_lpush rconn \"q\" \"job1\") 1) (then (ret 26)))\n"
                    "    (let lv (call rc::redis_rpop rconn \"q\"))\n"
                    "    (if (not (call cur::bytes_eq (get lv str_val) \"job1\")) (then (ret 27)))\n"
                    "    (let pipe (call rc::pipe_new))\n"
                    "    (do (call rc::pipe_set pipe \"pk\" \"pv\"))\n"
                    "    (do (call rc::pipe_get pipe \"pk\"))\n"
                    "    (do (call rc::pipe_incr pipe \"cnt\"))\n"
                    "    (let pres (call rc::pipe_exec rconn pipe))\n"
                    "    (if (or (not (get pres ok)) (ne (get pres count) 3)) (then (ret 28)))\n"
                    "    (let p1 (call resp::array_item (get pres raw_body) 1))\n"
                    "    (let p2 (call resp::array_item (get pres raw_body) 2))\n"
                    "    (if (or (not (call cur::bytes_eq (get p1 str_val) \"pv\")) (ne (get p2 int_val) 1)) (then (ret 29)))\n"
                    f"    (let rsub (call rc::redis_connect (call rc::redis_config_default \"127.0.0.1\" {r_tcp_port})))\n"
                    "    (if (not (call rc::redis_subscribe rsub \"alerts\")) (then (ret 30)))\n"
                    "    (if (ne (call rc::redis_publish rconn \"alerts\" \"deploy-ok\") 1) (then (ret 31)))\n"
                    "    (let pmsg (call rc::redis_next_message rsub))\n"
                    "    (let p_ch (call resp::array_item (get pmsg raw_body) 1))\n"
                    "    (let p_pl (call resp::array_item (get pmsg raw_body) 2))\n"
                    "    (if (or (not (call cur::bytes_eq (get p_ch str_val) \"alerts\")) (not (call cur::bytes_eq (get p_pl str_val) \"deploy-ok\"))) (then (ret 32)))\n"
                    "    (do (call rc::redis_close rsub))\n"
                    "    (do (call rc::redis_close rconn))\n"
                    "    (let rp (call rpool::redis_pool_new rcfg_tls 2))\n"
                    "    (if (not (call rpool::redis_rate_limit_allow rp \"rl:k1\" 2 60)) (then (ret 33)))\n"
                    "    (if (not (call rpool::redis_rate_limit_allow rp \"rl:k1\" 2 60)) (then (ret 34)))\n"
                    "    (if (call rpool::redis_rate_limit_allow rp \"rl:k1\" 2 60) (then (ret 35)))\n"
                    "    (do (call rpool::redis_pool_close rp))\n"
                    "    (ret 0)))\n\n"
                    "  (fn run_postgres (params (ref ca_pem bytes)) (eff alloc clock fs net rng) (ret i64) (body\n"
                    "    (let tcfg (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_pem))\n"
                    f"    (let pcfg0 (call pg::pg_config_default \"127.0.0.1\" {pg_port} \"brad\" \"pgpass123\" \"terrane\"))\n"
                    "    (let pcfg (call pg::pg_config_with_ssl pcfg0 pg::SSL_REQUIRE tcfg))\n"
                    "    (let pconn (call pg::pg_connect pcfg))\n"
                    "    (if (or (not (call pg::pg_is_open pconn)) (not (get pconn use_tls))) (then (ret 40)))\n"
                    "    (if (ne (call pgmig::pg_apply_migration pconn 1 \"users\" \"CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, bio TEXT)\") pgmig::MIGRATE_APPLIED) (then (ret 41)))\n"
                    "    (if (ne (call pgmig::pg_current_version pconn) 1) (then (ret 42)))\n"
                    "    (if (ne (call pgmig::pg_apply_migration pconn 1 \"users\" \"CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, bio TEXT)\") pgmig::MIGRATE_ALREADY_APPLIED) (then (ret 43)))\n"
                    "    (if (ne (call pgmig::pg_apply_migration pconn 1 \"users\" \"CREATE TABLE evil(x INT)\") pgmig::MIGRATE_ERR_CHECKSUM) (then (ret 44)))\n"
                    "    (let ins_p (call pgw::pg_params_new))\n"
                    "    (do (call pgw::pg_param_int ins_p 1))\n"
                    "    (do (call pgw::pg_param_text ins_p \"Alice\"))\n"
                    "    (do (call pgw::pg_param_null ins_p))\n"
                    "    (let r_ins (call pg::pg_query_params pconn \"INSERT INTO users (id, name, bio) VALUES ($1, $2, $3)\" ins_p))\n"
                    "    (if (or (not (get r_ins ok)) (ne (get r_ins rows_affected) 1)) (then (ret 45)))\n"
                    "    (let fn_tx1 (lambda pg::PgTxFn (cap) (params (mut c pg::PgConn))\n"
                    "      (let tp (call pgw::pg_params_new))\n"
                    "      (do (call pgw::pg_param_int tp 2))\n"
                    "      (do (call pgw::pg_param_text tp \"Bob\"))\n"
                    "      (do (call pgw::pg_param_text tp \"builder\"))\n"
                    "      (let rr (call pg::pg_query_params c \"INSERT INTO users (id, name, bio) VALUES ($1, $2, $3)\" tp))\n"
                    "      (ret (select (get rr ok) 1 -1))))\n"
                    "    (let tx_ok (call pg::pg_with_tx pconn fn_tx1))\n"
                    "    (if (ne tx_ok 1) (then (ret 46)))\n"
                    "    (let fn_tx2 (lambda pg::PgTxFn (cap) (params (mut c pg::PgConn))\n"
                    "      (let _r (call pg::pg_exec c \"INSERT INTO users (id, name, bio) VALUES (3, 'Ghost', NULL)\"))\n"
                    "      (ret -9)))\n"
                    "    (let tx_rb (call pg::pg_with_tx pconn fn_tx2))\n"
                    "    (if (ne tx_rb -9) (then (ret 47)))\n"
                    "    (let qp (call pgw::pg_params_new))\n"
                    "    (do (call pgw::pg_param_int qp 1))\n"
                    "    (let r_sel (call pg::pg_query_params pconn \"SELECT id, name, bio FROM users WHERE id >= $1 ORDER BY id\" qp))\n"
                    "    (if (or (not (get r_sel ok)) (ne (get r_sel row_count) 2) (ne (get r_sel col_count) 3)) (then (ret 48)))\n"
                    "    (if (or (ne (call pg::pg_result_cell_int r_sel 0 0) 1) (not (call cur::bytes_eq (call pg::pg_result_cell r_sel 0 1) \"Alice\")) (not (call pg::pg_result_is_null r_sel 0 2))) (then (ret 49)))\n"
                    "    (if (not (call cur::bytes_eq (call pg::pg_result_cell r_sel 1 2) \"builder\")) (then (ret 50)))\n"
                    "    (let jout (call pg::pg_result_to_json r_sel))\n"
                    "    (if (or (lt (call cur::index_of_slice jout 0 \"\\\"name\\\":\\\"Alice\\\"\") 0) (lt (call cur::index_of_slice jout 0 \"\\\"bio\\\":null\") 0)) (then (ret 51)))\n"
                    "    (do (call pg::pg_close pconn))\n"
                    "    (let pp (call pgpool::pg_pool_new pcfg 2))\n"
                    "    (let fn_cnt (lambda pg::PgTxFn (cap) (params (mut c pg::PgConn))\n"
                    "      (let rr (call pg::pg_exec c \"SELECT count(*) FROM users\"))\n"
                    "      (ret (call pg::pg_result_cell_int rr 0 0))))\n"
                    "    (let c_cnt (call pgpool::pg_pool_with_tx pp fn_cnt))\n"
                    "    (if (ne c_cnt 2) (then (ret 52)))\n"
                    "    (do (call pgpool::pg_pool_close pp))\n"
                    "    (ret 0)))\n\n"
                    "  (fn main (params) (eff alloc io clock fs net rng) (ret i64) (body\n"
                    f"    (let ca_pem (host fs.read_bytes \"{ca_lit}\"))\n"
                    "    (let e1 (call run_sqlite))\n"
                    "    (if (ne e1 0) (then (ret e1)))\n"
                    "    (let e2 (call run_redis ca_pem))\n"
                    "    (if (ne e2 0) (then (ret e2)))\n"
                    "    (let e3 (call run_postgres ca_pem))\n"
                    "    (if (ne e3 0) (then (ret e3)))\n"
                    "    (do (host io.write_bytes \"DB_DRIVERS_E2E_OK\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

                out_bin = ws / exe("db_e2e")
                run_cmd([self.terrane, "build", "plates/db_e2e", "--native", "--no-cache", "-o", str(out_bin)], cwd=ws)
                res = run_cmd([str(out_bin)], cwd=ws)
                assert res.stdout == b"DB_DRIVERS_E2E_OK", f"db_e2e failed: out={res.stdout!r} err={res.stderr!r}"
                assert r_metrics["hello3"] >= 2 and r_metrics["tls_conns"] >= 2, f"expected Redis TLS+HELLO3: {r_metrics}"
                assert pg_metrics["ssl_upgrades"] >= 2 and pg_metrics["scram_ok"] >= 2, f"expected PG STARTTLS+SCRAM: {pg_metrics}"

                # 5. Cross-compile db_e2e to all 4 native targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    tb = ws / f"db_e2e_{tgt}"
                    run_cmd([self.terrane, "build", "plates/db_e2e", "--native", "--target", tgt, "-o", str(tb)], cwd=ws)
                    assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"
            finally:
                stop_ev.set()
                for ls in (r_tcp_ls, r_tls_ls, pg_ls):
                    try:
                        ls.close()
                    except OSError:
                        pass
                pg_db.close()

    def test_datetime_regex_and_worker_supervision(self) -> None:
        """Suite #57: End-to-end native verification of std/time/datetime (RFC 3339 + IANA DST),
        std/text/{regex,url} (Z3-bounded linear-time Thompson NFA ReDoS immunity + RFC 3986 URLs),
        ext/host/{cron,worker} (5-field cron, CancelToken, ConcurrencyLimit, supervised restart backoff,
        interval runner, and live OS SIGTERM graceful drain) plus 4-target cross-compilation."""
        import signal

        run_cmd([self.terrane, "test", "plates/std/time"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/std/text"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/host"], cwd=self.repo_root)

        with tempfile.TemporaryDirectory(prefix="trn_dt_re_wk_") as td:
            ws = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")
            app = ws / "plates" / "sup_demo"
            (app / ".trn").mkdir(parents=True)
            deps = (
                "## Dependencies\n"
                "- `std` (allow: `alloc, async, io, clock, fs, net, rng`)\n"
                "- `ext/host` (allow: `alloc, async, clock, fs, http, io, net, rng`)\n\n"
            )
            (app / "_plate.trn.v.md").write_text(
                "# sup_demo\n\n## Permissions\n- Only: `alloc, async, io, clock, fs, http, net, rng`\n\n"
                + deps
                + "## Entrypoint\n- `main`\n\n"
                "## Limits\n- Wasm size: <= 448 KB\n- Memory: <= 4 MB\n- Fuel: <= 10,000,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (app / "main.trn.v.md").write_text(
                "# sup_demo/main\n\n## Permissions\n- Only: `alloc, async, io, clock, fs, http, net, rng`\n\n"
                + deps
                + "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (app / ".trn" / "main.trn").write_text(
                "(module sup_demo/main\n"
                "  (use std/core/cursor as cur)\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use std/time/datetime as dt)\n"
                "  (use std/text/regex as re)\n"
                "  (use std/text/url as url)\n"
                "  (use ext/host/cron as cron)\n"
                "  (use ext/host/worker as wk)\n\n"
                "  (fn check_dt_regex_url (params) (eff alloc) (ret i64) (body\n"
                "    (let d1 (call dt::parse_rfc3339 \"2025-07-15T18:00:00.5Z\"))\n"
                "    (let chi (call dt::in_timezone d1 \"America/Chicago\"))\n"
                "    (if (not (call cur::bytes_eq (call dt::format_rfc3339 chi) \"2025-07-15T13:00:00.5-05:00\")) (then (ret 10)))\n"
                "    ; 200-char adversarial ReDoS input against (a+)+b finishes linearly in microseconds!\n"
                "    (let evil (call sb::str_buf_new 256))\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 200))) (decreases (sub 200 i)) (lt i 200)\n"
                "      (do (call sb::str_buf_push_u8 evil 97))\n"
                "      (set i (add i 1)))\n"
                "    (do (call sb::str_buf_push_u8 evil 99))\n"
                "    (let evil_s (call sb::str_buf_finish evil))\n"
                "    (let rx (call re::regex_compile \"(a+)+b\"))\n"
                "    (if (call re::regex_is_match rx evil_s) (then (ret 11)))\n"
                "    (let u (call url::url_parse \"https://[::1]:9443/api?msg=hi+there\"))\n"
                "    (if (or (ne (get u port) 9443) (not (call cur::bytes_eq (call url::query_get (get u query) \"msg\") \"hi there\"))) (then (ret 12)))\n"
                "    (let ce (call cron::cron_parse \"0 12 * * 1-5\"))\n"
                "    (if (not (call cron::cron_is_valid ce)) (then (ret 13)))\n"
                "    (ret 0)))\n\n"
                "  (fn check_supervisor (params) (eff alloc async clock fs http io net rng) (ret i64) (body\n"
                "    ; 1. Bounded ConcurrencyLimit (cap=2: 2 acquire ok, 3rd returns -2, cancel returns -3)\n"
                "    (let lim (call wk::concurrency_limit_new 2))\n"
                "    (if (not (call wk::concurrency_try_acquire lim)) (then (ret 20)))\n"
                "    (if (not (call wk::concurrency_try_acquire lim)) (then (ret 21)))\n"
                "    (if (call wk::concurrency_try_acquire lim) (then (ret 22)))\n"
                "    (let tok (call wk::cancel_token_new))\n"
                "    (let nop_w (lambda wk::WorkerFn (cap) (params (val _t wk::CancelToken)) (ret 7)))\n"
                "    (if (ne (call wk::with_concurrency_limit lim tok nop_w) -2) (then (ret 23)))\n"
                "    (do (call wk::concurrency_release lim))\n"
                "    (if (ne (call wk::with_concurrency_limit lim tok nop_w) 7) (then (ret 24)))\n"
                "    (do (call wk::cancel_trigger tok))\n"
                "    (if (ne (call wk::with_concurrency_limit lim tok nop_w) -3) (then (ret 25)))\n"
                "    (do (call wk::concurrency_release lim))\n"
                "    (if (ne (call wk::concurrency_in_flight lim) 0) (then (ret 26)))\n"
                "    ; 2. Supervised worker fails twice (-1), auto-restarts with backoff, succeeds (42) on 3rd try\n"
                "    (let sup (call wk::supervisor_new 2000 4 5))\n"
                "    (let tries (alloc 1))\n"
                "    (store tries 0 0)\n"
                "    (let flaky (lambda wk::WorkerFn (cap (tries buf)) (params (val _t wk::CancelToken))\n"
                "      (if (lt (len tries) 1) (then (ret -1)))\n"
                "      (let n0 (load tries 0))\n"
                "      (if (or (lt n0 0) (ge n0 100)) (then (ret -1)))\n"
                "      (let n (add n0 1))\n"
                "      (store tries 0 n)\n"
                "      (if (lt n 3) (then (ret -1)))\n"
                "      (ret 42)))\n"
                "    (let wrc (call wk::supervisor_run_supervised sup flaky))\n"
                "    (if (or (ne wrc 42) (ne (call wk::supervisor_restarts sup) 2)) (then (ret 27)))\n"
                "    ; 3. Periodic interval runner executes 3 ticks cleanly\n"
                "    (let tick_fn (lambda wk::JobTickFn (cap) (params (val _t wk::CancelToken) (val _idx i64)) (ret 0)))\n"
                "    (let ticks (call wk::supervisor_run_interval sup 5 3 tick_fn))\n"
                "    (if (or (ne ticks 3) (ne (call wk::supervisor_runs sup) 3)) (then (ret 28)))\n"
                "    (if (not (call wk::supervisor_drain sup)) (then (ret 29)))\n"
                "    (ret 0)))\n\n"
                "  (fn run_sigterm_daemon (params) (eff alloc async clock fs http io net rng) (ret i64) (body\n"
                "    (let sup (call wk::supervisor_new 3000 0 10))\n"
                "    (do (host io.write_bytes \"READY\\n\"))\n"
                "    (let tick_fn (lambda wk::JobTickFn (cap) (params (val _t wk::CancelToken) (val _idx i64)) (ret 0)))\n"
                "    (let _t (call wk::supervisor_run_interval sup 50 0 tick_fn))\n"
                "    (if (not (call wk::supervisor_drain sup)) (then (ret 40)))\n"
                "    (do (host io.write_bytes \"DRAINED_OK\\n\"))\n"
                "    (ret 0)))\n\n"
                "  (fn main (params (ref args bytes)) (eff alloc async clock fs http io net rng) (ret i64) (body\n"
                "    (if (ge (call cur::index_of_slice args 0 \"daemon\") 0)\n"
                "      (then (ret (call run_sigterm_daemon))))\n"
                "    (let e1 (call check_dt_regex_url))\n"
                "    (if (ne e1 0) (then (ret e1)))\n"
                "    (let e2 (call check_supervisor))\n"
                "    (if (ne e2 0) (then (ret e2)))\n"
                "    (do (host io.write_bytes \"DT_REGEX_SUPERVISOR_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )

            out_bin = ws / exe("sup_demo")
            run_cmd([self.terrane, "build", "plates/sup_demo", "--native", "--no-cache", "-o", str(out_bin)], cwd=ws)
            res = run_cmd([str(out_bin)], cwd=ws)
            assert res.stdout == b"DT_REGEX_SUPERVISOR_OK", f"sup_demo failed: out={res.stdout!r} err={res.stderr!r}"

            # Live POSIX SIGTERM graceful drain test
            if os.name != "nt":
                dproc = subprocess.Popen(
                    [str(out_bin), "daemon"],
                    cwd=ws,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                try:
                    assert dproc.stdout is not None
                    ready_ln = dproc.stdout.readline()
                    assert ready_ln.strip() == b"READY", f"expected READY, got {ready_ln!r}"
                    dproc.send_signal(signal.SIGTERM)
                    rest_out, rest_err = dproc.communicate(timeout=5.0)
                    assert dproc.returncode == 0 and b"DRAINED_OK" in rest_out, (
                        f"SIGTERM drain failed: rc={dproc.returncode} out={rest_out!r} err={rest_err!r}"
                    )
                finally:
                    if dproc.poll() is None:
                        dproc.kill()
                        dproc.wait(timeout=3.0)

            # Cross-compile to all 4 native targets
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                tb = ws / f"sup_demo_{tgt}"
                run_cmd([self.terrane, "build", "plates/sup_demo", "--native", "--target", tgt, "-o", str(tb)], cwd=ws)
                assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"

    def test_browser_pwa_device_and_peercall(self) -> None:
        """Suite #58: ext/browser/{pwa,device} (PWA manifest, Service Worker, Files API, Camera/Mic,
        Notifications, Clipboard, WebSockets, 1:1 WebRTC) + examples/peercall end-to-end."""
        import base64
        import urllib.request

        res_br = run_cmd([self.terrane, "verify", "plates/ext/browser"], cwd=self.repo_root)
        assert b"verify dir ok:" in res_br.stdout, f"ext/browser verify failed:\n{res_br.stdout}\n{res_br.stderr}"
        res_bt = run_cmd([self.terrane, "test", "plates/ext/browser"], cwd=self.repo_root)
        assert b"test ok:" in res_bt.stdout, f"ext/browser test failed:\n{res_bt.stdout}\n{res_bt.stderr}"

        res_pv = run_cmd([self.terrane, "verify", "examples/peercall"], cwd=self.repo_root)
        assert b"verify dir ok: 2/2" in res_pv.stdout, f"peercall verify failed:\n{res_pv.stdout}\n{res_pv.stderr}"

        assert not (self.repo_root / "examples" / "peercall" / "assets" / "client.wasm").exists(), (
            "examples/peercall/assets/client.wasm should not be checked in (auto-built from client/app.trn.v.md)"
        )
        with tempfile.TemporaryDirectory(prefix="trn_peercall_") as td:
            out_dir = Path(td)
            re_client = out_dir / "app.wasm"
            run_cmd(
                [self.terrane, "emit", "examples/peercall/client/app.trn.v.md", "-o", str(re_client), "--no-cache"],
                cwd=self.repo_root,
            )
            checked_client = re_client.read_bytes()
            assert checked_client.startswith(b"\x00asm\x01\x00\x00\x00") and len(checked_client) < 65536
            assert b"js.call" in checked_client and b"js.to_bytes" in checked_client and b"__indirect_function_table" in checked_client

            # 1. Live V8 execution of peercall/client.wasm with real TerraneWasm + TerraneDevice bridges
            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                br_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
                pwa_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "pwa.trn").read_text(encoding="utf-8")
                m_br = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', br_trn)
                m_dv = re.search(r'\(const DEVICE_BRIDGE_JS bytes "(.*)"\)', pwa_trn)
                assert m_br and m_dv
                bridge_js = m_br.group(1).replace('\\"', '"').replace("\\n", "\n")
                device_js = m_dv.group(1).replace('\\"', '"').replace("\\n", "\n")
                harness = out_dir / "peercall_v8.mjs"
                harness.write_text(
                    "import fs from 'node:fs';\n"
                    "function mkEl(id) {\n"
                    "  const ls = {}, classes = new Set();\n"
                    "  return {\n"
                    "    id, textContent: '', innerHTML: '', outerHTML: '',\n"
                    "    value: id === '#room-input' ? 'demo' : id === '#nick-input' ? 'Alice' : '',\n"
                    "    attrs: {}, classes, srcObject: null, muted: false, playsInline: false,\n"
                    "    play() { return Promise.resolve(); },\n"
                    "    setAttribute(k, v) { this.attrs[k] = v; }, getAttribute(k) { return this.attrs[k] ?? null; },\n"
                    "    classList: { add(c) { classes.add(c); }, remove(c) { classes.delete(c); } },\n"
                    "    insertAdjacentHTML(_m, h) { this.innerHTML += h; },\n"
                    "    addEventListener(ev, fn) { (ls[ev] = ls[ev] || []).push(fn); },\n"
                    "    dispatch(ev, e) { for (const fn of (ls[ev] || [])) fn(e || { preventDefault() {} }); },\n"
                    "  };\n"
                    "}\n"
                    "const els = {};\n"
                    "for (const id of ['#wasm-badge','#conn-badge','#conn-txt','#peer-count','#copy-btn','#notify-btn','#join-form','#room-input','#nick-input','#call-status','#remote-video','#local-video','#stage-empty','#call-btn','#mic-btn','#cam-btn','#hangup-btn','#chat-status','#chat-log','#chat-form','#chat-input','#file-btn','#toast-bar']) els[id] = mkEl(id);\n"
                    "const log = { sw: [], notif: [], clip: [], wsSent: [], tracksStopped: 0, downloads: [], ice: [] };\n"
                    "let activeWs = null;\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.location = { protocol: 'https:', host: 'box.ts.net', origin: 'https://box.ts.net', href: 'https://box.ts.net/?room=demo', pathname: '/', search: '?room=demo' };\n"
                    "globalThis.history = { pushState() {} };\n"
                    "globalThis.document = {\n"
                    "  querySelector: (s) => els[s] || null,\n"
                    "  querySelectorAll: () => [],\n"
                    "  addEventListener() {},\n"
                    "  body: { appendChild() {} },\n"
                    "  createElement(tag) { return { tag, style: {}, click() { if (tag === 'a') log.downloads.push({ href: this.href, download: this.download }); }, remove() {} }; },\n"
                    "};\n"
                    "globalThis.URL.createObjectURL = () => 'blob:mock-file';\n"
                    "globalThis.URL.revokeObjectURL = () => {};\n"
                    "const mockTracks = [\n"
                    "  { kind: 'video', enabled: true, stop() { log.tracksStopped++; } },\n"
                    "  { kind: 'audio', enabled: true, stop() { log.tracksStopped++; } },\n"
                    "];\n"
                    "Object.defineProperty(globalThis, 'navigator', { configurable: true, value: {\n"
                    "  serviceWorker: { register: async (u) => { log.sw.push(u); return { showNotification(t, o) { log.notif.push({ t, b: o.body }); } }; } },\n"
                    "  clipboard: { writeText: async (t) => { log.clip.push(t); } },\n"
                    "  mediaDevices: { getUserMedia: async () => ({ getTracks: () => mockTracks, getVideoTracks: () => [mockTracks[0]], getAudioTracks: () => [mockTracks[1]] }) },\n"
                    "}});\n"
                    "globalThis.Notification = class MockNotif { static permission = 'default'; static async requestPermission() { this.permission = 'granted'; return 'granted'; } constructor(t, o) { log.notif.push({ t, b: o.body }); } };\n"
                    "globalThis.WebSocket = class MockWS {\n"
                    "  constructor(url) { this.url = url; this.readyState = 1; activeWs = this; setTimeout(() => this.onopen && this.onopen(), 0); }\n"
                    "  send(m) { log.wsSent.push(m); }\n"
                    "  close() { this.readyState = 3; }\n"
                    "};\n"
                    "globalThis.RTCPeerConnection = class MockPC {\n"
                    "  constructor(cfg) { this.cfg = cfg; this.remoteDescription = null; this.connectionState = 'connected'; }\n"
                    "  getSenders() { return []; }\n"
                    "  addTrack() {}\n"
                    "  async createOffer() { return { type: 'offer', sdp: 'v=0\\r\\ns=offer-alice' }; }\n"
                    "  async createAnswer() { return { type: 'answer', sdp: 'v=0\\r\\ns=answer-alice' }; }\n"
                    "  async setLocalDescription(d) { this.localDescription = d; }\n"
                    "  async setRemoteDescription(d) { this.remoteDescription = d; }\n"
                    "  async addIceCandidate(c) { log.ice.push(c); }\n"
                    "  close() {}\n"
                    "};\n"
                    "globalThis.showOpenFilePicker = async () => [{ getFile: async () => ({ name: 'hello.txt', type: 'text/plain', size: 5, arrayBuffer: async () => new Uint8Array([72,101,108,108,111]).buffer }) }];\n"
                    f"{bridge_js}\n"
                    f"{device_js}\n"
                    f"const wasmBytes = new Uint8Array(fs.readFileSync({json.dumps(str(re_client))}));\n"
                    "const mod = await window.TerraneWasm.load(wasmBytes, { js: window.TerraneDevice.createBridge() });\n"
                    "const tick = () => new Promise(r => setTimeout(r, 15));\n"
                    "await tick();\n"
                    "if (log.sw[0] !== '/sw.js') throw new Error('SW not registered: ' + JSON.stringify(log.sw));\n"
                    "if (!activeWs || activeWs.url !== 'wss://box.ts.net/ws?room=demo&name=Alice') throw new Error('bad ws url: ' + (activeWs && activeWs.url));\n"
                    "if (els['#conn-txt'].textContent !== 'CONNECTED') throw new Error('not connected');\n"
                    "els['#copy-btn'].dispatch('click'); await tick();\n"
                    "if (log.clip[0] !== 'https://box.ts.net/?room=demo') throw new Error('bad clipboard: ' + JSON.stringify(log.clip));\n"
                    "els['#notify-btn'].dispatch('click'); await tick();\n"
                    "if (els['#notify-btn'].textContent !== 'Alerts On') throw new Error('notify not enabled');\n"
                    "els['#chat-input'].value = 'Hi Bob!'; els['#chat-form'].dispatch('submit'); await tick();\n"
                    "if (!log.wsSent.includes('chat|Alice|Hi Bob!')) throw new Error('chat not sent: ' + JSON.stringify(log.wsSent));\n"
                    "activeWs.onmessage({ data: 'chat|Bob|<img src=x onerror=1>' }); await tick();\n"
                    "if (!els['#chat-log'].innerHTML.includes('&lt;img src=x onerror=1&gt;')) throw new Error('XSS not escaped');\n"
                    "els['#call-btn'].dispatch('click'); await tick();\n"
                    "if (!log.wsSent.some(m => m.startsWith('offer|Alice|v=0'))) throw new Error('offer not sent: ' + JSON.stringify(log.wsSent));\n"
                    "els['#mic-btn'].dispatch('click'); if (!els['#mic-btn'].classes.has('muted')) throw new Error('mic not muted');\n"
                    "els['#cam-btn'].dispatch('click'); if (!els['#cam-btn'].classes.has('muted')) throw new Error('cam not muted');\n"
                    "activeWs.onmessage({ data: 'answer|Bob|v=0\\r\\ns=bob-ans' });\n"
                    "activeWs.onmessage({ data: 'ice|Bob|{\"candidate\":\"a=1\"}' }); await tick();\n"
                    "if (log.ice.length !== 1) throw new Error('ice not added');\n"
                    "els['#hangup-btn'].dispatch('click'); await tick();\n"
                    "if (!log.wsSent.includes('hangup|Alice') || log.tracksStopped < 2) throw new Error('hangup failed');\n"
                    "activeWs.onmessage({ data: 'offer|Bob|v=0\\r\\ns=bob-call' }); await tick();\n"
                    "if (!log.wsSent.some(m => m.startsWith('answer|Alice|v=0'))) throw new Error('auto-answer failed');\n"
                    "els['#file-btn'].dispatch('click'); await tick();\n"
                    "if (!log.wsSent.includes('file|Alice|hello.txt|text/plain|5|SGVsbG8=')) throw new Error('file not relayed: ' + JSON.stringify(log.wsSent));\n"
                    "els['#chat-log'].dispatch('click', { target: { value: '0' } }); await tick();\n"
                    "if (log.downloads.length !== 1 || log.downloads[0].download !== 'hello.txt') throw new Error('fileSave failed: ' + JSON.stringify(log.downloads));\n"
                    "if (mod.callText('format_size', 2048) !== '2 KB') throw new Error('format_size failed');\n"
                    "console.log('PEERCALL_V8_OK');\n",
                    encoding="utf-8",
                )
                cmd_js = [js_rt, "run", "--allow-read", str(harness)] if Path(js_rt).name.startswith("deno") else [js_rt, str(harness)]
                jr = run_cmd(cmd_js, cwd=out_dir)
                assert b"PEERCALL_V8_OK" in jr.stdout, f"peercall V8 test failed:\n{jr.stdout}\n{jr.stderr}"

            # 2. Build standalone native PeerCall binary, run probe, and test live HTTP + 2-peer WebSocket signaling
            bin_path = out_dir / exe("peercall")
            run_cmd(
                [self.terrane, "build", "examples/peercall", "--native", "--no-cache", "-o", str(bin_path)],
                cwd=self.repo_root,
            )
            auto_wasm = self.repo_root / "examples" / "peercall" / ".trn" / "build" / "client" / "app.wasm"
            assert auto_wasm.exists() and auto_wasm.read_bytes() == checked_client, (
                "auto-built examples/peercall/.trn/build/client/app.wasm missing or out of sync"
            )
            pr = run_cmd([str(bin_path), "probe"], cwd=out_dir)
            assert b"peercall probe ok:" in pr.stdout, f"probe failed: {pr.stdout!r} {pr.stderr!r}"

            # Pick free TCP port
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind(("127.0.0.1", 0))
                port = s.getsockname()[1]

            srv = subprocess.Popen(
                [str(bin_path), "serve", "--host", "127.0.0.1", "--port", str(port)],
                cwd=out_dir,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                # Poll /healthz until server is listening
                deadline = time.monotonic() + 5.0
                ready = False
                while time.monotonic() < deadline:
                    try:
                        with urllib.request.urlopen(f"http://127.0.0.1:{port}/healthz", timeout=0.5) as r:
                            if r.status == 200 and b'"ok":true' in r.read():
                                ready = True
                                break
                    except Exception:
                        time.sleep(0.025)
                assert ready, "peercall server failed to start"

                # Verify PWA routes: /, /manifest.webmanifest, /sw.js, hashed /static/app.*.wasm & /static/terrane.boot.*.mjs
                with urllib.request.urlopen(f"http://127.0.0.1:{port}/?room=alpha", timeout=2.0) as r:
                    html = r.read().decode("utf-8")
                assert 'value="alpha"' in html and 'rel="manifest"' in html
                assert "window.TerraneWasm=" in html and "window.TerraneDevice=" in html
                assert "TerraneDevice.createBridge(" not in html, (
                    "PeerCall should boot app.wasm via @wasm module tag, not inline TerraneWasm.load"
                )
                m_tag = re.search(
                    r'<script type="module" src="(/static/terrane\.boot\.[0-9a-f]{8}\.mjs)" '
                    r'data-wasm="(/static/app\.[0-9a-f]{8}\.wasm)" '
                    r'data-bridge="TerraneDevice\.createBridge" '
                    r'data-opts="\{&quot;maxFileBytes&quot;:360000\}"></script>',
                    html,
                )
                assert m_tag, f"missing @wasm module tag in PeerCall HTML"
                with urllib.request.urlopen(f"http://127.0.0.1:{port}{m_tag.group(1)}", timeout=2.0) as r:
                    boot_js = r.read().decode("utf-8")
                    assert "WebAssembly.instantiateStreaming" in boot_js and "export const load=" in boot_js
                with urllib.request.urlopen(f"http://127.0.0.1:{port}{m_tag.group(2)}", timeout=2.0) as r:
                    assert r.read() == checked_client

                with urllib.request.urlopen(f"http://127.0.0.1:{port}/manifest.webmanifest", timeout=2.0) as r:
                    assert "application/manifest+json" in r.headers.get("Content-Type", "")
                    man = json.loads(r.read().decode("utf-8"))
                    assert man["display"] == "standalone" and man["short_name"] == "PeerCall"

                with urllib.request.urlopen(f"http://127.0.0.1:{port}/sw.js", timeout=2.0) as r:
                    assert r.headers.get("Service-Worker-Allowed") == "/"
                    sw_body = r.read().decode("utf-8")
                    assert "notificationclick" in sw_body

                # Helper for minimal RFC 6455 client frames in Python (preserving coalesced leftover bytes!)
                def ws_open(path: str) -> tuple[socket.socket, bytearray]:
                    sock = socket.create_connection(("127.0.0.1", port), timeout=5.0)
                    key = base64.b64encode(os.urandom(16)).decode("ascii")
                    req = (
                        f"GET {path} HTTP/1.1\r\n"
                        f"Host: 127.0.0.1:{port}\r\n"
                        "Upgrade: websocket\r\n"
                        "Connection: Upgrade\r\n"
                        f"Sec-WebSocket-Key: {key}\r\n"
                        "Sec-WebSocket-Version: 13\r\n\r\n"
                    ).encode("ascii")
                    sock.sendall(req)
                    buf = b""
                    while b"\r\n\r\n" not in buf:
                        ch = sock.recv(4096)
                        assert ch, "EOF during WS upgrade"
                        buf += ch
                    hdr_part, rest = buf.split(b"\r\n\r\n", 1)
                    assert hdr_part.startswith(b"HTTP/1.1 101 "), f"bad WS upgrade: {hdr_part[:120]!r}"
                    return sock, bytearray(rest)

                def ws_send(conn: tuple[socket.socket, bytearray], text: str, op: int = 1) -> None:
                    sock = conn[0]
                    data = text.encode("utf-8")
                    mask = os.urandom(4)
                    hdr = bytearray([0x80 | op])
                    n = len(data)
                    if n < 126:
                        hdr.append(0x80 | n)
                    elif n < 65536:
                        hdr.append(0x80 | 126)
                        hdr.extend(struct.pack("!H", n))
                    else:
                        hdr.append(0x80 | 127)
                        hdr.extend(struct.pack("!Q", n))
                    hdr.extend(mask)
                    masked = bytes(b ^ mask[i & 3] for i, b in enumerate(data))
                    sock.sendall(bytes(hdr) + masked)

                def ws_recv_exact(conn: tuple[socket.socket, bytearray], n: int) -> bytes:
                    sock, rx = conn
                    while len(rx) < n:
                        ch = sock.recv(max(4096, n - len(rx)))
                        assert ch, "unexpected EOF"
                        rx.extend(ch)
                    out = bytes(rx[:n])
                    del rx[:n]
                    return out

                def ws_recv_text(conn: tuple[socket.socket, bytearray]) -> str:
                    b0, b1 = ws_recv_exact(conn, 2)
                    ln = b1 & 0x7F
                    if ln == 126:
                        ln = struct.unpack("!H", ws_recv_exact(conn, 2))[0]
                    elif ln == 127:
                        ln = struct.unpack("!Q", ws_recv_exact(conn, 8))[0]
                    return ws_recv_exact(conn, ln).decode("utf-8")

                alice = ws_open("/ws?room=alpha&name=Alice")
                bob = ws_open("/ws?room=alpha&name=Bob")
                charlie = ws_open("/ws?room=other&name=Charlie")
                try:
                    assert ws_recv_text(alice) == "joined|alpha|1"
                    assert ws_recv_text(bob) == "joined|alpha|2"
                    assert ws_recv_text(alice) == "peer_joined|Bob|2"
                    assert ws_recv_text(charlie) == "joined|other|1"

                    ws_send(alice, "chat|Alice|Hello Bob!")
                    assert ws_recv_text(bob) == "chat|Alice|Hello Bob!"

                    ws_send(alice, "offer|Alice|v=0\r\ns=peercall")
                    assert ws_recv_text(bob) == "offer|Alice|v=0\r\ns=peercall"

                    ws_send(bob, "answer|Bob|v=0\r\ns=accepted")
                    assert ws_recv_text(alice) == "answer|Bob|v=0\r\ns=accepted"

                    ws_send(bob, "file|Bob|hello.txt|text/plain|5|SGVsbG8=")
                    assert ws_recv_text(alice) == "file|Bob|hello.txt|text/plain|5|SGVsbG8="

                    # Room isolation: Charlie receives nothing from room 'alpha'
                    assert len(charlie[1]) == 0, f"room isolation violated (buffered): {bytes(charlie[1])!r}"
                    charlie[0].settimeout(0.15)
                    try:
                        leaked = charlie[0].recv(64)
                        raise AssertionError(f"room isolation violated: {leaked!r}")
                    except socket.timeout:
                        pass

                    ws_send(bob, "", op=8)
                    bob[0].close()
                    assert ws_recv_text(alice) == "peer_left|Bob|1"
                finally:
                    for sk, _rx in (alice, bob, charlie):
                        try:
                            sk.close()
                        except Exception:
                            pass
            finally:
                srv.terminate()
                try:
                    srv.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    srv.kill()
                    srv.wait(timeout=2.0)

            # 3. Cross-compile PeerCall to all 4 native targets
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                tb = out_dir / f"peercall_{tgt}"
                run_cmd(
                    [self.terrane, "build", "examples/peercall", "--native", "--target", tgt, "-o", str(tb)],
                    cwd=self.repo_root,
                )
                assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"

    def test_terrane_fetch_lockfiles_and_attenuation(self) -> None:
        """Suite #59: External Plate & Wasm Component dependency lockfiles (`terrane fetch`),
        supporting GitHub Release-style `.tar.gz` / `.wasm` HTTP URLs and OCI v1.1 registries
        with BLAKE3 pinning, `--frozen` / `--check`, tamper detection, and monotonic capability
        attenuation."""
        import gzip as _gzip
        import io as _io

        with tempfile.TemporaryDirectory(prefix="trn_fetch_") as td:
            ws = Path(td)
            # 1. Build a pure zero-import `.wasm` library (`add7`) and a WASI-importing `.wasm` (`sneaky`)
            src_pure = ws / "calc.trn"
            src_pure.write_text(
                "(module calc\n"
                "  (fn add7 (params (val x i64)) (eff) (ret i64) (body (ret (add x 7)))))\n",
                encoding="utf-8",
            )
            calc_wasm = ws / "calc.wasm"
            run_cmd([self.terrane, "emit", str(src_pure), "-o", str(calc_wasm), "--no-cache"], cwd=ws)
            calc_bytes = calc_wasm.read_bytes()
            assert calc_bytes.startswith(b"\x00asm")

            src_sneaky = ws / "sneaky.trn"
            src_sneaky.write_text(
                "(module sneaky\n"
                "  (fn leak (params) (eff io) (ret i64) (body (do (host io.write_bytes \"hi\")) (ret 1))))\n",
                encoding="utf-8",
            )
            sneaky_wasm = ws / "sneaky.wasm"
            run_cmd([self.terrane, "emit", str(src_sneaky), "-o", str(sneaky_wasm), "--no-cache"], cwd=ws)
            sneaky_bytes = sneaky_wasm.read_bytes()

            # 2. Build a `.tar.gz` external Plate archive (`acme/math`) for Release HTTP download
            tar_buf = _io.BytesIO()
            with tarfile.open(fileobj=tar_buf, mode="w", format=tarfile.USTAR_FORMAT) as tf:
                files_math = {
                    "_plate.trn.v.md": (
                        "# acme/math\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n"
                    ).encode("utf-8"),
                    "ops.trn.v.md": (
                        "# acme/math/ops\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                        "## Behavior\n\n### `triple(x: int) -> int`\n\n- Given `0 <= x <= 1000`\n"
                        "- Returns `result == x * 3`\n"
                    ).encode("utf-8"),
                    ".trn/ops.trn": (
                        "(module acme/math/ops\n"
                        "  (fn triple (params (val x i64)) (eff) (req (and (ge x 0) (le x 1000)))"
                        " (ens (eq result (mul x 3))) (ret i64) (body (ret (mul x 3)))))\n"
                    ).encode("utf-8"),
                }
                for rel, data in sorted(files_math.items()):
                    ti = tarfile.TarInfo(name=rel)
                    ti.size = len(data)
                    ti.mode = 0o644
                    ti.mtime = 0
                    tf.addfile(ti, _io.BytesIO(data))
            math_tgz = _gzip.compress(tar_buf.getvalue(), compresslevel=6, mtime=0)

            # 3. Also prepare a local Plate `acme/greet` to push to our in-process OCI v1.1 registry
            pub_ws = ws / "publish"
            greet_dir = pub_ws / "plates" / "acme" / "greet"
            (greet_dir / ".trn").mkdir(parents=True)
            (greet_dir / "_plate.trn.v.md").write_text(
                "# acme/greet\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (greet_dir / "hi.trn.v.md").write_text(
                "# acme/greet/hi\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n### `bonus() -> int`\n\n- Returns `result == 5`\n",
                encoding="utf-8",
            )
            (greet_dir / ".trn" / "hi.trn").write_text(
                "(module acme/greet/hi\n"
                "  (fn bonus (params) (eff) (ens (eq result 5)) (ret i64) (body (ret 5))))\n",
                encoding="utf-8",
            )

            # 4. In-process HTTP + OCI Distribution v1.1 mock server
            blobs: dict[str, bytes] = {}
            manifests: dict[str, bytes] = {}
            uploads: dict[str, bytearray] = {}
            downloads = {"math": 0, "calc": 0, "oci_man": 0}

            class Handler(http.server.BaseHTTPRequestHandler):
                def log_message(self, fmt: str, *args: object) -> None:
                    pass

                def do_HEAD(self) -> None:
                    if "/blobs/" in self.path:
                        dig = self.path.split("/blobs/", 1)[1]
                        if dig in blobs:
                            self.send_response(200)
                            self.send_header("Content-Length", str(len(blobs[dig])))
                            self.end_headers()
                            return
                    self.send_response(404)
                    self.end_headers()

                def do_POST(self) -> None:
                    if "/blobs/uploads/" in self.path:
                        uid = f"u{len(uploads) + 1}"
                        uploads[uid] = bytearray()
                        self.send_response(202)
                        self.send_header("Location", f"{self.path.split('?')[0]}{uid}")
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    self.send_response(404)
                    self.end_headers()

                def do_PUT(self) -> None:
                    n = int(self.headers.get("Content-Length", "0"))
                    body = self.rfile.read(n) if n > 0 else b""
                    if "/blobs/uploads/" in self.path and "digest=" in self.path:
                        dig = self.path.split("digest=", 1)[1].split("&", 1)[0]
                        blobs[dig] = body
                        self.send_response(201)
                        self.send_header("Docker-Content-Digest", dig)
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    if "/manifests/" in self.path:
                        key = self.path.split("/v2/", 1)[1]
                        manifests[key] = body
                        dig = "sha256:" + hashlib.sha256(body).hexdigest()
                        self.send_response(201)
                        self.send_header("Docker-Content-Digest", dig)
                        self.send_header("Content-Length", "0")
                        self.end_headers()
                        return
                    self.send_response(404)
                    self.end_headers()

                def do_GET(self) -> None:
                    if self.path == "/releases/acme-math-v1.0.0.tar.gz":
                        downloads["math"] += 1
                        self.send_response(200)
                        self.send_header("Content-Type", "application/gzip")
                        self.send_header("Content-Length", str(len(math_tgz)))
                        self.end_headers()
                        self.wfile.write(math_tgz)
                        return
                    if self.path == "/releases/calc.wasm":
                        downloads["calc"] += 1
                        self.send_response(200)
                        self.send_header("Content-Type", "application/wasm")
                        self.send_header("Content-Length", str(len(calc_bytes)))
                        self.end_headers()
                        self.wfile.write(calc_bytes)
                        return
                    if self.path == "/releases/sneaky.wasm":
                        self.send_response(200)
                        self.send_header("Content-Type", "application/wasm")
                        self.send_header("Content-Length", str(len(sneaky_bytes)))
                        self.end_headers()
                        self.wfile.write(sneaky_bytes)
                        return
                    if "/manifests/" in self.path:
                        key = self.path.split("/v2/", 1)[1]
                        if key in manifests:
                            downloads["oci_man"] += 1
                            data = manifests[key]
                            self.send_response(200)
                            self.send_header("Content-Type", "application/vnd.oci.image.manifest.v1+json")
                            self.send_header("Content-Length", str(len(data)))
                            self.end_headers()
                            self.wfile.write(data)
                            return
                    if "/blobs/" in self.path:
                        dig = self.path.split("/blobs/", 1)[1]
                        if dig in blobs:
                            data = blobs[dig]
                            self.send_response(200)
                            self.send_header("Content-Type", "application/octet-stream")
                            self.send_header("Content-Length", str(len(data)))
                            self.end_headers()
                            self.wfile.write(data)
                            return
                    self.send_response(404)
                    self.end_headers()

            srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
            port = srv.server_address[1]
            t = threading.Thread(target=srv.serve_forever, daemon=True)
            t.start()
            try:
                # Push `acme/greet` into the local OCI v1.1 registry
                run_cmd(
                    [self.terrane, "plate", "push", "acme/greet", f"oci://127.0.0.1:{port}/acme/greet:1.0.0"],
                    cwd=pub_ws,
                )

                # 5. Create consumer workspace referencing all 3 external deps
                app_ws = ws / "consumer"
                app_dir = app_ws / "plates" / "app"
                (app_dir / ".trn").mkdir(parents=True)
                (app_dir / "_plate.trn.v.md").write_text(
                    "# app\n\n"
                    "## Permissions\n- Only: `alloc, io`\n\n"
                    "## Dependencies\n"
                    f"- `acme/math` (from: `http://127.0.0.1:{port}/releases/acme-math-v1.0.0.tar.gz`, allow: `pure`)\n"
                    f"- `acme/greet` (from: `oci://127.0.0.1:{port}/acme/greet:1.0.0`, allow: `pure`)\n\n"
                    "## Wasm\n"
                    f"- `calc` <- `http://127.0.0.1:{port}/releases/calc.wasm` (allow: `alloc`)\n\n"
                    "## Limits\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (app_dir / "main.trn.v.md").write_text(
                    "# app/main\n\n"
                    "## Permissions\n- Only: `alloc, io`\n\n"
                    "## Dependencies\n"
                    "- `acme/math` (allow: `pure`)\n"
                    "- `acme/greet` (allow: `pure`)\n\n"
                    "## Limits\n- Overflow: checked\n\n"
                    "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                (app_dir / ".trn" / "main.trn").write_text(
                    "(module app/main\n"
                    "  (use acme/math/ops as ops)\n"
                    "  (use acme/greet/hi as hi)\n"
                    "  (use app/wasm/calc as calc)\n"
                    "  (fn main (params) (eff alloc io) (ret i64) (body\n"
                    "    (let a (call ops::triple 10))\n"
                    "    (let b (call hi::bonus))\n"
                    "    (let rt (call calc::open \"\" false))\n"
                    "    (let c (call calc::add7 rt 7))\n"
                    "    (if (or (lt c -1000) (gt c 1000)) (then (ret 1)))\n"
                    "    (let total (add (add a b) c))\n"
                    "    (do (host io.write_i64 total))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

                # 5a. `--frozen` must fail before `terrane.lock` exists
                fr_early = run_cmd([self.terrane, "fetch", "--frozen"], cwd=app_ws, expect_ok=False)
                assert fr_early.returncode != 0

                # 5b. `terrane fetch --json` pulls all 3 deps & writes deterministic `terrane.lock`
                res_f1 = run_cmd([self.terrane, "fetch", "--json"], cwd=app_ws)
                j1 = json.loads(res_f1.stdout.decode("utf-8"))
                assert j1["ok"] is True and j1["fetched"] == 3 and j1["verified"] == 0, j1
                lock_path = app_ws / "terrane.lock"
                lock1 = lock_path.read_text(encoding="utf-8")
                assert "version = 1" in lock1
                assert 'name = "acme/math"' in lock1 and 'name = "acme/greet"' in lock1 and 'name = "app/wasm/calc"' in lock1
                assert downloads["math"] == 1 and downloads["calc"] == 1 and downloads["oci_man"] == 1

                # 5c. Second `terrane fetch --frozen --json` & `--check --json` hit local cache (0 downloads)
                res_f2 = run_cmd([self.terrane, "fetch", "--frozen", "--json"], cwd=app_ws)
                j2 = json.loads(res_f2.stdout.decode("utf-8"))
                assert j2["ok"] is True and j2["fetched"] == 0 and j2["verified"] == 3, j2
                res_chk = run_cmd([self.terrane, "fetch", "--check", "--json"], cwd=app_ws)
                jc = json.loads(res_chk.stdout.decode("utf-8"))
                assert jc["ok"] is True and jc["verified"] == 3, jc
                assert downloads["math"] == 1 and downloads["calc"] == 1 and downloads["oci_man"] == 1

                # 5d. Verify + build native + run -> prints 49 (30 + 5 + 14)
                run_cmd([self.terrane, "verify", "plates/app/main.trn.v.md"], cwd=app_ws)
                app_bin = app_ws / exe("app_bin")
                run_cmd([self.terrane, "build", "app", "--native", "--no-cache", "-o", str(app_bin)], cwd=app_ws)
                run_out = run_cmd([str(app_bin)], cwd=app_ws)
                assert run_out.stdout == b"49", f"expected 49, got {run_out.stdout!r}"

                # 5e. Semantic tamper detection on vendored external Plate (caught by both `--check` and `terrane verify`!)
                vendored_ops = app_ws / ".terrane" / "vendor" / "plates" / "acme" / "math" / ".trn" / "ops.trn"
                orig_ops = vendored_ops.read_bytes()
                vendored_ops.write_bytes(orig_ops.replace(b"(mul x 3)", b"(mul x 4)"))
                bad_chk = run_cmd([self.terrane, "fetch", "--check"], cwd=app_ws, expect_ok=False)
                assert bad_chk.returncode != 0, "fetch --check should reject tampered vendored plate"
                bad_ver = run_cmd([self.terrane, "verify", "plates/app", "--no-cache"], cwd=app_ws, expect_ok=False)
                assert bad_ver.returncode != 0, "terrane verify should reject tampered plate against terrane.lock"
                vendored_ops.write_bytes(orig_ops)

                # 5f. Tamper detection on vendored `.wasm` binary
                vendored_wasm = app_ws / ".terrane" / "vendor" / "wasm" / "app" / "calc.wasm"
                orig_wasm = vendored_wasm.read_bytes()
                vendored_wasm.write_bytes(orig_wasm + b"\x00")
                bad_wver = run_cmd([self.terrane, "verify", "plates/app", "--no-cache"], cwd=app_ws, expect_ok=False)
                assert bad_wver.returncode != 0, "terrane verify should reject tampered wasm against terrane.lock"
                vendored_wasm.write_bytes(orig_wasm)

                # 5g. Monotonic capability attenuation: WASI-importing `.wasm` rejected when `allow: alloc`
                sneaky_ws = ws / "sneaky_consumer"
                s_dir = sneaky_ws / "plates" / "bad"
                s_dir.mkdir(parents=True)
                (s_dir / "_plate.trn.v.md").write_text(
                    "# bad\n\n## Permissions\n- Only: `alloc`\n\n## Wasm\n"
                    f"- `sneaky` <- `http://127.0.0.1:{port}/releases/sneaky.wasm` (allow: `alloc`)\n",
                    encoding="utf-8",
                )
                bad_att = run_cmd([self.terrane, "fetch"], cwd=sneaky_ws, expect_ok=False)
                assert bad_att.returncode != 0 and b"capability attenuation denied" in bad_att.stderr, (
                    f"expected attenuation rejection, got rc={bad_att.returncode} err={bad_att.stderr!r}"
                )
                assert not (sneaky_ws / ".terrane" / "vendor" / "wasm" / "bad" / "sneaky.wasm").exists()

                # 5h. Cross-compile `app` (with fetched Plates + fetched Wasm) across all 4 targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    tb = app_ws / f"app_{tgt}"
                    run_cmd([self.terrane, "build", "app", "--native", "--target", tgt, "-o", str(tb)], cwd=app_ws)
                    assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"
            finally:
                srv.shutdown()
                srv.server_close()

    # ------------------------------------------------------------------
    # Suite 60: Native f64 math intrinsics & Z3-verified std/math (float + Decimal)
    # ------------------------------------------------------------------
    def test_numeric_f64_intrinsics_and_decimal(self) -> None:
        # 1. Verify & run native unit/scenario tests on plates/std/math
        r_ver = run_cmd([self.terrane, "verify", "plates/std/math"], cwd=self.repo_root)
        assert b"2/2 spec(s) passed" in r_ver.stdout, r_ver.stdout
        r_tst = run_cmd([self.terrane, "test", "plates/std/math"], cwd=self.repo_root)
        assert b"1/1 test suite(s) passed" in r_tst.stdout, r_tst.stdout

        # 2. Build & run a live app exercising all 23 f64 intrinsics, transcendentals, and Decimal
        with tempfile.TemporaryDirectory(prefix="trn_num_") as td:
            ws = Path(td)
            p_dir = ws / "plates" / "numdemo"
            t_dir = p_dir / ".trn"
            t_dir.mkdir(parents=True)
            (p_dir / "_plate.trn.v.md").write_text(
                "# numdemo\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/math` (allow: `alloc`)\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Fuel: <= 2000000\n",
                encoding="utf-8",
            )
            (p_dir / "main.trn.v.md").write_text(
                "# numdemo/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/math` (allow: `alloc`)\n\n"
                "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\nRuns numeric checks.\n",
                encoding="utf-8",
            )
            (t_dir / "main.trn").write_text(
                "(module numdemo/main\n"
                "  (use std/math/float as flt)\n"
                "  (use std/math/decimal as dec)\n"
                "  (const SQRT_IN f64 144.0)\n"
                "  (fn main\n"
                "    (params)\n"
                "    (eff alloc io)\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let r1 (fadd (fsqrt SQRT_IN) (fsub (fmul 2.5 4.0) (fdiv 6.0 2.0))))\n"
                "      (let r2 (fadd (fadd (ffloor -2.3) (fceil 2.1)) (fadd (ftrunc -2.9) (fnearest 2.5))))\n"
                "      (let qn (call flt::nan))\n"
                "      (let nan_ok (and (not (feq qn qn)) (fne qn qn) (not (flt qn 0.0)) (not (fle qn 0.0)) (not (fgt qn 0.0)) (not (fge qn 0.0))))\n"
                "      (let trig_id (fadd (fmul (call flt::sin 0.9) (call flt::sin 0.9)) (fmul (call flt::cos 0.9) (call flt::cos 0.9))))\n"
                "      (let exp_ln (call flt::ln (call flt::exp 2.75)))\n"
                "      (let pw (call flt::pow 2.0 8.0))\n"
                "      (let a2 (call flt::atan2 1.0 1.0))\n"
                "      (let d_sum (call dec::dec_add (call dec::dec_parse \"0.1\") (call dec::dec_parse \"0.2\")))\n"
                "      (let inv (call dec::dec_rescale (call dec::dec_mul (call dec::dec_parse \"123456789012.34\") (call dec::dec_parse \"1.0825\")) 2 dec::ROUND_HALF_EVEN))\n"
                "      (let q7 (call dec::dec_div (call dec::dec_from_i64 100) (call dec::dec_from_i64 7) 4 dec::ROUND_HALF_EVEN))\n"
                "      (let b2 (call dec::dec_rescale (call dec::dec_parse \"2.5\") 0 dec::ROUND_HALF_EVEN))\n"
                "      (let b3 (call dec::dec_rescale (call dec::dec_parse \"3.5\") 0 dec::ROUND_HALF_EVEN))\n"
                "      (let p_f (call dec::parse_f64 \"-1.25e2\"))\n"
                "      (let _0 (host io.write_bytes \"r1=\"))\n"
                "      (let _1 (host io.write_bytes (call dec::format_f64 r1 2)))\n"
                "      (let _2 (host io.write_bytes \" r2=\"))\n"
                "      (let _3 (host io.write_bytes (call dec::format_f64 r2 1)))\n"
                "      (let _4 (host io.write_bytes \" nan=\"))\n"
                "      (let _5 (host io.write_i64 (select nan_ok 1 0)))\n"
                "      (let _6 (host io.write_bytes \" trig=\"))\n"
                "      (let _7 (host io.write_bytes (call dec::format_f64 trig_id 6)))\n"
                "      (let _8 (host io.write_bytes \" expln=\"))\n"
                "      (let _9 (host io.write_bytes (call dec::format_f64 exp_ln 4)))\n"
                "      (let _a (host io.write_bytes \" pow=\"))\n"
                "      (let _b (host io.write_bytes (call dec::format_f64 pw 0)))\n"
                "      (let _c (host io.write_bytes \" pi4=\"))\n"
                "      (let _d (host io.write_bytes (call dec::format_f64 a2 6)))\n"
                "      (let _e (host io.write_bytes \" dec=\"))\n"
                "      (let _f (host io.write_bytes (call dec::dec_format d_sum)))\n"
                "      (let _g (host io.write_bytes \" inv=\"))\n"
                "      (let _h (host io.write_bytes (call dec::dec_format inv)))\n"
                "      (let _i (host io.write_bytes \" q7=\"))\n"
                "      (let _j (host io.write_bytes (call dec::dec_format q7)))\n"
                "      (let _k (host io.write_bytes \" bank=\"))\n"
                "      (let _l (host io.write_bytes (call dec::dec_format b2)))\n"
                "      (let _m (host io.write_bytes \"/\"))\n"
                "      (let _n (host io.write_bytes (call dec::dec_format b3)))\n"
                "      (let _o (host io.write_bytes \" pf=\"))\n"
                "      (let _p (host io.write_bytes (call dec::format_f64 p_f 1)))\n"
                "      (let _q (host io.write_bytes \"\\n\"))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )
            for sub in ("core", "alloc", "math"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
            expected = (
                b"r1=19.00 r2=0.0 nan=1 trig=1.000000 expln=2.7500 pow=256 "
                b"pi4=0.785398 dec=0.3 inv=133641974105.86 q7=14.2857 bank=2/4 pf=-125.0\n"
            )
            # 2a. Wasm execution (`terrane run`)
            r_wasm = run_cmd([self.terrane, "run", "numdemo"], cwd=ws)
            assert r_wasm.stdout == expected, f"wasm stdout mismatch:\n got: {r_wasm.stdout!r}\n exp: {expected!r}"

            # 2b. Native host binary execution (`terrane build --native`)
            nat_bin = ws / ("numdemo.exe" if os.name == "nt" else "numdemo")
            run_cmd([self.terrane, "build", "numdemo", "--native", "-o", str(nat_bin)], cwd=ws)
            r_nat = run_cmd([str(nat_bin)], cwd=ws)
            assert r_nat.stdout == expected, f"native stdout mismatch:\n got: {r_nat.stdout!r}\n exp: {expected!r}"

            # 2c. LLVM IR backend (`--target llvm`) + live `clang` run when available
            ll_path = ws / "numdemo.ll"
            run_cmd(
                [self.terrane, "build", "numdemo", "--native", "--target", "llvm", "-o", str(ll_path)],
                cwd=ws,
            )
            ll_txt = ll_path.read_text(encoding="utf-8")
            assert "@llvm.sqrt.f64" in ll_txt and "fadd double" in ll_txt and "fcmp oeq double" in ll_txt
            clang_bin = shutil.which("clang")
            if clang_bin and os.name != "nt":
                ll_exe = ws / "numdemo_llvm"
                run_cmd([clang_bin, "-O2", "-Wno-override-module", str(ll_path), "-o", str(ll_exe), "-lm"], cwd=ws)
                r_ll = run_cmd([str(ll_exe)], cwd=ws)
                assert r_ll.stdout == expected, f"llvm stdout mismatch:\n got: {r_ll.stdout!r}\n exp: {expected!r}"

            # 2d. 4-target cross-compilation (x86-64 ELF/PE + ARM64 ELF/Mach-O)
            for tgt, magic in (
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ):
                tb = ws / f"numdemo_{tgt}"
                run_cmd([self.terrane, "build", "numdemo", "--native", "--target", tgt, "-o", str(tb)], cwd=ws)
                assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"

    # ------------------------------------------------------------------
    # Suite 61: Language Server Protocol (`terrane lsp`) live interactive stdio
    # ------------------------------------------------------------------
    def test_terrane_lsp_server(self) -> None:
        # 1. Verify & run native cli/lsp unit tests
        r_ver = run_cmd([self.terrane, "verify", "plates/cli/lsp"], cwd=self.repo_root)
        assert b"2/2 spec(s) passed" in r_ver.stdout, r_ver.stdout
        r_tst = run_cmd([self.terrane, "test", "plates/cli/lsp"], cwd=self.repo_root)
        assert b"1/1 test suite(s) passed" in r_tst.stdout, r_tst.stdout

        # 2. Launch live interactive `terrane lsp` against a workspace with `.trn.v.md`, `.trn`, and Pave `views/`
        with tempfile.TemporaryDirectory(prefix="trn_lsp_") as td:
            ws = Path(td)
            p_dir = ws / "plates" / "demo"
            t_dir = p_dir / ".trn"
            v_dir = p_dir / "views"
            a_dir = p_dir / "assets"
            t_dir.mkdir(parents=True)
            v_dir.mkdir(parents=True)
            a_dir.mkdir(parents=True)
            (a_dir / "app.css").write_text("body { color: #eee; }\n", encoding="utf-8")
            (a_dir / "icon.svg").write_text("<svg viewBox=\"0 0 16 16\"></svg>\n", encoding="utf-8")
            (p_dir / "_plate.trn.v.md").write_text(
                "# demo\n\n## Permissions\n- Only: `alloc`\n\n## Assets\n"
                "- `/static/` <- `assets/` (embed)\n",
                encoding="utf-8",
            )
            spec_path = p_dir / "calc.trn.v.md"
            trn_path = t_dir / "calc.trn"
            view_path = v_dir / "page.html"
            valid_spec = (
                "# demo/calc\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Wasm size: <= 8 KB\n\n"
                "## Behavior\n\n### `add_one(x: int) -> int`\n\nAdds one to `x`.\n\n"
                "- Given `x >= 0`\n- Returns `result == x + 1`\n"
            )
            valid_trn = (
                "(module demo/calc\n"
                "  (use std/math/float as flt)\n"
                "  (fn add_one\n"
                "    (params (val x i64))\n"
                "    (eff)\n"
                "    (ret i64)\n"
                "    (body (ret (add x 1))))\n"
                "  (fn use_it\n"
                "    (params (val x i64))\n"
                "    (eff)\n"
                "    (ret f64)\n"
                "    (body\n"
                "      (let y (call add_one x))\n"
                "      (ret (call flt::exp (i64_to_f64 y)))))\n"
                ")\n"
            )
            valid_view = (
                "<!-- @params title: bytes -->\n"
                "<link rel=\"stylesheet\" href=\"@asset('app.css')\">\n"
                "<span>@svg('icon.svg')</span>\n"
                "<h1>{{ title }}</h1>\n"
            )
            spec_path.write_text(valid_spec, encoding="utf-8")
            trn_path.write_text(valid_trn, encoding="utf-8")
            view_path.write_text(valid_view, encoding="utf-8")

            def to_uri(p: Path) -> str:
                return p.resolve().as_uri()

            def send_msg(proc: subprocess.Popen, obj: dict) -> None:
                body = json.dumps(obj, separators=(",", ":")).encode("utf-8")
                frame = f"Content-Length: {len(body)}\r\n\r\n".encode("ascii") + body
                assert proc.stdin is not None
                proc.stdin.write(frame)
                proc.stdin.flush()

            def read_msg(proc: subprocess.Popen) -> dict:
                assert proc.stdout is not None
                hdrs = b""
                while not hdrs.endswith(b"\r\n\r\n"):
                    b = proc.stdout.read(1)
                    assert b, f"unexpected EOF reading LSP headers (got {hdrs!r})"
                    hdrs += b
                clen = None
                for line in hdrs.decode("ascii").split("\r\n"):
                    if line.lower().startswith("content-length:"):
                        clen = int(line.split(":", 1)[1].strip())
                assert clen is not None and clen > 0, f"missing Content-Length in {hdrs!r}"
                raw = proc.stdout.read(clen)
                assert len(raw) == clen, f"short LSP body read {len(raw)}/{clen}"
                return json.loads(raw.decode("utf-8"))

            proc = subprocess.Popen(
                [self.terrane, "lsp"],
                cwd=self.repo_root,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            try:
                # 2a. Initialize handshake
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {"rootUri": to_uri(self.repo_root)},
                })
                init_resp = read_msg(proc)
                assert init_resp["id"] == 1
                caps = init_resp["result"]["capabilities"]
                assert caps["textDocumentSync"] == 1
                assert caps["hoverProvider"] is True
                assert caps["definitionProvider"] is True
                assert caps["documentSymbolProvider"] is True
                assert init_resp["result"]["serverInfo"]["name"] == "terrane-lsp"
                send_msg(proc, {"jsonrpc": "2.0", "method": "initialized", "params": {}})

                # 2b. Live `.trn` diagnostics: open broken -> error, change to valid -> cleared
                trn_uri = to_uri(trn_path)
                broken_trn = "(module demo/calc\n  (fn bad (params) (eff) (ret i64) (body (ret (call nope 1))))\n)\n"
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didOpen",
                    "params": {"textDocument": {"uri": trn_uri, "languageId": "terrane", "version": 1, "text": broken_trn}},
                })
                d1 = read_msg(proc)
                assert d1["method"] == "textDocument/publishDiagnostics"
                assert d1["params"]["uri"] == trn_uri
                assert len(d1["params"]["diagnostics"]) >= 1
                assert "E0104" in d1["params"]["diagnostics"][0]["message"], d1

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didChange",
                    "params": {"textDocument": {"uri": trn_uri, "version": 2}, "contentChanges": [{"text": valid_trn}]},
                })
                d2 = read_msg(proc)
                assert d2["method"] == "textDocument/publishDiagnostics"
                assert d2["params"]["diagnostics"] == [], d2

                # 2c. Live `.trn.v.md` diagnostics: open broken -> S006, change to valid -> cleared
                spec_uri = to_uri(spec_path)
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didOpen",
                    "params": {"textDocument": {"uri": spec_uri, "languageId": "markdown", "version": 1, "text": "# demo/calc\n\n## Permissions\n- Only: `lasers`\n"}},
                })
                ds1 = read_msg(proc)
                assert len(ds1["params"]["diagnostics"]) == 1
                assert "S006" in ds1["params"]["diagnostics"][0]["message"], ds1

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didChange",
                    "params": {"textDocument": {"uri": spec_uri, "version": 2}, "contentChanges": [{"text": valid_spec}]},
                })
                ds2 = read_msg(proc)
                assert ds2["params"]["diagnostics"] == [], ds2

                # 2d. Live Pave `views/page.html` diagnostics: unbalanced tag -> error, fixed -> cleared
                view_uri = to_uri(view_path)
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didOpen",
                    "params": {"textDocument": {"uri": view_uri, "languageId": "html", "version": 1, "text": "<div><span></div>"}},
                })
                dv1 = read_msg(proc)
                assert len(dv1["params"]["diagnostics"]) == 1
                assert dv1["params"]["diagnostics"][0]["code"] == "pave_view", dv1

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "method": "textDocument/didChange",
                    "params": {"textDocument": {"uri": view_uri, "version": 2}, "contentChanges": [{"text": valid_view}]},
                })
                dv2 = read_msg(proc)
                assert dv2["params"]["diagnostics"] == [], dv2

                # 2e. VerifiedMark Contract Hover: local `.trn` fn, cross-plate `flt::exp`, and Pave view refs
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 2,
                    "method": "textDocument/hover",
                    "params": {"textDocument": {"uri": trn_uri}, "position": {"line": 12, "character": 22}},
                })
                hv1 = read_msg(proc)
                assert hv1["id"] == 2
                hv1_val = hv1["result"]["contents"]["value"]
                assert "Adds one to" in hv1_val and "Given `x >= 0`" in hv1_val and "**Permissions**" in hv1_val, hv1

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 3,
                    "method": "textDocument/hover",
                    "params": {"textDocument": {"uri": trn_uri}, "position": {"line": 13, "character": 22}},
                })
                hv2 = read_msg(proc)
                assert hv2["id"] == 3
                assert "e^x" in hv2["result"]["contents"]["value"], hv2

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 4,
                    "method": "textDocument/hover",
                    "params": {"textDocument": {"uri": view_uri}, "position": {"line": 1, "character": 35}},
                })
                hv3 = read_msg(proc)
                assert "**Pave Static Asset**" in hv3["result"]["contents"]["value"] and "(resolved)" in hv3["result"]["contents"]["value"], hv3

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 5,
                    "method": "textDocument/hover",
                    "params": {"textDocument": {"uri": view_uri}, "position": {"line": 3, "character": 9}},
                })
                hv4 = read_msg(proc)
                assert "**Pave View Parameter** `title: bytes`" in hv4["result"]["contents"]["value"], hv4

                # 2f. Go-to-Definition: `.trn` local call -> fn def, `.trn` cross-plate `flt::exp` -> std/math, `.trn.v.md` -> `.trn`, view `@asset` -> `assets/app.css`
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 6,
                    "method": "textDocument/definition",
                    "params": {"textDocument": {"uri": trn_uri}, "position": {"line": 12, "character": 22}},
                })
                def1 = read_msg(proc)
                assert def1["result"]["uri"] == trn_uri and def1["result"]["range"]["start"]["line"] == 2, def1

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 7,
                    "method": "textDocument/definition",
                    "params": {"textDocument": {"uri": trn_uri}, "position": {"line": 13, "character": 22}},
                })
                def2 = read_msg(proc)
                assert def2["result"]["uri"].endswith("/plates/std/math/.trn/float.trn"), def2
                assert def2["result"]["range"]["start"]["line"] > 100, def2

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 8,
                    "method": "textDocument/definition",
                    "params": {"textDocument": {"uri": spec_uri}, "position": {"line": 10, "character": 8}},
                })
                def3 = read_msg(proc)
                assert def3["result"]["uri"] == trn_uri and def3["result"]["range"]["start"]["line"] == 2, def3

                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 9,
                    "method": "textDocument/definition",
                    "params": {"textDocument": {"uri": view_uri}, "position": {"line": 1, "character": 35}},
                })
                def4 = read_msg(proc)
                assert def4["result"]["uri"].endswith("/assets/app.css"), def4

                # 2g. Document symbols
                send_msg(proc, {
                    "jsonrpc": "2.0",
                    "id": 10,
                    "method": "textDocument/documentSymbol",
                    "params": {"textDocument": {"uri": trn_uri}},
                })
                sym_r = read_msg(proc)
                sym_names = [s["name"] for s in sym_r["result"]]
                assert "add_one" in sym_names and "use_it" in sym_names, sym_r

                # 2h. Clean shutdown & exit
                send_msg(proc, {"jsonrpc": "2.0", "id": 11, "method": "shutdown", "params": None})
                sh_r = read_msg(proc)
                assert sh_r["id"] == 11 and sh_r["result"] is None, sh_r
                send_msg(proc, {"jsonrpc": "2.0", "method": "exit", "params": None})
                rc = proc.wait(timeout=5)
                assert rc == 0, f"expected clean LSP exit 0, got {rc} stderr={proc.stderr.read()!r}"
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5)

    def test_phase1_fail_closed_verify(self) -> None:
        """Suite #62: Phase 1 fail-closed verification — multi-form (do ...), trailing args,
        exact example execution, Memory & Fuel ceilings, CWD-independent _plate policy,
        uncontracted reporting, and full directory-mode diagnostics."""
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)

            # 1. Multi-form `(do ...)` sandbox bypass under `Only: pure` MUST fail.
            p_do_sb = root / "do_sandbox"
            (p_do_sb / ".trn").mkdir(parents=True)
            (p_do_sb / "main.trn.v.md").write_text(
                "# do_sandbox/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `main() -> unit`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (p_do_sb / ".trn" / "main.trn").write_text(
                '(module do_sandbox/main\n'
                '  (fn noop (params (val x i64)) (eff) (ret i64) (body (ret x)))\n'
                '  (fn main (params) (eff) (ret unit)\n'
                '    (body (do (call noop 0) (host fs.write_bytes "/tmp/PURE_WROTE_THIS" "x")) (ret unit))))\n',
                encoding="utf-8",
            )
            r = run_cmd([self.terrane, "verify", str(p_do_sb / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r.returncode != 0, f"expected pure multi-form (do ...) fs.write_bytes to fail: {r.stdout!r} {r.stderr!r}"
            assert b"E0301" in r.stderr or b"missing effect" in r.stderr, f"expected E0301 on hidden fs call: {r.stderr!r}"

            # 2. Multi-form `(do ...)` contract bypass MUST fail.
            p_do_c = root / "do_contract"
            (p_do_c / ".trn").mkdir(parents=True)
            (p_do_c / "main.trn.v.md").write_text(
                "# do_contract/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `f(b: buf) -> unit`\n- Given `len(b) >= 1`\n- Returns `load(b, 0) == 1`\n",
                encoding="utf-8",
            )
            (p_do_c / ".trn" / "main.trn").write_text(
                "(module do_contract/main\n"
                "  (fn f (params (mut b buf)) (eff) (ret unit)\n"
                "    (body (do (store b 0 1) (store b 0 2)) (ret unit))))\n",
                encoding="utf-8",
            )
            r = run_cmd([self.terrane, "verify", str(p_do_c / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r.returncode != 0, f"expected multi-form (do ...) contract bypass to fail: {r.stdout!r} {r.stderr!r}"

            # 3. Extra trailing arguments on `(ret ...)` MUST fail with E0105.
            p_arity = root / "bad_arity"
            (p_arity / ".trn").mkdir(parents=True)
            (p_arity / "main.trn.v.md").write_text(
                "# bad_arity/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `f(x: int) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (p_arity / ".trn" / "main.trn").write_text(
                "(module bad_arity/main\n"
                "  (fn f (params (val x i64)) (eff) (ret i64) (body (ret x 42))))\n",
                encoding="utf-8",
            )
            r = run_cmd([self.terrane, "verify", str(p_arity / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r.returncode != 0 and b"E0105" in r.stderr, f"expected E0105 on extra ret arg: {r.stderr!r}"

            # 4. Real greeter executes all 10 scenarios; altering expected stdout MUST fail.
            r_ok = run_cmd([self.terrane, "verify", "examples/greeter/main.trn.v.md"], cwd=self.repo_root)
            assert b"10 scenarios" in r_ok.stdout, f"expected greeter to execute 10 scenarios: {r_ok.stdout!r}"
            g_copy = root / "greeter_bad"
            shutil.copytree(self.repo_root / "examples" / "greeter", g_copy)
            spec_p = g_copy / "main.trn.v.md"
            spec_p.write_text(spec_p.read_text(encoding="utf-8").replace('"Hello, Terrane!\\n"', '"Goodbye\\n"'), encoding="utf-8")
            r_bad_g = run_cmd([self.terrane, "verify", str(spec_p)], cwd=self.repo_root, expect_ok=False)
            assert r_bad_g.returncode != 0, f"expected altered greeter stdout to fail verify: {r_bad_g.stdout!r} {r_bad_g.stderr!r}"

            # 5. Memory limit enforcement: 8 MB alloc under `Memory: <= 1 KB` MUST fail; `Memory: <= 0 B` rejects `alloc`.
            p_mem = root / "mem_over"
            (p_mem / ".trn").mkdir(parents=True)
            (p_mem / "main.trn.v.md").write_text(
                "# mem_over/main\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Memory: <= 1 KB\n\n"
                "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (p_mem / ".trn" / "main.trn").write_text(
                "(module mem_over/main\n"
                "  (fn main (params) (eff alloc) (ret i64) (body (let b (alloc 1048576)) (ret (len b)))))\n",
                encoding="utf-8",
            )
            r_mem = run_cmd([self.terrane, "verify", str(p_mem / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r_mem.returncode != 0 and b"memory limit exceeded" in r_mem.stderr, f"expected Memory <= 1 KB failure: {r_mem.stderr!r}"

            p_mem0 = root / "mem_zero"
            (p_mem0 / ".trn").mkdir(parents=True)
            (p_mem0 / "main.trn.v.md").write_text(
                "# mem_zero/main\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Memory: <= 0 B\n\n"
                "## Behavior\n\n### `f() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (p_mem0 / ".trn" / "main.trn").write_text(
                "(module mem_zero/main (fn f (params) (eff alloc) (ret i64) (body (let b (alloc 1)) (ret (len b)))))\n",
                encoding="utf-8",
            )
            r_mem0 = run_cmd([self.terrane, "verify", str(p_mem0 / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r_mem0.returncode != 0 and b"forbids alloc" in r_mem0.stderr, f"expected Memory <= 0 B failure: {r_mem0.stderr!r}"

            # 6. Fuel limit enforcement: 10,000-iteration loop under `Fuel: <= 10` MUST fail.
            p_fuel = root / "fuel_over"
            (p_fuel / ".trn").mkdir(parents=True)
            (p_fuel / "main.trn.v.md").write_text(
                "# fuel_over/main\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Fuel: <= 10\n\n"
                "## Behavior\n\n### `main() -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (p_fuel / ".trn" / "main.trn").write_text(
                "(module fuel_over/main\n"
                "  (fn main (params) (eff) (ret i64) (body\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i 10000))) (decreases (sub 10000 i)) (lt i 10000)\n"
                "      (set i (add i 1)))\n"
                "    (ret i))))\n",
                encoding="utf-8",
            )
            r_fuel = run_cmd([self.terrane, "verify", str(p_fuel / "main.trn.v.md")], cwd=self.repo_root, expect_ok=False)
            assert r_fuel.returncode != 0 and b"fuel limit exceeded" in r_fuel.stderr, f"expected Fuel <= 10 failure: {r_fuel.stderr!r}"

            # 7. CWD-independent `_plate.trn.v.md` policy discovery (`Overflow: checked` enforced inside & outside).
            p_cwd = root / "cwd_plate"
            (p_cwd / ".trn").mkdir(parents=True)
            (p_cwd / "_plate.trn.v.md").write_text(
                "# cwd_plate\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (p_cwd / "main.trn.v.md").write_text(
                "# cwd_plate/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `inc(x: int) -> int`\n\n- Unchecked: `overflow policy parity check`\n",
                encoding="utf-8",
            )
            (p_cwd / ".trn" / "main.trn").write_text(
                "(module cwd_plate/main (fn inc (params (val x i64)) (eff) (ret i64) (body (ret (add x 1)))))\n",
                encoding="utf-8",
            )
            r_out = run_cmd([self.terrane, "verify", "cwd_plate/main.trn.v.md"], cwd=root, expect_ok=False)
            r_in = run_cmd([self.terrane, "verify", "main.trn.v.md"], cwd=p_cwd, expect_ok=False)
            assert r_out.returncode != 0, f"expected overflow failure from outside plate: {r_out.stdout!r} {r_out.stderr!r}"
            assert r_in.returncode != 0, f"expected identical overflow failure from inside plate: {r_in.stdout!r} {r_in.stderr!r}"

            # 8. Honest `(uncontracted)` reporting & full directory-mode failure diagnostics.
            p_dir = root / "diag_dir"
            (p_dir / ".trn").mkdir(parents=True)
            (p_dir / "unc.trn.v.md").write_text(
                "# diag_dir/unc\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n### `id(x: int) -> int`\n\n- Unchecked: `intentional uncontracted display check`\n",
                encoding="utf-8",
            )
            (p_dir / ".trn" / "unc.trn").write_text(
                "(module diag_dir/unc (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            r_unc = run_cmd([self.terrane, "verify", str(p_dir / "unc.trn.v.md")], cwd=root)
            assert b"verify ok (uncontracted):" in r_unc.stdout, f"expected (uncontracted) marker: {r_unc.stdout!r}"

            (p_dir / "bad.trn.v.md").write_text(
                "# diag_dir/bad\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `f(x: int) -> int`\n- Returns `result == x + 1`\n",
                encoding="utf-8",
            )
            (p_dir / ".trn" / "bad.trn").write_text(
                "(module diag_dir/bad (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            r_dir = run_cmd([self.terrane, "verify", str(p_dir)], cwd=root, expect_ok=False)
            assert r_dir.returncode != 0, f"expected directory verify to fail: {r_dir.stdout!r}"
            assert b"[OK (uncontracted)]" in r_dir.stdout, f"expected [OK (uncontracted)] in dir mode: {r_dir.stdout!r}"
            assert b"[FAILED]" in r_dir.stderr and b"proof failed in f" in r_dir.stderr, (
                f"expected full failure reason in dir mode: {r_dir.stderr!r}"
            )

    def test_phase2a_smt_arith_closures_and_loop_havoc(self) -> None:
        """Suite #63: Phase 2A — truncating div/rem, mod-64 shifts, closure preconditions/havoc, nested loop havoc."""
        with tempfile.TemporaryDirectory(prefix="terrane-p2a-") as td:
            root = Path(td)

            def write_case(name: str, spec_md: str, trn_src: str) -> Path:
                d = root / name
                (d / ".trn").mkdir(parents=True)
                sp = d / "main.trn.v.md"
                sp.write_text(spec_md, encoding="utf-8")
                (d / ".trn" / "main.trn").write_text(trn_src, encoding="utf-8")
                return sp

            # 1a. Audit repro: `rem` with negative dividend must fail `0 <= result < 1024` & buf_bounds.
            sp_rem_bad = write_case(
                "rem_bad",
                "# rem_bad/main\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n## Behavior\n\n"
                "### `bucket_put(table: buf, h: int, v: int) -> int`\n"
                "- Given `len(table) == 1024`\n"
                "- Returns `0 <= result and result < 1024`\n",
                "(module rem_bad/main\n"
                "  (fn bucket_put (params (mut table buf) (val h i64) (val v i64)) (eff) (ret i64)\n"
                "    (body (let i (rem h (len table))) (store table i v) (ret i))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_rem_bad)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected negative rem OOB to fail verify: {r.stdout!r} {r.stderr!r}"

            # 1b. Control: with `h >= 0`, `bucket_put` verifies cleanly.
            sp_rem_ok = write_case(
                "rem_ok",
                "# rem_ok/main\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n## Behavior\n\n"
                "### `bucket_put(table: buf, h: int, v: int) -> int`\n"
                "- Given `len(table) == 1024 and h >= 0`\n"
                "- Returns `0 <= result and result < 1024 and result == h % len(table)`\n",
                "(module rem_ok/main\n"
                "  (fn bucket_put (params (mut table buf) (val h i64) (val v i64)) (eff) (ret i64)\n"
                "    (body (let i (rem h (len table))) (store table i v) (ret i))))\n",
            )
            run_cmd([self.terrane, "verify", str(sp_rem_ok)], cwd=root)

            # 1c. Exact truncating-toward-zero semantics for negative `div` and `rem`.
            sp_tdiv_ok = write_case(
                "tdiv_ok",
                "# tdiv_ok/main\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n## Behavior\n\n"
                "### `check_trunc() -> int`\n"
                "- Returns `result == 1`\n",
                "(module tdiv_ok/main\n"
                "  (fn check_trunc (params) (eff) (ret i64)\n"
                "    (body\n"
                "      (assert (eq (div -7 3) -2))\n"
                "      (assert (eq (rem -7 3) -1))\n"
                "      (assert (eq (div -7 -3) 2))\n"
                "      (assert (eq (rem -7 -3) -1))\n"
                "      (assert (eq (div -20 1024) 0))\n"
                "      (assert (eq (rem -20 1024) -20))\n"
                "      (ret 1))))\n",
            )
            run_cmd([self.terrane, "verify", str(sp_tdiv_ok)], cwd=root)

            sp_tdiv_euclid = write_case(
                "tdiv_euclid",
                "# tdiv_euclid/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `wrong_euclid() -> int`\n"
                "- Returns `result == 1004`\n",
                "(module tdiv_euclid/main\n"
                "  (fn wrong_euclid (params) (eff) (ret i64) (body (ret (rem -20 1024)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_tdiv_euclid)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected Euclidean rem claim to fail: {r.stdout!r}"

            # 2a. Audit repro: `(shl 1 64)` must NOT prove `== 0`, and MUST prove `== 1`.
            sp_shl_bad = write_case(
                "shl_bad",
                "# shl_bad/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `bad_shl() -> int`\n"
                "- Returns `result == 0`\n",
                "(module shl_bad/main\n"
                "  (fn bad_shl (params) (eff) (ret i64) (body (ret (shl 1 64)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_shl_bad)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected (shl 1 64) == 0 to fail: {r.stdout!r}"

            sp_shl_ok = write_case(
                "shl_ok",
                "# shl_ok/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `ok_shifts() -> int`\n"
                "- Returns `result == 1`\n",
                "(module shl_ok/main\n"
                "  (fn ok_shifts (params) (eff) (ret i64)\n"
                "    (body\n"
                "      (assert (eq (shr_u 8 65) 4))\n"
                "      (assert (eq (shr -8 65) -4))\n"
                "      (ret (shl 1 64)))))\n",
            )
            run_cmd([self.terrane, "verify", str(sp_shl_ok)], cwd=root)

            # 3a. Audit repro: closure mutating captured buffer state via direct `call_fn`.
            sp_clos_buf = write_case(
                "clos_buf",
                "# clos_buf/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `stale_after_closure() -> int`\n"
                "- Returns `result == 0`\n",
                "(module clos_buf/main\n"
                "  (fn_type Thunk (params) (eff alloc) (ret i64))\n"
                "  (fn bump (params (mut b buf)) (eff alloc) (ret i64)\n"
                "    (body (if (ge (len b) 1) (then (store b 0 1))) (ret 0)))\n"
                "  (fn stale_after_closure (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let b (alloc 1))\n"
                "      (store b 0 0)\n"
                "      (let cb (closure Thunk bump b))\n"
                "      (do (call_fn cb))\n"
                "      (assert (eq (load b 0) 0))\n"
                "      (ret (load b 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_clos_buf)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected closure captured buf mutation to fail: {r.stdout!r}"

            # 3b. Closure mutating captured struct field via direct `call_fn`.
            sp_clos_st = write_case(
                "clos_st",
                "# clos_st/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `stale_struct_closure() -> int`\n"
                "- Returns `result == 0`\n",
                "(module clos_st/main\n"
                "  (struct Box (field v i64))\n"
                "  (fn_type Thunk (params) (eff alloc) (ret i64))\n"
                "  (fn bump_box (params (mut bx Box)) (eff alloc) (ret i64)\n"
                "    (body (set_field bx v 1) (ret 0)))\n"
                "  (fn stale_struct_closure (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let bx (new Box 0))\n"
                "      (let cb (closure Thunk bump_box bx))\n"
                "      (do (call_fn cb))\n"
                "      (ret (get bx v)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_clos_st)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected closure captured struct mutation to fail: {r.stdout!r}"

            # 3c. Closure mutating captured state through an indirect higher-order helper.
            sp_clos_ho = write_case(
                "clos_ho",
                "# clos_ho/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `stale_via_helper() -> int`\n"
                "- Returns `result == 0`\n",
                "(module clos_ho/main\n"
                "  (struct Box (field v i64))\n"
                "  (fn_type Thunk (params) (eff alloc) (ret i64))\n"
                "  (fn bump_box (params (mut bx Box)) (eff alloc) (ret i64)\n"
                "    (body (set_field bx v 1) (ret 0)))\n"
                "  (fn run_cb (params (val cb Thunk)) (eff alloc) (ret i64)\n"
                "    (body (ret (call_fn cb))))\n"
                "  (fn stale_via_helper (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let bx (new Box 0))\n"
                "      (let cb (closure Thunk bump_box bx))\n"
                "      (do (call run_cb cb))\n"
                "      (ret (get bx v)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_clos_ho)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected indirect higher-order closure mutation to fail: {r.stdout!r}"

            # 3d. Closure wrapping a function with an unchecked precondition must fail (`closure_precondition`).
            sp_clos_req = write_case(
                "clos_req",
                "# clos_req/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `wrap_bad() -> int`\n- Unchecked: `integration test fixture`\n",
                "(module clos_req/main\n"
                "  (fn_type Unary (params i64) (eff) (ret i64))\n"
                "  (fn need_pos (params (val x i64)) (eff) (req (gt x 0)) (ret i64)\n"
                "    (body (ret (div 100 x))))\n"
                "  (fn wrap_bad (params) (eff) (ret i64)\n"
                "    (body\n"
                "      (let cb (fn_ref Unary need_pos))\n"
                "      (ret (call_fn cb 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_clos_req)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"closure_precondition" in (r.stdout + r.stderr), (
                f"expected closure_precondition failure: {r.stdout!r} {r.stderr!r}"
            )

            # 3e. Control: closure capturing a buffer whose length satisfies callee `(req (ge (len env) 1))` passes.
            sp_clos_req_ok = write_case(
                "clos_req_ok",
                "# clos_req_ok/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `wrap_ok() -> int`\n- Unchecked: `integration test fixture`\n",
                "(module clos_req_ok/main\n"
                "  (fn_type Unary (params i64) (eff alloc) (ret i64))\n"
                "  (fn read0 (params (mut env buf) (val x i64)) (eff alloc) (req (ge (len env) 1)) (ret i64)\n"
                "    (body (ret (add (load env 0) x))))\n"
                "  (fn wrap_ok (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let b (alloc 4))\n"
                "      (let cb (closure Unary read0 b))\n"
                "      (ret (call_fn cb 1)))))\n",
            )
            run_cmd([self.terrane, "verify", str(sp_clos_req_ok)], cwd=root)

            # 4a. Audit repro: mutating call nested inside a loop arithmetic expression.
            sp_loop_expr = write_case(
                "loop_expr",
                "# loop_expr/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `nested_loop_mut() -> int`\n"
                "- Returns `result == 0`\n",
                "(module loop_expr/main\n"
                "  (fn bump (params (mut b buf)) (eff) (req (ge (len b) 1)) (ret i64)\n"
                "    (body (let v (load b 0)) (store b 0 (add v 1)) (ret v)))\n"
                "  (fn nested_loop_mut (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let b (alloc 1))\n"
                "      (store b 0 0)\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i 5))) (decreases (sub 5 i)) (lt i 5)\n"
                "        (let _y (add 1 (call bump b)))\n"
                "        (set i (add i 1)))\n"
                "      (assert (eq (load b 0) 0))\n"
                "      (ret (load b 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_loop_expr)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected nested loop mutating call to fail: {r.stdout!r}"

            # 4b. Mutating call inside the loop condition itself.
            sp_loop_cond = write_case(
                "loop_cond",
                "# loop_cond/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `cond_loop_mut() -> int`\n"
                "- Returns `result == 0`\n",
                "(module loop_cond/main\n"
                "  (struct Counter (field n i64))\n"
                "  (fn tick (params (mut c Counter)) (eff) (ret i64)\n"
                "    (body (set_field c n (add (get c n) 1)) (ret (get c n))))\n"
                "  (fn cond_loop_mut (params) (eff alloc) (ret i64)\n"
                "    (body\n"
                "      (let c (new Counter 0))\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i 3))) (decreases (sub 3 i)) (and (lt i 3) (ge (call tick c) 0))\n"
                "        (set i (add i 1)))\n"
                "      (ret (get c n)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_loop_cond)], cwd=root, expect_ok=False)
            assert r.returncode != 0, f"expected mutating call in loop condition to fail: {r.stdout!r}"

    def test_phase2b_recursion_termination(self) -> None:
        """VerifiedMark §6.4 fail-closed recursion termination (direct, mutual, closure-mediated)."""
        with tempfile.TemporaryDirectory(prefix="terrane-phase2b-") as tmp:
            root = Path(tmp)

            def write_case(name: str, spec: str, src: str) -> Path:
                d = root / name
                (d / ".trn").mkdir(parents=True)
                sp = d / "main.trn.v.md"
                sp.write_text(spec, encoding="utf-8")
                (d / ".trn" / "main.trn").write_text(src, encoding="utf-8")
                return sp

            # 1a. Audit §3.1 repro: non-terminating direct recursion proving a contradiction
            sp_contra = write_case(
                "rec_contra",
                "# rec_contra/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `bad(x: int) -> int`\n"
                "- Returns `result == x + 1 and result == x + 2`\n",
                "(module rec_contra/main\n"
                "  (fn bad (params (val x i64)) (eff) (ret i64)\n"
                "    (body (ret (call bad x)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_contra)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_requires_decreases" in (r.stdout + r.stderr), (
                f"expected recursion_requires_decreases on non-terminating contradiction: {r.stdout!r} {r.stderr!r}"
            )

            # 1b. `(req false)` MUST NOT bypass missing `(decreases ...)` on recursive functions
            sp_req_false = write_case(
                "rec_req_false",
                "# rec_req_false/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `bad(x: int) -> int`\n"
                "- Given `false`\n"
                "- Returns `result == 0`\n",
                "(module rec_req_false/main\n"
                "  (fn bad (params (val x i64)) (eff) (req false) (ret i64)\n"
                "    (body (ret (call bad x)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_req_false)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_requires_decreases" in (r.stdout + r.stderr), (
                f"expected (req false) recursion bypass to fail: {r.stdout!r} {r.stderr!r}"
            )

            # 2a. Direct recursion with non-decreasing `(decreases ...)`
            sp_nondec = write_case(
                "rec_nondec",
                "# rec_nondec/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `spin(x: int) -> int`\n"
                "- Given `x >= 0`\n"
                "- Returns `result == 0`\n",
                "(module rec_nondec/main\n"
                "  (fn spin (params (val x i64)) (eff) (req (ge x 0)) (decreases x) (ret i64)\n"
                "    (body (ret (call spin x)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_nondec)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_decreases" in (r.stdout + r.stderr), (
                f"expected non-decreasing recursion to fail: {r.stdout!r} {r.stderr!r}"
            )

            # 2b. Direct recursion whose `(decreases ...)` can go negative before halting
            sp_neg = write_case(
                "rec_neg",
                "# rec_neg/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `down(x: int) -> int`\n"
                "- Returns `result == 0`\n",
                "(module rec_neg/main\n"
                "  (fn down (params (val x i64)) (eff) (decreases x) (ret i64)\n"
                "    (body (if (le x -5) (then (ret 0))) (ret (call down (sub x 1))))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_neg)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_decreases" in (r.stdout + r.stderr), (
                f"expected negative decreases measure to fail: {r.stdout!r} {r.stderr!r}"
            )

            # 3. Mutual recursion without `(decreases ...)` and with non-decreasing cycle
            sp_mut_missing = write_case(
                "rec_mut_missing",
                "# rec_mut_missing/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `ping(x: int) -> int`\n"
                "- Returns `result == 42`\n",
                "(module rec_mut_missing/main\n"
                "  (fn ping (params (val x i64)) (eff) (ret i64) (body (ret (call pong x))))\n"
                "  (fn pong (params (val x i64)) (eff) (ret i64) (body (ret (call ping x)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_mut_missing)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_requires_decreases" in (r.stdout + r.stderr), (
                f"expected mutual recursion without decreases to fail: {r.stdout!r} {r.stderr!r}"
            )

            sp_mut_nondec = write_case(
                "rec_mut_nondec",
                "# rec_mut_nondec/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `ping(x: int) -> int`\n"
                "- Given `x >= 0`\n"
                "- Returns `result == 0`\n",
                "(module rec_mut_nondec/main\n"
                "  (fn ping (params (val x i64)) (eff) (req (ge x 0)) (decreases x) (ret i64)\n"
                "    (body (if (eq x 0) (then (ret 0))) (ret (call pong x))))\n"
                "  (fn pong (params (val x i64)) (eff) (req (ge x 0)) (decreases x) (ret i64)\n"
                "    (body (if (eq x 0) (then (ret 0))) (ret (call ping (sub x 1))))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_mut_nondec)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_decreases" in (r.stdout + r.stderr), (
                f"expected non-decreasing mutual recursion edge to fail: {r.stdout!r} {r.stderr!r}"
            )

            # 4. Closure-mediated recursion (`fn_ref` / `closure`) MUST fail closed
            sp_clos_rec = write_case(
                "rec_clos",
                "# rec_clos/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `self_cb(x: int) -> int`\n"
                "- Given `x >= 0`\n"
                "- Returns `result == 0`\n",
                "(module rec_clos/main\n"
                "  (fn_type F (params i64) (eff) (ret i64))\n"
                "  (fn apply (params (val f F) (val x i64)) (eff) (ret i64)\n"
                "    (body (ret (call_fn f x))))\n"
                "  (fn self_cb (params (val x i64)) (eff) (req (ge x 0)) (decreases x) (ret i64)\n"
                "    (body (if (eq x 0) (then (ret 0))) (ret (call apply (fn_ref F self_cb) (sub x 1))))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_clos_rec)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"recursion_requires_decreases" in (r.stdout + r.stderr), (
                f"expected closure-mediated recursion to fail closed: {r.stdout!r} {r.stderr!r}"
            )

            # 5. Positive controls: direct, mutual, and weighted mutual recursion with valid `(decreases ...)`
            sp_ok = write_case(
                "rec_ok",
                "# rec_ok/main\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `sum_to(n: int) -> int`\n"
                "- Given `n >= 0`\n"
                "- Returns `result >= n`\n\n"
                "### `is_even(n: int) -> bool`\n"
                "- Given `n >= 0`\n"
                "- Returns `result == true or result == false`\n\n"
                "| n | returns |\n| --- | --- |\n| 2 | true |\n| 3 | false |\n\n"
                "### `walk_a(d: int) -> int`\n"
                "- Given `d >= 0`\n"
                "- Returns `result == 1`\n",
                "(module rec_ok/main\n"
                "  (fn sum_to (params (val n i64)) (eff) (req (ge n 0)) (ens (ge result n)) (decreases n) (ret i64)\n"
                "    (body\n"
                "      (if (eq n 0) (then (ret 0)))\n"
                "      (ret (add n (call sum_to (sub n 1))))))\n"
                "  (fn is_even (params (val n i64)) (eff) (req (ge n 0)) (decreases n) (ret bool)\n"
                "    (body\n"
                "      (if (eq n 0) (then (ret true)))\n"
                "      (ret (call is_odd (sub n 1)))))\n"
                "  (fn is_odd (params (val n i64)) (eff) (req (ge n 0)) (decreases n) (ret bool)\n"
                "    (body\n"
                "      (if (eq n 0) (then (ret false)))\n"
                "      (ret (call is_even (sub n 1)))))\n"
                "  (fn walk_a (params (val d i64)) (eff) (req (ge d 0)) (ens (eq result 1))\n"
                "    (decreases (add (mul (sub 16 d) 2) 1)) (ret i64)\n"
                "    (body\n"
                "      (if (ge d 16) (then (ret 1)))\n"
                "      (ret (call walk_b d))))\n"
                "  (fn walk_b (params (val d i64)) (eff) (req (ge d 0)) (ens (eq result 1))\n"
                "    (decreases (mul (sub 16 d) 2)) (ret i64)\n"
                "    (body\n"
                "      (if (ge d 16) (then (ret 1)))\n"
                "      (ret (call walk_a (add d 1))))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ok)], cwd=root)
            assert b"verify ok:" in r.stdout, f"expected valid recursive measures to verify: {r.stdout!r}"

    def test_phase2c_aliasing_arena_uaf_threads(self) -> None:
        """Phase 2C: linear aliasing, struct-field borrows, arena escape, UAF via helpers, and thread.spawn safety."""
        with tempfile.TemporaryDirectory(prefix="terrane-phase2c-") as tmp:
            root = Path(tmp)

            def write_case(name: str, spec: str, src: str) -> Path:
                d = root / name
                (d / ".trn").mkdir(parents=True)
                sp = d / "main.trn.v.md"
                sp.write_text(spec, encoding="utf-8")
                (d / ".trn" / "main.trn").write_text(src, encoding="utf-8")
                return sp

            # 1. Audit §3.1 Hole #4: buffer alias through `let`
            sp_let = write_case(
                "let_alias",
                "# let_alias/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result == 1`\n",
                "(module let_alias/main\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let a (alloc 1)) (let b a)\n"
                "    (store a 0 1) (store b 0 2)\n"
                "    (ret (load a 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_let)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0201" in (r.stdout + r.stderr), f"expected E0201: {r.stdout!r} {r.stderr!r}"

            # 2a. Audit §3.1 Hole #5 (Appendix B exact repro): struct field alias
            sp_sfield = write_case(
                "struct_alias",
                "# struct_alias/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result == 1`\n",
                "(module struct_alias/main\n"
                "  (struct Inner (field v i64))\n"
                "  (struct Container (field inner Inner))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let c (new Container (new Inner 0)))\n"
                "    (let i (get c inner)) (set_field i v 1)\n"
                "    (let j (get c inner)) (set_field j v 2)\n"
                "    (ret (get i v)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_sfield)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0201" in (r.stdout + r.stderr), f"expected E0201: {r.stdout!r} {r.stderr!r}"

            # 2b. Same-call Tree-Borrows aliasing `(call bump c i)` and `(call bump i c)`
            sp_samecall = write_case(
                "same_call_alias",
                "# same_call_alias/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module same_call_alias/main\n"
                "  (struct Inner (field v i64))\n"
                "  (struct Container (field inner Inner))\n"
                "  (fn bump (params (mut i Inner) (mut c Container)) (eff) (ret i64)\n"
                "    (body (set_field i v 2) (ret (get (get c inner) v))))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let c (new Container (new Inner 1)))\n"
                "    (let i (get c inner))\n"
                "    (ret (call bump i c)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_samecall)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0204" in (r.stdout + r.stderr), f"expected E0204: {r.stdout!r} {r.stderr!r}"

            # 2c. Positive control: disjoint struct fields coexist cleanly
            sp_disjoint = write_case(
                "disjoint_fields",
                "# disjoint_fields/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `ok_disjoint() -> int`\n- Returns `result == 3`\n",
                "(module disjoint_fields/main\n"
                "  (struct Pair (field a buf) (field b buf))\n"
                "  (fn ok_disjoint (params) (eff alloc) (ret i64) (body\n"
                "    (let p (new Pair (alloc 1) (alloc 1)))\n"
                "    (let a (get p a)) (let b (get p b))\n"
                "    (store a 0 1) (store b 0 2)\n"
                "    (assert (eq (load a 0) 1))\n"
                "    (ret (add (load a 0) (load b 0))))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_disjoint)], cwd=root)
            assert b"verify ok:" in r.stdout, f"expected disjoint fields to verify: {r.stdout!r}"

            # 3a. Audit §3.1 Hole #6: arena buffer kept in outer struct via alias & nested arena_scope
            sp_ar_alias = write_case(
                "arena_alias",
                "# arena_alias/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module arena_alias/main\n"
                "  (struct Box (field b buf))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let outer (new Box (alloc 1)))\n"
                "    (arena_scope\n"
                "      (let b2 outer)\n"
                "      (let a (alloc 1))\n"
                "      (store a 0 42)\n"
                "      (set_field b2 b a))\n"
                "    (ret 0))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ar_alias)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0205" in (r.stdout + r.stderr), f"expected E0205: {r.stdout!r} {r.stderr!r}"

            sp_ar_nested = write_case(
                "arena_nested",
                "# arena_nested/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module arena_nested/main\n"
                "  (struct Box (field b buf))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (arena_scope\n"
                "      (let mid (new Box (alloc 1)))\n"
                "      (arena_scope\n"
                "        (let inner (alloc 1))\n"
                "        (set_field mid b inner)))\n"
                "    (ret 0))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ar_nested)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0205" in (r.stdout + r.stderr), f"expected E0205 on nested arena: {r.stdout!r} {r.stderr!r}"

            # 4a. Audit §3.1 Hole #7: UAF through a helper taking `mut`
            sp_uaf_mut = write_case(
                "uaf_mut_helper",
                "# uaf_mut_helper/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module uaf_mut_helper/main\n"
                "  (fn drop_bad (params (mut b buf)) (eff alloc) (ret i64) (body (ret (host mem.free_buf b))))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let b (host mem.alloc_buf 1))\n"
                "    (store b 0 7)\n"
                "    (let _f (call drop_bad b))\n"
                "    (ret (load b 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_uaf_mut)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0202" in (r.stdout + r.stderr), f"expected E0202: {r.stdout!r} {r.stderr!r}"

            # 4b. UAF through a linear `mv` helper -> caught in caller as E0201
            sp_uaf_mv = write_case(
                "uaf_mv_helper",
                "# uaf_mv_helper/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module uaf_mv_helper/main\n"
                "  (fn drop_ok (params (mv b buf)) (eff alloc) (ret i64) (body (ret (host mem.free_buf b))))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let b (host mem.alloc_buf 1))\n"
                "    (store b 0 7)\n"
                "    (let _f (call drop_ok b))\n"
                "    (ret (load b 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_uaf_mv)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0201" in (r.stdout + r.stderr), f"expected E0201: {r.stdout!r} {r.stderr!r}"

            # 4c. Freeing un-detached struct field without replacing -> E0202; with `set_field` detach -> PASS
            sp_uaf_fld = write_case(
                "uaf_field",
                "# uaf_field/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module uaf_field/main\n"
                "  (struct Holder (field data buf))\n"
                "  (fn bad (params) (eff alloc) (ret i64) (body\n"
                "    (let h (new Holder (host mem.alloc_buf 1)))\n"
                "    (let old (get h data))\n"
                "    (let _f (host mem.free_buf old))\n"
                "    (ret 0))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_uaf_fld)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0202" in (r.stdout + r.stderr), f"expected E0202: {r.stdout!r} {r.stderr!r}"

            sp_detach_ok = write_case(
                "detach_free_ok",
                "# detach_free_ok/main\n\n## Permissions\n- Only: `alloc`\n\n## Behavior\n\n"
                "### `good() -> int`\n- Returns `result == 1`\n",
                "(module detach_free_ok/main\n"
                "  (struct Holder (field data buf))\n"
                "  (fn good (params) (eff alloc) (ret i64) (body\n"
                "    (let h (new Holder (host mem.alloc_buf 1)))\n"
                "    (let old (get h data))\n"
                "    (set_field h data (alloc 1))\n"
                "    (let _f (host mem.free_buf old))\n"
                "    (ret 1))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_detach_ok)], cwd=root)
            assert b"verify ok:" in r.stdout, f"expected safe detach-and-free to verify: {r.stdout!r}"

            # 5a. Audit §3.1 Hole #11: wrong argument type passed to `thread.spawn` -> E0102
            sp_ts_type = write_case(
                "ts_wrong_type",
                "# ts_wrong_type/main\n\n## Permissions\n- Only: `alloc, async`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module ts_wrong_type/main\n"
                "  (fn worker (params (ref b buf)) (eff) (ret i64) (body (ret (len b))))\n"
                "  (fn bad (params) (eff alloc async) (ret i64) (body\n"
                "    (let h (host thread.spawn worker 12345))\n"
                "    (ret (host thread.join h)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ts_type)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0102" in (r.stdout + r.stderr), f"expected E0102: {r.stdout!r} {r.stderr!r}"

            # 5b. Audit §3.1 Hole #10: two threads incrementing one buffer via `(mut b buf)` -> E0204
            sp_ts_race = write_case(
                "ts_mut_race",
                "# ts_mut_race/main\n\n## Permissions\n- Only: `alloc, async`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module ts_mut_race/main\n"
                "  (fn inc (params (mut b buf)) (eff) (req (ge (len b) 1)) (ret i64)\n"
                "    (body (store b 0 (add (load b 0) 1)) (ret 0)))\n"
                "  (fn bad (params) (eff alloc async) (ret i64) (body\n"
                "    (let b (alloc 1))\n"
                "    (let h1 (host thread.spawn inc b))\n"
                "    (let h2 (host thread.spawn inc b))\n"
                "    (let _1 (host thread.join h1))\n"
                "    (let _2 (host thread.join h2))\n"
                "    (ret (load b 0)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ts_race)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0204" in (r.stdout + r.stderr), f"expected E0204: {r.stdout!r} {r.stderr!r}"

            # 5c. Deeply-immutable `ref` inside `thread.spawn` worker AND parent freeze after spawn
            sp_ts_refmut = write_case(
                "ts_ref_mut",
                "# ts_ref_mut/main\n\n## Permissions\n- Only: `alloc, async`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module ts_ref_mut/main\n"
                "  (struct Shared (field cell buf))\n"
                "  (fn w (params (ref s Shared)) (eff) (req (ge (len (get s cell)) 1)) (ret i64)\n"
                "    (body (let c (get s cell)) (store c 0 1) (ret 0)))\n"
                "  (fn bad (params) (eff alloc async) (ret i64) (body\n"
                "    (let s (new Shared (alloc 1)))\n"
                "    (let h (host thread.spawn w s))\n"
                "    (ret (host thread.join h)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ts_refmut)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0202" in (r.stdout + r.stderr), f"expected E0202: {r.stdout!r} {r.stderr!r}"

            sp_ts_parent_mut = write_case(
                "ts_parent_mut",
                "# ts_parent_mut/main\n\n## Permissions\n- Only: `alloc, async`\n\n## Behavior\n\n"
                "### `bad() -> int`\n- Returns `result >= 0`\n",
                "(module ts_parent_mut/main\n"
                "  (fn reader (params (ref b buf)) (eff) (req (ge (len b) 1)) (ret i64) (body (ret (load b 0))))\n"
                "  (fn bad (params) (eff alloc async) (ret i64) (body\n"
                "    (let b (alloc 1))\n"
                "    (let h (host thread.spawn reader b))\n"
                "    (store b 0 99)\n"
                "    (ret (host thread.join h)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ts_parent_mut)], cwd=root, expect_ok=False)
            assert r.returncode != 0 and b"E0202" in (r.stdout + r.stderr), f"expected E0202 on parent mutation: {r.stdout!r} {r.stderr!r}"

            # 5d. Positive control: atomic sharing across `thread.spawn` via `(ref s Shared)` verifies cleanly
            sp_ts_ok = write_case(
                "ts_atomic_ok",
                "# ts_atomic_ok/main\n\n## Permissions\n- Only: `alloc, async`\n\n## Behavior\n\n"
                "### `good() -> int`\n- Returns `result >= 1`\n",
                "(module ts_atomic_ok/main\n"
                "  (struct Shared (field cell buf))\n"
                "  (fn worker (params (ref s Shared)) (eff async) (req (ge (len (get s cell)) 1)) (ret i64)\n"
                "    (body (let _p (host atomic.fetch_add (get s cell) 0 1)) (ret 0)))\n"
                "  (fn good (params) (eff alloc async) (ret i64) (body\n"
                "    (let s (new Shared (alloc 1)))\n"
                "    (let h1 (host thread.spawn worker s))\n"
                "    (let h2 (host thread.spawn worker s))\n"
                "    (let _1 (host thread.join h1))\n"
                "    (let _2 (host thread.join h2))\n"
                "    (ret (select (ge (host atomic.load (get s cell) 0) 0) 1 2)))))\n",
            )
            r = run_cmd([self.terrane, "verify", str(sp_ts_ok)], cwd=root)
            assert b"verify ok:" in r.stdout, f"expected atomic thread.spawn to verify: {r.stdout!r}"

    def test_phase2d_conformance_and_verify_by_default(self) -> None:
        """Phase 2D: permanent conformance/profile-invalid/ must-reject corpus + verify-by-default (--no-verify opt-out)."""
        # 1. Every fixture in conformance/profile-invalid/ MUST be rejected (from repo root AND from inside fixture dir)
        corpus_dir = self.repo_root / "conformance" / "profile-invalid"
        fixtures = sorted(corpus_dir.glob("*/main.trn.v.md"))
        assert len(fixtures) >= 19, f"expected >= 19 must-reject fixtures, found {len(fixtures)}"
        for sp in fixtures:
            rel = sp.relative_to(self.repo_root)
            r_root = run_cmd([self.terrane, "verify", str(rel), "--no-cache"], cwd=self.repo_root, expect_ok=False)
            assert r_root.returncode != 0, f"conformance fixture unexpectedly passed from repo root: {rel}"
            r_in = run_cmd([self.terrane, "verify", "main.trn.v.md", "--no-cache"], cwd=sp.parent, expect_ok=False)
            assert r_in.returncode != 0, f"conformance fixture unexpectedly passed from CWD={sp.parent}: {rel}"

        # 2. Verify-by-default in `terrane build --native`, `terrane emit --native`, and `terrane run` (`--no-verify` opt-out)
        with tempfile.TemporaryDirectory(prefix="terrane-phase2d-vdef-") as tmp:
            root = Path(tmp)
            bad_plate = root / "plates" / "bad_contract"
            (bad_plate / ".trn").mkdir(parents=True)
            (bad_plate / "_plate.trn.v.md").write_text(
                "# bad_contract\n\n## Permissions\n- Only: `io`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (bad_plate / "main.trn.v.md").write_text(
                "# bad_contract/main\n\n## Permissions\n- Only: `io`\n\n## Behavior\n\n"
                "### `main() -> int`\n- Returns `result == 999`\n",
                encoding="utf-8",
            )
            (bad_plate / ".trn" / "main.trn").write_text(
                '(module bad_contract/main\n'
                '  (fn main (params) (eff io) (ens (eq result 999)) (ret i64)\n'
                '    (body (do (host io.write_bytes "UNVERIFIED_RAN")) (ret 0))))\n',
                encoding="utf-8",
            )

            out_bin = root / exe("bad_bin")
            # 2a. `build --native` MUST fail by default and not emit the binary
            r_b = run_cmd(
                [self.terrane, "build", "plates/bad_contract", "--native", "--no-cache", "-o", str(out_bin)],
                cwd=root,
                expect_ok=False,
            )
            assert r_b.returncode != 0 and b"verify failed:" in r_b.stderr and b"--no-verify" in r_b.stderr, (
                f"expected default build --native verification failure: out={r_b.stdout!r} err={r_b.stderr!r}"
            )
            assert not out_bin.exists(), "failed default build --native should not create output binary"

            # 2b. `build --native --no-verify` explicitly opts out and succeeds
            run_cmd(
                [self.terrane, "build", "plates/bad_contract", "--native", "--no-cache", "--no-verify", "-o", str(out_bin)],
                cwd=root,
            )
            rr = run_cmd([str(out_bin)], cwd=root)
            assert rr.stdout == b"UNVERIFIED_RAN"

            # 2c. `run <plate>` MUST fail by default; `--no-verify` allows running
            r_run = run_cmd([self.terrane, "run", "plates/bad_contract"], cwd=root, expect_ok=False)
            assert r_run.returncode != 0 and b"verify failed:" in r_run.stderr and b"--no-verify" in r_run.stderr, (
                f"expected default run verification failure: out={r_run.stdout!r} err={r_run.stderr!r}"
            )
            r_run_nv = run_cmd([self.terrane, "run", "plates/bad_contract", "--no-verify"], cwd=root)
            assert r_run_nv.stdout == b"UNVERIFIED_RAN"

            # 2d. `emit <spec> --native` MUST fail by default; `--no-verify` opts out
            emit_bin = root / exe("bad_emit")
            r_em = run_cmd(
                [self.terrane, "emit", "plates/bad_contract/main.trn.v.md", "--native", "--no-cache", "-o", str(emit_bin)],
                cwd=root,
                expect_ok=False,
            )
            assert r_em.returncode != 0 and b"verify failed:" in r_em.stderr and b"--no-verify" in r_em.stderr
            run_cmd(
                [self.terrane, "emit", "plates/bad_contract/main.trn.v.md", "--native", "--no-cache", "--no-verify", "-o", str(emit_bin)],
                cwd=root,
            )
            assert emit_bin.exists()

            # 2e. Bare `.trn` file without a spec: `terrane run` proves inline contracts by default
            bare = root / "bare_bad.trn"
            bare.write_text(
                '(module bare_bad\n'
                '  (fn main (params) (eff io) (ens (eq result 42)) (ret i64)\n'
                '    (body (do (host io.write_bytes "BARE_RAN")) (ret 0))))\n',
                encoding="utf-8",
            )
            r_bare = run_cmd([self.terrane, "run", str(bare)], cwd=root, expect_ok=False)
            assert r_bare.returncode != 0 and b"prove failed:" in r_bare.stderr and b"--no-verify" in r_bare.stderr
            r_bare_nv = run_cmd([self.terrane, "run", str(bare), "--no-verify"], cwd=root)
            assert r_bare_nv.stdout == b"BARE_RAN"

            # 2f. Valid plate: `build --native --json` & `run` emit clean stdout (zero verify chatter)
            greeter_bin = root / exe("greeter_vdef")
            r_gj = run_cmd(
                [self.terrane, "build", "examples/greeter", "--native", "--json", "-o", str(greeter_bin)],
                cwd=self.repo_root,
            )
            meta = json.loads(r_gj.stdout.decode("utf-8"))
            assert meta["native"] is True and meta["bytes"] > 0, f"unexpected build json: {meta}"
            r_gr = run_cmd([self.terrane, "run", "examples/greeter", "--", "Terrane"], cwd=self.repo_root)
            assert r_gr.stdout == b"Hello, Terrane!\n", f"verify output leaked into run stdout: {r_gr.stdout!r}"

    def test_phase2d_wasm_vs_native_differential(self) -> None:
        """Phase 2D: differential oracle running identical multi-feature programs on Wasm AND Native AOT."""
        with tempfile.TemporaryDirectory(prefix="terrane-phase2d-diff-") as tmp:
            ws = Path(tmp)
            for sub in ("core", "alloc"):
                shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
            shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")

            plate = ws / "plates" / "diff_oracle"
            (plate / ".trn").mkdir(parents=True)
            (plate / "_plate.trn.v.md").write_text(
                "# diff_oracle\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Wasm size: <= 128 KB\n",
                encoding="utf-8",
            )
            (plate / "main.trn.v.md").write_text(
                "# diff_oracle/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n\n"
                "## Limits\n- Wasm size: <= 128 KB\n\n"
                "## Behavior\n\n"
                "### `case_arith(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_shifts(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_do_order(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_f64(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_adt_closure(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_recursion(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `case_sort_hash(x: int) -> int`\n- Unchecked: `integration test fixture`\n"
                "### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (plate / ".trn" / "main.trn").write_text(
                '(module diff_oracle/main\n'
                '  (use std/core/cursor as cur)\n'
                '  (use std/core/sort as srt)\n'
                '  (use std/alloc/blake3 as b3)\n'
                '  (use std/alloc/sha256 as sh)\n'
                '  (use std/alloc/str_buf as sb)\n'
                '  (struct Pair (field a i64) (field b i64))\n'
                '  (enum Shape (variant Zero) (variant Rect Pair) (variant Sq i64))\n'
                '  (fn_type Unary (params i64) (eff) (ret i64))\n'
                '  (fn add_to_buf (params (mut b buf) (val d i64)) (eff) (req (ge (len b) 1)) (ret i64)\n'
                '    (body (store b 0 (add (mul (load b 0) 10) d)) (ret (load b 0))))\n'
                '  ; 1. Hardware truncating div/rem across all 4 sign combinations\n'
                '  (fn case_arith (params (val x i64)) (eff) (ret i64) (body\n'
                '    (let d1 (div -20 7))\n'
                '    (let r1 (rem -20 7))\n'
                '    (let d2 (div 20 -7))\n'
                '    (let r2 (rem 20 -7))\n'
                '    (let d3 (div -20 -7))\n'
                '    (let r3 (rem -20 -7))\n'
                '    (let r4 (rem -7 1024))\n'
                '    (let d5 (div (sub x 37) 5))\n'
                '    (let r5 (rem (sub x 37) 5))\n'
                '    (ret (add (mul d1 1000000) (add (mul r1 100000) (add (mul d2 10000)\n'
                '         (add (mul r2 1000) (add (mul d3 100) (add (mul r3 10) (add r4 (add (mul d5 3) r5)))))))))))\n'
                '  ; 2. Mod-64 shifts (count 0, 63, 64, 65, 66) + bitwise\n'
                '  (fn case_shifts (params (val x i64)) (eff) (ret i64) (body\n'
                '    (let s0 (shl 1 0))\n'
                '    (let s64 (shl 1 64))\n'
                '    (let s65 (shl 1 65))\n'
                '    (let sr1 (shr -16 2))\n'
                '    (let sr66 (shr -16 66))\n'
                '    (let su1 (shr_u 255 4))\n'
                '    (let su64 (shr_u 255 64))\n'
                '    (let mix (bxor (bor (band x 255) 16) 42))\n'
                '    (ret (add s0 (add (mul s64 3) (add (mul s65 7) (add sr1 (add sr66 (add su1 (add su64 mix))))))))))\n'
                '  ; 3. Multi-form (do ...) evaluation order + arena_scope + copy_bytes\n'
                '  (fn case_do_order (params (val x i64)) (eff alloc) (ret i64) (body\n'
                '    (let b (alloc 2))\n'
                '    (store b 0 0)\n'
                '    (do (call add_to_buf b 1) (call add_to_buf b 2) (call add_to_buf b 3) (call add_to_buf b 4))\n'
                '    (let_mut sum 0)\n'
                '    (arena_scope\n'
                '      (let tmp (alloc_bytes 8))\n'
                '      (copy_bytes tmp 0 "ABCDEFGH" 0 8)\n'
                '      (let sub_ (subslice_bytes tmp 2 3))\n'
                '      (set sum (add (load_u8 sub_ 0) (add (load_u8 sub_ 1) (load_u8 sub_ 2)))))\n'
                '    (ret (add (load b 0) (add sum x)))))\n'
                '  ; 4. f64 IEEE-754 ops + conversions\n'
                '  (fn case_f64 (params (val x i64)) (eff) (ret i64) (body\n'
                '    (let fx (i64_to_f64 x))\n'
                '    (let sq (fsqrt (fadd (fmul fx fx) 16.0)))\n'
                '    (let fl (ffloor (fdiv (fmul sq 100.0) 3.0)))\n'
                '    (let cl (fceil (fabs (fsub -12.25 fx))))\n'
                '    (let mn (fmin fl cl))\n'
                '    (let mx (fmax fl cl))\n'
                '    (ret (add (f64_to_i64 fl) (add (f64_to_i64 cl) (add (f64_to_i64 mn) (f64_to_i64 mx)))))))\n'
                '  ; 5. Structs + ADTs + match + first-class closure with capture\n'
                '  (fn eval_shape (params (ref sh Shape)) (eff) (ret i64) (body\n'
                '    (match sh\n'
                '      (case (Zero) (ret 0))\n'
                '      (case (Rect p) (ret (mul (get p a) (get p b))))\n'
                '      (case (Sq s) (ret (mul s s))))))\n'
                '  (fn apply_twice (params (val f Unary) (val v i64)) (eff) (ret i64) (body\n'
                '    (ret (call_fn f (call_fn f v)))))\n'
                '  (fn case_adt_closure (params (val x i64)) (eff alloc) (ret i64) (body\n'
                '    (let p (new Pair x (add x 5)))\n'
                '    (let a1 (call eval_shape (make Shape Rect p)))\n'
                '    (let a2 (call eval_shape (make Shape Sq (add x 2))))\n'
                '    (let bias (add x 1))\n'
                '    (let f (lambda Unary (cap (bias i64)) (params (val k i64)) (ret (add (mul k 2) bias))))\n'
                '    (let r (call apply_twice f 3))\n'
                '    (ret (add a1 (add a2 r)))))\n'
                '  ; 6. Direct & mutual recursion with (decreases ...)\n'
                '  (fn fact (params (val n i64)) (eff) (req (and (ge n 0) (le n 12))) (decreases n) (ret i64) (body\n'
                '    (if (le n 1) (then (ret 1)))\n'
                '    (ret (mul n (call fact (sub n 1))))))\n'
                '  (fn is_even (params (val n i64)) (eff) (req (and (ge n 0) (le n 200))) (decreases n) (ret i64) (body\n'
                '    (if (eq n 0) (then (ret 1)))\n'
                '    (ret (call is_odd (sub n 1)))))\n'
                '  (fn is_odd (params (val n i64)) (eff) (req (and (ge n 0) (le n 200))) (decreases n) (ret i64) (body\n'
                '    (if (eq n 0) (then (ret 0)))\n'
                '    (ret (call is_even (sub n 1)))))\n'
                '  (fn case_recursion (params (val x i64)) (eff) (ret i64) (body\n'
                '    (let n (select (and (ge x 0) (le x 10)) x 5))\n'
                '    (ret (add (call fact n) (add (mul (call is_even (add n 14)) 100) (mul (call is_odd (add n 15)) 10))))))\n'
                '  ; 7. std/core/sort + std/alloc/{blake3,sha256} deterministic hash parity\n'
                '  (fn case_sort_hash (params (val x i64)) (eff alloc) (ret i64) (body\n'
                '    (let arr (alloc 6))\n'
                '    (store arr 0 42) (store arr 1 -7) (store arr 2 x) (store arr 3 100) (store arr 4 0) (store arr 5 -99)\n'
                '    (do (call srt::sort_i64 arr))\n'
                '    (let b3h (call b3::blake3_hex "terrane-differential-oracle"))\n'
                '    (let shh (call sh::sha256_hex "terrane-differential-oracle"))\n'
                '    (let_mut acc (add (load arr 0) (add (mul (load arr 2) 3) (mul (load arr 5) 7))))\n'
                '    (if (ge (len b3h) 8) (then (set acc (add acc (add (load_u8 b3h 0) (load_u8 b3h 7))))))\n'
                '    (if (ge (len shh) 8) (then (set acc (add acc (add (load_u8 shh 0) (load_u8 shh 7))))))\n'
                '    (ret acc)))\n'
                '  (fn main (params (ref args bytes)) (eff alloc io) (ret i64) (body\n'
                '    (let out (call sb::str_buf_new 256))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_arith 11)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_shifts 13)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_do_order 7)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_f64 3)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_adt_closure 4)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_recursion 6)))\n'
                '    (do (call sb::str_buf_push_u8 out 44))\n'
                '    (do (call sb::str_buf_push_i64 out (call case_sort_hash 19)))\n'
                '    (do (host io.write_bytes (call sb::str_buf_finish out)))\n'
                '    (ret 0))))\n',
                encoding="utf-8",
            )

            wasm_path = ws / "diff_oracle.wasm"
            nat_path = ws / exe("diff_oracle_bin")
            # Build BOTH Wasm and Native (Native verifies automatically!)
            run_cmd([self.terrane, "build", "diff_oracle", "--no-cache", "-o", str(wasm_path)], cwd=ws)
            run_cmd([self.terrane, "build", "diff_oracle", "--native", "--no-cache", "-o", str(nat_path)], cwd=ws)

            # Execute Native binary
            r_nat = run_cmd([str(nat_path)], cwd=ws)
            nat_vals = [int(v) for v in r_nat.stdout.decode("utf-8").strip().split(",")]
            assert len(nat_vals) == 7, f"expected 7 differential values, got {nat_vals}"

            # Execute EVERY exported function on the Wasm interpreter AND compare against Native!
            cases = [
                ("case_arith", "11"),
                ("case_shifts", "13"),
                ("case_do_order", "7"),
                ("case_f64", "3"),
                ("case_adt_closure", "4"),
                ("case_recursion", "6"),
                ("case_sort_hash", "19"),
            ]
            for idx, (fn_name, arg_s) in enumerate(cases):
                r_w = run_cmd(
                    [self.terrane, "run", str(wasm_path), "--fn", fn_name, "--args", arg_s],
                    cwd=ws,
                )
                w_val = int(r_w.stdout.decode("utf-8").strip().splitlines()[-1].strip())
                assert w_val == nat_vals[idx], (
                    f"Wasm-vs-Native divergence in {fn_name}({arg_s}): wasm={w_val} != native={nat_vals[idx]}"
                )

            # Also verify `case_do_order` actually ran ALL 4 children (1234 + ('C'+'D'+'E'=204) + 7 = 1445)
            assert nat_vals[2] == 1445, f"expected multi-form do_order == 1445, got {nat_vals[2]}"

    def test_phase3a_http_smuggling_chunked_pipeline_and_date(self) -> None:
        """Suite #68: Phase 3.1 HTTP/1.1 smuggling probes, chunked framing, Host requirement, >64 pipeline drain, and live Date freshness."""
        import socket

        def parse_http_responses(raw: bytes) -> list[tuple[int, dict[str, str], bytes]]:
            out: list[tuple[int, dict[str, str], bytes]] = []
            pos = 0
            while pos < len(raw):
                hdr_end = raw.find(b"\r\n\r\n", pos)
                assert hdr_end != -1, f"incomplete HTTP response header at offset {pos}: {raw[pos:pos + 200]!r}"
                head_lines = raw[pos:hdr_end].decode("latin1").split("\r\n")
                parts = head_lines[0].split(" ", 2)
                assert parts[0].startswith("HTTP/1."), f"bad status line: {head_lines[0]!r}"
                status = int(parts[1])
                hdrs: dict[str, str] = {}
                for ln in head_lines[1:]:
                    k, v = ln.split(":", 1)
                    hdrs[k.strip().lower()] = v.strip()
                cl = int(hdrs.get("content-length", "0"))
                body_start = hdr_end + 4
                body_end = body_start + cl
                assert body_end <= len(raw), f"truncated body: need {body_end}, have {len(raw)}"
                out.append((status, hdrs, raw[body_start:body_end]))
                pos = body_end
            return out

        def send_and_read_eof(port: int, payload: bytes, timeout: float = 5.0) -> bytes:
            with socket.create_connection(("127.0.0.1", port), timeout=timeout) as s:
                s.settimeout(timeout)
                s.sendall(payload)
                chunks: list[bytes] = []
                while True:
                    try:
                        data = s.recv(65536)
                    except socket.timeout as exc:
                        raise AssertionError(f"timed out waiting for EOF; got {sum(len(c) for c in chunks)} bytes") from exc
                    if not data:
                        break
                    chunks.append(data)
                return b"".join(chunks)

        with tempfile.TemporaryDirectory(prefix="terrane-phase3a-http-") as td:
            td_path = Path(td)
            tfb_bin = td_path / exe("tfb_bench")
            run_cmd(
                [self.terrane, "build", "examples/tfb_bench", "--native", "-o", str(tfb_bin)],
                cwd=self.repo_root,
            )
            srv = subprocess.Popen(
                [str(tfb_bin), "--host", "127.0.0.1", "--port", "0", "--threads", "2", "--max-conns", "32"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                assert srv.stdout is not None
                banner = srv.stdout.readline().strip()
                assert banner.startswith("TFB_READY http://127.0.0.1:"), f"unexpected banner: {banner!r}"
                port = int(banner.split(":")[2].split()[0])

                # 1. Request smuggling probe: whitespace before ':' in Content-Length
                smug_cl = (
                    b"POST /plaintext HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Content-Length : 31\r\n\r\n"
                    b"GET /json HTTP/1.1\r\n"
                    b"Host: a\r\n\r\n"
                )
                r1 = parse_http_responses(send_and_read_eof(port, smug_cl))
                assert len(r1) == 1 and r1[0][0] == 400, f"expected single 400 for space-before-colon smuggling, got {r1!r}"

                # 2. Valid chunked POST followed by keep-alive GET /json on the same connection
                chunked_ok = (
                    b"POST /plaintext HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Transfer-Encoding: chunked\r\n\r\n"
                    b"5\r\nhello\r\n0\r\n\r\n"
                    b"GET /json HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Connection: close\r\n\r\n"
                )
                r2 = parse_http_responses(send_and_read_eof(port, chunked_ok))
                assert len(r2) == 2, f"expected exact 2 responses for chunked POST + keep-alive GET, got {r2!r}"
                assert r2[0][0] == 200 and r2[0][2] == b"Hello, World!", r2[0]
                assert r2[1][0] == 200 and json.loads(r2[1][2]) == {"message": "Hello, World!"}, r2[1]

                # 3. Chunk extension shaped like a request line MUST NOT execute hidden /json
                chunk_ext_smug = (
                    b"POST /plaintext HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Transfer-Encoding: chunked\r\n\r\n"
                    b"1;GET /json HTTP/1.1\r\nX\r\n0\r\nX-Trailer: ok\r\n\r\n"
                    b"GET /health HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Connection: close\r\n\r\n"
                )
                r3 = parse_http_responses(send_and_read_eof(port, chunk_ext_smug))
                assert len(r3) == 2, f"expected exact 2 responses for chunk-extension probe, got {r3!r}"
                assert r3[0][0] == 200 and r3[0][2] == b"Hello, World!", r3[0]
                assert r3[1][0] == 200 and json.loads(r3[1][2]).get("ok") is True, r3[1]

                # 4. Conflicting Transfer-Encoding + Content-Length -> single 400 & close
                te_cl = (
                    b"POST /plaintext HTTP/1.1\r\n"
                    b"Host: a\r\n"
                    b"Transfer-Encoding: chunked\r\n"
                    b"Content-Length: 5\r\n\r\n"
                    b"0\r\n\r\n"
                )
                r4 = parse_http_responses(send_and_read_eof(port, te_cl))
                assert len(r4) == 1 and r4[0][0] == 400, f"expected 400 for TE+CL conflict, got {r4!r}"

                # 5. Missing Host / Duplicate Host on HTTP/1.1 -> 400; HTTP/1.0 without Host -> 200
                r5_missing = parse_http_responses(send_and_read_eof(port, b"GET /plaintext HTTP/1.1\r\n\r\n"))
                assert len(r5_missing) == 1 and r5_missing[0][0] == 400, r5_missing
                r5_dup = parse_http_responses(send_and_read_eof(port, b"GET /plaintext HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n"))
                assert len(r5_dup) == 1 and r5_dup[0][0] == 400, r5_dup
                r5_h10 = parse_http_responses(send_and_read_eof(port, b"GET /plaintext HTTP/1.0\r\n\r\n"))
                assert len(r5_h10) == 1 and r5_h10[0][0] == 200 and r5_h10[0][2] == b"Hello, World!", r5_h10

                # 6. 100 pipelined requests in ONE sendall() WITHOUT Connection: close (must drain all 100 without stalling at 64!)
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    s.settimeout(5.0)
                    s.sendall(b"GET /plaintext HTTP/1.1\r\nHost: a\r\n\r\n" * 100)
                    buf = bytearray()
                    deadline = time.monotonic() + 5.0
                    while buf.count(b"Hello, World!") < 100 and time.monotonic() < deadline:
                        chunk = s.recv(65536)
                        if not chunk:
                            break
                        buf.extend(chunk)
                    r6 = parse_http_responses(bytes(buf))
                    assert len(r6) == 100, f"expected all 100 pipelined responses without stalling, got {len(r6)}"
                    assert all(st == 200 and bd == b"Hello, World!" for st, _, bd in r6)

                # 7. Date header advances promptly under continuous keep-alive traffic
                seen_dates: set[str] = set()
                with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                    s.settimeout(2.0)
                    deadline = time.monotonic() + 3.5
                    while len(seen_dates) < 2 and time.monotonic() < deadline:
                        s.sendall(b"GET /plaintext HTTP/1.1\r\nHost: a\r\n\r\n")
                        rbuf = bytearray()
                        while b"Hello, World!" not in rbuf:
                            part = s.recv(4096)
                            assert part, "unexpected EOF while polling Date header"
                            rbuf.extend(part)
                        resps = parse_http_responses(bytes(rbuf))
                        assert len(resps) == 1 and resps[0][0] == 200
                        dt = resps[0][1].get("date", "")
                        assert dt.endswith(" GMT"), f"unexpected Date header: {dt!r}"
                        seen_dates.add(dt)
                        if len(seen_dates) < 2:
                            time.sleep(0.05)
                assert len(seen_dates) >= 2, f"Date header stayed stale under continuous load: {seen_dates!r}"
            finally:
                srv.terminate()
                try:
                    srv.wait(timeout=5.0)
                except subprocess.TimeoutExpired:
                    srv.kill()
                    srv.wait(timeout=5.0)

    def test_phase3b_native_arena_oom_guard_and_crash_diagnostics(self) -> None:
        """Suite #69: Phase 3.2 per-thread/main arena limit enforcement, guard pages, and function-name crash/stack-overflow diagnostics."""
        with tempfile.TemporaryDirectory(prefix="terrane-phase3b-crash-") as td:
            ws = Path(td)
            is_win = sys.platform == "win32"

            # 1. Worker thread allocating 264 MiB (audit §4.2 repro) -> clean fatal OOM with worker function name (no corruption / silent segfault!)
            w_oom_src = ws / "worker_oom.trn"
            w_oom_bin = ws / exe("worker_oom")
            w_oom_src.write_text(
                "(module p\n"
                "  (fn worker_oom (params (val x i64)) (eff alloc) (ret i64) (body\n"
                "    (let_mut i 0)\n"
                "    (let_mut acc 0)\n"
                "    (while (inv (and (ge i 0) (le i 270))) (decreases (sub 270 i)) (lt i 270)\n"
                "      (let b (alloc_bytes 1048576))\n"
                "      (store_u8 b 0 (band i 255))\n"
                "      (set acc (add acc (load_u8 b 0)))\n"
                "      (set i (add i 1)))\n"
                "    (ret acc)))\n"
                "  (fn main (params (ref args bytes)) (eff alloc async) (ret i64) (body\n"
                "    (let th (host thread.spawn worker_oom 1))\n"
                "    (ret (host thread.join th)))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(w_oom_src), "--native", "--no-cache", "--no-verify", "-o", str(w_oom_bin)], cwd=ws)
            r1 = subprocess.run([str(w_oom_bin)], capture_output=True, text=True, timeout=15)
            assert r1.returncode == 101, f"worker_oom: expected rc 101, got {r1.returncode}; stderr={r1.stderr!r}"
            assert "arena out of memory" in r1.stderr and "worker_oom" in r1.stderr and "stack backtrace:" in r1.stderr, r1.stderr

            # 2. Huge (alloc n) count wraparound protection (n = 2^61 would wrap n*8 to 0 without clamp!)
            huge_src = ws / "huge_alloc.trn"
            huge_bin = ws / exe("huge_alloc")
            huge_src.write_text(
                "(module p\n"
                "  (fn alloc_huge (params (val n i64)) (eff alloc) (ret i64) (body\n"
                "    (let_mut s 0)\n"
                "    (let_mut k 0)\n"
                "    (while (inv (and (ge k 0) (le k 1))) (decreases (sub 1 k)) (lt k 1)\n"
                "      (let b (alloc n))\n"
                "      (set s (len b))\n"
                "      (set k (add k 1)))\n"
                "    (ret s)))\n"
                "  (fn main (params (ref args bytes)) (eff alloc) (ret i64) (body\n"
                "    (ret (call alloc_huge 2305843009213693952)))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(huge_src), "--native", "--no-cache", "--no-verify", "-o", str(huge_bin)], cwd=ws)
            r2 = subprocess.run([str(huge_bin)], capture_output=True, text=True, timeout=15)
            assert r2.returncode == 101, f"huge_alloc: expected rc 101, got {r2.returncode}; stderr={r2.stderr!r}"
            assert "arena out of memory" in r2.stderr and "alloc_huge" in r2.stderr and "main" in r2.stderr, r2.stderr

            # 3. Verified deep recursion stack overflow on MAIN thread (audit §4.2 repro: 100% Z3-verified!)
            so_dir = ws / "stack_ovf"
            (so_dir / ".trn").mkdir(parents=True)
            (so_dir / "_plate.trn.v.md").write_text(
                "# stack_ovf\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (so_dir / "main.trn.v.md").write_text(
                "# stack_ovf/main\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n### `deep_rec(n: int) -> int`\n- Given `0 <= n <= 10000000`\n- Returns `result == n`\n\n"
                "### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                encoding="utf-8",
            )
            (so_dir / ".trn" / "main.trn").write_text(
                "(module stack_ovf/main\n"
                "  (fn deep_rec (params (val n i64)) (eff) (req (and (ge n 0) (le n 10000000))) (ens (eq result n)) (decreases n) (ret i64) (body\n"
                "    (if (le n 0) (then (ret 0)))\n"
                "    (ret (add 1 (call deep_rec (sub n 1))))))\n"
                "  (fn main (params (ref args bytes)) (eff) (ret i64) (body\n"
                "    (ret (call deep_rec 5000000)))))\n",
                encoding="utf-8",
            )
            so_bin = ws / exe("stack_ovf_bin")
            # Build WITH default Z3 verification enabled (proves 100% obligations pass, then catches stack overflow cleanly!)
            run_cmd([self.terrane, "build", "stack_ovf", "--native", "--no-cache", "-o", str(so_bin)], cwd=ws)
            r3 = subprocess.run([str(so_bin)], capture_output=True, text=True, timeout=15)
            is_mac = sys.platform == "darwin"
            valid_so_rcs = (138, 139) if is_mac else (139,)
            assert r3.returncode in valid_so_rcs, f"main stack overflow: expected rc in {valid_so_rcs}, got {r3.returncode}; stderr={r3.stderr!r}"
            expect_so_kinds = ("STACK_OVERFLOW",) if is_win else (("SIGSEGV", "SIGBUS") if is_mac else ("SIGSEGV",))
            assert any(k in r3.stderr for k in expect_so_kinds) and "deep_rec" in r3.stderr and "stack backtrace:" in r3.stderr, r3.stderr

            # 4. Deep recursion stack overflow on a WORKER thread (tests per-thread stack guard + sigaltstack / SetThreadStackGuarantee!)
            wso_src = ws / "worker_so.trn"
            wso_bin = ws / exe("worker_so")
            wso_src.write_text(
                "(module p\n"
                "  (fn worker_rec (params (val n i64)) (eff) (req (ge n 0)) (decreases n) (ret i64) (body\n"
                "    (if (le n 0) (then (ret 0)))\n"
                "    (ret (add 1 (call worker_rec (sub n 1))))))\n"
                "  (fn main (params (ref args bytes)) (eff async) (ret i64) (body\n"
                "    (let th (host thread.spawn worker_rec 200000))\n"
                "    (ret (host thread.join th)))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "emit", str(wso_src), "--native", "--no-cache", "--no-verify", "-o", str(wso_bin)], cwd=ws)
            r4 = subprocess.run([str(wso_bin)], capture_output=True, text=True, timeout=15)
            assert r4.returncode in valid_so_rcs, f"worker stack overflow: expected rc in {valid_so_rcs}, got {r4.returncode}; stderr={r4.stderr!r}"
            assert any(k in r4.stderr for k in expect_so_kinds) and "worker_rec" in r4.stderr and "stack backtrace:" in r4.stderr, r4.stderr

            # 5. Hardware SIGFPE / integer divide-by-zero (x86-64 only — ARM64 sdiv returns 0 without trapping)
            import platform
            if platform.machine().lower() in ("x86_64", "amd64"):
                fpe_src = ws / "div_zero.trn"
                fpe_bin = ws / exe("div_zero")
                fpe_src.write_text(
                    "(module p\n"
                    "  (fn div_boom (params (val a i64) (val b i64)) (eff) (ret i64) (body\n"
                    "    (let_mut s 0)\n"
                    "    (let_mut i 0)\n"
                    "    (while (inv (and (ge i 0) (le i 1))) (decreases (sub 1 i)) (lt i 1)\n"
                    "      (set s (div a b))\n"
                    "      (set i (add i 1)))\n"
                    "    (ret s)))\n"
                    "  (fn main (params (ref args bytes)) (eff) (ret i64) (body\n"
                    "    (ret (call div_boom 42 (len args))))))\n",
                    encoding="utf-8",
                )
                run_cmd([self.terrane, "emit", str(fpe_src), "--native", "--no-cache", "--no-verify", "-o", str(fpe_bin)], cwd=ws)
                r5 = subprocess.run([str(fpe_bin)], capture_output=True, text=True, timeout=15)
                exp_fpe_rc = 139 if is_win else 136
                exp_fpe_kind = "ARITHMETIC_FAULT" if is_win else "SIGFPE"
                assert r5.returncode == exp_fpe_rc, f"div_zero: expected rc {exp_fpe_rc}, got {r5.returncode}; stderr={r5.stderr!r}"
                assert exp_fpe_kind in r5.stderr and "div_boom" in r5.stderr and "stack backtrace:" in r5.stderr, r5.stderr

            # 6. Cross-compilation check across all 4 native targets (all embed TRNSYMT1 symbol table!)
            for tgt, hdr in [
                ("linux-x86_64", b"\x7fELF"),
                ("linux-arm64", b"\x7fELF"),
                ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                ("windows-x86_64", b"MZ"),
            ]:
                out_p = ws / f"x_{tgt}"
                run_cmd([self.terrane, "emit", str(w_oom_src), "--target", tgt, "--no-cache", "--no-verify", "-o", str(out_p)], cwd=ws)
                xb = out_p.read_bytes()
                assert xb.startswith(hdr), f"{tgt}: bad binary header {xb[:8]!r}"
                assert b"1TMYSNRT" in xb and b"worker_oom" in xb, f"{tgt}: missing TRNSYMT1 symbol table"

    def test_phase3c_tls_p384_sha384_errors_and_wycheproof(self) -> None:
        import ssl

        # 1. Verify std/crypto (including Wycheproof suite) and ext/tls (including SHA-384 & P-384 suite)
        run_cmd([self.terrane, "test", "plates/std/crypto"], cwd=self.repo_root)
        run_cmd([self.terrane, "test", "plates/ext/tls"], cwd=self.repo_root)

        # 2. Regression guard: aes_gcm.trn must not contain any secret-indexed SBOX lookup table
        aes_src = (self.repo_root / "plates/std/crypto/.trn/aes_gcm.trn").read_text(encoding="utf-8")
        assert "SBOX" not in aes_src, "aes_gcm.trn must remain table-free / constant-time (found SBOX)"
        assert "ct_sbox" in aes_src, "aes_gcm.trn missing algebraic ct_sbox"

        openssl_bin = shutil.which("openssl")
        assert openssl_bin, "openssl CLI required for P-384 / SHA-384 TLS 1.3 interop test"

        with tempfile.TemporaryDirectory(prefix="trn_tls3c_") as td:
            ws = Path(td)
            certs = ws / "certs"
            certs.mkdir()

            def ossl(*a: str) -> None:
                subprocess.check_call([openssl_bin, *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

            ext_ca = certs / "ca.ext"
            ext_ca.write_text("basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n", encoding="utf-8")
            ext_leaf = certs / "leaf.ext"
            ext_leaf.write_text("basicConstraints=CA:FALSE\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n", encoding="utf-8")

            # Chain A: P-384 Root CA -> P-384 Intermediate CA -> P-384 Leaf (all ecdsa-with-SHA384)
            ca_a_key, ca_a_crt = certs / "ca_a.key", certs / "ca_a.crt"
            int_a_key, int_a_csr, int_a_crt = certs / "int_a.key", certs / "int_a.csr", certs / "int_a.crt"
            leaf_a_key, leaf_a_csr, leaf_a_crt = certs / "leaf_a.key", certs / "leaf_a.csr", certs / "leaf_a.crt"
            ossl("ecparam", "-name", "secp384r1", "-genkey", "-noout", "-out", str(ca_a_key))
            ossl("req", "-new", "-x509", "-key", str(ca_a_key), "-sha384",
                 "-subj", "/CN=Terrane P384 Root", "-days", "365",
                 "-addext", "basicConstraints=critical,CA:TRUE", "-out", str(ca_a_crt))
            ossl("ecparam", "-name", "secp384r1", "-genkey", "-noout", "-out", str(int_a_key))
            ossl("req", "-new", "-key", str(int_a_key), "-sha384", "-subj", "/CN=Terrane P384 Inter", "-out", str(int_a_csr))
            ossl("x509", "-req", "-in", str(int_a_csr), "-CA", str(ca_a_crt), "-CAkey", str(ca_a_key),
                 "-CAcreateserial", "-sha384", "-days", "365", "-extfile", str(ext_ca), "-out", str(int_a_crt))
            ossl("ecparam", "-name", "secp384r1", "-genkey", "-noout", "-out", str(leaf_a_key))
            ossl("req", "-new", "-key", str(leaf_a_key), "-sha384", "-subj", "/CN=localhost", "-out", str(leaf_a_csr))
            ossl("x509", "-req", "-in", str(leaf_a_csr), "-CA", str(int_a_crt), "-CAkey", str(int_a_key),
                 "-CAcreateserial", "-sha384", "-days", "365", "-extfile", str(ext_leaf), "-out", str(leaf_a_crt))
            chain_a_crt = certs / "chain_a.crt"
            chain_a_crt.write_text(leaf_a_crt.read_text(encoding="utf-8") + int_a_crt.read_text(encoding="utf-8"), encoding="utf-8")

            # Chain B: RSA-2048 Root CA -> RSA-2048 Leaf signed with sha384WithRSAEncryption
            ca_b_key, ca_b_crt = certs / "ca_b.key", certs / "ca_b.crt"
            leaf_b_key, leaf_b_csr, leaf_b_crt = certs / "leaf_b.key", certs / "leaf_b.csr", certs / "leaf_b.crt"
            ossl("genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(ca_b_key))
            ossl("req", "-new", "-x509", "-key", str(ca_b_key), "-sha384",
                 "-subj", "/CN=Terrane RSA384 Root", "-days", "365",
                 "-addext", "basicConstraints=critical,CA:TRUE", "-out", str(ca_b_crt))
            ossl("genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048", "-out", str(leaf_b_key))
            ossl("req", "-new", "-key", str(leaf_b_key), "-sha384", "-subj", "/CN=localhost", "-out", str(leaf_b_csr))
            ossl("x509", "-req", "-in", str(leaf_b_csr), "-CA", str(ca_b_crt), "-CAkey", str(ca_b_key),
                 "-CAcreateserial", "-sha384", "-days", "365", "-extfile", str(ext_leaf), "-out", str(leaf_b_crt))

            def make_tls_server(cert_file: Path, key_file: Path, body: bytes, force_p256: bool = False):
                ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
                ctx.minimum_version = ssl.TLSVersion.TLSv1_3
                ctx.maximum_version = ssl.TLSVersion.TLSv1_3
                ctx.load_cert_chain(str(cert_file), str(key_file))
                ctx.set_alpn_protocols(["http/1.1"])
                if force_p256:
                    try:
                        ctx.set_ecdh_curve("prime256v1")
                    except Exception:
                        pass
                srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                srv.bind(("127.0.0.1", 0))
                srv.listen(8)
                srv.settimeout(0.2)
                stop_ev = threading.Event()
                ciphers_seen: list[str] = []

                def loop() -> None:
                    while not stop_ev.is_set():
                        try:
                            raw, _ = srv.accept()
                        except socket.timeout:
                            continue
                        except OSError:
                            break
                        try:
                            raw.settimeout(5.0)
                            with ctx.wrap_socket(raw, server_side=True) as tls_s:
                                cinfo = tls_s.cipher()
                                if cinfo:
                                    ciphers_seen.append(cinfo[0])
                                req = tls_s.recv(4096)
                                if req:
                                    resp = (
                                        b"HTTP/1.1 200 OK\r\nContent-Length: "
                                        + str(len(body)).encode("ascii")
                                        + b"\r\nConnection: close\r\n\r\n"
                                        + body
                                    )
                                    tls_s.sendall(resp)
                        except Exception:
                            pass
                        finally:
                            try:
                                raw.close()
                            except OSError:
                                pass

                th = threading.Thread(target=loop, daemon=True)
                th.start()
                return srv, srv.getsockname()[1], stop_ev, th, ciphers_seen

            srv_a, port_a, stop_a, th_a, ciphers_a = make_tls_server(chain_a_crt, leaf_a_key, b"P384_SHA384_OK")
            srv_b, port_b, stop_b, th_b, ciphers_b = make_tls_server(leaf_b_crt, leaf_b_key, b"RSA_SHA384_P256_OK", force_p256=True)

            # Reserve a guaranteed-closed port for TCP connect failure reason test
            closed_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            closed_sock.bind(("127.0.0.1", 0))
            closed_port = closed_sock.getsockname()[1]
            closed_sock.close()

            try:
                for sub in ("core", "alloc", "time", "rand", "crypto", "net", "http", "io"):
                    shutil.copytree(self.repo_root / "plates" / "std" / sub, ws / "plates" / "std" / sub)
                shutil.copy2(self.repo_root / "plates" / "std" / "_plate.trn.v.md", ws / "plates" / "std" / "_plate.trn.v.md")
                shutil.copytree(self.repo_root / "plates" / "ext" / "tls", ws / "plates" / "ext" / "tls")

                proj = ws / "plates" / "tls3c_probe"
                (proj / ".trn").mkdir(parents=True)
                (proj / "_plate.trn.v.md").write_text(
                    "# tls3c_probe\n\n## Permissions\n- Only: `alloc, clock, fs, net, rng, io`\n\n"
                    "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n"
                    "- `std/net` (allow: `alloc, fs, net`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n\n"
                    "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 4 MB\n- Fuel: <= 2,000,000\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (proj / "main.trn.v.md").write_text(
                    "# tls3c_probe/main\n\n## Permissions\n- Only: `alloc, clock, fs, net, rng, io`\n\n"
                    "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n"
                    "- `std/net` (allow: `alloc, fs, net`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n\n"
                    "## Behavior\n\n### `main(args: bytes) -> int`\n- Unchecked: `integration test fixture`\n",
                    encoding="utf-8",
                )
                ca_a_path = str(ca_a_crt).replace("\\", "/")
                ca_b_path = str(ca_b_crt).replace("\\", "/")
                (proj / ".trn" / "main.trn").write_text(
                    "(module tls3c_probe/main\n"
                    "  (use std/core/cursor as cur)\n"
                    "  (use std/net/tcp as tcp)\n"
                    "  (use ext/tls/conn as tls)\n"
                    "  (use ext/tls/https as https)\n"
                    "  (fn main (params (ref args bytes)) (eff alloc clock fs net rng io) (ret i64) (body\n"
                    f"    (let ca_a (host fs.read_bytes \"{ca_a_path}\"))\n"
                    f"    (let ca_b (host fs.read_bytes \"{ca_b_path}\"))\n"
                    "    (let cfg_a (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_a))\n"
                    "    (let cfg_b (call tls::tls_config_with_ca_pem (call tls::tls_config_default) ca_b))\n"
                    f"    ; 1. P-384 3-cert chain (ecdsa-with-SHA384) HTTPS GET\n"
                    f"    (let ra (call https::https_fetch \"GET\" \"https://127.0.0.1:{port_a}/p384\" \"\" \"\" cfg_a))\n"
                    "    (if (or (not (get ra ok)) (ne (get ra status) 200) (not (call cur::bytes_eq (get ra body) \"P384_SHA384_OK\")))\n"
                    "      (then (do (host io.write_bytes (call https::https_error ra))) (ret 1)))\n"
                    f"    ; 2. RSA-2048 sha384WithRSAEncryption + P-256 ECDHE HTTPS GET\n"
                    f"    (let rb (call https::https_fetch \"GET\" \"https://127.0.0.1:{port_b}/rsa384\" \"\" \"\" cfg_b))\n"
                    "    (if (or (not (get rb ok)) (ne (get rb status) 200) (not (call cur::bytes_eq (get rb body) \"RSA_SHA384_P256_OK\")))\n"
                    "      (then (do (host io.write_bytes (call https::https_error rb))) (ret 2)))\n"
                    "    ; 3. Untrusted CA produces explicit non-empty error reason via https_fetch\n"
                    f"    (let r_untrusted (call https::https_fetch \"GET\" \"https://127.0.0.1:{port_a}/\" \"\" \"\" cfg_b))\n"
                    "    (if (get r_untrusted ok) (then (ret 3)))\n"
                    "    (if (not (call cur::bytes_eq (call https::https_error r_untrusted) \"certificate chain not trusted by CA bundle\"))\n"
                    "      (then (do (host io.write_bytes (call https::https_error r_untrusted))) (ret 4)))\n"
                    "    ; 4. Hostname mismatch produces explicit error reason via tls_handshake_client\n"
                    f"    (let fd_hm (call tcp::connect_timeout \"127.0.0.1\" {port_a} 3000))\n"
                    "    (if (lt fd_hm 0) (then (ret 5)))\n"
                    "    (let c_hm (call tls::tls_handshake_client fd_hm \"wrong.example\" cfg_a))\n"
                    "    (do (call tcp::close fd_hm))\n"
                    "    (if (get c_hm ok) (then (ret 6)))\n"
                    "    (if (not (call cur::bytes_eq (call tls::tls_error c_hm) \"certificate hostname mismatch\"))\n"
                    "      (then (do (host io.write_bytes (call tls::tls_error c_hm))) (ret 7)))\n"
                    "    ; 5. Closed port produces explicit tcp connect failed reason\n"
                    f"    (let c_closed (call tls::tls_connect_with_config \"127.0.0.1\" {closed_port} cfg_a))\n"
                    "    (if (get c_closed ok) (then (ret 8)))\n"
                    "    (if (not (call cur::bytes_eq (call tls::tls_error c_closed) \"tcp connect failed\"))\n"
                    "      (then (do (host io.write_bytes (call tls::tls_error c_closed))) (ret 9)))\n"
                    "    (do (host io.write_bytes \"TLS3C_INTEROP_OK\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )
                bin_p = ws / exe("tls3c_probe")
                run_cmd([self.terrane, "build", "tls3c_probe", "--native", "--no-cache", "--no-verify", "-o", str(bin_p)], cwd=ws)
                res = run_cmd([str(bin_p)], cwd=ws)
                assert res.stdout == b"TLS3C_INTEROP_OK", f"unexpected tls3c stdout: {res.stdout!r}, stderr: {res.stderr!r}"
                assert ciphers_a and ciphers_b, f"expected live handshakes, got A={ciphers_a} B={ciphers_b}"
            finally:
                stop_a.set()
                stop_b.set()
                srv_a.close()
                srv_b.close()
                th_a.join(timeout=2.0)
                th_b.join(timeout=2.0)

    def test_phase3d_clean_room_install_and_bundled_std_ext(self) -> None:
        import tarfile
        import zipfile

        # 1. Verify install.sh / install.ps1 platform alignment & generate_manifests.py plates bundling
        install_sh = (self.repo_root / "install.sh").read_text(encoding="utf-8")
        assert "unsupported macOS architecture 'x86_64'" in install_sh, "install.sh must reject unsupported Intel Mac"
        assert "terrane-x86_64-apple-darwin.tar.gz" not in install_sh, "install.sh still references unpublished Intel Mac archive"
        install_ps1 = (self.repo_root / "install.ps1").read_text(encoding="utf-8")
        assert "Unsupported Windows architecture" in install_ps1, "install.ps1 must reject non-x64 Windows"
        gen_py = (self.repo_root / "deploy/packaging/generate_manifests.py").read_text(encoding="utf-8")
        assert 'pkgshare.install "plates"' in gen_py, "Homebrew formula must install bundled plates/"

        with tempfile.TemporaryDirectory(prefix="trn_cleanroom_") as td:
            root = Path(td)
            home = root / "terrane_home"
            dest_bin = home / "toolchains" / "0.9.9" / "bin"
            shim_dir = home / "bin"
            dest_bin.mkdir(parents=True)
            shim_dir.mkdir(parents=True)

            # 2. Build a release-layout archive bundling all 5 binaries + plates/std + plates/ext
            tool_names = [exe(n) for n in ("terrane", "terrane-verify", "terrane-build", "terrane-net", "terrane-mcp")]
            pkg_src = root / "pkg_stage"
            pkg_src.mkdir()
            for tn in tool_names:
                shutil.copy2(self.bin_dir / tn, pkg_src / tn)
            for sub in ("std", "ext"):
                shutil.copytree(
                    self.repo_root / "plates" / sub,
                    pkg_src / "plates" / sub,
                    ignore=shutil.ignore_patterns("tests", "build"),
                )

            if sys.platform == "win32":
                arch = root / "terrane-native-test.zip"
                with zipfile.ZipFile(arch, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                    for item in pkg_src.rglob("*"):
                        if item.is_file():
                            zf.write(item, item.relative_to(pkg_src))
                with zipfile.ZipFile(arch, "r") as zf:
                    zf.extractall(dest_bin)
            else:
                arch = root / "terrane-native-test.tar.gz"
                with tarfile.open(arch, "w:gz") as tf:
                    for item in pkg_src.iterdir():
                        tf.add(item, arcname=item.name)
                with tarfile.open(arch, "r:gz") as tf:
                    tf.extractall(dest_bin)

            # Activate versioned shim layout (matching install.sh / install.ps1)
            shim_exe = shim_dir / exe("terrane")
            shutil.copy2(dest_bin / exe("terrane"), shim_exe)
            (home / "current").write_text("0.9.9\n", encoding="utf-8")

            # 3. Run completely outside the Terrane repository in a brand-new empty directory!
            empty_ws = root / "empty_user_dir"
            empty_ws.mkdir()

            # 3a. `terrane std list core` must discover bundled std/ (never "No std modules found.")
            r_std = run_cmd([str(shim_exe), "std", "list", "core"], cwd=empty_ws)
            std_out = r_std.stdout.decode("utf-8", errors="replace")
            assert "std/core/cursor" in std_out and "No std modules found" not in std_out, (
                f"expected bundled std/core catalog in clean room, got: {std_out!r}"
            )

            # 3b. `terrane init` generates a working CI workflow that installs Terrane + Z3
            run_cmd([str(shim_exe), "init", "clean_app"], cwd=empty_ws)
            app_dir = empty_ws / "clean_app"
            ci_yml = (app_dir / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
            assert "install.sh" in ci_yml and "GITHUB_PATH" in ci_yml and "terrane verify" in ci_yml, (
                f"generated ci.yml must install Terrane before running terrane verify:\n{ci_yml}"
            )

            # 3c. Use BOTH bundled `std/alloc` and `ext/resilience` from this clean-room project!
            (app_dir / "_plate.trn.v.md").write_text(
                "# clean_app\n\nClean-room installed std/ext smoke test.\n\n"
                "## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std` (allow: `alloc`)\n- `ext/resilience` (allow: `alloc`)\n\n"
                "## Entrypoint\n- `main`\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Memory: <= 512 KB\n- Fuel: <= 500,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (app_dir / "main.trn.v.md").write_text(
                "# clean_app/main\n\n## Permissions\n- Only: `alloc, io`\n\n"
                "## Dependencies\n- `std/alloc` (allow: `alloc`)\n- `ext/resilience` (allow: `alloc`)\n\n"
                "## Behavior\n\n### `main(args: bytes) -> int`\n\n"
                "Uses bundled `std/alloc/str_buf` and `ext/resilience/backoff`.\n\n"
                "- Returns `result == 0`\n",
                encoding="utf-8",
            )
            (app_dir / ".trn" / "main.trn").write_text(
                "(module clean_app/main\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use ext/resilience/backoff as bo)\n"
                "  (fn main\n"
                "    (params (ref args bytes))\n"
                "    (eff alloc io)\n"
                "    (ens (eq result 0))\n"
                "    (ret i64)\n"
                "    (body\n"
                "      (let d (call bo::exp_backoff_cap 2 100 1000))\n"
                "      (let b (call sb::str_buf_new 64))\n"
                "      (do (call sb::str_buf_push_bytes b \"CLEAN_ROOM_OK:\"))\n"
                "      (do (call sb::str_buf_push_i64 b d))\n"
                "      (do (host io.write_bytes (call sb::str_buf_finish b)))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )

            # Verify, build native, and execute — with ZERO local plates/ directory!
            run_cmd([str(shim_exe), "verify"], cwd=app_dir)
            out_bin = app_dir / exe("clean_app_bin")
            run_cmd([str(shim_exe), "build", ".", "--native", "-o", str(out_bin)], cwd=app_dir)
            r_run = run_cmd([str(out_bin)], cwd=app_dir)
            assert r_run.stdout == b"CLEAN_ROOM_OK:400", f"unexpected clean-room output: {r_run.stdout!r}"

    def test_phase4_verifiedmark_core_05_and_wasm_corpus(self) -> None:
        """Suite #72: VerifiedMark Core 0.5 (- Unchecked:, no silent prose, balanced bool, Stage 10 vacuity, exists/count/permutation, tightened crypto/sort specs, and must-reject Wasm corpus)."""
        with tempfile.TemporaryDirectory(prefix="trn_phase4_vm05_") as td:
            ws = Path(td)
            (ws / ".trn").mkdir(parents=True)

            # 1. Explicit `- Unchecked:` passes & emits verifiedmark-report/0.5 with unchecked_exports >= 1
            unc_spec = ws / "unc.trn.v.md"
            unc_spec.write_text(
                "# unc\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n### `pass_through(x: int) -> int`\n\n"
                "- Unchecked: `explicit test opt-out`\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "unc.trn").write_text(
                "(module unc\n  (fn pass_through (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            r_unc = run_cmd([self.terrane, "verify", str(unc_spec), "--json", "--no-cache"], cwd=ws)
            rep_unc = json.loads(r_unc.stdout.decode("utf-8"))
            assert rep_unc["schema_version"] == "verifiedmark-report/0.5", rep_unc
            assert rep_unc["profile"] == "verifiedmark-wasm/0.5", rep_unc
            assert rep_unc["summary"]["unchecked_exports"] >= 1, rep_unc

            # 2. Empty `- Unchecked: `` ` rejected at parse
            bad_unc = ws / "bad_unc.trn.v.md"
            bad_unc.write_text(
                "# bad_unc\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `f(x: int) -> int`\n\n- Unchecked: ``\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "bad_unc.trn").write_text(
                "(module bad_unc\n  (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            r_bunc = run_cmd([self.terrane, "verify", str(bad_unc), "--json", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_bunc.returncode != 0, "empty - Unchecked: must fail"
            rep_bunc = json.loads(r_bunc.stdout.decode("utf-8"))
            assert any(d["stage"] == "parse" for d in rep_bunc["diagnostics"]), rep_bunc

            # 3. Silent prose-only export rejected at parse
            prose_spec = ws / "prose.trn.v.md"
            prose_spec.write_text(
                "# prose\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `f(x: int) -> int`\n\nProse only with no contract or check.\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "prose.trn").write_text(
                "(module prose\n  (fn f (params (val x i64)) (eff) (ret i64) (body (ret x))))\n",
                encoding="utf-8",
            )
            r_prose = run_cmd([self.terrane, "verify", str(prose_spec), "--json", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_prose.returncode != 0, "prose-only export must fail"
            rep_prose = json.loads(r_prose.stdout.decode("utf-8"))
            assert any(d["stage"] == "parse" for d in rep_prose["diagnostics"]), rep_prose

            # 4. Concrete-only bool table missing false rejected at parse; balanced table passes
            b_spec = ws / "bool_bal.trn.v.md"
            b_spec.write_text(
                "# bool_bal\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `is_pos(x: int) -> bool`\n\n| x | returns |\n| --- | --- |\n| 5 | true |\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "bool_bal.trn").write_text(
                "(module bool_bal\n  (fn is_pos (params (val x i64)) (eff) (ret bool) (body (ret (gt x 0)))))\n",
                encoding="utf-8",
            )
            r_bb = run_cmd([self.terrane, "verify", str(b_spec), "--json", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_bb.returncode != 0, "unbalanced concrete-only bool table must fail"
            rep_bb = json.loads(r_bb.stdout.decode("utf-8"))
            assert any(d["stage"] == "parse" for d in rep_bb["diagnostics"]), rep_bb

            b_spec.write_text(
                "# bool_bal\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `is_pos(x: int) -> bool`\n\n| x | returns |\n| --- | --- |\n| 5 | true |\n| -1 | false |\n",
                encoding="utf-8",
            )
            r_bb2 = run_cmd([self.terrane, "verify", str(b_spec), "--json", "--no-cache"], cwd=ws)
            rep_bb2 = json.loads(r_bb2.stdout.decode("utf-8"))
            assert rep_bb2["passed"] is True, rep_bb2
            assert rep_bb2["summary"]["stub_checks"]["count"] >= 1, rep_bb2

            # 5. Stage 10 vacuity rejects vacuous contract; `## Expect Failure` `vacuity` passes
            vac_spec = ws / "vac.trn.v.md"
            vac_spec.write_text(
                "# vac\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `double(x: int) -> int`\n\n- Returns `result == result`\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "vac.trn").write_text(
                "(module vac\n  (fn double (params (val x i64)) (eff) (ret i64) (body (ret (add x x)))))\n",
                encoding="utf-8",
            )
            r_vac = run_cmd([self.terrane, "verify", str(vac_spec), "--json", "--no-cache"], cwd=ws, expect_ok=False)
            assert r_vac.returncode != 0, "vacuous contract must fail Stage 10 vacuity"
            rep_vac = json.loads(r_vac.stdout.decode("utf-8"))
            vac_diags = [d for d in rep_vac["diagnostics"] if d["stage"] == "vacuity"]
            assert vac_diags and vac_diags[0]["witness"]["kind"] == "vacuity", rep_vac

            ef_vac = ws / "ef_vac.trn.v.md"
            ef_vac.write_text(
                "# ef_vac\n\n## Permissions\n- Only: `pure`\n\n## Behavior\n\n"
                "### `double(x: int) -> int`\n\n- Returns `result == result`\n\n"
                "## Expect Failure\n- Stage: `vacuity`\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "ef_vac.trn").write_text(
                "(module ef_vac\n  (fn double (params (val x i64)) (eff) (ret i64) (body (ret (add x x)))))\n",
                encoding="utf-8",
            )
            r_efv = run_cmd([self.terrane, "verify", str(ef_vac), "--json", "--no-cache"], cwd=ws)
            assert json.loads(r_efv.stdout.decode("utf-8"))["passed"] is True

            # 6. Core 0.5 primitives: exists, count, and permutation
            prim_spec2 = ws / "prims_exist.trn.v.md"
            prim_spec2.write_text(
                "# prims_exist\n\n## Permissions\n- Only: `pure`\n\n## Limits\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `contains_val(xs: buf, target: int) -> bool`\n\n"
                "- Given `len(xs) <= 64`\n"
                "- Returns `result == exists(i, 0, len(xs), load(xs, i) == target)`\n\n"
                "### `swap_first_two(xs: buf) -> unit`\n\n"
                "- Given `len(xs) >= 2`\n"
                "- Returns `len(xs) == old(len(xs)) and permutation(xs, old(xs))`\n\n"
                "### `has_pos_via_count(xs: buf) -> bool`\n\n"
                "- Given `len(xs) == 1`\n"
                "- When `load(xs, 0) > 0`, returns `result and count(i, 0, len(xs), load(xs, i) > 0) > 0`\n"
                "- When `load(xs, 0) <= 0`, returns `not result`\n",
                encoding="utf-8",
            )
            (ws / ".trn" / "prims_exist.trn").write_text(
                "(module prims_exist\n"
                "  (fn contains_val (params (ref xs buf) (val target i64)) (eff) (ret bool) (body\n"
                "    (let n (len xs))\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i n) (forall k 0 i (ne (load xs k) target))))\n"
                "      (decreases (sub n i)) (lt i n)\n"
                "      (if (eq (load xs i) target) (then (ret true)))\n"
                "      (set i (add i 1)))\n"
                "    (ret false)))\n"
                "  (fn swap_first_two (params (mut xs buf)) (eff) (ret unit) (body\n"
                "    (let a (load xs 0))\n"
                "    (let b (load xs 1))\n"
                "    (store xs 0 b)\n"
                "    (store xs 1 a)\n"
                "    (ret unit)))\n"
                "  (fn has_pos_via_count (params (ref xs buf)) (eff) (ret bool) (body\n"
                "    (ret (gt (load xs 0) 0)))))\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "verify", str(prim_spec2), "--no-cache"], cwd=ws)

            # 7. Hardened sort_i64 rejects a zero-fill implementation!
            sort_ws = ws / "sort_check"
            shutil.copytree(self.repo_root / "plates" / "std" / "core", sort_ws / "plates" / "std" / "core")
            shutil.copy2(
                self.repo_root / "plates" / "std" / "_plate.trn.v.md",
                sort_ws / "plates" / "std" / "_plate.trn.v.md",
            )
            run_cmd([self.terrane, "verify", "plates/std/core/sort.trn.v.md", "--no-cache"], cwd=sort_ws)
            sort_trn = sort_ws / "plates" / "std" / "core" / ".trn" / "sort.trn"
            orig_sort = sort_trn.read_text(encoding="utf-8")
            m_sort = re.search(r"\(fn\s+sort_i64\b", orig_sort)
            assert m_sort is not None
            b0 = orig_sort.index("(body", m_sort.start())
            d = 0
            b1 = b0
            for idx in range(b0, len(orig_sort)):
                if orig_sort[idx] == "(":
                    d += 1
                elif orig_sort[idx] == ")":
                    d -= 1
                    if d == 0:
                        b1 = idx + 1
                        break
            zero_fill = (
                "(body (let n (len xs)) (let_mut i 0) "
                "(while (inv (and (ge i 0) (le i n) (forall k 0 i (eq (load xs k) 0)))) "
                "(decreases (sub n i)) (lt i n) (store xs i 0) (set i (add i 1))) (ret unit))"
            )
            sort_trn.write_text(orig_sort[:b0] + zero_fill + orig_sort[b1:], encoding="utf-8")
            r_zsort = run_cmd(
                [self.terrane, "verify", "plates/std/core/sort.trn.v.md", "--no-cache"],
                cwd=sort_ws,
                expect_ok=False,
            )
            assert r_zsort.returncode != 0, "zero-fill sort_i64 MUST fail permutation + concrete scenario!"

            # 8. Hardened ed25519_verify and ext/tls/verify pass with zero baseline
            run_cmd([self.terrane, "verify", "plates/std/crypto/ed25519.trn.v.md"], cwd=self.repo_root)
            run_cmd([self.terrane, "verify", "plates/std/crypto/rsa.trn.v.md"], cwd=self.repo_root)
            run_cmd([self.terrane, "verify", "plates/ext/tls/verify.trn.v.md"], cwd=self.repo_root)

            # 9. Verify upstream VerifiedMark must-reject Wasm corpus if checked out beside repo
            for vm_dir in (self.repo_root / "_verifiedmark", self.repo_root.parent / "verifiedmark"):
                wasm_inv = vm_dir / "conformance" / "profile-invalid" / "wasm"
                if wasm_inv.is_dir():
                    fixtures = sorted(wasm_inv.glob("*.wasm.v.md"))
                    assert len(fixtures) >= 6, f"expected >= 6 upstream wasm invalid fixtures, got {len(fixtures)}"
                    fx_ws = ws / "upstream_wasm_invalid"
                    (fx_ws / ".trn").mkdir(parents=True, exist_ok=True)
                    for fx in fixtures:
                        stem = fx.name[: -len(".wasm.v.md")]
                        src_trn = wasm_inv / f"{stem}.trn"
                        dst_spec = fx_ws / f"{stem}.trn.v.md"
                        dst_trn = fx_ws / ".trn" / f"{stem}.trn"
                        shutil.copy2(fx, dst_spec)
                        shutil.copy2(src_trn, dst_trn)
                        r_fx = run_cmd([self.terrane, "verify", str(dst_spec), "--no-cache"], cwd=fx_ws, expect_ok=False)
                        assert r_fx.returncode != 0, f"upstream must-reject wasm fixture passed: {fx}"
                    break

    def test_phase5a_regalloc_wide_memops_and_br_table_jt(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_p5a_") as td:
            ws = Path(td)
            # 1. Pre-loop let_mut register pinning + wide 16-byte alloc_zero & memmove-safe copy_bytes
            mem_trn = ws / "mem_regalloc.trn"
            mem_trn.write_text(
                "(module mem_regalloc\n"
                "  (fn sum_preloop (params (val n i64)) (eff) (req (and (ge n 0) (le n 10000))) (ret i64) (body\n"
                "    (let_mut i 0)\n"
                "    (let_mut acc 0)\n"
                "    (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "      (set acc (add acc (add (mul i 3) 1)))\n"
                "      (set i (add i 1)))\n"
                "    (ret acc)))\n"
                "  (fn fill_pattern (params (mut b bytes) (val n i64)) (eff) (req (and (ge n 0) (le n (len b)))) (ret unit) (body\n"
                "    (let_mut i 0)\n"
                "    (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "      (store_u8 b i (add (rem (mul i 37) 200) 11))\n"
                "      (set i (add i 1)))\n"
                "    (ret unit)))\n"
                "  (fn check_nonoverlap (params (val sz i64)) (eff alloc) (req (and (ge sz 0) (le sz 1024))) (ret i64) (body\n"
                "    (let src (alloc_bytes (add sz 16)))\n"
                "    (do (call fill_pattern src (add sz 16)))\n"
                "    (let dst (alloc_bytes (add sz 16)))\n"
                "    ; Verify alloc_zero zeroed every byte\n"
                "    (let_mut z 0)\n"
                "    (while (inv (and (ge z 0) (le z (add sz 16)))) (decreases (sub (add sz 16) z)) (lt z (add sz 16))\n"
                "      (if (ne (load_u8 dst z) 0) (then (ret 1)))\n"
                "      (set z (add z 1)))\n"
                "    ; Place 0xEE sentinels around target slice [5 .. 5+sz)\n"
                "    (store_u8 dst 4 238)\n"
                "    (store_u8 dst (add 5 sz) 238)\n"
                "    (copy_bytes dst 5 src 3 sz)\n"
                "    (if (ne (load_u8 dst 4) 238) (then (ret 2)))\n"
                "    (if (ne (load_u8 dst (add 5 sz)) 238) (then (ret 3)))\n"
                "    (let_mut k 0)\n"
                "    (while (inv (and (ge k 0) (le k sz))) (decreases (sub sz k)) (lt k sz)\n"
                "      (if (ne (load_u8 dst (add 5 k)) (load_u8 src (add 3 k))) (then (ret 4)))\n"
                "      (set k (add k 1)))\n"
                "    (ret 0)))\n"
                "  (fn check_overlap (params (val sz i64) (val shift i64) (val dir i64)) (eff alloc) (req (and (ge sz 0) (le sz 1024) (ge shift 0) (le shift 64))) (ret i64) (body\n"
                "    (let total (add (add sz shift) 32))\n"
                "    (let orig (alloc_bytes total))\n"
                "    (do (call fill_pattern orig total))\n"
                "    (let work (alloc_bytes total))\n"
                "    (copy_bytes work 0 orig 0 total)\n"
                "    (let soff (select (eq dir 0) (add 8 shift) 8))\n"
                "    (let doff (select (eq dir 0) 8 (add 8 shift)))\n"
                "    (copy_bytes work doff work soff sz)\n"
                "    ; Verify bytes before doff untouched\n"
                "    (let_mut k 0)\n"
                "    (while (inv (and (ge k 0) (le k doff))) (decreases (sub doff k)) (lt k doff)\n"
                "      (if (ne (load_u8 work k) (load_u8 orig k)) (then (ret 10)))\n"
                "      (set k (add k 1)))\n"
                "    ; Verify copied region matches orig[soff..soff+sz)\n"
                "    (set k 0)\n"
                "    (while (inv (and (ge k 0) (le k sz))) (decreases (sub sz k)) (lt k sz)\n"
                "      (if (ne (load_u8 work (add doff k)) (load_u8 orig (add soff k))) (then (ret 11)))\n"
                "      (set k (add k 1)))\n"
                "    ; Verify bytes after doff+sz untouched\n"
                "    (set k (add doff sz))\n"
                "    (while (inv (and (ge k (add doff sz)) (le k total))) (decreases (sub total k)) (lt k total)\n"
                "      (if (ne (load_u8 work k) (load_u8 orig k)) (then (ret 12)))\n"
                "      (set k (add k 1)))\n"
                "    (ret 0)))\n"
                "  (fn main (params (ref args bytes)) (eff alloc io) (ret i64) (body\n"
                "    (if (ne (call sum_preloop 1000) 1499500) (then (ret 99)))\n"
                "    (let sizes (alloc 24))\n"
                "    (store sizes 0 0) (store sizes 1 1) (store sizes 2 2) (store sizes 3 7)\n"
                "    (store sizes 4 8) (store sizes 5 9) (store sizes 6 15) (store sizes 7 16)\n"
                "    (store sizes 8 17) (store sizes 9 23) (store sizes 10 24) (store sizes 11 25)\n"
                "    (store sizes 12 31) (store sizes 13 32) (store sizes 14 33) (store sizes 15 47)\n"
                "    (store sizes 16 48) (store sizes 17 49) (store sizes 18 63) (store sizes 19 64)\n"
                "    (store sizes 20 65) (store sizes 21 100) (store sizes 22 128) (store sizes 23 257)\n"
                "    (let shifts (alloc 9))\n"
                "    (store shifts 0 0) (store shifts 1 1) (store shifts 2 3) (store shifts 3 7)\n"
                "    (store shifts 4 8) (store shifts 5 9) (store shifts 6 15) (store shifts 7 16) (store shifts 8 17)\n"
                "    (let_mut si 0)\n"
                "    (while (inv (and (ge si 0) (le si 24))) (decreases (sub 24 si)) (lt si 24)\n"
                "      (let sz (load sizes si))\n"
                "      (if (and (ge sz 0) (le sz 1024)) (then\n"
                "        (let r0 (call check_nonoverlap sz))\n"
                "        (if (ne r0 0) (then (ret r0)))\n"
                "        (let_mut di 0)\n"
                "        (while (inv (and (ge di 0) (le di 9))) (decreases (sub 9 di)) (lt di 9)\n"
                "          (let sh (load shifts di))\n"
                "          (if (and (ge sh 0) (le sh 64)) (then\n"
                "            (let rf (call check_overlap sz sh 0))\n"
                "            (if (ne rf 0) (then (ret (add 20 rf))))\n"
                "            (let rb (call check_overlap sz sh 1))\n"
                "            (if (ne rb 0) (then (ret (add 40 rb))))))\n"
                "          (set di (add di 1)))))\n"
                "      (set si (add si 1)))\n"
                "    (do (host io.write_bytes \"MEMOPS_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            mem_bin = ws / exe("mem_regalloc")
            run_cmd([self.terrane, "emit", str(mem_trn), "--native", "--no-cache", "-o", str(mem_bin)], cwd=ws)
            mres = run_cmd([str(mem_bin)], cwd=ws)
            assert mres.stdout == b"MEMOPS_OK", f"unexpected memops output: {mres.stdout!r}"

            # Verify pre-loop regalloc pinned `i`, `acc`, and `n` in callee-saved registers on linux-x86_64:
            # mov [rbp-8], rbx (48 89 5d f8); mov [rbp-16], r12 (4c 89 65 f0); mov [rbp-24], r13 (4c 89 6d e8)
            lin64_bin = ws / "mem_lin64"
            run_cmd([self.terrane, "emit", str(mem_trn), "--target", "linux-x86_64", "--no-cache", "-o", str(lin64_bin)], cwd=ws)
            lin64_raw = lin64_bin.read_bytes()
            assert b"\x48\x89\x5d\xf8\x4c\x89\x65\xf0\x4c\x89\x6d\xe8" in lin64_raw, (
                "expected pre-loop regalloc to pin 3 callee-saved regs (rbx, r12, r13)"
            )

            # Cross-compile mem_regalloc across all 4 targets
            for tgt, name in [
                ("linux-arm64", "mem_arm64"),
                ("macos-arm64", "mem_mac64"),
                ("windows-x86_64", "mem_win64.exe"),
            ]:
                run_cmd([self.terrane, "emit", str(mem_trn), "--target", tgt, "--no-cache", "-o", str(ws / name)], cwd=ws)

            # 2. Wasm AOT O(1) PC-relative br_table jump table (cnt=20 >= 8, duplicate labels, default & negative wrap)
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

            def sec(sid: int, payload: bytes) -> bytes:
                return bytes([sid]) + uleb(len(payload)) + payload

            # Function `dispatch(i32) -> i32` with 6 nested blocks + br_table of 20 entries + default:
            # Target labels map 0..19 -> {0,1,2,3,4} with intentional duplicates, default -> 5 (returns 999).
            tbl = [0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 4, 3, 2, 1, 0, 2, 2, 1, 4, 0]
            default_lbl = 5
            body = bytearray()
            body.append(0)  # 0 locals
            for _ in range(6):
                body.extend(b"\x02\x40")  # block (void)
            body.extend(b"\x20\x00")  # local.get 0
            body.append(0x0E)  # br_table
            body.extend(uleb(len(tbl)))
            for lbl in tbl:
                body.extend(uleb(lbl))
            body.extend(uleb(default_lbl))
            # End block 0 -> return 100
            body.extend(b"\x0b\x41" + sleb(100) + b"\x0f")
            # End block 1 -> return 200
            body.extend(b"\x0b\x41" + sleb(200) + b"\x0f")
            # End block 2 -> return 300
            body.extend(b"\x0b\x41" + sleb(300) + b"\x0f")
            # End block 3 -> return 400
            body.extend(b"\x0b\x41" + sleb(400) + b"\x0f")
            # End block 4 -> return 500
            body.extend(b"\x0b\x41" + sleb(500) + b"\x0f")
            # End block 5 (default) -> return 999
            body.extend(b"\x0b\x41" + sleb(999) + b"\x0f")
            body.append(0x0B)  # end func

            type_sec = sec(1, b"\x01\x60\x01\x7f\x01\x7f")
            func_sec = sec(3, b"\x01\x00")
            exp_name = b"dispatch"
            exp_sec = sec(7, b"\x01" + uleb(len(exp_name)) + exp_name + b"\x00\x00")
            code_sec = sec(10, b"\x01" + uleb(len(body)) + bytes(body))
            jt_wasm = b"\x00asm\x01\x00\x00\x00" + type_sec + func_sec + exp_sec + code_sec
            jt_wasm_path = ws / "jt.wasm"
            jt_wasm_path.write_bytes(jt_wasm)

            # Build jt.wasm directly through streaming Wasm AOT (x64_stream / a64_stream)
            jt_bin = ws / exe("jt_aot")
            run_cmd([self.terrane, "build", str(jt_wasm_path), "--native", "--no-cache", "-o", str(jt_bin)], cwd=ws)

            def expected_dispatch(x: int) -> int:
                if x < 0 or x >= len(tbl):
                    return 999
                return (tbl[x] + 1) * 100

            for x in list(range(-2, 24)) + [100000]:
                ares = run_cmd([str(jt_bin), "--__aot_fn", "dispatch", "--__aot_args", str(x)], cwd=ws)
                got_aot = ares.stdout.decode("utf-8").strip()
                want = str(expected_dispatch(x))
                assert got_aot == want, f"br_table jump-table mismatch for x={x}: got {got_aot!r}, want {want!r}"

            # Also verify streaming AOT matches Wasm interpreter on boundary/negative/duplicate cases
            for x in (-1, 0, 4, 14, 19, 20):
                ires = run_cmd([self.terrane, "run", str(jt_wasm_path), "--fn", "dispatch", "--args", str(x)], cwd=ws)
                got_interp = ires.stdout.decode("utf-8").strip()
                want = str(expected_dispatch(x))
                assert got_interp == want, f"wasm interp mismatch for x={x}: got {got_interp!r}, want {want!r}"

            # Cross-compile jt.wasm streaming AOT across all 4 native targets (exercising both x64_stream & a64_stream)
            for tgt, name in [
                ("linux-x86_64", "jt_lin64"),
                ("linux-arm64", "jt_arm64"),
                ("macos-arm64", "jt_mac64"),
                ("windows-x86_64", "jt_win64.exe"),
            ]:
                run_cmd(
                    [self.terrane, "build", str(jt_wasm_path), "--target", tgt, "--no-cache", "-o", str(ws / name)],
                    cwd=ws,
                )

    def test_phase5b_ir_opt_native_and_expanded_regalloc(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_p5b_") as td:
            ws = Path(td)
            # 1. Native ir_opt verification: strength reduction (mul x 16 -> shl x 4), constant switch folding,
            # non-escaping local struct SRA (zero heap alloc), multi-form `do`, N-ary `or`, and f64 literals.
            opt_trn = ws / "opt_native.trn"
            opt_trn.write_text(
                "(module opt_native\n"
                "  (const MODE i64 2)\n"
                "  (struct Pair (field a i64) (field b i64))\n"
                "  (fn mul16 (params (val x i64)) (eff) (req (and (ge x 0) (le x 10000))) (ret i64) (body\n"
                "    (ret (mul x 16))))\n"
                "  (fn sra_sum (params (val x i64) (val y i64)) (eff alloc) (req (and (ge x 0) (le x 10000) (ge y 0) (le y 10000))) (ret i64) (body\n"
                "    (let p (new Pair x y))\n"
                "    (set_field p a (add (get p a) 7))\n"
                "    (ret (add (get p a) (get p b)))))\n"
                "  (fn is_hit (params (val b i64)) (eff) (ret bool) (body\n"
                "    (ret (or (eq b 10) (eq b 20) (eq b 30) (eq b 40)))))\n"
                "  (fn many_regs_loop (params (val n i64)) (eff) (req (and (ge n 1) (le n 2000))) (ret i64) (body\n"
                "    (let_mut i 0)\n"
                "    (let_mut v0 1) (let_mut v1 2) (let_mut v2 3) (let_mut v3 4)\n"
                "    (let_mut v4 5) (let_mut v5 6) (let_mut v6 7) (let_mut v7 8)\n"
                "    (let_mut v8 9) (let_mut v9 10) (let_mut v10 11) (let_mut v11 12)\n"
                "    (let_mut v12 13) (let_mut v13 14)\n"
                "    (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)\n"
                "      (set v0 (add v0 1)) (set v1 (add v1 2)) (set v2 (add v2 3)) (set v3 (add v3 4))\n"
                "      (set v4 (add v4 5)) (set v5 (add v5 6)) (set v6 (add v6 7)) (set v7 (add v7 8))\n"
                "      (set v8 (add v8 9)) (set v9 (add v9 10)) (set v10 (add v10 11)) (set v11 (add v11 12))\n"
                "      (set v12 (add v12 13)) (set v13 (add v13 14))\n"
                "      (set i (add i 1)))\n"
                "    (ret (add (add (add v0 v1) (add v2 v3)) (add (add (add v4 v5) (add v6 v7)) (add (add (add v8 v9) (add v10 v11)) (add v12 v13)))))))\n"
                "  (fn main (params (ref args bytes)) (eff alloc io) (ret i64) (body\n"
                "    (do (host io.write_bytes \"A\") (host io.write_bytes \"B\"))\n"
                "    (if (ne (call mul16 9) 144) (then (ret 1)))\n"
                "    (if (ne (call sra_sum 10 25) 42) (then (ret 2)))\n"
                "    (if (or (not (call is_hit 30)) (not (call is_hit 40)) (call is_hit 99)) (then (ret 3)))\n"
                "    (if (not (feq (fadd 1.5 2.25) 3.75)) (then (ret 4)))\n"
                "    (let_mut sw 0)\n"
                "    (switch (add MODE 1) (case 1 (set sw 11)) (case 3 (set sw 33)) (default (set sw 99)))\n"
                "    (if (ne sw 33) (then (ret 5)))\n"
                "    ; sum_{k=1..14} (k + 100*k) = 105 * 101 = 10605\n"
                "    (if (ne (call many_regs_loop 100) 10605) (then (ret 6)))\n"
                "    (do (host io.write_bytes \"_P5B_OK\"))\n"
                "    (ret 0))))\n",
                encoding="utf-8",
            )
            opt_bin = ws / exe("opt_native")
            run_cmd([self.terrane, "emit", str(opt_trn), "--native", "--no-cache", "-o", str(opt_bin)], cwd=ws)
            ores = run_cmd([str(opt_bin)], cwd=ws)
            assert ores.stdout == b"AB_P5B_OK", f"unexpected opt_native stdout: {ores.stdout!r}"

            # Verify expanded 9-GPR leaf regalloc on linux-x86_64 uses caller-saved GPRs (`r8` = 49 83 c0, `rdi` = 48 83 c7)
            lin64 = ws / "opt_lin64"
            run_cmd([self.terrane, "emit", str(opt_trn), "--target", "linux-x86_64", "--no-cache", "-o", str(lin64)], cwd=ws)
            raw64 = lin64.read_bytes()
            assert b"\x49\x83\xc0" in raw64 and b"\x48\x83\xc7" in raw64, (
                "expected 9-GPR x86-64 leaf regalloc to emit direct `addq $imm, %r8` and `addq $imm, %rdi`"
            )

            # Verify expanded 13-GPR ARM64 regalloc saves x25 (`stur x25, [x29, #-56]` = b9 83 1c f8)
            # and emits direct `add x15, x15, #imm` in leaf loops (`0x910001ef` + imm<<10)
            arm64 = ws / "opt_arm64"
            run_cmd([self.terrane, "emit", str(opt_trn), "--target", "linux-arm64", "--no-cache", "-o", str(arm64)], cwd=ws)
            raw_a64 = arm64.read_bytes()
            assert b"\xb9\x83\x1c\xf8" in raw_a64, "expected ARM64 regalloc to pin x25 (7th callee-saved GPR)"
            # Check for `add x15, x15, #k` (0x910001ef | (k<<10)) for any k in 1..14
            has_x15_inc = any(
                (0x910001EF | (k << 10)).to_bytes(4, "little") in raw_a64 for k in range(1, 15)
            )
            assert has_x15_inc, "expected 13-GPR ARM64 leaf regalloc to emit direct `add x15, x15, #imm`"

            # Also cross-compile to macos-arm64 and windows-x86_64
            for tgt, name in [("macos-arm64", "opt_mac64"), ("windows-x86_64", "opt_win64.exe")]:
                run_cmd([self.terrane, "emit", str(opt_trn), "--target", tgt, "--no-cache", "-o", str(ws / name)], cwd=ws)

    def test_tcb_ir_opt_differential_and_wasm_treeshaking(self) -> None:
        """Suite #75: raw-vs-ir_opt-vs-native differential parity (>520 fns, SRA, multi-do, N-ary bool, f64, closures),
        wasm_emit dead-function tree-shaking & internal :: export/req-wrapper suppression, and native table-overflow fail-closed."""

        def parse_wasm_sections(data: bytes) -> dict[int, bytes]:
            assert data[:4] == b"\x00asm", "invalid wasm magic"
            pos = 8
            out: dict[int, bytes] = {}
            while pos < len(data):
                sid = data[pos]
                pos += 1
                sz = 0
                shift = 0
                while True:
                    b = data[pos]
                    pos += 1
                    sz |= (b & 0x7F) << shift
                    shift += 7
                    if not (b & 0x80):
                        break
                out[sid] = data[pos : pos + sz]
                pos += sz
            return out

        def read_uleb(buf: bytes, pos: int) -> tuple[int, int]:
            val = 0
            shift = 0
            while True:
                b = buf[pos]
                pos += 1
                val |= (b & 0x7F) << shift
                shift += 7
                if not (b & 0x80):
                    return val, pos

        with tempfile.TemporaryDirectory(prefix="terrane_tcb_diff_") as tmp:
            ws = Path(tmp)

            # 1. Differential test: >520 fns (past ir_opt MAX_FNS=512), multi-form do, N-ary and/or,
            #    f64 literals, non-escaping SRA struct + escaping struct, 2-level leaf inline, switch, payload match, closure.
            filler_fns = "\n".join(
                f"  (fn filler_{i} (params (val x i64)) (eff) (ret i64) (body (ret (add x {i}))))"
                for i in range(525)
            )
            (ws / ".trn").mkdir()
            diff_trn = ws / ".trn" / "diff_mod.trn"
            diff_body = (
                "(module tcb/diff_mod\n"
                "  (struct Pt (field x i64) (field y i64))\n"
                "  (enum Res (variant Ok i64) (variant Err i64))\n"
                "  (fn_type Unary (params i64) (ret i64))\n"
                "  (fn leaf1 (params (val a i64) (val b i64)) (eff) (ret i64) (body (let s (add a b)) (ret (mul s 3))))\n"
                "  (fn leaf2 (params (val k i64)) (eff) (ret i64) (body (ret (add (call leaf1 k 4) 7))))\n"
                "  (fn use_pt (params (ref p Pt)) (eff) (ret i64) (body (ret (add (get p x) (mul (get p y) 10)))))\n"
                "  (fn add_bias (params (val env i64) (val x i64)) (eff) (ret i64) (body (ret (add env x))))\n"
                "  (fn poke (params (mut b buf) (val idx i64) (val v i64)) (eff) (req (and (ge idx 0) (lt idx (len b)))) (ret i64) (body (store b idx v) (ret v)))\n"
                f"{filler_fns}\n"
                "  (fn eval_all (params (val n i64)) (eff alloc) (req (and (ge n 0) (le n 1000))) (ret i64) (body\n"
                "    ; Multi-form do with side effects\n"
                "    (let b (alloc 4))\n"
                "    (do (call poke b 0 10) (call poke b 1 20) (call poke b 2 (add (load b 0) (load b 1))))\n"
                "    ; N-ary and/or past 2 operands\n"
                "    (let ok_and (and (gt n 0) (lt n 100) (eq (rem n 2) 1) (ne n 9)))\n"
                "    (let ok_or (or (eq n 1) (eq n 2) (eq n 3) (eq n 7)))\n"
                "    (let bscore (add (select ok_and 100 0) (select ok_or 50 0)))\n"
                "    ; f64 literal arithmetic (must not be misparsed as int by ir_opt)\n"
                "    (let fv (fadd (fmul 1.5 (i64_to_f64 n)) 3.75))\n"
                "    (let fi (f64_to_i64 (fmul fv 4.0)))\n"
                "    ; Non-escaping SRA struct + escaping struct\n"
                "    (let sra_p (new Pt n (add n 2)))\n"
                "    (set_field sra_p x (add (get sra_p x) 5))\n"
                "    (let sra_v (add (get sra_p x) (get sra_p y)))\n"
                "    (let esc_p (new Pt 3 4))\n"
                "    (let esc_v (call use_pt esc_p))\n"
                "    ; 2-level leaf inline + past-MAX_FNS call + switch + payload enum match + closure\n"
                "    (let l2 (call leaf2 n))\n"
                "    (let f_lo (call filler_5 n))\n"
                "    (let f_hi (call filler_524 n))\n"
                "    (let_mut sw 0)\n"
                "    (switch n (case 7 (set sw 77)) (default (set sw 11)))\n"
                "    (let ev (make Res Ok (add n 30)))\n"
                "    (let_mut mv 0)\n"
                "    (match ev (case (Ok v) (set mv (mul v 2))) (case (Err e) (set mv e)))\n"
                "    (let cl (closure Unary add_bias 19))\n"
                "    (let cv (call_fn cl n))\n"
                "    (ret (add (load b 2) (add bscore (add fi (add sra_v (add esc_v (add l2 (add f_lo (add f_hi (add sw (add mv cv)))))))))))))\n"
            )
            diff_trn.write_text(diff_body + ")\n", encoding="utf-8")
            diff_nat_trn = ws / "diff_nat.trn"
            diff_nat_trn.write_text(
                diff_body
                + "  (fn main (params) (eff alloc io) (ret i64) (body\n"
                + "    (let r (call eval_all 7))\n"
                + "    (do (host io.write_i64 r) (host io.write_bytes \"\\n\"))\n"
                + "    (ret 0))))\n",
                encoding="utf-8",
            )
            expected = 30 + 150 + 57 + 21 + 43 + 40 + 12 + 531 + 77 + 74 + 26
            diff_spec = ws / "diff_mod.trn.v.md"
            diff_spec.write_text(
                "# tcb/diff_mod\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Wasm size: <= 128 KB\n\n"
                f"## Behavior\n\n### `eval_all(n: int) -> int`\n\n- Given `0 <= n <= 1000`\n\n| n | returns |\n| --- | --- |\n| 7 | {expected} |\n",
                encoding="utf-8",
            )

            # (a) Verify via Wasm scenario (exercises ir_opt -> wasm_emit -> Wasm execution!)
            run_cmd([self.terrane, "verify", str(diff_spec)], cwd=ws)
            # (b) Direct unoptimized Wasm emit + run (`terrane emit` skips ir_opt -> runs raw Wasm!)
            raw_wasm = ws / "raw.wasm"
            run_cmd([self.terrane, "emit", str(diff_trn), "--out", str(raw_wasm)], cwd=ws)
            raw_run = run_cmd([self.terrane, "run", str(raw_wasm), "--fn", "eval_all", "--args", "7"], cwd=ws)
            assert str(expected) in raw_run.stdout.decode("utf-8"), f"raw wasm mismatch: {raw_run.stdout!r}"
            # (c) Native emit (exercises ir_opt -> native codegen -> native execution!)
            nat_bin = ws / exe("diff_nat")
            run_cmd([self.terrane, "emit", str(diff_nat_trn), "--native", "--no-cache", "-o", str(nat_bin)], cwd=ws)
            nat_run = run_cmd([str(nat_bin)], cwd=ws)
            assert nat_run.stdout.decode("utf-8").strip() == str(expected), f"native mismatch: {nat_run.stdout!r}"

            # 2. wasm_emit dead-function tree-shaking & internal `::` export/req-wrapper suppression
            ts_trn = ws / "treeshake.trn"
            ts_trn.write_text(
                "(module tcb/treeshake\n"
                "  (fn_type Cb (params i64) (ret i64))\n"
                "  (fn dep/m::live_helper (params (val x i64)) (eff) (req (ge x 0)) (ret i64) (body (ret (add x 41))))\n"
                "  (fn dep/m::cb_live (params (val x i64)) (eff) (ret i64) (body (ret (mul x 3))))\n"
                "  (fn dep/m::dead_cb (params (val x i64)) (eff) (ret i64) (body (ret (add x 999))))\n"
                "  (fn dep/m::dead_heavy (params (val x i64)) (eff alloc net) (req (ge x 0)) (ret i64) (body\n"
                "    (let s \"DEAD_STR_NEVER_IN_WASM\")\n"
                "    (let _c (host net.tcp_connect \"127.0.0.1\" 80))\n"
                "    (let f (fn_ref Cb dep/m::dead_cb))\n"
                "    (ret (add (len s) (call_fn f x)))))\n"
                "  (fn root_entry (params (val x i64)) (eff) (req (ge x 0)) (ret i64) (body (ret (call dep/m::live_helper x))))\n"
                "  (fn root_indirect (params (val x i64)) (eff) (ret i64) (body\n"
                "    (let f (fn_ref Cb dep/m::cb_live))\n"
                "    (ret (call_fn f x)))))\n",
                encoding="utf-8",
            )
            ts_wasm = ws / "treeshake.wasm"
            run_cmd([self.terrane, "emit", str(ts_trn), "--out", str(ts_wasm)], cwd=ws)
            wbytes = ts_wasm.read_bytes()
            assert b"DEAD_STR_NEVER_IN_WASM" not in wbytes, "dead :: function string leaked into Wasm Data section"
            secs = parse_wasm_sections(wbytes)
            assert 2 not in secs, f"dead :: function host import leaked into Wasm Import section ({secs.get(2)!r})"
            # Function section: 4 live fns + 1 root req wrapper (`root_entry`) + 1 live closure thunk (`cb_live`) = 6
            fn_cnt, _ = read_uleb(secs[3], 0)
            assert fn_cnt == 6, f"expected 6 Wasm functions after tree-shaking & :: req-wrapper pruning, got {fn_cnt}"
            # Export section: ONLY root exports (`root_entry`, `root_indirect`, `__indirect_function_table`), ZERO `::` exports
            exp_sec = secs[7]
            exp_cnt, epos = read_uleb(exp_sec, 0)
            exp_names: list[str] = []
            for _ in range(exp_cnt):
                nlen, epos = read_uleb(exp_sec, epos)
                exp_names.append(exp_sec[epos : epos + nlen].decode("utf-8"))
                epos += nlen + 1
                _, epos = read_uleb(exp_sec, epos)
            assert not any("::" in nm for nm in exp_names), f"internal :: exports leaked: {exp_names}"
            assert "root_entry" in exp_names and "root_indirect" in exp_names, f"missing root exports: {exp_names}"
            # Execute root exports in Wasm (including root req guard check)
            r1 = run_cmd([self.terrane, "run", str(ts_wasm), "--fn", "root_entry", "--args", "1"], cwd=ws)
            assert "42" in r1.stdout.decode("utf-8"), f"unexpected root_entry(1) output: {r1.stdout!r}"
            r2 = run_cmd([self.terrane, "run", str(ts_wasm), "--fn", "root_indirect", "--args", "14"], cwd=ws)
            assert "42" in r2.stdout.decode("utf-8"), f"unexpected root_indirect(14) output: {r2.stdout!r}"
            r_bad = run_cmd([self.terrane, "run", str(ts_wasm), "--fn", "root_entry", "--args", "-1"], cwd=ws, expect_ok=False)
            assert r_bad.returncode != 0, "expected root_entry(-1) runtime req guard trap"

            # 3. Native table overflow (> MAX_CONSTS=2048) must fail closed, never silently drop constants
            ovf_consts = "\n".join(f"  (const C{i} i64 {i})" for i in range(2055))
            ovf_trn = ws / "const_ovf.trn"
            ovf_trn.write_text(
                f"(module tcb/const_ovf\n{ovf_consts}\n  (fn main (params) (eff) (ret i64) (body (ret C2050))))\n",
                encoding="utf-8",
            )
            ovf_res = run_cmd(
                [self.terrane, "emit", str(ovf_trn), "--native", "--no-verify", "--no-cache", "-o", str(ws / exe("ovf_bin"))],
                cwd=ws,
                expect_ok=False,
            )
            assert ovf_res.returncode != 0, "expected native emit to fail closed on > MAX_CONSTS overflow"
            ovf_msg = (ovf_res.stderr.decode("utf-8", errors="replace") + ovf_res.stdout.decode("utf-8", errors="replace")).lower()
            assert ("table full" in ovf_msg) or ("code=32" in ovf_msg) or ("capacity exceeded" in ovf_msg), (
                f"expected explicit table-overflow error, got {ovf_msg!r}"
            )

    def test_phase5c_uring_pbuf_multishot_templates_and_fair_accept(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_p5c_") as td:
            ws = Path(td)
            tfb_bin = ws / exe("tfb_bench")
            run_cmd([self.terrane, "build", "examples/tfb_bench", "--native", "-o", str(tfb_bin)], cwd=self.repo_root)
            # Cross-compile check for updated ARM64 Linux io_uring & macOS ARM64 shared-listener stubs
            run_cmd(
                [self.terrane, "build", "examples/tfb_bench", "--native", "--target", "linux-arm64", "--no-verify", "-o", str(ws / "tfb_a64_linux")],
                cwd=self.repo_root,
            )
            run_cmd(
                [self.terrane, "build", "examples/tfb_bench", "--native", "--target", "macos-arm64", "--no-verify", "-o", str(ws / "tfb_a64_macos")],
                cwd=self.repo_root,
            )
            assert (ws / "tfb_a64_linux").stat().st_size > 4096
            assert (ws / "tfb_a64_macos").stat().st_size > 4096

            def _read_exact_responses(sock: socket.socket, count: int) -> list[bytes]:
                buf = b""
                out: list[bytes] = []
                while len(out) < count:
                    sep = buf.find(b"\r\n\r\n")
                    while sep < 0:
                        ch = sock.recv(16384)
                        if not ch:
                            raise AssertionError(f"EOF waiting for header ({len(out)}/{count} got), tail={buf!r}")
                        buf += ch
                        sep = buf.find(b"\r\n\r\n")
                    head = buf[:sep]
                    m_cl = re.search(rb"(?i)\r\nContent-Length:\s*(\d+)", head)
                    assert m_cl, f"missing Content-Length in {head!r}"
                    clen = int(m_cl.group(1))
                    need = sep + 4 + clen
                    while len(buf) < need:
                        ch = sock.recv(16384)
                        if not ch:
                            raise AssertionError(f"EOF waiting for body ({len(buf)}/{need})")
                        buf += ch
                    out.append(buf[:need])
                    buf = buf[need:]
                return out

            def _exercise_server(extra_args: list[str], expect_uring: bool) -> None:
                srv = subprocess.Popen(
                    [str(tfb_bin), "--host", "127.0.0.1", "--port", "0", "--threads", "2", "--max-conns", "128"] + extra_args,
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                try:
                    assert srv.stdout is not None
                    banner = srv.stdout.readline().decode("utf-8", errors="replace").strip()
                    m = re.search(r"http://127\.0\.0\.1:(\d+)", banner)
                    assert m, f"missing port in tfb_bench banner: {banner!r}"
                    port = int(m.group(1))
                    if expect_uring and "io=io_uring" not in banner:
                        return  # kernel/seccomp sandbox fell back to epoll cleanly

                    # 1. Verify templated responses across /plaintext, /json, /fortunes, /db, /queries
                    with socket.create_connection(("127.0.0.1", port), timeout=5.0) as s:
                        s.settimeout(5.0)
                        pipe_req = (
                            b"GET /plaintext HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
                            b"GET /json HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
                            b"GET /fortunes HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
                            b"GET /queries?queries=3 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
                        )
                        s.sendall(pipe_req)
                        resps = _read_exact_responses(s, 4)
                        assert resps[0].startswith(b"HTTP/1.1 200 OK\r\n") and resps[0].endswith(b"\r\n\r\nHello, World!")
                        assert b"\r\nServer: Terrane\r\nDate: " in resps[0] and b" GMT\r\n" in resps[0]
                        assert resps[1].endswith(b'\r\n\r\n{"message":"Hello, World!"}')
                        assert b"<!DOCTYPE html>" in resps[2] and b"Additional fortune added at request time." in resps[2]
                        assert b'"randomNumber":' in resps[3]

                        # 2. Split-packet partial HTTP request across two writes (tests pbuf -> in_slab spillover + PBUF return)
                        s.sendall(b"GET /plain")
                        time.sleep(0.02)
                        s.sendall(b"text HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                        split_res = _read_exact_responses(s, 1)[0]
                        assert split_res.endswith(b"\r\n\r\nHello, World!")
                        assert b"Connection: close" in split_res

                    # 3. High-concurrency multi-connection pipelined burst (exercises PBUF recycling & batched SQEs)
                    def _worker_burst() -> None:
                        with socket.create_connection(("127.0.0.1", port), timeout=5.0) as cs:
                            cs.settimeout(5.0)
                            batch = b"GET /plaintext HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n" * 16
                            for _ in range(2):
                                cs.sendall(batch)
                                rs = _read_exact_responses(cs, 16)
                                for r in rs:
                                    assert r.endswith(b"\r\n\r\nHello, World!"), f"corrupt pipelined response: {r!r}"

                    threads = [threading.Thread(target=_worker_burst) for _ in range(16)]
                    for t in threads:
                        t.start()
                    for t in threads:
                        t.join(timeout=15.0)
                        assert not t.is_alive(), "pipelined burst worker timed out"
                finally:
                    srv.terminate()
                    rc = srv.wait(timeout=5.0)
                    if os.name != "nt":
                        assert rc == 0, f"expected clean SIGTERM rc=0 (fixed files must not close stdio), got {rc}"

            _exercise_server([], False)
            if sys.platform.startswith("linux"):
                _exercise_server(["--uring"], True)

    def test_phase5c_sqlite_positional_io_and_pg_pipeline(self) -> None:
        """Suite #77: Positional WASI SQLite page I/O + Postgres prepared-stmt cache, Extended Query pipelining & non-blocking I/O."""
        import socket as _sock
        import sqlite3
        import struct
        import threading

        with tempfile.TemporaryDirectory(prefix="trn_p5c_io_pg_") as td:
            ws = Path(td)
            sq_dir = ws / "sq_data"
            sq_dir.mkdir()
            shutil.copytree(self.repo_root / "plates" / "std", ws / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext", ws / "plates" / "ext")

            # In-process PostgreSQL v3 mock server tracking Parse/Bind/Execute/Sync wire stats
            pg_lock = threading.Lock()
            pg_metrics: dict[str, int] = {
                "conns": 0,
                "parses": 0,
                "binds": 0,
                "execs": 0,
                "syncs": 0,
                "max_execs_per_sync": 0,
            }
            stop_ev = threading.Event()

            def pg_frame(tag: bytes, body: bytes) -> bytes:
                return tag + struct.pack("!I", len(body) + 4) + body

            def pg_recv_exact(conn: _sock.socket, n: int) -> bytes | None:
                buf = bytearray()
                while len(buf) < n:
                    chunk = conn.recv(n - len(buf))
                    if not chunk:
                        return None
                    buf += chunk
                return bytes(buf)

            def eval_query(sql_s: str, params: list[str | None]) -> bytes:
                k = int(params[0]) if params and params[0] is not None else 0
                if "+ 1000" in sql_s:
                    val = str(k + 1000).encode("utf-8")
                elif "+ 100" in sql_s:
                    val = str(k * 10 + 100).encode("utf-8")
                else:
                    val = str(k * 10).encode("utf-8")
                rd = struct.pack("!H", 1) + b"v\x00" + struct.pack("!IhIhih", 0, 0, 23, 4, -1, 0)
                dr = struct.pack("!H", 1) + struct.pack("!i", len(val)) + val
                return pg_frame(b"T", rd) + pg_frame(b"D", dr) + pg_frame(b"C", b"SELECT 1\x00")

            def handle_pg(conn: _sock.socket) -> None:
                try:
                    conn.settimeout(10.0)
                    hdr = pg_recv_exact(conn, 8)
                    if not hdr:
                        return
                    slen, scode = struct.unpack("!II", hdr)
                    if scode == 80877103:
                        conn.sendall(b"N")
                        hdr = pg_recv_exact(conn, 8)
                        if not hdr:
                            return
                        slen, _ = struct.unpack("!II", hdr)
                    if slen > 8:
                        pg_recv_exact(conn, slen - 8)
                    with pg_lock:
                        pg_metrics["conns"] += 1
                    conn.sendall(pg_frame(b"R", struct.pack("!I", 0)) + pg_frame(b"Z", b"I"))

                    stmts: dict[str, str] = {}
                    cur_sql = ""
                    cur_params: list[str | None] = []
                    ext_out = bytearray()
                    batch_execs = 0
                    while not stop_ev.is_set():
                        qh = pg_recv_exact(conn, 5)
                        if not qh:
                            break
                        qtag = qh[0:1]
                        qlen = struct.unpack("!I", qh[1:])[0]
                        qbody = pg_recv_exact(conn, qlen - 4) if qlen > 4 else b""
                        if qbody is None:
                            break
                        if qtag == b"X":
                            break
                        elif qtag == b"P":
                            z1 = qbody.index(0)
                            z2 = qbody.index(0, z1 + 1)
                            sname = qbody[:z1].decode("utf-8")
                            sql_s = qbody[z1 + 1 : z2].decode("utf-8")
                            stmts[sname] = sql_s
                            with pg_lock:
                                pg_metrics["parses"] += 1
                            ext_out += pg_frame(b"1", b"")
                        elif qtag == b"B":
                            z1 = qbody.index(0)
                            z2 = qbody.index(0, z1 + 1)
                            sname = qbody[z1 + 1 : z2].decode("utf-8")
                            if sname not in stmts:
                                ext_out += pg_frame(b"E", f"SERROR\x00C26000\x00Munknown stmt {sname}\x00\x00".encode())
                                cur_sql = ""
                                continue
                            cur_sql = stmts[sname]
                            off = z2 + 1
                            n_fmt = struct.unpack("!H", qbody[off : off + 2])[0]
                            off += 2 + 2 * n_fmt
                            n_par = struct.unpack("!H", qbody[off : off + 2])[0]
                            off += 2
                            cur_params = []
                            for _ in range(n_par):
                                plen = struct.unpack("!i", qbody[off : off + 4])[0]
                                off += 4
                                if plen < 0:
                                    cur_params.append(None)
                                else:
                                    cur_params.append(qbody[off : off + plen].decode("utf-8"))
                                    off += plen
                            with pg_lock:
                                pg_metrics["binds"] += 1
                            ext_out += pg_frame(b"2", b"")
                        elif qtag == b"D":
                            pass
                        elif qtag == b"E":
                            batch_execs += 1
                            with pg_lock:
                                pg_metrics["execs"] += 1
                            ext_out += eval_query(cur_sql, cur_params)
                        elif qtag == b"S":
                            with pg_lock:
                                pg_metrics["syncs"] += 1
                                if batch_execs > pg_metrics["max_execs_per_sync"]:
                                    pg_metrics["max_execs_per_sync"] = batch_execs
                            batch_execs = 0
                            conn.sendall(bytes(ext_out) + pg_frame(b"Z", b"I"))
                            ext_out.clear()
                except OSError:
                    pass
                finally:
                    try:
                        conn.close()
                    except OSError:
                        pass

            ls = _sock.socket(_sock.AF_INET, _sock.SOCK_STREAM)
            ls.setsockopt(_sock.SOL_SOCKET, _sock.SO_REUSEADDR, 1)
            ls.bind(("127.0.0.1", 0))
            ls.listen(16)
            ls.settimeout(0.2)
            pg_port = ls.getsockname()[1]

            def accept_loop() -> None:
                while not stop_ev.is_set():
                    try:
                        c, _ = ls.accept()
                    except _sock.timeout:
                        continue
                    except OSError:
                        break
                    threading.Thread(target=handle_pg, args=(c,), daemon=True).start()

            srv_thr = threading.Thread(target=accept_loop, daemon=True)
            srv_thr.start()

            try:
                app_dir = ws / "plates" / "p5c_io_pg"
                (app_dir / ".trn").mkdir(parents=True)
                deps = (
                    "## Dependencies\n"
                    "- `std` (allow: `alloc, io, clock, fs, net, rng`)\n"
                    "- `ext/tls` (allow: `alloc, clock, fs, net, rng`)\n"
                    "- `ext/sqlite` (allow: `alloc, io, fs`)\n"
                    "- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)\n\n"
                )
                (app_dir / "_plate.trn.v.md").write_text(
                    "# p5c_io_pg\n\n## Permissions\n- Only: `alloc, io, clock, fs, net, rng`\n\n"
                    + deps
                    + "## Entrypoint\n- `main`\n\n"
                    "## Limits\n- Wasm size: <= 512 KB\n- Memory: <= 8 MB\n- Fuel: <= 50,000,000\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                (app_dir / "main.trn.v.md").write_text(
                    "# p5c_io_pg/main\n\n## Permissions\n- Only: `alloc, io, clock, fs, net, rng`\n\n"
                    + deps
                    + "## Behavior\n\n### `main() -> int`\n- Unchecked: `phase 5.3B positional sqlite and postgres pipeline e2e`\n",
                    encoding="utf-8",
                )
                sq_lit = str(sq_dir).replace("\\", "\\\\").replace('"', '\\"')
                (app_dir / ".trn" / "main.trn").write_text(
                    "(module p5c_io_pg/main\n"
                    "  (use std/alloc/str_buf as sb)\n"
                    "  (use ext/tls/conn as tls)\n"
                    "  (use ext/sqlite/db as sq)\n"
                    "  (use ext/postgres/wire as pgw)\n"
                    "  (use ext/postgres/client as pg)\n\n"
                    "  (fn make_pad (params (val n i64)) (eff alloc) (ret bytes) (body\n"
                    "    (let b (call sb::str_buf_new 2048))\n"
                    "    (let_mut i 0)\n"
                    "    (while (inv (and (ge i 0) (le i 2048))) (decreases (sub 2048 i)) (and (lt i n) (lt i 2048))\n"
                    "      (do (call sb::str_buf_push_u8 b (add 65 (rem i 26))))\n"
                    "      (set i (add i 1)))\n"
                    "    (ret (call sb::str_buf_finish b))))\n\n"
                    "  (fn test_sqlite_positional (params) (eff alloc io fs) (ret i64) (body\n"
                    f"    (let db (call sq::open_file \"{sq_lit}\" \"big.db\"))\n"
                    "    (if (not (call sq::is_open db)) (then (ret 10)))\n"
                    "    (if (not (call sq::exec db \"PRAGMA journal_mode=WAL; CREATE TABLE blobs(id INTEGER PRIMARY KEY, score INTEGER NOT NULL, body TEXT NOT NULL);\")) (then (ret 11)))\n"
                    "    (let pad (call make_pad 2000))\n"
                    "    (if (not (call sq::exec db \"BEGIN;\")) (then (ret 12)))\n"
                    "    (let st_ins (call sq::prepare db \"INSERT INTO blobs(id, score, body) VALUES(?1, ?2, ?3);\"))\n"
                    "    (if (le st_ins 0) (then (ret 13)))\n"
                    "    (let_mut i 1)\n"
                    "    (while (inv (and (ge i 1) (le i 601))) (decreases (sub 601 i)) (le i 600)\n"
                    "      (let _b1 (call sq::bind_int db st_ins 1 i))\n"
                    "      (let _b2 (call sq::bind_int db st_ins 2 (mul i 7)))\n"
                    "      (let _b3 (call sq::bind_text db st_ins 3 pad))\n"
                    "      (if (ne (call sq::step db st_ins) sq::SQLITE_DONE) (then (ret 13)))\n"
                    "      (let _rs (call sq::reset db st_ins))\n"
                    "      (set i (add i 1)))\n"
                    "    (let _fi (call sq::finalize db st_ins))\n"
                    "    (if (not (call sq::exec db \"COMMIT;\")) (then (ret 14)))\n"
                    "    ; 200 random point lookups across the ~1.5 MB DB file\n"
                    "    (let st_sel (call sq::prepare db \"SELECT score FROM blobs WHERE id = ?1;\"))\n"
                    "    (if (le st_sel 0) (then (ret 15)))\n"
                    "    (let_mut r 0)\n"
                    "    (while (inv (and (ge r 0) (le r 200))) (decreases (sub 200 r)) (lt r 200)\n"
                    "      (let id (add (rem (mul (add r 1) 137) 600) 1))\n"
                    "      (let _bs (call sq::bind_int db st_sel 1 id))\n"
                    "      (if (ne (call sq::step db st_sel) sq::SQLITE_ROW) (then (ret 15)))\n"
                    "      (if (ne (call sq::col_int db st_sel 0) (mul id 7)) (then (ret 15)))\n"
                    "      (let _rs2 (call sq::reset db st_sel))\n"
                    "      (set r (add r 1)))\n"
                    "    (let _fs (call sq::finalize db st_sel))\n"
                    "    ; 100 indexed updates + delete half + VACUUM (tests positional pwrite + truncate + fdatasync)\n"
                    "    (if (not (call sq::exec db \"BEGIN;\")) (then (ret 16)))\n"
                    "    (let st_upd (call sq::prepare db \"UPDATE blobs SET score = ?1 WHERE id = ?2;\"))\n"
                    "    (if (le st_upd 0) (then (ret 17)))\n"
                    "    (let_mut u 1)\n"
                    "    (while (inv (and (ge u 1) (le u 101))) (decreases (sub 101 u)) (le u 100)\n"
                    "      (let _u1 (call sq::bind_int db st_upd 1 (add (mul u 7) 1000)))\n"
                    "      (let _u2 (call sq::bind_int db st_upd 2 u))\n"
                    "      (if (ne (call sq::step db st_upd) sq::SQLITE_DONE) (then (ret 17)))\n"
                    "      (let _ru (call sq::reset db st_upd))\n"
                    "      (set u (add u 1)))\n"
                    "    (let _fu (call sq::finalize db st_upd))\n"
                    "    (if (not (call sq::exec db \"COMMIT;\")) (then (ret 18)))\n"
                    "    (if (not (call sq::exec db \"DELETE FROM blobs WHERE id > 300; VACUUM;\")) (then (ret 19)))\n"
                    "    (let cnt (call sq::query_scalar_int db \"SELECT count(*) FROM blobs;\"))\n"
                    "    (if (ne cnt 300) (then (ret 20)))\n"
                    "    (let _c (call sq::close db))\n"
                    "    (ret 0)))\n\n"
                    "  (fn test_pg_pipeline_sync (params (mut c1 pg::PgConn)) (eff alloc net) (ret i64) (body\n"
                    "    ; 1. Statement-cached queries: 5 calls -> 1 Parse\n"
                    "    (let_mut k 1)\n"
                    "    (while (inv (and (ge k 1) (le k 6))) (decreases (sub 6 k)) (le k 5)\n"
                    "      (let qp (call pgw::pg_params_new))\n"
                    "      (do (call pgw::pg_param_int qp k))\n"
                    "      (let res (call pg::pg_query_cached c1 \"SELECT val FROM kv WHERE k = $1\" qp))\n"
                    "      (if (or (not (get res ok)) (ne (call pg::pg_result_cell_int res 0 0) (mul k 10))) (then (ret 31)))\n"
                    "      (set k (add k 1)))\n"
                    "    (if (ne (call pg::pg_cached_stmt_count c1) 1) (then (ret 32)))\n"
                    "    ; 2. 20-query Extended Query pipeline in 1 Sync (0 new Parses!)\n"
                    "    (do (call pg::pg_pipeline_begin c1))\n"
                    "    (set k 1)\n"
                    "    (while (inv (and (ge k 1) (le k 21))) (decreases (sub 21 k)) (le k 20)\n"
                    "      (let qp (call pgw::pg_params_new))\n"
                    "      (do (call pgw::pg_param_int qp k))\n"
                    "      (if (not (call pg::pg_pipeline_add c1 \"SELECT val FROM kv WHERE k = $1\" qp)) (then (ret 33)))\n"
                    "      (set k (add k 1)))\n"
                    "    (if (ne (call pg::pg_pipeline_flush c1) 20) (then (ret 34)))\n"
                    "    (set k 1)\n"
                    "    (while (inv (and (ge k 1) (le k 21))) (decreases (sub 21 k)) (le k 20)\n"
                    "      (let res (call pg::pg_pipeline_next c1))\n"
                    "      (if (or (not (get res ok)) (ne (call pg::pg_result_cell_int res 0 0) (mul k 10))) (then (ret 35)))\n"
                    "      (set k (add k 1)))\n"
                    "    (if (ne (call pg::pg_pipeline_pending c1) 0) (then (ret 36)))\n"
                    "    ; 3. Explicit pg_prepare + pg_exec_prepared\n"
                    "    (if (not (call pg::pg_prepare c1 \"custom_add\" \"SELECT val + 1000 FROM kv WHERE k = $1\")) (then (ret 37)))\n"
                    "    (let pp (call pgw::pg_params_new))\n"
                    "    (do (call pgw::pg_param_int pp 42))\n"
                    "    (let pr (call pg::pg_exec_prepared c1 \"custom_add\" pp))\n"
                    "    (if (or (not (get pr ok)) (ne (call pg::pg_result_cell_int pr 0 0) 1042)) (then (ret 38)))\n"
                    "    (ret 0)))\n\n"
                    "  (fn drain_nb_conn (params (mut c pg::PgConn) (mut state buf)) (eff alloc net) (req (ge (len state) 2)) (ret i64) (body\n"
                    "    (let rd (call pg::pg_poll_read_nb c))\n"
                    "    (if (lt rd 0) (then (ret -1)))\n"
                    "    (let_mut d 0)\n"
                    "    (while (inv (and (ge d 0) (le d 16))) (decreases (sub 16 d)) (and (lt (load state 0) 10) (lt d 16))\n"
                    "      (let r (call pg::pg_try_next_result c))\n"
                    "      (if (not (get r ok)) (then (break)))\n"
                    "      (let v (call pg::pg_result_cell_int r 0 0))\n"
                    "      (let s0 (load state 1))\n"
                    "      (if (and (ge v 0) (le v 10000) (ge s0 0) (le s0 990000)) (then (store state 1 (add s0 v))))\n"
                    "      (let g0 (load state 0))\n"
                    "      (if (and (ge g0 0) (lt g0 10)) (then (store state 0 (add g0 1))))\n"
                    "      (set d (add d 1)))\n"
                    "    (ret 0)))\n\n"
                    "  (fn test_pg_pipeline (params) (eff alloc clock fs net rng) (ret i64) (body\n"
                    f"    (let cfg0 (call pg::pg_config_default \"127.0.0.1\" {pg_port} \"u\" \"\" \"db\"))\n"
                    "    (let cfg (call pg::pg_config_with_ssl cfg0 pg::SSL_DISABLE (call tls::tls_config_default)))\n"
                    "    (let c1 (call pg::pg_connect cfg))\n"
                    "    (if (not (call pg::pg_is_open c1)) (then (ret 30)))\n"
                    "    (let e_sync (call test_pg_pipeline_sync c1))\n"
                    "    (if (ne e_sync 0) (then (ret e_sync)))\n"
                    "    ; 4. Non-blocking multiplexed pipelining across 2 concurrent connections\n"
                    "    (let c2 (call pg::pg_connect cfg))\n"
                    "    (if (or (not (call pg::pg_is_open c2)) (lt (call pg::pg_fd c1) 0) (lt (call pg::pg_fd c2) 0)) (then (ret 39)))\n"
                    "    (let nb1 (call pg::pg_set_nonblock c1 true))\n"
                    "    (let nb2 (call pg::pg_set_nonblock c2 true))\n"
                    "    (if (or (not nb1) (not nb2)) (then (ret 40)))\n"
                    "    (do (call pg::pg_pipeline_begin c1))\n"
                    "    (do (call pg::pg_pipeline_begin c2))\n"
                    "    (let_mut k 1)\n"
                    "    (while (inv (and (ge k 1) (le k 11))) (decreases (sub 11 k)) (le k 10)\n"
                    "      (let p1 (call pgw::pg_params_new))\n"
                    "      (do (call pgw::pg_param_int p1 k))\n"
                    "      (if (not (call pg::pg_pipeline_add c1 \"SELECT val + 100 FROM kv WHERE k = $1\" p1)) (then (ret 41)))\n"
                    "      (let p2 (call pgw::pg_params_new))\n"
                    "      (do (call pgw::pg_param_int p2 k))\n"
                    "      (if (not (call pg::pg_pipeline_add c2 \"SELECT val FROM kv WHERE k = $1\" p2)) (then (ret 42)))\n"
                    "      (set k (add k 1)))\n"
                    "    (let_mut s1 1)\n"
                    "    (let_mut s2 1)\n"
                    "    (let_mut sg 0)\n"
                    "    (while (inv (and (ge sg 0) (le sg 200))) (decreases (sub 200 sg)) (and (or (eq s1 1) (eq s2 1)) (lt sg 200))\n"
                    "      (if (eq s1 1) (then (set s1 (call pg::pg_pipeline_send_nb c1))))\n"
                    "      (if (eq s2 1) (then (set s2 (call pg::pg_pipeline_send_nb c2))))\n"
                    "      (if (or (lt s1 0) (lt s2 0)) (then (ret 43)))\n"
                    "      (set sg (add sg 1)))\n"
                    "    (if (or (ne s1 0) (ne s2 0)) (then (ret 44)))\n"
                    "    (let st1 (alloc 2))\n"
                    "    (let st2 (alloc 2))\n"
                    "    (let_mut it 0)\n"
                    "    (while (inv (and (ge it 0) (le it 5000))) (decreases (sub 5000 it)) (and (or (lt (load st1 0) 10) (lt (load st2 0) 10)) (lt it 5000))\n"
                    "      (if (lt (load st1 0) 10) (then (if (lt (call drain_nb_conn c1 st1) 0) (then (ret 45)))))\n"
                    "      (if (lt (load st2 0) 10) (then (if (lt (call drain_nb_conn c2 st2) 0) (then (ret 46)))))\n"
                    "      (if (lt (load st1 0) 10) (then (let _w1 (call pg::pg_wait_ready c1 false 20)))\n"
                    "        (else (if (lt (load st2 0) 10) (then (let _w2 (call pg::pg_wait_ready c2 false 20))))))\n"
                    "      (set it (add it 1)))\n"
                    "    ; sum1 = sum_{k=1..10}(10*k + 100) = 550 + 1000 = 1550; sum2 = 550\n"
                    "    (if (or (ne (load st1 0) 10) (ne (load st2 0) 10) (ne (load st1 1) 1550) (ne (load st2 1) 550)) (then (ret 47)))\n"
                    "    (if (ne (call pg::pg_cached_stmt_count c1) 2) (then (ret 48)))\n"
                    "    (do (call pg::pg_close c1))\n"
                    "    (do (call pg::pg_close c2))\n"
                    "    (ret 0)))\n\n"
                    "  (fn main (params) (eff alloc io clock fs net rng) (ret i64) (body\n"
                    "    (let e1 (call test_sqlite_positional))\n"
                    "    (if (ne e1 0) (then (ret e1)))\n"
                    "    (let e2 (call test_pg_pipeline))\n"
                    "    (if (ne e2 0) (then (ret e2)))\n"
                    "    (do (host io.write_bytes \"PHASE5C_IO_PG_OK\"))\n"
                    "    (ret 0))))\n",
                    encoding="utf-8",
                )

                out_bin = ws / exe("p5c_io_pg")
                run_cmd([self.terrane, "build", "plates/p5c_io_pg", "--native", "--no-cache", "-o", str(out_bin)], cwd=ws)
                t0 = time.monotonic()
                res = run_cmd([str(out_bin)], cwd=ws)
                dt = time.monotonic() - t0
                assert res.stdout == b"PHASE5C_IO_PG_OK", f"p5c_io_pg failed: out={res.stdout!r} err={res.stderr!r}"
                assert dt < 15.0, f"positional SQLite + pipelined PG took unexpectedly long: {dt:.2f}s"

                # Verify SQLite file integrity & post-VACUUM contents with Python's stdlib sqlite3
                db_path = sq_dir / "big.db"
                assert db_path.exists() and db_path.stat().st_size > 500_000, f"expected >500 KB db, got {db_path.stat().st_size}"
                con = sqlite3.connect(str(db_path))
                try:
                    assert con.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
                    assert con.execute("SELECT count(*) FROM blobs").fetchone()[0] == 300
                    assert con.execute("SELECT score FROM blobs WHERE id = 1").fetchone()[0] == 1007
                    assert con.execute("SELECT score FROM blobs WHERE id = 100").fetchone()[0] == 1700
                    assert con.execute("SELECT score FROM blobs WHERE id = 300").fetchone()[0] == 2100
                finally:
                    con.close()

                # Verify Postgres wire stats: 4 total Parses (c1: s0 + custom_add + s1, c2: s0), 46 Execs, 20-query 1-RTT pipeline!
                with pg_lock:
                    m = dict(pg_metrics)
                assert m["parses"] == 4, f"expected exactly 4 Parses (cache reuse!), got {m}"
                assert m["execs"] == 46, f"expected 46 Executes (5+20+1+10+10), got {m}"
                assert m["max_execs_per_sync"] == 20, f"expected 20-query single-Sync pipeline, got {m}"
                assert m["syncs"] == 10, f"expected 10 Syncs (5 cached + 1 pipe20 + 1 prepare + 1 exec_prep + 2 nb pipes), got {m}"

                # Cross-compile check across all 4 native targets
                for tgt, magic in (
                    ("linux-x86_64", b"\x7fELF"),
                    ("linux-arm64", b"\x7fELF"),
                    ("macos-arm64", b"\xcf\xfa\xed\xfe"),
                    ("windows-x86_64", b"MZ"),
                ):
                    tb = ws / f"p5c_io_pg_{tgt}"
                    run_cmd([self.terrane, "build", "plates/p5c_io_pg", "--native", "--no-verify", "--target", tgt, "-o", str(tb)], cwd=ws)
                    assert tb.read_bytes().startswith(magic), f"bad magic for {tgt}"
            finally:
                stop_ev.set()
                try:
                    ls.close()
                except OSError:
                    pass
                srv_thr.join(timeout=2.0)

    def test_phase5d_benchmark_hygiene_microsecond_latency_and_errors(self) -> None:
        """Suite #78: Microsecond latency histograms, connect/EOF error counting, Fortune #6 fix, and separate-core wrk harness parsers."""
        import importlib.util
        import socket as _sock
        import threading
        import urllib.request

        # 1. Unit-test scripts/bench-techempower.py CPU partitioning and `wrk --latency` microsecond parser
        prev_dwbc = sys.dont_write_bytecode
        sys.dont_write_bytecode = True
        try:
            spec = importlib.util.spec_from_file_location("bench_tfb", self.repo_root / "scripts" / "bench-techempower.py")
            assert spec and spec.loader
            btfb = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(btfb)
        finally:
            sys.dont_write_bytecode = prev_dwbc

        s_cpus, c_cpus = btfb.partition_cpu_sets(16, 4, 6)
        assert s_cpus == "0-3" and c_cpus == "4-9", (s_cpus, c_cpus)
        s_cpus2, c_cpus2 = btfb.partition_cpu_sets(2, 4, 4)
        assert s_cpus2 == "0" and c_cpus2 == "1", (s_cpus2, c_cpus2)
        assert btfb.parse_duration_us("142.30us") == 142
        assert btfb.parse_duration_us("1.25ms") == 1250
        assert btfb.parse_duration_us("0.50s") == 500_000

        sample_wrk = (
            "Running 2s test @ http://127.0.0.1:8080/plaintext\n"
            "  4 threads and 64 connections\n"
            "  Thread Stats   Avg      Stdev     Max   +/- Stdev\n"
            "    Latency   215.40us  110.20us   3.40ms   89.10%\n"
            "    Req/Sec   180.00k    12.00k  210.00k    75.00%\n"
            "  Latency Distribution\n"
            "     50%  180.00us\n"
            "     75%  240.00us\n"
            "     90%  350.00us\n"
            "     99%    1.15ms\n"
            "  1440000 requests in 2.00s, 180.00MB read\n"
            "  Socket errors: connect 0, read 2, write 1, timeout 0\n"
            "  Non-2xx or 3xx responses: 4\n"
            "Requests/sec: 720000.50\n"
        )
        parsed = btfb.parse_wrk_output(sample_wrk, "/plaintext", 4, 64, 1, 2000)
        assert parsed["req_per_sec"] == 720000, parsed
        assert parsed["requests"] == 1440000, parsed
        assert parsed["mean_us"] == 215, parsed
        assert parsed["p50_us"] == 180 and parsed["p90_us"] == 350 and parsed["p99_us"] == 1150, parsed
        assert parsed["errors"] == 7, parsed

        # 2. Verify live `tfb_bench` microsecond latency fields, Fortune #6 fix, and error counting on closed/EOF sockets
        with tempfile.TemporaryDirectory(prefix="trn_p5d_bench_") as td:
            tfb_bin = Path(td) / exe("tfb_bench")
            run_cmd([self.terrane, "build", "examples/tfb_bench", "--native", "-o", str(tfb_bin)], cwd=self.repo_root)

            srv = subprocess.Popen(
                [str(tfb_bin), "--host", "127.0.0.1", "--port", "0", "--threads", "2", "--max-conns", "64"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            try:
                assert srv.stdout is not None
                banner = srv.stdout.readline().strip()
                assert banner.startswith("TFB_READY http://127.0.0.1:"), banner
                port = int(banner.split(":")[2].split()[0])

                with urllib.request.urlopen(f"http://127.0.0.1:{port}/fortunes", timeout=5) as r:
                    html = r.read().decode("utf-8")
                    assert "Tom Christiansen" in html and "Christaensen" not in html, "Fortune #6 typo not fixed"

                br = run_cmd(
                    [
                        str(tfb_bin), "--bench",
                        "--host", "127.0.0.1", "--port", str(port),
                        "--path", "/plaintext",
                        "--threads", "2", "--conns", "8",
                        "--pipeline", "1", "--duration", "250",
                    ],
                    cwd=self.repo_root,
                )
                d = json.loads(br.stdout.decode("utf-8").strip())
                assert d["requests"] > 100 and d["errors"] == 0, d
                assert "p50_us" in d and "p95_us" in d and "p99_us" in d and "mean_us" in d, d
                assert 0 <= d["p50_us"] <= d["p95_us"] <= d["p99_us"] <= 66000 and d["p99_us"] > 0, d
            finally:
                srv.terminate()
                srv.wait(timeout=5)

            # 3. Failed connect must report errors > 0 and non-zero exit code
            s_closed = _sock.socket(_sock.AF_INET, _sock.SOCK_STREAM)
            s_closed.bind(("127.0.0.1", 0))
            closed_port = s_closed.getsockname()[1]
            s_closed.close()
            r_closed = subprocess.run(
                [
                    str(tfb_bin), "--bench",
                    "--host", "127.0.0.1", "--port", str(closed_port),
                    "--path", "/plaintext",
                    "--threads", "2", "--conns", "4",
                    "--pipeline", "1", "--duration", "200",
                ],
                capture_output=True,
                text=True,
                timeout=15,
            )
            assert r_closed.returncode != 0, f"expected non-zero rc on closed port: {r_closed.stdout!r}"
            d_closed = json.loads(r_closed.stdout.strip())
            assert d_closed["requests"] == 0 and d_closed["errors"] >= 4, d_closed

            # 4. Premature server EOF mid-flight must be counted as an error
            stop_eof = threading.Event()
            eof_ls = _sock.socket(_sock.AF_INET, _sock.SOCK_STREAM)
            eof_ls.setsockopt(_sock.SOL_SOCKET, _sock.SO_REUSEADDR, 1)
            eof_ls.bind(("127.0.0.1", 0))
            eof_ls.listen(16)
            eof_ls.settimeout(0.2)
            eof_port = eof_ls.getsockname()[1]

            def eof_accept() -> None:
                while not stop_eof.is_set():
                    try:
                        c, _ = eof_ls.accept()
                    except _sock.timeout:
                        continue
                    except OSError:
                        break
                    try:
                        c.settimeout(1.0)
                        c.recv(4096)
                    except OSError:
                        pass
                    finally:
                        c.close()

            eof_thr = threading.Thread(target=eof_accept, daemon=True)
            eof_thr.start()
            try:
                r_eof = subprocess.run(
                    [
                        str(tfb_bin), "--bench",
                        "--host", "127.0.0.1", "--port", str(eof_port),
                        "--path", "/plaintext",
                        "--threads", "1", "--conns", "2",
                        "--pipeline", "1", "--duration", "200",
                    ],
                    capture_output=True,
                    text=True,
                    timeout=15,
                )
                assert r_eof.returncode != 0, f"expected non-zero rc on premature EOF: {r_eof.stdout!r}"
                d_eof = json.loads(r_eof.stdout.strip())
                assert d_eof["errors"] >= 2, d_eof
            finally:
                stop_eof.set()
                eof_ls.close()
                eof_thr.join(timeout=2.0)

    def test_terrane_oracle_grammar_and_jsonl_batch(self) -> None:
        """Suite #79: `terrane oracle grammar` (GBNF/EBNF for .trn/.trn.v.md) and parallel `terrane oracle eval` JSONL RL reward harness."""
        # 1. Grammar exports: all 4 combinations of (gbnf|ebnf) x (trn|spec) + -o output
        with tempfile.TemporaryDirectory(prefix="trn_oracle_e2e_") as td:
            td_path = Path(td)
            g_trn = run_cmd([self.terrane, "oracle", "grammar"], cwd=self.repo_root).stdout.decode("utf-8")
            assert "root ::= ws module ws" in g_trn and "fn-decl ::=" in g_trn and "quant-expr ::=" in g_trn
            assert "op-name ::=" in g_trn and "lambda-expr ::=" in g_trn
            # Every GBNF non-empty non-comment line must have a valid `rule ::= ...` form
            gbnf_rules = [ln for ln in g_trn.splitlines() if ln.strip() and not ln.strip().startswith("#")]
            assert len(gbnf_rules) >= 40 and all("::=" in ln for ln in gbnf_rules), gbnf_rules[:5]

            e_trn = run_cmd(
                [self.terrane, "oracle", "grammar", "--format", "ebnf", "--target", "trn"],
                cwd=self.repo_root,
            ).stdout.decode("utf-8")
            assert "program         = ws, module, ws ;" in e_trn and "lambda_expr" in e_trn

            spec_out = td_path / "spec.gbnf"
            run_cmd(
                [self.terrane, "oracle", "grammar", "--format", "gbnf", "--target", "spec", "-o", str(spec_out)],
                cwd=self.repo_root,
            )
            g_spec = spec_out.read_text(encoding="utf-8")
            assert "## Permissions" in g_spec and "## Behavior" in g_spec and "expect-fail-sec ::=" in g_spec

            e_spec = run_cmd(
                [self.terrane, "oracle", "grammar", "--format", "ebnf", "--target", "spec"],
                cwd=self.repo_root,
            ).stdout.decode("utf-8")
            assert "spec            = header" in e_spec and "unchecked_item" in e_spec

            # 2. Mixed 6-candidate JSONL batch via stdin AND file with `-j 4` parallel workers
            good_spec = (
                "# cand\n\n"
                "## Permissions\n- Only: `pure`\n\n"
                "## Limits\n- Wasm size: <= 16 KB\n- Memory: <= 0 B\n- Fuel: <= 10000\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `clamp_pos(x: int) -> int`\n"
                "- Returns `result >= 0`\n"
                "- When `x > 0`, returns `result == x`\n\n"
                "| x | returns |\n| --- | --- |\n| -5 | 0 |\n| 7 | 7 |\n"
            )
            good_code = (
                "(module cand\n"
                "  (fn clamp_pos (params (val x i64)) (eff) (ret i64)\n"
                "    (body (if (gt x 0) (then (ret x))) (ret 0))))\n"
            )
            syntax_bad_code = "(module cand (fn clamp_pos (params"
            cap_bad_code = (
                "(module cand\n"
                "  (fn clamp_pos (params (val x i64)) (eff fs) (ret i64)\n"
                "    (body (let _w (host fs.write_bytes \"/tmp/nope\" \"x\")) (ret (select (gt x 0) x 0)))))\n"
            )
            proof_bad_code = (
                "(module cand\n"
                "  (fn clamp_pos (params (val x i64)) (eff) (ret i64)\n"
                "    (body (if (gt x 0) (then (ret (sub x 1)))) (ret 0))))\n"
            )
            vacuity_spec = (
                "# cand\n\n"
                "## Permissions\n- Only: `pure`\n\n"
                "## Limits\n- Wasm size: <= 16 KB\n- Memory: <= 0 B\n- Fuel: <= 10000\n- Overflow: checked\n\n"
                "## Behavior\n\n"
                "### `weak_fn(x: int) -> int`\n"
                "- Returns `result >= 0`\n"
            )
            vacuity_code = (
                "(module cand\n"
                "  (fn weak_fn (params (val x i64)) (eff) (ret i64)\n"
                "    (body (ret 0))))\n"
            )

            batch_items = [
                {"id": "ok-1", "spec": good_spec, "code": good_code},
                {"id": "parse-2", "spec": good_spec, "code": syntax_bad_code},
                {"id": "cap-3", "spec": good_spec, "code": cap_bad_code},
                {"id": "proof-4", "spec": good_spec, "code": proof_bad_code},
                {"id": "vacuity-5", "spec": vacuity_spec, "code": vacuity_code},
                {"id": "check-6", "spec": good_spec, "code": good_code, "mode": "check"},
            ]
            batch_text = "\n".join(json.dumps(it) for it in batch_items) + "\n"
            batch_file = td_path / "batch.jsonl"
            batch_file.write_text(batch_text, encoding="utf-8")
            out_file = td_path / "out.jsonl"

            # File input + parallel `-j 4` + `-o out.jsonl`
            run_cmd(
                [self.terrane, "oracle", "eval", str(batch_file), "-j", "4", "--no-cache", "-o", str(out_file)],
                cwd=self.repo_root,
            )
            rows = [json.loads(ln) for ln in out_file.read_text(encoding="utf-8").splitlines() if ln.strip()]
            assert [r["id"] for r in rows] == ["ok-1", "parse-2", "cap-3", "proof-4", "vacuity-5", "check-6"], rows

            by_id = {r["id"]: r for r in rows}
            assert by_id["ok-1"]["passed"] is True and by_id["ok-1"]["stage"] == "ok" and by_id["ok-1"]["reward"] == 1.0, by_id["ok-1"]
            assert by_id["ok-1"]["proved"] >= 2 and by_id["ok-1"]["scenarios"] >= 2 and by_id["ok-1"]["wasm_bytes"] > 0, by_id["ok-1"]

            assert by_id["parse-2"]["passed"] is False and by_id["parse-2"]["stage"] == "parse" and by_id["parse-2"]["reward"] == 0.0, by_id["parse-2"]
            assert by_id["cap-3"]["passed"] is False and by_id["cap-3"]["stage"] == "capability" and by_id["cap-3"]["reward"] == 0.15, by_id["cap-3"]
            assert by_id["proof-4"]["passed"] is False and by_id["proof-4"]["stage"] == "proof", by_id["proof-4"]
            assert 0.3 <= by_id["proof-4"]["reward"] < 0.8, by_id["proof-4"]
            assert "witness" in by_id["proof-4"] and by_id["proof-4"]["witness"]["kind"] == "smt", by_id["proof-4"]

            assert by_id["vacuity-5"]["passed"] is False and by_id["vacuity-5"]["stage"] == "vacuity" and by_id["vacuity-5"]["reward"] == 0.95, by_id["vacuity-5"]
            assert by_id["check-6"]["passed"] is True and by_id["check-6"]["stage"] == "ok" and by_id["check-6"]["reward"] == 1.0, by_id["check-6"]

            # Strictly monotonic reward progression for RL credit assignment
            assert (
                by_id["parse-2"]["reward"]
                < by_id["cap-3"]["reward"]
                < by_id["proof-4"]["reward"]
                < by_id["vacuity-5"]["reward"]
                < by_id["ok-1"]["reward"]
            ), rows

            # 3. Also verify stdin streaming mode (`terrane oracle eval -j 2`) + on-disk spec_path
            stdin_batch = json.dumps({"id": "disk-7", "spec_path": "examples/snippets/ring_math.trn.v.md"}) + "\n"
            r_stdin = subprocess.run(
                [self.terrane, "oracle", "eval", "-j", "2"],
                input=stdin_batch.encode("utf-8"),
                cwd=self.repo_root,
                capture_output=True,
                timeout=30,
                check=True,
            )
            disk_row = json.loads(r_stdin.stdout.decode("utf-8").strip())
            assert disk_row["id"] == "disk-7" and disk_row["passed"] is True and disk_row["reward"] == 1.0, disk_row

    def test_wasm_simd128_and_parallel_build_all(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_simd_par_") as td:
            td_path = Path(td)

            # 1. Emit `std/core/simd` -> `.wasm` and verify real Wasm 2.0 SIMD128 `0xFD` opcodes + V8 validation
            simd_wasm = td_path / "simd.wasm"
            run_cmd(
                [self.terrane, "emit", "plates/std/core/simd.trn.v.md", "-o", str(simd_wasm)],
                cwd=self.repo_root,
            )
            wbytes = simd_wasm.read_bytes()
            for marker in (
                b"\xfd\x00",
                b"\xfd\x0b",
                b"\xfd\x51",
                b"\xfd\x0f",
                b"\xfd\x23",
                b"\xfd\x64",
                b"\xfd\xce\x01",
                b"\xfd\xd1\x01",
                b"\xfd\xf0\x01",
                b"\xfd\xf2\x01",
            ):
                assert marker in wbytes, f"missing Wasm SIMD128 opcode {marker.hex()} in std/core/simd.wasm"

            deno_bin = shutil.which("deno")
            if deno_bin:
                js = f"""
                const b = await Deno.readFile({json.dumps(str(simd_wasm))});
                if (!WebAssembly.validate(b)) throw new Error("std/core/simd.wasm failed V8 WebAssembly.validate");
                const {{ instance }} = await WebAssembly.instantiate(b);
                const e = instance.exports;
                if (typeof e.xor_bytes !== "function" || typeof e.dot_f64 !== "function") throw new Error("missing exports");
                """
                run_cmd([deno_bin, "eval", js], cwd=self.repo_root)

            # 2. Cross-target differential parity: Wasm SIMD128 (`runtime/wasm`) == Native (SSE2/NEON) == LLVM IR
            dp = td_path / "simd_diff"
            (dp / ".trn").mkdir(parents=True)
            (dp / "_plate.trn.v.md").write_text(
                "# simd_diff\n\n## Permissions\n- Only: `alloc, io`\n\n## Entrypoint\n- `simd_diff/main::main`\n\n"
                "## Limits\n- Wasm size: <= 16 KB\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (dp / "main.trn.v.md").write_text(
                "# simd_diff/main\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Wasm size: <= 16 KB\n- Overflow: checked\n\n"
                "## Behavior\n\n### `main() -> int`\nRuns all 8 SIMD128 intrinsics and prints deterministic checksums.\n\n- Returns `result == 0`\n",
                encoding="utf-8",
            )
            (dp / ".trn" / "main.trn").write_text(
                "(module simd_diff/main\n"
                "  (fn main (params) (eff alloc io) (ens (eq result 0)) (ret i64)\n"
                "    (body\n"
                "      (let a (alloc_bytes 37))\n"
                "      (let b (alloc_bytes 37))\n"
                "      (let dst (alloc_bytes 37))\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i 37))) (decreases (sub 37 i)) (lt i 37)\n"
                "        (store_u8 a i (band (add (mul i 3) 7) 255))\n"
                "        (store_u8 b i (band (bxor 165 i) 255))\n"
                "        (set i (add i 1)))\n"
                "      (simd_xor_bytes dst a b 37)\n"
                "      (let_mut xsum 0)\n"
                "      (let_mut j 0)\n"
                "      (while (inv (and (ge j 0) (le j 37) (ge xsum 0) (le xsum (mul j 255)))) (decreases (sub 37 j)) (lt j 37)\n"
                "        (set xsum (add xsum (load_u8 dst j)))\n"
                "        (set j (add j 1)))\n"
                "      (let fhit (simd_find_u8 dst 0 37 (load_u8 dst 35)))\n"
                "      (let va (alloc 5))\n"
                "      (let vb (alloc 5))\n"
                "      (let vd (alloc 5))\n"
                "      (store va 0 10) (store va 1 -20) (store va 2 300) (store va 3 4000) (store va 4 50000)\n"
                "      (store vb 0 1) (store vb 1 2) (store vb 2 -3) (store vb 3 4) (store vb 4 5)\n"
                "      (simd_add_i64 vd va vb 5)\n"
                "      (let s_add (simd_sum_i64 vd 5))\n"
                "      (simd_sub_i64 vd va vb 5)\n"
                "      (let s_sub (simd_sum_i64 vd 5))\n"
                "      (let fa (alloc 5))\n"
                "      (let fb (alloc 5))\n"
                "      (let fd (alloc 5))\n"
                "      (store fa 0 (f64_to_bits 1.5)) (store fa 1 (f64_to_bits -2.0)) (store fa 2 (f64_to_bits 3.25)) (store fa 3 (f64_to_bits 4.0)) (store fa 4 (f64_to_bits 0.5))\n"
                "      (store fb 0 (f64_to_bits 2.0)) (store fb 1 (f64_to_bits 3.0)) (store fb 2 (f64_to_bits 4.0)) (store fb 3 (f64_to_bits -0.5)) (store fb 4 (f64_to_bits 10.0))\n"
                "      (simd_add_f64 fd fa fb 5)\n"
                "      (let fa4 (load fd 4))\n"
                "      (simd_mul_f64 fd fa fb 5)\n"
                "      (let fm2 (load fd 2))\n"
                "      (let dbits (f64_to_bits (simd_dot_f64 fa fb 5)))\n"
                "      (do (host io.write_i64 xsum) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 fhit) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 s_add) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 s_sub) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 fa4) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 fm2) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 dbits) (host io.write_bytes \"\\n\"))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )
            diff_wasm = td_path / "simd_diff.wasm"
            run_cmd([self.terrane, "build", str(dp), "-o", str(diff_wasm)], cwd=self.repo_root)
            wasm_out = run_cmd([self.terrane, "run", str(diff_wasm)], cwd=self.repo_root).stdout.decode("utf-8").strip()

            diff_bin = td_path / ("simd_diff.exe" if IS_WINDOWS else "simd_diff_bin")
            run_cmd([self.terrane, "build", str(dp), "--native", "-o", str(diff_bin)], cwd=self.repo_root)
            nat_out = run_cmd([str(diff_bin)], cwd=self.repo_root).stdout.decode("utf-8").strip()
            assert wasm_out == nat_out and ",54299,54281," in nat_out, (wasm_out, nat_out)

            # LLVM IR lowering + cross-compilation smoke across all 4 native targets
            diff_ll = td_path / "simd_diff.ll"
            run_cmd([self.terrane, "build", str(dp), "--target", "llvm", "--no-verify", "-o", str(diff_ll)], cwd=self.repo_root)
            ll_txt = diff_ll.read_text(encoding="utf-8")
            for sym in ("<16 x i8>", "<2 x i64>", "<2 x double>", "@trn_rt_simd_binop", "@trn_rt_simd_find_u8", "@trn_rt_simd_sum_i64", "@trn_rt_simd_dot_f64"):
                assert sym in ll_txt, f"missing {sym} in LLVM IR"
            for tgt, ext in (("linux-arm64", ".a64"), ("macos-arm64", ".macho"), ("windows-x86_64", ".exe")):
                out_x = td_path / f"simd_diff{ext}"
                run_cmd([self.terrane, "build", str(dp), "--target", tgt, "--no-verify", "-o", str(out_x)], cwd=self.repo_root)
                assert out_x.stat().st_size > 1024

            # 3. Z3 must reject out-of-bounds `simd_*` calls
            bad_trn = td_path / "bad_simd.trn"
            bad_trn.write_text(
                "(module bad_simd\n"
                "  (fn oob (params (mut dst bytes) (ref a bytes) (ref b bytes))\n"
                "    (eff) (req (and (eq (len dst) (len a)) (eq (len b) (len a)))) (ret unit)\n"
                "    (body (simd_xor_bytes dst a b (add (len a) 1)) (ret unit))))\n",
                encoding="utf-8",
            )
            r_oob = run_cmd([self.terrane, "prove", str(bad_trn), "--no-cache"], cwd=self.repo_root, expect_ok=False)
            assert r_oob.returncode != 0 and b"simd_bounds" in (r_oob.stdout + r_oob.stderr), (r_oob.stdout, r_oob.stderr)

            # 4. Parallel multi-core Plate builds (`terrane build --all`): diamond DAG, cache hits, cycle rejection, tools build
            ws = td_path / "ws"
            def mk_plate(name: str, deps: list[str], executable: bool, msg: str = "") -> None:
                p = ws / name
                (p / ".trn").mkdir(parents=True)
                dep_sec = "\n## Dependencies\n" + "".join(f"- `{d}` (allow: `pure`)\n" for d in deps) + "\n" if deps else "\n"
                ep_sec = f"## Entrypoint\n- `{name}/main::main`\n\n" if executable else ""
                (p / "_plate.trn.v.md").write_text(
                    f"# {name}\n\n## Permissions\n- Only: `alloc, io`\n{dep_sec}{ep_sec}## Limits\n- Overflow: checked\n",
                    encoding="utf-8",
                )
                if executable:
                    (p / "main.trn.v.md").write_text(
                        f"# {name}/main\n\n## Permissions\n- Only: `alloc, io`\n\n## Behavior\n\n### `main() -> int`\nPrints tag.\n\n- Returns `result == 0`\n",
                        encoding="utf-8",
                    )
                    (p / ".trn" / "main.trn").write_text(
                        f"(module {name}/main\n  (fn main (params) (eff alloc io) (ens (eq result 0)) (ret i64)\n    (body (do (host io.write_bytes \"{msg}\\n\")) (ret 0))))\n",
                        encoding="utf-8",
                    )

            mk_plate("core_lib", [], False)
            mk_plate("mid_a", ["core_lib"], True, "MID_A")
            mk_plate("mid_b", ["core_lib"], True, "MID_B")
            mk_plate("top_app", ["mid_a", "mid_b"], True, "TOP_APP")

            out_ws = td_path / "ws_out"
            r_all = run_cmd(
                [self.terrane, "build", "--all", str(ws), "-o", str(out_ws), "--native", "--no-verify", "-j", "4", "--json"],
                cwd=self.repo_root,
            )
            rep = json.loads(r_all.stdout.decode("utf-8"))
            assert rep["ok"] is True and rep["waves"] == 3 and rep["built"] == 3 and rep["failed"] == 0, rep
            by_name = {p["name"]: p for p in rep["plates"]}
            assert by_name["mid_a"]["wave"] == 1 and by_name["mid_b"]["wave"] == 1 and by_name["top_app"]["wave"] == 2, rep
            top_out = run_cmd([by_name["top_app"]["out"]], cwd=self.repo_root).stdout.decode("utf-8").strip()
            assert top_out == "TOP_APP", top_out

            # Second run should hit artifact cache for all 3 Plates
            r_cached = run_cmd(
                [self.terrane, "build", "--all", str(ws), "-o", str(out_ws), "--native", "--no-verify", "-j", "4", "--json"],
                cwd=self.repo_root,
            )
            rep2 = json.loads(r_cached.stdout.decode("utf-8"))
            assert rep2["ok"] is True and rep2["built"] == 3 and rep2["cached"] == 3, rep2

            # Cyclic dependency graph must fail closed
            cyc = td_path / "cyc"
            for nm, dep in (("cyc_a", "cyc_b"), ("cyc_b", "cyc_a")):
                cp = cyc / nm
                (cp / ".trn").mkdir(parents=True)
                (cp / "_plate.trn.v.md").write_text(
                    f"# {nm}\n\n## Permissions\n- Only: `io`\n\n## Dependencies\n- `{dep}` (allow: `pure`)\n\n## Entrypoint\n- `{nm}/main::main`\n",
                    encoding="utf-8",
                )
            r_cyc = run_cmd(
                [self.terrane, "build", "--all", str(cyc), "-o", str(td_path / "cyc_out"), "--no-verify"],
                cwd=self.repo_root,
                expect_ok=False,
            )
            assert r_cyc.returncode != 0 and b"cyclic" in (r_cyc.stdout + r_cyc.stderr), (r_cyc.stdout, r_cyc.stderr)

            # Real parallel multi-core build of all 5 toolchain binaries (`plates/tools`)
            tools_out = td_path / "tools_out"
            r_tools = run_cmd(
                [self.terrane, "build", "--all", "plates/tools", "-o", str(tools_out), "--native", "--no-verify", "-j", "5", "--json"],
                cwd=self.repo_root,
            )
            trep = json.loads(r_tools.stdout.decode("utf-8"))
            assert trep["ok"] is True and trep["built"] == 5 and trep["failed"] == 0 and trep["waves"] >= 2, trep

    def test_ir_ergonomics_for_variadic_and_enc(self) -> None:
        with tempfile.TemporaryDirectory(prefix="trn_ir_erg_") as td:
            td_path = Path(td)

            # 1. Structured `(for i lo hi ...)` + N-ary `(add ...)` / `(bor ...)` verified with ZERO manual loop invariants/decreases!
            ep = td_path / "erg_demo"
            (ep / ".trn").mkdir(parents=True)
            (ep / "_plate.trn.v.md").write_text(
                "# erg_demo\n\n## Permissions\n- Only: `alloc, io`\n\n## Entrypoint\n- `erg_demo/main::main`\n\n"
                "## Limits\n- Wasm size: <= 16 KB\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (ep / "main.trn.v.md").write_text(
                "# erg_demo/main\n\n## Permissions\n- Only: `alloc, io`\n\n## Limits\n- Wasm size: <= 16 KB\n- Overflow: checked\n\n"
                "## Behavior\n\n### `main() -> int`\nExercises `(for ...)` auto-bounds, optional `(inv ...)`, `break`, empty range, and N-ary `add`/`bor`.\n\n"
                "- Returns `result == 0`\n",
                encoding="utf-8",
            )
            (ep / ".trn" / "main.trn").write_text(
                "(module erg_demo/main\n"
                "  (fn fill_and_sum (params (mut b buf)) (eff) (req (le (len b) 64)) (ens (and (ge result 0) (le result (mul (len b) 100)))) (ret i64)\n"
                "    (body\n"
                "      ; Zero (inv ...) / (decreases ...) needed: Z3 infers 0 <= i < len(b) automatically!\n"
                "      (for i 0 (len b)\n"
                "        (store b i (add i 1 2)))\n"
                "      ; Optional (inv ...) for accumulator + post-loop i == len(b) inference\n"
                "      (let_mut acc 0)\n"
                "      (for i 0 (len b)\n"
                "        (inv (and (ge acc 0) (le acc (mul i 100))))\n"
                "        (let v (load b i))\n"
                "        (if (and (ge v 0) (le v 100)) (then (set acc (add acc v)))))\n"
                "      (ret acc)))\n"
                "  (fn main (params) (eff alloc io) (ens (eq result 0)) (ret i64)\n"
                "    (body\n"
                "      (let arr (alloc 8))\n"
                "      (let s (call fill_and_sum arr))\n"
                "      ; Empty range lo >= hi executes 0 iterations\n"
                "      (let_mut empty_hits 0)\n"
                "      (for k 5 3\n"
                "        (inv (and (ge empty_hits 0) (le empty_hits 10)))\n"
                "        (if (lt empty_hits 10) (then (set empty_hits (add empty_hits 1)))))\n"
                "      ; Break inside (for ...)\n"
                "      (let_mut stopped 0)\n"
                "      (for j 0 10\n"
                "        (inv (and (ge stopped 0) (le stopped 10)))\n"
                "        (if (eq j 4) (then (set stopped j) (break))))\n"
                "      ; N-ary variadic (add ...) and (bor ...) including compile-time constant fold & runtime mix\n"
                "      (let c_sum (add 1 2 3 4 5))\n"
                "      (let c_enc (bor 0x8B000000 (shl 1 16) (shl 26 5) 3))\n"
                "      (let r_enc (bor 0xF9400000 (shl stopped 10) (shl 9 5) 0))\n"
                "      (let r_sum (add s empty_hits stopped c_sum))\n"
                "      (do (host io.write_i64 r_sum) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 c_enc) (host io.write_bytes \",\")\n"
                "          (host io.write_i64 r_enc) (host io.write_bytes \"\\n\"))\n"
                "      (ret 0))))\n",
                encoding="utf-8",
            )
            # Full Z3 verification of the Plate
            run_cmd([self.terrane, "verify", "erg_demo/main.trn.v.md", "--no-cache"], cwd=td_path)

            # Differential parity: Wasm (`runtime/wasm` + V8) == Native == LLVM IR
            erg_wasm = td_path / "erg_demo.wasm"
            run_cmd([self.terrane, "build", "erg_demo", "--no-cache", "-o", str(erg_wasm)], cwd=td_path)
            deno_bin = shutil.which("deno")
            if deno_bin:
                run_cmd(
                    [deno_bin, "eval", f"const b = await Deno.readFile({json.dumps(str(erg_wasm))}); new WebAssembly.Module(b);"],
                    cwd=self.repo_root,
                )
            wasm_out = run_cmd([self.terrane, "run", str(erg_wasm)], cwd=td_path).stdout.decode("utf-8").strip()

            erg_bin = td_path / ("erg_demo.exe" if IS_WINDOWS else "erg_demo_bin")
            run_cmd([self.terrane, "build", "erg_demo", "--native", "--no-cache", "-o", str(erg_bin)], cwd=td_path)
            nat_out = run_cmd([str(erg_bin)], cwd=td_path).stdout.decode("utf-8").strip()
            # s = sum_{i=0..7}(i+3) = 52; r_sum = 52 + 0 + 4 + 15 = 71
            # c_enc = 0x8B000000 | (1<<16) | (26<<5) | 3 = 2332099395
            # r_enc = 0xF9400000 | (4<<10) | (9<<5) | 0 = 4181725472
            expected = "71,2332099395,4181725472"
            assert wasm_out == expected and nat_out == expected, (wasm_out, nat_out, expected)

            # LLVM IR + cross-target native emission smoke
            erg_ll = td_path / "erg_demo.ll"
            run_cmd([self.terrane, "build", "erg_demo", "--target", "llvm", "--no-verify", "--no-cache", "-o", str(erg_ll)], cwd=td_path)
            ll_txt = erg_ll.read_text(encoding="utf-8")
            assert "icmp slt i64" in ll_txt and "or i64" in ll_txt, ll_txt[:400]
            for tgt, ext in (("linux-arm64", ".a64"), ("macos-arm64", ".macho"), ("windows-x86_64", ".exe")):
                out_x = td_path / f"erg_demo{ext}"
                run_cmd([self.terrane, "build", "erg_demo", "--target", tgt, "--no-verify", "--no-cache", "-o", str(out_x)], cwd=td_path)
                assert out_x.stat().st_size > 1024

            # 2. Must-reject: mutating `(for i ...)` counter via `(set i ...)` fails static check (E0202)
            bad_set = td_path / "bad_for_set.trn"
            bad_set.write_text(
                "(module bad_for_set\n"
                "  (fn f (params (val n i64)) (eff) (ret i64)\n"
                "    (body (for i 0 n (set i (add i 1))) (ret 0))))\n",
                encoding="utf-8",
            )
            r_set = run_cmd([self.terrane, "check", str(bad_set)], cwd=self.repo_root, expect_ok=False)
            assert r_set.returncode != 0, (r_set.stdout, r_set.stderr)

            # 3. Must-reject: out-of-bounds index inside `(for i 0 (len b) ...)` rejected by Z3
            bad_oob = td_path / "bad_for_oob.trn"
            bad_oob.write_text(
                "(module bad_for_oob\n"
                "  (fn f (params (mut b buf)) (eff) (ret unit)\n"
                "    (body (for i 0 (len b) (store b (add i 1) 0)) (ret unit))))\n",
                encoding="utf-8",
            )
            r_oob = run_cmd([self.terrane, "prove", str(bad_oob), "--no-cache"], cwd=self.repo_root, expect_ok=False)
            assert r_oob.returncode != 0 and b"buf_bounds" in (r_oob.stdout + r_oob.stderr), (r_oob.stdout, r_oob.stderr)

            # 4. Must-reject: N-ary `(add ...)` overflow on 3rd operand caught in Checked mode
            bad_ovf = td_path / "bad_nary_ovf.trn"
            bad_ovf.write_text(
                "(module bad_nary_ovf\n"
                "  (fn f (params (val x i64)) (eff) (req (ge x 0)) (ret i64)\n"
                "    (body (ret (add x 1 9223372036854775807)))))\n",
                encoding="utf-8",
            )
            r_ovf = run_cmd([self.terrane, "prove", str(bad_ovf), "--smt-mode", "checked", "--no-cache"], cwd=self.repo_root, expect_ok=False)
            assert r_ovf.returncode != 0 and b"add_no_overflow" in (r_ovf.stdout + r_ovf.stderr), (r_ovf.stdout, r_ovf.stderr)

            # 5. Oracle grammars include `for-stmt` / `for_stmt`
            g_gbnf = run_cmd([self.terrane, "oracle", "grammar", "--format", "gbnf", "--target", "trn"], cwd=self.repo_root).stdout.decode("utf-8")
            g_ebnf = run_cmd([self.terrane, "oracle", "grammar", "--format", "ebnf", "--target", "trn"], cwd=self.repo_root).stdout.decode("utf-8")
            assert "for-stmt ::=" in g_gbnf and "for_stmt        =" in g_ebnf

    def test_browser_wasm_js_handle_microkernel(self) -> None:
        """Suite #82: Browser Wasm Lowering Phase 1 (`js.*` Handle Micro-Kernel) —
        verifies compact JS micro-kernel & shim size budgets, capability denial of `js.*`
        under `Only: alloc`, free-list handle reuse (zero leak), JS exception capture,
        direct zero-base64 `Uint8Array` <-> `bytes` transfer, and pure-Terrane
        `file_pick_raw` / `file_save_raw` / `ws_send_bytes` in live V8."""
        br_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
        pwa_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "pwa.trn").read_text(encoding="utf-8")
        m_br = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', br_trn)
        m_dv = re.search(r'\(const DEVICE_BRIDGE_JS bytes "(.*)"\)', pwa_trn)
        assert m_br and m_dv
        bridge_js = m_br.group(1).replace('\\"', '"').replace("\\n", "\n")
        device_js = m_dv.group(1).replace('\\"', '"').replace("\\n", "\n")
        assert len(bridge_js) <= 4096, f"BRIDGE_SRC grew too large: {len(bridge_js)} B"
        assert len(device_js) <= 512, f"DEVICE_BRIDGE_JS grew too large: {len(device_js)} B"
        assert "dom.set_text" not in bridge_js and "rtcCreateOffer" not in device_js

        with tempfile.TemporaryDirectory(prefix="trn_js_uk_") as td:
            root = Path(td)
            shutil.copytree(self.repo_root / "plates" / "std", root / "plates" / "std")
            shutil.copytree(self.repo_root / "plates" / "ext" / "browser", root / "plates" / "ext" / "browser")

            # 1. Negative capability check: Only: alloc cannot invoke `js.*`
            bad = root / "plates" / "js_denied"
            (bad / ".trn").mkdir(parents=True)
            (bad / "_plate.trn.v.md").write_text("# js_denied\n\n## Permissions\n- Only: `alloc`\n", encoding="utf-8")
            (bad / "main.trn.v.md").write_text(
                "# js_denied/main\n\n## Behavior\n\n### `f() -> int`\n- Unchecked: `test fixture`\n",
                encoding="utf-8",
            )
            (bad / ".trn" / "main.trn").write_text(
                "(module js_denied/main\n"
                "  (fn f (params) (eff dom) (ret i64) (body (ret (host js.obj)))))\n",
                encoding="utf-8",
            )
            r_deny = run_cmd([self.terrane, "verify", "plates/js_denied/main.trn.v.md"], cwd=root, expect_ok=False)
            assert r_deny.returncode != 0, "expected Only: alloc module using js.obj to be rejected"

            # 2. Full micro-kernel + direct raw bytes + handle reuse + raw device APIs fixture
            demo = root / "plates" / "js_uk_demo"
            (demo / ".trn").mkdir(parents=True)
            (demo / "_plate.trn.v.md").write_text(
                "# js_uk_demo\n\n"
                "## Permissions\n- Only: `alloc, dom`\n\n"
                "## Entrypoint\n- `main::mount`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Memory: <= 512 KB\n- Fuel: <= 500,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (demo / "main.trn.v.md").write_text(
                "# js_uk_demo/main\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Behavior\n\n"
                "### `check_handle_reuse() -> int`\n- Unchecked: `test fixture`\n\n"
                "### `roundtrip_raw(raw: bytes) -> bytes`\n- Unchecked: `test fixture`\n\n"
                "### `check_js_throw() -> bytes`\n- Unchecked: `test fixture`\n\n"
                "### `mount() -> unit`\n- Unchecked: `test fixture`\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "main.trn").write_text(
                "(module js_uk_demo/main\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use ext/browser/js as js)\n"
                "  (use ext/browser/dom as dom)\n"
                "  (use ext/browser/device as dev)\n"
                "  (fn check_handle_reuse (params) (eff dom) (ret i64)\n"
                "    (body\n"
                "      (let_mut max_h 0)\n"
                "      (for i 0 500\n"
                "        (let o (call js::obj))\n"
                "        (if (gt o max_h) (then (set max_h o)))\n"
                "        (do (call js::drop o)))\n"
                "      (ret max_h)))\n"
                "  (fn roundtrip_raw (params (ref raw bytes)) (eff dom) (ret bytes)\n"
                "    (body\n"
                "      (let u8 (call js::bytes_u8 raw))\n"
                "      (let fn_h (call js::get js::JS_CAPS \"xorBytes\"))\n"
                "      (let res (call js::call1 fn_h \"\" u8))\n"
                "      (do (call js::drop fn_h))\n"
                "      (do (call js::drop u8))\n"
                "      (ret (call js::to_bytes_drop res))))\n"
                "  (fn check_js_throw (params) (eff dom) (ret bytes)\n"
                "    (body\n"
                "      (let fn_h (call js::get js::JS_CAPS \"boom\"))\n"
                "      (let r (call js::call0 fn_h \"\"))\n"
                "      (do (call js::drop fn_h))\n"
                "      (if (call js::is_err r) (then (ret (call js::last_err))))\n"
                "      (do (call js::drop r))\n"
                "      (ret \"no-error\")))\n"
                "  (fn mount (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let on_ws (lambda dom::JsCallback (cap) (params (ref ev bytes)) (ret \"\")))\n"
                "      (let _w (call dev::ws_connect \"/raw\" on_ws))\n"
                "      (let _sb (call dev::ws_send_bytes \"\\x00\\x7f\\x80\\xff\"))\n"
                "      (let on_raw (lambda dev::FileRawCallback (cap) (params (ref nm bytes) (ref mm bytes) (ref dat bytes))\n"
                "                    (let _sv (call dev::file_save_raw nm mm dat))\n"
                "                    (let out (call sb::str_buf_new 64))\n"
                "                    (do (call sb::str_buf_push_bytes out nm))\n"
                "                    (do (call sb::str_buf_push_u8 out 58))\n"
                "                    (do (call sb::str_buf_push_i64 out (len dat)))\n"
                "                    (do (call dom::set_text \"#raw-out\" (call sb::str_buf_finish out)))\n"
                "                    (ret unit)))\n"
                "      (let _fp (call dev::file_pick_raw \"*/*\" on_raw))\n"
                "      (ret unit)))\n"
                ")\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "verify", "plates/js_uk_demo/main.trn.v.md"], cwd=root)
            wasm_out = root / "js_uk_demo.wasm"
            run_cmd([self.terrane, "build", "plates/js_uk_demo", "--no-cache", "-o", str(wasm_out)], cwd=root)

            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                harness = root / "uk_test.mjs"
                harness.write_text(
                    "import fs from 'node:fs';\n"
                    "const rawEl = { textContent: '' };\n"
                    "const sentBin = [], savedBlobs = [], downloads = [];\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.location = { protocol: 'http:', host: 'localhost', origin: 'http://localhost', href: 'http://localhost/' };\n"
                    "globalThis.document = {\n"
                    "  querySelector: s => s === '#raw-out' ? rawEl : null,\n"
                    "  body: { appendChild() {} },\n"
                    "  createElement: tag => ({ tag, style: {}, click() { if (tag === 'a') downloads.push(this.download); }, remove() {} }),\n"
                    "};\n"
                    "globalThis.Blob = class MockBlob { constructor(parts, opts) { savedBlobs.push({ u8: parts[0], type: opts.type }); } };\n"
                    "globalThis.URL.createObjectURL = () => 'blob:raw';\n"
                    "globalThis.URL.revokeObjectURL = () => {};\n"
                    "globalThis.WebSocket = class MockWS { constructor() { this.readyState = 1; } send(d) { sentBin.push(d); } close() {} };\n"
                    "globalThis.showOpenFilePicker = async () => [{ getFile: async () => ({ name: 'bin.dat', type: 'application/octet-stream', size: 6, arrayBuffer: async () => new Uint8Array([0, 1, 127, 128, 254, 255]).buffer }) }];\n"
                    f"{bridge_js}\n"
                    f"{device_js}\n"
                    f"const wasmBytes = new Uint8Array(fs.readFileSync({json.dumps(str(wasm_out))}));\n"
                    "const mod = await window.TerraneWasm.load(wasmBytes, {\n"
                    "  js: {\n"
                    "    ...window.TerraneDevice.createBridge(),\n"
                    "    xorBytes: u8 => u8.map(b => b ^ 0x55),\n"
                    "    boom: () => { throw new Error('expected-js-boom'); },\n"
                    "  }\n"
                    "});\n"
                    "await new Promise(r => setTimeout(r, 20));\n"
                    "const maxH = mod.callI64('check_handle_reuse');\n"
                    "if (maxH > 32) throw new Error('handle leak: maxH=' + maxH);\n"
                    "const rt = mod.callBytes('roundtrip_raw', new Uint8Array([0, 1, 127, 128, 254, 255]));\n"
                    "const exp = [0x55, 0x54, 0x2a, 0xd5, 0xab, 0xaa];\n"
                    "if (rt.length !== 6 || exp.some((v, i) => rt[i] !== v)) throw new Error('bad raw roundtrip: ' + Array.from(rt));\n"
                    "const errMsg = mod.callText('check_js_throw');\n"
                    "if (errMsg !== 'expected-js-boom') throw new Error('bad js throw: ' + errMsg);\n"
                    "if (sentBin.length !== 1 || !(sentBin[0] instanceof Uint8Array) || Array.from(sentBin[0]).join(',') !== '0,127,128,255') throw new Error('bad ws_send_bytes');\n"
                    "if (rawEl.textContent !== 'bin.dat:6') throw new Error('bad file_pick_raw: ' + rawEl.textContent);\n"
                    "if (savedBlobs.length !== 1 || Array.from(savedBlobs[0].u8).join(',') !== '0,1,127,128,254,255' || downloads[0] !== 'bin.dat') throw new Error('bad file_save_raw');\n"
                    "console.log('JS_MICROKERNEL_V8_OK');\n",
                    encoding="utf-8",
                )
                cmd = [js_rt, str(harness)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(harness)]
                jres = run_cmd(cmd, cwd=root)
                assert jres.stdout.strip() == b"JS_MICROKERNEL_V8_OK", f"micro-kernel V8 test failed: {jres.stdout!r} {jres.stderr!r}"

    def test_browser_wasm_client_dir_and_at_wasm_bundling(self) -> None:
        """Suite #83: Browser Wasm Lowering Phase 2 — compile-time client/<name>.trn.v.md auto-bundling,
        @wasm(...) Pave directive, strict-CSP zero-inline-script WebAssembly.instantiateStreaming boot module,
        intra-plate sibling sharing, and compile-time must-reject validation."""
        import urllib.request

        # 1. Verify ext/browser/bridge::boot_module_js() and tools/plate_link/client_build::TERRANE_BOOT_MJS match byte-for-byte
        br_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
        cb_trn = (self.repo_root / "plates" / "tools" / "plate_link" / ".trn" / "client_build.trn").read_text(encoding="utf-8")
        m_bs = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', br_trn)
        m_bt = re.search(r'\(const BOOT_TRAILER bytes "(.*)"\)', br_trn)
        m_cb = re.search(r'\(const TERRANE_BOOT_MJS bytes "(.*)"\)', cb_trn)
        assert m_bs and m_bt and m_cb, "missing BRIDGE_SRC / BOOT_TRAILER / TERRANE_BOOT_MJS constants"
        def _unesc(s: str) -> str:
            return s.replace('\\"', '"').replace("\\n", "\n")
        boot_from_bridge = _unesc(m_bs.group(1)) + _unesc(m_bt.group(1))
        boot_from_tools = _unesc(m_cb.group(1))
        assert boot_from_bridge == boot_from_tools, (
            f"TERRANE_BOOT_MJS in client_build.trn drifted from ext/browser/bridge::boot_module_js() "
            f"({len(boot_from_tools)} B vs {len(boot_from_bridge)} B)"
        )
        assert "WebAssembly.instantiateStreaming" in boot_from_tools
        assert "export const load=" in boot_from_tools

        with tempfile.TemporaryDirectory(prefix="trn_client_bundle_") as td:
            root = Path(td)
            # Symlink std & ext plates for clean scratch workspace resolution
            plates_root = root / "plates"
            plates_root.mkdir()
            os.symlink(self.repo_root / "plates" / "std", plates_root / "std")
            os.symlink(self.repo_root / "plates" / "ext", plates_root / "ext")

            demo = plates_root / "csp_demo"
            (demo / ".trn").mkdir(parents=True)
            (demo / "client" / ".trn").mkdir(parents=True)
            (demo / "views").mkdir(parents=True)

            # Intentionally NO `## Assets` section — client/ auto-synthesizes csp_demo/assets under /static/
            (demo / "_plate.trn.v.md").write_text(
                "# csp_demo\n\n"
                "## Permissions\n"
                "- Only: `alloc, dom, net, io`\n\n"
                "## Entrypoint\n"
                "- `main::main`\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `std/http` (allow: `alloc, net`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Limits\n"
                "- Wasm size: <= 64 KB\n"
                "- Memory: <= 1024 KB\n"
                "- Fuel: <= 2,000,000\n"
                "- Overflow: checked\n",
                encoding="utf-8",
            )
            # Pure shared sibling module imported by client/counter.trn.v.md
            (demo / "math.trn.v.md").write_text(
                "# csp_demo/math\n\n"
                "## Permissions\n- Only: `pure`\n\n"
                "## Behavior\n\n"
                "### `answer(x: int) -> int`\n"
                "- Given `x >= 0 and x <= 1000`\n"
                "- Returns `result == x + 40`\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "math.trn").write_text(
                "(module csp_demo/math\n"
                "  (fn answer (params (val x i64)) (eff) (ret i64)\n"
                "    (req (and (ge x 0) (le x 1000)))\n"
                "    (ens (eq result (add x 40)))\n"
                "    (body (ret (add x 40)))))\n",
                encoding="utf-8",
            )
            # Browser client module under client/ sharing csp_demo/math
            (demo / "client" / "counter.trn.v.md").write_text(
                "# csp_demo/client/counter\n\n"
                "## Permissions\n- Only: `alloc, dom`\n\n"
                "## Dependencies\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Behavior\n\n"
                "### `mount() -> unit`\n"
                "- Unchecked: `browser DOM entrypoint`\n",
                encoding="utf-8",
            )
            (demo / "client" / ".trn" / "counter.trn").write_text(
                "(module csp_demo/client/counter\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use ext/browser/dom as dom)\n"
                "  (use csp_demo/math as m)\n"
                "  (fn mount (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let n (call m::answer 2))\n"
                "      (let out (call sb::str_buf_new 32))\n"
                "      (do (call sb::str_buf_push_bytes out \"ans=\"))\n"
                "      (do (call sb::str_buf_push_i64 out n))\n"
                "      (do (call dom::set_text \"#out\" (call sb::str_buf_finish out)))\n"
                "      (ret unit))))\n",
                encoding="utf-8",
            )
            # Zero-inline-script strict-CSP view with @wasm('counter')
            (demo / "views" / "index.html").write_text(
                "<!DOCTYPE html>\n"
                "<html><body>\n"
                "<div id=\"out\">loading</div>\n"
                "@wasm('counter')\n"
                "</body></html>\n",
                encoding="utf-8",
            )
            (demo / "main.trn.v.md").write_text(
                "# csp_demo/main\n\n"
                "## Dependencies\n"
                "- `std/core` (allow: `pure`)\n"
                "- `std/alloc` (allow: `alloc`)\n"
                "- `std/http` (allow: `alloc, net`)\n\n"
                "## Behavior\n\n"
                "### `main() -> unit`\n"
                "- Unchecked: `test server entrypoint`\n",
                encoding="utf-8",
            )
            (demo / ".trn" / "main.trn").write_text(
                "(module csp_demo/main\n"
                "  (use std/core/slice as sl)\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use std/http/serve as srv)\n"
                "  (use std/http/server as hs)\n"
                "  (use csp_demo/assets as assets)\n"
                "  (use csp_demo/views/index as index_view)\n"
                "  (fn handle (params (ref target bytes) (ref hdrs bytes)) (eff alloc) (ret bytes)\n"
                "    (body\n"
                "      (if (call sl::bytes_eq target \"/\")\n"
                "        (then (ret (call hs::ok_html (call index_view::render)))))\n"
                "      (if (call sl::starts_with target \"/static/\")\n"
                "        (then (ret (call assets::serve target hdrs))))\n"
                "      (ret (call hs::not_found \"nope\"))))\n"
                "  (fn main (params) (eff alloc net io) (ret unit)\n"
                "    (body\n"
                "      (let packed (call srv::listen \"127.0.0.1\" 0))\n"
                "      (let lfd (call srv::listener_fd packed))\n"
                "      (let port (call srv::listener_port packed))\n"
                "      (let out (call sb::str_buf_new 32))\n"
                "      (do (call sb::str_buf_push_bytes out \"PORT=\"))\n"
                "      (do (call sb::str_buf_push_i64 out port))\n"
                "      (do (call sb::str_buf_push_u8 out 10))\n"
                "      (do (host io.write_bytes (call sb::str_buf_finish out)))\n"
                "      (let_mut i 0)\n"
                "      (while (inv (and (ge i 0) (le i 8))) (decreases (sub 8 i)) (lt i 8)\n"
                "        (let cfd (call srv::accept lfd))\n"
                "        (if (ge cfd 0)\n"
                "          (then\n"
                "            (let req (call srv::read_request cfd \"\"))\n"
                "            (if (get req ok)\n"
                "              (then\n"
                "                (let env_resp (call handle (get req target) (get req headers)))\n"
                "                (let _w (call srv::write_envelope cfd env_resp false))))\n"
                "            (do (call srv::close cfd))))\n"
                "        (set i (add i 1)))\n"
                "      (do (call srv::close lfd))\n"
                "      (ret unit))))\n",
                encoding="utf-8",
            )

            # 2. Verify entire Plate from clean state (auto-builds client/counter.wasm + terrane.boot.mjs)
            rv = run_cmd([self.terrane, "verify", "plates/csp_demo"], cwd=root)
            assert b"verify dir ok: 3/3" in rv.stdout, f"csp_demo verify failed:\n{rv.stdout}\n{rv.stderr}"
            built_wasm = demo / ".trn" / "build" / "client" / "counter.wasm"
            built_boot = demo / ".trn" / "build" / "client" / "terrane.boot.mjs"
            assert built_wasm.exists() and built_boot.exists()
            assert built_boot.read_text(encoding="utf-8") == boot_from_tools

            # 3. Build standalone native server binary & test live HTTP + CSP + ETag + V8 instantiateStreaming
            bin_path = root / exe("csp_demo")
            run_cmd([self.terrane, "build", "plates/csp_demo", "--native", "-o", str(bin_path)], cwd=root)

            srv = subprocess.Popen([str(bin_path)], cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                assert srv.stdout is not None
                banner = srv.stdout.readline().decode("utf-8", "replace").strip()
                assert banner.startswith("PORT="), f"unexpected banner: {banner!r}"
                port = int(banner.split("=", 1)[1])

                with urllib.request.urlopen(f"http://127.0.0.1:{port}/", timeout=2.0) as r:
                    html = r.read().decode("utf-8")
                assert html, "csp_demo server did not respond"

                # Zero inline <script> blocks: only the single external module tag
                assert "<script>" not in html and "<script " in html
                scripts = re.findall(r"<script[^>]*>.*?</script>", html, re.S)
                assert len(scripts) == 1, f"expected exactly 1 strict-CSP <script> tag, got {scripts!r}"
                m = re.match(
                    r'^<script type="module" src="(/static/terrane\.boot\.[0-9a-f]{8}\.mjs)" '
                    r'data-wasm="(/static/counter\.[0-9a-f]{8}\.wasm)"></script>$',
                    scripts[0],
                )
                assert m is not None, f"unexpected @wasm script tag: {scripts[0]!r}"
                boot_url, wasm_url = m.group(1), m.group(2)

                with urllib.request.urlopen(f"http://127.0.0.1:{port}{boot_url}", timeout=2.0) as r:
                    assert "javascript" in r.headers.get("Content-Type", "")
                    assert "immutable" in r.headers.get("Cache-Control", "")
                    boot_bytes = r.read()
                    assert boot_bytes.decode("utf-8") == boot_from_tools

                with urllib.request.urlopen(f"http://127.0.0.1:{port}{wasm_url}", timeout=2.0) as r:
                    assert r.headers.get("Content-Type") == "application/wasm"
                    assert "immutable" in r.headers.get("Cache-Control", "")
                    etag = r.headers.get("ETag", "")
                    assert etag
                    wasm_bytes = r.read()
                    assert wasm_bytes == built_wasm.read_bytes()

                # Verify 304 Not Modified on If-None-Match
                req_304 = urllib.request.Request(
                    f"http://127.0.0.1:{port}{wasm_url}", headers={"If-None-Match": etag}
                )
                try:
                    urllib.request.urlopen(req_304, timeout=2.0)
                    raise AssertionError("expected 304 Not Modified")
                except urllib.error.HTTPError as e:
                    assert e.code == 304, f"expected 304, got {e.code}"
            finally:
                srv.terminate()
                try:
                    srv.wait(timeout=3.0)
                except subprocess.TimeoutExpired:
                    srv.kill()

            # 4. Execute fetched terrane.boot.<h8>.mjs live in V8 via WebAssembly.instantiateStreaming!
            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                boot_file = root / "terrane.boot.mjs"
                boot_file.write_bytes(boot_bytes)
                wasm_file = root / "counter.wasm"
                wasm_file.write_bytes(wasm_bytes)
                v8_driver = root / "boot_esm_v8.mjs"
                v8_driver.write_text(
                    "import fs from 'node:fs';\n"
                    f"const wasmBuf = fs.readFileSync({json.dumps(str(wasm_file))});\n"
                    "let streamingCalled = false;\n"
                    "const origStream = WebAssembly.instantiateStreaming;\n"
                    "WebAssembly.instantiateStreaming = async (src, imp) => {\n"
                    "  streamingCalled = true;\n"
                    "  const resp = await src;\n"
                    "  return WebAssembly.instantiate(await resp.arrayBuffer(), imp);\n"
                    "};\n"
                    "const outEl = { textContent: 'loading' };\n"
                    "const scriptTag = {\n"
                    "  dataset: { wasm: '/static/counter.wasm' },\n"
                    "  getAttribute(k) { return k === 'data-wasm' ? '/static/counter.wasm' : null; },\n"
                    "};\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.document = {\n"
                    "  querySelector: s => s === '#out' ? outEl : null,\n"
                    "  querySelectorAll: s => s.includes('data-wasm') ? [scriptTag] : [],\n"
                    "};\n"
                    "globalThis.fetch = async (u) => new Response(wasmBuf, { status: 200, headers: { 'Content-Type': 'application/wasm' } });\n"
                    f"await import({json.dumps(boot_file.as_uri())});\n"
                    "await new Promise(r => setTimeout(r, 30));\n"
                    "if (!streamingCalled) throw new Error('WebAssembly.instantiateStreaming was not called');\n"
                    "if (outEl.textContent !== 'ans=42') throw new Error('expected ans=42, got ' + outEl.textContent);\n"
                    "if (scriptTag.__tb !== 1) throw new Error('missing scriptTag.__tb === 1');\n"
                    "console.log('BOOT_ESM_STREAMING_OK');\n",
                    encoding="utf-8",
                )
                cmd = [js_rt, str(v8_driver)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(v8_driver)]
                jr = run_cmd(cmd, cwd=root)
                assert jr.stdout.strip() == b"BOOT_ESM_STREAMING_OK", f"boot ESM V8 test failed: {jr.stdout!r} {jr.stderr!r}"

            # 5. Compile-time must-reject checks for @wasm(...)
            idx_view = demo / "views" / "index.html"
            for bad_dir, expect_sub in (
                ("@wasm('missing')", b"client/missing.trn.v.md"),
                ("@wasm('counter', bridge='alert(1)')", b"invalid @wasm bridge path"),
                ("@wasm('counter', evil='1')", b"@wasm"),
            ):
                idx_view.write_text(f"<html><body>{bad_dir}</body></html>\n", encoding="utf-8")
                rb = run_cmd([self.terrane, "verify", "plates/csp_demo/main.trn.v.md"], cwd=root, expect_ok=False)
                assert rb.returncode != 0, f"expected {bad_dir!r} to fail compile-time validation"
                combined = rb.stdout + rb.stderr
                assert expect_sub in combined, f"expected {expect_sub!r} in output for {bad_dir!r}, got:\n{combined.decode('utf-8', 'replace')}"

    def test_browser_wasm_web_platform_api_suite(self) -> None:
        """Suite #84: Browser Wasm Lowering Phase 3 — typed zero-JS ext/browser/{storage,graphics,media,net,ux,sec}
        Web Platform API suite, pay-for-what-you-import tree-shaking, and live V8 execution (including real crypto.subtle)."""
        r_ver = run_cmd([self.terrane, "verify", "plates/ext/browser"], cwd=self.repo_root)
        assert b"verify dir ok: 11/11" in r_ver.stdout, f"ext/browser verify failed:\n{r_ver.stdout}\n{r_ver.stderr}"

        br_trn = (self.repo_root / "plates" / "ext" / "browser" / ".trn" / "bridge.trn").read_text(encoding="utf-8")
        m_bs = re.search(r'\(const BRIDGE_SRC bytes "(.*)"\)', br_trn)
        assert m_bs
        bridge_js = m_bs.group(1).replace('\\"', '"').replace("\\n", "\n")

        with tempfile.TemporaryDirectory(prefix="trn_web_apis_") as td:
            root = Path(td)
            plates_root = root / "plates"
            plates_root.mkdir()
            os.symlink(self.repo_root / "plates" / "std", plates_root / "std")
            os.symlink(self.repo_root / "plates" / "ext", plates_root / "ext")

            # 1. Tree-shaking check: a storage-only app pays < 4 KB Wasm and includes zero WebGL/WebCrypto/Bluetooth bytes
            tiny = plates_root / "tiny_store"
            (tiny / ".trn").mkdir(parents=True)
            (tiny / "_plate.trn.v.md").write_text(
                "# tiny_store\n\n## Permissions\n- Only: `alloc, dom`\n\n## Dependencies\n- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Limits\n- Wasm size: <= 8 KB\n- Memory: <= 256 KB\n- Fuel: <= 100,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (tiny / "main.trn.v.md").write_text(
                "# tiny_store/main\n\n## Dependencies\n- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Behavior\n\n### `save_and_read(k: bytes, v: bytes) -> bytes`\n- Unchecked: `tree-shake fixture`\n",
                encoding="utf-8",
            )
            (tiny / ".trn" / "main.trn").write_text(
                "(module tiny_store/main\n"
                "  (use ext/browser/storage as st)\n"
                "  (fn save_and_read (params (ref k bytes) (ref v bytes)) (eff dom) (ret bytes)\n"
                "    (body (let _ok (call st::local_set k v)) (ret (call st::local_get k)))))\n",
                encoding="utf-8",
            )
            tiny_wasm = root / "tiny_store.wasm"
            run_cmd([self.terrane, "emit", "plates/tiny_store/main.trn.v.md", "-o", str(tiny_wasm), "--no-cache"], cwd=root)
            tw_bytes = tiny_wasm.read_bytes()
            assert len(tw_bytes) < 4096, f"storage-only wasm too large (tree-shaking regression): {len(tw_bytes)} B"
            for forbidden in (b"WebGL", b"requestAdapter", b"AudioContext", b"MediaRecorder", b"bluetooth", b"AES-GCM"):
                assert forbidden not in tw_bytes, f"unused Web API string {forbidden!r} leaked into tiny_store.wasm"

            # 2. Full 6-module Web Platform API fixture compiled to Wasm & executed live in V8
            full = plates_root / "web_apis_demo"
            (full / ".trn").mkdir(parents=True)
            (full / "_plate.trn.v.md").write_text(
                "# web_apis_demo\n\n## Permissions\n- Only: `alloc, dom`\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Limits\n- Wasm size: <= 64 KB\n- Memory: <= 512 KB\n- Fuel: <= 2,000,000\n- Overflow: checked\n",
                encoding="utf-8",
            )
            (full / "main.trn.v.md").write_text(
                "# web_apis_demo/main\n\n"
                "## Dependencies\n- `std/core` (allow: `pure`)\n- `std/alloc` (allow: `alloc`)\n- `ext/browser` (allow: `alloc, dom`)\n\n"
                "## Behavior\n\n"
                "### `run_storage() -> unit`\n- Unchecked: `V8 storage fixture`\n\n"
                "### `run_graphics() -> unit`\n- Unchecked: `V8 graphics fixture`\n\n"
                "### `run_media() -> unit`\n- Unchecked: `V8 media fixture`\n\n"
                "### `run_net() -> unit`\n- Unchecked: `V8 net fixture`\n\n"
                "### `run_ux() -> unit`\n- Unchecked: `V8 ux fixture`\n\n"
                "### `run_sec() -> unit`\n- Unchecked: `V8 sec fixture`\n",
                encoding="utf-8",
            )
            (full / ".trn" / "main.trn").write_text(
                "(module web_apis_demo/main\n"
                "  (use std/alloc/str_buf as sb)\n"
                "  (use ext/browser/js as js)\n"
                "  (use ext/browser/storage as st)\n"
                "  (use ext/browser/graphics as gfx)\n"
                "  (use ext/browser/media as med)\n"
                "  (use ext/browser/net as net)\n"
                "  (use ext/browser/ux as ux)\n"
                "  (use ext/browser/sec as sec)\n"
                "  (fn rec (params (ref k bytes) (ref v bytes)) (eff dom) (ret unit)\n"
                "    (body (let o (call js::get js::JS_CAPS \"out\")) (do (call js::set_str o k v)) (do (call js::drop o)) (ret unit)))\n"
                "  (fn rec_b (params (ref k bytes) (ref b bytes)) (eff dom) (ret unit)\n"
                "    (body (let o (call js::get js::JS_CAPS \"out\")) (let h (call js::bytes_u8 b)) (do (call js::set o k h)) (do (call js::drop h)) (do (call js::drop o)) (ret unit)))\n"
                "  (fn run_storage (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let _s1 (call st::local_set \"theme\" \"dark\"))\n"
                "      (do (call rec \"ls\" (call st::local_get \"theme\")))\n"
                "      (let _s2 (call st::session_set \"tab\" \"t1\"))\n"
                "      (do (call rec \"ss\" (call st::session_get \"tab\")))\n"
                "      (let _io (call st::idb_open \"appdb\" 1 \"kv\" (lambda js::HandleCallback (cap) (params (val db i64))\n"
                "        (let _ip (call st::idb_put db \"kv\" \"k1\" \"v1\" (lambda js::TextCallback (cap (db i64)) (params (ref _r bytes))\n"
                "          (let _ig (call st::idb_get db \"kv\" \"k1\" (lambda js::TextCallback (cap (db i64)) (params (ref val bytes))\n"
                "            (do (call rec \"idb\" val))\n"
                "            (do (call st::idb_close db))\n"
                "            (ret unit))))\n"
                "          (ret unit))))\n"
                "        (ret unit))))\n"
                "      (let _ow (call st::opfs_write \"bin.dat\" \"\\x00\\x2a\\xff\" (lambda js::TextCallback (cap) (params (ref _w bytes))\n"
                "        (let _or (call st::opfs_read \"bin.dat\" (lambda js::BytesCallback (cap) (params (ref dat bytes))\n"
                "          (do (call rec_b \"opfs\" dat))\n"
                "          (ret unit))))\n"
                "        (ret unit))))\n"
                "      (let _cp (call st::cache_put \"v1\" \"/a\" \"cached-a\" \"text/plain\" (lambda js::TextCallback (cap) (params (ref _r bytes))\n"
                "        (let _cm (call st::cache_match \"v1\" \"/a\" (lambda js::TextCallback (cap) (params (ref txt bytes))\n"
                "          (do (call rec \"cache\" txt)) (ret unit))))\n"
                "        (ret unit))))\n"
                "      (let ch (call st::bc_open \"sync\"))\n"
                "      (do (call st::bc_on_message ch (lambda js::TextCallback (cap) (params (ref m bytes)) (do (call rec \"bc\" m)) (ret unit))))\n"
                "      (let _bp (call st::bc_post ch \"ping-tab\"))\n"
                "      (do (call st::bc_close ch))\n"
                "      (let _lk (call st::lock_request \"job1\" (lambda js::TextCallback (cap) (params (ref nm bytes)) (do (call rec \"lock\" nm)) (ret unit))))\n"
                "      (ret unit)))\n"
                "  (fn run_graphics (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let c2d (call gfx::canvas_2d \"#cv\"))\n"
                "      (do (call gfx::ctx_fill_style c2d \"#0f0\"))\n"
                "      (do (call gfx::ctx_fill_rect c2d 1 2 3 4))\n"
                "      (do (call gfx::ctx_arc c2d 10 10 5 \"0\" \"6.28\"))\n"
                "      (let _pr (call gfx::ctx_put_rgba c2d 0 0 1 1 \"\\x0a\\x14\\x1e\\xff\"))\n"
                "      (do (call rec_b \"rgba\" (call gfx::ctx_get_rgba c2d 0 0 1 1)))\n"
                "      (do (call js::drop c2d))\n"
                "      (let osc (call gfx::offscreen_new 64 64))\n"
                "      (let o2d (call gfx::offscreen_2d osc))\n"
                "      (do (call js::drop o2d)) (do (call js::drop osc))\n"
                "      (let gl (call gfx::canvas_webgl \"#gl\" true))\n"
                "      (do (call gfx::gl_viewport gl 0 0 320 240))\n"
                "      (do (call gfx::gl_clear_color gl \"0.1\" \"0.2\" \"0.3\" \"1.0\"))\n"
                "      (do (call gfx::gl_clear gl 16384))\n"
                "      (let vs (call gfx::gl_compile_shader gl 35633 \"void main(){}\"))\n"
                "      (let fs (call gfx::gl_compile_shader gl 35632 \"void main(){}\"))\n"
                "      (let prg (call gfx::gl_link_program gl vs fs))\n"
                "      (do (call gfx::gl_use_program gl prg))\n"
                "      (do (call gfx::gl_draw_arrays gl 4 0 3))\n"
                "      (do (call js::drop prg)) (do (call js::drop fs)) (do (call js::drop vs)) (do (call js::drop gl))\n"
                "      (if (call gfx::gpu_supported)\n"
                "        (then (let _ga (call gfx::gpu_request_adapter (lambda js::HandleCallback (cap) (params (val ad i64))\n"
                "          (let _gd (call gfx::gpu_request_device ad (lambda js::HandleCallback (cap (ad i64)) (params (val dev i64))\n"
                "            (do (call rec \"gpu\" (call js::get_str dev \"label\")))\n"
                "            (do (call js::drop dev)) (do (call js::drop ad))\n"
                "            (ret unit))))\n"
                "          (ret unit))))))\n"
                "      (let _fe (call gfx::fullscreen_enter \"#cv\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"fs\" r)) (ret unit))))\n"
                "      (let _pe (call gfx::pip_enter \"#vid\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"pip\" r)) (ret unit))))\n"
                "      (let _wl (call gfx::wake_lock_request (lambda js::HandleCallback (cap) (params (val s i64))\n"
                "        (do (call rec \"wl\" (call js::get_str s \"type\")))\n"
                "        (do (call gfx::wake_lock_release s))\n"
                "        (ret unit))))\n"
                "      (ret unit)))\n"
                "  (fn run_media (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let ac (call med::audio_ctx_new))\n"
                "      (let _bp (call med::audio_beep ac \"sine\" \"440\" \"0.2\" \"0.1\"))\n"
                "      (let _aw (call med::audio_worklet_add_module ac \"/proc.js\" (lambda js::TextCallback (cap (ac i64)) (params (ref r bytes))\n"
                "        (let nd (call med::audio_worklet_node ac \"synth\"))\n"
                "        (do (call rec \"aw\" r))\n"
                "        (do (call js::drop nd)) (do (call med::audio_ctx_close ac))\n"
                "        (ret unit))))\n"
                "      (let _sp (call med::speech_speak \"hi\" \"en-US\" \"1.0\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"tts\" r)) (ret unit))))\n"
                "      (let stt (call med::speech_listen \"en-US\" (lambda js::TextCallback (cap) (params (ref t bytes)) (do (call rec \"stt\" t)) (ret unit))))\n"
                "      (do (call med::speech_stop stt))\n"
                "      (let _en (call med::media_enumerate_devices (lambda js::TextCallback (cap) (params (ref ls bytes)) (do (call rec \"devs\" ls)) (ret unit))))\n"
                "      (let _dm (call med::display_media_start \"#vid\" true (lambda js::HandleCallback (cap) (params (val stm i64))\n"
                "        (let mr (call med::recorder_start stm \"video/webm\" 100\n"
                "          (lambda js::BytesCallback (cap) (params (ref ch bytes)) (do (call rec_b \"rec_ch\" ch)) (ret unit))\n"
                "          (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"rec_st\" s)) (ret unit))))\n"
                "        (do (call med::recorder_stop mr))\n"
                "        (do (call med::stream_stop stm))\n"
                "        (ret unit))))\n"
                "      (if (call med::webcodecs_supported)\n"
                "        (then\n"
                "          (let ve (call med::video_encoder_new\n"
                "            (lambda js::HandleCallback (cap) (params (val c i64)) (do (call js::drop c)) (ret unit))\n"
                "            (lambda js::TextCallback (cap) (params (ref _e bytes)) (ret unit))))\n"
                "          (let _cf (call med::codec_configure ve \"{\\\"codec\\\":\\\"vp8\\\"}\"))\n"
                "          (do (call rec \"wc\" (select _cf \"ok\" \"bad\")))\n"
                "          (do (call med::codec_close ve))))\n"
                "      (ret unit)))\n"
                "  (fn run_net (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (let ac (call net::abort_controller_new))\n"
                "      (let _fx (call net::fetch_ex \"POST\" \"/api\" \"{\\\"X-T\\\":\\\"1\\\"}\" \"hi\" ac (lambda net::FetchBytesCallback (cap) (params (val st i64) (ref b bytes))\n"
                "        (let out (call sb::str_buf_new 32))\n"
                "        (do (call sb::str_buf_push_i64 out st)) (do (call sb::str_buf_push_u8 out 58)) (do (call sb::str_buf_push_bytes out b))\n"
                "        (do (call rec \"fex\" (call sb::str_buf_finish out)))\n"
                "        (ret unit))))\n"
                "      (do (call net::abort_cancel ac))\n"
                "      (let _fs (call net::fetch_stream \"/stream\" 0\n"
                "        (lambda js::BytesCallback (cap) (params (ref ch bytes)) (do (call rec_b \"fstr_last\" ch)) (ret unit))\n"
                "        (lambda js::TextCallback (cap) (params (ref d bytes)) (do (call rec \"fstr_done\" d)) (ret unit))))\n"
                "      (let _sb (call net::send_beacon \"/b\" \"ok\"))\n"
                "      (do (call rec \"beacon\" (select _sb \"1\" \"0\")))\n"
                "      (let ws (call net::ws_open \"wss://peer/1\"))\n"
                "      (do (call net::ws_on_message ws\n"
                "        (lambda js::TextCallback (cap) (params (ref t bytes)) (do (call rec \"ws_t\" t)) (ret unit))\n"
                "        (lambda js::BytesCallback (cap) (params (ref b bytes)) (do (call rec_b \"ws_b\" b)) (ret unit))))\n"
                "      (let _wt (call net::ws_send_text ws \"hello\"))\n"
                "      (let _wb (call net::ws_send_bin ws \"\\x01\\x02\"))\n"
                "      (do (call net::ws_shutdown ws))\n"
                "      (let pc (call js::get js::JS_CAPS \"mockPC\"))\n"
                "      (let dc (call net::rtc_create_dc pc \"data\" true))\n"
                "      (do (call net::dc_on_message dc\n"
                "        (lambda js::TextCallback (cap) (params (ref t bytes)) (do (call rec \"dc_t\" t)) (ret unit))\n"
                "        (lambda js::BytesCallback (cap) (params (ref b bytes)) (do (call rec_b \"dc_b\" b)) (ret unit))))\n"
                "      (let _dt (call net::dc_send_text dc \"dc-hi\"))\n"
                "      (let _db (call net::dc_send_bytes dc \"\\xaa\\xbb\"))\n"
                "      (do (call net::dc_close dc)) (do (call js::drop pc))\n"
                "      (let _wto (call net::webtransport_open \"https://wt.example\" (lambda js::HandleCallback (cap) (params (val wt i64))\n"
                "        (let _dg (call net::webtransport_send_datagram wt \"\\x09\\x08\" (lambda js::TextCallback (cap (wt i64)) (params (ref r bytes))\n"
                "          (do (call rec \"wt\" r)) (do (call net::webtransport_close wt)) (ret unit))))\n"
                "        (ret unit))))\n"
                "      (let _ps (call net::push_subscribe \"vapid\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"push\" s)) (ret unit))))\n"
                "      (let _bs (call net::bg_sync_register \"sync1\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"bgsync\" r)) (ret unit))))\n"
                "      (let wk (call net::worker_new \"/w.js\" true))\n"
                "      (do (call net::worker_on_message wk\n"
                "        (lambda js::TextCallback (cap) (params (ref t bytes)) (do (call rec \"wk_t\" t)) (ret unit))\n"
                "        (lambda js::BytesCallback (cap) (params (ref b bytes)) (do (call rec_b \"wk_b\" b)) (ret unit))))\n"
                "      (let _wp (call net::worker_post_text wk \"job\"))\n"
                "      (do (call net::worker_terminate wk))\n"
                "      (let swp (call net::shared_worker_new \"/sw.js\"))\n"
                "      (let _sw (call net::worker_post_text swp \"hi-sw\"))\n"
                "      (do (call net::shared_worker_close swp))\n"
                "      (ret unit)))\n"
                "  (fn run_ux (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (do (call ux::on_key \"\" \"keydown\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"key\" s)) (ret unit))))\n"
                "      (do (call ux::on_pointer \"#cv\" \"pointerdown\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"ptr\" s)) (ret unit))))\n"
                "      (do (call ux::on_touch \"#cv\" \"touchstart\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"tch\" s)) (ret unit))))\n"
                "      (do (call ux::on_drag_drop \"#cv\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"dnd\" s)) (ret unit))))\n"
                "      (let ro (call ux::observe_resize \"#cv\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"ro\" s)) (ret unit))))\n"
                "      (let io (call ux::observe_intersection \"#cv\" (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"io\" s)) (ret unit))))\n"
                "      (let mo (call ux::observe_mutation \"#cv\" true false true (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"mo\" s)) (ret unit))))\n"
                "      (do (call ux::observer_disconnect ro)) (do (call ux::observer_disconnect io)) (do (call ux::observer_disconnect mo))\n"
                "      (do (call rec \"mm\" (select (call ux::match_media \"(prefers-color-scheme: dark)\") \"1\" \"0\")))\n"
                "      (do (call ux::focus_el \"#cv\"))\n"
                "      (do (call ux::scroll_into_view \"#cv\" true))\n"
                "      (do (call rec \"rect\" (call ux::get_rect \"#cv\")))\n"
                "      (let tid (call ux::timeout_set 50 (lambda js::TextCallback (cap) (params (ref _t bytes)) (ret unit))))\n"
                "      (do (call ux::timeout_clear tid))\n"
                "      (let iid (call ux::interval_set 50 (lambda js::TextCallback (cap) (params (ref _t bytes)) (ret unit))))\n"
                "      (do (call ux::interval_clear iid))\n"
                "      (let rid (call ux::raf_request (lambda js::TextCallback (cap) (params (ref _t bytes)) (ret unit))))\n"
                "      (do (call ux::raf_cancel rid))\n"
                "      (let _sh (call ux::web_share \"T\" \"B\" \"https://x\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"share\" r)) (ret unit))))\n"
                "      (let _b1 (call ux::badge_set 7))\n"
                "      (let _b2 (call ux::badge_clear))\n"
                "      (let _vb (call ux::vibrate 30))\n"
                "      (do (call rec \"vis\" (call ux::visibility_state)))\n"
                "      (do (call ux::on_popstate (lambda js::TextCallback (cap) (params (ref p bytes)) (do (call rec \"pop\" p)) (ret unit))))\n"
                "      (do (call ux::history_replace \"/next\"))\n"
                "      (do (call rec \"online\" (select (call ux::is_online) \"1\" \"0\")))\n"
                "      (do (call rec \"gp\" (call ux::gamepad_summary 0)))\n"
                "      (do (call ux::on_device_motion (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"mot\" s)) (ret unit))))\n"
                "      (do (call ux::on_device_orientation (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"ori\" s)) (ret unit))))\n"
                "      (ret unit)))\n"
                "  (fn run_sec (params) (eff alloc dom) (ret unit)\n"
                "    (body\n"
                "      (do (call rec_b \"rnd\" (call sec::crypto_random_bytes 16)))\n"
                "      (let _dg (call sec::subtle_digest \"SHA-256\" \"abc\" (lambda js::BytesCallback (cap) (params (ref h bytes)) (do (call rec_b \"sha256\" h)) (ret unit))))\n"
                "      (let _hm (call sec::subtle_hmac_sign \"SHA-256\" \"secret-key\" \"msg\" (lambda js::BytesCallback (cap) (params (ref m bytes)) (do (call rec_b \"hmac\" m)) (ret unit))))\n"
                "      (let _ae (call sec::subtle_aes_gcm_encrypt \"0123456789abcdef\" \"123456789012\" \"terrane-secret\" (lambda js::BytesCallback (cap) (params (ref ct bytes))\n"
                "        (let _ad (call sec::subtle_aes_gcm_decrypt \"0123456789abcdef\" \"123456789012\" ct (lambda js::BytesCallback (cap) (params (ref pt bytes))\n"
                "          (do (call rec \"aes_pt\" pt)) (ret unit))))\n"
                "        (ret unit))))\n"
                "      (let _wc (call sec::webauthn_create \"{\\\"publicKey\\\":{}}\" (lambda js::HandleCallback (cap) (params (val c i64))\n"
                "        (do (call rec \"wa_c\" (call js::get_str c \"id\"))) (do (call js::drop c)) (ret unit))))\n"
                "      (let _wg (call sec::webauthn_get \"{\\\"publicKey\\\":{}}\" (lambda js::HandleCallback (cap) (params (val c i64))\n"
                "        (do (call rec \"wa_g\" (call js::get_str c \"id\"))) (do (call js::drop c)) (ret unit))))\n"
                "      (let _gc (call sec::geo_current (lambda js::TextCallback (cap) (params (ref g bytes)) (do (call rec \"geo\" g)) (ret unit))))\n"
                "      (let _pq (call sec::perm_query \"camera\" (lambda js::TextCallback (cap) (params (ref p bytes)) (do (call rec \"perm\" p)) (ret unit))))\n"
                "      (let _bt (call sec::bt_request_device \"{\\\"acceptAllDevices\\\":true}\" (lambda js::HandleCallback (cap) (params (val d i64))\n"
                "        (do (call rec \"bt\" (call js::get_str d \"name\"))) (do (call js::drop d)) (ret unit))))\n"
                "      (let _us (call sec::usb_request_device \"{\\\"filters\\\":[]}\" (lambda js::HandleCallback (cap) (params (val d i64))\n"
                "        (do (call rec \"usb\" (call js::get_str d \"productName\"))) (do (call js::drop d)) (ret unit))))\n"
                "      (let _sr (call sec::serial_request_port \"\" (lambda js::HandleCallback (cap) (params (val p i64))\n"
                "        (do (call rec \"ser\" (call js::get_str p \"tag\"))) (do (call js::drop p)) (ret unit))))\n"
                "      (let _hd (call sec::hid_request_device \"{\\\"filters\\\":[]}\" (lambda js::HandleCallback (cap) (params (val d i64))\n"
                "        (do (call rec \"hid\" (call js::get_str d \"productName\"))) (do (call js::drop d)) (ret unit))))\n"
                "      (let _md (call sec::midi_request_access false (lambda js::HandleCallback (cap) (params (val m i64))\n"
                "        (do (call rec \"midi\" (call js::get_str m \"tag\"))) (do (call js::drop m)) (ret unit))))\n"
                "      (let nf (call sec::nfc_scan (lambda js::TextCallback (cap) (params (ref s bytes)) (do (call rec \"nfc_r\" s)) (ret unit))))\n"
                "      (do (call js::drop nf))\n"
                "      (let _nw (call sec::nfc_write \"hello-nfc\" (lambda js::TextCallback (cap) (params (ref r bytes)) (do (call rec \"nfc_w\" r)) (ret unit))))\n"
                "      (ret unit)))\n"
                ")\n",
                encoding="utf-8",
            )
            run_cmd([self.terrane, "verify", "plates/web_apis_demo/main.trn.v.md"], cwd=root)
            full_wasm = root / "web_apis_demo.wasm"
            run_cmd([self.terrane, "emit", "plates/web_apis_demo/main.trn.v.md", "-o", str(full_wasm), "--no-cache"], cwd=root)

            js_rt = shutil.which("node") or shutil.which("deno")
            if js_rt:
                harness = root / "web_apis_v8.mjs"
                harness.write_text(
                    "import fs from 'node:fs';\n"
                    "const caps = {};\n"
                    "const winEv = {}, docEv = {};\n"
                    "function mkStore() { const m = new Map(); return { getItem: k => m.get(k) ?? null, setItem: (k,v) => m.set(k,String(v)), removeItem: k => m.delete(k), clear: () => m.clear(), get length() { return m.size; } }; }\n"
                    "globalThis.localStorage = mkStore();\n"
                    "globalThis.sessionStorage = mkStore();\n"
                    "const idbMap = new Map();\n"
                    "globalThis.indexedDB = { open(name, ver) {\n"
                    "  const req = { result: null };\n"
                    "  queueMicrotask(() => {\n"
                    "    const db = { objectStoreNames: { contains: () => false }, createObjectStore() {}, close() { caps.idbClosed = 1; },\n"
                    "      transaction: () => ({ objectStore: () => ({\n"
                    "        put(v, k) { const r = {}; queueMicrotask(() => { idbMap.set(k, v); r.onsuccess && r.onsuccess({}); }); return r; },\n"
                    "        get(k) { const r = {}; queueMicrotask(() => { r.result = idbMap.get(k); r.onsuccess && r.onsuccess({}); }); return r; },\n"
                    "      })})};\n"
                    "    req.result = db;\n"
                    "    req.onupgradeneeded && req.onupgradeneeded({ target: req });\n"
                    "    req.onsuccess && req.onsuccess({ target: req });\n"
                    "  });\n"
                    "  return req;\n"
                    "}};\n"
                    "const opfsFiles = new Map();\n"
                    "const cacheMap = new Map();\n"
                    "globalThis.caches = { open: async () => ({ put: async (u, r) => cacheMap.set(u, r), match: async u => cacheMap.get(u), delete: async u => cacheMap.delete(u) }) };\n"
                    "globalThis.BroadcastChannel = class MockBC {\n"
                    "  constructor(n) { this.n = n; this.ls = []; }\n"
                    "  addEventListener(e, fn) { if (e === 'message') this.ls.push(fn); }\n"
                    "  postMessage(m) { for (const f of this.ls) f({ data: m }); }\n"
                    "  close() {}\n"
                    "};\n"
                    "let lastRgba = new Uint8ClampedArray(4);\n"
                    "const cvEv = {};\n"
                    "const mock2d = { fillRect() {}, arc() {}, putImageData(img) { lastRgba = new Uint8ClampedArray(img.data); }, getImageData() { return { data: lastRgba }; } };\n"
                    "const mockGL = { viewport() {}, clearColor() {}, clear() {}, createShader: () => ({}), shaderSource() {}, compileShader() {}, createProgram: () => ({}), attachShader() {}, linkProgram() {}, useProgram() {}, drawArrays() { caps.glDrew = 1; } };\n"
                    "const mockEl = {\n"
                    "  getContext: k => k === '2d' ? mock2d : mockGL,\n"
                    "  requestFullscreen: async () => {}, requestPictureInPicture: async () => {},\n"
                    "  play: () => Promise.resolve(), focus() { caps.focused = 1; }, scrollIntoView() { caps.scrolled = 1; },\n"
                    "  getBoundingClientRect: () => ({ x: 10, y: 20, width: 300, height: 150 }),\n"
                    "  addEventListener(e, fn) { (cvEv[e] = cvEv[e] || []).push(fn); },\n"
                    "};\n"
                    "globalThis.ImageData = class MockImgData { constructor(d, w, h) { this.data = d; this.width = w; this.height = h; } };\n"
                    "globalThis.OffscreenCanvas = class MockOSC { constructor(w, h) { this.w = w; this.h = h; } getContext() { return mock2d; } };\n"
                    "globalThis.AudioContext = class MockAC {\n"
                    "  constructor() { this.currentTime = 0; this.destination = {}; this.audioWorklet = { addModule: async () => {} }; }\n"
                    "  createOscillator() { return { frequency: { value: 0 }, connect() {}, start() {}, stop() {} }; }\n"
                    "  createGain() { return { gain: { value: 1 }, connect() {} }; }\n"
                    "  close() { caps.acClosed = 1; }\n"
                    "};\n"
                    "globalThis.AudioWorkletNode = class MockAWN { constructor(c, n) { this.n = n; } };\n"
                    "globalThis.SpeechSynthesisUtterance = class MockUtt { constructor(t) { this.t = t; } };\n"
                    "globalThis.speechSynthesis = { speak(u) { queueMicrotask(() => u.onend && u.onend()); }, cancel() {} };\n"
                    "globalThis.SpeechRecognition = class MockSR { start() { queueMicrotask(() => this.onresult && this.onresult({ results: [[{ transcript: 'hello voice' }]] })); } stop() {} };\n"
                    "globalThis.MediaRecorder = class MockMR {\n"
                    "  start() { queueMicrotask(() => { this.ondataavailable && this.ondataavailable({ data: { arrayBuffer: async () => new Uint8Array([9,8,7]).buffer } }); }); }\n"
                    "  stop() { this.onstop && this.onstop(); }\n"
                    "};\n"
                    "globalThis.VideoEncoder = class MockVE { configure() {} close() {} };\n"
                    "globalThis.VideoDecoder = class MockVD {};\n"
                    "globalThis.fetch = async (u) => {\n"
                    "  if (u === '/stream') {\n"
                    "    const chunks = [new Uint8Array([1,2]), new Uint8Array([3,4])];\n"
                    "    let idx = 0;\n"
                    "    return { status: 200, body: { getReader: () => ({ read: async () => idx < chunks.length ? { done: false, value: chunks[idx++] } : { done: true } }) } };\n"
                    "  }\n"
                    "  return { status: 201, arrayBuffer: async () => new TextEncoder().encode('resp-ok').buffer };\n"
                    "};\n"
                    "globalThis.WebSocket = class MockWS {\n"
                    "  constructor(u) { this.url = u; this.readyState = 1; this.ls = {}; }\n"
                    "  addEventListener(e, fn) { (this.ls[e] = this.ls[e] || []).push(fn); }\n"
                    "  send(d) { for (const f of (this.ls.message || [])) f({ data: d }); }\n"
                    "  close() { this.readyState = 3; }\n"
                    "};\n"
                    "caps.mockPC = { createDataChannel() {\n"
                    "  const ls = {};\n"
                    "  return { addEventListener(e, fn) { (ls[e] = ls[e] || []).push(fn); }, send(d) { for (const f of (ls.message || [])) f({ data: d }); }, close() {} };\n"
                    "}};\n"
                    "globalThis.WebTransport = class MockWT {\n"
                    "  constructor() { this.ready = Promise.resolve(); this.datagrams = { writable: { getWriter: () => ({ write: async () => {}, releaseLock() {} }) } }; }\n"
                    "  close() {}\n"
                    "};\n"
                    "globalThis.Worker = class MockW {\n"
                    "  constructor() { this.ls = {}; }\n"
                    "  addEventListener(e, fn) { (this.ls[e] = this.ls[e] || []).push(fn); }\n"
                    "  postMessage(d) { for (const f of (this.ls.message || [])) f({ data: d + '!' }); }\n"
                    "  terminate() {}\n"
                    "};\n"
                    "globalThis.SharedWorker = class MockSW { constructor() { this.port = { start() {}, postMessage() {}, close() {} }; } };\n"
                    "globalThis.ResizeObserver = class MockRO { constructor(fn) { this.fn = fn; } observe() { this.fn([{ contentRect: { width: 640, height: 480 } }]); } disconnect() {} };\n"
                    "globalThis.IntersectionObserver = class MockIO { constructor(fn) { this.fn = fn; } observe() { this.fn([{ isIntersecting: true, intersectionRatio: 0.75 }]); } disconnect() {} };\n"
                    "globalThis.MutationObserver = class MockMO { constructor(fn) { this.fn = fn; } observe() { this.fn([{}, {}]); } disconnect() {} };\n"
                    "globalThis.PublicKeyCredential = class MockPKC {};\n"
                    "globalThis.NDEFReader = class MockNFC {\n"
                    "  constructor() { this.ls = {}; }\n"
                    "  addEventListener(e, fn) { (this.ls[e] = this.ls[e] || []).push(fn); }\n"
                    "  async scan() { for (const f of (this.ls.reading || [])) f({ serialNumber: 'SN42', message: { records: [1,2] } }); }\n"
                    "  async write() {}\n"
                    "};\n"
                    "globalThis.window = globalThis;\n"
                    "globalThis.matchMedia = () => ({ matches: true, addEventListener() {} });\n"
                    "globalThis.requestAnimationFrame = () => 77;\n"
                    "globalThis.cancelAnimationFrame = () => {};\n"
                    "globalThis.location = { pathname: '/spa', search: '?v=2' };\n"
                    "globalThis.history = { replaceState(_s,_t,u) { caps.repUrl = u; }, back() {} };\n"
                    "globalThis.addEventListener = (e, fn) => { (winEv[e] = winEv[e] || []).push(fn); };\n"
                    "globalThis.document = {\n"
                    "  visibilityState: 'visible', documentElement: mockEl,\n"
                    "  querySelector: () => mockEl, addEventListener(e, fn) { (docEv[e] = docEv[e] || []).push(fn); },\n"
                    "};\n"
                    "Object.defineProperty(globalThis, 'navigator', { configurable: true, value: {\n"
                    "  onLine: true, sendBeacon: () => true, vibrate: () => true,\n"
                    "  setAppBadge: () => {}, clearAppBadge: () => {}, share: async () => {},\n"
                    "  getGamepads: () => [{ id: 'Pad1', axes: [0,0], buttons: [{ pressed: true }, { pressed: false }] }],\n"
                    "  locks: { request: async (n, fn) => fn({ name: n }) },\n"
                    "  storage: { getDirectory: async () => ({\n"
                    "    getFileHandle: async (name) => ({\n"
                    "      createWritable: async () => ({ write: async d => opfsFiles.set(name, new Uint8Array(d)), close: async () => {} }),\n"
                    "      getFile: async () => ({ arrayBuffer: async () => opfsFiles.get(name).buffer }),\n"
                    "    }),\n"
                    "    removeEntry: async n => opfsFiles.delete(n),\n"
                    "  })},\n"
                    "  gpu: { requestAdapter: async () => ({ requestDevice: async () => ({ label: 'gpu-ok' }) }) },\n"
                    "  wakeLock: { request: async (t) => ({ type: t, release: async () => { caps.wlRel = 1; } }) },\n"
                    "  mediaDevices: {\n"
                    "    enumerateDevices: async () => [{ kind: 'videoinput', deviceId: 'cam1', label: 'HD' }],\n"
                    "    getDisplayMedia: async () => ({ getTracks: () => [{ stop() { caps.stopped = 1; } }] }),\n"
                    "  },\n"
                    "  serviceWorker: { ready: Promise.resolve({\n"
                    "    pushManager: { subscribe: async () => ({ endpoint: 'https://push/1' }), getSubscription: async () => null },\n"
                    "    sync: { register: async () => {} },\n"
                    "  })},\n"
                    "  credentials: { create: async () => ({ id: 'cred-new' }), get: async () => ({ id: 'cred-get' }) },\n"
                    "  geolocation: { getCurrentPosition: (ok) => ok({ coords: { latitude: 45, longitude: -93, accuracy: 5 } }), watchPosition: () => 1, clearWatch() {} },\n"
                    "  permissions: { query: async () => ({ state: 'granted' }) },\n"
                    "  bluetooth: { requestDevice: async () => ({ name: 'BT-Sensor' }) },\n"
                    "  usb: { requestDevice: async () => ({ productName: 'USB-Key' }) },\n"
                    "  serial: { requestPort: async () => ({ tag: 'tty0' }) },\n"
                    "  hid: { requestDevice: async () => ({ productName: 'HID-Pad' }) },\n"
                    "  requestMIDIAccess: async () => ({ tag: 'midi0' }),\n"
                    "}});\n"
                    f"{bridge_js}\n"
                    f"const wb = new Uint8Array(fs.readFileSync({json.dumps(str(full_wasm))}));\n"
                    "const mod = await window.TerraneWasm.load(wb, { js: { out: caps, mockPC: caps.mockPC }, mount: false });\n"
                    "mod.callVoid('run_storage');\n"
                    "mod.callVoid('run_graphics');\n"
                    "mod.callVoid('run_media');\n"
                    "mod.callVoid('run_net');\n"
                    "mod.callVoid('run_ux');\n"
                    "mod.callVoid('run_sec');\n"
                    "for (const f of (winEv.keydown || [])) f({ key: 'Enter', code: 'Enter', ctrlKey: true, shiftKey: false, altKey: false, metaKey: false });\n"
                    "for (const f of (cvEv.pointerdown || [])) f({ clientX: 11, clientY: 22, button: 0, pointerType: 'mouse' });\n"
                    "for (const f of (cvEv.touchstart || [])) f({ touches: [{ clientX: 33, clientY: 44 }] });\n"
                    "for (const f of (cvEv.drop || [])) f({ preventDefault() {}, dataTransfer: { files: [1], getData: () => 'drop-txt' } });\n"
                    "for (const f of (winEv.popstate || [])) f({});\n"
                    "for (const f of (winEv.devicemotion || [])) f({ accelerationIncludingGravity: { x: 1, y: 2, z: 9 } });\n"
                    "for (const f of (winEv.deviceorientation || [])) f({ alpha: 10, beta: 20, gamma: 30 });\n"
                    "await new Promise(r => setTimeout(r, 80));\n"
                    "const eq = (k, exp) => { if (caps[k] !== exp) throw new Error(`${k}: got ${JSON.stringify(caps[k])}, want ${JSON.stringify(exp)}`); };\n"
                    "eq('ls', 'dark'); eq('ss', 't1'); eq('idb', 'v1'); eq('idbClosed', 1); eq('cache', 'cached-a'); eq('bc', 'ping-tab'); eq('lock', 'job1');\n"
                    "if (Array.from(caps.opfs || []).join(',') !== '0,42,255') throw new Error('opfs mismatch: ' + caps.opfs);\n"
                    "if (Array.from(caps.rgba || []).join(',') !== '10,20,30,255') throw new Error('rgba mismatch: ' + caps.rgba);\n"
                    "eq('glDrew', 1); eq('gpu', 'gpu-ok'); eq('fs', 'ok'); eq('pip', 'ok'); eq('wl', 'screen'); eq('wlRel', 1);\n"
                    "eq('aw', 'ok'); eq('acClosed', 1); eq('tts', 'end'); eq('stt', 'hello voice'); eq('devs', 'videoinput|cam1|HD\\n'); eq('rec_st', 'stopped'); eq('stopped', 1); eq('wc', 'ok');\n"
                    "if (Array.from(caps.rec_ch || []).join(',') !== '9,8,7') throw new Error('rec_ch mismatch');\n"
                    "eq('fex', '201:resp-ok'); eq('fstr_done', 'ok'); eq('beacon', '1'); eq('ws_t', 'hello'); eq('dc_t', 'dc-hi'); eq('wt', 'ok'); eq('bgsync', 'ok'); eq('wk_t', 'job!');\n"
                    "if (Array.from(caps.fstr_last || []).join(',') !== '3,4') throw new Error('fstr_last mismatch');\n"
                    "if (Array.from(caps.ws_b || []).join(',') !== '1,2') throw new Error('ws_b mismatch');\n"
                    "if (Array.from(caps.dc_b || []).join(',') !== '170,187') throw new Error('dc_b mismatch');\n"
                    "if (!String(caps.push).includes('https://push/1')) throw new Error('push mismatch: ' + caps.push);\n"
                    "eq('key', 'Enter|Enter|1|0|0|0'); eq('ptr', '11|22|0|mouse'); eq('tch', '1|33|44'); eq('dnd', '1|drop-txt');\n"
                    "eq('ro', '640|480'); eq('io', '1|0.75'); eq('mo', '2'); eq('mm', '1'); eq('focused', 1); eq('scrolled', 1); eq('rect', '10|20|300|150');\n"
                    "eq('share', 'ok'); eq('vis', 'visible'); eq('pop', '/spa?v=2'); eq('repUrl', '/next'); eq('online', '1'); eq('gp', 'Pad1|2|2|1'); eq('mot', '1|2|9'); eq('ori', '10|20|30');\n"
                    "if (!(caps.rnd instanceof Uint8Array) || caps.rnd.length !== 16) throw new Error('rnd mismatch');\n"
                    "const shaHex = Array.from(caps.sha256 || []).map(b => b.toString(16).padStart(2, '0')).join('');\n"
                    "if (shaHex !== 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad') throw new Error('real WebCrypto SHA-256 mismatch: ' + shaHex);\n"
                    "if (!(caps.hmac instanceof Uint8Array) || caps.hmac.length !== 32) throw new Error('real WebCrypto HMAC mismatch');\n"
                    "eq('aes_pt', 'terrane-secret');\n"
                    "eq('wa_c', 'cred-new'); eq('wa_g', 'cred-get'); eq('geo', '45|-93|5'); eq('perm', 'granted');\n"
                    "eq('bt', 'BT-Sensor'); eq('usb', 'USB-Key'); eq('ser', 'tty0'); eq('hid', 'HID-Pad'); eq('midi', 'midi0'); eq('nfc_r', 'SN42|2'); eq('nfc_w', 'ok');\n"
                    "console.log('WEB_PLATFORM_APIS_V8_OK');\n",
                    encoding="utf-8",
                )
                cmd = [js_rt, str(harness)] if Path(js_rt).stem.lower() == "node" else [js_rt, "run", "--allow-read", str(harness)]
                jres = run_cmd(cmd, cwd=root)
                assert jres.stdout.strip() == b"WEB_PLATFORM_APIS_V8_OK", f"Web Platform APIs V8 test failed:\n{jres.stdout!r}\n{jres.stderr!r}"

    def all_tests(self) -> list:
        return [
            self.test_version_help_and_errors,
            self.test_init_and_verify_scaffold,
            self.test_std_list_graph_lex_parse_check_prove,
            self.test_lint_verify_report_03_and_plate_tests,
            self.test_wit_openapi_doc_and_components,
            self.test_trno_and_proof_incremental_cache,
            self.test_bootstrap_wasm_seeds,
            self.test_mcp_all_9_tools,
            self.test_upgrade_check_and_rollback,
            self.test_affected_plates_planner,
            self.test_batched_z3_and_witness,
            self.test_parallel_spawn_and_verify,
            self.test_wasm_runtime_and_wasi,
            self.test_verify_diagnostics_and_prove_fn,
            self.test_wasm_float_wasi_fs_and_components,
            self.test_wasm_aot_and_z3_wasm,
            self.test_native_clock_rng_and_fs_rename,
            self.test_std_text_and_durable_file_store,
            self.test_std_http_serve_keepalive_and_chunked,
            self.test_examples_todo_and_orders_native_servers,
            self.test_native_tcp_connect_and_udp_dns,
            self.test_native_http_client_keepalive_chunked_retry_and_tls,
            self.test_native_direct_fs_pwritev_fallocate_and_log_arena,
            self.test_native_tree_shaking_and_rodata_dedup,
            self.test_native_io_uring_registered_dma_and_fallback,
            self.test_native_os_threads_atomics_and_wal_bench,
            self.test_std_compress_deflate_zlib_gzip_interop,
            self.test_std_compress_zstd_interop,
            self.test_std_http_encoding_and_optin_brotli,
            self.test_example_weather_dashboard_and_compression,
            self.test_fs_kill_pid_and_terrane_dev_hot_reload,
            self.test_ext_http_client_server_middleware_and_breaker,
            self.test_compile_time_html_views_and_rejections,
            self.test_wasm_library_imports,
            self.test_ext_sqlite_and_pave_notes_app,
            self.test_multicore_http_and_techempower_suite,
            self.test_std_proc_piped_subprocesses_and_z3_pipes,
            self.test_clock_now_ns_and_ext_otel_stack,
            self.test_native_codegen_optimizer_and_4target_parity,
            self.test_app_framework_phase1_config_log_host,
            self.test_declarative_app_wiring_phase2,
            self.test_high_concurrency_event_loop_and_write_slice,
            self.test_llvm_ir_backend_and_o3_vectorization,
            self.test_socket_io_uring_multishot_and_fallback,
            self.test_reclaimable_slab_heap_and_os_rss_reclamation,
            self.test_monotonic_clock_socket_deadlines_panic_backtrace_and_dwarf,
            self.test_std_crypto_and_ext_auth_interop,
            self.test_native_tls13_alpn_mtls_and_ipv6,
            self.test_native_http2_hpack_h2c_and_alpn,
            self.test_native_protobuf_and_grpc_e2e,
            self.test_native_streaming_sse_ws_and_static_assets,
            self.test_example_skypulse_sse_and_browser_wasm,
            self.test_first_class_closures_all_targets,
            self.test_ext_closure_ergonomics,
            self.test_dom_capability_and_js_interop,
            self.test_db_drivers_postgres_redis_sqlite,
            self.test_datetime_regex_and_worker_supervision,
            self.test_browser_pwa_device_and_peercall,
            self.test_terrane_fetch_lockfiles_and_attenuation,
            self.test_numeric_f64_intrinsics_and_decimal,
            self.test_terrane_lsp_server,
            self.test_phase1_fail_closed_verify,
            self.test_phase2a_smt_arith_closures_and_loop_havoc,
            self.test_phase2b_recursion_termination,
            self.test_phase2c_aliasing_arena_uaf_threads,
            self.test_phase2d_conformance_and_verify_by_default,
            self.test_phase2d_wasm_vs_native_differential,
            self.test_phase3a_http_smuggling_chunked_pipeline_and_date,
            self.test_phase3b_native_arena_oom_guard_and_crash_diagnostics,
            self.test_phase3c_tls_p384_sha384_errors_and_wycheproof,
            self.test_phase3d_clean_room_install_and_bundled_std_ext,
            self.test_phase4_verifiedmark_core_05_and_wasm_corpus,
            self.test_phase5a_regalloc_wide_memops_and_br_table_jt,
            self.test_phase5b_ir_opt_native_and_expanded_regalloc,
            self.test_tcb_ir_opt_differential_and_wasm_treeshaking,
            self.test_phase5c_uring_pbuf_multishot_templates_and_fair_accept,
            self.test_phase5c_sqlite_positional_io_and_pg_pipeline,
            self.test_phase5d_benchmark_hygiene_microsecond_latency_and_errors,
            self.test_terrane_oracle_grammar_and_jsonl_batch,
            self.test_wasm_simd128_and_parallel_build_all,
            self.test_ir_ergonomics_for_variadic_and_enc,
            self.test_browser_wasm_js_handle_microkernel,
            self.test_browser_wasm_client_dir_and_at_wasm_bundling,
            self.test_browser_wasm_web_platform_api_suite,
        ]

    def run_all(self, suites: list[str] | None = None) -> None:
        all_fns = self.all_tests()
        if suites:
            tests = [fn for fn in all_fns if any(s == fn.__name__ or s in fn.__name__ for s in suites)]
            if not tests:
                names = ", ".join(fn.__name__ for fn in all_fns)
                raise SystemExit(f"error: no test suites matched {suites!r}; available: {names}")
        else:
            tests = all_fns
        t0 = time.monotonic()
        for fn in tests:
            st = time.monotonic()
            fn()
            dt = time.monotonic() - st
            print(f"  [PASS] {fn.__name__} ({dt:.2f}s)", flush=True)
        print(
            f"native-cli-suite ok: {len(tests)}/{len(tests)} passed in {time.monotonic() - t0:.2f}s",
            flush=True,
        )


def main() -> int:
    parser = argparse.ArgumentParser(description="Standalone Terrane CLI & MCP integration test suite")
    parser.add_argument("--bin-dir", required=True, help="Directory with the 5 native terrane binaries")
    parser.add_argument("--repo-root", default=".", help="Terrane repository root")
    parser.add_argument(
        "--suite",
        action="append",
        default=[],
        help="Run only suite(s) matching exact name or substring (repeatable)",
    )
    parser.add_argument("--list-suites", action="store_true", help="List available test suite names and exit")
    args = parser.parse_args()
    suite = NativeCliSuite(Path(args.bin_dir), Path(args.repo_root))
    if args.list_suites:
        for fn in suite.all_tests():
            print(fn.__name__)
        return 0
    suite.run_all(args.suite or None)
    return 0


if __name__ == "__main__":
    sys.exit(main())
