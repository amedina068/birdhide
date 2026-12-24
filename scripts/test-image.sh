#!/usr/bin/env bash
# Tests an image with install.sh: a new install, the setup page, the script, one event, and an update that keeps the data.
# Usage: scripts/test-image.sh <image>
set -euo pipefail
cd "$(dirname "$0")/.."

image="${1:-birdhide:ci}"
name="birdhide-test-$$"
port="${TEST_PORT:-18080}"
base="http://localhost:$port"
trap 'docker rm --force "$name" >/dev/null 2>&1 || true; docker volume rm "$name" >/dev/null 2>&1 || true' EXIT

install() {
    BIRDHIDE_IMAGE="${image%:*}" BIRDHIDE_VERSION="${image##*:}" BIRDHIDE_SKIP_PULL=1 BIRDHIDE_PORT="$port" \
        BIRDHIDE_CONTAINER="$name" BIRDHIDE_VOLUME="$name" ./install.sh --non-interactive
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
expect "the script answers" "$(status "$base/js/birdhide.js")" 200

docker exec "$name" birdhide user:create --email=ada@example.com --password=correct-horse
expect "the setup page closes" "$(status "$setup")" 404
docker exec "$name" birdhide site:add example.com >/dev/null
key="$(docker exec "$name" birdhide key:create test)"
expect "an event is stored" "$(status -A 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
    -d '{"n":"pageview","u":"https://example.com/","d":"example.com"}' "$base/api/event")" 202
visitors() {
    curl -s -H "Authorization: Bearer $key" "$base/api/v1/stats/realtime/visitors?site_id=example.com"
}
expect "the visitor counts" "$(visitors)" 1
expect "the MCP server needs a key" "$(status -X POST -d '{}' "$base/mcp")" 401

install >/dev/null
expect "an update keeps the data and the key" "$(visitors)" 1
expect "the old container is gone" "$(docker ps -aq --filter "name=$name-old" | wc -l)" 0
