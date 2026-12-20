# todo

Self-contained dual-mode Terrane application sharing a single Z3-verified domain model and
crash-safe durable file store (`std/db/file_store`) across three interfaces from one compiled
native binary: a TTY-styled CLI (`std/cli/args` + `std/io/term`), a live HTMX + Pico CSS web app
(`std/html/builder` + `std/http/serve`), and a JSON REST API (`std/json/builder`).

## Permissions
- Only: `alloc, io, fs, clock, net`

## Limits
- Wasm size: <= 96 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked
