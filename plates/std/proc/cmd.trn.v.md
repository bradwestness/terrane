# std/proc/cmd

Capability-confined cross-platform subprocess spawning, piped `stdin`/`stdout`/`stderr` streaming,
one-shot output capture (`run_capture`), inherited-stdio execution, termination (`kill`), and
NUL-delimited `argv` construction backed by `eff proc` (`proc.*` host ops) across Linux (`x86_64`,
`aarch64`), macOS (`arm64`), and Windows (`x86_64`).

## Permissions
- Only: `alloc, proc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Capability-gated subprocess runner (`Only: alloc, proc`) with explicit argv arrays (never invokes a shell, preventing command injection).

## Behavior

### `is_exit_ok(exit_code: int) -> bool`

Returns `true` iff `exit_code == 0`.

- Returns `result == (exit_code == 0)`

| exit_code | returns |
| --- | --- |
| 0 | true |
| 1 | false |
| -1 | false |

### `argv_push(argv_nul: bytes, arg: bytes) -> bytes`

Appends `arg` to a NUL-delimited argument buffer `argv_nul`. When `argv_nul` is empty, returns a
copy of `arg`; otherwise returns `argv_nul + "\0" + arg`.

- Given `len(argv_nul) + len(arg) + 1 <= 65536`
- Returns `len(result) >= len(arg) and len(result) <= len(argv_nul) + 1 + len(arg)`

| argv_nul | arg | returns |
| --- | --- | --- |
| "" | "--version" | "--version" |
| "a" | "b" | b"a\x00b" |

### `argv_join2(a0: bytes, a1: bytes) -> bytes`

Joins two arguments with a single NUL (`0x00`) separator byte.

- Given `len(a0) + len(a1) + 1 <= 65536`
- Returns `len(result) == len(a0) + 1 + len(a1)`

| a0 | a1 | returns |
| --- | --- | --- |
| "run" | "app.trn" | b"run\x00app.trn" |

### `argv_join3(a0: bytes, a1: bytes, a2: bytes) -> bytes`

Joins three arguments with NUL (`0x00`) separator bytes.

- Given `len(a0) + len(a1) + len(a2) + 2 <= 65536`
- Returns `len(result) == len(a0) + 1 + len(a1) + 1 + len(a2)`

| a0 | a1 | a2 | returns |
| --- | --- | --- | --- |
| "a" | "b" | "c" | b"a\x00b\x00c" |

### `spawn_piped(exe: bytes, argv_nul: bytes) -> Child`

Spawns `exe` with NUL-delimited arguments `argv_nul` and private OS pipes wired to the child's
`stdin`, `stdout`, and `stderr`. Returns a `Child` handle with `ok = true` and `pid >= 0` on
success, or `ok = false` and `pid = -1` on error.

### `write_stdin(c: Child, data: bytes) -> int`

Writes `data` to the child's `stdin` pipe (`c.stdin_fd`), returning bytes written (`>= 0`) or `-1`
on invalid handle or pipe error.

- Returns `result >= -1`

### `write_stdin_all(c: Child, data: bytes) -> bool`

Writes all bytes of `data` to `c.stdin_fd`, looping across partial writes until complete. Returns
`true` on success or `false` on error.

### `close_stdin(c: Child) -> unit`

Closes `c.stdin_fd` if open (signaling EOF to the child) and marks `c.stdin_fd = -1`.

### `read_stdout_chunk(c: Child, max_bytes: int) -> bytes`

Reads up to `max_bytes` bytes (`1..=1048576`) from `c.stdout_fd`, returning empty bytes on EOF or
error.

- Returns `len(result) >= 0`

### `read_stderr_chunk(c: Child, max_bytes: int) -> bytes`

Reads up to `max_bytes` bytes (`1..=1048576`) from `c.stderr_fd`, returning empty bytes on EOF or
error.

- Returns `len(result) >= 0`

### `read_all_pipe(fd: int, max_total: int) -> bytes`

Drains pipe descriptor `fd` in 64 KB chunks until EOF or `max_total` bytes (`<= 16777216`) have
been read.

- Returns `len(result) >= 0`

### `close_pipes(c: Child) -> unit`

Closes any open `stdin_fd`, `stdout_fd`, and `stderr_fd` handles on `c` and resets them to `-1`.

### `wait(c: Child) -> int`

Closes any open pipe handles on `c`, waits for `c.pid` to terminate, resets `c.pid = -1`, and
returns the child's exit code (`>= 0`) on normal exit, or `-1` on signal termination or error.

- Returns `result >= -1`

### `kill(c: Child) -> bool`

Sends termination (`SIGKILL` on POSIX, `TerminateProcess` on Windows) to `c.pid`. Returns `true` on
success or `false` if `c.pid < 0` or termination fails.

### `run_capture(exe: bytes, argv_nul: bytes, stdin_data: bytes) -> Output`

Spawns `exe` with `argv_nul` and private pipes, writes `stdin_data` to `stdin` and closes `stdin`
to signal EOF, drains `stdout` (up to 16 MiB) and `stderr` (up to 4 MiB), waits for exit, and
returns `Output(exit_code, stdout, stderr, ok)`. For bidirectional streaming with large simultaneous
payloads, use `spawn_piped` directly.

### `spawn_inherit(exe: bytes, argv_nul: bytes) -> int`

Spawns `exe` with `argv_nul` inheriting the parent's `stdin`/`stdout`/`stderr`, returning `pid >= 0`
or `-1` on error.

- Returns `result >= -1`

### `exec_inherit(exe: bytes, argv_nul: bytes) -> int`

Runs `exe` with `argv_nul` synchronously with inherited stdio, returning the child exit code
(`>= 0`) or `-1` on error.

- Returns `result >= -1`

### `exec_replace(exe: bytes) -> int`

Replaces the current process image with `exe` (POSIX `execv`, or spawn+wait on Windows).

### `wait_pid(pid: int) -> int`

Waits for child process `pid` to exit, returning its exit code (`>= 0`) or `-1` on error.

- Returns `result >= -1`

### `kill_pid(pid: int) -> bool`

Terminates child process `pid`, returning `true` on success or `false` on error.
