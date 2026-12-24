# integration/containers/influxdb/main

Real-image Testcontainers integration suite exercising `ext/influxdb/client` (`influx_health`,
Line Protocol `influx_point_i64` + `influx_write_lp`, and Flux `influx_query_flux`) against
`docker.io/library/influxdb:2-alpine`.

## Dependencies
- `std` (allow: `alloc, clock, fs, http, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/influxdb` (allow: `alloc, clock, fs, http, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral InfluxDB 2 container via `ext/testcontainers`, writes Line Protocol metrics,
queries them back with Flux, stops and removes the container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
