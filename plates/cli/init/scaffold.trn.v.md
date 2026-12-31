# cli/init/scaffold

Self-hosted project scaffolder for `terrane init [name] [--lib | --workspace | --web | --pave | --slipform | --desktop | --mobile | --api | --weir] [--force]`.
Writes convention-over-configuration Terrane project skeletons (`_plate.trn.v.md`, `.trn.v.md` specs,
`.trn/*.trn` implementations, Pave `views/` + `assets/` + `tests/app_suite.trn.v.md` +
`.agents/skills/pave-architect/SKILL.md` for `--web`/`--pave`/`--api`, Weir `topology.md` + `rules/` +
`.agents/skills/weir-architect/SKILL.md` for `--weir`, `.gitattributes`, `.gitignore`,
`.editorconfig`, `.mcp.json`, `.vscode/settings.json`, `.github/workflows/ci.yml`, and a
Terrane-idiomatic `AGENTS.md`) via capability-confined `std/fs/file`.

## Dependencies
- `std` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `validate_project_name(name: bytes) -> bool`

Returns `true` iff `name` is a valid Terrane project/plate slug (`1..=64` bytes, starts with lowercase ASCII letter `[a-z]`, followed by `[a-z0-9_-]*`, with no leading/trailing hyphen or path separators).

- Returns `result == false or (1 <= len(name) and len(name) <= 64)`

| name | returns |
| --- | --- |
| "demo" | true |
| "my-app_2" | true |
| "" | false |
| "123abc" | false |
| "MyApp" | false |
| "../escape" | false |
| "a/b" | false |
| "bad-" | false |

### `init_project(name: bytes, mode: int, force: bool) -> bytes`

Scaffolds a complete Terrane project in the mounted target root (`mode`: `0` = single-Plate executable app, `1` = single-Plate library, `2` = multi-Plate `plates/` workspace, `3` = Pave HATEOAS web app (`--web`), `4` = JSON REST API (`--api`), `5` = Weir stocks-and-flows service (`--weir`), `6` = Pave Desktop tray + WebView app (`--desktop`), `7` = Pave Mobile Android/iOS app (`--mobile`), `8` = Slipform static site generator (`--slipform`)). Refuses to overwrite existing files unless `force` is `true`. Returns `[0][u32_le file_count][file_count * [u32_le len][rel_path]]` on success or `[1][utf8 error]` on failure.

- Given `len(name) <= 256`
- Returns `len(result) >= 1`

| name | mode | force | returns |
| --- | --- | --- | --- |
| "" | 0 | false | b"\x01invalid project name (use lowercase [a-z][a-z0-9_-]*, 1..=64 chars)" |
| "../bad" | 0 | false | b"\x01invalid project name (use lowercase [a-z][a-z0-9_-]*, 1..=64 chars)" |
| "demo" | 9 | false | b"\x01invalid init mode (expected 0=app, 1=lib, 2=workspace, 3=web, 4=api, 5=weir, 6=desktop, 7=mobile, 8=slipform)" |

### `init_project_at(root: bytes, name: bytes, mode: int, force: bool) -> bytes`

Same as `init_project`, prefixing written file paths under `root/` when `len(root) > 0` (for bare-metal scaffolding into an arbitrary target directory). Returns `[0][u32_le file_count][paths...]` on success or `[1][utf8 error]` on failure.

- Given `len(root) <= 256 and len(name) <= 256`
- Returns `len(result) >= 1`

| root | name | mode | force | returns |
| --- | --- | --- | --- | --- |
| "" | "" | 0 | false | b"\x01invalid project name (use lowercase [a-z][a-z0-9_-]*, 1..=64 chars)" |
| "/tmp/x" | "demo" | 9 | false | b"\x01invalid init mode (expected 0=app, 1=lib, 2=workspace, 3=web, 4=api, 5=weir, 6=desktop, 7=mobile, 8=slipform)" |
