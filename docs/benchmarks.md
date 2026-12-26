# Server size

An event is a page view or a custom event. These sizes are for one server with all its sites.

| Events in one month | CPU | Memory | Disk for one year | 28 days | 12 months | 12 months with a filter |
|---|---|---|---|---|---|---|
| 80,000 | 1 | 512 MB | 0.5 GB | 0.9 s | 0.2 s | 1.6 s |
| 400,000 | 2 | 1 GB | 2.2 GB | 1.5 s | 0.6 s | 5.3 s |
| 1,000,000 | 2 | 2 GB | 5.3 GB | 3 s | 1.5 s | 17 s |

The last three columns are the time to load all the reports of the dashboard for one site that has all the events.

The disk size does not include the backups. Each backup is a full, compressed copy of the database, and the server keeps seven. To keep fewer copies, set `BACKUP_KEEP`.

We did not measure more than 12 million events in one database. For much more traffic, a column database is a better fit.

## What uses the server

- **Events use little.** One CPU stored 1,061 events in one second, with a 95th percentile of 113 ms. That is much more than the traffic of these sites.
- **Long periods read totals.** The server builds daily and monthly totals in the background. A report for 12 months with no filter reads these totals and not each visit.
- **Filters read each visit.** The time of a report with a filter grows with the number of visits in the period. Two CPUs need approximately half the time of one.
- **Memory stays low.** The server used 17 MB when it was idle, and a maximum of 244 MB in all tests. The other memory is a cache for the database file.
- **The disk has approximately 440 MB for each million events.** This size includes the totals.

A report that needs more than 120 seconds stops with an error.

## Results

### Events only

64 connections sent page views of 50,000 visitors for 30 seconds. No event failed.

| CPU | Memory limit | Events in one second | 95th percentile | Maximum memory |
|---|---|---|---|---|
| 0.25 | 128 MB | 216 | 503 ms | 30 MB |
| 0.5 | 256 MB | 483 | 225 ms | 32 MB |
| 1 | 512 MB | 1,061 | 113 ms | 35 MB |
| 2 | 1 GB | 1,156 | 106 ms | 35 MB |

SQLite writes one event at a time, so a second CPU does not increase the event rate much.

### Reports

The database has the events of one year. The dashboard loads seven reports at the same time. The test loads them one time with an empty disk cache, and three times more. The table has the first time or the median of the other times, whichever is longer.

| Events in the database | CPU | Memory limit | 28 days | 12 months | All time | 28 days, one country | 12 months, one country |
|---|---|---|---|---|---|---|---|
| 1 million | 0.5 | 256 MB | 1.5 s | 0.3 s | 2.0 s | 0.5 s | 3.6 s |
| 1 million | 1 | 512 MB | 0.9 s | 0.1 s | 2.6 s | 0.2 s | 1.6 s |
| 1 million | 2 | 1 GB | 0.4 s | 0.1 s | 2.1 s | 0.1 s | 1.2 s |
| 5 million | 1 | 512 MB | 3.0 s | 0.6 s | 4.2 s | 0.9 s | 8.5 s |
| 5 million | 2 | 1 GB | 1.5 s | 0.6 s | 2.9 s | 0.5 s | 5.3 s |
| 12 million | 1 | 1 GB | 5.0 s | 2.1 s | 9.9 s | 3.3 s | 31.8 s |
| 12 million | 2 | 2 GB | 3.0 s | 1.5 s | 6.0 s | 1.6 s | 16.8 s |

The first build of the totals for one year used 111 seconds for 1 million events, 395 seconds for 5 million and 1,145 seconds for 12 million. The server does this work one time, in the background. After that, it adds one day at a time.

### Events and reports together

The test sent events for 15 seconds, and one person opened the dashboard four times for 28 days. No event failed.

| Events in the database | CPU | Events in one second | 95th percentile |
|---|---|---|---|
| 1 million | 1 | 970 | 158 ms |
| 5 million | 2 | 1,677 | 100 ms |
| 12 million | 2 | 475 | 303 ms |

## Method

[`scripts/bench.mjs`](../scripts/bench.mjs) starts the Docker image with limits for the CPU and the memory, and with no swap. The workflow [Benchmarks](../.github/workflows/bench.yml) runs the script on the standard runners of GitHub. These results are from the [run of 2026-12-24](https://github.com/amedina068/plume-analytics/actions/runs/51653691850).

- The visits are random. Each visit has two events and a different visitor.
- A database with 12 million events has approximately 240,000 different pages.
- The load generator runs on the same computer as the server, outside the limits.
- Each job ran on a different processor model, so do not compare small differences between databases.
- The memory does not include the disk cache, because the system can take it back.
