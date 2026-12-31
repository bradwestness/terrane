# ext/cli/ui

TTY-aware CLI progress bars, spinners, and interactive terminal prompts (`ext/cli/ui`,
`Only: alloc, io`). Pure formatting helpers (`progress_render`, `spinner_frame`) require only
`alloc`, while live terminal helpers automatically suppress carriage-return animations when output
is piped (`not std/io/term::is_tty()`).

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `progress_render(label: bytes, done: int, total: int, width: int) -> bytes`
Renders a deterministic ASCII progress bar `[######----] 60% (6/10) label` with `width` clamped to
`4..=60` and safe handling of `total <= 0` or `done > total`.
- Returns `len(result) >= 10`

### `spinner_frame(step: int) -> bytes`
Returns the 1-byte ASCII spinner glyph (`"|"`, `"/"`, `"-"`, `"\\"`) for `step mod 4`.
- Returns `len(result) == 1`

| step | returns |
| --- | --- |
| 0 | "|" |
| 1 | "/" |
| 2 | "-" |
| 3 | "\\" |
| 4 | "|" |

### `progress_print(label: bytes, done: int, total: int, width: int) -> unit`
Writes a TTY-aware progress bar to stderr (`\r` in-place when `is_tty()` is true, trailing newline
when `done >= total`; emits only the final line when piped).
- Unchecked: `writes progress bar to stderr via std/io/term`

### `prompt_text(question: bytes, default_val: bytes) -> bytes`
Prompts on stderr and reads a trimmed line from stdin, returning `default_val` on empty input.
- Unchecked: `reads interactive stdin line via std/io/console`

### `prompt_confirm(question: bytes, default_yes: bool) -> bool`
Prompts `[Y/n]` or `[y/N]` on stderr and parses `y`/`yes` vs `n`/`no`, falling back to
`default_yes` on empty input.
- Unchecked: `reads interactive confirmation from stdin`

### `prompt_select(question: bytes, options_nl: bytes, default_idx: int) -> int`
Prints newline-separated `options_nl` as a 1-based numbered menu on stderr and reads a 1-based
selection from stdin, returning the 0-based index (or `default_idx` clamped to valid bounds).
- Returns `result >= 0`
- Unchecked: `reads interactive numbered menu choice from stdin`

### `prompt_password(question: bytes) -> bytes`
Prompts on stderr and reads a trimmed secret line from stdin without echoing the value to stdout.
- Unchecked: `reads secret line from stdin via std/io/console`
