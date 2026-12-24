# Server size

An event is a page view or a custom event. These sizes are for one server with all its sites.

| Events in one month | CPU | Memory | Disk for one year | 28 days | 12 months |
|---|---|---|---|---|---|
| 80,000 | 1 | 512 MB | 0.25 GB | 0.7 s | 8 s |
| 400,000 | 2 | 1 GB | 1.2 GB | 2.2 s | More than 30 s |
| 1,000,000 | 2 | 2 GB | 2.8 GB | 5 s | More than 30 s |
| 2,500,000 | 2 | 2 GB | 7 GB | 11 s | More than 30 s |

The last two columns are the time to load all the reports of the dashboard for one site that has all the events.

CAUTION: The server stops a request after 30 seconds. If a report needs more time, the dashboard shows an error. For a site with 400,000 events in one month, use periods that are shorter than 12 months.

If you have more than 1,000,000 events in one month, a column database is a better fit.

## What uses the server

- **Events use little.** One CPU stored 1,154 events in one second, with a 95th percentile of 81 ms. That is much more than the traffic of these sites.
- **Reports use the CPU.** A report reads each visit of the period. Two CPUs need approximately half the time of one.
- **Memory stays low.** The server used 14 MB when it was idle, and a maximum of 76 MB in all tests. The other memory is a cache for the database file.
- **The disk has approximately 230 MB for each million events.** Keep free space for the [backups](../README.md#backups).

## Results

### Events only

64 connections sent page views of 50,000 visitors for 30 seconds. No event failed.

| CPU | Memory limit | Events in one second | 95th percentile | Maximum memory |
|---|---|---|---|---|
| 0.25 | 128 MB | 334 | 309 ms | 33 MB |
| 0.5 | 256 MB | 622 | 185 ms | 33 MB |
| 1 | 512 MB | 1,154 | 81 ms | 42 MB |
| 2 | 1 GB | 1,165 | 80 ms | 42 MB |

SQLite writes one event at a time, so a second CPU does not increase the event rate.

### Reports

The database has the events of one year. The time is for the first load of seven reports at the same time, with an empty disk cache.

| Events in the database | CPU | Memory limit | 28 days | 12 months |
|---|---|---|---|---|
| 1 million | 0.5 | 256 MB | 1.5 s | 18.3 s |
| 1 million | 1 | 512 MB | 0.7 s | 8.4 s |
| 1 million | 2 | 1 GB | 0.3 s | 4.3 s |
| 5 million | 0.5 | 256 MB | 9.7 s | More than 30 s |
| 5 million | 1 | 512 MB | 4.5 s | More than 30 s |
| 5 million | 2 | 1 GB | 2.2 s | More than 30 s |
| 12 million | 1 | 1 GB | 10.3 s | More than 30 s |
| 12 million | 2 | 2 GB | 5.2 s | More than 30 s |
| 30 million | 1 | 1 GB | 21.1 s | More than 30 s |
| 30 million | 2 | 2 GB | 10.6 s | More than 30 s |

### Events and reports together

The test sent events for 15 seconds, and one person opened the dashboard four times for 28 days. No event failed.

| Events in the database | CPU | Events in one second | 95th percentile |
|---|---|---|---|
| 1 million | 1 | 761 | 194 ms |
| 5 million | 2 | 531 | 357 ms |
| 12 million | 2 | 327 | 386 ms |
| 30 million | 2 | 359 | 364 ms |

## Method

[`scripts/bench.mjs`](../scripts/bench.mjs) starts the Docker image with limits for the CPU and the memory, and with no swap. The workflow [Benchmarks](../.github/workflows/bench.yml) runs the script on the standard runners of GitHub. These results are from the [run of 2026-12-24](https://github.com/amedina068/plume-analytics/actions/runs/51618034547).

- The visits are random. Each visit has two events and a different visitor.
- The load generator runs on the same computer as the server, outside the limits.
- Each job ran on a different processor model, so do not compare small differences between databases.
- The memory does not include the disk cache, because the system can take it back.
