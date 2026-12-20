# greeter — Standalone Terrane CLI Example

A complete, capability-confined Terrane command-line application built with `std/cli/args` and
`std/io/console` that verifies with Z3 and compiles to a **zero-dependency, single-file native
executable** (or `.wasm` / Wasm Component).

## Project Layout

```text
examples/greeter/
├── _plate.trn.v.md   # Capability ceiling (Only: alloc, io) & resource budgets
├── main.trn.v.md     # Human-authored CLI contract & VerifiedMark scenarios
└── .trn/main.trn     # Agent-authored Terrane IR implementation
```

## Verify, Run, and Build a Single-File Executable

From inside `examples/greeter/` (or pass `examples/greeter` from the repo root):

```bash
cd examples/greeter

# 1. Verify contracts with Z3 & run all 10 VerifiedMark CLI scenarios
terrane verify .

# 2. Run directly via Terrane
terrane run -- --greeting Howdy --loud -n 2 Alice

# 3. Build a standalone single-file native executable
terrane build . --native -o greeter
./greeter                                 # live TTY: dim banner, cyan prompt, [y/N] confirm, ANSI greeting
echo "Brad" | ./greeter                   # piped stdin: clean "Hello, Brad!" with no prompts or ANSI escapes
./greeter --help
./greeter --greeting Howdy --loud -n 2 Alice

# 4. Cross-compile single-file binaries for any supported target
terrane build . --target linux-arm64 -o greeter-linux-arm64
terrane build . --target macos-arm64 -o greeter-macos-arm64
terrane build . --target windows-x86_64 -o greeter.exe
```
