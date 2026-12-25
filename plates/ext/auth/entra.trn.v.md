# ext/auth/entra

Pure-Terrane, Z3-verified Microsoft Entra ID (Azure AD) credential chain built strictly on
`ext/http/client` (TLS 1.3), `std/json`, `std/text`, `std/fs`, and `std/io` (zero C FFI):
- **Workload Identity (WLI / AKS / Kubernetes):** reads `AZURE_FEDERATED_TOKEN_FILE`,
  `AZURE_CLIENT_ID`, and `AZURE_TENANT_ID`, exchanging the projected OIDC service-account JWT via
  RFC 7523 `client_assertion_type=urn:ietf:params:oauth:client-assertion-type:jwt-bearer`
- **Managed Identity:** supports both Azure App Service / Container Apps / Functions
  (`IDENTITY_ENDPOINT` + `IDENTITY_HEADER`) and Azure VM / VMSS IMDS
  (`169.254.169.254/metadata/identity/oauth2/token` with `Metadata: true`)
- **Service Principal:** `AZURE_CLIENT_ID` + `AZURE_CLIENT_SECRET` + `AZURE_TENANT_ID`
- **Pre-wired Azure DB & Cloud Scopes:** Azure SQL (`FEDAUTH` in `ext/mssql`), Azure Database for
  PostgreSQL & MySQL Flexible Server (`ext/postgres`, `ext/mysql`), Azure Managed Redis
  (`ext/redis`), Azure Event Hubs (`OAUTHBEARER` in `ext/kafka`), Azure Storage, and Cosmos DB

## Permissions
- Only: `alloc, io, clock, rng, fs, http, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `io`)
- `std/time` (allow: `clock`)
- `std/fs` (allow: `alloc, fs`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, net`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Passwordless Azure Entra ID token acquisition (Workload Identity Federation -> Managed Identity -> Client Secret via `entra_config_from_env()`). Cache the `EntraToken` outside `arena_scope` and refresh via `entra_get_or_refresh(..., 300)`; pair with `ext/mssql/client::mssql_config_with_fedauth`, Postgres, Redis, Storage, or Cosmos.

## Behavior

### `entra_scope_sql() -> bytes`
Returns the Entra ID OAuth2 scope for Azure SQL Database / Managed Instance (`"https://database.windows.net/.default"`).

| returns |
| --- |
| "https://database.windows.net/.default" |

### `entra_scope_ossrdbms() -> bytes`
Returns the Entra ID OAuth2 scope for Azure Database for PostgreSQL and MySQL Flexible Server (`"https://ossrdbms-aad.database.windows.net/.default"`).

| returns |
| --- |
| "https://ossrdbms-aad.database.windows.net/.default" |

### `entra_scope_redis() -> bytes`
Returns the Entra ID OAuth2 scope for Azure Managed Redis / Azure Cache for Redis (`"https://redis.azure.com/.default"`).

| returns |
| --- |
| "https://redis.azure.com/.default" |

### `entra_scope_storage() -> bytes`
Returns the Entra ID OAuth2 scope for Azure Storage (`"https://storage.azure.com/.default"`).

| returns |
| --- |
| "https://storage.azure.com/.default" |

### `entra_scope_eventhubs(namespace_fqdn: bytes) -> bytes`
Returns the Entra ID OAuth2 scope for an Azure Event Hubs namespace (`"https://<namespace_fqdn>/.default"`, or `"https://eventhubs.azure.net/.default"` when empty).

| namespace_fqdn | returns |
| --- | --- |
| "" | "https://eventhubs.azure.net/.default" |
| "contoso.servicebus.windows.net" | "https://contoso.servicebus.windows.net/.default" |

### `entra_scope_cosmos(account_fqdn: bytes) -> bytes`
Returns the Entra ID OAuth2 scope for an Azure Cosmos DB account (`"https://<account_fqdn>/.default"`, or `"https://cosmos.azure.com/.default"` when empty).

| account_fqdn | returns |
| --- | --- |
| "" | "https://cosmos.azure.com/.default" |
| "acct.documents.azure.com" | "https://acct.documents.azure.com/.default" |

### `entra_scope_to_resource(scope: bytes) -> bytes`
Converts an Entra v2 `.default` scope into a v1 IMDS/Managed Identity resource URI by stripping a trailing `"/.default"` suffix.

- Returns `len(result) <= len(scope)`

| scope | returns |
| --- | --- |
| "https://database.windows.net/.default" | "https://database.windows.net" |
| "https://ossrdbms-aad.database.windows.net/.default" | "https://ossrdbms-aad.database.windows.net" |
| "https://database.windows.net" | "https://database.windows.net" |

### `entra_token_url(authority: bytes, tenant_id: bytes) -> bytes`
Builds `<authority>/<tenant_id>/oauth2/v2.0/token`, trimming any trailing slash on `authority` and defaulting empty `authority` to `"https://login.microsoftonline.com"`. Rejects empty or unsafe `tenant_id` containing `/`, `\`, `?`, `#`, or whitespace (returning `""`).

| authority | tenant_id | returns |
| --- | --- | --- |
| "" | "72f988bf-86f1-41af-91ab-2d7cd011db47" | "https://login.microsoftonline.com/72f988bf-86f1-41af-91ab-2d7cd011db47/oauth2/v2.0/token" |
| "https://login.microsoftonline.us/" | "common" | "https://login.microsoftonline.us/common/oauth2/v2.0/token" |
| "" | "../evil" | "" |
| "" | "" | "" |

### `entra_wli_form_body(client_id: bytes, federated_jwt: bytes, scope: bytes) -> bytes`
Builds the RFC 7523 `application/x-www-form-urlencoded` body for AKS/Kubernetes Workload Identity token exchange. Returns `""` if any required parameter is empty.

| client_id | federated_jwt | scope | returns |
| --- | --- | --- | --- |
| "" | "jwt" | "https://database.windows.net/.default" | "" |
| "cid" | "tok.jwt.sig" | "https://database.windows.net/.default" | "grant_type=client_credentials&client_id=cid&client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer&client_assertion=tok.jwt.sig&scope=https%3A%2F%2Fdatabase.windows.net%2F.default" |

### `entra_client_secret_form_body(client_id: bytes, client_secret: bytes, scope: bytes) -> bytes`
Builds the OAuth2 `client_credentials` form body for a Service Principal secret. Returns `""` if any required parameter is empty.

| client_id | client_secret | scope | returns |
| --- | --- | --- | --- |
| "" | "sec" | "s" | "" |
| "cid" | "s+1" | "https://redis.azure.com/.default" | "grant_type=client_credentials&client_id=cid&client_secret=s%2B1&scope=https%3A%2F%2Fredis.azure.com%2F.default" |

### `entra_imds_target(resource: bytes, client_id: bytes) -> bytes`
Builds the Azure VM IMDS Managed Identity request target (`/metadata/identity/oauth2/token?api-version=2018-02-01&resource=...[&client_id=...]`).

| resource | client_id | returns |
| --- | --- | --- |
| "https://database.windows.net" | "" | "/metadata/identity/oauth2/token?api-version=2018-02-01&resource=https%3A%2F%2Fdatabase.windows.net" |
| "https://database.windows.net" | "uami-1" | "/metadata/identity/oauth2/token?api-version=2018-02-01&resource=https%3A%2F%2Fdatabase.windows.net&client_id=uami-1" |

### `entra_app_service_target(endpoint_path: bytes, resource: bytes, client_id: bytes) -> bytes`
Builds the Azure App Service / Container Apps Managed Identity request target (`<path>?api-version=2019-08-01&resource=...[&client_id=...]`).

| endpoint_path | resource | client_id | returns |
| --- | --- | --- | --- |
| "/msi/token" | "https://database.windows.net" | "" | "/msi/token?api-version=2019-08-01&resource=https%3A%2F%2Fdatabase.windows.net" |
| "/msi/token?x=1" | "https://database.windows.net" | "uami-2" | "/msi/token?x=1&api-version=2019-08-01&resource=https%3A%2F%2Fdatabase.windows.net&client_id=uami-2" |

### `entra_parse_token_response(body: bytes, now_sec: int) -> EntraToken`
Parses a JSON token response from Entra ID v2 (`expires_in` integer) or Azure IMDS / App Service (`expires_in` / `expires_on` string), computing `expires_at` relative to `now_sec`. Fails closed on invalid JSON or missing `access_token`.

- Given `now_sec >= 0`
- When `len(body) == 0`, returns `not result.ok`

### `entra_token_is_fresh(tok: EntraToken, now_sec: int, margin_sec: int) -> bool`
Returns `true` iff `tok.ok`, `len(tok.access_token) > 0`, and `now_sec + margin_sec < tok.expires_at`.

- Given `now_sec >= 0 and margin_sec >= 0 and now_sec <= 4000000000 and margin_sec <= 86400`
- Returns `result == (tok.ok and len(tok.access_token) > 0 and now_sec + margin_sec < tok.expires_at)`

### `entra_config_empty() -> EntraConfig`
Returns a default `EntraConfig` with `authority = "https://login.microsoftonline.com"`, `imds_endpoint = "http://169.254.169.254"`, and `timeout_ms = 10000`.

- Returns `result.timeout_ms == 10000`

### `entra_config_from_env() -> EntraConfig`
Loads an `EntraConfig` from standard Azure SDK environment variables (`AZURE_AUTHORITY_HOST`, `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_FEDERATED_TOKEN_FILE`, `IDENTITY_ENDPOINT`, `IDENTITY_HEADER`, `AZURE_IMDS_ENDPOINT`).

- Unchecked: `reads live process environment via io.env_get`

### `entra_config_with_workload_identity(authority: bytes, tenant_id: bytes, client_id: bytes, federated_token_file: bytes) -> EntraConfig`
Constructs an `EntraConfig` explicitly configured for AKS/Kubernetes Workload Identity.

- Returns `result.timeout_ms == 10000`

### `entra_config_with_client_secret(authority: bytes, tenant_id: bytes, client_id: bytes, client_secret: bytes) -> EntraConfig`
Constructs an `EntraConfig` explicitly configured for Service Principal client-credentials authentication.

- Returns `result.timeout_ms == 10000`

### `entra_config_with_managed_identity(identity_endpoint: bytes, identity_header: bytes, imds_endpoint: bytes, client_id: bytes) -> EntraConfig`
Constructs an `EntraConfig` explicitly configured for App Service / Container Apps Managed Identity or VM IMDS.

- Returns `result.timeout_ms == 10000`

### `entra_config_with_ca_pem(cfg: EntraConfig, ca_pem: bytes) -> EntraConfig`
Returns a copy of `cfg` configured with custom root CA PEM `ca_pem` for TLS 1.3 verification.

- Returns `len(result.ca_pem) == len(ca_pem)`

### `entra_config_with_timeout(cfg: EntraConfig, timeout_ms: int) -> EntraConfig`
Returns a copy of `cfg` with HTTP request timeout `timeout_ms` (clamped to `>= 100`).

- Returns `result.timeout_ms >= 100`

### `entra_acquire_workload_identity(cfg: EntraConfig, scope: bytes) -> EntraToken`
Reads the projected OIDC JWT from `cfg.federated_token_file` and exchanges it at Microsoft Entra ID over TLS 1.3 for a short-lived `EntraToken` scoped to `scope`.

- Unchecked: `reads projected token file and performs live TLS 1.3 Entra ID HTTP POST`

### `entra_acquire_client_secret(cfg: EntraConfig, scope: bytes) -> EntraToken`
Acquires an Entra ID token using `cfg.client_id` and `cfg.client_secret` via OAuth2 `client_credentials`.

- Unchecked: `performs live TLS 1.3 Entra ID HTTP POST`

### `entra_acquire_managed_identity(cfg: EntraConfig, scope: bytes) -> EntraToken`
Acquires an Entra ID token from Azure App Service / Container Apps (`IDENTITY_ENDPOINT` + `X-IDENTITY-HEADER`) or Azure VM IMDS (`Metadata: true`), automatically converting `/.default` scopes to resource URIs.

- Unchecked: `performs live Managed Identity / IMDS HTTP GET`

### `entra_acquire_token(cfg: EntraConfig, scope: bytes) -> EntraToken`
Executes the Azure DefaultAzureCredential chain: (1) Workload Identity if `federated_token_file` is configured, (2) Service Principal if `client_secret` is configured, (3) Managed Identity (`IDENTITY_ENDPOINT` or IMDS).

- Unchecked: `executes live Azure credential acquisition chain`

### `entra_get_or_refresh(cfg: EntraConfig, scope: bytes, cached: EntraToken, margin_sec: int) -> EntraToken`
Returns `cached` without network I/O when `entra_token_is_fresh(cached, now_sec, margin_sec)` holds; otherwise acquires a fresh token via `entra_acquire_token`.

- Given `margin_sec >= 0 and margin_sec <= 86400`
- Unchecked: `uses live clock.now_ns and optional Entra token refresh`
