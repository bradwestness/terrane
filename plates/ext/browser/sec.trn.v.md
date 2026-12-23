# ext/browser/sec

Pure-Terrane, Z3-verified browser security, identity, location, permissions, and hardware APIs
(`Only: alloc, dom`) lowered over `ext/browser/js`: WebCrypto (`crypto.getRandomValues` and
`crypto.subtle` SHA/HMAC/AES-GCM with direct raw `bytes`), WebAuthn/Passkeys (`navigator.credentials`),
Geolocation, Permissions API, WebBluetooth, WebUSB, WebSerial, WebHID, WebMIDI, and WebNFC.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `crypto_random_bytes(n: int) -> bytes`
Fills `n` cryptographically secure random bytes (`0 <= n <= 65536`) via `crypto.getRandomValues`.
- Unchecked: `browser WebCrypto CSPRNG host FFI`

### `subtle_digest(algo: bytes, data: bytes, cb: ext/browser/js::BytesCallback) -> bool`
Computes `crypto.subtle.digest(algo, data)` (`"SHA-256"`, `"SHA-384"`, `"SHA-512"`) and delivers
the raw digest `bytes` to `cb`.
- Unchecked: `browser WebCrypto subtle.digest host FFI`

### `subtle_hmac_sign(hash_algo: bytes, key_bytes: bytes, data: bytes, cb: ext/browser/js::BytesCallback) -> bool`
Imports raw HMAC key material and signs `data` via `crypto.subtle.sign("HMAC", ...)`, delivering
the raw signature `bytes` to `cb`.
- Unchecked: `browser WebCrypto subtle.sign host FFI`

### `subtle_aes_gcm_encrypt(key_bytes: bytes, iv: bytes, plaintext: bytes, cb: ext/browser/js::BytesCallback) -> bool`
Imports raw AES-GCM key material and encrypts `plaintext` with `iv`, delivering raw ciphertext+tag
`bytes` to `cb`.
- Unchecked: `browser WebCrypto AES-GCM encrypt host FFI`

### `subtle_aes_gcm_decrypt(key_bytes: bytes, iv: bytes, ciphertext: bytes, cb: ext/browser/js::BytesCallback) -> bool`
Imports raw AES-GCM key material and decrypts `ciphertext` with `iv`, delivering raw plaintext
`bytes` (or empty bytes on authentication failure) to `cb`.
- Unchecked: `browser WebCrypto AES-GCM decrypt host FFI`

### `webauthn_supported() -> bool`
Returns `true` iff `PublicKeyCredential` and `navigator.credentials` are exposed.
- Unchecked: `browser WebAuthn host FFI`

### `webauthn_create(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.credentials.create(JSON.parse(options_json))` and delivers the retained
`PublicKeyCredential` handle (or `0` on failure) to `cb`.
- Unchecked: `browser WebAuthn create host FFI`

### `webauthn_get(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.credentials.get(JSON.parse(options_json))` and delivers the retained
`PublicKeyCredential` handle (or `0` on failure) to `cb`.
- Unchecked: `browser WebAuthn get host FFI`

### `geo_current(cb: ext/browser/js::TextCallback) -> bool`
Queries `navigator.geolocation.getCurrentPosition`, delivering `"<lat>|<lon>|<accuracy>"` or `"err:<msg>"`.
- Unchecked: `browser Geolocation host FFI`

### `geo_watch(cb: ext/browser/js::TextCallback) -> int`
Subscribes via `navigator.geolocation.watchPosition` and returns the integer watch ID (`0` if unsupported).
- Unchecked: `browser Geolocation host FFI`

### `geo_clear_watch(watch_id: int) -> unit`
Cancels a Geolocation watch via `navigator.geolocation.clearWatch(watch_id)`.
- Unchecked: `browser Geolocation host FFI`

### `perm_query(name: bytes, cb: ext/browser/js::TextCallback) -> bool`
Queries `navigator.permissions.query({ name })`, delivering `"granted"`, `"denied"`, `"prompt"`, or `"unsupported"`.
- Unchecked: `browser Permissions API host FFI`

### `bt_request_device(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.bluetooth.requestDevice(JSON.parse(options_json))` and delivers the retained
`BluetoothDevice` handle (or `0`) to `cb`.
- Unchecked: `browser WebBluetooth host FFI`

### `usb_request_device(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.usb.requestDevice(JSON.parse(options_json))` and delivers the retained `USBDevice` handle (or `0`) to `cb`.
- Unchecked: `browser WebUSB host FFI`

### `serial_request_port(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.serial.requestPort(...)` and delivers the retained `SerialPort` handle (or `0`) to `cb`.
- Unchecked: `browser WebSerial host FFI`

### `hid_request_device(options_json: bytes, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.hid.requestDevice(JSON.parse(options_json))` and delivers the retained `HIDDevice` handle (or `0`) to `cb`.
- Unchecked: `browser WebHID host FFI`

### `midi_request_access(sysex: bool, cb: ext/browser/js::HandleCallback) -> bool`
Calls `navigator.requestMIDIAccess({ sysex })` and delivers the retained `MIDIAccess` handle (or `0`) to `cb`.
- Unchecked: `browser WebMIDI host FFI`

### `nfc_scan(cb: ext/browser/js::TextCallback) -> int`
Constructs `new NDEFReader()`, subscribes to `"reading"` (`"<serialNumber>|<recordCount>"`),
starts `scan()`, and returns the live `NDEFReader` handle (`0` if unsupported).
- Unchecked: `browser WebNFC host FFI`

### `nfc_write(text: bytes, cb: ext/browser/js::TextCallback) -> bool`
Writes an NDEF text payload via `new NDEFReader().write(text)`, delivering `"ok"` or `"err"` to `cb`.
- Unchecked: `browser WebNFC host FFI`
