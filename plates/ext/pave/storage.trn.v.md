# ext/pave/storage

Cross-platform persistent application data directory resolver (`PAVE_DATA_DIR` + OS-canonical
user data folders) shared across **Pave Web**, **Pave Desktop**, and **Pave Mobile** so user
SQLite databases and attached media always survive deploys, `terrane clean`, and app updates.

Resolution order (`resolve_app_data_dir` / `app_data_dir`):
1. `PAVE_DATA_DIR` environment variable when set (Docker/Fly/Kubernetes persistent volume mount,
   Android `filesDir`, iOS `Application Support`, or hermetic tests).
2. `XDG_DATA_HOME/<slug>` (Linux/BSD when set).
3. `LOCALAPPDATA/<slug>` (Windows).
4. `HOME/Library/Application Support/<slug>` (macOS when `~/Library/Application Support` exists)
   or `HOME/.local/share/<slug>` (Linux/Unix default).
5. `./data/<slug>` fallback (never `.terrane/`, which `terrane clean` removes).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `sanitize_app_slug(app_id: bytes) -> bytes`
Sanitizes `app_id` into a single safe directory component (`[A-Za-z0-9._-]`, no leading `.`, no
`..`, max 96 bytes), falling back to `"pave-app"` if empty.
- Given `len(app_id) <= 128`
- Returns `1 <= len(result) <= 96`

| app_id | returns |
| --- | --- |
| "cc.westness.mobile-notes" | "cc.westness.mobile-notes" |
| "../evil/app" | "evilapp" |
| "" | "pave-app" |

### `resolve_app_data_dir(pave_data_dir: bytes, xdg_data_home: bytes, local_appdata: bytes, home: bytes, is_macos: bool, app_id: bytes) -> bytes`
Pure deterministic resolver computing the persistent application data directory from explicit
environment values and OS flag.
- Given `len(pave_data_dir) <= 1024 and len(xdg_data_home) <= 1024 and len(local_appdata) <= 1024 and len(home) <= 1024 and len(app_id) <= 128`
- Returns `1 <= len(result) <= 2048`

| pave_data_dir | xdg_data_home | local_appdata | home | is_macos | app_id | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "/data/user/0/cc.westness.mobile_notes/files" | "" | "" | "/home/u" | false | "cc.westness.mobile-notes" | "/data/user/0/cc.westness.mobile_notes/files" |
| "" | "/home/u/.xdg" | "" | "/home/u" | false | "my-app" | "/home/u/.xdg/my-app" |
| "" | "" | "C:\\Users\\u\\AppData\\Local" | "" | false | "my-app" | "C:\\Users\\u\\AppData\\Local/my-app" |
| "" | "" | "" | "/Users/u" | true | "my-app" | "/Users/u/Library/Application Support/my-app" |
| "" | "" | "" | "/home/u" | false | "my-app" | "/home/u/.local/share/my-app" |
| "" | "" | "" | "" | false | "my-app" | "data/my-app" |

### `app_data_dir(app_id: bytes) -> bytes`
Reads live OS environment variables (`PAVE_DATA_DIR`, `XDG_DATA_HOME`, `LOCALAPPDATA`, `HOME`)
and resolves the persistent data directory for `app_id`.
- Given `len(app_id) <= 128`
- Returns `1 <= len(result) <= 2048`
- Unchecked: `reads live host environment variables and filesystem macOS check`

### `ensure_app_data_dir(app_id: bytes) -> bytes`
Resolves `app_data_dir(app_id)` and ensures the directory hierarchy exists on disk via recursive
`host fs.mkdir`, returning the ready-to-use directory path.
- Given `len(app_id) <= 128`
- Returns `1 <= len(result) <= 2048`
- Unchecked: `creates persistent app data directory hierarchy on host filesystem`
