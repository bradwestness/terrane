#!/usr/bin/env python3
"""Generate Homebrew, Scoop, and Winget package manifests from release SHA256SUMS.txt."""

import argparse
import json
import pathlib
import re
import sys

REPO = "bradwestness/terrane"
HOMEPAGE = f"https://github.com/{REPO}"
LICENSE = "MIT"
DESCRIPTION = "Agent-first, SMT-verified systems programming language compiling to WebAssembly and bare-metal AOT"


def parse_sha256sums(path: pathlib.Path) -> dict[str, str]:
    sums: dict[str, str] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line:
            continue
        m = re.match(r"^([0-9a-fA-F]{64})\s+\*?(.+)$", line)
        if not m:
            raise ValueError(f"malformed SHA256SUMS line: {line!r}")
        sums[m.group(2).strip()] = m.group(1).lower()
    return sums


def render_homebrew(version: str, sums: dict[str, str]) -> str:
    tag = f"v{version}"
    base = f"{HOMEPAGE}/releases/download/{tag}"

    arm_mac = sums.get("terrane-native-aarch64-apple-darwin.tar.gz")
    x64_mac = sums.get("terrane-x86_64-apple-darwin.tar.gz")
    arm_lin = sums.get("terrane-native-aarch64-unknown-linux-gnu.tar.gz")
    x64_lin = sums.get("terrane-native-x86_64-unknown-linux-gnu.tar.gz")
    missing = [
        name
        for name, digest in [
            ("terrane-native-aarch64-apple-darwin.tar.gz", arm_mac),
            ("terrane-x86_64-apple-darwin.tar.gz", x64_mac),
            ("terrane-native-aarch64-unknown-linux-gnu.tar.gz", arm_lin),
            ("terrane-native-x86_64-unknown-linux-gnu.tar.gz", x64_lin),
        ]
        if not digest
    ]
    if missing:
        raise ValueError(f"missing release archives in SHA256SUMS.txt: {', '.join(missing)}")

    return f'''class Terrane < Formula
  desc "{DESCRIPTION}"
  homepage "{HOMEPAGE}"
  version "{version}"
  license "{LICENSE}"

  depends_on "z3"

  on_macos do
    on_arm do
      url "{base}/terrane-native-aarch64-apple-darwin.tar.gz"
      sha256 "{arm_mac}"
    end
    on_intel do
      url "{base}/terrane-x86_64-apple-darwin.tar.gz"
      sha256 "{x64_mac}"
    end
  end

  on_linux do
    on_arm do
      url "{base}/terrane-native-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "{arm_lin}"
    end
    on_intel do
      url "{base}/terrane-native-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "{x64_lin}"
    end
  end

  def install
    %w[terrane terrane-build terrane-verify terrane-net terrane-mcp].each do |bin_name|
      bin.install bin_name if File.exist?(bin_name)
    end
  end

  test do
    assert_match "terrane {version}", shell_output("#{{bin}}/terrane --version")
  end
end
'''


def render_scoop(version: str, sums: dict[str, str]) -> str:
    win_zip = "terrane-native-x86_64-pc-windows-msvc.zip"
    win_sha = sums.get(win_zip)
    if not win_sha:
        raise ValueError(f"missing {win_zip} in SHA256SUMS.txt")
    tag = f"v{version}"
    manifest = {
        "version": version,
        "description": DESCRIPTION,
        "homepage": HOMEPAGE,
        "license": LICENSE,
        "architecture": {
            "64bit": {
                "url": f"{HOMEPAGE}/releases/download/{tag}/{win_zip}",
                "hash": win_sha,
            }
        },
        "bin": ["terrane.exe"],
        "suggest": {"Z3 SMT Solver": "z3"},
        "checkver": "github",
        "autoupdate": {
            "architecture": {
                "64bit": {
                    "url": f"{HOMEPAGE}/releases/download/v$version/{win_zip}",
                    "hash": {
                        "url": f"{HOMEPAGE}/releases/download/v$version/SHA256SUMS.txt",
                        "regex": "$sha256\\s+\\*?$basename",
                    },
                }
            }
        },
    }
    return json.dumps(manifest, indent=2) + "\n"


def render_winget(version: str, sums: dict[str, str]) -> dict[str, str]:
    win_zip = "terrane-native-x86_64-pc-windows-msvc.zip"
    win_sha = sums.get(win_zip)
    if not win_sha:
        raise ValueError(f"missing {win_zip} in SHA256SUMS.txt")
    tag = f"v{version}"
    pkg_id = "bradwestness.terrane"
    return {
        f"{pkg_id}.yaml": f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
""",
        f"{pkg_id}.installer.yaml": f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
  - RelativeFilePath: terrane.exe
    PortableCommandAlias: terrane
Installers:
  - Architecture: x64
    InstallerUrl: {HOMEPAGE}/releases/download/{tag}/{win_zip}
    InstallerSha256: {win_sha.upper()}
ManifestType: installer
ManifestVersion: 1.6.0
""",
        f"{pkg_id}.locale.en-US.yaml": f"""# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.6.0.schema.json
PackageIdentifier: {pkg_id}
PackageVersion: {version}
PackageLocale: en-US
Publisher: Brad Westness
PublisherUrl: {HOMEPAGE}
PackageName: Terrane
PackageUrl: {HOMEPAGE}
License: {LICENSE}
ShortDescription: {DESCRIPTION}
ManifestType: defaultLocale
ManifestVersion: 1.6.0
""",
    }


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--version", required=True, help="Release version without leading 'v' (e.g. 0.6.0)")
    ap.add_argument("--sha256sums", required=True, type=pathlib.Path, help="Path to SHA256SUMS.txt")
    ap.add_argument("--out-dir", required=True, type=pathlib.Path, help="Output directory for manifests")
    args = ap.parse_args(argv)

    version = args.version.lstrip("v")
    sums = parse_sha256sums(args.sha256sums)

    hb_dir = args.out_dir / "homebrew" / "Formula"
    sc_dir = args.out_dir / "scoop" / "bucket"
    wg_dir = args.out_dir / "winget" / "manifests" / "b" / "bradwestness" / "terrane" / version
    for d in (hb_dir, sc_dir, wg_dir):
        d.mkdir(parents=True, exist_ok=True)

    (hb_dir / "terrane.rb").write_text(render_homebrew(version, sums), encoding="utf-8")
    (sc_dir / "terrane.json").write_text(render_scoop(version, sums), encoding="utf-8")
    for fname, content in render_winget(version, sums).items():
        (wg_dir / fname).write_text(content, encoding="utf-8")

    print(f"Generated Homebrew, Scoop, and Winget manifests for terrane {version} in {args.out_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
