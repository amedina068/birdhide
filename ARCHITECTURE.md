# Plume architecture

One Rust process serves the script, the APIs, the dashboard and the MCP server. One SQLite file has all the data.

## Data

| Table | Content |
|---|---|
| `sites` | The domain, the time zone, and the addresses for reports and alerts of each site |
| `users`, `site_users` | The people, their roles and their sites |
| `invitations` | The SHA-256 hash of each invitation link |
| `settings` | The encrypted key of Google Search Console |
| `visits` | One row for each visit, with the source, the location, the device and the totals |
| `events` | One row for each page view and each custom event, with its visit |
| `imported` | The sums of one day, one report and one value from another tool |
| `salts` | The random salts of today and yesterday |
| `goals`, `funnels`, `segments` | The configuration of the reports |
| `notes` | The texts of the chart |
| `share_links` | The name and the token of each shared link. The settings show the address again, so the token is text. |
| `api_keys` | The SHA-256 hash of each API key |
| `sent_reports` | The reports and the alerts that the server sent, so it sends no email two times |

## From a page view to a row

1. The script sends the event to `POST /api/v1/events` as plain text, so the browser sends no preflight request.
2. `src/ingest/payload.rs` reads the event. It keeps the path and the campaign tags, and it removes the rest of the query string.
3. `src/ingest/agent.rs` drops the bots and reads the browser, the system and the device.
4. The server calculates the visitor ID from the salt of the day, the domain, the IP address and the user agent.
5. If the visitor has a visit with an event in the last 30 minutes, the event joins it. If not, a new visit starts.

A visit that crosses midnight UTC stays one visit, because the server also calculates the ID with the salt of yesterday.

## From rows to a report

All reports use the query engine in `src/stats/`: the dashboard, the API, the MCP server and the emails. A query has a period, metrics, dimensions and filters. See [docs/api.md](docs/api.md).

The engine reads up to three sources: `visits`, `events` and `imported`. Each source returns sums for each group. The engine adds the sums and calculates the rates from them.

All text from a request goes into bound parameters.

## The script

`resources/tracker/script.js` is the source. `npm run build:tracker` writes `script.min.js`, and the binary embeds it. The attributes of the script tag are the only configuration.

## Access

`src/http/middleware/access.rs` protects the routes. `admin_only` protects the people, the keys and the creation of sites. `can_edit_site` protects the settings of one site. A person with no access to a site gets a `404`, so the answer does not tell that the site exists.

A guest of a public site can also send queries. `src/stats/query.rs` limits the metrics, the filters and the intervals of each query.

## Search terms

`src/search.rs` asks Google Search Console when a person opens the list. The request has the dates and the page filter, and no visitor data. Plume does not store the answer.

## Backups

`src/backup.rs` writes one copy each day with `VACUUM INTO`. Then it deletes the salts from the copy.

## Import and export

An import writes sums into `imported`. It skips the first day that Plume measured and the later days, because two sources for one day count a visitor two times. For each day of the new import, the new rows replace the old rows.

The Google Analytics import signs one JWT with the key of the service account. The key stays in memory for one request.

## The container

`docker/plume` is the start script. It creates the application key, runs the migrations and starts the server on port 8080. If `APP_DOMAIN` is set, it also starts Caddy on the ports 80 and 443.

The volume `/data` has the database, the application key and the certificates.
