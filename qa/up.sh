#!/usr/bin/env bash
# Boots one isolated instance for a QA persona and prints its facts as JSON.
# Usage: qa/up.sh <name> <port>. QA_IMAGE selects the image. The default is the latest release.
set -euo pipefail

name="${1:?Give a name}"
port="${2:?Give a port}"
[[ "$name" == qa-* ]] || { echo "The name must start with qa-." >&2; exit 1; }
image="${QA_IMAGE:-ghcr.io/amedina068/plume-analytics:latest}"
base="http://localhost:$port"

docker run -d --name "$name" --label plume-qa=1 --memory 512m -p "127.0.0.1:$port:8080" \
    -e APP_URL="$base" -v "$name:/data" "$image" >/dev/null
for _ in $(seq 1 60); do
    curl -fs "$base/up" >/dev/null 2>&1 && break
    sleep 1
done
curl -fs "$base/up" >/dev/null

plume() { docker exec "$name" plume "$@"; }
plume user:create --email=admin@example.com --password=admin-password >/dev/null
plume demo >/dev/null
plume site:add private.example >/dev/null
plume site:add new.example >/dev/null
key="$(plume key:create qa)"
for page in / /secret-launch-plan /pricing; do
    curl -fs -o /dev/null -A 'Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' "$base/api/v1/events" \
        -d "{\"name\":\"pageview\",\"url\":\"https://private.example$page\",\"site\":\"private.example\"}"
done

BASE="$base" NAME="$name" KEY="$key" python3 -I - <<'PY'
import html, http.cookiejar, json, os, re, urllib.parse, urllib.request

base = os.environ["BASE"]


class Browser:
    def __init__(self):
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))

    def page(self, path):
        text = self.opener.open(base + path).read().decode()
        found = re.search(r'<script[^>]*data-page[^>]*>(.*?)</script>', text, re.S)
        if found:
            return json.loads(found[1])["props"]
        return json.loads(html.unescape(re.search(r'data-page="([^"]+)"', text)[1]))["props"]

    def post(self, path, body):
        token = next((c.value for c in self.jar if c.name == "XSRF-TOKEN"), "")
        headers = {"Content-Type": "application/json", "X-XSRF-TOKEN": urllib.parse.unquote(token), "Referer": base + "/people"}
        return self.opener.open(urllib.request.Request(base + path, json.dumps(body).encode(), headers)).read().decode()


admin = Browser()
admin.page("/login")
admin.post("/login", {"email": "admin@example.com", "password": "admin-password"})
sites = {site["domain"]: site["id"] for site in admin.page("/people")["sites"]}
accounts = {"admin": {"email": "admin@example.com", "password": "admin-password", "access": "all sites"}}
for role in ("editor", "viewer"):
    text = admin.post("/people", {"email": f"{role}@example.com", "role": role, "all_sites": False, "sites": [sites["demo.example"]]})
    link = re.search(r"/invitations/([A-Za-z0-9]+)", text.replace("\\/", "/"))[1]
    guest = Browser()
    guest.page(f"/invitations/{link}")
    guest.post(f"/invitations/{link}", {"password": f"{role}-password", "password_confirmation": f"{role}-password"})
    accounts[role] = {"email": f"{role}@example.com", "password": f"{role}-password", "access": "demo.example only"}
print(json.dumps({"name": os.environ["NAME"], "url": base, "accounts": accounts, "sites": sites, "api_key": os.environ["KEY"]}, indent=2))
PY
