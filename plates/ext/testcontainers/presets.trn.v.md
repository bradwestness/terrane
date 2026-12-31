# ext/testcontainers/presets

Pinned, Podman- and Docker-compatible `ContainerSpec` presets (using fully-qualified OCI image
references) for Terrane's pure-Terrane database and messaging clients: PostgreSQL 17, Redis 7,
MySQL 8.4, Microsoft SQL Server 2022, MongoDB 7 (with Zstd wire compression enabled),
Apache Kafka 3.9 (single-node KRaft, zero ZooKeeper), ClickHouse 24, Apache Cassandra 4.1,
NATS 2 (with JetStream enabled), and RabbitMQ 4.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `tc_postgres_spec(password: bytes, db: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/postgres:17-alpine` on port `5432` with
`POSTGRES_USER=postgres`, `POSTGRES_PASSWORD`, `POSTGRES_DB`, and `pg_isready` exec readiness.
- Returns `result.exposed_port == 5432 and result.wait_kind == 2`

### `tc_redis_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/redis:7-alpine` on port `6379` with
`redis-cli ping` exec readiness.
- Returns `result.exposed_port == 6379 and result.wait_kind == 2`

### `tc_mysql_spec(root_password: bytes, db: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/mysql:8.4` on port `3306` with
`MYSQL_ROOT_PASSWORD`, `MYSQL_DATABASE`, and `mysqladmin ping` exec readiness.
- Returns `result.exposed_port == 3306 and result.wait_kind == 2`

### `tc_mssql_spec(sa_password: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `mcr.microsoft.com/mssql/server:2022-latest` on port `1433` with
`ACCEPT_EULA=Y`, `MSSQL_PID=Developer`, `MSSQL_SA_PASSWORD`, and log readiness waiting for
`"Recovery is complete"`.
- Returns `result.exposed_port == 1433 and result.wait_kind == 1`

### `tc_mongo_spec(username: bytes, password: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/mongo:7` on port `27017` with
`MONGO_INITDB_ROOT_USERNAME`, `MONGO_INITDB_ROOT_PASSWORD`, Zstd network message compression
enabled (`--networkMessageCompressors snappy,zstd,zlib`), and `mongosh` ping exec readiness.
- Returns `result.exposed_port == 27017 and result.wait_kind == 2`

### `tc_kafka_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/apache/kafka:3.9.0` on port `9092` configured as a
single-node KRaft broker+controller (no ZooKeeper) waiting for `"Kafka Server started"`.
- Returns `result.exposed_port == 9092 and result.wait_kind == 1`

### `tc_clickhouse_spec(password: bytes, db: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/clickhouse/clickhouse-server:24-alpine` on port `8123`
with `CLICKHOUSE_USER=default`, `CLICKHOUSE_PASSWORD`, `CLICKHOUSE_DB`, and `/ping` exec readiness.
- Returns `result.exposed_port == 8123 and result.wait_kind == 2`

### `tc_cassandra_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/cassandra:4.1` on port `9042` with compact
container heap sizing and `cqlsh` exec readiness.
- Returns `result.exposed_port == 9042 and result.wait_kind == 2`

### `tc_nats_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/nats:2-alpine` on port `4222` with JetStream
enabled (`-js`) waiting for `"Server is ready"` in container logs.
- Returns `result.exposed_port == 4222 and result.wait_kind == 1`

### `tc_rabbitmq_spec(user: bytes, password: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/rabbitmq:4-alpine` on port `5672` with
`RABBITMQ_DEFAULT_USER`, `RABBITMQ_DEFAULT_PASS`, and log readiness waiting for
`"Server startup complete"`.
- Returns `result.exposed_port == 5672 and result.wait_kind == 1`

### `tc_s3_spec(access_key: bytes, secret_key: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/rustfs/rustfs:latest` (S3-compatible object store) on
port `9000` with `RUSTFS_ACCESS_KEY`, `RUSTFS_SECRET_KEY`, and HTTP `/health` exec readiness.
- Returns `result.exposed_port == 9000 and result.wait_kind == 2`

### `tc_dynamodb_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/amazon/dynamodb-local:latest` on port `8000` running
`-jar DynamoDBLocal.jar -inMemory -sharedDb` with HTTP `curl` exec readiness.
- Returns `result.exposed_port == 8000 and result.wait_kind == 2`

### `tc_qdrant_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/qdrant/qdrant:v1.13.4` on port `6333` with log readiness
waiting for `"Qdrant HTTP listening"`.
- Returns `result.exposed_port == 6333 and result.wait_kind == 1`

### `tc_influxdb_spec(org: bytes, bucket: bytes, token: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `docker.io/library/influxdb:2-alpine` on port `8086` initialized
in automated setup mode with `(org, bucket, token)` and `influx ping` exec readiness.
- Returns `result.exposed_port == 8086 and result.wait_kind == 2`

### `tc_libsql_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `ghcr.io/tursodatabase/libsql-server:latest` (`sqld`) on port `8080`
with `SQLD_NODE=primary` and log readiness waiting for `"listening for incoming user HTTP connection"`.
- Returns `result.exposed_port == 8080 and result.wait_kind == 1`

### `tc_servicebus_emulator_spec(sql_host: bytes, sa_password: bytes) -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for `mcr.microsoft.com/azure-messaging/servicebus-emulator:latest` on
AMQP 1.0 port `5672` configured with `SQL_SERVER=sql_host`, `MSSQL_SA_PASSWORD=sa_password`,
`ACCEPT_EULA=Y`, `SQL_WAIT_INTERVAL=1`, and log readiness waiting for
`"Emulator Service is Successfully Up"`.
- Returns `result.exposed_port == 5672 and result.wait_kind == 1`

### `tc_stratadb_emulator_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for the lightweight in-memory **StrataDB Emulator**
(`ghcr.io/bradwestness/stratadb-emulator:latest`) exposing the Connect / HTTP-JSON gateway, SSE
change feed, Web Inspector UI, and `/readyz` on port `8080` (`STRATA_IN_MEMORY=true`,
`STRATA_NODE_ID=emulator-1`, `STRATA_ZONE=local`) with native `/usr/local/bin/strata-node
healthcheck` exec readiness (`WAIT_EXEC`).
- Returns `result.exposed_port == 8080 and result.wait_kind == 2`

### `tc_mailpit_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for **Mailpit** (`docker.io/axllent/mailpit:latest`) exposing the SMTP
sink on port `1025` (with Web/REST API UI) and log readiness waiting for `"accessible via"`.
- Returns `result.exposed_port == 1025 and result.wait_kind == 1`

### `tc_otel_collector_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for the **OpenTelemetry Collector Contrib**
(`docker.io/otel/opentelemetry-collector-contrib:latest`) exposing OTLP/HTTP on port `4318` with
log readiness waiting for `"Everything is ready"`.
- Returns `result.exposed_port == 4318 and result.wait_kind == 1`

### `tc_jaeger_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for **Jaeger All-in-One** (`docker.io/jaegertracing/all-in-one:latest`)
exposing the query UI/HTTP API on port `16686` with `COLLECTOR_OTLP_ENABLED=true` and log readiness
waiting for `"Starting HTTP server"`.
- Returns `result.exposed_port == 16686 and result.wait_kind == 1`

### `tc_azurite_spec() -> ext/testcontainers/spec::ContainerSpec`
Returns a `ContainerSpec` for **Azurite** (`mcr.microsoft.com/azure-storage/azurite:latest`, Azure
Storage Blob/Queue/Table emulator) exposing the Blob service on port `10000` with log readiness
waiting for `"Azurite Blob service is successfully listening"`.
- Returns `result.exposed_port == 10000 and result.wait_kind == 1`
