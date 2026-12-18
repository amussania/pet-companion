# Pet companion app

Private repository. Owner: AV. Builder: Claude Code. Quality reviewer: Hermes.

Start here:
- `CLAUDE.md` — what is being built, 16 hard rules, build order (M0 to M15), repo layout
- `docs/HERMES_QC_BRIEF.md` — the reviewer's checklist (updated for v2) and verdict format
- `docs/HOW_QC_WORKS.md` — the three gates, the guard hook and how to run the deterministic gate
- `docs/FEATURES.md` — the feature ledger: 44 features, 28 at v1.0, 16 post-launch flags, X-01..X-13
- `docs/BUILD_LOG.md` — Claude Code appends one entry per change
- `docs/QC_LOG.md` — Hermes writes one verdict per entry
- `docs/OPEN_QUESTIONS.md` — questions waiting on AV
- `docs/FIRST_PROMPT.md` — the M0 prompt and the per-milestone message template

Run the gate:

```
node tools/qc-gate.js . --tests "cargo test --workspace"
node tools/guard-selftest.js        # checks the PreToolUse guard hook
```
