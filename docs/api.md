# API

Birdhide has three HTTP endpoints. They are compatible with Plausible, so a client of Plausible can use them with a new host.

| Endpoint | Use | API key |
|---|---|---|
| `POST /api/event` | Store a page view or a custom event | No |
| `POST /api/v2/query` | Read a report | Yes |
| `GET /api/v1/stats/realtime/visitors` | Count the visitors of the last five minutes | Yes |

An administrator creates an API key on the account page, or with `birdhide key:create <name>`. The other endpoints of Plausible do not exist here. For a monitor, use `GET /up`. It answers `200` when the server operates.

## Store an event

```sh
curl -i https://stats.example.com/api/event \
  -H 'User-Agent: Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
  -H 'X-Forwarded-For: 203.0.113.7' \
  -d '{"name": "Signup", "url": "https://example.com/welcome", "domain": "example.com", "props": {"plan": "pro"}}'
```

| Field | Content |
|---|---|
| `name` | `pageview`, or the name of a custom event. The maximum is 120 characters. |
| `url` | The full address of the page. Birdhide keeps the path and the campaign tags. |
| `domain` | The domain of the site in Birdhide. For more than one site, divide the domains by commas. |
| `referrer` | The address of the page before this one. |
| `props` | A maximum of 30 properties with text, numbers or booleans, and 8000 bytes in total. Birdhide ignores lists and objects. |

If your server sends the event, send the `User-Agent` and the address of the visitor. Without them, all visitors look like one visitor. Birdhide accepts `X-Forwarded-For` only from the networks in `TRUSTED_PROXIES`.

The answer to a valid event is `202`. If Birdhide did not store the event, the answer has two more headers:

| Header | Value |
|---|---|
| `x-plausible-dropped` | `1` |
| `x-birdhide-drop-reason` | `unknown-site`: no site has this domain. `bot`: the user agent is a bot, or it is empty. `no-visit`: an `engagement` event came without a page view. |

One address can send 1200 events in one minute. After that, the answer is `429` with the header `Retry-After`. Birdhide ignores the field `revenue`.

## Read a report

```sh
curl https://stats.example.com/api/v2/query \
  -H "Authorization: Bearer $KEY" \
  -d '{
    "site_id": "example.com",
    "metrics": ["visitors", "pageviews", "bounce_rate"],
    "date_range": "28d",
    "dimensions": ["visit:source"],
    "filters": [["is", "visit:country", ["MX", "US"]]],
    "order_by": [["visitors", "desc"]],
    "pagination": {"limit": 10}
  }'
```

```json
{
  "results": [{ "dimensions": ["Google"], "metrics": [1797, 3821, 54] }],
  "meta": {},
  "query": {}
}
```

The metrics are in the order of the query. The field `query` has a copy of your query.

| Field | Values |
|---|---|
| `metrics` | `visitors`, `visits`, `pageviews`, `events`, `views_per_visit`, `bounce_rate`, `visit_duration`, `scroll_depth`, `time_on_page`, `percentage`, `conversion_rate`, `group_conversion_rate` |
| `date_range` | `day`, `yesterday`, `24h`, `month`, `last_month`, `year`, `all`, a number of days such as `7d`, a number of months such as `12mo`, or two dates: `["2026-01-01", "2026-01-31"]` |
| `dimensions` | `time:minute`, `time:hour`, `time:day`, `time:week`, `time:month`, `event:page`, `event:goal`, `event:name`, `event:hostname`, `event:props:<name>`, `visit:channel`, `visit:source`, `visit:referrer`, `visit:utm_source`, `visit:utm_medium`, `visit:utm_campaign`, `visit:utm_content`, `visit:utm_term`, `visit:entry_page`, `visit:exit_page`, `visit:country`, `visit:region`, `visit:city`, `visit:device`, `visit:browser`, `visit:browser_version`, `visit:os`, `visit:os_version` |
| `filters` | A list of `[operator, dimension, [values]]`. The operators are `is`, `is_not`, `contains` and `contains_not`. You can join filters with `["and", [...]]`, `["or", [...]]` and `["not", filter]`. |
| `order_by` | A list of `[metric or dimension, "asc" or "desc"]` |
| `pagination` | `limit`, with a maximum of 10000, and `offset` |
| `include` | `time_labels: true` adds each time label to `meta`. `total_rows: true` adds the number of rows. |

`7d` and the other numbers of days end yesterday. Birdhide ignores an unknown key in `include`.

## Count the current visitors

```sh
curl -H "Authorization: Bearer $KEY" \
  "https://stats.example.com/api/v1/stats/realtime/visitors?site_id=example.com"
```

The answer is one number.

## Errors

An error is JSON: `{"error": "The site example.org does not exist."}`. The status is `400` for a wrong query, `401` for a wrong key and `404` for an unknown site. The errors of `/api/event` are plain text.
