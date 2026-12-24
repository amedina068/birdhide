#!/usr/bin/env bash
# Removes one QA instance and its data, or all instances with --all.
set -euo pipefail

if [[ "${1:?Give a name or --all}" == --all ]]; then
    names="$(docker ps -a --filter label=plume-qa=1 --format '{{.Names}}')"
else
    names="$1"
fi
for name in $names; do
    [[ "$name" == qa-* ]] || { echo "The name must start with qa-." >&2; exit 1; }
    docker rm --force "$name" >/dev/null 2>&1 || true
    docker volume rm "$name" >/dev/null 2>&1 || true
done
