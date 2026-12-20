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

## 2026-12-20 16:10 IST · Gate 2 review of M0 (BUILD_LOG entries 2026-12-20 15:25..15:32 · M0 · workspace root, core/crates/ffi, apps/windows, apps/android, apps/ios, .github/workflows/ci.yml, android CI fixes)
Verdict: PASS (local M0 work; X-08 stays BUILT, not PASS, until CI has run green on all three platforms)
1. [S3] .github/workflows/ci.yml:68 · The Android job runs `cargo ndk ... build -p pet-ffi --release` after `dtolnay/rust-toolchain` installs the Android targets on the runner's `stable` toolchain. rust-toolchain.toml pins `channel = "stable"` with no targets. Locally `rustup show` in this repo resolves that file to the same `stable-<host>` toolchain that `rustup target add` writes to, so this should work on CI too; not proven, because the job has never run. If the first run fails with "can't find crate for `core`", add the two Android targets (and the two iOS ones) to rust-toolchain.toml. Same for the iOS job at lines 93-94.
2. [S3] apps/android/app/src/main/AndroidManifest.xml:5 · The application element has no `android:label`, so a launcher shows the placeholder id `app.petcompanion` instead of a name. Fine for M0; the name is AV's open question (docs/OPEN_QUESTIONS.md) and the label must come from docs/copy, not inline.
3. [S3] core/crates/ffi/src/lib.rs:33-36 · `hello_pet_returns_the_build_time_copy_line` duplicates `hello_pet_matches_the_copy_file` in tests/hello_pet.rs. Harmless; drop the duplicate when M1 next touches this file.
4. [S4] apps/android/app/build.gradle.kts:32 · Generated Kotlin bindings land in `build/generated/uniffi/app/petcompanion/core/pet_ffi.kt`; the ktlint exclude for "generated" in the same file is what keeps ktlint off them. Verified bindgen output shape locally (package app.petcompanion.core, `fun helloPet(): kotlin.String`, imports com.sun.jna). Keep the exclude when the Gradle file changes.
5. [S4] .github/workflows/ci.yml:55 · `gradle/actions/setup-gradle` is pinned to the peeled commit e8fca55 of v6.5.0 (confirmed with git ls-remote). `gradle-version: "8.11.1"` is a version string, not a checksum; the action fetches the distribution. Acceptable for M0; revisit at M10.
6. [S4] .github/workflows/ci.yml:116 · `brew install xcodegen` is not SHA-pinned (Homebrew formula, not an action). Noted in the workflow itself; acceptable for M0.
Tests run: cargo test --workspace on a fresh clone of b3b0db1 (6 passed: 3 unit pet-ffi, 2 integration pet-ffi, 1 pet-windows); cargo fmt --check (clean); cargo clippy --workspace --all-targets -- -D warnings (clean); cargo build --release -p pet-windows then ran target/release/pet-windows.exe -> "Hello from the pet core."; node tools/qc-gate.js . --tests "cargo test --workspace" on the fresh clone -> PASS, exit 0; node tools/guard-selftest.js -> 12/12 pass; docs/qc-gate-latest.txt present from the Stop hook. Bindings checked locally: uniffi-bindgen from target/debug/pet_ffi.dll produced pet_ffi.swift with `public func helloPet() -> String`, pet_ffiFFI.h + modulemap, and pet_ffi.kt in app.petcompanion.core with `fun helloPet(): kotlin.String`.
Hard rules checked: 1, 6 (hello_pet line is third person, no pet state), 14 (no keyboard code), 16 (no absence copy in docs/copy). Rules 2-5, 7-13, 15: no code exists yet for them to apply to.
Ledger: X-08 BUILT, evidence names ci.yml and hello_pet.rs; stays BUILT until the android and ios jobs have run green. X-07 unchanged (DONE).
Not verified here (environment): the android and ios CI jobs have never run; this machine has no Android SDK, JDK or Xcode, so they can only be verified by one GitHub Actions run. Nothing was pushed; commits are local (872b38e, d0117df, fa345ff, b3b0db1).
Open questions for AV: (a) confirm UniFFI MPL-2.0 is acceptable (not GPL/AGPL, file-level copyleft only); (b) pick the real Android applicationId / iOS bundle ID / Kotlin package (M0 placeholders: app.petcompanion, app.petcompanion.core); (c) review the new copy line dev.hello_pet "Hello from the pet core." (dev-only smoke line, same in Home and Forever).
Next: AV adds a GitHub remote and lets ci.yml run once. Hermes reviews that run, then M0 can move to PASS and M1 can start.
