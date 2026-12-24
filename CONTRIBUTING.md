# Contributing to Plume

Plume is small on purpose. Before you add a feature, open an issue and describe the problem.

## Stack

- Rust and [Laravel for Rust](https://laravel.com/rust/docs) for the server
- Inertia, React, TypeScript, shadcn/ui and Tailwind CSS for the dashboard
- SQLite for the data

[ARCHITECTURE.md](ARCHITECTURE.md) describes the parts. [AGENTS.md](AGENTS.md) has the rules of the code.

## Local setup

You need Rust 1.99 or later and Node.js 24.

```sh
npm ci
npm run build
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate
cargo run -- demo
cargo run -- setup:url
cargo run
```

Open the setup URL and create your account. The site `demo.example` has random visits.

## Checks

Run these commands before you open a pull request. CI runs them too.

```sh
cargo fmt
cargo clippy --workspace --all-targets -- -D warnings
cargo test
npm run check
npm run build
```

If you change `resources/tracker/script.js`, commit the new `script.min.js`. `npm run build` writes it.

## Rules

- Keep the privacy rules of the README. A change must not add a cookie, a stored IP address or a request to a third party.
- Plume has its own script and API. Do not add a compatibility layer for another product.
- If you change a field or an endpoint, change `docs/api.md`.
- Do not copy code from the Plausible server. Its license is AGPL, and Plume has the MIT license.
- Add a test for each change of the server.
- Add a line to `CHANGELOG.md` for each change that a user can see.

## Release

1. Set the version in `Cargo.toml`. Then run `cargo check`.
2. In `CHANGELOG.md`, move the lines of `[Unreleased]` to a section with the version and the date.
3. Merge the change into `main`. Then wait for a green CI run.
4. Push the tag, for example `v0.2.0`. The workflow publishes the image on GHCR.
5. Create the GitHub release from the section of `CHANGELOG.md`.
