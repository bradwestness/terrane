# ffi/keychain

Capability-gated dynamic C FFI binding to native OS secret & keychain storage across all three
desktop platforms (`Only: alloc, ffi`):
- **Linux (`libsecret-1.so.0`):** FreeDesktop Secret Service / GNOME Keyring / KWallet
  (`secret_password_store_sync`, `secret_password_lookup_sync`, `secret_password_clear_sync`,
  `secret_password_free` using a constructed `SecretSchema`)
- **macOS (`/System/Library/Frameworks/Security.framework/Security`):** Keychain Services
  (`SecKeychainAddGenericPassword`, `SecKeychainFindGenericPassword`, `SecKeychainItemDelete`,
  `SecKeychainItemFreeContent`)
- **Windows (`Crypt32.dll` + `Kernel32.dll`):** DPAPI user-scoped encryption/decryption
  (`CryptProtectData`, `CryptUnprotectData`, `LocalFree`) for protecting secret blobs at rest

## Constants
- `KEYCHAIN_BACKEND_NONE = 0`
- `KEYCHAIN_BACKEND_LIBSECRET = 1`
- `KEYCHAIN_BACKEND_MACOS = 2`
- `KEYCHAIN_BACKEND_DPAPI = 3`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `Keychain`: `len(syms) == 14`

## Behavior

### `keychain_valid_key(service: bytes, account: bytes) -> bool`
Returns `true` iff `service` and `account` are non-empty (`1..=256` bytes) and contain no NUL bytes.
- Returns `result == (len(service) > 0 and len(service) <= 256 and len(account) > 0 and len(account) <= 256)`

| service | account | returns |
| --- | --- | --- |
| "terrane.telemetry" | "webhook" | true |
| "" | "webhook" | false |
| "terrane.telemetry" | "" | false |

### `keychain_open_lib(lib_path: bytes) -> Keychain`
Loads the host OS keychain library (`libsecret-1.so.0`, `Security.framework`, or `Crypt32.dll` when
`lib_path` is empty) and detects the active backend (`KEYCHAIN_BACKEND_*`).
- Given `len(lib_path) <= 4096`
- Unchecked: `dynamic C FFI OS keychain boundary`

### `keychain_open() -> Keychain`
Auto-discovers and loads the host OS keychain / DPAPI library.
- Unchecked: `dynamic C FFI OS keychain boundary`

### `keychain_is_ready(k: Keychain) -> bool`
Returns `true` iff `k` loaded a valid OS keychain or DPAPI backend.
- Unchecked: `inspects FFI handle fields on Keychain`

### `keychain_backend(k: Keychain) -> int`
Returns `KEYCHAIN_BACKEND_LIBSECRET` (`1`), `KEYCHAIN_BACKEND_MACOS` (`2`),
`KEYCHAIN_BACKEND_DPAPI` (`3`), or `KEYCHAIN_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on Keychain`

### `keychain_dpapi_protect(k: Keychain, plaintext: bytes, entropy: bytes) -> bytes`
Encrypts `plaintext` with Windows DPAPI (`CryptProtectData`, `CRYPTPROTECT_UI_FORBIDDEN = 0x1`)
bound to the current user account and optional `entropy`, returning ciphertext bytes (or `""` on
non-Windows backends or failure).
- Given `len(plaintext) <= 1048576 and len(entropy) <= 4096`
- Unchecked: `dynamic C FFI Windows Crypt32 DPAPI boundary`

### `keychain_dpapi_unprotect(k: Keychain, ciphertext: bytes, entropy: bytes) -> bytes`
Decrypts a Windows DPAPI blob produced by `keychain_dpapi_protect` via `CryptUnprotectData`,
freeing the Win32-allocated output buffer with `LocalFree`.
- Given `len(ciphertext) <= 1048576 and len(entropy) <= 4096`
- Unchecked: `dynamic C FFI Windows Crypt32 DPAPI boundary`

### `keychain_set(k: Keychain, service: bytes, account: bytes, secret: bytes) -> bool`
Stores `secret` under `(service, account)` in the OS keychain (Linux `libsecret` or macOS Keychain).
Returns `true` on success.
- Given `len(service) <= 256 and len(account) <= 256 and len(secret) <= 65535`
- Unchecked: `dynamic C FFI OS keychain write boundary`

### `keychain_get(k: Keychain, service: bytes, account: bytes) -> bytes`
Retrieves the secret stored under `(service, account)` from the OS keychain, or `""` if not found.
- Given `len(service) <= 256 and len(account) <= 256`
- Unchecked: `dynamic C FFI OS keychain read boundary`

### `keychain_delete(k: Keychain, service: bytes, account: bytes) -> bool`
Deletes the secret stored under `(service, account)` from the OS keychain.
- Given `len(service) <= 256 and len(account) <= 256`
- Unchecked: `dynamic C FFI OS keychain delete boundary`

### `keychain_close(k: Keychain) -> unit`
Clears the OS keychain / DPAPI handles and unloads non-GLib shared libraries (retaining `libsecret-1`
resident on Linux because GLib/GObject libraries register process-global static GTypes/GQuarks and
cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS keychain close boundary`
