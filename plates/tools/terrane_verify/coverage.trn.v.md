# tools/terrane_verify/coverage

Pure-Terrane `.trn.v.md` specification coverage analyzer, `.trn` AST branch extractor &
coverage-probe instrumentor (`(host cov.sel ...)` / `(host cov.hit ...)`), and LCOV formatter
for `terrane coverage`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Overflow: checked

## Behavior

### `cov_instrument_module(src: bytes, skip_dep_fns: bool, br_tsv_out: std/alloc/str_buf::StrBuf, count_out: buf) -> bytes`

Tokenizes and parses `src`, extracts every executable branch decision point (`if-then`, `if-else`,
`elif-then`, `elif-else`, `select-true`, `select-false`, `while-enter`, `while-exit`, `case`,
`default`) outside ghost clauses (`req`/`ens`/`inv`/`decreases`/`assert`/`lemma`), writes TSV rows
`<id>\t<line>\t<kind>\t<fn>\n` into `br_tsv_out`, stores total branch count in `count_out[0]`, and
returns instrumented `.trn` source inserting `(host cov.sel ...)` and `(host cov.hit ...)` probes.

- Given `len(src) <= 8388607 and len(count_out) >= 1`
- Returns `len(result) >= 0`
- Unchecked: `AST branch instrumentor writing TSV metadata into StrBuf (verified end-to-end via terrane coverage)`

### `cov_extract_spec_metrics(spec_src: bytes, parsed: buf, summary_out: buf, fn_tsv_out: std/alloc/str_buf::StrBuf) -> bool`

Analyzes a parsed `.trn.v.md` buffer from `compiler/spec_parser::parse_spec_md`, populating
`summary_out[0..6]` (`[exports_total, spec_covered, contracts, examples, properties, unchecked]`)
and appending per-export TSV rows `<fn>\t<contracts>\t<examples>\t<props>\t<unchecked>\t<covered>\n`
into `fn_tsv_out`.

- Given `len(summary_out) >= 6`
- Unchecked: `spec evidence extractor writing per-export TSV into StrBuf (verified end-to-end via terrane coverage)`

### `cov_count_hits(hits: bytes, total: int) -> int`

Counts how many entries in `hits[0..min(len(hits), total)]` equal ASCII `'1'` (`49`).

- Given `0 <= total <= 16384`
- Returns `0 <= result <= total`

| hits | total | returns |
| --- | --- | --- |
| "10110" | 5 | 3 |
| "000" | 3 | 0 |
| "" | 4 | 0 |

### `cov_percent(hit: int, total: int) -> int`

Computes integer coverage percentage `0..=100` (`100` when `total == 0`).

- Given `0 <= hit <= 1000000 and 0 <= total <= 1000000`
- Returns `0 <= result <= 100`

| hit | total | returns |
| --- | --- | --- |
| 0 | 0 | 100 |
| 3 | 4 | 75 |
| 5 | 4 | 100 |
| 0 | 5 | 0 |

### `cov_format_lcov_record(sf_path: bytes, br_tsv: bytes, hits: bytes, dynamic_ran: bool) -> bytes`

Formats a standard LCOV (`lcov.info`) record (`TN:`, `SF:`, `BRDA:`, `BRF:`, `BRH:`,
`end_of_record`) from extracted branch TSV metadata and execution hit bitmap `hits`.

- Given `len(sf_path) <= 4096 and len(br_tsv) <= 1048576 and len(hits) <= 16384`
- Returns `len(result) >= 16`

| sf_path | br_tsv | hits | dynamic_ran | returns |
| --- | --- | --- | --- | --- |
| "demo.trn" | "" | "" | true | "TN:\nSF:demo.trn\nBRF:0\nBRH:0\nend_of_record\n" |
| "demo.trn" | "0\t12\tif-then\tfoo\n1\t12\tif-else\tfoo\n" | "10" | true | "TN:\nSF:demo.trn\nBRDA:12,0,0,1\nBRDA:12,0,1,0\nBRF:2\nBRH:1\nend_of_record\n" |
