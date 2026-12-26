# Changelog

All notable changes to this project are in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0] - 2026-12-25

### Added

- Plume sends email with Amazon SES or Resend. Before, it had only Resend.
- People can log in with Google, Microsoft or a server with OpenID Connect. See [Single sign-on](README.md#single-sign-on).
- An administrator can require the two-step login.
- One dashboard for all sites, with the sum of the sites that you can open.
- Shared links: a person with the link reads the reports of one site with no account. You can embed the dashboard in another page.
- Journeys: see what the visitors do after a page or an event, or before it.
- Two more rules for a funnel: strict, and flexible.
- Notes on the chart, for example for the launch of a product. The API can add a note after each deployment.
- Revenue goals: an event can have an amount and a currency. The dashboard and the API show the total and the average revenue. The guests of a public dashboard do not see them.
- The API can add, change and delete sites and goals, and invite people. It needs an API key that can change the sites. The keys from before only read.
- The command `mail:test` sends a test email.

## [0.5.0] - 2026-12-25

### Added

- A site can exclude IP addresses and pages. Plume does not store their events.
- A site can keep its data for a number of months. The server deletes the older data. The default is no limit.
- The report of the campaigns says what a UTM tag is.

### Changed

- The daily backups are compressed, with the extension `.sqlite.gz`. See [Backups](README.md#backups) for the new restore command.

## [0.4.0] - 2026-12-25

### Added

- An API key can read only one site. The other sites do not exist for this key, also in the MCP server.
- The login can have a second step: a code from an authenticator app. Each person turns it on in the account page and gets eight recovery codes.
- You can rename a segment.

### Fixed

- The settings page follows a change of the part after `#` in the address.

## [0.3.1] - 2026-12-25

### Security

- A guest of a public site cannot stop the reports of the other people. The guests have two of their own turns, and a query has a limit of page goals and dimensions.
- A client cannot select the address that the event limit and the visitor ID use. Plume reads only the addresses that a trusted proxy saw. Cloudflare is a trusted proxy by default.
- An import stops at a row with more than 1 MB. Before, a small ZIP file could use all the memory. A site can have three open uploads.
- A very large number of days in a period gets a clear error.
- The login has a limit for each client, also when it tries many accounts.
- A new password ends the open link for a new password.
- A session ends after 90 days, not after 400 days.
- The guests of a public site do not get the names and the filters of the segments.
- An imported page cannot make a link to another host.
- The MCP server tells the agent that the names come from visitors. The email reports shorten long names.
- The container has no Linux capabilities, and the automatic HTTPS sends the HSTS header.

### Changed

- If your own server sends the events of the visitors, add its address to `TRUSTED_PROXIES`. See [docs/api.md](docs/api.md#store-an-event).

## [0.3.0] - 2026-12-25

### Changed

CAUTION: Change the script tags and the API clients when you install this version. The old names do not work.

- Plume has its own script, `plume.js`. The names `plausible.js`, `script.*.js`, `pa-<id>.js` and `birdhide.js` are gone. Attributes of the tag replace the file names, for example `data-local`.
- The attribute `data-domain` is now `data-site`, and the function `plausible(...)` is now `plume(...)`.
- An element sends an event with `data-plume-event="Signup"`, or with the class `plume-event=Signup`.
- Plume has its own API: `/api/v1/events`, `/api/v1/query`, `/api/v1/sites` and `/api/v1/sites/<domain>/current`. The rows of a report have names. See [docs/api.md](docs/api.md).
- The tools of the MCP server use the same new names.
- The automatic events are `Outbound link`, `File download` and `Form submission`. An import of Plausible gives them the same names.
- The list of imports shows each import, and you can delete an import together with its data.
- A link for a person with an account sets only a new password. It does not change the role or the sites.
- The dashboard explains the selected number, and shows the time zone of the site.
- The settings page tells when the server cannot send email.
- The list of open invitations shows the role and the sites.
- The commands `site:delete` with no confirmation and `export` to an existing file stop with an error.

### Fixed

- After a logout, the Back button does not show private pages. This protection needs HTTPS or `localhost`.
- On a phone, long names of sites, funnels and segments do not make the page wider. A tap on a row of a report filters the dashboard.
- The chart shows the exact first and last day of the period. Before, a chart by month ended on the first day of the last month.
- A screen reader hears the number of the selected period and filter. Before, it heard the previous number.
- The keyboard focus stays in the form after you remove a funnel step or create an invitation.
- The borders of the fields are easier to see.
- A double click on a deletion does not end on an error page.
- The settings page asks before you leave it with changes that you did not save.
- A wrong period in the address shows the default period, not an empty page.
- An invitation link that does not work tells why.
- A site needs a correct domain. Before, Plume accepted `-.-`.
- A request to the API with a broken JSON body gets a JSON error, not an HTML page. `plume --version` shows the version of Plume.

### Removed

- The Script ID of a site, and the option `--script-id` of `site:add`.

## [0.2.0] - 2026-12-24

### Added

- A benchmark for the CPU, the memory and the disk. See [docs/benchmarks.md](docs/benchmarks.md).
- Daily and monthly totals. The server builds them in the background, and the reports of long periods with no filter read them.
- Imports in the background, with their progress on the settings page. An import of a file continues after a restart. The limit of 3 million rows is gone, and a file can have 10 GB.
- The command `totals:build`, and the variables `BACKUP_KEEP` and `IMPORT_DIR`.

### Changed

- Birdhide has a new name: Plume Analytics. The image is `ghcr.io/amedina068/plume-analytics`, and the command is `plume`. See [the update from version 0.1.0](README.md#update-from-birdhide-010).
- The variables of `install.sh` start with `PLUME_`, and the header of a dropped event is `x-plume-drop-reason`.
- The dashboard has a new design. A side bar has the reports and the sites. The chart shows columns, with the comparison period behind them.
- The reports show the logos of the sources, the browsers and the systems. The server has the logo files.
- The dashboard uses the font Instrument Sans. The server has the font, so the browser sends no request to a third party.
- The reports count the visitors of each UTC day separately. The numbers are the same, and the reports of large sites are faster.
- A maximum of four reports read the database at the same time, so the events of the visitors do not wait for them.
- A report can use 120 seconds. The limit was 30 seconds.
- A backup needs less free space while the server writes it.

### Fixed

- The comparison of a day that is not complete stops at the same time of the day before.
- The bot filter finds more monitors, crawlers and screenshot services.
- The events API accepts an engagement time and a scroll depth with decimals.
- The deletion of a large site does not stop the events of the other sites. It also deletes the files that wait for an import.
- The search for the visit of an event, the number of current visitors and the list of sites read only the necessary rows.
- The export of a large site reads one month at a time, so it needs less memory.

## [0.1.0] - 2026-12-24

The first version.

### Added

- The script `birdhide.js`, with no cookies and no storage in the browser.
- The script names, the events API and the Stats API v2 of Plausible.
- The dashboard with sources, pages, locations, devices, goals, custom properties, funnels, filters and segments.
- A command menu (Ctrl+K or Cmd+K) that opens each site, period and page.
- A dashboard for phones, keyboards and screen readers, in a light and a dark theme.
- The import of Plausible exports and of Google Analytics 4 properties.
- The export of all reports to one CSV file.
- People with the roles viewer, editor and administrator, and access to selected sites.
- Search terms from Google Search Console.
- Weekly and monthly reports by email, and alerts for a traffic spike or a traffic drop.
- Daily backups, and the commands `backup` and `doctor`.
- An MCP server for AI agents.
- Compressed files and long-term browser caching, with or without a proxy.
- The Docker image for amd64 and arm64, with automatic HTTPS, and the install script.

[Unreleased]: https://github.com/amedina068/plume-analytics/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/amedina068/plume-analytics/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/amedina068/plume-analytics/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/amedina068/plume-analytics/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/amedina068/plume-analytics/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/amedina068/plume-analytics/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/amedina068/plume-analytics/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/amedina068/plume-analytics/releases/tag/v0.1.0
