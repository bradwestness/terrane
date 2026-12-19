# Roadmap

Forward-looking priorities for **Terrane** on the path to **completely self-hosted, zero-Rust, turtles-all-the-way-down** execution across macOS, Linux, and Windows, with componentized monorepo builds and ergonomic install/update flows. Completed work (including `v0.5.0`, `24/24` CLI + `9/9` MCP bare-metal parity, `Stage 1 == Stage 2` self-hosting on ARM64 Mach-O & Linux x86-64 ELF64, and `43.5%` Stage-0 Rust burn-down to `13,443` LOC / `35` files) lives in [CHANGELOG.md](CHANGELOG.md).

## Now

1. **Target-Isolated Native Backends (`plates/native/` + Linux ARM64 & Windows PE64):**
   - Split `plates/native/emit` into `native/common` plus isolated per-target Plates (`native/arm64_macho`, `native/x86_64_elf`) so each backend compiles, verifies, and evolves independently without blowing shared symbol/relocation or proof budgets.
   - Add `native/arm64_elf` (`aarch64-unknown-linux-gnu` ELF64 on Linux ARM64) and `native/x86_64_pe` (`x86_64-pc-windows-msvc` PE64 importing `kernel32.dll` / `ws2_32.dll` via IAT), verified live on GitHub Actions `ubuntu-24.04-arm` and `windows-latest`.
2. **Capability-Scoped Tool Sub-Binaries (`plates/tools/` + Thin `terrane` Router):**
   - Replace the monolithic `terrane_native` binary (~2.87 MB single-AST link) and `cli.wasm` (~935 KB / 1 MB ceiling) with reusable library Plates under `plates/cli/*` plus 5 small, capability-isolated native executables under `plates/tools/`:
     - `terrane` — thin router/shim on `PATH`
     - `terrane-verify` — `lint`, `check`, `prove`, `verify`, `test` (zero `net`/`http` code)
     - `terrane-build` — `emit`, `build`, `compose`, `bootstrap` (zero `smt`/`net`/`db` code; links only needed target backends)
     - `terrane-net` — `serve`, `plate push|pull`, `upgrade` (the only binary with `net`/`http`)
     - `terrane-mcp` — `mcp`, `doc`, `init`, `openapi`, `wit`
3. **Ergonomic First-Install & Atomic Self-Updates (`~/.terrane/`):**
   - Ship versioned toolchain installs (`~/.terrane/toolchains/<ver>/bin/*` on Unix, `%LOCALAPPDATA%\terrane\toolchains\<ver>\bin\*` on Windows) behind a tiny `bin/terrane` shim and atomic `current` pointer so updates and rollbacks work cleanly even with Windows `.exe` file locking.
   - Publish `install.sh` (`curl | sh`) and `install.ps1` (`irm | iex`) verifying `SHA256SUMS`, add sibling `z3` lookup in `toolchains/<ver>/bin/` before `PATH` (optional auto-install of pinned Z3), implement pure-Terrane `terrane upgrade [--version|--rollback|--check]` inside `terrane-net` (respecting Homebrew/Scoop/Winget ownership), and auto-update Homebrew/Scoop/Winget manifests from `.github/workflows/release.yml`.
4. **Per-Plate Incremental Compilation, BLAKE3 Cache & Fast Path-Scoped CI:**
   - Compile each Plate independently to a content-addressed relocatable artifact (`.trno`) and cache both Plate objects and Z3 proof verdicts by BLAKE3 hash so edits recompile and re-prove only the affected Plate subgraph instead of flattening 550K+ AST nodes every build.
   - Split PR CI into parallel, Plate-DAG-filtered jobs (`~13m -> ~3–4m` on host `ubuntu-latest`), reserving the full 4-platform `Stage 1 == Stage 2` matrix (`linux-x86_64`, `linux-arm64`, `macos-arm64`, `windows-x86_64`) for `main`, nightly, and release tags.
5. **Full Zero-Rust Cutover (`13,443 -> 0` LOC Rust):**
   - Switch Stage-0 bootstrap to download the previous pinned GitHub Release toolchain (`terrane vN-1` builds `Stage 1`, `Stage 1` builds `Stage 2`, `cmp` verifies all 5 binaries bit-for-bit), retaining the compact `.wasm` compiler seeds as the architecture-neutral fallback for bringing up new CPU/OS targets.
   - Migrate remaining CLI integration tests onto native binaries and retire `crates/terrane/` (`0` LOC Rust).

## Next

- **Pure-Terrane WASI `z3.wasm` Solver Fallback (`--z3 wasm`):** Execute a WASI-compiled `z3.wasm` SMT solver without requiring a native `z3` binary on `PATH` or bundled in `toolchains/<ver>/bin/`.
- **Optional LLVM IR / Wasm SIMD128 Backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.

## Later

- **Full Production HTTP Client & Server Capabilities (`plates/std/http/`):** Replace the minimal HTTP/1.1 framing prototype with full production HTTP client/server capabilities in pure Terrane once the core zero-Rust cutover is complete.
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
