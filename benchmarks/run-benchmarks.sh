#!/usr/bin/env bash
# Builds the local Terrane toolchain Containerfile and runs full live container
# contract compliance + smoke benchmarks for `benchmarks/web_frameworks` and
# `benchmarks/httparena` (including a real PostgreSQL 17 container for HttpArena).
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUITE="${1:-all}"

if [ -n "${TERRANE_CONTAINER_CLI:-}" ]; then
  CTR="$TERRANE_CONTAINER_CLI"
elif command -v podman >/dev/null 2>&1; then
  CTR="podman"
elif command -v docker >/dev/null 2>&1; then
  CTR="docker"
else
  echo "error: neither podman nor docker found on PATH" >&2
  exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) TRIPLE="x86_64-unknown-linux-gnu" ;;
  aarch64|arm64) TRIPLE="aarch64-unknown-linux-gnu" ;;
  *) echo "error: unsupported host arch $ARCH" >&2; exit 1 ;;
esac

BIN_DIR="${TERRANE_BIN_DIR:-${REPO_ROOT}/.terrane/bootstrap/bin}"
if [ ! -x "${BIN_DIR}/terrane" ]; then
  echo "error: expected bootstrapped toolchain in ${BIN_DIR}; run ./scripts/bootstrap-stage0.sh first" >&2
  exit 1
fi

TMP_STAGE="$(mktemp -d /tmp/terrane-bench-stage.XXXXXX)"
NET_NAME="terrane-bench-net-$$"
WF_CTR="terrane-bench-wf-$$"
HA_CTR="terrane-bench-ha-$$"
PG_CTR="terrane-bench-pg-$$"

cleanup() {
  "$CTR" rm -f "$WF_CTR" "$HA_CTR" "$PG_CTR" >/dev/null 2>&1 || true
  "$CTR" network rm "$NET_NAME" >/dev/null 2>&1 || true
  rm -rf "$TMP_STAGE"
}
trap cleanup EXIT

CPU_LIMIT_ARGS=()
if [ "$CTR" = "docker" ]; then
  CPU_LIMIT_ARGS=(--cpuset-cpus=0-3)
elif grep -qw cpuset /sys/fs/cgroup/user.slice/user-"$(id -u)".slice/cgroup.controllers 2>/dev/null; then
  CPU_LIMIT_ARGS=(--cpuset-cpus=0-3)
fi

build_local_toolchain_image() {
  echo "==> Staging local release archive (${TRIPLE}) and building Containerfile -> terrane-local:dev"
  mkdir -p "${TMP_STAGE}/pkg/plates" "${TMP_STAGE}/ctx/dist"
  cp "${BIN_DIR}/terrane" "${BIN_DIR}/terrane-verify" "${BIN_DIR}/terrane-build" \
     "${BIN_DIR}/terrane-net" "${BIN_DIR}/terrane-mcp" "${TMP_STAGE}/pkg/"
  (cd "$REPO_ROOT" && tar --exclude='*/tests' --exclude='*/.trn/build' -cf - plates/std plates/ext plates/ffi) \
    | tar -xf - -C "${TMP_STAGE}/pkg"
  tar -C "${TMP_STAGE}/pkg" -czf "${TMP_STAGE}/ctx/dist/terrane-native-${TRIPLE}.tar.gz" \
    terrane terrane-verify terrane-build terrane-net terrane-mcp plates
  cp "${REPO_ROOT}/Containerfile" "${TMP_STAGE}/ctx/Containerfile"
  "$CTR" build -f "${TMP_STAGE}/ctx/Containerfile" \
    --build-arg BUILD_SOURCE=dist \
    -t localhost/terrane-local:dev "${TMP_STAGE}/ctx"
}

run_web_frameworks() {
  echo "==> Building benchmarks/web_frameworks/Dockerfile"
  "$CTR" build \
    --build-arg TERRANE_IMAGE=localhost/terrane-local:dev \
    -t localhost/terrane-bench-web-frameworks:dev \
    "${REPO_ROOT}/benchmarks/web_frameworks"

  echo "==> Starting web_frameworks container on 127.0.0.1:13000"
  "$CTR" run -d --name "$WF_CTR" --label terrane.testcontainer=1 \
    "${CPU_LIMIT_ARGS[@]}" \
    -p 127.0.0.1:13000:3000 \
    localhost/terrane-bench-web-frameworks:dev >/dev/null

  python3 - <<'PY'
import email.utils, hashlib, http.client, json, re, socket, time, urllib.error, urllib.request

BASE = "http://127.0.0.1:13000"
IMF_FIXDATE = re.compile(
    r"^(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun), \d{2} "
    r"(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) "
    r"\d{4} \d{2}:\d{2}:\d{2} GMT$"
)

for _ in range(60):
    try:
        with urllib.request.urlopen(BASE + "/", timeout=1) as r:
            if r.status == 200:
                break
    except Exception:
        time.sleep(0.1)
else:
    raise RuntimeError("web_frameworks container failed to start")

def check_date_header(headers):
    vals = headers.get_all("Date") or []
    assert len(vals) == 1, f"expected 1 Date header, got {vals!r}"
    assert IMF_FIXDATE.match(vals[0]), f"Date not IMF-fixdate: {vals[0]!r}"
    ts = email.utils.parsedate_to_datetime(vals[0]).timestamp()
    drift = abs(time.time() - ts)
    assert drift <= 60, f"Date header drift {drift:.1f}s > 60s ({vals[0]!r})"
    assert not headers.get_all("Content-Encoding"), "unexpected Content-Encoding"

def req(method, path, body=None, headers=None):
    r = urllib.request.Request(BASE + path, data=body, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(r, timeout=10) as resp:
            if 200 <= resp.status < 300:
                check_date_header(resp.headers)
            return resp.status, resp.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

# 1. GET /
assert req("GET", "/") == (200, b"")
# 2. GET /user/{id}
assert req("GET", "/user/00000042") == (200, b'{"id":"00000042"}')
assert req("GET", "/user/00000000") == (200, b'{"id":"00000000"}')
assert req("GET", "/user/%30%30%30%30%30%30%34%32") == (200, b'{"id":"00000042"}')
assert req("GET", "/user/42")[0] in (400, 404)
assert req("GET", "/user/0000004a")[0] in (400, 404)
# 3. POST /user
assert req("POST", "/user", b"") == (200, b"")
# 4. GET /serialization
st, b = req("GET", "/serialization?seed=abcdefgh")
assert st == 200 and json.loads(b) == [{"seed": "abcdefgh"}] * 100
assert req("GET", "/serialization?seed=abcdefgh&%73eed=zzzzzzzz")[0] == 400
assert req("GET", "/serialization?seed=ABCDEFGH")[0] == 400
assert req("GET", "/serialization?seed=abcdefgh&extra=1")[0] == 400
# 5. POST /deserialization
items = [{"id": 2.0 if i == 2 else i, "name": f"User {i}"} for i in range(100)]
payload = json.dumps({"items": items}).encode()
assert req("POST", "/deserialization", payload, {"Content-Type": "application/json; charset=utf-8"}) == (200, b'{"count":100,"checksum":4950}')
assert req("POST", "/deserialization", payload, {"Content-Type": "application/problem+json"}) == (200, b'{"count":100,"checksum":4950}')
assert req("POST", "/deserialization", payload, {"Content-Type": "text/x-json"}) == (200, b'{"count":100,"checksum":4950}')
assert req("POST", "/deserialization", b"{bad", {"Content-Type": "text/plain", "Accept": "application/json"})[0] == 415
assert req("POST", "/deserialization?seed=abcdefgh", payload, {"Content-Type": "application/json"})[0] == 400
assert req("POST", "/deserialization", json.dumps({"items": [{"id": 2.5}] + items[1:]}).encode(), {"Content-Type": "application/json"})[0] == 400
# 6. POST /upload (256 KiB file + unselected filename="" + empty file + repeated file rejection)
big = bytes([97]) + (b"T" * 262142) + bytes([100])
bnd = b"----WebFrameworksV2Boundary"
mp = (
    b"--" + bnd + b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"\"\r\n\r\nignored\r\n"
    b"--" + bnd + b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"upload.bin\"\r\n"
    b"Content-Type: application/octet-stream\r\n\r\n" + big + b"\r\n"
    b"--" + bnd + b"--\r\n"
)
st, b = req("POST", "/upload", mp, {"Content-Type": f"multipart/form-data; boundary={bnd.decode()}"})
assert st == 200 and json.loads(b) == {"first_byte": 97, "last_byte": 100, "checksum": hashlib.sha256(big).hexdigest()}, (st, b)
mp_empty = b"--" + bnd + b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"empty.bin\"\r\n\r\n\r\n--" + bnd + b"--\r\n"
st, b = req("POST", "/upload", mp_empty, {"Content-Type": f'multipart/form-data; boundary="{bnd.decode()}"'})
assert st == 200 and json.loads(b) == {"first_byte": None, "last_byte": None, "checksum": hashlib.sha256(b"").hexdigest()}
mp_dup = (
    b"--" + bnd + b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.bin\"\r\n\r\na\r\n"
    b"--" + bnd + b"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"b.bin\"\r\n\r\nb\r\n"
    b"--" + bnd + b"--\r\n"
)
assert req("POST", "/upload", mp_dup, {"Content-Type": f"multipart/form-data; boundary={bnd.decode()}"})[0] == 400
assert req("POST", "/upload", b"bad", {"Content-Type": "text/plain"})[0] == 415
assert req("POST", "/upload", mp_empty, {"Content-Type": "multipart/form-data"})[0] == 400

# Quick keep-alive throughput smoke check (2000 sequential keep-alive requests)
conn = http.client.HTTPConnection("127.0.0.1", 13000, timeout=5)
t0 = time.perf_counter()
for _ in range(2000):
    conn.request("GET", "/user/00000042")
    r = conn.getresponse()
    assert r.status == 200 and r.read() == b'{"id":"00000042"}'
dt = time.perf_counter() - t0
conn.close()
print(f"WEB_FRAMEWORKS_CONTAINER_OK (6/6 v2 routes + edge cases + 256 KiB upload; single-conn keep-alive {2000/dt:,.0f} req/s)")
PY
  "$CTR" rm -f "$WF_CTR" >/dev/null 2>&1 || true
}

run_httparena() {
  echo "==> Building benchmarks/httparena/Dockerfile"
  "$CTR" build \
    --build-arg TERRANE_IMAGE=localhost/terrane-local:dev \
    -t localhost/terrane-bench-httparena:dev \
    "${REPO_ROOT}/benchmarks/httparena"

  echo "==> Preparing /data/dataset.json and /data/static fixtures + ephemeral Postgres 17"
  mkdir -p "${TMP_STAGE}/data/static"
  python3 - "${TMP_STAGE}/data" <<'PY'
import gzip, json, pathlib, sys
d = pathlib.Path(sys.argv[1])
items = [
    {
        "id": i,
        "name": f"Item {i}",
        "category": "electronics" if i % 2 == 0 else "books",
        "price": 10 + i,
        "quantity": 2 + (i % 5),
        "active": (i % 2 == 0),
        "tags": ["fast", "verified"],
        "rating": {"score": 4 + (i % 2), "count": 10 * i},
    }
    for i in range(1, 51)
]
(d / "dataset.json").write_text(json.dumps(items), encoding="utf-8")
hello = b"Hello from HttpArena static file!\n" * 64
(d / "static" / "app.js").write_bytes(hello)
(d / "static" / "app.js.gz").write_bytes(gzip.compress(hello))
(d / "static" / "plain.txt").write_bytes(b"identity-only\n")
PY

  "$CTR" network create "$NET_NAME" >/dev/null
  "$CTR" run -d --name "$PG_CTR" --network "$NET_NAME" --label terrane.testcontainer=1 \
    -e POSTGRES_USER=bench -e POSTGRES_PASSWORD=benchpass -e POSTGRES_DB=arena \
    docker.io/library/postgres:17-alpine >/dev/null

  for _ in $(seq 1 60); do
    if "$CTR" exec "$PG_CTR" pg_isready -h 127.0.0.1 -U bench -d arena >/dev/null 2>&1 \
       && "$CTR" exec "$PG_CTR" psql -h 127.0.0.1 -U bench -d arena -c 'SELECT 1' >/dev/null 2>&1; then
      break
    fi
    sleep 0.25
  done

  "$CTR" exec -i "$PG_CTR" psql -h 127.0.0.1 -U bench -d arena -v ON_ERROR_STOP=1 <<'SQL'
CREATE TABLE items (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  category TEXT NOT NULL,
  price INTEGER NOT NULL,
  quantity INTEGER NOT NULL,
  active BOOLEAN NOT NULL,
  tags JSONB NOT NULL,
  rating_score INTEGER NOT NULL,
  rating_count INTEGER NOT NULL
);
INSERT INTO items VALUES
  (1, 'Widget A', 'hardware', 15, 3, true, '["a","b"]', 5, 12),
  (2, 'Widget B', 'hardware', 45, 2, false, '["c"]', 4, 8),
  (3, 'Expensive C', 'hardware', 99, 1, true, '[]', 5, 1);

CREATE TABLE fortune (
  id INTEGER PRIMARY KEY,
  message TEXT NOT NULL
);
INSERT INTO fortune VALUES
  (1, 'fortune: No such file or directory'),
  (2, 'A computer scientist is someone who fixes things that aren''t broken.'),
  (3, 'After enough decimal places, nobody gives a damn.'),
  (4, 'A bad random number generator: 1, 1, 1, 1, 1, 4.33e+67, 1, 1, 1'),
  (5, 'A computer program does what you tell it to do, not what you want it to do.'),
  (6, 'Emacs is a nice operating system, but I prefer UNIX. — Tom Christaensen'),
  (7, 'Any program that runs right is obsolete.'),
  (8, 'A list is only as strong as its weakest link. — Donald Knuth'),
  (9, 'Feature: A bug with seniority.'),
  (10, 'Computers make very fast, very accurate mistakes.'),
  (11, '<script>alert("This should not be displayed in a browser alert box.");</script>'),
  (12, 'フレームワークのベンチマーク');
INSERT INTO fortune (id, message)
SELECT g, CASE g % 7
    WHEN 0 THEN 'Adage #' || g || ': "Premature optimization is the root of all evil." — D. Knuth'
    WHEN 1 THEN 'Adage #' || g || ': There are 10 kinds of people: those who understand binary & those who don''t.'
    WHEN 2 THEN 'Adage #' || g || ': Walking on water & developing from a spec are easy if both are frozen — E. Berard'
    WHEN 3 THEN 'Adage #' || g || ': In theory there is no difference between theory & practice. In practice there is.'
    WHEN 4 THEN 'Adage #' || g || ': "It''s not a bug, it''s an undocumented feature." — anonymous'
    WHEN 5 THEN 'Adage #' || g || ': The cheapest, fastest & most reliable components are those that aren''t there.'
    ELSE       'Adage #' || g || ': Programs must be written for people to read & only incidentally for machines to execute.'
END
FROM generate_series(13, 200) AS g;
SQL

  echo "==> Starting httparena container on 127.0.0.1:18080 wired to Postgres + /data"
  "$CTR" run -d --name "$HA_CTR" --network "$NET_NAME" --label terrane.testcontainer=1 \
    "${CPU_LIMIT_ARGS[@]}" \
    -p 127.0.0.1:18080:8080 \
    -v "${TMP_STAGE}/data:/data:ro,Z" \
    -e "DATABASE_URL=postgres://bench:benchpass@${PG_CTR}:5432/arena" \
    -e "DATABASE_MAX_CONN=256" \
    localhost/terrane-bench-httparena:dev >/dev/null

  python3 - <<'PY'
import gzip, http.client, json, socket, time, urllib.error, urllib.request

BASE = "http://127.0.0.1:18080"
for _ in range(60):
    try:
        with urllib.request.urlopen(BASE + "/baseline11?a=1&b=1", timeout=1) as r:
            if r.status == 200 and r.read() == b"2":
                break
    except Exception:
        time.sleep(0.1)
else:
    raise RuntimeError("httparena container failed to start")

def req(method, path, body=None, headers=None):
    r = urllib.request.Request(BASE + path, data=body, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(r, timeout=10) as resp:
            return resp.status, dict(resp.headers), resp.read()
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read()

# 1. /pipeline & /baseline11 & /baseline2
st, h, b = req("GET", "/pipeline")
assert st == 200 and b == b"ok" and "text/plain" in h.get("Content-Type", "")
st, h, b = req("GET", "/baseline11?a=13&b=42")
assert st == 200 and b == b"55" and "text/plain" in h.get("Content-Type", "")
st, h, b = req("POST", "/baseline11?a=13&b=42", b"20", {"Content-Type": "text/plain"})
assert st == 200 and b == b"75"
st, h, b = req("GET", "/baseline2?a=19&b=23")
assert st == 200 and b == b"42"

# Fragmented TCP write + lowercase content-length + chunked POST /baseline11
with socket.create_connection(("127.0.0.1", 18080), timeout=5) as s:
    s.sendall(b"POST /baseline11?a=13&b=42 HTTP/1.1\r\nhost: localhost\r\ncontent-type: text/plain\r\n")
    time.sleep(0.02)
    s.sendall(b"transfer-encoding: chunked\r\nconnection: close\r\n\r\n2\r\n20\r\n0\r\n\r\n")
    raw = b""
    while True:
        c = s.recv(4096)
        if not c:
            break
        raw += c
    assert raw.startswith(b"HTTP/1.1 200 OK") and raw.endswith(b"\r\n\r\n75"), raw

# 2. /json/{count}?m={mult} identity + gzip + br
st, h, b = req("GET", "/json/12?m=3")
assert st == 200
j = json.loads(b)
assert j["count"] == 12 and len(j["items"]) == 12
assert j["items"][0]["total"] == j["items"][0]["price"] * j["items"][0]["quantity"] * 3

st, h, b = req("GET", "/json/25?m=2", headers={"Accept-Encoding": "gzip"})
assert st == 200 and h.get("Content-Encoding") == "gzip" and "Accept-Encoding" in h.get("Vary", "")
j2 = json.loads(gzip.decompress(b))
assert j2["count"] == 25 and j2["items"][0]["total"] == j2["items"][0]["price"] * j2["items"][0]["quantity"] * 2

st, h, b = req("GET", "/json/10?m=1", headers={"Accept-Encoding": "br"})
assert st == 200 and h.get("Content-Encoding") == "br" and len(b) > 0

# 3. POST /echo (512 KiB body!)
big = b"E" * 524288
st, h, b = req("POST", "/echo", big, {"Content-Type": "application/octet-stream"})
assert st == 200 and b == big, (st, len(b))

# 4. /static/* (identity, pre-compressed .gz, and path traversal rejection)
st, h, b = req("GET", "/static/plain.txt")
assert st == 200 and b == b"identity-only\n"
st, h, b = req("GET", "/static/app.js", headers={"Accept-Encoding": "gzip"})
assert st == 200 and h.get("Content-Encoding") == "gzip" and gzip.decompress(b).startswith(b"Hello from HttpArena")
st, h, b = req("GET", "/static/%2e%2e/dataset.json")
assert st in (400, 404), st

# 5. /spec (GET, HEAD, OPTIONS, POST CL + chunked 64 KiB) and /spec/headers (GET + POST)
assert req("GET", "/spec")[2] == b"spec ok"
st, h, b = req("HEAD", "/spec")
assert st == 200 and h.get("Content-Length") == "7" and b == b""
st, h, b = req("OPTIONS", "/spec")
assert st == 200 and "POST" in h.get("Allow", "")
st, h, b = req("GET", "/spec/headers", headers={"X-Terrane-Probe": "alpha"})
assert st == 200 and b"X-Terrane-Probe: alpha" in b
st, h, b = req("POST", "/spec/headers", b"read and discarded", headers={"X-Terrane-Probe": "beta"})
assert st == 200 and b"X-Terrane-Probe: beta" in b
spec_payload = bytes((i * 73 + 19) & 0xFF for i in range(65536))
st, h, b = req("POST", "/spec", spec_payload, headers={"Content-Type": ""})
assert st == 200 and b == spec_payload, (st, len(b))
with socket.create_connection(("127.0.0.1", 18080), timeout=10) as s:
    hdr = b"POST /spec HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
    s.sendall(hdr)
    for off in range(0, len(spec_payload), 8192):
        ch = spec_payload[off:off+8192]
        s.sendall(f"{len(ch):x}\r\n".encode() + ch + b"\r\n")
    s.sendall(b"0\r\n\r\n")
    raw = b""
    while True:
        c = s.recv(16384)
        if not c:
            break
        raw += c
    head_s, _, body_s = raw.partition(b"\r\n\r\n")
    assert head_s.startswith(b"HTTP/1.1 200 OK") and body_s == spec_payload, (head_s[:80], len(body_s))

# 6. Live PostgreSQL /async-db and 201-row /fortunes (matching HttpArena validate.sh)
st, h, b = req("GET", "/async-db?min=10&max=50&limit=50")
assert st == 200, (st, b)
dbj = json.loads(b)
assert dbj["count"] == 2 and [x["id"] for x in dbj["items"]] == [1, 2], dbj
assert dbj["items"][0]["tags"] == ["a", "b"] and dbj["items"][0]["rating"] == {"score": 5, "count": 12}

st, h, b = req("GET", "/fortunes")
assert st == 200 and "text/html" in h.get("Content-Type", "")
html = b.decode("utf-8")
assert "<!doctype html>" in html.lower()
tr_count = html.lower().count("<tr")
assert 201 <= tr_count <= 210, f"expected 201..210 <tr> tags, got {tr_count}"
assert 18432 <= len(b) <= 65536, f"expected 18432..65536 bytes, got {len(b)}"
assert "&lt;script&gt;alert(&quot;This should not be displayed in a browser alert box.&quot;);&lt;/script&gt;" in html, html
assert "<script>alert" not in html
assert "Additional fortune added at request time." in html
assert "aren&#39;t broken." in html
# Verify sorted order: '<script>...' < 'A computer...' < 'Additional...' < 'fortune:...'
assert html.index("&lt;script&gt;") < html.index("A computer") < html.index("Additional") < html.index("fortune:")

# Quick pipelined keep-alive throughput check
with socket.create_connection(("127.0.0.1", 18080), timeout=5) as s:
    pipe = b"GET /pipeline HTTP/1.1\r\nHost: localhost\r\n\r\n" * 16
    t0 = time.perf_counter()
    iters = 500
    for _ in range(iters):
        s.sendall(pipe)
        got = 0
        # Wait for 16 "ok" responses
        buf = b""
        while buf.count(b"\r\n\r\nok") < 16:
            buf += s.recv(4096)
    dt = time.perf_counter() - t0
print(f"HTTPARENA_CONTAINER_OK (all profiles + gzip/br + 512 KiB echo + live Postgres async-db & fortunes; single-conn 16x pipeline {(iters*16)/dt:,.0f} req/s)")
PY
  "$CTR" rm -f "$HA_CTR" "$PG_CTR" >/dev/null 2>&1 || true
  "$CTR" network rm "$NET_NAME" >/dev/null 2>&1 || true
}

build_local_toolchain_image

case "$SUITE" in
  all)
    run_web_frameworks
    run_httparena
    ;;
  web_frameworks)
    run_web_frameworks
    ;;
  httparena)
    run_httparena
    ;;
  *)
    echo "usage: $0 [all|web_frameworks|httparena]" >&2
    exit 2
    ;;
esac
