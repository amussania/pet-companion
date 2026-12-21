# ADR 0001: Pin rusqlite to 0.39 so the core store and the sqlx backend share one workspace

Date: 2026-12-21 · Milestone: M2 · Status: proposed (Hermes reviews, AV approves)

## Context

CLAUDE.md section 4 puts the backend on sqlx with compile-time checked queries, and section 5
puts `core/`, `backend/` and `apps/windows/` in one Cargo workspace. M1 shipped the on-device
store on rusqlite 0.44 (bundled SQLite through `libsqlite3-sys` 0.41).

sqlx 0.9 has an optional SQLite driver (`sqlx-sqlite`) that depends on `libsqlite3-sys` in the
range `>=0.30.1, <0.38`. The backend does not enable it. Cargo still refuses to resolve the
workspace: only one package in a lockfile may declare `links = "sqlite3"`, and Cargo checks that
across optional dependencies too. With rusqlite 0.44 the backend cannot join the workspace.

## Options

1. **Pin rusqlite to 0.39** (`libsqlite3-sys` 0.37, inside sqlx's range). One workspace, one lockfile, `cargo test --workspace` covers everything.
2. Put the backend in its own Cargo workspace. Keeps rusqlite 0.44, but breaks the one-workspace layout in CLAUDE.md section 5 and the gate's `cargo test --workspace` would stop covering the backend.
3. Drop sqlx for `tokio-postgres`. Loses the compile-time query checks CLAUDE.md section 4 asks for.

## Decision

Option 1. `Cargo.toml` pins `rusqlite = "0.39"` with a QC-NOTE pointing here.

## Consequences

- The core store's API calls are unchanged; `cargo test -p pet-store` passes on 0.39 (all store tests, including the days-together property test and every migration test).
- The bundled SQLite is a little older than with 0.44. Nothing in the M1 schema needs a newer SQLite feature (STRICT tables, triggers and `user_version` are all older than both).
- Licence unchanged (MIT; bundled SQLite is public domain).
- Revisit when sqlx widens its `libsqlite3-sys` range; then rusqlite can move forward again.
