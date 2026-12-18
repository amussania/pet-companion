# Hermes QC log

One entry per review. Newest last. Verdicts: PASS / CHANGES / BLOCK.

## 2026-12-18 18:40 IST · Gate 1 check of the seed commit
Verdict: PASS (seed only, no product code yet)
1. [note] tools/qc-gate.js run on the seed: copy-guard, forbidden-states, hardcoded-price, secret-scan and traceability all clean. No test-suite check was run because there is no Rust code yet (M0 adds it).
Tests run: node tools/qc-gate.js . --skip-tests (PASS)
Hard rules checked: none applicable yet
Next: M0 scope is CLAUDE.md section 7. First BUILD_LOG entry expected after the repo skeleton is in place.

## 2026-12-18 22:10 IST · Gate 1 check of the v2 upgrade (CLAUDE.md v2, gate hardening, guard hook)
Verdict: PASS (process artefacts only; no product code yet)
1. [S4] CLAUDE.md updated to v2: 16 hard rules, M11-M14 post-launch milestones, artist likeness check, live family widget, care activity feed, typing rule 14, greetings rule 15, widget rule 16. Reference links swapped for in-repo copies; competitor map not captured yet (OPEN_QUESTIONS).
2. [S4] docs/FEATURES.md re-aligned to v2: 44 features, 28 at v1.0 (F-01..F-44 split), 19 commitments X-01..X-13, milestone mapping M0..M14, one flag per post-launch feature.
3. [S4] docs/HERMES_QC_BRIEF.md updated: rules 14-16 checks, banned "nobody fed / hasn't been fed" family-widget copy, security checklists (auth on artist review page, signed URLs, webhook verification, workflow pinning, Android exported components, widget push reload), perf row for family widget.
4. [S4] tools/qc-gate.js hardened: copy guard now covers rule 16 absence phrases; new security-patterns check (global keyboard hook, addJavascriptInterface, eval, TLS disabled, public S3, 0.0.0.0/0 ingress, wrong region, pull_request_target, unpinned actions, write-all, Rust unwrap outside tests, unsafe outside ffi/renderer or without SAFETY); secret scan now also scans git history (redacted); traceability requires ledger IDs that exist in docs/FEATURES.md.
5. [S4] .claude/hooks/guard.js added (PreToolUse): denies edits to docs/QC_LOG.md and docs/reference/, git push, gh repo create/pr, terraform apply/destroy, docker push, package publish, .env/.pem reads, parent-path recursive delete. Tested 12/12 via tools/guard-selftest.js and live: a claude -p attempt to edit QC_LOG.md was denied; a git push attempt in a scratch repo was denied by permissions; a plain echo ran.
6. [S4] .github/workflows/qc-gate.yml pinned to commit SHAs, gitleaks install checksum-verified (sha256 matches release checksums).
Tests run: node tools/qc-gate.js . --skip-tests (PASS); node tools/qc-gate.js . --tests "node -e process.exit(0)" on dirty fixtures (FAIL, as expected, 9 security + 2 copy findings + secret in history); node tools/guard-selftest.js (all 12 pass); claude -p hook sanity (passed, Stop hook wrote docs/qc-gate-latest.txt).
Hard rules checked: 1, 3, 6, 7, 14, 15, 16 (gate coverage); no product code exists yet.
Next: AV pastes docs/FIRST_PROMPT.md M0 message into Claude Code in this folder. Hermes reviews M0 when BUILD_LOG has an entry.
