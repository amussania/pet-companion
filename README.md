# Pet companion app

Private repository. Owner: AV. Builder: Claude Code. Quality reviewer: Hermes.

Start here:
- `CLAUDE.md` — what is being built, hard rules, build order, repo layout
- `docs/HERMES_QC_BRIEF.md` — the reviewer's checklist and verdict format
- `docs/HOW_QC_WORKS.md` — the three gates and how to run the deterministic gate
- `docs/FEATURES.md` — the feature ledger: what was supposed to be built and its proof
- `docs/BUILD_LOG.md` — Claude Code appends one entry per change
- `docs/QC_LOG.md` — Hermes writes one verdict per entry
- `docs/OPEN_QUESTIONS.md` — questions waiting on AV

Run the gate:

```
node tools/qc-gate.js . --tests "cargo test --workspace"
```
