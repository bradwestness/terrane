# skypulse/pulse

Pure-allocation (`Only: alloc`), Z3-verified Bluesky Jetstream JSON event extractor, 30-second
rolling telemetry & trend aggregator (posts/likes/reposts/follows per second, top `#hashtags`,
top shared domains, language distribution, 2-keyword Topic Duel), and HTML fragment renderer
for multi-event SSE updates (`stats`, `trends`, `duel`, `post`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/html` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn branches: <= 45
- Overflow: checked

## Behavior

### `pulse_state_new() -> PulseState`

Allocates a fresh `PulseState` with zeroed 30-second velocity rings, language counters, hashtag
and domain leaderboards, and duel counters.

- Unchecked: `example application I/O or stateful demo handler`

### `pulse_ingest_json(st: PulseState, raw: bytes, duel_a: bytes, duel_b: bytes) -> ParsedPost`

Parses one Bluesky Jetstream JSON commit event (`app.bsky.feed.post`, `app.bsky.feed.like`,
`app.bsky.feed.repost`, `app.bsky.graph.follow`), updates rolling telemetry/hashtags/domains/
languages/duel counters in `st`, and returns the decoded `ParsedPost` (`is_post = true` for
newly created posts).

- Unchecked: `example application I/O or stateful demo handler`

### `pulse_tick_second(st: PulseState) -> unit`

Rotates the 30-second sliding velocity ring (`hist_tot`, `hist_post`, `hist_like`, `hist_repost`,
`hist_follow`), zeroes current-second accumulators, and periodically decays leaderboard counts so
trending hashtags and domains stay fresh.

- Unchecked: `example application I/O or stateful demo handler`

### `pulse_totals_csv(st: PulseState) -> bytes`

Serializes the 30-second total events/sec history ring as comma-separated integers for
`skypulse/radar` (both native SSR and browser `radar.wasm`).

- Unchecked: `example application I/O or stateful demo handler`

### `pulse_posts_csv(st: PulseState) -> bytes`

Serializes the 30-second posts/sec history ring as comma-separated integers for `skypulse/radar`.

- Unchecked: `example application I/O or stateful demo handler`

### `post_matches_filter(post: ParsedPost, q: bytes, lang: bytes) -> bool`

Returns `true` iff `post` is a created post matching optional case-insensitive keyword/hashtag `q`
and optional language code `lang`.

- Unchecked: `example application I/O or stateful demo handler`

### `render_stats_kpis_html(st: PulseState, source_label: bytes) -> bytes`

Renders the 4 live telemetry KPI cards (`Events/s`, `Posts/s`, `Likes/s`, `Reposts + Follows/s`)
pushed over the SSE `stats` event.

- Unchecked: `example application I/O or stateful demo handler`

### `render_trends_html(st: PulseState) -> bytes`

Renders the Trending `#Hashtags` clickable chips, Top Shared Domains, and Live Language Mix bars
pushed over the SSE `trends` event.

- Unchecked: `example application I/O or stateful demo handler`

### `pulse_cloud_terms_csv(st: PulseState) -> bytes`

Serializes up to 16 live trending `#hashtags` and top shared domains as comma-separated
`term:count` pairs pushed over the SSE `terms` event to the browser `cloud.wasm` 3D word-cloud
module.

- Unchecked: `example application I/O or stateful demo handler`

### `render_duel_html(st: PulseState, duel_a: bytes, duel_b: bytes) -> bytes`

Renders the live 2-keyword Topic Duel tug-of-war bar and scoreline pushed over the SSE `duel` event.

- Unchecked: `example application I/O or stateful demo handler`

### `render_post_card_html(post: ParsedPost) -> bytes`

Renders one XSS-safe HTML post card (with language pill, DID short handle, escaped text, and
direct `bsky.app` link) pushed over the SSE `post` event.

- Unchecked: `example application I/O or stateful demo handler`

### `mock_jetstream_event(seq: int) -> bytes`

Generates a realistic synthetic Bluesky Jetstream JSON event for `--mock` offline demos and
deterministic CI testing.

- Unchecked: `example application I/O or stateful demo handler`
