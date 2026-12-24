#!/usr/bin/env bash
# Tests that install.sh replaces an installation of Birdhide 0.1.0 and keeps its data.
# Usage: scripts/test-update.sh <image>
# The test uses the default names, so it stops if the computer has a real installation.
set -euo pipefail
cd "$(dirname "$0")/.."

image="${1:-plume:ci}"
port="${TEST_PORT:-18081}"
base="http://localhost:$port"
for name in birdhide plume; do
    if docker container inspect "$name" >/dev/null 2>&1 || docker volume inspect "$name" >/dev/null 2>&1; then
        echo "This computer has the container or the volume $name. The test does not change it." >&2
        exit 1
    fi
done
trap 'docker rm --force birdhide plume >/dev/null 2>&1 || true; docker volume rm birdhide >/dev/null 2>&1 || true' EXIT

expect() {
    if [[ "$2" != "$3" ]]; then
        echo "FAILED: $1. Expected $3, got $2." >&2
        docker logs --tail 30 plume >&2 || true
        exit 1
    fi
    echo "ok: $1"
}
status() {
    curl -s -o /dev/null -w '%{http_code}' "$@"
}

docker run --detach --name birdhide --publish "127.0.0.1:$port:8080" --volume birdhide:/data \
    ghcr.io/amedina068/birdhide:0.1.0 >/dev/null
for _ in $(seq 1 60); do
    [[ "$(status "$base/up")" == 200 ]] && break
    sleep 1
done
docker exec birdhide birdhide site:add example.com >/dev/null
key="$(docker exec birdhide birdhide key:create test)"
expect "the old version stores an event" "$(status -A 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
    -d '{"n":"pageview","u":"https://example.com/","d":"example.com"}' "$base/api/event")" 202

PLUME_IMAGE="${image%:*}" PLUME_VERSION="${image##*:}" PLUME_SKIP_PULL=1 PLUME_PORT="$port" \
    ./install.sh --non-interactive >/dev/null
expect "the update keeps the data and the key" \
    "$(curl -s -H "Authorization: Bearer $key" "$base/api/v1/stats/realtime/visitors?site_id=example.com")" 1
expect "the old container is gone" "$(docker ps -aq --filter name=birdhide --filter name=plume-old | wc -l)" 0
expect "no second volume exists" "$(docker volume ls -q --filter name=plume | wc -l)" 0
expect "the old script name answers" "$(status "$base/js/birdhide.js")" 200
expect "the old command name operates" "$(docker exec plume birdhide site:list | grep -c example.com)" 1
