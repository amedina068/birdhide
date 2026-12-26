# Plume

Plume is a small self-hosted web analytics server. It is a Laravel for Rust application with an Inertia + React + shadcn/ui dashboard and one SQLite file.

## Rules of This Project

- Do not add a cookie, browser storage, a stored IP address or a request that sends visitor data to a third party. Privacy is the first feature.
- Plume has its own script and API (`/api/v1`). Do not add names, endpoints or formats of another product. The only exception is `src/import/`, which reads the exports of Plausible and Google Analytics.
- Do not copy code from the Plausible server. Its license is AGPL, and this project has the MIT license.
- All reports go through the query engine in `src/stats/`. Do not write a second path for the dashboard.
- If you change `resources/tracker/script.js`, run `npm run build:tracker`. The server embeds `script.min.js`.

## Map

- `src/ingest/` — Turns one event into a visit row and an event row. It has the bot list, the sources and the visitor hash.
- `src/stats/` — The query engine. It merges `visits`, `events` and `imported`.
- `src/stats/rollup.rs` — The daily and monthly totals. A tick in the server builds them. A query with a filter reads the visits instead. `tests/feature/rollup.rs` compares the two.
- `src/stats/funnel.rs` and `src/stats/journey.rs` — The funnels and the journeys. They read the events in order.
- `src/http/handlers/reports.rs` — The reports of a site. `all_sites.rs` and `share_links.rs` use the same functions. A `Reader` tells what the person can see.
- `src/import/` and `src/export.rs` — Plausible files, Google Analytics 4, and the CSV export. `queue.rs` runs the imports in the background.
- `src/http/handlers/mcp.rs` — The MCP server for AI agents. It only reads data.
- `src/http/handlers/setup.rs` — The page that creates the first user.
- `docker/plume` and `install.sh` — The start script of the image and the installer. `scripts/test-image.sh` tests both.
- `src/http/middleware/access.rs`, `people.rs`, `invitations.rs` — Roles and access. Put each new route in the correct group of `src/routes/web.rs`.
- `src/search.rs` — The search terms of Google Search Console.
- `src/alerts.rs`, `src/backup.rs`, `src/doctor.rs` — Traffic alerts, daily backups and the `doctor` command.
- `src/reports.rs` — Weekly and monthly emails. A tick in the server sends them.
- `resources/js/components/dashboard/` — The dashboard. It posts the same query body as the API.
- `resources/js/components/command-menu.tsx` — The menu of Ctrl+K. If you add a page, add it to this menu.
- `docs/api.md` — The API. If you change an endpoint, change this file.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs` for the dashboard, `public.rs` for the script and the APIs).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `database/migrations/` — Database migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build`

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `ai-sdk` — AI agents, tools, structured output, streaming chat, conversations, embeddings, media generation, classification, and AI fakes.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
