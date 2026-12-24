# integration/containers/s3/main

Real-image Testcontainers integration suite exercising `ext/s3/client` (`s3_create_bucket`,
`s3_put_object`, `s3_get_object`, `s3_head_object`, `s3_list_objects_v2` XML parsing,
`s3_presign_get` live HTTP fetch, and `s3_delete_object`) with AWS SigV4 signing against
`docker.io/rustfs/rustfs:latest`.

## Dependencies
- `std` (allow: `alloc, clock, fs, http, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/http` (allow: `alloc, clock, fs, http, net, rng`)
- `ext/s3` (allow: `alloc, clock, fs, http, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral S3-compatible RustFS container via `ext/testcontainers`, exercises live SigV4
bucket, object, XML listing, presigned GET URL, and delete operations, stops and removes the
container, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
