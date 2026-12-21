# `examples/greeter` — 60-Second Verified CLI Starter

The minimal onboarding example for **Terrane**: a complete, capability-confined command-line
application built with `std/cli/args`, `std/io/console`, and `std/io/term` that verifies with Z3
and compiles to a **zero-dependency, single-file native executable** (as well as `.wasm`, Wasm
Component, and LLVM IR `--target llvm`).

## What It Demonstrates

- **Spec-First Workflow:** Humans author and review [`_plate.trn.v.md`](_plate.trn.v.md) (permissions
  & budgets) and [`main.trn.v.md`](main.trn.v.md) (CLI contract & scenarios); the AI agent maintains
  the hidden `.trn/main.trn` implementation.
- **Strict Capability Confinement (`Only: alloc, io`):** Zero filesystem, zero network, zero
  subprocess, and zero clock access—verified mechanically before emission.
- **TTY-Aware UX:** Detects whether stdin/stdout is an interactive terminal (`io.is_tty`). Live
  terminals get ANSI styling and interactive name/`[y/N]` prompts; piped stdin (`echo "Brad" |
  ./greeter`) emits clean plain text with zero escape codes.
- **Every Compilation Target:** Runs directly via `terrane run`, compiles to native x86-64/ARM64
  ELF/Mach-O/PE binaries, emits portable `.wasm` & Wasm Components, and lowers to `-O3` LLVM IR
  (`--target llvm`).

## Project Layout

```text
examples/greeter/
├── _plate.trn.v.md   # Capability ceiling (Only: alloc, io) & resource budgets
├── main.trn.v.md     # Human-authored CLI contract & VerifiedMark specification
└── .trn/main.trn     # Agent-authored Terrane IR implementation
```

## Verify, Run, and Build

From inside `examples/greeter/` (or pass `examples/greeter` from the repo root):

```bash
# 1. Prove contracts with Z3 & verify permissions/budgets
terrane verify examples/greeter

# 2. Run directly via Terrane
terrane run examples/greeter -- --greeting Howdy --loud -n 2 Alice

# 3. Build a standalone single-file native executable
terrane build examples/greeter --native -o greeter
./greeter                                 # live TTY: interactive prompt + ANSI greeting
echo "Brad" | ./greeter                   # piped stdin: clean "Hello, Brad!" (no ANSI)
./greeter --help
./greeter --version
./greeter --greeting Howdy --loud -n 2 Alice

# 4. Cross-compile single-file binaries for all 4 native targets
terrane build examples/greeter --target linux-x86_64 -o greeter-linux-x86_64
terrane build examples/greeter --target linux-arm64 -o greeter-linux-arm64
terrane build examples/greeter --target macos-arm64 -o greeter-macos-arm64
terrane build examples/greeter --target windows-x86_64 -o greeter.exe

# 5. Build Wasm, Wasm Component, or LLVM IR (-O3)
terrane build examples/greeter -o greeter.wasm
terrane build examples/greeter --component -o greeter.comp.wasm
terrane build examples/greeter --target llvm -o greeter.ll && clang -O3 greeter.ll -o greeter-llvm
```
