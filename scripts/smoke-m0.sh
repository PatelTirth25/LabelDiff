#!/usr/bin/env bash
set -euo pipefail

work_dir=$(mktemp -d)
api_pid=
web_pid=
database_started=
export COMPOSE_PROJECT_NAME="labeldiff-m0-$$-$RANDOM"
compose=(docker compose --project-directory . -f infra/compose.yaml --profile test)

cleanup() {
    local status=$?
    if [[ $status != 0 ]]; then
        for log in "$work_dir/api.log" "$work_dir/web.log"; do
            if [[ -f $log ]]; then tail -n 40 "$log" >&2; fi
        done
    fi
    for pid in "$web_pid" "$api_pid"; do
        if [[ -n $pid ]]; then
            kill -TERM "$pid" 2>/dev/null || true
            wait "$pid" 2>/dev/null || true
        fi
    done
    if [[ -n $database_started ]] && ! "${compose[@]}" down; then
        status=1
    fi
    rm -rf -- "$work_dir"
    exit "$status"
}
trap cleanup EXIT

ports=$(python3 - <<'PY'
import socket
from contextlib import ExitStack

with ExitStack() as stack:
    sockets = [stack.enter_context(socket.socket()) for _ in range(3)]
    for sock in sockets:
        sock.bind(("127.0.0.1", 0))
    print(*(sock.getsockname()[1] for sock in sockets))
PY
)
read -r LABELDIFF_TEST_DB_PORT api_port web_port <<< "$ports"
export LABELDIFF_TEST_DB_PORT
database_url="postgresql://labeldiff_test:labeldiff_test_local@127.0.0.1:$LABELDIFF_TEST_DB_PORT/labeldiff_test"
api_origin="http://127.0.0.1:$api_port"
web_origin="http://127.0.0.1:$web_port"

database_started=1
"${compose[@]}" up --wait test-db
pg_isready -h 127.0.0.1 -p "$LABELDIFF_TEST_DB_PORT" -U labeldiff_test -d labeldiff_test
APP_ENV=test DATABASE_URL="$database_url" rust/target/debug/labeldiff-api migrate
psql -X -v ON_ERROR_STOP=1 -At "$database_url" \
    -c 'SELECT success FROM _sqlx_migrations WHERE version = 1' | grep -Fx 't'

get() {
    curl --noproxy '*' --fail --silent --max-time 4 "$@"
}

wait_for_http() {
    local pid=$1 url=$2
    for ((attempt = 0; attempt < 100; attempt++)); do
        if ! kill -0 "$pid" 2>/dev/null; then break; fi
        if get "$url" >/dev/null; then return 0; fi
        sleep 0.1
    done
    printf 'Server did not respond at %s\n' "$url" >&2
    return 1
}

API_BIND_ADDR="127.0.0.1:$api_port" DATABASE_URL="$database_url" \
    rust/target/debug/labeldiff-api >"$work_dir/api.log" 2>&1 &
api_pid=$!
wait_for_http "$api_pid" "$api_origin/healthz"
get "$api_origin/healthz" | grep -Fx '{"status":"ok"}'
get "$api_origin/readyz" | grep -Fx '{"status":"ok"}'

HOST=127.0.0.1 PORT="$web_port" API_INTERNAL_ORIGIN="$api_origin" \
    node web/build >"$work_dir/web.log" 2>&1 &
web_pid=$!
wait_for_http "$web_pid" "$web_origin/status"
get "$web_origin/status" >"$work_dir/online.html"
grep -Fq 'Axum API is reachable.' "$work_dir/online.html"
if grep -Fq "$api_origin" "$work_dir/online.html"; then
    printf 'The private API origin appeared in the rendered page\n' >&2
    exit 1
fi

kill -TERM "$api_pid"
wait "$api_pid"
api_pid=
get "$web_origin/status" >"$work_dir/offline.html"
grep -Fq 'Axum API is unavailable.' "$work_dir/offline.html"
printf 'PostgreSQL migration, API probes, and both server-rendered web states passed\n'
