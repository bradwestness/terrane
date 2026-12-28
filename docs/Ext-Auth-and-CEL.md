# Auth, Identity & CEL Policies

Terrane provides pure-Terrane, Z3-verified authentication, session encryption, OAuth 2.0 / OIDC, Azure Entra Workload Identity Federation (`ext/auth`), and **Common Expression Language (CEL)** evaluation and pushdown (`ext/cel`) — all without external crypto libraries or dynamic runtimes.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## Module & Capability Overview

| Module | Permissions | Purpose |
| :--- | :--- | :--- |
| `ext/auth/jwt` | `alloc` | Pure JWT signing (`HS256`, `EdDSA`) and verification (`HS256`, `EdDSA`, `ES256`, `RS256`, `JWKS`) with `iss`/`aud`/`exp`/`nbf` checks |
| `ext/auth/session` | `alloc, rng` | HKDF + ChaCha20-Poly1305 AEAD stateless cookie sessions with key rotation (`session_open_rotated`) and zero-copy `cookie_value` |
| `ext/auth/csrf` | `alloc, rng` | HMAC-SHA256 session-bound and double-submit CSRF tokens with constant-time verification |
| `ext/auth/oauth2` | `alloc, clock, rng, fs, net` | Authorization Code + RFC 7636 PKCE (`S256`), token exchange, OIDC ID-token verification, and `arena_scope`-safe TTL `JwksCache` |
| `ext/auth/entra` | `alloc, io, clock, rng, fs, http, net` | Azure Entra ID Workload Identity Federation (AKS/GitHub OIDC), Managed Identity (IMDS / App Service), and Client Secret token acquisition + auto-refresh |
| `ext/cel/eval` | `alloc` | Bounded-step CEL evaluator over JSON documents (`eval_json`, `eval_json_bool`, `eval_json_i64`, `eval_json_str`) |
| `ext/cel/http` | `alloc` | Declarative HTTP request authorization policies (`eval_http_policy`) |
| `ext/cel/sql` | `alloc` | Schema-whitelisted CEL-to-parameterized SQL `WHERE` compiler (Postgres `$1`, MySQL/SQLite `?`, MSSQL `@p1`) — zero SQL injection |
| `ext/rules/core` | `alloc` | **Z3-verifiable NRules-style production rules core** — typed 8-slot forward-chaining `FactMemory`, Z3-transparent `RuleActivation` (`rule_guard`, `rule_escalate`, `rule_allow`), priority-dominant `agenda_merge`/`agenda_resolve`, compile-time conflict detection (`agenda_has_conflict`), and RFC 8259 `RuleAudit` traces |
| `ext/rules/ruleset` | `alloc` | Pre-compiled dynamic `CEL1` rule repository (`RuleSet`, up to 64 rules) and Z3-proved precedence lattice (`resolve_precedence`) |
| `ext/rules/session` | `alloc` | Dynamic runtime Working Memory & Forward-Chaining Agenda engine (`RuleSession`) for hot-swappable CEL rules over JSON facts with `_tags`, derived facts, retraction, `no_loop`, and Z3 termination proofs |

*(Building a Pave web app? See also [[Auth, Sessions, CSRF & Policies|Pave-Auth-Security-and-Policies]] for `ext/pave/guard` and `ext/pave/oidc`, which wrap these primitives directly onto `ext/http/app`.)*

---

## 1. JWT & JWKS Verification (`ext/auth/jwt`)

`ext/auth/jwt` is strictly `Only: alloc` — you can verify tokens inside pure business-logic terranes with zero network or filesystem authority.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/auth/jwt as jwt)
(use std/time/clock as clk)

; Sign an HS256 or Ed25519 JWT
(let tok (call jwt::jwt_sign_hs256
           "{\"alg\":\"HS256\",\"typ\":\"JWT\"}"
           "{\"sub\":\"user_42\",\"iss\":\"my-api\",\"aud\":\"web\",\"exp\":1893456000}"
           signing_secret))

; Verify against a JWKS JSON document (supports RS256, ES256, EdDSA by kid)
(let now_s (call clk::now_sec))
(let res (call jwt::jwt_verify_jwks tok jwks_json "https://accounts.google.com" client_id now_s 60))
(if (get res ok)
  (then
    ; (get res payload) holds the verified JSON claims
    ...))
```

</details>

Available verifiers: `jwt_verify_hs256`, `jwt_verify_eddsa`, `jwt_verify_es256`, `jwt_verify_rs256`, and `jwt_verify_jwks`.

---

## 2. Encrypted Stateless Sessions (`ext/auth/session`) & CSRF (`ext/auth/csrf`)

`ext/auth/session` derives a per-cookie encryption key via HKDF and seals payloads using **ChaCha20-Poly1305 AEAD** with the cookie name bound as AAD (preventing cookie-swapping across names).

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/auth/session as sess)
(use ext/auth/csrf as csrf)
(use std/time/clock as clk)

; Seal a 7-day session cookie and build its Set-Cookie header
(let now_s (call clk::now_sec))
(let sealed (call sess::session_seal primary_key "__app_sid" "{\"sub\":\"u1\",\"role\":\"admin\"}" now_s 604800))
(let set_hdr (call sess::session_set_cookie_header "__app_sid" sealed "/" 604800 true "Lax"))

; Zero-copy extraction from a raw Cookie header + seamless key rotation
(let raw_tok (call sess::cookie_value cookie_hdr "__app_sid"))
(let opened (call sess::session_open_rotated primary_key fallback_key "__app_sid" raw_tok now_s))

; Mint and verify a session-bound CSRF token (max age 2 hours)
(let csrf_tok (call csrf::csrf_mint primary_key raw_tok now_s))
(let valid (call csrf::csrf_verify primary_key raw_tok submitted_tok now_s 7200))
```

</details>

---

## 3. OAuth 2.0 PKCE & OIDC with TTL JWKS Caching (`ext/auth/oauth2`)

`ext/auth/oauth2` uses `ext/http/client` (pure `net` — no `http` capability needed) and includes an **`arena_scope`-safe `JwksCache`** backed by OS-heap memory so a long-lived worker can cache provider JWKS keys across requests and automatically refresh on key rotation (`JWT_ERR_KEY`).

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/auth/oauth2 as oa)
(use std/time/clock as clk)

; 1. Start login: generate PKCE S256 verifier/challenge + CSPRNG state & nonce
(let pkce (call oa::pkce_generate))
(let state (call oa::oauth2_generate_state))
(let nonce (call oa::oauth2_generate_state))
(let auth_url (call oa::oauth2_authorize_url
                "https://accounts.google.com/o/oauth2/v2/auth"
                client_id redirect_uri "openid email profile"
                state nonce (get pkce challenge)))

; 2. Callback: validate state, exchange code, verify ID token via cached JWKS
(if (call oa::oauth2_validate_state expected_state got_state)
  (then
    (let tok (call oa::oauth2_exchange_code
               "https://oauth2.googleapis.com/token"
               client_id client_secret code redirect_uri (get pkce verifier)))
    (if (get tok ok)
      (then
        (let verified (call oa::oidc_verify_id_token_cached
                        jwks_cache "https://www.googleapis.com/oauth2/v3/certs"
                        (get tok id_token) "https://accounts.google.com"
                        client_id expected_nonce (call clk::now_sec) 60))
        ...))))
```

</details>

Allocate `jwks_cache` once at startup via `(call oa::jwks_cache_new 3600)` (outside `(arena_scope ...)`). For a turnkey Pave controller wired to Google or any custom OIDC provider, see `ext/pave/oidc` in [[Auth, Sessions, CSRF & Policies|Pave-Auth-Security-and-Policies]] and [`examples/notes/`](https://github.com/bradwestness/terrane/tree/main/examples/notes).

---

## 4. Azure Entra Workload Identity & Managed Identity (`ext/auth/entra`)

`ext/auth/entra` acquires short-lived OAuth 2.0 bearer tokens for Azure services without static database passwords:

- **Workload Identity Federation** (`AZURE_FEDERATED_TOKEN_FILE` + `AZURE_CLIENT_ID` + `AZURE_TENANT_ID` — AKS, GitHub Actions OIDC).
- **Managed Identity** (`IDENTITY_ENDPOINT` / `IDENTITY_HEADER` on App Service & Container Apps, or Azure VM IMDS `169.254.169.254`).
- **Client Secret** fallback for local/CI testing.

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/auth/entra as entra)
(use ext/mssql/client as mssql)
(use ext/tls/conn as tls)

; Auto-detect WLI -> Managed Identity -> Client Secret from standard AZURE_* env vars
(let ecfg (call entra::entra_config_from_env))
(let scope (call entra::entra_scope_sql)) ; also: _ossrdbms, _redis, _storage, _eventhubs, _cosmos
(let tok (call entra::entra_acquire_token ecfg scope))

; Refresh automatically when within 300 seconds of expiry
(let fresh (call entra::entra_get_or_refresh ecfg scope tok 300))

; Pass directly into Azure SQL TDS 8.0 FEDAUTH (or Postgres/Redis/Cosmos/Event Hubs)
(let mcfg0 (call mssql::mssql_config_tls8 host 1433 db "" "" (call tls::tls_config_default)))
(let mcfg1 (call mssql::mssql_config_with_fedauth mcfg0 (get fresh access_token)))
(let conn (call mssql::mssql_connect mcfg1))
```

</details>

---

## 5. Common Expression Language (`ext/cel`)

`ext/cel` gives Terrane a unified, safe, non-Turing-complete expression language (`Only: alloc`) shared across **JSON evaluation**, **HTTP authorization**, **SQL `WHERE` pushdown**, and **NoSQL/Vector/Search/Messaging filters** (`ext/mongo/cel`, `ext/qdrant/cel`, `ext/search/cel`, `ext/clickhouse`, `ext/cassandra`, `ext/dynamodb`, `ext/nats`, `ext/amqp`).

> **Why both `std/cel` and `ext/cel`?** Following the same layering split as `std/http` vs `ext/http`, **`std/cel/ast`** holds only the pure CEL lexer, Pratt parser, and `CEL1` binary AST so the `terrane gen` toolchain (`plates/cli/gen`) can validate OpenAPI/Protobuf/JSON Schema CEL annotations without depending on `plates/ext/*`. Application code should import **`ext/cel`** (`eval`, `http`, `sql`)—and only reach for `std/cel/ast` when pre-compiling reusable `CEL1` ASTs (as `ext/rules/ruleset` and datastore pushdowns do).
>
> **When to use CEL vs. `.trn.v.md` contracts (Z3 / SMT-LIB2)?** VerifiedMark contracts (`Given` / `Returns` / `## Invariants`) compile to SMT-LIB2 for **compile-time universal proofs** across all possible inputs—Z3 never ships in your binary. **CEL** runs **at runtime** on concrete JSON/HTTP/event data and compiles down to parameterized SQL `WHERE`, Mongo BSON, Qdrant, Elasticsearch, ClickHouse, Cassandra, DynamoDB, NATS, and AMQP filters (and the CEL evaluator/SQL compiler itself is Z3-verified at compile time). Use `.trn.v.md` + Z3 for hard invariants that must never be violated, and `ext/cel` for dynamic/hot-swappable policies and query pushdown inside that envelope. See [[VerifiedMark Spec Format|Spec-Format]] for the full side-by-side comparison.

### JSON Expression Evaluation (`ext/cel/eval`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/cel/eval as cel)

(let doc "{\"user\":{\"role\":\"admin\",\"tier\":3},\"amount\":250}")
(let ok (call cel::eval_json_bool "user.role == 'admin' && amount <= 1000" doc)) ; 1 = true, 0 = false, -1 = error
(let tier (call cel::eval_json_i64 "user.tier * 10" doc 0))                     ; 30
```

</details>

### Declarative HTTP Policies (`ext/cel/http`)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/cel/http as cel_http)

; Evaluates policy against method, path, headers, auth.sub, and auth.role (fail-closed on syntax/type error)
(let allowed (call cel_http::eval_http_policy
               "auth.role == 'admin' || (request.method == 'GET' && request.path.startsWith('/public/'))"
               method path req_headers auth_sub auth_role))
```

</details>

### Injection-Proof SQL `WHERE` Compilation (`ext/cel/sql`)

`compile_where` validates every referenced identifier against a caller-supplied column allowlist (`"id:int,status:str,amount:int"`) and emits dialect-native placeholders (`$1` for Postgres, `?` for SQLite/MySQL, `@p1` for MSSQL) paired with a typed TLV parameter buffer (`ext/sql/driver`) — never interpolating user values into SQL strings:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/cel/sql as csql)
(use ext/sql/driver as sqld)
(use ext/postgres/client as pg)

(let compiled (call csql::compile_where
                "status == 'paid' && amount >= 100"
                "id:int,status:str,amount:int"
                (call sqld::dialect_from_name "postgres")))
(if (call csql::where_is_ok compiled)
  (then
    (let sql_where (call csql::where_sql compiled))   ; "status = $1 AND amount >= $2"
    (let params    (call csql::where_params compiled)) ; TLV ["paid", 100]
    (let res (call pg::pg_query_tlv conn (concat "SELECT id, amount FROM orders WHERE " sql_where) params))
    ...))
```

</details>

---

## 6. Z3-Verifiable Production Rules Engine (`ext/rules`)

`ext/rules` (`Only: alloc`) brings **NRules-style forward-chaining production rules** to Terrane in two complementary layers:

1. **`ext/rules/core` (Compile-Time Z3-Verifiable Rules):** Unlike opaque string rule engines where an SMT solver cannot inspect your rules, `FactMemory` (`wm_empty`, `wm_assert`, `wm_retract`, `wm_has`), `RuleActivation` (`rule_guard`, `rule_escalate`, `rule_allow`), `agenda_merge`, `agenda_has_conflict`, and `agenda_resolve` expose **exact algebraic Z3 contracts**. That means `terrane verify` mathematically proves your actual business rules are conflict-free, exhaustive, and immune to compliance bypasses across all 64-bit inputs, while `RuleAudit` emits an RFC 8259 JSON firing trace (`steps`, `facts_derived`, `rules_fired`, `winning_rule`).
2. **`ext/rules/ruleset` + `ext/rules/session` (Dynamic Runtime CEL Rules):** For hot-swappable ops/tenant rules supplied at runtime, `RuleSet` pre-compiles CEL predicates once into a `CEL1` AST slab and `RuleSession` runs a bounded, `no_loop` forward-chaining agenda loop (`RULE_HARD_GUARD > RULE_DERIVE > RULE_ESCALATE > RULE_ALLOW`) with Z3-proved termination and hard-guard dominance.

See [`examples/ruleflow/`](https://github.com/bradwestness/terrane/tree/main/examples/ruleflow) for a complete Kafka-streaming payment rules engine using the **one-spec-per-rule sub-plate pattern** (`examples/ruleflow/rules/*.trn.v.md`, each ~20 lines under `Only: alloc`), composed by `engine.trn.v.md` for cross-file Z3 dominance and conflict-freedom proofs alongside optional runtime `ext/cel` policy escalations.

---

**Prev:** [[HTTP, TLS 1.3, gRPC & Compression|Ext-HTTP-TLS-and-gRPC]] · **Hub:** [[Extensions (`plates/ext/`)|Extensions]] · **Next:** [[SQL Databases & Local Storage|Ext-Relational-Databases-and-Storage]]
