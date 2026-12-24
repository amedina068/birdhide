#!/usr/bin/env bash
# Tests an image with install.sh: a new install, the setup page, the script, one event, and an update that keeps the data.
# Usage: scripts/test-image.sh <image>
set -euo pipefail
cd "$(dirname "$0")/.."

image="${1:-plume:ci}"
name="plume-test-$$"
port="${TEST_PORT:-18080}"
base="http://localhost:$port"
trap 'docker rm --force "$name" >/dev/null 2>&1 || true; docker volume rm "$name" >/dev/null 2>&1 || true' EXIT

install() {
    PLUME_IMAGE="${image%:*}" PLUME_VERSION="${image##*:}" PLUME_SKIP_PULL=1 PLUME_PORT="$port" \
        PLUME_CONTAINER="$name" PLUME_VOLUME="$name" ./install.sh --non-interactive
}
expect() {
    if [[ "$2" != "$3" ]]; then
        echo "FAILED: $1. Expected $3, got $2." >&2
        docker logs --tail 30 "$name" >&2
        exit 1
    fi
    echo "ok: $1"
}
status() {
    curl -s -o /dev/null -w '%{http_code}' "$@"
}

output="$(install)"
setup="$(sed -n 's/^Create your account: //p' <<<"$output")"
expect "the setup page answers" "$(status "$setup")" 200
expect "the setup page needs its token" "$(status "$base/setup?token=wrong")" 404
expect "the script answers" "$(status "$base/js/plume.js")" 200

docker exec "$name" plume user:create --email=ada@example.com --password=correct-horse
expect "the setup page closes" "$(status "$setup")" 404
docker exec "$name" plume site:add example.com >/dev/null
key="$(docker exec "$name" plume key:create test)"
expect "an event is stored" "$(status -A 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
    -d '{"name":"pageview","url":"https://example.com/","site":"example.com"}' "$base/api/v1/events")" 202
visitors() {
    curl -s -H "Authorization: Bearer $key" "$base/api/v1/sites/example.com/current"
}
expect "the visitor counts" "$(visitors)" '{"visitors":1}'
expect "the MCP server needs a key" "$(status -X POST -d '{}' "$base/mcp")" 401

install >/dev/null
expect "an update keeps the data and the key" "$(visitors)" '{"visitors":1}'
expect "the old container is gone" "$(docker ps -aq --filter "name=$name-old" | wc -l)" 0
