<h1>
  <img src="public/favicon.svg" alt="" height="36" align="top">
  Birdhide
</h1>

[![CI](https://github.com/amedina068/birdhide/actions/workflows/ci.yml/badge.svg)](https://github.com/amedina068/birdhide/actions/workflows/ci.yml)

Birdhide is a small, privacy-focused web analytics server. It replaces Plausible with one program and one SQLite file.

```sh
docker run -d --name birdhide -p 127.0.0.1:8080:8080 -v birdhide:/data ghcr.io/amedina068/birdhide
docker logs birdhide
# Setup: http://localhost:8080/setup?token=...
```

Open the setup URL and create your account. You need no `.env` file, no keys and no database server.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/screenshots/dashboard-dark.webp">
  <img src=".github/screenshots/dashboard-light.webp" alt="The dashboard with the visitors, the sources, the pages, the locations, the devices and the goals of a site">
</picture>

The screenshot shows the random data of `birdhide demo`.

- It accepts the Plausible script tags, the events API and the Stats API v2.
- It imports the history of Plausible and of Google Analytics 4.
- It uses no cookies and does not store IP addresses.
- The server uses approximately 14 MB of memory when it is idle. See [the server size](docs/benchmarks.md) for your traffic.

## Add the script to a site

```html
<script defer src="https://stats.example.com/js/birdhide.js"></script>
```

This tag is the full installation. The script has a size of 2.4 KB with gzip. It counts page views, single-page navigation, outbound links, file downloads, scroll depth and time on page.

The script reads the domain from the address of the page. If the pages are on another domain, add `data-domain="example.com"` to the tag.

For Laravel, Next.js, Nuxt, WordPress and Shopify, read [docs/frameworks.md](docs/frameworks.md).

To send a custom event, use the same function as in Plausible:

```js
plausible('Signup', { props: { plan: 'pro' } });
```

If your code can send an event before the script loads, put this line before the script tag. It keeps the events until the script is ready:

```html
<script>window.plausible = window.plausible || function () { (plausible.q = plausible.q || []).push(arguments) }</script>
```

To track a click with no code, add a class to the element: `class="plausible-event-name=Signup"`.

### Test on your computer

The script ignores `localhost` and automated browsers, so your own tests do not change the reports. To send events from `localhost`, change the file name to `script.local.js`:

```html
<script defer data-domain="example.com" src="http://localhost:8080/js/script.local.js"></script>
```

If an event does not show, open the network tab of the browser. The header `x-birdhide-drop-reason` of the answer tells you why.

## Install the server

On a Linux server with Docker, point the domain to the server. Then run this command:

```sh
curl -fsSL https://raw.githubusercontent.com/amedina068/birdhide/main/install.sh | bash -s -- --domain=stats.example.com
```

The script starts one container with automatic HTTPS and prints the setup URL. To update Birdhide, run the same command again. The volume `birdhide` keeps the data.

If another web server uses the ports 80 and 443, add `--proxy`. Birdhide then listens on `127.0.0.1:8080`. The web server must send the headers `Host`, `X-Forwarded-For` and `X-Forwarded-Proto`. For example, in Caddy:

```text
stats.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

To let an AI agent do the install, give it [INSTALL.md](INSTALL.md). There is also a [compose.yml](compose.yml).

### Variables

| Variable | Use |
|---|---|
| `APP_DOMAIN` | The domain of the dashboard, with automatic HTTPS on the ports 80 and 443 |
| `APP_URL` | The public URL, if another web server handles HTTPS |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `RESEND_API_KEY` | The email reports. Set `MAIL_MAILER=resend`. |
| `BACKUP_DIR` | The folder of the daily backups. The default is `/data/backups`. An empty value stops the backups. |
| `BACKUP_KEEP` | The number of daily backups. The default is 7. Each backup is a full copy of the database. |
| `IMPORT_DIR` | The folder of the uploaded files that wait for their import. The default is `/data/imports`. |
| `GEOIP_DB` | The path of a location database. See [Locations](#locations). |
| `TRUSTED_PROXIES` | The proxies that can set `X-Forwarded-For`. By default, the private networks. |

For `install.sh`, put them in a file and set `BIRDHIDE_ENV_FILE` to its path.

### Commands

Run a command in the container, for example `docker exec birdhide birdhide site:add example.com`.

| Command | Use |
|---|---|
| `setup:url` | Print the URL of the setup page |
| `doctor` | Examine the installation and print the problems |
| `user:create` | Create an administrator, or change a password |
| `site:add <domain>` | Add a site and print its script tag |
| `site:list`, `site:delete <domain>` | List the sites, or delete a site and its data |
| `key:create <name>` | Create an API key |
| `import:file`, `import:google`, `export` | Move data. See [Import and export](#import-and-export-on-the-command-line). |
| `totals:build` | Build the daily and monthly totals now. The server also builds them in the background. |
| `backup <path>` | Write a copy of the database. See [Backups](#backups). |
| `demo` | Create the site `demo.example` with random visits |

## Move from Plausible

1. Add the site to Birdhide with the same domain.
2. In Plausible, open **Site settings**, then **Imports & Exports**. Export the data.
3. In Birdhide, open the settings of the site. Then import the ZIP file.
4. Change the script tag to the tag of Birdhide.

You can also keep the old tag and change only its host. Birdhide serves `plausible.js`, `script.*.js` and `pa-<id>.js`. For a `pa-<id>.js` tag, use the same ID when you add the site: `site:add example.com --script-id=<id>`. The tag of Birdhide also works for this site.

If a server sends events or reads reports, change the host of `/api/event` and `/api/v2/query`. For the reports, create an API key on the account page.

The browser sends the file in small parts, and the server imports it in the background. The settings page shows the progress. If the server restarts during the import, the import continues.

Import the history on the day that you change the tag. An import skips the first day that Birdhide measured, and all later days.

## Move from Google Analytics 4

1. In Google Cloud, enable the Google Analytics Data API.
2. Create a service account. Then download its JSON key.
3. In Google Analytics, give the email of the service account the role Viewer on the property.
4. In Birdhide, open the settings of the site. Then enter the property ID and select the JSON key.

Birdhide reads the property one time, in the background. It does not store the key. If the server restarts during this import, start the import again.

## Import and export on the command line

The commands read and write files in the container. Copy a file with `docker cp`, for example `docker cp export.zip birdhide:/data/`.

```sh
birdhide import:file example.com plausible-export.zip
birdhide import:google example.com 123456789 key.json
birdhide export example.com example.csv
```

The export has the totals of each day for each report, with no visitor IDs. Another Birdhide can import this file. For a full copy with each event, make a [backup](#backups).

Imported data has only daily totals. As a result:

- A filter shows imported data only if the query uses one dimension.
- The sum of the visitors of many days counts a visitor one time for each day.
- If two imports have the same day, Birdhide keeps the last one.
- A Plausible import has countries, but no regions or cities.

## People and roles

An administrator invites people on the page **People**. The page gives a link that works one time, for seven days.

| Role | Access |
|---|---|
| Viewer | Reads the reports of the selected sites |
| Editor | Reads the reports, and changes the settings, the imports and the exports of the selected sites |
| Administrator | Has all sites, and manages the people, the sites, the API keys and Search Console |

An API key can read all sites. Only an administrator can create one.

## Google Search Console

The dashboard can show the search terms that people use in Google to find a site.

1. In Google Cloud, enable the Google Search Console API.
2. Create a service account. Then download its JSON key.
3. In Search Console, add the email of the service account as a user of each property.
4. In Birdhide, open the account page. Then select the JSON key.

One key serves all sites. Birdhide encrypts the key and only reads data with it. It sends no visitor data to Google. The newest data of Google is two to three days old.

## Backups

The server writes a copy of the database to `/data/backups` each day and keeps seven copies. To make one now, run `birdhide backup /data/copy.sqlite`. A copy does not have the salts of the visitor IDs.

Copy the backups to another computer. Also copy `/data/app.key`. Without this key, Birdhide cannot read the stored key of Search Console.

To restore a backup in Docker:

```sh
docker stop birdhide
docker run --rm --volumes-from birdhide --entrypoint sh ghcr.io/amedina068/birdhide -c \
  'cd /data && rm -f birdhide.sqlite-wal birdhide.sqlite-shm && cp backups/birdhide-2026-01-31.sqlite birdhide.sqlite'
docker start birdhide
```

CAUTION: This command replaces the current database. If you need the current data, make a backup first.

## API

Birdhide has the events API and the Stats API v2 of Plausible. Read [docs/api.md](docs/api.md).

## AI agents

Birdhide has an MCP server at `/mcp`. It can list the sites, count the current visitors, and read each report and the search terms of Google. It cannot change data. Create an API key on the account page, then connect the client:

```sh
claude mcp add --transport http birdhide https://stats.example.com/mcp --header "Authorization: Bearer bh_..."
```

## Privacy

- The script writes nothing to the browser: no cookies and no local storage.
- The server uses the IP address and the user agent to calculate a visitor ID. It does not store them.
- To limit the events of one address, the server counts them in memory for one minute.
- The visitor ID also uses the domain and a random salt. The salt changes each day.
- The server deletes a salt when it creates the salt of the second day after it. Then nobody can calculate the old IDs again.
- As a result, Birdhide cannot follow a person across days or across sites.
- The server stores only the path of a page. From the query string, it reads only the campaign tags.
- The dashboard loads no fonts, scripts or images from another server.
- All data stays in your SQLite file.

Do not put personal data in a page path or in the properties of an event. Birdhide stores these values as they are.

This section describes the software. It is not legal advice.

## Features

- Visitors, visits, page views, bounce rate, visit duration, time on page and scroll depth
- Current visitors, and a comparison with an earlier period
- Sources, channels, campaigns, pages, locations, devices, browsers and operating systems
- Goals, custom properties, funnels, filters and saved segments
- Weekly and monthly reports by email, and alerts for a traffic spike or a traffic drop
- Search terms from Google Search Console
- People with roles, and access to selected sites
- Daily backups
- Bot filter

## Locations

If the server is behind Cloudflare, Birdhide reads the country from the `CF-IPCountry` header. For regions and cities, download a database in the MaxMind format, for example DB-IP City Lite. Then set `GEOIP_DB` to its path. In Docker, save the file as `/data/geoip.mmdb`.

## Limits

Birdhide does not have these functions of Plausible:

- Revenue goals
- SMTP. The email reports need a Resend account.

SQLite is a good fit for small and medium sites. For 80,000 events in one month, 1 CPU and 512 MB of memory are sufficient. A report that needs more than 30 seconds stops with an error. See [the server size](docs/benchmarks.md).

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
npm run check
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) to run Birdhide on your computer. [ARCHITECTURE.md](ARCHITECTURE.md) describes the parts.

## License

MIT. Birdhide is not affiliated with Plausible Analytics or Google.
