# ext/testcontainers/runtime

Live container lifecycle driver (`tc_detect_cli`, `tc_start`, `tc_stop`, `tc_logs`, `tc_exec`,
and closure-scoped `tc_with_container`) built on `std/proc/cmd`, `std/net/tcp`, `std/time/clock`,
and `std/io/console`. Works identically with `docker` and `podman`, binds ephemeral loopback
ports, polls readiness with monotonic deadlines, dumps logs on failure, and always removes
containers on exit.

## Permissions
- Only: `alloc, clock, fs, io, net, proc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, fs, net`)
- `std/proc` (allow: `alloc, proc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Ephemeral Docker/Podman integration tests (`tc_detect_cli` auto-picks podman or docker). Always prefer `tc_with_container(preset_spec, callback)` with a preset from `ext/testcontainers/presets` (15 services: Postgres, MySQL, MSSQL, Mongo, Redis, Kafka, NATS, RabbitMQ, ClickHouse, Cassandra, MinIO/S3, DynamoDB, InfluxDB, Qdrant, libSQL) so containers are always cleaned up on exit.

## Behavior

### `tc_detect_cli() -> bytes`
Resolves the absolute path to an executable container CLI (`TERRANE_CONTAINER_CLI` if set,
otherwise searching `PATH` and standard `/usr/bin`, `/usr/local/bin`, `/opt/homebrew/bin`
locations for `docker` then `podman`), verified with `<cli> --version`. Returns `""` if no
working container runtime is available.
- Unchecked: `probes host PATH and spawns container CLI --version via proc/io effects`

### `tc_start(spec: ext/testcontainers/spec::ContainerSpec) -> Container`
Starts an ephemeral container matching `spec`, resolves its loopback host port via `<cli> port`,
and waits for its configured TCP, log, or exec readiness probe up to `spec.timeout_ms`. On any
startup or readiness error, automatically removes the container and returns `ok = false` with
diagnostic context in `err`.
- When `spec.exposed_port < 1 or spec.exposed_port > 65535`, returns `not result.ok`

### `tc_stop(c: Container) -> bool`
Force-removes container `c.id` via `<cli> rm -f <id>` and marks `c.ok = false`. Returns `true`
iff removal succeeded.
- Returns `not c.ok`
- Unchecked: `spawns container CLI rm -f via proc effect`

### `tc_logs(c: Container, tail_lines: int) -> bytes`
Captures up to `tail_lines` trailing lines of container stdout and stderr via
`<cli> logs --tail <N> <id>`. Returns `""` when `c` is not active.
- When `not c.ok`, returns `len(result) == 0`
- Unchecked: `spawns container CLI logs via proc effect`

### `tc_exec(c: Container, exec_lines: bytes) -> std/proc/cmd::Output`
Executes newline-delimited command `exec_lines` inside running container `c` via `<cli> exec`.
- When `not c.ok`, returns `not result.ok`

### `tc_with_container(spec: ext/testcontainers/spec::ContainerSpec, body: ContainerTestFn) -> int`
Starts a container from `spec`, runs closure `body(c)`, dumps tail container logs to stderr if
`body` returns a non-zero status, always stops and removes the container via `tc_stop`, and
returns `body`'s exit code (or `-1` if container startup failed).
- When `spec.exposed_port < 1 or spec.exposed_port > 65535`, returns `result == -1`
- Unchecked: `orchestrates live container lifecycle around closure body via proc/net/clock effects`

### `tc_network_create(cli: bytes, name: bytes) -> bool`
Creates a container bridge network `<name>` via `<cli> network create <name>`.
- Unchecked: `spawns container CLI network create via proc effect`

### `tc_network_remove(cli: bytes, name: bytes) -> bool`
Removes container bridge network `<name>` via `<cli> network rm <name>`.
- Unchecked: `spawns container CLI network rm via proc effect`

### `tc_start_servicebus_with_config(config_host_path: bytes) -> ServiceBusStack`
Starts an ephemeral multi-container **Azure Service Bus Emulator** stack (bridge network +
`mcr.microsoft.com/mssql/server:2022-latest` + `mcr.microsoft.com/azure-messaging/servicebus-emulator:latest`).
When `config_host_path` is non-empty, bind-mounts it read-only (`:ro,z`) at
`/ServiceBus_Emulator/ConfigFiles/Config.json` so custom queues, topics, subscriptions, and
`RequiresSession: true` entities are provisioned automatically. Always pair with `tc_stop_servicebus`.
- Unchecked: `starts live multi-container Service Bus Emulator stack via proc/net/clock effects`

### `tc_start_servicebus() -> ServiceBusStack`
Convenience wrapper around `tc_start_servicebus_with_config("")` using the Emulator's built-in
default `Config.json`.
- Unchecked: `starts live multi-container Service Bus Emulator stack via proc/net/clock effects`

### `tc_stop_servicebus(st: ServiceBusStack) -> bool`
Stops and removes the Service Bus Emulator container, SQL Server container, and bridge network in `st`.
- Returns `not st.ok`
- Unchecked: `tears down live multi-container Service Bus Emulator stack via proc effect`

### `tc_with_servicebus(body: ContainerTestFn) -> int`
Starts an ephemeral multi-container **Azure Service Bus Emulator** stack via `tc_start_servicebus`,
invokes `body(st.emu)`, dumps emulator logs on non-zero exit, and always tears down the stack via
`tc_stop_servicebus`.
- Unchecked: `orchestrates live multi-container Service Bus Emulator lifecycle via proc/net/clock effects`
