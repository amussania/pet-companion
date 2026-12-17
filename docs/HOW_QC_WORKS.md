# How the quality checks work (three gates, one direction of travel)

Claude Code builds. Nothing reaches AV without passing gate 1 and gate 2.

```
Claude Code writes code + appends docs/BUILD_LOG.md
        |
        v
Gate 1  Deterministic gate  (tools/qc-gate.js, runs on every Stop hook and in CI)
        copy guard, forbidden pet states, hardcoded prices, secret scan, traceability, test suite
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

## Gate 1: tools/qc-gate.js

Run it by hand any time:

```
node tools/qc-gate.js . --tests "cargo test --workspace"    # full run
node tools/qc-gate.js . --skip-tests                       # hook / CI quick run
node tools/qc-gate.js . --json                              # machine-readable QcResult
```

What each check does:

| Check | Catches | Severity |
| --- | --- | --- |
| copy-guard | Banned phrases in `docs/copy/` and in string literals of code files | S1 |
| forbidden-states | `Sick`, `Starving`, `Dead`, `Gone` and friends as enum/state names | S1 |
| hardcoded-price | `₹49`, `$4.99`, `Rs 99` written straight into code | S2 |
| secret-scan | gitleaks: API keys, tokens, private keys anywhere in the repo | S1 |
| traceability | Missing `docs/BUILD_LOG.md`, incomplete latest entry, logged file that does not exist | S2 |
| test-suite | The test command you pass fails | S1 |

Rules of the road, inherited from hermes-qc: a check that cannot run is **INCONCLUSIVE**,
never PASS. Findings are S1/S2 only; S3 and S4 quality notes are Hermes' job in Gate 2.
Copy guard scans string literals, so a comment saying "never sick" does not trip it.

The Stop hook in `.claude/settings.json` runs the quick gate after each Claude turn
and writes to `docs/qc-gate-latest.txt`. It is a nudge, not a lock: the real gate is the
CI workflow and Hermes running it fresh on a clean checkout.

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
