# Plume Features

Plume is a self-hosted web analytics server. The public documentation is at https://plume.amedina.me/docs.

Each instance has three sites: `demo.example` with random visits of many days, `private.example` with a few visits, and `new.example` with no visits. The administrator can open all sites. The editor and the viewer can open only `demo.example`.

| ID | Feature | Role | Location |
|---|---|---|---|
| F01 | Log in and log out | All | `/login` |
| F02 | List of sites | All | `/` |
| F03 | Add a site | Administrator | `/`, **Add site** |
| F04 | Dashboard | All | `/sites/demo.example` |
| F05 | Periods, comparison and interval | All | The dashboard |
| F06 | Filters and segments | All read, editor saves | The dashboard |
| F07 | Command menu | All | Ctrl+K |
| F08 | Goals, properties and funnels | Editor | The settings and the dashboard |
| F09 | General settings and public dashboard | Editor | `/sites/demo.example/settings` |
| F10 | Email and alerts | Editor | The settings |
| F11 | Import and export | Editor | The settings |
| F12 | Delete a site | Administrator | The settings |
| F13 | People and invitations | Administrator | `/people` |
| F14 | Account, password and API keys | All, keys only administrator | `/account` |
| F15 | Tracking script and events API | Visitor, developer | `/js/plume.js`, `POST /api/v1/events` |
| F16 | Query API | Developer | `POST /api/v1/query` |
| F17 | MCP server | Developer | `/mcp` |
| F18 | Theme and languages of the content | All | All pages |

## QA steps

### F01 Log in and log out

1. Enter a wrong password. Expected: an error that does not tell if the email exists.
2. Enter the correct data. Expected: the list of sites.
3. Log out. Then press the back button of the browser. Expected: no private data is available.

### F02 List of sites

1. Open `/`. Expected: each site that the person can open, with its recent visitors.
2. Open a site from the list. Expected: its dashboard.

### F03 Add a site

1. Add `shop.example` with a time zone. Expected: the page shows the script tag to install.
2. Add the same domain again, then a wrong domain. Expected: a clear error for each one.

### F04 Dashboard

1. Open `demo.example`. Expected: the totals, a chart, and reports for sources, pages, locations, devices and goals.
2. Change each tab of each report. Expected: the list changes, and the numbers agree with the totals.
3. Open the full list of a report, and search in it. Expected: only the matching rows stay.
4. Open `new.example`. Expected: the page tells the person what to do next.

### F05 Periods, comparison and interval

1. Select each period, and then select dates. Expected: the chart and all reports change.
2. Turn on the comparison. Expected: each total shows its change.
3. Change the interval and the metric of the chart. Expected: the chart changes.
4. Reload the page, and copy the address to a new tab. Expected: the same view.

### F06 Filters and segments

1. Select a row of a report. Expected: a filter for this value, and all reports use it.
2. Add a filter by hand, change it, and remove it. Expected: the reports agree with the filters.
3. As the editor, save the filters as a segment, and open it later. Expected: the same filters.
4. Rename the segment in the settings of the site. Expected: the new name in the menu of segments.

### F07 Command menu

1. Press Ctrl+K or Cmd+K. Expected: a menu that opens each site, period and page.

### F08 Goals, properties and funnels

1. In the settings, add a goal for the path `/pricing`. Expected: the goal shows in the dashboard.
2. Select a goal in the dashboard. Expected: the reports show conversions, and the properties of the event if it has some.
3. Create a funnel with two steps or more. Expected: the dashboard shows the people in each step.
4. Delete the goal and the funnel. Expected: a confirmation first, and the events stay.

### F09 General settings and public dashboard

1. Change the time zone. Expected: a confirmation that the change is saved.
2. Turn on the public dashboard, and open the site in a private window. Expected: the reports show with no login and no settings.
3. Turn it off. Expected: the private window loses the access.
4. In **Exclude and keep**, add your address. Expected: your next visits do not count.

### F10 Email and alerts

1. Enter two email addresses and save. Expected: they are there after a reload. This instance does not send email.
2. Enter a wrong address. Expected: a clear error.

### F11 Import and export

1. Export `demo.example`. Expected: a CSV file with the daily totals.
2. Import this file into `new.example`. Expected: the page shows the progress, and then the dashboard shows the history.
3. Import a file of another type. Expected: a clear error.
4. Delete an import. Expected: its data goes away.

The import from Google Analytics needs a real key, so do not test it.

### F12 Delete a site

1. Delete `new.example`. Expected: a confirmation first. Then the site is not in the list.

### F13 People and invitations

1. Invite `new@example.com` as a viewer of one site. Expected: a link that you can copy.
2. Open the link in a private window, and choose a password. Expected: access to this site only.
3. Open the link again. Expected: the link does not work.
4. Change the access of a person, then delete the person. Expected: the change operates at once.

### F14 Account, password and API keys

1. Change the password with a wrong current password, then with the correct one. Expected: an error, then a success.
2. As the administrator, create an API key. Expected: the page shows the key one time.
3. Delete the key. Expected: requests with this key get `401`.
4. Create a key for one site. Expected: with this key, the other sites do not exist.
5. Turn on the two-step login, log out, and log in again. Expected: the login asks for a code. A recovery code works one time.

### F15 Tracking script and events API

1. Put the script tag in a test page and open it. For `localhost`, add `data-local` and `data-site="new.example"` to the tag. The script ignores automated browsers, so an automated test must remove `navigator.webdriver`.
2. Expected: the dashboard shows a current visitor.
3. Send a custom event with properties. Expected: a goal and its properties.
4. Send events with `curl`, as the API documentation tells. Expected: the documented statuses and headers.

### F16 Query API

1. Do each example of the API documentation. Expected: the documented answers.
2. Send wrong queries and a wrong key. Expected: the documented errors.
3. Compare the numbers with the dashboard. Expected: the same numbers.

### F17 MCP server

1. Connect an MCP client, or send JSON-RPC with `curl`. Expected: the list of tools.
2. Call each tool. Expected: the same data as the dashboard, and no tool can change data.

### F18 Theme and languages of the content

1. Use a light and a dark theme of the system. Expected: all pages are easy to read.
2. Use paths, sources and properties with emoji, Chinese and Arabic text. Expected: they show correctly.

### F19 Revenue and notes

1. Send an event with `revenue`. Expected: the dashboard shows the total, the average, and the revenue of each source and goal.
2. Add a note to a day. Expected: the chart has a mark on this day, and the tooltip shows the text.
3. Open the public dashboard with no account. Expected: no revenue and no notes.

### F20 Shared links and all sites

1. Create a shared link in the settings. Open it with no account. Expected: the reports of this site only.
2. Embed the link in another page. Expected: the dashboard works in the frame.
3. Delete the link. Expected: the address answers "Not Found".
4. Open "All sites" with two or more sites. Expected: the sum of the sites that this person can open.

### F21 Funnels and journeys

1. Add one funnel of each kind with the same steps. Expected: the numbers obey the rule of each kind.
2. In the Goals panel, open "Journeys" and select a page. Expected: the next actions, with the visits that end there.
3. Select "Before". Expected: the actions before this page.

## Known limits

- The email reports need a mailer: Amazon SES or Resend.
- Search Console and Google Analytics need a real Google key.
- A shared link has no password.
