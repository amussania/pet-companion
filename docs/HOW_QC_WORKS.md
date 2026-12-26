# How the quality checks work (three gates, one direction of travel)

Claude Code builds. Nothing reaches AV without passing gate 1 and gate 2.

```
Claude Code writes code + appends docs/BUILD_LOG.md
        |
        v
Gate 1  Deterministic gate  (tools/qc-gate.js, runs on every Stop hook and in CI)
        copy guard, forbidden pet states, hardcoded prices, security patterns,
        secret scan (working tree + git history), traceability, test suite
        verdict: PASS / FAIL / INCONCLUSIVE  (exit 0 / 1 / 2)
        |
        v
Gate 2  Hermes review  (reads BUILD_LOG entry, QC-NOTE lines, the diff, runs the tests, writes docs/QC_LOG.md)
        verdict per entry: PASS / CHANGES / BLOCK
        |
        v
Gate 3  AV release gate  (manual walk-through in both modes, store copy, privacy policy, store submission)
```

Gate 1 is a machine with no opinions. It is the smoke alarm: it catches the obvious
fire in seconds and it is cheap enough to run after every single change.
It cannot tell you the app "feels" right or that a feature is really finished.
That is Gate 2 and Gate 3.

## What runs before Claude even acts (the guard hook)

`.claude/hooks/guard.js` is a `PreToolUse` hook. It denies calls the builder must
never make, before Claude gets a chance to try them twice:

- editing `docs/QC_LOG.md` (Hermes writes it) or `docs/reference/`
- `git push`, `gh repo create`, `gh pr create/merge`, force push
- `cargo/npm/docker publish`, `terraform apply/destroy`, AWS write calls
- reading `.env`, `.pem`, `.p12`
- recursive delete of a root, home or parent path

It is a second line behind `.claude/settings.json` permissions (deny > ask > allow).
Self-test: `node tools/guard-selftest.js` (12 cases).

## Gate 1: tools/qc-gate.js

Run it by hand any time:

```
node tools/qc-gate.js . --tests "cargo test --workspace"    # full run
node tools/qc-gate.js . --skip-tests                       # quick run (Stop hook)
node tools/qc-gate.js . --json                              # machine-readable QcResult
```

What each check does:

| Check | Catches | Severity |
| --- | --- | --- |
| copy-guard | Banned phrases (rules 3/6/7/16) in `docs/copy/`, string literals, HTML text. Includes family-widget absence copy ("nobody fed", "hasn't been fed") | S1 |
| forbidden-states | `Sick`, `Starving`, `Dead`, `Gone` and friends as enum/state names; `Hungry`/`Thin`/`Sad` states flagged for review | S1 / S2 |
| hardcoded-price | `₹49`, `$4.99`, `Rs 99` written straight into code or copy files | S2 |
| security-patterns | Global keyboard hook (`SetWindowsHookEx`, `WH_KEYBOARD_LL`), `addJavascriptInterface`, `eval`, TLS disabled, public S3 ACL, open 0.0.0.0/0 ingress, wrong AWS region, `pull_request_target`, unpinned actions, `write-all`, Rust `unwrap()` outside tests, `unsafe` outside FFI/renderer bridge or without `// SAFETY:` | S1 / S2 |
| secret-scan | gitleaks on the working tree **and the full git history**, redacted. A key deleted in a later commit is still a leak | S1 |
| traceability | Missing/incomplete latest `docs/BUILD_LOG.md` entry, logged file that does not exist, ledger ID that is not in `docs/FEATURES.md` | S2 |
| test-suite | The test command you pass fails | S1 |

Rules of the road, inherited from hermes-qc: a check that cannot run is **INCONCLUSIVE**,
never PASS. Findings are S1/S2 only; S3 and S4 quality notes are Hermes' job in Gate 2.
Copy guard scans string literals in code, so a comment saying "never sick" does not trip it.
Symlinks are never followed; paths in logs must be repo-relative.

The Stop hook in `.claude/settings.json` runs the quick gate after each Claude turn
and writes to `docs/qc-gate-latest.txt`. It is a nudge, not a lock: the real gate is the
CI workflow and Hermes running it fresh on a clean checkout.

## Backend tests need a throwaway Postgres (from M2)

The backend crates (`pet-db`, `pet-accounts`, `pet-studio`, `pet-family`, `pet-api`) use sqlx compile-time checked queries,
so **building** them needs a migrated Postgres, and their tests create one fresh database per
test on the same server. There is no committed offline query cache (its JSON would trip the
price check on `$1` placeholders). A test that cannot reach the database fails; nothing is skipped.

Run a local, throwaway Postgres 16 in Docker (never install Postgres on the host):

```
docker run -d --name pet-m2-pg -e POSTGRES_USER=pet -e POSTGRES_PASSWORD=pet_local_test \
  -e POSTGRES_DB=pet -p 127.0.0.1:55432:5432 postgres:16
export DATABASE_URL=postgres://pet:pet_local_test@127.0.0.1:55432/pet
cargo run -p pet-db --bin pet-db-migrate      # forward-only migrations, before compiling the backend
node tools/qc-gate.js . --tests "cargo test --workspace"
docker rm -f pet-m2-pg                         # when done
```

The password is a local test value for a container bound to 127.0.0.1, not a secret. CI does the
same with a Postgres service container (`backend` job in `ci.yml`, and `qc-gate.yml`). The Windows
CI job cannot run service containers, so it lints and tests the workspace with the backend
crates excluded; the `backend` job covers them.

## Local backend for the phone run (M4)

For the 24-hour phone run, `pet-api` runs on AV's machine behind an HTTPS tunnel, with test data
only. Local mode is off unless `PET_LOCAL_MEDIA_DIR` is set.

| Variable | What it does |
| --- | --- |
| `PET_LOCAL_MEDIA_DIR` | Turns local mode on. A full path to a folder outside the repository, where photos and paintings are kept |
| `PET_PUBLIC_BASE_URL` | The tunnel's `https://` address. Without it, finished paintings cannot be opened |
| `PET_LOCAL_ART_FILE` | Optional. A full path to a finished painting (JPEG or PNG, at most 20 MiB). Every painting is then this picture |

With `PET_LOCAL_ART_FILE` set in local mode, Gemini is not used: `GEMINI_API_KEY` is not needed and
no photo is sent to Gemini. Things to know:

- The file is not matched to the pet. Every pet, and every "does this look like them?" repaint,
  gets the same picture. The body follows the size the owner chose.
- `pet-api` does not start if the path is relative, or the file is missing, unreadable, too large or
  not a JPEG or PNG. The message is `PET_LOCAL_ART_FILE has an invalid value`; it never shows the path.
- The file is read again for every painting, so it can be replaced without a restart. If it has
  gone bad by then, that painting fails (`generator_failed`) and can be tried again, within the
  usual number of tries.
- Unset or empty, or with local mode off, the generator is Gemini and `GEMINI_API_KEY` must be set.

Such a run shows the app, the queue and the overlay working. It says nothing about Gemini or about
how good a likeness is.

## Gate 2: Hermes review

Hermes reads, in this order: newest `docs/BUILD_LOG.md` entry, any `// QC-NOTE:` lines,
the changed files against the universal checklist and module checklist in
`docs/HERMES_QC_BRIEF.md`, then runs the tests and runs Gate 1. Findings go into
`docs/QC_LOG.md` numbered, with file:line, rule, and the fix. Hermes never edits code.

## Gate 3: AV release gate

Only AV submits. The checklist is section 8 of `docs/HERMES_QC_BRIEF.md`.

## Where the "what was supposed to be done" list lives

`docs/FEATURES.md`. Every feature has an ID, a plan, a milestone and an evidence cell.
Claude Code may only build from that list plus CLAUDE.md. Hermes rejects an entry
whose evidence cell does not point at a test or a QC log entry. If a feature is not
in the ledger, it was not supposed to be built.
