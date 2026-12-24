# Changelog

All notable changes to this project are in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-24

### Added

- A benchmark for the CPU, the memory and the disk. See [docs/benchmarks.md](docs/benchmarks.md).

### Changed

- The dashboard has a new design. A side bar has the reports and the sites. The chart shows columns, with the comparison period behind them.
- The reports show the logos of the sources, the browsers and the systems. The server has the logo files.
- The dashboard uses the font Instrument Sans. The server has the font, so the browser sends no request to a third party.
- The reports count the visitors of each UTC day separately. The numbers are the same, and the reports of large sites are faster.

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

[Unreleased]: https://github.com/amedina068/birdhide/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/amedina068/birdhide/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/amedina068/birdhide/releases/tag/v0.1.0
