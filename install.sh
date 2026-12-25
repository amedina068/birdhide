#!/usr/bin/env bash
#
# Installs or updates Plume on a server with Docker.
#
#   curl -fsSL https://raw.githubusercontent.com/amedina068/plume-analytics/main/install.sh | bash
#
# Options:
#   --domain=<host>      Use this domain with automatic HTTPS on the ports 80 and 443.
#   --proxy              Another web server handles HTTPS. Listen on 127.0.0.1 only. It needs --domain.
#   --non-interactive    Ask nothing. With no domain, install for localhost.
#   --dry-run            Print the docker commands. Change nothing.
#   --help               Show this help.
#
# Environment variables:
#   APP_DOMAIN           The same as --domain.
#   PLUME_VERSION     The image tag. Default: latest
#   PLUME_PORT        The local port with --proxy or for localhost. Default: 8080
#   PLUME_CONTAINER   The container name. Default: plume
#   PLUME_VOLUME      The volume name. Default: plume
#   PLUME_ENV_FILE    A file with more variables for the container, for example MAIL_MAILER.
#   PLUME_IMAGE       The image. Default: ghcr.io/amedina068/plume-analytics
set -euo pipefail

usage() {
    cat <<'HELP'
Usage: install.sh [--domain=<host>] [--proxy] [--non-interactive] [--dry-run]

  --domain=<host>      Use this domain with automatic HTTPS on the ports 80 and 443.
  --proxy              Another web server handles HTTPS. Listen on 127.0.0.1 only.
  --non-interactive    Ask nothing. With no domain, install for localhost.
  --dry-run            Print the docker commands. Change nothing.

Variables: APP_DOMAIN, PLUME_VERSION, PLUME_PORT, PLUME_CONTAINER, PLUME_VOLUME,
PLUME_ENV_FILE, PLUME_IMAGE
HELP
}

fail() {
    echo "Error: $1" >&2
    echo "Fix: $2" >&2
    exit 1
}

# All the code is in functions, so a download that stops in the middle runs nothing.
main() {
    local domain="${APP_DOMAIN:-}" proxy=false ask=true dry_run=false
    local image="${PLUME_IMAGE:-ghcr.io/amedina068/plume-analytics}:${PLUME_VERSION:-latest}"
    local port="${PLUME_PORT:-8080}"
    local container="${PLUME_CONTAINER:-plume}" volume="${PLUME_VOLUME:-plume}"
    local previous=""

    local option
    for option in "$@"; do
        case "$option" in
            --domain=*) domain="${option#*=}" ;;
            --proxy) proxy=true ;;
            --non-interactive) ask=false ;;
            --dry-run) dry_run=true ;;
            --help) usage; exit 0 ;;
            *) fail "The option $option does not exist." "Run the script with --help." ;;
        esac
    done

    if [[ -z "$domain" && "$ask" == true && -r /dev/tty ]] && : 2>/dev/null </dev/tty; then
        read -r -p "Domain of the dashboard (empty for localhost): " domain </dev/tty
    fi
    domain="${domain#http*://}"
    domain="${domain%%/*}"
    if [[ -n "$domain" && ! "$domain" =~ ^[A-Za-z0-9]([A-Za-z0-9.-]*[A-Za-z0-9])?$ ]]; then
        fail "The domain $domain is not valid." "Use a host name, for example stats.example.com."
    fi
    if [[ "$proxy" == true && -z "$domain" ]]; then
        fail "--proxy needs a domain." "Add --domain=stats.example.com."
    fi

    # Version 0.1.0 had the name Birdhide. Continue with its volume, and replace its container.
    if [[ -z "${PLUME_VOLUME:-}" ]] && has volume birdhide && ! has volume plume; then
        volume=birdhide
    fi
    if [[ -z "${PLUME_CONTAINER:-}" ]] && has container birdhide && ! has container plume; then
        previous=birdhide
    fi

    local arguments=(run --detach --name "$container" --restart unless-stopped --volume "$volume:/data"
        --cap-drop ALL --security-opt no-new-privileges)
    local url
    if [[ -n "$domain" && "$proxy" == false ]]; then
        url="https://$domain"
        # Caddy runs with no root user, so the container needs permission for the ports under 1024.
        arguments+=(--sysctl net.ipv4.ip_unprivileged_port_start=0)
        arguments+=(--publish 80:80 --publish 443:443 --env "APP_DOMAIN=$domain")
    else
        url="http://localhost:$port"
        [[ -n "$domain" ]] && url="https://$domain"
        arguments+=(--publish "127.0.0.1:$port:8080" --env "APP_URL=$url")
    fi
    [[ -n "${PLUME_ENV_FILE:-}" ]] && arguments+=(--env-file "$PLUME_ENV_FILE")
    arguments+=("$image")

    if [[ "$dry_run" == true ]]; then
        echo "docker pull $image"
        echo "docker rm --force ${previous:-$container}"
        echo "docker ${arguments[*]}"
        exit 0
    fi

    command -v docker >/dev/null || fail "Docker is not installed." "Read https://docs.docker.com/engine/install/."
    docker info >/dev/null 2>&1 || fail "Docker does not answer." "Start Docker, or run the script as a user in the docker group."
    [[ -n "${PLUME_SKIP_PULL:-}" ]] || docker pull "$image"

    # The volume keeps the data. If the new container does not start, the old one starts again.
    local old="" current="${previous:-$container}"
    if has container "$current"; then
        old="$container-old"
        docker rm --force "$old" >/dev/null 2>&1 || true
        docker stop "$current" >/dev/null
        docker rename "$current" "$old"
    fi
    if ! docker "${arguments[@]}" >/dev/null || ! wait_until_ready "$container"; then
        docker logs --tail 20 "$container" >&2 2>/dev/null || true
        docker rm --force "$container" >/dev/null 2>&1 || true
        if [[ -n "$old" ]]; then
            docker rename "$old" "$current"
            docker start "$current" >/dev/null
            fail "The new version did not start. The old version runs again." "Read the log lines above."
        fi
        fail "Plume did not start." "Read the log lines above. If a port is in use, use --proxy or PLUME_PORT."
    fi
    [[ -z "$old" ]] || docker rm "$old" >/dev/null

    echo
    echo "Plume is ready: $url"
    local setup
    setup="$(docker exec "$container" plume setup:url)"
    [[ "$setup" == http* ]] && echo "Create your account: $setup"
    return 0
}

has() {
    docker "$1" inspect "$2" >/dev/null 2>&1
}

wait_until_ready() {
    local attempt
    for attempt in $(seq 1 120); do
        docker exec "$1" wget -q -O /dev/null http://127.0.0.1:8080/up 2>/dev/null && return 0
        [[ "$(docker inspect --format '{{.State.Restarting}}{{.RestartCount}}' "$1" 2>/dev/null)" == false0 ]] || return 1
        sleep 1
    done
    return 1
}

main "$@"
