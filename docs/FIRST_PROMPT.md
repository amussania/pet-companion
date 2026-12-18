# First prompt and build commands

Folder to open Claude Code in:

```
C:\Hermes\deliverables\pet-companion-repo
```

Launch it from that folder (PowerShell or Git Bash):

```
cd C:\Hermes\deliverables\pet-companion-repo
claude
```

Answer **Yes** to the folder trust question once. Do not enable "skip all permissions". The rules in `.claude/settings.json` (push asks, push to main / force push / .env reads denied) only work while permissions are on.

Submit this as the **first message** (M0 only):

```
You are the builder for the Pet companion app. Work one milestone at a time. This session is M0 only.

READ FIRST, in this order, before any code:
1. CLAUDE.md  (rules, stack, repo layout, build order)
2. docs/HOW_QC_WORKS.md  (the three gates)
3. docs/FEATURES.md  (the ledger: F-01..F-44, X-01..X-08)
4. docs/FEATURE_LIST.md  (feature list draft 2, the source of truth)
5. docs/HERMES_QC_BRIEF.md  (what the reviewer checks)
6. docs/BUILD_LOG.md, docs/QC_LOG.md, docs/OPEN_QUESTIONS.md, docs/copy/strings.en.json

SCOPE = M0 from CLAUDE.md section 7 only: repo skeleton, CI, toolchains, and a UniFFI "hello pet" that a Rust function returns and each app shows. Nothing from M1 or later. The ledger says M0 has no product features; only X-07 (gate) and X-08 (iOS builds in CI) apply.

ENVIRONMENT FACTS (already checked, do not re-install):
- Windows 11, git-bash shell (POSIX). Native tools need C:/... paths, not /c/...
- Rust is installed at C:\Users\amuss\.cargo\bin (rustc 1.100.1, cargo 1.100.1). Add it to PATH with: export PATH="$HOME/.cargo/bin:$PATH"
- MSVC Build Tools 2022 14.44 and Windows SDK 10.0.26100 are installed. Verified: a scratch cargo binary built and ran here. If cargo fails to link, stop and say so; do not try to install anything.
- No Android SDK and no Xcode on this machine. Android and iOS apps are scaffolded, and their builds run in GitHub Actions on ubuntu-latest and macos-latest. Do not try to build them locally. State that in the BUILD_LOG entry.
- No GitHub remote exists yet. Commit locally only. Do not create a repository, do not push.

HARD LIMITS FOR THIS SESSION:
- Never break CLAUDE.md section 2 (the 13 hard rules). No price, currency or plan limit hardcoded anywhere. All user-facing strings live in docs/copy/. No secrets or .env files.
- Do not edit docs/QC_LOG.md (Hermes writes it). Do not mark your own work passed.
- The version labels in FEATURE_LIST.md are release scope, not build order. CLAUDE.md section 7 is the build order.
- Keep each change small: one module per BUILD_LOG.md entry, under ~400 changed lines.

DO, IN ORDER:
1. Create the M0 skeleton exactly as CLAUDE.md section 5 lays it out: root Cargo.toml workspace, rust-toolchain.toml, core/crates/ffi (the only crate apps link) with a `hello_pet()` function returning a string, a unit test that proves it, and config for UniFFI bindings.
2. Scaffold apps/android (Kotlin + Compose, calling the FFI binding), apps/ios (Swift + SwiftUI, calling the FFI binding) and apps/windows (Rust binary that prints the string). Keep shells thin, no pet logic in them.
3. Add .github/workflows/ci.yml: format, lint, test, build for each platform on every pull request (ubuntu-latest for Android, macos-latest for iOS, windows-latest for Windows). CI must not be able to deploy to production.
4. Make the workspace build and test locally: cargo test --workspace must pass on this machine.
5. Run the gate: node tools/qc-gate.js . --tests "cargo test --workspace"  and it must print PASS.
6. Append one docs/BUILD_LOG.md entry per change in the exact shape already in that file, in this format:
   ## YYYY-MM-DD HH:MM IST · M0 · <module>
   Files: ... (new|changed)
   Purpose: ...
   Rules enforced: ...
   Tests: ... (count, passing)
   Open questions: ...
   Ready for QC: yes
   The entry must name the ledger IDs it moves (X-07, X-08, and any F-xx).
7. Mark anything uncertain with // QC-NOTE: and one line.
8. Then STOP. Do not start M1. Tell me in plain words what changed and paste the gate output.

If CLAUDE.md and a reference document disagree, stop and ask me instead of choosing.
```

What "done" looks like when Claude finishes M0: `cargo test --workspace` passes locally, the gate prints PASS, `docs/BUILD_LOG.md` has a new dated entry naming the ledger IDs, and `git log` shows local commits only.

---

## Build commands for the rest of the build (after I pass M0)

Each milestone gets one message in the same session (`claude -c` resumes the last one in this folder). Short form for the next milestone:

```
Next milestone: M1. Scope is the M1 rows of docs/FEATURES.md only (core pet model, quirk-quiz trait mapping, mood and behaviour state machine, hard-rule tests, SQLite store).

Read the M1 rows and the notes under the ledger table first. Re-read CLAUDE.md section 2 before touching the brain. Every enum variant and behaviour name must pass the gate. Property tests for rules 1, 2 and 7 are part of the milestone, not an extra. Run node tools/qc-gate.js . --tests "cargo test --workspace" and it must print PASS. Append one BUILD_LOG.md entry per change, name the ledger IDs it moves to BUILT, then STOP and report. Do not start M2.
```

For any later milestone, change the first line and the scope line only. One milestone per session message. Never put two milestones in one prompt.

After each milestone:
- Claude finishes, you paste its reply here.
- I run the gate fresh, read the diff against `docs/HERMES_QC_BRIEF.md`, run the tests, and write the verdict into `docs/QC_LOG.md`.
- PASS, then you say "Next milestone: M2" with the same shape. CHANGES or BLOCK, you paste my numbered findings to Claude and it fixes them before anything else.

## The three commands worth remembering

```
cd C:/Hermes/deliverables/pet-companion-repo
node tools/qc-gate.js . --skip-tests                        # quick gate, no test run (Stop hook runs this)
node tools/qc-gate.js . --tests "cargo test --workspace"    # full gate, must print PASS
git log --oneline --stat | head -40                         # what was committed
```
