# ext/cli/complete

Pure (`Only: alloc`), Z3-verified shell completion script generator for `bash`, `zsh`, `fish`, and
`powershell` emitted directly from declarative command & flag metadata (`CompletionSpec`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `comp_new(app_name: bytes, subcmds_sp: bytes, flags_sp: bytes) -> CompletionSpec`
Constructs a `CompletionSpec` for `app_name` with space-separated subcommands `subcmds_sp` and
space-separated global/command flags `flags_sp`.
- Returns `len(result.app_name) == len(app_name)`

### `comp_bash(spec: CompletionSpec) -> bytes`
Generates a Bash completion function (`complete -F _<app>_completions <app>`).
- Returns `len(result) >= 32`

### `comp_zsh(spec: CompletionSpec) -> bytes`
Generates a Zsh `#compdef <app>` completion script.
- Returns `len(result) >= 32`

### `comp_fish(spec: CompletionSpec) -> bytes`
Generates Fish `complete -c <app> ...` directives for every declared subcommand and flag.
- Returns `len(result) >= 16`

### `comp_powershell(spec: CompletionSpec) -> bytes`
Generates a PowerShell `Register-ArgumentCompleter -Native -CommandName <app>` script block.
- Returns `len(result) >= 32`

### `comp_generate(spec: CompletionSpec, shell: bytes) -> bytes`
Dispatches completion generation by shell name (`"bash"`, `"zsh"`, `"fish"`, `"powershell"` /
`"pwsh"`), returning `""` on unknown shell names.
- Unchecked: `dispatches shell completion generator; covered by cli_suite`
