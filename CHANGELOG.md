# Changelog

All notable changes to this project are in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/amedina068/plume-analytics/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/amedina068/plume-analytics/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/amedina068/plume-analytics/releases/tag/v0.1.0
