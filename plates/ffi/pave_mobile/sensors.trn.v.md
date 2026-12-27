# ffi/pave_mobile/sensors

Pure (`Only: alloc`) Pave Mobile sensor and GPS location codecs and throttled lifecycle-managed
subscription commands.

All sensor values use fixed-point milli-units (`x_milli`, `y_milli`, `z_milli`) and GPS
coordinates use fixed-point microdegrees (`lat_e7`, `lon_e7` = degrees * 10,000,000) so Z3
contracts and zero-device unit tests stay 100% deterministic with integer arithmetic.
`sensor_start` enforces a `>= 50 ms` cadence floor, and the native Android/iOS host shells
automatically pause all active sensors in `onPause()` and resume them in `onResume()`.

## Constants
- `SENSOR_ACCEL = 1`
- `SENSOR_GYRO = 2`
- `SENSOR_MAGNET = 3`
- `SENSOR_ORIENTATION = 4`
- `SENSOR_MIN_INTERVAL_MS = 50`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,500,000
- Overflow: checked

## Behavior

### `sensor_start(app: ffi/pave_mobile/app::MobileApp, kind: int, interval_ms: int) -> bool`
Queues `CMD_SENSOR_START` (`[u8 kind][u32_le clamped_interval_ms]`) clamping `interval_ms` to
`50..=10000`; rejects invalid sensor kinds (`kind < 1 or kind > 4`) without mutating `app`.
- Returns `result == (old(app.cmd_count) < 256 and 1 <= kind <= 4) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `sensor_stop(app: ffi/pave_mobile/app::MobileApp, kind: int) -> bool`
Queues `CMD_SENSOR_STOP` (`[u8 kind]`) to unsubscribe from sensor `kind`; rejects invalid kinds.
- Returns `result == (old(app.cmd_count) < 256 and 1 <= kind <= 4) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `sensor_encode_sample(kind: int, x_milli: int, y_milli: int, z_milli: int, ts_ms: int) -> bytes`
Encodes a fixed-point `MOBILE_EVENT_SENSOR` payload (`[u8 kind][i64_le x][i64_le y][i64_le z][i64_le ts_ms]`, 33 bytes).
- Given `1 <= kind <= 4`
- Returns `len(result) == 33`

### `sensor_decode_event(ev: ffi/pave_mobile/app::MobileEvent) -> SensorSample`
Decodes a `MOBILE_EVENT_SENSOR` event into a typed `SensorSample` (`valid = false` on malformed input).
- Unchecked: `decodes 33-byte SensorSample record from MobileEvent`

### `location_request_once(app: ffi/pave_mobile/app::MobileApp, req_id: int, high_accuracy: bool) -> bool`
Queues a correlated `CMD_LOCATION_ONCE` (`[u32_le req_id][u8 high_accuracy]`) one-shot GPS request.
- Given `0 <= req_id <= 2147483647`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `location_encode_fix(req_id: int, ok: bool, lat_e7: int, lon_e7: int, accuracy_m: int, altitude_m: int) -> bytes`
Encodes a fixed-point `MOBILE_EVENT_LOCATION` payload (`[u32_le req_id][u8 ok][i64_le lat_e7][i64_le lon_e7][i64_le acc_m][i64_le alt_m]`, 37 bytes).
- Given `0 <= req_id <= 2147483647`
- Returns `len(result) == 37`

### `location_decode_event(ev: ffi/pave_mobile/app::MobileEvent) -> LocationFix`
Decodes a `MOBILE_EVENT_LOCATION` event into a typed `LocationFix` (`valid = false` on malformed input).
- Unchecked: `decodes 37-byte LocationFix record from MobileEvent`

### `location_format_coords(lat_e7: int, lon_e7: int, accuracy_m: int) -> bytes`
Formats fixed-point microdegree coordinates cleanly to 4 decimal places (e.g.
`"44.9778, -93.2650 (~12m)"`) using pure integer arithmetic.
- Given `-900000000 <= lat_e7 <= 900000000 and -1800000000 <= lon_e7 <= 1800000000 and 0 <= accuracy_m <= 100000`
- Returns `len(result) >= 8`

| lat_e7 | lon_e7 | accuracy_m | returns |
| --- | --- | --- | --- |
| 449778000 | -932650000 | 12 | "44.9778, -93.2650 (~12m)" |
| -338688000 | 1512093000 | 5 | "-33.8688, 151.2093 (~5m)" |
| 0 | 0 | 0 | "0.0000, 0.0000 (~0m)" |
