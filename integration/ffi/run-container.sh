#!/usr/bin/env bash
# Runs Terrane's real-library FFI integration suites inside pinned OCI containers
# (supports both podman and docker; zero C mock shims).
#
# Usage:
#   ./integration/ffi/run-container.sh [embedded_db|odbc|krb5|desktop|all]
set -euo pipefail

SUITE="${1:-all}"
REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TERRANE_BIN="${TERRANE_BIN:-$REPO_ROOT/.terrane/bootstrap/bin/terrane}"
CONTAINER_CLI="${TERRANE_CONTAINER_CLI:-}"
if [ -z "$CONTAINER_CLI" ]; then
  if command -v podman >/dev/null 2>&1; then
    CONTAINER_CLI="podman"
  elif command -v docker >/dev/null 2>&1; then
    CONTAINER_CLI="docker"
  else
    echo "error: neither podman nor docker found in PATH" >&2
    exit 1
  fi
fi

if [ ! -x "$TERRANE_BIN" ]; then
  echo "error: terrane binary not found at $TERRANE_BIN (run ./scripts/bootstrap-stage0.sh first)" >&2
  exit 1
fi

TMP_BIN_DIR="$(mktemp -d -t terrane-ffi-int-XXXXXX)"
trap 'rm -rf "$TMP_BIN_DIR"' EXIT

VOL_OPTS="ro"
if [ "$CONTAINER_CLI" = "podman" ]; then
  VOL_OPTS="ro,Z"
fi

run_in_debian() {
  local name="$1"
  local script="$2"
  echo "==> [ffi-integration] Running suite: $name ($CONTAINER_CLI, debian:bookworm-slim)"
  "$CONTAINER_CLI" run --rm \
    --label terrane.testcontainer=1 \
    -v "$TMP_BIN_DIR:/work/bin:$VOL_OPTS" \
    docker.io/library/debian:bookworm-slim \
    bash -euo pipefail -c "$script"
}

cd "$REPO_ROOT"

run_embedded_db() {
  "$TERRANE_BIN" build integration/ffi/embedded_db --native --target linux-x86_64 -o "$TMP_BIN_DIR/ffi_embedded_db"
  chmod +x "$TMP_BIN_DIR/ffi_embedded_db"
  run_in_debian "embedded_db" '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends libsqlite3-0 liblmdb0 librocksdb-dev curl unzip ca-certificates >/dev/null
    curl -fsSL "https://github.com/duckdb/duckdb/releases/download/v1.2.1/libduckdb-linux-amd64.zip" -o /tmp/duckdb.zip
    unzip -q -o /tmp/duckdb.zip libduckdb.so -d /usr/local/lib
    ldconfig
    mkdir -p /tmp/trn_db/lmdb /tmp/trn_db/rocksdb
    ROCKS_LIB="$(find /usr/lib /lib -name "librocksdb.so*" 2>/dev/null | head -n 1)"
    echo "Using RocksDB: $ROCKS_LIB"
    /work/bin/ffi_embedded_db --dir /tmp/trn_db --duckdb-lib /usr/local/lib/libduckdb.so --rocksdb-lib "$ROCKS_LIB"
  '
}

run_odbc() {
  "$TERRANE_BIN" build integration/ffi/odbc --native --target linux-x86_64 -o "$TMP_BIN_DIR/ffi_odbc"
  chmod +x "$TMP_BIN_DIR/ffi_odbc"
  run_in_debian "odbc" '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends unixodbc libsqliteodbc >/dev/null
    /work/bin/ffi_odbc --conn "Driver=SQLite3;Database=/tmp/trn_odbc.db;"
  '
}

run_krb5() {
  "$TERRANE_BIN" build integration/ffi/krb5 --native --target linux-x86_64 -o "$TMP_BIN_DIR/ffi_krb5"
  chmod +x "$TMP_BIN_DIR/ffi_krb5"
  run_in_debian "krb5" '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends krb5-kdc krb5-admin-server krb5-user libkrb5-dev gcc libc6-dev >/dev/null

    echo "127.0.0.1 db.terrane.test kdc.terrane.test" >> /etc/hosts
    cat >/etc/krb5.conf <<EOF
[libdefaults]
  default_realm = TERRANE.TEST
  dns_lookup_realm = false
  dns_lookup_kdc = false
  rdns = false
  forwardable = true

[realms]
  TERRANE.TEST = {
    kdc = 127.0.0.1:8888
    admin_server = 127.0.0.1:8749
  }

[domain_realm]
  .terrane.test = TERRANE.TEST
  terrane.test = TERRANE.TEST
EOF
    cat >/etc/krb5kdc/kdc.conf <<EOF
[kdcdefaults]
  kdc_ports = 8888
  kdc_tcp_ports = 8888

[realms]
  TERRANE.TEST = {
    database_name = /var/lib/krb5kdc/principal
    key_stash_file = /etc/krb5kdc/stash
    max_life = 10h 0m 0s
    max_renewable_life = 7d 0h 0m 0s
    supported_enctypes = aes256-cts-hmac-sha1-96:normal aes128-cts-hmac-sha1-96:normal
  }
EOF
    rm -f /var/lib/krb5kdc/principal* /etc/krb5kdc/stash
    kdb5_util create -r TERRANE.TEST -s -P masterpass >/dev/null
    kadmin.local -q "addprinc -randkey alice@TERRANE.TEST" >/dev/null
    kadmin.local -q "addprinc -randkey postgres/db.terrane.test@TERRANE.TEST" >/dev/null
    kadmin.local -q "ktadd -k /tmp/alice.keytab alice@TERRANE.TEST" >/dev/null
    kadmin.local -q "ktadd -k /tmp/postgres.keytab postgres/db.terrane.test@TERRANE.TEST" >/dev/null

    krb5kdc -n &
    KDC_PID=$!
    trap "kill $KDC_PID 2>/dev/null || true" EXIT
    sleep 1

    export KRB5CCNAME=FILE:/tmp/krb5cc_alice
    kinit -kt /tmp/alice.keytab alice@TERRANE.TEST
    klist

    # Run Terrane native ffi/krb5 binary to mint REAL KRB5 AP-REQ and SPNEGO tokens!
    /work/bin/ffi_krb5 --spn postgres@db.terrane.test --out-krb5 /tmp/krb5.tok --out-spnego /tmp/spnego.tok

    # Cryptographically accept BOTH tokens with real MIT Kerberos gss_accept_sec_context!
    cat >/tmp/accept_verify.c <<EOF
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <gssapi/gssapi.h>

static int verify_tok(const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); return 1; }
    fseek(f, 0, SEEK_END);
    long sz = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *buf = malloc((size_t)sz);
    if (fread(buf, 1, (size_t)sz, f) != (size_t)sz) return 2;
    fclose(f);

    OM_uint32 maj, min, flags = 0;
    gss_ctx_id_t ctx = GSS_C_NO_CONTEXT;
    gss_name_t src_name = GSS_C_NO_NAME;
    gss_buffer_desc in_tok = { (size_t)sz, buf };
    gss_buffer_desc out_tok = GSS_C_EMPTY_BUFFER;
    maj = gss_accept_sec_context(&min, &ctx, GSS_C_NO_CREDENTIAL, &in_tok,
                                 GSS_C_NO_CHANNEL_BINDINGS, &src_name, NULL,
                                 &out_tok, &flags, NULL, NULL);
    free(buf);
    if (GSS_ERROR(maj)) {
        fprintf(stderr, "gss_accept_sec_context failed on %s: maj=0x%x min=0x%x\n", path, maj, min);
        return 3;
    }
    gss_buffer_desc disp = GSS_C_EMPTY_BUFFER;
    maj = gss_display_name(&min, src_name, &disp, NULL);
    if (GSS_ERROR(maj)) return 4;
    printf("ACCEPTED %s -> principal=%.*s\n", path, (int)disp.length, (char*)disp.value);
    int ok = (disp.length == strlen("alice@TERRANE.TEST") &&
              memcmp(disp.value, "alice@TERRANE.TEST", disp.length) == 0);
    gss_release_buffer(&min, &disp);
    gss_release_buffer(&min, &out_tok);
    gss_release_name(&min, &src_name);
    gss_delete_sec_context(&min, &ctx, GSS_C_NO_BUFFER);
    return ok ? 0 : 5;
}

int main(void) {
    if (verify_tok("/tmp/krb5.tok") != 0) return 10;
    if (verify_tok("/tmp/spnego.tok") != 0) return 11;
    printf("MIT_KDC_GSS_ACCEPT_BOTH_OK\n");
    return 0;
}
EOF
    gcc /tmp/accept_verify.c -lgssapi_krb5 -o /tmp/accept_verify
    KRB5_KTNAME=/tmp/postgres.keytab /tmp/accept_verify
  '
}

run_in_debian_stdin() {
  local name="$1"
  echo "==> [ffi-integration] Running suite: $name ($CONTAINER_CLI, debian:bookworm-slim)"
  "$CONTAINER_CLI" run --rm -i \
    --label terrane.testcontainer=1 \
    -v "$TMP_BIN_DIR:/work/bin:$VOL_OPTS" \
    docker.io/library/debian:bookworm-slim \
    bash -euo pipefail
}

run_desktop() {
  "$TERRANE_BIN" build integration/ffi/desktop --native --target linux-x86_64 -o "$TMP_BIN_DIR/ffi_desktop"
  "$TERRANE_BIN" build examples/host_telemetry --native --target linux-x86_64 -o "$TMP_BIN_DIR/host_telemetry"
  chmod +x "$TMP_BIN_DIR/ffi_desktop" "$TMP_BIN_DIR/host_telemetry"
  run_in_debian_stdin "desktop" <<'OUTER'
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends \
      xvfb xauth dbus dbus-x11 gnome-keyring libwebkit2gtk-4.1-0 libgtk-3-0 libnotify4 libsecret-1-0 \
      python3 python3-dbus python3-gi gir1.2-glib-2.0 ca-certificates >/dev/null

    cat >/tmp/dbus_notify_daemon.py <<'PYEOF'
import dbus, dbus.service, dbus.mainloop.glib, json
from gi.repository import GLib

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
name = dbus.service.BusName("org.freedesktop.Notifications", bus)

class NotifyDaemon(dbus.service.Object):
    def __init__(self):
        super().__init__(bus, "/org/freedesktop/Notifications")
        self.nid = 0
    @dbus.service.method("org.freedesktop.Notifications", out_signature="as")
    def GetCapabilities(self):
        return ["body", "persistence"]
    @dbus.service.method("org.freedesktop.Notifications", out_signature="ssss")
    def GetServerInformation(self):
        return ("terrane-test-notify", "terrane", "1.0", "1.2")
    @dbus.service.method("org.freedesktop.Notifications", in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app_name, replaces_id, app_icon, summary, body, actions, hints, timeout):
        self.nid += 1
        with open("/tmp/notify_log.jsonl", "a") as f:
            f.write(json.dumps({
                "app": str(app_name), "summary": str(summary),
                "body": str(body), "timeout": int(timeout),
                "urgency": int(hints.get("urgency", 1)),
            }) + "\n")
        return dbus.UInt32(self.nid)

NotifyDaemon()
with open("/tmp/notify_ready", "w") as f:
    f.write("ok\n")
GLib.MainLoop().run()
PYEOF

    cat >/tmp/run_desk.sh <<'INNER'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$HOME/.local/share/keyrings"
cat >"$HOME/.local/share/keyrings/Default_keyring.keyring" <<'KREOF'
[keyring]
display-name=default
ctime=0
mtime=0
lock-on-idle=false
lock-after=false
KREOF
printf 'Default_keyring' >"$HOME/.local/share/keyrings/default"
chmod 700 "$HOME/.local/share/keyrings"
chmod 600 "$HOME/.local/share/keyrings/Default_keyring.keyring" "$HOME/.local/share/keyrings/default"
eval "$(gnome-keyring-daemon --components=secrets --start 2>/dev/null || true)"
python3 /tmp/dbus_notify_daemon.py &
NPID=$!
trap 'kill "$NPID" 2>/dev/null || true' EXIT
for _ in $(seq 1 30); do [ -f /tmp/notify_ready ] && break; sleep 0.1; done

/work/bin/ffi_desktop

cat /tmp/notify_log.jsonl
grep -q "Host Telemetry Alert" /tmp/notify_log.jsonl
grep -q "CPU 94% on live dbus" /tmp/notify_log.jsonl

/work/bin/host_telemetry --desktop --max-ticks 2 --export-svg /tmp/ht.svg --export-csv /tmp/ht.csv
grep -q "<svg " /tmp/ht.svg
grep -q "seq,cpu_pct,mem_pct,gpu_pct,temp_c" /tmp/ht.csv
echo "REAL_DESKTOP_AND_HOST_TELEMETRY_ALL_OK"
INNER
    chmod +x /tmp/run_desk.sh
    xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- /tmp/run_desk.sh
OUTER
}

case "$SUITE" in
  embedded_db) run_embedded_db ;;
  odbc)        run_odbc ;;
  krb5)        run_krb5 ;;
  desktop)     run_desktop ;;
  all)
    run_embedded_db
    run_odbc
    run_krb5
    run_desktop
    ;;
  *)
    echo "Usage: $0 [embedded_db|odbc|krb5|desktop|all]" >&2
    exit 2
    ;;
esac
