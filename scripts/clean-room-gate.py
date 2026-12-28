#!/usr/bin/env python3
"""Terrane 1.0 Clean-Room Release & Distribution Gate.

Verifies an installed Terrane release toolchain completely out-of-tree (zero repo
checkout, zero TERRANE_PLATES_DIR) across three stages:
  1. `dist`     : Packages (or downloads) a release archive, runs the real
                  `install.sh` / `install.ps1` installer with SHA-256 verification
                  into an isolated TERRANE_HOME, exercises `terrane upgrade` +
                  `terrane upgrade --rollback`, and validates generated Homebrew,
                  Scoop, and Winget manifests.
  2. `init`     : Verifies all 8 `terrane init` templates (`default`, `--lib`,
                  `--workspace`, `--pave`, `--api`, `--weir`, `--desktop`,
                  `--mobile`) verify, test, run, and bundle cleanly out-of-tree.
  3. `examples` : Copies all 7 flagship reference examples (`greeter`, `notes`,
                  `weather`, `ruleflow`, `host_telemetry`, `mobile_notes`,
                  `polyglot`) out-of-tree and verifies each verifies, tests,
                  runs, and builds/bundles cleanly using only the installed binary.
"""
from __future__ import annotations

import argparse
import functools
import hashlib
import http.server
import json
import os
import pathlib
import platform
import shutil
import socketserver
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import zipfile

TOOL_NAMES = ("terrane", "terrane-verify", "terrane-build", "terrane-net", "terrane-mcp")

ALL_TEMPLATES = (
    ("default", []),
    ("lib", ["--lib"]),
    ("workspace", ["--workspace"]),
    ("pave", ["--pave"]),
    ("api", ["--api"]),
    ("weir", ["--weir"]),
    ("desktop", ["--desktop"]),
    ("mobile", ["--mobile"]),
)

ALL_EXAMPLES = (
    "greeter",
    "notes",
    "weather",
    "ruleflow",
    "orderhub",
    "host_telemetry",
    "mobile_notes",
    "polyglot",
)


def exe_name(base: str) -> str:
    return f"{base}.exe" if os.name == "nt" else base


def host_triple() -> tuple[str, str]:
    sys_name = platform.system()
    mach = platform.machine().lower()
    if sys_name == "Windows":
        return "x86_64-pc-windows-msvc", "zip"
    if sys_name == "Darwin":
        return "aarch64-apple-darwin", "tar.gz"
    if mach in ("aarch64", "arm64"):
        return "aarch64-unknown-linux-gnu", "tar.gz"
    return "x86_64-unknown-linux-gnu", "tar.gz"


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def clean_env(terrane_home: pathlib.Path, extra: dict[str, str] | None = None) -> dict[str, str]:
    env = dict(os.environ)
    env.pop("TERRANE_PLATES_DIR", None)
    env.pop("TERRANE_BASE_URL", None)
    env.pop("TERRANE_VERSION", None)
    env["TERRANE_HOME"] = str(terrane_home)
    if extra:
        env.update(extra)
    return env


def run_cmd(
    cmd: list[str],
    *,
    cwd: pathlib.Path,
    env: dict[str, str],
    timeout: int = 240,
) -> subprocess.CompletedProcess[bytes]:
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        timeout=timeout,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"command failed (rc={proc.returncode}): {' '.join(cmd)}\n"
            f"cwd: {cwd}\n"
            f"stdout:\n{proc.stdout.decode('utf-8', 'replace')}\n"
            f"stderr:\n{proc.stderr.decode('utf-8', 'replace')}"
        )
    return proc


def package_release_archive(
    bin_dir: pathlib.Path,
    plates_root: pathlib.Path,
    out_archive: pathlib.Path,
    archive_kind: str,
) -> None:
    """Packages 5 binaries + plates/{std,ext,ffi} matching .github/workflows/release.yml."""
    with tempfile.TemporaryDirectory(prefix="trn_pkg_") as td:
        pkg = pathlib.Path(td) / "pkg"
        pkg.mkdir()
        for name in TOOL_NAMES:
            src = bin_dir / exe_name(name)
            if not src.exists():
                raise FileNotFoundError(f"missing toolchain binary: {src}")
            dst = pkg / src.name
            shutil.copy2(src, dst)
            if os.name != "nt":
                dst.chmod(0o755)
        for sub in ("std", "ext", "ffi"):
            src_sub = plates_root / sub
            if not src_sub.exists():
                continue

            def _ignore(dirpath: str, names: list[str]) -> set[str]:
                p = pathlib.Path(dirpath)
                out: set[str] = set()
                for n in names:
                    if n == "tests" or (n == "build" and p.name == ".trn") or n == ".terrane":
                        out.add(n)
                return out

            shutil.copytree(src_sub, pkg / "plates" / sub, ignore=_ignore)

        if archive_kind == "zip":
            with zipfile.ZipFile(out_archive, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for item in sorted(pkg.rglob("*")):
                    if item.is_file():
                        zf.write(item, item.relative_to(pkg).as_posix())
        else:
            with tarfile.open(out_archive, "w:gz") as tf:
                for item in sorted(pkg.iterdir()):
                    tf.add(item, arcname=item.name)


class _QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: object) -> None:
        return


class _LocalMirror:
    def __init__(self, root: pathlib.Path) -> None:
        self.root = root
        handler = functools.partial(_QuietHandler, directory=str(root))
        self.httpd = socketserver.TCPServer(("127.0.0.1", 0), handler)
        self.port = self.httpd.server_address[1]
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)

    @property
    def base_url(self) -> str:
        return f"http://127.0.0.1:{self.port}"

    def __enter__(self) -> "_LocalMirror":
        self.thread.start()
        return self

    def __exit__(self, *_: object) -> None:
        self.httpd.shutdown()
        self.httpd.server_close()


def validate_packaging_manifests(repo_root: pathlib.Path, version: str, archive_sha: str) -> dict:
    """Runs deploy/packaging/generate_manifests.py and validates Homebrew, Scoop, and Winget outputs."""
    fake_sha = "a" * 64
    triple, ext = host_triple()
    archives = {
        "terrane-native-aarch64-apple-darwin.tar.gz": fake_sha,
        "terrane-native-aarch64-unknown-linux-gnu.tar.gz": fake_sha,
        "terrane-native-x86_64-unknown-linux-gnu.tar.gz": fake_sha,
        "terrane-native-x86_64-pc-windows-msvc.zip": fake_sha,
    }
    archives[f"terrane-native-{triple}.{ext}"] = archive_sha

    with tempfile.TemporaryDirectory(prefix="trn_pkg_manifests_") as td:
        work = pathlib.Path(td)
        sums = work / "SHA256SUMS.txt"
        sums.write_text(
            "".join(f"{digest}  {name}\n" for name, digest in sorted(archives.items())),
            encoding="utf-8",
        )
        out_dir = work / "out"
        run_cmd(
            [
                sys.executable,
                str(repo_root / "deploy" / "packaging" / "generate_manifests.py"),
                "--version",
                version,
                "--sha256sums",
                str(sums),
                "--out-dir",
                str(out_dir),
            ],
            cwd=repo_root,
            env=dict(os.environ),
        )

        # 1. Homebrew formula
        rb = (out_dir / "homebrew" / "Formula" / "terrane.rb").read_text(encoding="utf-8")
        for needle in (
            "class Terrane < Formula",
            'pkgshare.install "plates"',
            'depends_on "z3"',
            f'sha256 "{archives["terrane-native-x86_64-unknown-linux-gnu.tar.gz"]}"',
            f'sha256 "{archives["terrane-native-aarch64-apple-darwin.tar.gz"]}"',
        ):
            assert needle in rb, f"Homebrew formula missing: {needle}"
        ruby = shutil.which("ruby")
        if ruby:
            run_cmd([ruby, "-c", str(out_dir / "homebrew" / "Formula" / "terrane.rb")], cwd=work, env=dict(os.environ))

        # 2. Scoop manifest
        scoop = json.loads((out_dir / "scoop" / "bucket" / "terrane.json").read_text(encoding="utf-8"))
        assert scoop["version"] == version, scoop
        assert scoop["architecture"]["64bit"]["hash"] == archives["terrane-native-x86_64-pc-windows-msvc.zip"]
        assert "terrane.exe" in scoop["bin"]

        # 3. Winget manifests
        wg_dir = out_dir / "winget" / "manifests" / "b" / "bradwestness" / "terrane" / version
        for fname in (
            "bradwestness.terrane.yaml",
            "bradwestness.terrane.installer.yaml",
            "bradwestness.terrane.locale.en-US.yaml",
        ):
            text = (wg_dir / fname).read_text(encoding="utf-8")
            assert f"PackageVersion: {version}" in text, f"{fname} missing version"
        inst_yaml = (wg_dir / "bradwestness.terrane.installer.yaml").read_text(encoding="utf-8")
        assert archives["terrane-native-x86_64-pc-windows-msvc.zip"].upper() in inst_yaml

    return {"homebrew_ok": True, "scoop_ok": True, "winget_ok": True, "ruby_syntax_checked": bool(ruby)}


def stage_install_and_upgrade(
    repo_root: pathlib.Path,
    bin_dir: pathlib.Path,
    terrane_home: pathlib.Path,
    release_tag: str,
) -> tuple[pathlib.Path, dict]:
    """Installs Terrane into isolated TERRANE_HOME via install.sh / install.ps1 and tests upgrade + rollback."""
    t0 = time.monotonic()
    triple, ext = host_triple()
    archive_name = f"terrane-native-{triple}.{ext}"

    if release_tag:
        ver = release_tag.lstrip("v")
        env = clean_env(terrane_home, {"TERRANE_VERSION": ver})
        if os.name == "nt":
            pwsh = shutil.which("pwsh") or shutil.which("powershell") or "powershell"
            run_cmd(
                [pwsh, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(repo_root / "install.ps1")],
                cwd=terrane_home.parent,
                env=env,
            )
        else:
            run_cmd(["sh", str(repo_root / "install.sh")], cwd=terrane_home.parent, env=env)
        installed_bin = terrane_home / "bin" / exe_name("terrane")
        v_out = run_cmd([str(installed_bin), "--version"], cwd=terrane_home.parent, env=clean_env(terrane_home))
        std_out = run_cmd(
            [str(installed_bin), "std", "list", "core", "--json"],
            cwd=terrane_home.parent,
            env=clean_env(terrane_home),
        )
        std_json = json.loads(std_out.stdout.decode("utf-8"))
        assert std_json.get("ok") is True, std_json
        return installed_bin, {
            "ok": True,
            "mode": "github-release",
            "version": ver,
            "version_stdout": v_out.stdout.decode("utf-8").strip(),
            "elapsed_s": round(time.monotonic() - t0, 2),
        }

    # Local mirror mode: package fresh binaries + plates/{std,ext,ffi} and exercise install + upgrade + rollback.
    ver_out = run_cmd([str(bin_dir / exe_name("terrane")), "--version"], cwd=repo_root, env=dict(os.environ))
    base_ver = ver_out.stdout.decode("utf-8").strip().split()[-1]
    next_ver = "99.0.0-rc.1"

    with tempfile.TemporaryDirectory(prefix="trn_mirror_") as mtd:
        mirror_root = pathlib.Path(mtd)
        v1_dir = mirror_root / f"v{base_ver}"
        v2_dir = mirror_root / f"v{next_ver}"
        v1_dir.mkdir(parents=True)
        v2_dir.mkdir(parents=True)

        arch1 = v1_dir / archive_name
        package_release_archive(bin_dir, repo_root / "plates", arch1, ext)
        sha1 = sha256_file(arch1)
        (v1_dir / "SHA256SUMS.txt").write_text(f"{sha1}  {archive_name}\n", encoding="utf-8")

        arch2 = v2_dir / archive_name
        shutil.copy2(arch1, arch2)
        (v2_dir / "SHA256SUMS.txt").write_text(f"{sha1}  {archive_name}\n", encoding="utf-8")
        (mirror_root / "latest.json").write_text(json.dumps({"tag_name": f"v{base_ver}"}), encoding="utf-8")

        manifest_res = validate_packaging_manifests(repo_root, base_ver, sha1)

        with _LocalMirror(mirror_root) as mirror:
            env_inst = clean_env(terrane_home, {"TERRANE_BASE_URL": mirror.base_url})
            if os.name == "nt":
                pwsh = shutil.which("pwsh") or shutil.which("powershell") or "powershell"
                run_cmd(
                    [pwsh, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(repo_root / "install.ps1")],
                    cwd=terrane_home.parent,
                    env=env_inst,
                )
            else:
                run_cmd(["sh", str(repo_root / "install.sh")], cwd=terrane_home.parent, env=env_inst)

            installed_bin = terrane_home / "bin" / exe_name("terrane")
            assert installed_bin.exists(), f"missing installed shim: {installed_bin}"
            for sub in ("std", "ext", "ffi"):
                bundled_sub = terrane_home / "toolchains" / base_ver / "bin" / "plates" / sub
                assert bundled_sub.is_dir(), f"missing bundled plates/{sub} at {bundled_sub}"

            # Verify out-of-tree std catalog resolution with zero repo checkout and zero TERRANE_PLATES_DIR.
            std_out = run_cmd(
                [str(installed_bin), "std", "list", "core", "--json"],
                cwd=terrane_home.parent,
                env=clean_env(terrane_home),
            )
            std_json = json.loads(std_out.stdout.decode("utf-8"))
            assert std_json.get("ok") is True, std_json

            # Exercise `terrane upgrade --version <next>` + `terrane upgrade --rollback`.
            run_cmd(
                [str(installed_bin), "upgrade", "--version", next_ver, "--source", mirror.base_url],
                cwd=terrane_home.parent,
                env=clean_env(terrane_home),
            )
            assert (terrane_home / "current").read_text(encoding="utf-8").strip() == next_ver
            assert (terrane_home / "previous").read_text(encoding="utf-8").strip() == base_ver

            run_cmd(
                [str(installed_bin), "upgrade", "--rollback"],
                cwd=terrane_home.parent,
                env=clean_env(terrane_home),
            )
            assert (terrane_home / "current").read_text(encoding="utf-8").strip() == base_ver

    return installed_bin, {
        "ok": True,
        "mode": "local-mirror",
        "version": base_ver,
        "upgrade_rollback_ok": True,
        "manifests": manifest_res,
        "elapsed_s": round(time.monotonic() - t0, 2),
    }


def stage_init_templates(
    installed_bin: pathlib.Path,
    terrane_home: pathlib.Path,
    templates: list[str],
) -> dict:
    """Verifies every `terrane init` template out-of-tree using only installed_bin."""
    t0 = time.monotonic()
    env = clean_env(terrane_home)
    results: dict[str, dict] = {}
    selected = [(name, flags) for name, flags in ALL_TEMPLATES if name in templates]

    with tempfile.TemporaryDirectory(prefix="trn_clean_init_") as td:
        ws = pathlib.Path(td)
        for name, flags in selected:
            st = time.monotonic()
            proj_name = f"demo_{name}"
            proj_dir = ws / proj_name
            r_init = run_cmd([str(installed_bin), "init", proj_name, *flags, "--json"], cwd=ws, env=env)
            init_json = json.loads(r_init.stdout.decode("utf-8"))
            assert init_json.get("ok") is True, f"init {name} missing ok:true: {init_json}"

            run_cmd([str(installed_bin), "verify", "."], cwd=proj_dir, env=env)
            if any(proj_dir.rglob("tests")):
                run_cmd([str(installed_bin), "test", "."], cwd=proj_dir, env=env)

            if name == "default":
                run_cmd([str(installed_bin), "run", "."], cwd=proj_dir, env=env)
            elif name == "workspace":
                # Run the workspace app plate
                app_dir = proj_dir / "plates" / "app"
                if app_dir.is_dir():
                    run_cmd([str(installed_bin), "run", "plates/app"], cwd=proj_dir, env=env)
            elif name in ("pave", "api", "weir"):
                out_bin = ws / exe_name(f"out_{name}")
                run_cmd(
                    [str(installed_bin), "build", ".", "--native", "--no-verify", "-o", out_bin.as_posix()],
                    cwd=proj_dir,
                    env=env,
                )
                assert out_bin.exists() and out_bin.stat().st_size > 1024
            elif name == "desktop":
                out_dir = ws / "bundle_desktop"
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--no-verify", "-o", out_dir.as_posix()],
                    cwd=proj_dir,
                    env=env,
                )
                assert out_dir.exists() and any(out_dir.rglob("*"))
            elif name == "mobile":
                run_cmd([str(installed_bin), "run", ".", "--", "--selftest"], cwd=proj_dir, env=env)
                out_and = ws / "bundle_mobile_android"
                out_ios = ws / "bundle_mobile_ios"
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--target", "android-arm64", "--no-verify", "-o", out_and.as_posix()],
                    cwd=proj_dir,
                    env=env,
                )
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--target", "ios-arm64", "--no-verify", "-o", out_ios.as_posix()],
                    cwd=proj_dir,
                    env=env,
                )
                assert (out_and / "app" / "src" / "main" / "jniLibs" / "arm64-v8a" / "libpave_app.so").exists()
                assert (out_ios / "PaveApp.xcframework").is_dir()

            dt = round(time.monotonic() - st, 2)
            results[name] = {"ok": True, "elapsed_s": dt}
            print(f"  [PASS] init template '{name}' ({dt}s)", flush=True)

    return {"ok": True, "templates": results, "elapsed_s": round(time.monotonic() - t0, 2)}


def stage_reference_examples(
    repo_root: pathlib.Path,
    installed_bin: pathlib.Path,
    terrane_home: pathlib.Path,
    examples: list[str],
) -> dict:
    """Copies flagship examples completely out-of-tree and verifies/tests/runs/bundles them."""
    t0 = time.monotonic()
    env = clean_env(terrane_home)
    results: dict[str, dict] = {}

    with tempfile.TemporaryDirectory(prefix="trn_clean_ex_") as td:
        ws = pathlib.Path(td)
        for ex in examples:
            st = time.monotonic()
            src_dir = repo_root / "examples" / ex
            dst_dir = ws / ex
            shutil.copytree(
                src_dir,
                dst_dir,
                ignore=lambda _d, names: {n for n in names if n in (".terrane", "build")},
            )

            run_cmd([str(installed_bin), "verify", "."], cwd=dst_dir, env=env)
            if (dst_dir / "tests").is_dir():
                run_cmd([str(installed_bin), "test", "."], cwd=dst_dir, env=env)

            if ex == "greeter":
                r = run_cmd([str(installed_bin), "run", ".", "--", "Terrane"], cwd=dst_dir, env=env)
                assert b"Hello, Terrane!" in r.stdout, r.stdout
                oci_tar = ws / "greeter-oci.tar"
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--target", "oci", "--no-verify", "-o", oci_tar.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                assert oci_tar.exists() and oci_tar.stat().st_size > 1024
            elif ex == "host_telemetry":
                out_dir = ws / "bundle_host_telemetry"
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--no-verify", "-o", out_dir.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                assert out_dir.exists() and any(out_dir.rglob("*"))
            elif ex == "mobile_notes":
                out_and = ws / "bundle_mobile_notes_android"
                out_ios = ws / "bundle_mobile_notes_ios"
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--target", "android-arm64", "--no-verify", "-o", out_and.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                run_cmd(
                    [str(installed_bin), "bundle", ".", "--target", "ios-arm64", "--no-verify", "-o", out_ios.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                assert (out_and / "app" / "src" / "main" / "jniLibs" / "arm64-v8a" / "libpave_app.so").exists()
                assert (out_ios / "PaveApp.xcframework").is_dir()
            elif ex == "orderhub":
                out_bin = ws / exe_name("ex_orderhub")
                run_cmd(
                    [str(installed_bin), "build", ".", "--native", "--no-verify", "-o", out_bin.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                assert out_bin.exists() and out_bin.stat().st_size > 1024
                r_demo = run_cmd([str(out_bin), "demo"], cwd=dst_dir, env=env)
                assert b"conserved=true" in r_demo.stdout, r_demo.stdout
                assert b"Rules short-circuits" in r_demo.stdout, r_demo.stdout
                r_sim = run_cmd(
                    [str(out_bin), "simulate", "--ticks", "10", "--inflow", "80", "--format", "json"],
                    cwd=dst_dir,
                    env=env,
                )
                sim_doc = json.loads(r_sim.stdout.decode("utf-8"))
                assert sim_doc.get("ok") is True and sim_doc.get("conserved") is True, sim_doc
            else:
                out_bin = ws / exe_name(f"ex_{ex}")
                run_cmd(
                    [str(installed_bin), "build", ".", "--native", "--no-verify", "-o", out_bin.as_posix()],
                    cwd=dst_dir,
                    env=env,
                )
                assert out_bin.exists() and out_bin.stat().st_size > 1024

            dt = round(time.monotonic() - st, 2)
            results[ex] = {"ok": True, "elapsed_s": dt}
            print(f"  [PASS] example '{ex}' ({dt}s)", flush=True)

    return {"ok": True, "examples": results, "elapsed_s": round(time.monotonic() - t0, 2)}


def main() -> int:
    ap = argparse.ArgumentParser(description="Terrane 1.0 Clean-Room Release & Distribution Gate")
    ap.add_argument("--bin-dir", default=".terrane/bootstrap/bin", help="Directory containing 5 native terrane binaries")
    ap.add_argument("--repo", default=".", help="Path to Terrane repository root")
    ap.add_argument("--release-tag", default="", help="Optional published GitHub Release tag (e.g. v0.16.0 or v1.0.0-rc.1)")
    ap.add_argument("--quick", action="store_true", help="Fast PR smoke subset (dist + 3 templates + 2 examples)")
    ap.add_argument("--stages", default="dist,init,examples", help="Comma-separated stages to run")
    ap.add_argument("--json-out", default="", help="Optional JSON report output path")
    args = ap.parse_args()

    repo_root = pathlib.Path(args.repo).resolve()
    bin_dir = pathlib.Path(args.bin_dir)
    if not bin_dir.is_absolute():
        bin_dir = (repo_root / bin_dir).resolve()

    stages = {s.strip() for s in args.stages.split(",") if s.strip()}
    templates = ["default", "pave", "mobile"] if args.quick else [t for t, _ in ALL_TEMPLATES]
    examples = ["greeter", "mobile_notes"] if args.quick else list(ALL_EXAMPLES)

    t0 = time.monotonic()
    report: dict = {
        "schema": "terrane-clean-room-gate/1.0",
        "ok": True,
        "triple": host_triple()[0],
        "quick": args.quick,
        "stages": {},
    }

    with tempfile.TemporaryDirectory(prefix="trn_clean_home_") as htd:
        terrane_home = pathlib.Path(htd) / "terrane_home"
        terrane_home.mkdir()

        print("==> [dist] Clean-room installer, upgrade/rollback & packaging manifests...", flush=True)
        installed_bin, dist_res = stage_install_and_upgrade(
            repo_root, bin_dir, terrane_home, args.release_tag
        )
        report["stages"]["dist"] = dist_res
        print(f"  [PASS] dist ({dist_res['elapsed_s']}s)", flush=True)

        if "init" in stages:
            print(f"==> [init] Out-of-tree verification of {len(templates)} `terrane init` template(s)...", flush=True)
            init_res = stage_init_templates(installed_bin, terrane_home, templates)
            report["stages"]["init"] = init_res

        if "examples" in stages:
            print(f"==> [examples] Out-of-tree verification of {len(examples)} flagship example(s)...", flush=True)
            ex_res = stage_reference_examples(repo_root, installed_bin, terrane_home, examples)
            report["stages"]["examples"] = ex_res

    report["elapsed_s"] = round(time.monotonic() - t0, 2)
    if args.json_out:
        pathlib.Path(args.json_out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"clean-room-gate ok: passed in {report['elapsed_s']}s", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
