# std/cli/args

Ergonomic CLI argument parser over NUL-delimited `argv` slices (`arg1\0arg2\0...`), supporting
boolean flags (`--loud`, `-l`), string & integer options (`--count 3`, `--count=3`, `-n 3`),
`--` end-of-options markers, positional arguments, subcommands, and strict unknown-flag detection.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 16 KB
- Overflow: checked

## Guidance
- Low-level argv flag/positional parser; pair with `ext/cli/app::{handle_common_flags, require_port, die_unknown_cmd}` so every CLI handles `--help`, `--version`, and unknown flags consistently.

## Behavior

### `arg_count(args: bytes) -> int`

Returns the number of NUL-delimited CLI arguments in `args` (`0` when `args` is empty).

- Returns `result >= 0`

| args | returns |
| --- | --- |
| "" | 0 |
| "Alice" | 1 |
| b"--loud\x00Alice" | 2 |
| b"--count\x003\x00--\x00-raw" | 4 |

### `arg_at(args: bytes, idx: int) -> bytes`

Returns the `idx`-th argument (0-based) from `args`, or `""` if `idx` is out of range.

| args | idx | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "Alice" | 0 | "Alice" |
| "Alice" | 1 | "" |
| b"--count\x003\x00Alice" | 0 | "--count" |
| b"--count\x003\x00Alice" | 1 | "3" |
| b"--count\x003\x00Alice" | 2 | "Alice" |
| b"--count\x003\x00Alice" | -1 | "" |

### `has_flag(args: bytes, long_flag: bytes, short_flag: bytes) -> bool`

Returns `true` if `long_flag` or `short_flag` (when non-empty) appears as an argument in `args`
before any `--` end-of-options separator.

| args | long_flag | short_flag | returns |
| --- | --- | --- | --- |
| "" | "--loud" | "-l" | false |
| b"--loud\x00Alice" | "--loud" | "-l" | true |
| b"-l\x00Alice" | "--loud" | "-l" | true |
| b"--\x00--loud" | "--loud" | "-l" | false |
| b"--loud=1" | "--loud" | "-l" | false |

### `has_help(args: bytes) -> bool`

Returns `true` if `--help` or `-h` appears before `--`.

| args | returns |
| --- | --- |
| "" | false |
| "--help" | true |
| b"Alice\x00-h" | true |
| b"--\x00--help" | false |

### `has_version(args: bytes) -> bool`

Returns `true` if `--version` or `-V` appears before `--`.

| args | returns |
| --- | --- |
| "" | false |
| "--version" | true |
| "-V" | true |
| b"--\x00-V" | false |

### `option_str(args: bytes, long_flag: bytes, short_flag: bytes, default_val: bytes) -> bytes`

Looks up a string-valued option matching `long_flag` or `short_flag` (`--flag val`, `--flag=val`,
or `-f val`) before `--`, returning the last matching value or `default_val` if absent.

| args | long_flag | short_flag | default_val | returns |
| --- | --- | --- | --- | --- |
| "" | "--greeting" | "-g" | "Hello" | "Hello" |
| b"--greeting\x00Hi\x00Alice" | "--greeting" | "-g" | "Hello" | "Hi" |
| b"--greeting=Howdy\x00Alice" | "--greeting" | "-g" | "Hello" | "Howdy" |
| b"-g\x00Hey\x00Alice" | "--greeting" | "-g" | "Hello" | "Hey" |
| b"--greeting\x00Hi\x00-g\x00Yo" | "--greeting" | "-g" | "Hello" | "Yo" |
| b"--\x00--greeting\x00Hi" | "--greeting" | "-g" | "Hello" | "Hello" |
| "--greeting" | "--greeting" | "-g" | "Hello" | "Hello" |

### `option_i64(args: bytes, long_flag: bytes, short_flag: bytes, default_val: int) -> int`

Looks up a signed 64-bit integer option (`--count 3`, `--count=3`, `-n 3`) before `--`, returning
`default_val` if absent or not a valid decimal integer.

| args | long_flag | short_flag | default_val | returns |
| --- | --- | --- | --- | --- |
| "" | "--count" | "-n" | 1 | 1 |
| b"--count\x003" | "--count" | "-n" | 1 | 3 |
| b"--count=42" | "--count" | "-n" | 1 | 42 |
| b"-n\x00-7" | "--count" | "-n" | 1 | -7 |
| b"--count\x00abc" | "--count" | "-n" | 5 | 5 |
| b"--\x00-n\x009" | "--count" | "-n" | 1 | 1 |

### `positional_count(args: bytes, value_flags_nul: bytes) -> int`

Counts positional arguments in `args`, skipping flags (`-...`) and the values consumed by flags
listed in NUL-delimited `value_flags_nul`, and treating all tokens after `--` as positional.

- Returns `result >= 0`

| args | value_flags_nul | returns |
| --- | --- | --- |
| "" | "" | 0 |
| "Alice" | "" | 1 |
| b"--loud\x00-n\x003\x00Alice\x00Bob" | b"--count\x00-n" | 2 |
| b"--count=3\x00Alice" | b"--count\x00-n" | 1 |
| b"-n\x003\x00--\x00--raw" | b"--count\x00-n" | 1 |

### `positional_at(args: bytes, idx: int, value_flags_nul: bytes) -> bytes`

Returns the `idx`-th positional argument (0-based), skipping flags and values consumed by flags in
NUL-delimited `value_flags_nul` and respecting `--` end-of-options. Returns `""` if out of range.

| args | idx | value_flags_nul | returns |
| --- | --- | --- | --- |
| "" | 0 | "" | "" |
| b"--loud\x00-n\x003\x00Alice\x00Bob" | 0 | b"--count\x00-n" | "Alice" |
| b"--loud\x00-n\x003\x00Alice\x00Bob" | 1 | b"--count\x00-n" | "Bob" |
| b"--loud\x00-n\x003\x00Alice\x00Bob" | 2 | b"--count\x00-n" | "" |
| b"--count=3\x00--\x00-weird" | 0 | b"--count\x00-n" | "-weird" |

### `subcommand(args: bytes) -> bytes`

Returns the first argument if it does not begin with `-`, or `""` otherwise.

| args | returns |
| --- | --- |
| "" | "" |
| b"greet\x00--loud\x00Alice" | "greet" |
| b"--help" | "" |
| b"--\x00greet" | "" |

### `unknown_flag(args: bytes, known_flags_nul: bytes, value_flags_nul: bytes) -> bytes`

Scans `args` before `--` and returns the first flag token (starting with `-`, length `>= 2`) whose
flag name (portion before `=` if present) is not listed in NUL-delimited `known_flags_nul`, or `""`
if every flag is recognized.

| args | known_flags_nul | value_flags_nul | returns |
| --- | --- | --- | --- |
| b"--loud\x00-n\x003\x00Alice" | b"--loud\x00-l\x00--count\x00-n" | b"--count\x00-n" | "" |
| b"--count=5\x00Alice" | b"--loud\x00--count" | b"--count" | "" |
| b"--bogus\x00Alice" | b"--loud\x00--count" | b"--count" | "--bogus" |
| b"--bogus=1" | b"--loud\x00--count" | b"--count" | "--bogus" |
| b"-n\x00-5\x00Alice" | b"--count\x00-n" | b"--count\x00-n" | "" |
| b"--\x00--bogus" | b"--loud" | "" | "" |
