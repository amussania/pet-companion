# CLAUDE.md: Pet companion app

This file tells Claude Code what is being built, how the repository is organised, the rules that can never be broken, and the order to build in. Read it fully before writing any code. When this file and a request disagree, ask AV before acting.

Owner: AV. Builder: Claude Code. Quality reviewer: Hermes (a separate AI reviewer, see `docs/HERMES_QC_BRIEF.md`). Nothing ships until Hermes has passed it and AV has approved it.

## 1. What we are building

A companion app that turns a photo of someone's pet into an animated, illustrated pet that lives on their screens. It works for pets that are alive (**Home mode**) and pets that have passed away (**Forever mode**). Every feature exists in both modes. Forever mode is gentler in tone and has a few quiet memorial features.

The core loop is affection, not guilt. The pet remembers the person, reacts to them, and carries care from their family, for example Mum sending "drink water" through the pet.

Reference documents (in the repo, read before starting each milestone):

- Feature list, draft 2 (44 features, the source of F-01 to F-44): `docs/FEATURE_LIST.md` (transcribed from `docs/reference/Features-draft2.pdf`)
- Feature ledger, the build scope per milestone and the proof column: `docs/FEATURES.md`
- Architecture and pricing draft: `docs/reference/architecture-and-pricing.md`
- Feasibility map: `docs/reference/feasibility-map.html` and `docs/reference/Feasibility-map.pdf`
- How the quality gates work: `docs/HOW_QC_WORKS.md`

Do not fetch claude.ai/artifact links; they need a login. The copies in this repo are the reference. (The competitor map is not captured locally yet; see `docs/OPEN_QUESTIONS.md`.) If a reference disagrees with this file, this file wins until AV says otherwise.

### Feature ledger and Later flags

`docs/FEATURES.md` lists the 28 features that ship in v1.0 (built across M1 to M10), the 16 post-launch features (M11 to M14), the cross-cutting commitments (X-01 onward) and the feature flag name for each Later feature. Build only rows whose Milestone column is the current milestone. Anything marked Later sits behind its feature flag and is not built before M11, even if the milestone table mentions it.

### Platforms

| Platform | What the pet can do | Shell language |
| --- | --- | --- |
| Android | Roams over other apps (overlay), reacts, sleeps, delivers nudges | Kotlin with Jetpack Compose |
| iPhone | Lives in the app, Home Screen and Lock Screen widgets, Live Activity in the Dynamic Island. **It cannot draw over other apps. Do not try.** | Swift with SwiftUI, WidgetKit, ActivityKit |
| Windows | Roams the desktop in a transparent, always-on-top, click-through window; wakes to its name by voice; reacts to typing (counts key presses, never reads them); can be picked up and dropped; optional quiet taskbar strip mode | Rust |
| Web (small) | Sign-up, payment for Windows and web users, family invites, data export, account deletion | Server-rendered pages from the Rust backend |

Later platforms (after M10, each with its own milestone and QC gate): **Mac** (roams the desktop; reuse the Rust Windows app), **iPad** (reuse the iPhone app), **Android TV and Google TV** (full-screen pet room and screensaver where allowed; no roaming over shows), **Apple TV** (in-app room and Top Shelf), **Wear OS and Apple Watch** (tile, complication or Smart Stack glance, tap to pet, nudges).

**One pet, one place.** The pet is on one device at a time: the one the person is actively using. When they switch, it walks off the old screen and onto the new one; other devices show it asleep in its home spot. Nudges and pet reminders go to the active device only. The backend `presence` module tracks the active device (live connection on desktops and TVs, push on phones).

### Markets and pricing

All paid plans are **monthly subscriptions that renew automatically**. Yearly plans are the same subscription paid 12 months up front; they are built in M8 but stay switched off at launch and are tested in v1.1 behind a flag. Two things are one-time purchases: the optional **artist likeness check** (v1.0, product ID `likeness_check`, India test price around ₹299 to ₹499, set in store and backend config, never in code) and possibly the keepsake book later (undecided).

| Plan | India | Global |
| --- | --- | --- |
| Free | 7-day preview of Companion; rest, pause and grief support are free forever | Same |
| Companion | ₹49 a month (₹399 a year, suggested) | **Undecided** |
| Family | ₹99 a month (₹799 a year, suggested) | **Undecided** |
| Forever and Smart | ₹149 a month (₹1,199 a year, suggested) | **Undecided** |

The artist likeness check is open to anyone with a pet, on any plan, and is never required. Pet greetings and friend stamps (v1.1) are free for everyone, including after a plan lapses, because every greeting introduces the app to someone new.

Global prices are not decided. AV proposed $4.99 / $8.99 / $9.99; $4.99 / $7.99 / $12.99 is also on the table. **Never hardcode a price.** Prices come from the store products (Google Play, App Store) and from backend config (Razorpay and the web). Plan IDs are `companion`, `family`, `forever_smart`.

Launch in India first, with servers in AWS Mumbai (`ap-south-1`). Other countries come later, with a second region.

## 2. Hard rules (never break these)

These rules protect grieving users. Each one must be covered by an automated test or a lint check where possible. If a feature request conflicts with one of them, stop and ask AV.

1. **The pet never gets sick, never gets thin, never runs away and never dies.** There is no state in the pet brain that represents illness, injury, starvation or death. Neglect only makes the pet sleepier or a little sulky, and it is happy as soon as the person comes back.
2. **No streak that resets.** "Days together" counts days with any interaction. Missed days are simply not added. The counter never goes down.
3. **No guilt notifications.** Never send copy like "Bruno is crying", "Bruno misses you", "Bruno is hungry", or "Don't leave Bruno alone". Pet-initiated notifications are positive ("Bruno found a sunny spot") and capped at **2 per day**.
4. **The pet never asks for money.** Upgrade prompts come from the app, in the app's voice, never from the pet's mouth or animations.
5. **No loot boxes, gems, or premium currencies.** Accessories are earned through care or sold plainly at a shown price.
6. **The pet does not speak for itself by default.** It responds with animation, sounds and short narrated lines in the third person ("Bruno wags"). It never gives life advice or forgiveness, and never says anything like "I'm waiting for you" or "come back to me". In Forever mode, the assistant (later) carries answers, but the pet never "talks".
7. **Forever mode never shows the pet hurt, scared, crying or in pain.** The five-tap grumble is a comic huff and a turned back, nothing more.
8. **Never celebrate or mark the date a pet passed** unless the person chose that date for anniversary care.
9. **A lapsed subscription never harms the pet.** The pet drops back to the free basics and is still loving. Pets, memories and art are never deleted because of payment.
10. **Leaving is easy.** Rest or pause a pet, export all memories, and delete the account, all from settings, with no dark patterns.
11. **Under-18 users need verified parental consent** before any account is created (India DPDP rules). Build the age gate and consent flow in the first version.
12. **Gentle support is always reachable:** a quiet link to human help, including India's free Tele MANAS line, 14416.
13. **AI-written text is always labelled as AI** and is off by default where the feature list marks it as high grief risk.
14. **Keystrokes are counted, never read.** The Windows typing reaction receives key-down events, keeps only a running count and a typing rate in memory, and throws the key code away immediately. No key, word, text, app name or window title is ever recorded, stored, logged or sent. It is opt-in, has a tray switch, and stops in full when switched off.
15. **Greetings need consent on both sides, and a Forever pet is never greeted by surprise.** Pet greetings are off by default in Forever mode; only the owner can turn them on. A greeting happens only when both people tap. Nearby discovery shares a short-lived random token, never a name, account ID, phone number or location. Greetings are off for under-18 accounts unless the parent turns them on.
16. **The family widget shows only care that happened.** It says "Didi gave Bruno a biscuit", never "Nobody has fed Bruno today" or anything that points at who did not care.

## 3. Architecture

```
            Android app             iPhone app             Windows app
        (Kotlin shell + Rive)  (Swift shell + Rive)   (all Rust + Rive)
     Nearby Connections (v1.1)  Multipeer (v1.1)       typing counter (local only)
                 \                    |                     /
                  \-------- Rust core (shared, via UniFFI) -/
                              pet brain, sync, rules
                                      |
                              HTTPS + live sync
                                      |
                 Rust backend, one service (AWS ap-south-1)
     accounts+family | nudges | pet studio | billing | greetings (v1.1) | assistant (stub)
         Postgres (RDS) | Redis/Valkey | S3 + CloudFront | SQS
                                      |
        FCM / APNs / Windows push | Play, App Store, Razorpay | AI providers
```

- **Rust core** (`core/`): the pet's personality traits, mood and behaviour state machine, the rules from section 2, nudge scheduling and caps, offline storage and sync. It is compiled into each app. Phones call it through UniFFI-generated Kotlin and Swift bindings.
- **Native shells**: own the lifecycle, permissions, overlay or widgets, notifications and drawing. They ask the core what the pet should do and play the matching animation. They do not contain pet logic.
- **Animation**: Rive files with a state machine per body template. The core outputs behaviour names, and each Rive state machine maps those names to animations. Artists own the `.riv` files in `art/`.
- **Backend** (`backend/`): one Axum service, built as a modular monolith. Modules talk through Rust traits, not HTTP. Split a module into its own service only when AV approves an ADR.
- **Background jobs**: AI pet painting and other slow work go on SQS. The app never waits on them synchronously.
- **Family activity feed** (v1.0): the `family` module keeps a short rolling list of positive care events per pet ("Didi gave Bruno a biscuit"), kept 7 days. It feeds the Android widget, the iPhone Home Screen and Lock Screen widgets (WidgetKit timeline reloads triggered by push, within Apple's budget) and the in-app pet.
- **Artist likeness check** (v1.0): an optional paid step in `pet-studio`. The job joins a review queue; a human artist sees only the source photos and the generated art for that job, makes fixes, and returns it. Artist access is through a minimal internal page with audit logging. Who the artists are, and their contract, is AV's call.
- **Pet greetings** (v1.1): phones discover each other only while both apps are open. Android to Android uses Google's Nearby Connections; iPhone to iPhone uses Apple's Multipeer Connectivity; Android to iPhone falls back to a QR code that holds a one-time token. The `greetings` backend module swaps the token for the two pets' public cards (name, art, personality hints) only after both people accept. The friend stamp card is stored per pet. Background sensing ("pet perks up nearby" with apps closed) is not in scope until it can meet the battery budget and an ADR is approved.
- **AI providers** sit behind traits (`ArtGenerator`, `AssistantProvider`) so providers can be swapped. The cost model assumes a small, fast model for the assistant (for example `claude-haiku-5-5`). AV confirms the model before the assistant milestone.

## 4. Stack

| Area | Choice |
| --- | --- |
| Rust | Stable toolchain pinned in `rust-toolchain.toml`, edition 2024 |
| Core storage | SQLite via `rusqlite`, migrations in the core |
| FFI | UniFFI; Android built with `cargo-ndk`, iOS packaged as an XCFramework |
| Backend | Axum, Tokio, `sqlx` (compile-time checked queries), Postgres 16+, `tracing` |
| Errors | `thiserror` in libraries, `anyhow` only in binaries and tests |
| Android | Kotlin, Jetpack Compose, `WindowManager` overlay (`SYSTEM_ALERT_WINDOW`), foreground service, Play Billing Library |
| iPhone | Swift, SwiftUI, WidgetKit, ActivityKit, StoreKit 2 |
| Windows | Rust: `winit` window with transparency and click-through, `wgpu`, tray icon, MSIX packaging. If no maintained Rust Rive runtime fits, embed Rive's C++ runtime through FFI and record the choice in an ADR |
| Push | Firebase Cloud Messaging, APNs, Windows Push Notification Services |
| Windows input | Raw Input API (`RegisterRawInputDevices` with `RIDEV_INPUTSINK`) through the `windows` crate. Not a global keyboard hook (`SetWindowsHookEx`), which looks like a keylogger to antivirus tools. Signed MSIX build |
| Nearby (v1.1) | Android: Google Play services Nearby Connections. iPhone: Multipeer Connectivity. Cross-platform: QR code with a one-time token |
| Payments | Google Play Billing, StoreKit 2, Razorpay Subscriptions with UPI Autopay (Windows and web) |
| Infra | Terraform, AWS ECS Fargate, RDS Postgres, ElastiCache (Valkey), S3, CloudFront, SQS; backups copied to `ap-south-2` |
| CI | GitHub Actions: format, lint, test, build for every platform on each pull request |

## 5. Repository layout

```
/
  CLAUDE.md
  rust-toolchain.toml
  Cargo.toml                    # workspace for core/, backend/, apps/windows/
  docs/
    HERMES_QC_BRIEF.md          # the reviewer's brief; keep it in sync
    HOW_QC_WORKS.md             # the three gates and how to run the deterministic gate
    FEATURE_LIST.md             # feature list draft 2, the source of truth for what exists
    FEATURES.md                 # the ledger: ID, version, plan, milestone, care flag, proof
    BUILD_LOG.md                # you append to this after every change (section 8)
    QC_LOG.md                   # Hermes writes one verdict per entry; never edit it
    OPEN_QUESTIONS.md           # questions for AV, one per line, with date
    reference/                  # source documents: Features PDF, feasibility map, architecture draft
    adr/                        # one file per decision: 0001-title.md
    copy/                       # all user-facing text, per mode and language
  tools/
    qc-gate.js                  # deterministic gate: copy guard, states, prices, secrets, forbidden APIs, traceability, tests
  core/
    crates/pet-model/           # types: Pet, Traits, Mode, Memory, Nudge, Plan
    crates/pet-brain/           # mood and behaviour state machine
    crates/rules/               # hard rules, caps, quiet hours, copy guard
    crates/store/               # SQLite storage and migrations
    crates/sync/                # sync protocol with the backend
    crates/ffi/                 # UniFFI facade; the only crate apps link
  backend/
    crates/api/                 # Axum routes, auth, request validation
    crates/accounts/            # sign-up, age gate, parental consent, deletion, export
    crates/family/              # circles, invites, two-way consent, care activity feed
    crates/nudges/              # family nudges, caps, push fan-out
    crates/presence/            # which device the pet is on; hand-off between devices
    crates/pet-studio/          # photo upload, art jobs, template matching, artist check queue
    crates/billing/             # one entitlement record per account from all stores
    crates/greetings/           # v1.1: one-time greet tokens, friend stamps, Forever opt-in
    crates/assistant/           # stub until its milestone; trait only
    crates/db/                  # sqlx pool, migrations/ (forward only)
    crates/jobs/                # SQS workers
    crates/web/                 # small server-rendered site
  apps/
    android/
    ios/
    windows/
  art/                          # .riv files and template specs (owned by AV's artist)
  infra/                        # Terraform
  .github/workflows/
```

## 6. Coding conventions

- Small, single-purpose files. One module, one responsibility. A file over about 400 lines is a signal to split.
- Rust: `cargo fmt`, `cargo clippy -- -D warnings`. No `unwrap()` or `expect()` outside tests and `main`. No `unsafe` outside `core/crates/ffi` and the Windows renderer bridge, and every `unsafe` block gets a `// SAFETY:` comment.
- Kotlin: ktlint. Swift: swift-format. Keep native code thin; any pet logic found in a shell is a bug.
- Every public function in the core and backend has a doc comment that says what it does and which rule (section 2) it enforces, if any.
- **All user-facing text lives in `docs/copy/`** (and the platform resource files generated from it), never inline. Each string has a Home and a Forever variant where tone differs. The copy guard in `core/crates/rules` scans every string at build time against the banned list in section 2.
- Times are stored in UTC and shown in the user's local time. Quiet hours and bedtime follow the device's time zone.
- Money is stored as integer minor units with an ISO currency code. Never floats.
- Feature flags for anything marked "Later" in the feature list, so it can ship dark.
- Secrets come from AWS Secrets Manager or the platform keychain. Never commit keys, tokens, `.env` files or signing certificates.
- No advertising SDKs. No analytics SDK that shares data with third parties. Product analytics, if added, are self-hosted and stored in India, and need an ADR.
- Tests: unit tests next to the code, integration tests per backend module, and snapshot or UI tests for key screens. A change without tests is not done.

## 7. Build order

Work one milestone at a time. Each milestone ends with a Hermes QC gate. Do not start the next milestone until Hermes has passed the current one and AV has said go.

| # | Milestone | Done when |
| --- | --- | --- |
| M0 | Repo skeleton, CI, toolchains, UniFFI "hello pet" called from Android, iOS and Windows | CI green on all three platforms; a Rust function returns a string shown in each app |
| M1 | Core: pet model, traits from the quirk quiz, mood and behaviour state machine, hard-rule tests, SQLite store | Property tests prove no reachable "sick", "dead" or "gone" state; days-together never decreases |
| M2 | Backend skeleton: accounts, age gate and parental consent, auth, Postgres migrations, Terraform for `ap-south-1` | Sign-up, login, export and delete work end to end in a staging stack |
| M3 | Pet studio: photo upload, art job on SQS, template matching, "does this look like them?" tweak step, first painting free on Companion; artist likeness check queue and internal review page (payment hooks up in M8) | A photo produces a painted pet that the Android app can play; a job can be sent to the artist queue and returned |
| M4 | Android app: onboarding, quiz, first-meeting reveal, overlay pet with favourite spots, feeding, petting, five-tap grumble, sleep, fetch, surprises, morning hello, pet reminders, rest and pause; press and hold to pick the pet up and drop it somewhere new | The overlay runs for 24 hours on a mid-range phone within the performance budget in the QC brief |
| M5 | Family and presence: circles of up to 5, invites with two-way consent, family nudges with receiver controls, quiet hours and a daily cap; presence so the pet and nudges go to the active device only; family care activity feed and the Android live family widget | Mum sends "drink water" and it arrives once, on the device the person is using, as the pet carrying a note; the receiver can mute or leave; "Didi gave Bruno a biscuit" shows on the widget within a minute |
| M6 | Windows companion: same pet, desktop roaming, voice wake by name (on-device), tray controls; typing reactions (counts key presses, never reads them; opt-in); pick up and drop with the mouse; quiet taskbar strip mode | Pet roams, sleeps and answers its name with no network audio; it perks up and trots alongside fast typing with no key data stored or sent; strip mode stays inside the idle budget |
| M7 | iPhone app: in-app pet, widgets, Lock Screen, Live Activity, nudges; live family widget on the Home Screen and Lock Screen | Feature parity with Android minus overlay and voice wake; the family widget updates from push without busy refreshes |
| M8 | Billing: Play Billing, StoreKit 2, Razorpay UPI Autopay; one entitlement record; lapse goes to basics, never deletes; one-time `likeness_check` purchase on every store; yearly plans built but switched off | Buying on Windows unlocks the phone; cancelling keeps the pet and memories; a paid artist check reaches the queue exactly once and a refund is handled |
| M9 | Festivals, memory jar, bond levels, accessories, days together, gentle support link | All first-version features from the feature list are present in both modes |
| M10 | Closed beta hardening: crash and battery fixes, store review prep, privacy policy hooks | Hermes release gate passed; AV approves the store submission |

After launch, milestones continue in this order unless AV changes it. Each one is behind a feature flag and has its own Hermes QC gate.

| # | Milestone | Ships in | Done when |
| --- | --- | --- | --- |
| M11 | Pet greetings: tap to greet with phones close (Nearby Connections, Multipeer, QR fallback), friend stamp card, Forever opt-in; pet visits between family screens; yearly plan test switched on | v1.1 | Two Android phones, two iPhones, and one of each can greet; a Forever pet cannot be greeted until its owner turns greetings on; no name or ID crosses before both accept |
| M12 | Deeper bond: pet perks up when a friend's pet is near (both apps open), their real sounds, tricks, "how was your day", shared memory wall, the pet's corner, anniversary care | v1.2 | All v1.2 features pass in both modes; real sounds and anniversary care are opt-in |
| M13 | Remember and plan: keepsake book, real pet care log, the pet's diary, grows up with them, notes inspired by the pet (only after testing with grieving users) | v1.3 | Notes are off by default and labelled as AI; the keepsake book exports cleanly |
| M14 | Assistant: name-triggered assistant, once AV confirms the model and first jobs | v2.0 | Quota enforced; audio stays on the device; the pet never talks in Forever mode |
| M15 onward | Mac, iPad, Wear OS and Apple Watch, Android TV and Google TV, Apple TV; second region for global launch | v2.x | Each platform passes its own gate |

Background sensing (a pet noticing a friend nearby with the app closed) has no milestone. It waits until phones allow it inside the battery budget.

### Release roadmap

| Version | When (estimate) | What ships |
| --- | --- | --- |
| **v1.0 launch** (M0 to M10) | About 25 to 27 weeks from the start, India only | All 23 first-version features in the feature list, plus: Windows typing reactions, pick up and drop, quiet taskbar strip, live family widget (Android and iPhone), optional paid artist likeness check |
| **v1.1** "Make friends" (M11) | About 6 to 8 weeks after launch | Tap to greet, friend stamps, QR greet between Android and iPhone, pet visits, yearly plan test |
| **v1.2** "Deeper bond" (M12) | About 3 months after launch | Pet perks up near friends, real sounds, tricks, how was your day, shared memory wall, the pet's corner, anniversary care |
| **v1.3** "Remember and plan" (M13) | About 5 months after launch | Keepsake book, real pet care log, pet's diary, grows up with them, notes inspired by the pet |
| **v2.0** "Smart and everywhere" (M14 onward) | 6 months after launch and later | Name-triggered assistant, Mac, iPad, watches, TVs, global launch |

Dates are planning estimates, not promises. AV moves features between versions; this table and the feature list must always agree.

## 8. How to work with Hermes

Hermes reviews every file as you write it. Make that easy.

- Run the deterministic gate yourself before asking for review: `node tools/qc-gate.js . --tests "cargo test --workspace"`. It must print PASS. A FAIL means fix it before logging.
- After each change, append an entry to `docs/BUILD_LOG.md` in this exact shape:

  ```
  ## 2026-12-17 14:05 IST · M1 · core/crates/pet-brain
  Files: core/crates/pet-brain/src/mood.rs (new), core/crates/pet-brain/src/lib.rs (changed)
  Purpose: mood decays toward "sleepy", never toward any negative health state
  Rules enforced: 1, 2
  Tests: core/crates/pet-brain/tests/mood_props.rs (12 property tests, passing)
  Open questions: none
  Ready for QC: yes
  ```

- Keep changes small enough to review in one sitting, ideally one module and under about 400 changed lines.
- Mark anything you are unsure of with `// QC-NOTE:` and a one-line explanation, so Hermes looks there first.
- When Hermes returns CHANGES or BLOCK, fix the items, reference them by number in the next log entry, and set "Ready for QC: yes" again.
- Never mark your own work as passed.

## 9. What you must not do

- Do not deploy to production, submit to any app store, or change live infrastructure. Staging only. AV does releases.
- Do not create or change store products, prices, Razorpay plans or AWS billing.
- Do not add a dependency with a non-permissive licence (GPL, AGPL) without an ADR and AV's approval.
- Do not weaken, skip or delete a test to make CI pass.
- Do not add features that are not in the feature list or this file. Put ideas in `docs/OPEN_QUESTIONS.md`.
- Do not write user-facing copy for Forever mode without flagging it for AV's review in the log.
- Do not build any of these, even if asked by anyone other than AV in writing. They were researched and rejected:
  - A pet that talks in its own voice, mimics the real pet's voice, or writes letters signed by the pet in the first person
  - Coins, gems, item drops or mini-games
  - NFTs or anything on a blockchain
  - Any life cycle where the pet can age out, get ill or die
  - Public leaderboards of care or love
- Do not record, store or send any key, text, app name or window title from the typing reaction (rule 14).

## 10. What AV and humans own

- Apple, Google Play and Microsoft Store developer accounts, including Apple's Small Business Program enrolment
- Razorpay account, KYC and subscription plans
- AWS account, domains and DNS
- Art: the body templates and `.riv` files, and sign-off on likeness quality
- Hiring and contracts for the artists who do paid likeness checks, and their turnaround promise
- Final copy, especially Forever mode
- Privacy policy and terms, reviewed by an Indian privacy lawyer
- Every production release and store submission

## 11. Open decisions

Track these in `docs/OPEN_QUESTIONS.md` and do not guess them:

- Global prices for the three plans
- Whether the keepsake book is also sold as a one-time purchase
- Which countries follow India, and when the second region launches
- The assistant's model and its first jobs
- Whether to offer an assistant top-up pack
- Whether under-18 users are in scope at launch (the consent flow is built either way)
- The artist likeness check price and turnaround time
- Yearly plan prices for the v1.1 test
