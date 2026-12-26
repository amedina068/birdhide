<h1>
  <img src="public/favicon.svg" alt="" height="36" align="top">
  Plume Analytics
</h1>

[![CI](https://github.com/amedina068/plume-analytics/actions/workflows/ci.yml/badge.svg)](https://github.com/amedina068/plume-analytics/actions/workflows/ci.yml)

Plume Analytics is a small, privacy-focused web analytics server. It is one program with one SQLite file.

```sh
docker run -d --name plume -p 127.0.0.1:8080:8080 -v plume:/data ghcr.io/amedina068/plume-analytics
docker logs plume
# Setup: http://localhost:8080/setup?token=...
```

Open the setup URL and create your account. You need no `.env` file, no keys and no database server.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/screenshots/dashboard-dark.webp">
  <img src=".github/screenshots/dashboard-light.webp" alt="The dashboard with the visitors, the sources, the pages, the locations, the devices and the goals of a site">
</picture>

The screenshot shows the random data of `plume demo`.

- It has a script of 2 KB, an HTTP API and an MCP server for AI agents.
- It imports the history of Plausible and of Google Analytics 4.
- It uses no cookies and does not store IP addresses.
- The server uses approximately 17 MB of memory when it is idle. See [the server size](docs/benchmarks.md) for your traffic.

## Add the script to a site

```html
<script defer src="https://stats.example.com/js/plume.js"></script>
```

This tag is the full installation. The script has a size of 2.2 KB with gzip. It counts page views, single-page navigation, outbound links, file downloads, scroll depth and time on page.

The script reads the site from the address of the page. If the site has a different domain in Plume, add `data-site="example.com"` to the tag.

For Laravel, Next.js, Nuxt, WordPress and Shopify, read [docs/frameworks.md](docs/frameworks.md).

### Custom events

To send an event from your code, call `plume` with a name and optional properties:

```js
plume('Signup', { props: { plan: 'pro' } });
```

To track a click or a form with no code, add attributes to the element:

```html
<button data-plume-event="Signup" data-plume-prop-plan="pro">Create account</button>
```

If your site builder accepts only classes, use `class="plume-event=Signup plume-prop-plan=pro"`. In a class, write `+` for a space.

If your code can send an event before the script loads, put this line before the script tag. It keeps the events until the script is ready:

```html
<script>window.plume = window.plume || function () { (plume.q = plume.q || []).push(arguments) }</script>
```

### Revenue

To measure sales, add the amount and the currency to an event:

```js
plume('Purchase', { revenue: { amount: 19.9, currency: 'USD' } });
```

The dashboard then shows the total and the average revenue, also for each source and each goal. For a refund, send an amount less than zero.

The settings of the site have one currency. Plume does not convert money. Thus, the reports add only the amounts in this currency. If you change the currency, the reports show the amounts in the new one. The guests of a public dashboard cannot see the revenue. The CSV export does not have it.

### Options of the script

Add these attributes to the script tag:

| Attribute | Use |
|---|---|
| `data-site="example.com"` | The domain of the site in Plume. For more than one site, divide the domains by commas. |
| `data-local` | Send events also from `localhost` |
| `data-hash` | Count each change of the part after `#` as a page |
| `data-forms` | Send the event `Form submission` for each form |
| `data-manual` | Send no automatic page views. Your code calls `plume('pageview')`, with an optional `url`. |
| `data-include="/blog/*"`, `data-exclude="/admin/**"` | Count only these pages, or ignore these pages. Divide the paths by commas. |
| `data-prop-author="Ana"` | Add the property `author` to each event of the page |
| `data-file-types="svg,epub"` | Count more file types as downloads |
| `data-api="https://example.com/events"` | Send the events to another address, for example a proxy |

### Test on your computer

The script ignores `localhost` and automated browsers, so your own tests do not change the reports. To send events from `localhost`, add `data-local`:

```html
<script defer data-local data-site="example.com" src="http://localhost:8080/js/plume.js"></script>
```

To ignore your own visits on a site, run `localStorage.plume_ignore = 'true'` in the console of your browser.

If an event does not show, open the network tab of the browser. The header `x-plume-drop-reason` of the answer tells you why.

## Install the server

On a Linux server with Docker, point the domain to the server. Then run this command:

```sh
curl -fsSL https://raw.githubusercontent.com/amedina068/plume-analytics/main/install.sh | bash -s -- --domain=stats.example.com
```

The script starts one container with automatic HTTPS and prints the setup URL. To update Plume, run the same command again. The volume `plume` keeps the data.

If another web server uses the ports 80 and 443, add `--proxy`. Plume then listens on `127.0.0.1:8080`. The web server must send the headers `Host`, `X-Forwarded-For` and `X-Forwarded-Proto`. For example, in Caddy:

```text
stats.example.com {
    reverse_proxy 127.0.0.1:8080
}
```

To let an AI agent do the install, give it [INSTALL.md](INSTALL.md). There is also a [compose.yml](compose.yml).

### Update from Birdhide 0.1.0

Version 0.1.0 had the name Birdhide. Run the new install command with the same options as before. The script finds the volume `birdhide` and keeps its data, its users and its API keys.

If you use `docker run` or Compose, keep the old volume, for example `-v birdhide:/data`. Use the new image, and remove the old container first.

The database file of an old volume keeps the name `birdhide.sqlite`. If you restore a backup in this volume, use this name.

The script `birdhide.js` does not exist. Change the script tag to `plume.js`. The command `birdhide` continues to work.

### Variables

| Variable | Use |
|---|---|
| `APP_DOMAIN` | The domain of the dashboard, with automatic HTTPS on the ports 80 and 443 |
| `APP_URL` | The public URL, if another web server handles HTTPS |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS` | The mailer and the sender of the emails. See [Email](#email). |
| `BACKUP_DIR` | The folder of the daily backups. The default is `/data/backups`. An empty value stops the backups. |
| `BACKUP_KEEP` | The number of daily backups. The default is 7. Each backup is a full, compressed copy of the database. |
| `IMPORT_DIR` | The folder of the uploaded files that wait for their import. The default is `/data/imports`. |
| `GEOIP_DB` | The path of a location database. See [Locations](#locations). |
| `TRUSTED_PROXIES` | The networks of the proxies that can set `X-Forwarded-For`, divided by commas. By default, the private networks and Cloudflare. A new value replaces this list. |

For `install.sh`, put them in a file and set `PLUME_ENV_FILE` to its path.

### Email

Plume sends the reports and the alerts with the mailer in `MAIL_MAILER`. The default is `log`, which sends no email.

| `MAIL_MAILER` | Other variables |
|---|---|
| `ses` | `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`. A server with an IAM role needs only the region. |
| `resend` | `RESEND_API_KEY` |
| `failover` | The variables of `resend` and `ses`. Plume uses SES if Resend has an error. |

To examine the configuration, run `plume mail:test you@example.com`.

### Commands

Run a command in the container, for example `docker exec plume plume site:add example.com`.

| Command | Use |
|---|---|
| `setup:url` | Print the URL of the setup page |
| `doctor` | Examine the installation and print the problems |
| `mail:test <email>` | Send a test email |
| `user:create` | Create an administrator, or change a password |
| `user:one-step <email>` | Turn off the two-step login of a user who lost the phone and the recovery codes |
| `site:add <domain>` | Add a site and print its script tag |
| `site:list`, `site:delete <domain>` | List the sites, or delete a site and its data. In a script, add `--force`. |
| `key:create <name>` | Create an API key. With `--site example.com`, the key can read only that site. With `--manage`, the key can also change the sites. |
| `import:file`, `import:google`, `export` | Move data. See [Import and export](#import-and-export-on-the-command-line). |
| `totals:build` | Build the daily and monthly totals now. The server also builds them in the background. |
| `backup <path>` | Write a copy of the database. See [Backups](#backups). |
| `demo` | Create the site `demo.example` with random visits |

## Move from Plausible

1. Add the site to Plume with the same domain.
2. In Plausible, open **Site settings**, then **Imports & Exports**. Export the data.
3. In Plume, open the settings of the site. Then import the ZIP file.
4. Change the script tag to the tag of Plume.

Plume has its own script and API. If your code calls `plausible(...)`, change it to `plume(...)`. If a server sends events or reads reports, change its requests. See [docs/api.md](docs/api.md).

The browser sends the file in small parts, and the server imports it in the background. The settings page shows the progress. If the server restarts during the import, the import continues.

Import the history on the day that you change the tag. An import skips the first day that Plume measured, and all later days.

## Move from Google Analytics 4

1. In Google Cloud, enable the Google Analytics Data API.
2. Create a service account. Then download its JSON key.
3. In Google Analytics, give the email of the service account the role Viewer on the property.
4. In Plume, open the settings of the site. Then enter the property ID and select the JSON key.

Plume reads the property one time, in the background. It does not store the key. If the server restarts during this import, start the import again.

## Import and export on the command line

The commands read and write files in the container. Copy a file with `docker cp`, for example `docker cp export.zip plume:/data/`.

```sh
plume import:file example.com plausible-export.zip
plume import:google example.com 123456789 key.json
plume export example.com example.csv
```

The export has the totals of each day for each report, with no visitor IDs. Another Plume can import this file. For a full copy with each event, make a [backup](#backups).

Imported data has only daily totals. As a result:

- A filter shows imported data only if the query uses one dimension.
- The sum of the visitors of many days counts a visitor one time for each day.
- If two imports have the same day, Plume keeps the last one.
- A Plausible import has countries, but no regions or cities.

## People and roles

An administrator invites people on the page **People**. The page gives a link that works one time, for seven days.

| Role | Access |
|---|---|
| Viewer | Reads the reports of the selected sites |
| Editor | Reads the reports, and changes the settings, the imports and the exports of the selected sites |
| Administrator | Has all sites, and manages the people, the sites, the API keys and Search Console |

Each person can turn on the two-step login in the account page. Then the login asks for a code from an authenticator app.

An API key can read all sites, or only one site. Only an administrator can create one.

An administrator can require the two-step login on the **People** page. A person without it can then open only the account page.

### Single sign-on

People can log in with Google, Microsoft, or a server with OpenID Connect, for example Okta, Keycloak or Authentik. Plume does not have SAML.

1. Create an OAuth client at the provider.
2. Set its redirect address to `https://stats.example.com/auth/google/callback`. For the other providers, replace `google` with `microsoft` or `oidc`.
3. Set the variables of the provider, then start the container again.

| Provider | Variables |
|---|---|
| Google | `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` |
| Microsoft | `MICROSOFT_CLIENT_ID`, `MICROSOFT_CLIENT_SECRET`, `MICROSOFT_TENANT` (the ID of your organization). Add the optional claim `xms_edov` to the ID token. |
| OpenID Connect | `OIDC_URL`, `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_NAME` (the name on the button) |

The provider confirms the email address. A person with this address in Plume, or with an open invitation, gets the same access.

- `SSO_DOMAINS=example.com` gives an account to each person with an email of this domain. The account is a viewer of all sites. Without this variable, only invited people can log in. A personal Google or Microsoft account cannot get an account in this way.
- `SSO_ONLY=true` stops the password login of all people except the administrators.

The first login with a provider removes the password of the person. Administrators keep the password, because the provider can have a fault.

If the provider does not confirm the email address, an administrator must log in with the password.

A session of this login ends after two hours with no activity. If you remove a person from the provider, also delete the person in Plume.

## Share a dashboard

There are three ways to show the reports of a site:

- **People:** Invite a person. The person sees the revenue and the notes.
- **A shared link:** In the settings of the site, open "Shared links" and create a link. Each person with the link can read the reports with no account. You can also embed the dashboard in another page. If you delete the link, it stops at once.
- **A public dashboard:** All people can read the reports at the address of the site.

A shared link has no password and no end date. Its address contains a secret token. Send it only to the correct person.

If you have more than one site, "All sites" shows the sum of the sites that you can open. This dashboard has no revenue, funnels and journeys, because they belong to one site. A person who visits two of your sites counts two times.

## Notes, funnels and journeys

- **Notes:** A note puts a text on one day of the chart, for example the launch of a product. The [API](docs/api.md) can add a note after each deployment.
- **Funnels:** A funnel counts the visitors that reach each step. It can have one of three rules: in order, strict or flexible.
- **Journeys:** Select a page or an event to see what the visitors do after it, or before it. Then select the next action to go deeper.

A visitor ID changes each day. Thus, a funnel counts only the steps of one day, and a journey shows one visit.

## Google Search Console

The dashboard can show the search terms that people use in Google to find a site.

1. In Google Cloud, enable the Google Search Console API.
2. Create a service account. Then download its JSON key.
3. In Search Console, add the email of the service account as a user of each property.
4. In Plume, open the account page. Then select the JSON key.

One key serves all sites. Plume encrypts the key and only reads data with it. It sends no visitor data to Google. The newest data of Google is two to three days old.

## Exclude visits and delete old data

Open the settings of the site, then **Exclude and keep**.

- Plume does not count the events of the IP addresses and the pages in the lists. The lists have only the items that you write. Plume still stores no address of a visitor.
- A site can keep its data for a number of months. The server then deletes the older visits, events, totals and imported days each hour. The default is no limit.

CAUTION: You cannot undo this deletion. The backups keep the old data until the server replaces them. The database file does not become smaller, but the new events use the free space.

## Backups

The server writes a compressed copy of the database to `/data/backups` each day and keeps seven copies. To make a copy with no compression now, run `plume backup /data/copy.sqlite`. A copy does not have the salts of the visitor IDs.

Copy the backups to another computer. Also copy `/data/app.key`. Without this key, Plume cannot read the stored key of Search Console.

To restore a backup in Docker:

```sh
docker stop plume
docker run --rm --volumes-from plume --entrypoint sh ghcr.io/amedina068/plume-analytics -c \
  'cd /data && rm -f plume.sqlite-wal plume.sqlite-shm && gunzip -c backups/plume-2026-01-31.sqlite.gz > plume.sqlite'
docker start plume
```

CAUTION: This command replaces the current database. If you need the current data, make a backup first.

## API

Plume has an HTTP API to send events and to read reports. Read [docs/api.md](docs/api.md).

## AI agents

Plume has an MCP server at `/mcp`. It can list the sites, count the current visitors, and read each report and the search terms of Google. It cannot change data. Create an API key on the account page, then connect the client:

```sh
claude mcp add --transport http plume https://stats.example.com/mcp --header "Authorization: Bearer plume_..."
```

## Privacy

- The script writes nothing to the browser: no cookies and no local storage.
- The server uses the IP address and the user agent to calculate a visitor ID. It does not store them.
- To limit the events of one address, the server counts them in memory for one minute.
- The visitor ID also uses the domain and a random salt. The salt changes each day.
- The server deletes a salt when it creates the salt of the second day after it. Then nobody can calculate the old IDs again.
- As a result, Plume cannot follow a person across days or across sites.
- The server stores only the path of a page. From the query string, it reads only the campaign tags.
- The dashboard loads no fonts, scripts or images from another server.
- All data stays in your SQLite file.

Do not put personal data in a page path or in the properties of an event. Plume stores these values as they are.

This section describes the software. It is not legal advice.

## Features

- Visitors, visits, page views, bounce rate, visit duration, time on page and scroll depth
- Current visitors, and a comparison with an earlier period
- Sources, channels, campaigns, pages, locations, devices, browsers and operating systems
- Goals, custom properties, funnels, journeys, filters and saved segments
- One dashboard for all sites, notes on the chart, and shared links that you can embed
- Weekly and monthly reports by email, and alerts for a traffic spike or a traffic drop
- Search terms from Google Search Console
- People with roles, and access to selected sites
- Daily backups
- Bot filter

## Locations

If the server is behind Cloudflare, Plume reads the country from the `CF-IPCountry` header. For regions and cities, download a database in the MaxMind format, for example DB-IP City Lite. Then set `GEOIP_DB` to its path. In Docker, save the file as `/data/geoip.mmdb`.

## Limits

Plume does not have these functions:

- SMTP. The emails need Amazon SES or Resend.

SQLite is a good fit for small and medium sites. For 80,000 events in one month, 1 CPU and 512 MB of memory are sufficient. For 1,000,000 events, use 2 CPUs and 2 GB. A report that needs more than 120 seconds stops with an error. See [the server size](docs/benchmarks.md).

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
npm run check
```

Read [CONTRIBUTING.md](CONTRIBUTING.md) to run Plume on your computer. [ARCHITECTURE.md](ARCHITECTURE.md) describes the parts.

## License

MIT. Plume is not affiliated with Plausible Analytics or Google.
