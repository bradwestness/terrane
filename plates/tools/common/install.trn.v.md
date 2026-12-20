# tools/common/install

Pure, deterministic helpers for versioned `~/.terrane/toolchains/<ver>/bin/` path resolution,
atomic `current`/`previous` pointer path formatting, package-manager ownership detection
(Homebrew, Scoop, Winget), GitHub Release `tag_name` extraction, and `SHA256SUMS.txt` digest lookup.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `trim_ascii_ws(s: bytes) -> bytes`

Trims leading and trailing ASCII whitespace (`' '`, `'\t'`, `'\r'`, `'\n'`) from `s`.

- Returns `len(result) <= len(s)`

| s | returns |
| --- | --- |
| "  0.6.0\r\n" | "0.6.0" |
| "\t \n" | "" |
| "0.7.0" | "0.7.0" |

### `is_safe_version_str(ver: bytes) -> bool`

Returns `true` iff `ver` is a safe version segment (`1..=64` bytes, ASCII `[0-9A-Za-z._-]`, not starting with `'.'`, and containing no `".."`).

| ver | returns |
| --- | --- |
| "0.6.0" | true |
| "0.7.0-rc.1" | true |
| "" | false |
| "../evil" | false |
| ".hidden" | false |
| "0.6/bin" | false |

### `parent_dir(path: bytes) -> bytes`

Returns the parent directory of `path` (up to the last `'/'` or `'\\'`), or `""` when `path` contains no separator.

- Returns `len(result) <= len(path)`

| path | returns |
| --- | --- |
| "/home/u/.terrane/bin/terrane" | "/home/u/.terrane/bin" |
| "C:\\Users\\u\\terrane\\bin\\terrane.exe" | "C:\\Users\\u\\terrane\\bin" |
| "terrane" | "" |

### `toolchain_root_from_exe(self_exe: bytes) -> bytes`

Extracts the Terrane install root `<root>` from either `<root>/bin/terrane[.exe]` or `<root>/toolchains/<ver>/bin/terrane-<tool>[.exe]`, returning `""` for flat/non-versioned executable paths.

- Returns `len(result) <= len(self_exe)`

| self_exe | returns |
| --- | --- |
| "/home/u/.terrane/bin/terrane" | "/home/u/.terrane" |
| "/home/u/.terrane/toolchains/0.6.0/bin/terrane-net" | "/home/u/.terrane" |
| "C:\\Users\\u\\AppData\\Local\\terrane\\bin\\terrane.exe" | "C:\\Users\\u\\AppData\\Local\\terrane" |
| "C:\\Users\\u\\AppData\\Local\\terrane\\toolchains\\0.6.0\\bin\\terrane-net.exe" | "C:\\Users\\u\\AppData\\Local\\terrane" |
| "/tmp/s1/terrane" | "" |

### `versioned_tool_path(root: bytes, ver: bytes, tool_name: bytes, is_windows: bool) -> bytes`

Builds `<root>/toolchains/<ver>/bin/<tool_name>` on Unix or `<root>\toolchains\<ver>\bin\<tool_name>.exe` on Windows, returning `""` if `root`, `ver`, or `tool_name` is empty/unsafe.

| root | ver | tool_name | is_windows | returns |
| --- | --- | --- | --- | --- |
| "/home/u/.terrane" | "0.6.0" | "terrane-build" | false | "/home/u/.terrane/toolchains/0.6.0/bin/terrane-build" |
| "C:\\Users\\u\\terrane" | "0.6.0" | "terrane-verify" | true | "C:\\Users\\u\\terrane\\toolchains\\0.6.0\\bin\\terrane-verify.exe" |
| "/home/u/.terrane" | "../x" | "terrane-build" | false | "" |

### `root_file_path(root: bytes, name: bytes, is_windows: bool) -> bytes`

Joins `root` and `name` using `'\\'` on Windows or `'/'` on Unix.

| root | name | is_windows | returns |
| --- | --- | --- | --- |
| "/home/u/.terrane" | "current" | false | "/home/u/.terrane/current" |
| "C:\\Users\\u\\terrane" | "current" | true | "C:\\Users\\u\\terrane\\current" |

### `detect_pkg_manager(self_exe: bytes) -> bytes`

Detects whether `self_exe` is managed by `"homebrew"`, `"scoop"`, or `"winget"` based on canonical package-manager install paths, returning `""` for self-managed installs.

| self_exe | returns |
| --- | --- |
| "/opt/homebrew/Cellar/terrane/0.6.0/bin/terrane-net" | "homebrew" |
| "/home/linuxbrew/.linuxbrew/bin/terrane-net" | "homebrew" |
| "C:\\Users\\u\\scoop\\apps\\terrane\\current\\terrane-net.exe" | "scoop" |
| "C:\\Users\\u\\AppData\\Local\\Microsoft\\WinGet\\Packages\\bradwestness.terrane\\terrane-net.exe" | "winget" |
| "/home/u/.terrane/toolchains/0.6.0/bin/terrane-net" | "" |

### `pkg_manager_upgrade_hint(pm: bytes) -> bytes`

Returns the recommended package-manager upgrade command for `pm` (`"homebrew"`, `"scoop"`, or `"winget"`), or `""` for unknown values.

| pm | returns |
| --- | --- |
| "homebrew" | "brew upgrade terrane" |
| "scoop" | "scoop update terrane" |
| "winget" | "winget upgrade bradwestness.terrane" |
| "" | "" |

### `parse_github_release_tag(json: bytes) -> bytes`

Extracts and validates the version string from a GitHub Releases API JSON payload's `"tag_name"` field (stripping an optional leading `'v'`), returning `""` if missing or invalid.

| json | returns |
| --- | --- |
| "{\"tag_name\": \"v0.7.0\", \"draft\": false}" | "0.7.0" |
| "{\"id\":1,\"tag_name\":\"0.7.1-rc.1\"}" | "0.7.1-rc.1" |
| "{\"tag_name\": \"../bad\"}" | "" |
| "{}" | "" |

### `sha256sums_lookup(sums_txt: bytes, filename: bytes) -> bytes`

Looks up `filename` in a standard `SHA256SUMS.txt` file (`<64-hex>  <filename>` or `<64-hex> *<filename>`) and returns its 64-byte lowercase hex digest, or `""` if absent or malformed.

| sums_txt | filename | returns |
| --- | --- | --- |
| "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  terrane-native-x86_64-unknown-linux-gnu.tar.gz\n" | "terrane-native-x86_64-unknown-linux-gnu.tar.gz" | "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" |
| "ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789 *terrane-native-x86_64-pc-windows-msvc.zip\r\n" | "terrane-native-x86_64-pc-windows-msvc.zip" | "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789" |
| "short  foo.tar.gz\n" | "foo.tar.gz" | "" |

### `archive_name_for_target(triple: bytes) -> bytes`

Returns the release archive filename (`terrane-native-<triple>.zip` on Windows, `terrane-native-<triple>.tar.gz` on Unix).

| triple | returns |
| --- | --- |
| "x86_64-unknown-linux-gnu" | "terrane-native-x86_64-unknown-linux-gnu.tar.gz" |
| "aarch64-apple-darwin" | "terrane-native-aarch64-apple-darwin.tar.gz" |
| "x86_64-pc-windows-msvc" | "terrane-native-x86_64-pc-windows-msvc.zip" |
