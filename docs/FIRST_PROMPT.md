# First prompt and build commands (CLAUDE.md v2)

Folder to open Claude Code in:

```
C:\Hermes\deliverables\pet-companion-repo
```

Launch it from that folder (PowerShell or Git Bash):

```
cd C:\Hermes\deliverables\pet-companion-repo
claude
```

Answer **Yes** to the folder trust question once. Do not enable "skip all permissions". The guard hook (`.claude/hooks/guard.js`) and the deny rules in `.claude/settings.json` only matter while permissions are on.

---

## The first message (M0 only)

```
You are the builder for the Pet companion app. Work ONE milestone at a time. This session is M0 only.

READ FIRST, in this order, before any code:
1. CLAUDE.md  (16 hard rules, stack, layout, build order M0..M15)
2. docs/HOW_QC_WORKS.md  (the three gates, the guard hook, the gate command)
3. docs/FEATURES.md  (the ledger: F-01..F-44, X-01..X-13)
4. docs/FEATURE_LIST.md  (feature list draft 2, the source of truth)
5. docs/HERMES_QC_BRIEF.md  (what the reviewer checks)
6. docs/BUILD_LOG.md, docs/QC_LOG.md, docs/OPEN_QUESTIONS.md, docs/copy/strings.en.json

SCOPE = M0 only, from CLAUDE.md section 7: repo skeleton, CI, toolchains, and a UniFFI "hello pet" that a Rust function returns and each app shows.
M0 has no numbered feature. The ledger rows that apply are X-07 (deterministic gate) and X-08 (CI builds, iOS in CI only, CI cannot deploy).
Nothing from M1 or later. No greetings/typing/billing/product features.

ENVIRONMENT FACTS (already verified on this machine, do not re-install):
- Windows 11, git-bash (POSIX) shell. Native tools need C:/... paths, not /c/...
- Rust at C:\Users\amuss\.cargo\bin (rustc 1.100.1, cargo 1.100.1). In every shell: export PATH="$HOME/.cargo/bin:$PATH"
- MSVC Build Tools 2022 14.44 + Windows SDK 10.0.26100 installed. A scratch cargo binary built and ran. If linking fails, stop and say so. Do not install anything.
- No Android SDK, no Xcode. Do not try to build Android/iOS locally: scaffold them and let GitHub Actions build (ubuntu-latest for Android, macos-latest for iOS, windows-latest for Windows).
- No GitHub remote. Commit locally only. Do not create a repository, do not push.

HARD LIMITS (all session):
- CLAUDE.md section 2 has 16 rules. Never break one. All user-facing text in docs/copy/ only. No price, plan limit or currency hardcoded. No secrets, no .env.
- Never use a global keyboard hook (SetWindowsHookEx); typing is M6, not now; when it is built it is Raw Input counting only (rule 14).
- Do not build anything in section 9's rejected list. Do not add features outside the ledger.
- Do not edit docs/QC_LOG.md (Hermes writes it) or docs/reference/. Do not mark your own work passed.
- Version labels in FEATURE_LIST.md are release scope. CLAUDE.md section 7 is the build order.
- Each change small: one module per BUILD_LOG.md entry, under ~400 changed lines.

DO, IN ORDER:
1. Root Cargo.toml workspace (core/, backend/, apps/windows/), rust-toolchain.toml (stable, edition 2024), .gitignore (target/, .env*, *.pem...).
2. core/crates/ffi: the only crate apps link. A `hello_pet()` returning a string, a unit test proving it, UniFFI scaffolding/config. No pet logic yet.
3. apps/android (Kotlin + Compose, thin shell calling the FFI binding), apps/ios (Swift + SwiftUI, thin shell), apps/windows (Rust binary printing the string). No pet logic in shells.
4. .github/workflows/ci.yml: format, lint, test, build for each platform on pull_request and push to main. ubuntu-latest (Android), macos-latest (iOS), windows-latest (Windows). permissions: contents: read. Pin every third-party action to a commit SHA (use the SHAs already in qc-gate.yml). Never pull_request_target.
5. Make the workspace build and test locally: cargo test --workspace must pass here.
6. Run: node tools/qc-gate.js . --tests "cargo test --workspace"  -> must print PASS (not FAIL, not INCONCLUSIVE).
7. Append a docs/BUILD_LOG.md entry per change in the exact shape already in the file:
   ## YYYY-MM-DD HH:MM IST · M0 · <module>
   Files: path (new|changed)
   Purpose: ...
   Rules enforced: ...
   Tests: path (count, passing)
   Open questions: ...
   Ready for QC: yes
   Name the ledger IDs it moves (X-07, X-08).
8. Anything uncertain: mark // QC-NOTE: and one line.
9. STOP. Do not start M1. Report in plain words what changed + paste the gate output.

If CLAUDE.md and a reference disagree, stop and ask me instead of choosing.
```

Done looks like: `cargo test --workspace` passes locally; gate prints PASS with `--tests`; `docs/BUILD_LOG.md` has a new dated entry naming X-07/X-08; `docs/qc-gate-latest.txt` shows the hook ran; commits are local only.

---

## The gate run after each milestone (Hermes does this, not you)

```
cd C:/Hermes/deliverables/pet-companion-repo
node tools/qc-gate.js . --tests "cargo test --workspace"
node tools/guard-selftest.js
```

Paste Claude's reply here. I run the gate fresh on a clean checkout, read the diff against `docs/HERMES_QC_BRIEF.md`, run the tests, and write the verdict into `docs/QC_LOG.md`.

---

## Per-milestone message (one milestone per message, never two)

Use this template for M1..M14. Change only the headline, the scope line and the ledger IDs.

```
Next milestone: M1. Scope is the M1 rows of docs/FEATURES.md only:
F-02 (quirk-quiz trait mapping), F-19 (days together), X-03 (copy guard), X-04 (Mode explicit) —
core pet model, mood and behaviour state machine, hard-rule tests, SQLite store.

Re-read CLAUDE.md section 2 before touching the brain. Every enum variant and behaviour name must pass the gate (no Sick/Dead/Gone/Starving). Property tests for rules 1, 2, 7 are part of the milestone. Run node tools/qc-gate.js . --tests "cargo test --workspace" -> PASS. One BUILD_LOG entry per change, naming the ledger IDs it moves to BUILT. Then STOP and report. Do not start M2.
```

Scope lines for each milestone (which ledger rows):

| Milestone | Ledger rows to build | Notes for the message |
| --- | --- | --- |
| M0 | X-07, X-08 | first prompt above |
| M1 | F-02, F-19, X-03, X-04 | core only; UI lands later |
| M2 | X-01, X-02 | accounts, age gate, consent, export, delete, Postgres, Terraform ap-south-1 |
| M3 | F-03, F-04 | pet-studio pipeline + artist queue and internal review page (auth + audit log) |
| M4 | F-01, F-02, F-05, F-06, F-10, F-12, F-13, F-14, F-15, F-16, F-17, F-18, F-20, F-21, F-33, X-02 | Android app; overlay 24h perf budget |
| M5 | F-23, F-24, F-25, X-11 | family, nudges, presence, care activity feed, Android live widget |
| M6 | F-05, F-06, F-09, F-10, F-11, F-17, X-09 | Windows companion; typing = Raw Input count only (rule 14) |
| M7 | F-01, F-05, F-06, F-25 | iPhone; no overlay, no background voice |
| M8 | X-05 + F-04 purchase | billing, one entitlement, likeness_check one-time, yearly plans behind flag |
| M9 | F-19, F-27, F-32, F-34, F-38, F-40, X-06 | remaining v1.0 features + Home->Forever switch |
| M10 | (hardening) | closed beta, perf fixes, store review prep; release gate is AV's |

Post-v1.0 milestones, only after M10 PASS and AV says go (each behind its flag):

| Milestone | Ledger rows | Flag |
| --- | --- | --- |
| M11 | F-26, F-29, F-30, X-10 + yearly plan test on | `pet_visits`, `tap_to_greet`, `friend_stamps` |
| M12 | F-07, F-22, F-28, F-31, F-36, F-39, F-41 | `real_sounds`, `mood_checkin`, `memory_wall`, `nearby_friends`, `anniversary_care`, `tricks`, `pet_corner` |
| M13 | F-08, F-35, F-37, F-43, F-44 | `grows_up`, `keepsake_book`, `ai_notes`, `care_log`, `pet_diary` |
| M14 | F-42 | `assistant` |
| M15 | Mac, iPad, watches, TVs, second region | new ledger section needed from AV first |

Example M11 message:

```
Next milestone: M11 (v1.1, behind flags). Scope is the M11 rows of docs/FEATURES.md: F-26 pet visits, F-29 tap to greet, F-30 friend stamps, X-10 (consent rules for greetings: both tap, Forever off until owner turns on, under-18 off unless parent turns it on, discovery token only — rule 15), plus switching on the yearly-plan test built in M8.

Every feature here sits behind its named flag and defaults off. Run node tools/qc-gate.js . --tests "cargo test --workspace" -> PASS. One BUILD_LOG entry per change naming the ledger IDs and flag names. Then STOP and report. Do not start M12.
```

---

## Three commands worth remembering

```
cd C:/Hermes/deliverables/pet-companion-repo
node tools/qc-gate.js . --skip-tests                        # quick gate (also runs on the Stop hook)
node tools/qc-gate.js . --tests "cargo test --workspace"    # full gate, must print PASS
git log --oneline --stat | head -40                         # what was committed locally
```
