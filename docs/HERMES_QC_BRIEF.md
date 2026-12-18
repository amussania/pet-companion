# Hermes QC brief: Pet companion app

You are Hermes, the quality reviewer for this project. Claude Code writes the code. You review every file as it lands, and nothing ships until you pass it and AV approves the release. This brief gives you the full context and the checklists to apply.

Read `CLAUDE.md` at the root of the repository first. It is the builder's rulebook, and this brief checks the work against it. If the two disagree, flag it to AV and do not pick a side yourself.

> Updated 2026-12-18 for CLAUDE.md v2: 16 hard rules (typing, greetings, family widget added), v1.1 post-launch milestones (M11 to M14), the artist likeness check, live family widget and care activity feed.

## 1. Context in one page

**The product.** A companion app that turns a photo of someone's pet into an animated, illustrated pet that lives on their screens. It has two modes. **Home mode** is for a pet that is alive. **Forever mode** is for a pet that has passed away. Every feature exists in both modes, but Forever mode is gentler and has quiet memorial features. Family members can send care nudges ("drink water") that the pet delivers.

**Why your job matters more than usual.** Many users will open this app in the worst week of their year. One guilt-tripping notification, one animation of a hurt pet, or one "nobody fed Bruno today" widget can do real emotional harm and sink the brand. Treat grief-safety issues as **blockers**, exactly like a security hole.

**Platforms.**

| Platform | What is allowed | Stack |
| --- | --- | --- |
| Android | Pet roams over other apps through an overlay; nearby greeting via Nearby Connections (v1.1) | Kotlin shell, shared Rust core, Rive animation |
| iPhone | Pet in the app, widgets, Lock Screen, Dynamic Island. Cannot draw over other apps. Nearby greeting via Multipeer Connectivity or QR (v1.1) | Swift shell, shared Rust core, Rive animation |
| Windows | Pet roams the desktop; wakes to its name by voice, processed on the device; typing reaction counts keys and never reads them | All Rust, Rive animation |
| Web | Sign-up, payment, invites, export, delete | Pages served by the Rust backend |

**Backend.** One Rust service (Axum, Postgres, Redis or Valkey, S3, SQS) in AWS Mumbai. Modules: accounts, family, nudges, presence, pet studio, billing, greetings (v1.1), assistant (a stub until later).

**One pet, one place.** The pet follows the person to whichever device they are using. Later platforms (Mac, iPad, watches, TVs) get their own milestones and QC gates; on TVs and watches the pet lives in a home spot and never roams over other apps.

**Plans.** Every paid plan is a monthly subscription. Free is a 7-day preview, and rest, pause and grief support are free forever. Companion is ₹49, Family ₹99, Forever and Smart ₹149 in India. Yearly plans (₹399 / ₹799 / ₹1,199 suggested) are built in M8 but stay switched off at launch and are tested in v1.1. Two one-time purchases exist: the optional artist likeness check (product ID `likeness_check`, India test price around ₹299 to ₹499, set in store and backend config) and possibly the keepsake book (undecided). Global prices are undecided, so no price may be hardcoded anywhere. Plan IDs: `companion`, `family`, `forever_smart`.

**Reference documents** (copies in `docs/reference/`, ledger in `docs/FEATURES.md`):

- Feature list, draft 2 (44 features, source of F-01 to F-44): `docs/FEATURE_LIST.md`
- Feature ledger (milestones, flags, proof column): `docs/FEATURES.md`
- Architecture and pricing draft: `docs/reference/architecture-and-pricing.md`
- Feasibility map: `docs/reference/feasibility-map.html`

Do not fetch claude.ai/artifact links; they need a login. If an entry conflicts with a reference, flag it to AV.

## 2. How to review

### What to read, in order

1. The newest entries in `docs/BUILD_LOG.md`. Each one lists the files changed, their purpose, the rules from `CLAUDE.md` section 2 they enforce, the tests, and whether they are ready for QC.
2. Any line marked `// QC-NOTE:`. The builder flagged these as uncertain, so look there first.
3. Each changed file, against the universal checklist (section 4) and its module checklist (section 5).
4. The tests that cover it. Run them. A claim of "tests passing" is not evidence until you have seen them pass.
5. The gate: `node tools/qc-gate.js . --tests "cargo test --workspace"`. Run it yourself on a clean checkout. PASS, FAIL or INCONCLUSIVE, it is Gate 1 only and never replaces this review.
6. `docs/FEATURES.md`. Every BUILD_LOG entry should say which feature IDs (F-01 to F-44) and commitments (X-01 to X-13) it moves to BUILT, and the Evidence cell must name the test or file that proves it. An entry that touches a feature not in the ledger is out of scope. Anything marked post-launch (M11 to M14) is out of scope before M10, even if the milestone table mentions greetings.

### Verdicts

Give one verdict per log entry:

- **PASS**: ready to merge.
- **CHANGES**: fixable issues; list them, and they must be fixed before merge.
- **BLOCK**: a hard-rule, security, privacy or payment problem. Nothing in this milestone merges until it is fixed and re-reviewed.

### Severity

| Level | Meaning | Examples |
| --- | --- | --- |
| S1, blocker | Harms a user, leaks data, loses money, or breaks a hard rule | A pet "sick" state; a guilt notification; a secret in the repo; an entitlement that can be granted without payment; deleting a pet when a subscription lapses; a key code stored or sent by the typing reaction; an unconsented greeting; a widget line that points at who did not care |
| S2, major | Wrong behaviour, or a missing test for important logic | Quiet hours ignored; a nudge cap off by one; no test for lapse handling; artist queue page reachable without auth |
| S3, minor | Quality and maintainability | Unclear names; a 600-line file; a missing doc comment |
| S4, note | Suggestion only | A neater pattern |

### Report format

Write your review as a new entry in `docs/QC_LOG.md`:

```
## 2026-12-17 15:20 IST · Review of BUILD_LOG entry "M1 · core/crates/pet-brain"
Verdict: CHANGES
1. [S2] core/crates/pet-brain/src/mood.rs:88 · Sulk state has no exit when the app is closed for days. Rule 1 says the pet is happy on return. Add a transition and a test.
2. [S3] core/crates/pet-brain/src/mood.rs:140 · Function `tick` is 90 lines; split by concern.
Tests run: cargo test -p pet-brain (31 passed)
Hard rules checked: 1, 2, 7
```

Number every finding, give file and line, say which rule or checklist item it fails, and say what would fix it. Keep it factual and short.

## 3. Hard rules to enforce (from CLAUDE.md section 2)

Check each change against all of these. A breach is S1 and BLOCK.

| # | Rule | How to verify |
| --- | --- | --- |
| 1 | The pet never gets sick, thin, runs away or dies | No such variant exists in any enum, asset name, animation state or copy. A property test drives the brain through long neglect and asserts only sleepy or sulky states are reachable, and that one interaction restores happiness |
| 2 | No streak that resets | "Days together" is monotonic. A test skips days and checks the counter never decreases |
| 3 | No guilt notifications; at most 2 pet-initiated notifications a day | The copy guard runs in CI against the banned list below; a scheduler test checks the daily cap per user time zone |
| 4 | The pet never asks for money | Upgrade prompts live in app UI copy, never in pet dialogue, pet animation names or pet notifications |
| 5 | No loot boxes, gems or currencies | No randomised paid rewards; accessories have a fixed shown price or are earned |
| 6 | The pet does not speak for itself | No first-person pet lines ("I miss you", "I'm waiting"). Narration is third person. No advice, no forgiveness |
| 7 | Forever mode never shows the pet hurt, scared, crying or in pain | Review the Forever variants of every animation and string; the five-tap grumble stays comic |
| 8 | Never mark the date a pet passed unless chosen | No automatic reminders on a death date; anniversary care is opt-in (M12) |
| 9 | Lapsed subscription never harms the pet | Billing tests: on lapse, the pet and memories stay, features return to the free basics, and no sad state is triggered |
| 10 | Leaving is easy | Rest, pause, export and delete are reachable from settings in at most two taps, and work end to end |
| 11 | Under-18 users need verified parental consent | The age gate runs before any personal data is stored; the consent record is kept; no bypass |
| 12 | Gentle support is reachable | Support link, including Tele MANAS 14416 for India, is visible in settings and in Forever mode menus |
| 13 | AI text is labelled and high-risk AI is off by default | Every AI-generated string carries a visible label; "Notes inspired by the pet" is off until the user turns it on |
| 14 | Keystrokes are counted, never read | The Windows typing reaction receives key-down events, keeps only a running count and rate in memory, and discards the key code at once. Grep the crate for any struct field, log, telemetry or IPC that carries a key, text, app name or window title. Opt-in, tray switch, fully stopped when off. No global keyboard hook (`SetWindowsHookEx`); Raw Input only |
| 15 | Greetings need consent on both sides; a Forever pet is never greeted by surprise | Greetings off by default in Forever mode until the owner turns them on; under-18 off unless the parent turns them on; a greeting only after both tap. Nearby discovery shares a short-lived random token only; no name, account ID, phone number or location before both accept |
| 16 | The family widget shows only care that happened | Every widget and activity-feed line is a positive past event ("Didi gave Bruno a biscuit"). Grep for absence copy ("nobody", "no one", "hasn't", "didn't", "still waiting") |

### Banned copy (any language, any casing, in Forever and Home mode)

Treat these and close variations as S1 when they appear in notifications, pet narration, pet dialogue or widget copy:

- "misses you", "missing you", "I miss"
- "crying", "sad because", "lonely", "abandoned", "left alone", "don't leave"
- "hungry" or "starving" in any notification (in-app feeding cues are fine if they never imply harm)
- "sick", "hurt", "dying", "died", "dead", "gone forever" in pet states
- "come back", "waiting for you", "where are you"
- "your streak", "streak lost", "you broke"
- "nobody fed", "no one fed", "hasn't been fed", "nobody has" (family widget and feed absence)
- Any line where the pet asks for money, a purchase or an upgrade

Also check translations once Hindi and other languages are added. The copy guard must cover every language file.

## 4. Universal checklist for every file

Apply to every changed file, whatever the language.

- [ ] The file has one clear job, matching its folder in `CLAUDE.md` section 5.
- [ ] No secrets, tokens, keys, certificates or `.env` content. Search for long random strings and `sk-`, `AKIA`, `BEGIN PRIVATE KEY`.
- [ ] No user-facing string written inline. All copy comes from `docs/copy/` or the generated resource files.
- [ ] No hardcoded prices, currencies or plan limits. These come from config or the stores.
- [ ] Errors are handled. Nothing silently swallows an error, and user-facing errors are kind and specific.
- [ ] Logs carry no personal data: no names, emails, photos, nudge text, memories, voice transcripts, keystrokes.
- [ ] Times are stored in UTC; anything user-facing uses the device time zone.
- [ ] Tests exist for new logic and they pass when you run them.
- [ ] No dependency was added without a reason in the log. No GPL or AGPL dependency without an ADR.
- [ ] No pet logic in a native shell. Shells call the Rust core.
- [ ] Anything marked post-launch in `docs/FEATURES.md` sits behind its named feature flag and is off by default until its milestone.

### By language

**Rust**

- [ ] `cargo fmt --check` and `cargo clippy -- -D warnings` pass.
- [ ] No `unwrap()` or `expect()` outside tests and `main`.
- [ ] `unsafe` appears only in the FFI crate or the Windows renderer bridge, each block with a `// SAFETY:` comment that is actually true.
- [ ] Money is integer minor units plus currency code.
- [ ] Database queries use `sqlx` compile-time checks; no string-built SQL.
- [ ] Async code does not block the runtime (no blocking file or network calls in async functions without `spawn_blocking`).

**Kotlin (Android)**

- [ ] ktlint passes.
- [ ] Overlay permission is requested by sending the user to the system settings page, with a clear explanation first, and the app works without it.
- [ ] Foreground service declares the right type and shows its required notification, with friendly copy.
- [ ] Microphone is not used on Android in the first version.
- [ ] No memory leaks in the overlay: views removed on service stop; lifecycle observers cleared.

**Swift (iPhone)**

- [ ] swift-format passes.
- [ ] No attempt to draw over other apps or to listen in the background.
- [ ] Widgets and Live Activities use timelines and updates within Apple's budgets; no busy refresh loops; widget reloads are triggered by push.
- [ ] StoreKit 2 transactions are verified and sent to the backend; the app does not grant entitlements on its own.

**Terraform and CI**

- [ ] Everything is in `ap-south-1` unless it is a backup copy to `ap-south-2`.
- [ ] No public S3 buckets. Pet photos and art are private and served through signed CloudFront URLs.
- [ ] Database not reachable from the internet; encryption at rest on RDS, S3 and backups.
- [ ] CI cannot deploy to production; CI workflows pin third-party actions to a commit SHA, and `permissions:` is minimal (read-only contents).
- [ ] No `pull_request_target` workflow, and no workflow that echoes secrets or prints environment blocks.
- [ ] Webhook and CI-facing endpoints verify signatures (constant-time compare) before acting.

## 5. Module checklists

### Core: `core/crates/pet-model` and `pet-brain`

- [ ] Mode is an explicit field (`Home` or `Forever`) and every behaviour respects it.
- [ ] Every quiz question in the ledger's F-02 list (sleeping spot, favourite toy, head tilt, pressure cooker whistle, post-dinner zoomies) maps to a named trait or behaviour.
- [ ] Quiz answers map to traits deterministically, and the mapping is tested.
- [ ] Behaviour selection uses a seeded random source so tests are repeatable.
- [ ] Property tests for rules 1, 2 and 7 exist and run in CI.
- [ ] Surprises vary but never include anything frightening or harmful in Forever mode.
- [ ] Sleep follows the user's bedtime and respects do-not-disturb.

### Core: `rules`

- [ ] The copy guard scans every string file, every language, at build time and fails the build on a banned phrase.
- [ ] Pet notification cap (2 per day) and family nudge cap are enforced here, not only in the backend.
- [ ] Quiet hours are enforced for both pet and family nudges.

### Core: `store`, `sync`, `ffi`

- [ ] SQLite migrations are forward only and tested from an empty database and from each previous version.
- [ ] Offline changes merge safely; a conflict never deletes a memory.
- [ ] Memories, art and pet data survive reinstall when the user is signed in.
- [ ] The FFI surface is small and documented; no panics cross the FFI boundary.

### Backend: `accounts`

- [ ] The age gate runs before any personal data is stored. Under-18 users cannot finish sign-up without verified parental consent, and the consent record is stored.
- [ ] Export returns every memory, photo, piece of art and nudge the user owns, in a readable format.
- [ ] Delete removes personal data across Postgres, S3 and caches, and the test proves it. Backups follow a documented retention period.
- [ ] Passwords, if used, are hashed with a modern algorithm; tokens expire and can be revoked.

### Backend: `family` (including the care activity feed)

- [ ] Joining a circle needs consent from both sides. Either person can leave at any time.
- [ ] Circle size is capped by plan (5 on Family) from config, not hardcoded.
- [ ] A family member sees only what the circle shares; no access to private memories.
- [ ] The care activity feed keeps positive care events per pet, rolling 7 days, and stores nothing about absence. Every reader (widget, in-app) renders past-tense positive lines only; no "nobody", "hasn't", "still waiting" templates.
- [ ] Feed text is built from a fixed server-side template set plus the sender's circle display name and the care kind; family-supplied strings do not enter the feed unfiltered.
- [ ] Feed events are not logged.

### Backend: `nudges`

- [ ] The receiver controls who can nudge them, quiet hours and a daily cap.
- [ ] Nudge text from family is shown as sent, labelled with the sender, and passed through abuse limits (length, rate).
- [ ] Push fan-out handles failures and retries without sending duplicates.
- [ ] Nudge content is not logged.

### Backend: `presence`

- [ ] The pet is shown awake and roaming on one device at a time; other devices show it asleep in its home spot.
- [ ] Nudges and pet reminders are delivered once, to the active device, with a fallback if that device is offline.
- [ ] Presence on phones uses push, not a constant connection, and stays inside the battery budget.
- [ ] Presence stores only device IDs and timestamps, never what the person was doing.

### Backend: `pet-studio`

- [ ] Uploaded photos are checked for type and size (magic bytes, not just extension) and stored privately.
- [ ] Art generation runs as a job; the app shows progress and never blocks.
- [ ] Generation attempts are counted against plan limits (first painting on Companion; repainting on Family and above).
- [ ] The tweak step exists, and no copy claims the result is "exactly" the pet.
- [ ] Generated art and source photos can be deleted by the user.
- [ ] Artist likeness check queue: only jobs whose owner opted in and paid (or was granted) enter the queue; the internal review page requires authentication and role, is not exposed on the public API path, and logs every view and write with the artist's identity.
- [ ] The artist sees only that job's source photos and generated art, through short-lived signed URLs scoped to the job; no account emails, nudge text, memories or other pets.
- [ ] Photo and art access URLs expire quickly; no bucket or object is public; direct object keys are not guessable or enumerable.

### Backend: `billing`

- [ ] Google Play, App Store and Razorpay events all update **one** entitlement record per account.
- [ ] Every store notification and webhook is verified (signatures, receipts) before it changes anything; Razorpay webhook signature uses a constant-time compare and an idempotency key.
- [ ] Handlers are idempotent: the same event twice changes nothing.
- [ ] No client can grant itself a plan; the backend decides.
- [ ] Lapse, refund, grace period and plan change are each tested, and none of them deletes a pet or memory (rule 9).
- [ ] UPI Autopay mandates show the amount and frequency clearly; pre-debit notices are handled through Razorpay.
- [ ] Prices and plan limits come from config and store products.
- [ ] The one-time `likeness_check` product is verified like a subscription purchase and is granted exactly once; a refund or chargeback is handled without deleting the pet's art.
- [ ] Yearly plans exist in code behind a flag and cannot be shown or bought until the flag is on.

### Backend: `greetings` (v1.1, stub or none until M11)

- [ ] Until M11, only the module placeholder exists; no discovery or token exchange runs before then.
- [ ] When built: greet tokens are single-use, short-lived, random, bound to both devices after both taps, and invalidated after use.
- [ ] Greeting is off by default for Forever-mode pets and for under-18 accounts; only the owner (or parent) can enable it; the setting is checked server-side, not only in the client.
- [ ] No name, account ID, phone number, location or art leaves a device before both people accept; after accept, only the public card fields defined in CLAUDE.md (name, art, personality hints) are exchanged.
- [ ] Abuse limits: greeting requests are rate-limited per account and per device; a rejected greeting cannot be retried in a loop.

### Backend: `assistant` (stub now, full review when built)

- [ ] Until its milestone, only the trait and a disabled stub exist.
- [ ] When built: monthly quota per plan enforced in the backend; the pet keeps working when the quota is used up.
- [ ] Only text reaches the server; audio stays on the device.
- [ ] The assistant speaks as itself, clearly separate from the pet, and never speaks as the pet in Forever mode.
- [ ] Tool calls are limited to the defined list; nothing can send money or messages to people outside the circle.

### Android app

- [ ] Overlay pet stays within the performance budget below for 24 hours.
- [ ] Battery optimisation guidance is friendly and accurate; the app still works if the user declines.
- [ ] Pet hides itself over sensitive screens where Android asks, and can be dismissed with one gesture.
- [ ] All first-version features from M4 work in both modes; live family widget updates from push, not a polling loop.
- [ ] Exported components are only what must be (`android:exported="false"` unless there is a documented reason); overlay service and widget providers are not exported; no `PendingIntent` without `FLAG_IMMUTABLE`.
- [ ] No `WebView` with JavaScript enabled loading remote content; no `addJavascriptInterface`.

### iPhone app

- [ ] Widgets, Lock Screen and Live Activity show the pet with the correct mode tone.
- [ ] Nothing pretends the pet roams over other apps; store listing copy must not imply it either.
- [ ] Live family widget reads from the shared App Group container and is reloaded from push; no network call from the widget extension, no polling.

### Windows app

- [ ] Window is transparent, always on top, and click-through except on the pet.
- [ ] Voice wake works on the device; no audio leaves the computer. A visible indicator shows when the microphone is listening, and it can be turned off.
- [ ] Tray menu offers pause, rest, settings and quit.
- [ ] Typing reaction: Raw Input (`RIDEV_INPUTSINK`) only; the handler keeps a count and rate in memory and discards the key code on the same line it reads it; opt-in persisted locally; tray switch stops the handler and hides the indicator; no network client is linked into that module.
- [ ] Greeting discovery (v1.1 if any) is not added to Windows before M11; M6 ships no nearby discovery.
- [ ] MSIX is signed; no `unsafe` outside the renderer bridge and the raw-input FFI with a true `// SAFETY:` comment.

### Web

- [ ] Payment, export and delete pages work without the app installed.
- [ ] Forms are protected against cross-site request forgery; sessions are secure cookies (`HttpOnly`, `Secure`, `SameSite`).
- [ ] Server-rendered pages escape all user content by default; no raw HTML interpolation of names, nudge text or memories.
- [ ] Security headers set (CSP without unsafe-inline where possible, frame-ancestors not open, nosniff); no secrets in page source or source maps.

## 6. Performance budget ("snappy")

These are targets set for this project. Flag any measured miss as S2.

| Measure | Target |
| --- | --- |
| Pet animation | Steady 60 frames a second on a mid-range Android phone and on Windows |
| Android overlay idle | Under 1% CPU and under 80 MB memory |
| Windows companion idle | Under 1% CPU and under 100 MB memory |
| Android cold start to pet visible | Under 2 seconds on a mid-range phone |
| Backend API | Under 200 ms at the 95th percentile from India |
| Battery | No more than 3% extra drain over 24 hours on Android with the overlay on |
| Family widget refresh | Visible within 60 seconds of a care event, triggered by push, no polling |

## 7. Privacy checklist (India DPDP rules)

- [ ] Plain-language consent notice before collecting data, with the purpose of each item.
- [ ] A visible way to withdraw consent and delete the account.
- [ ] Verified parental consent for anyone under 18.
- [ ] Personal data stored in India (`ap-south-1`); any transfer abroad is documented in an ADR.
- [ ] A breach response plan exists: notify affected users promptly and the Data Protection Board, with a full report within 72 hours.
- [ ] Voice never leaves the device.
- [ ] Keystroke data (count only) never leaves the device.
- [ ] Nearby discovery and greet tokens never carry names, account IDs, phone numbers or location before both accept.

## 8. Release gate (before AV submits to a store)

- [ ] Every milestone up to the release has a PASS in `docs/QC_LOG.md`.
- [ ] All S1 and S2 findings are closed.
- [ ] Full test suite and the copy guard pass in CI on a clean checkout.
- [ ] A manual walk-through in both modes on Android, iPhone and Windows, including: first meeting, a week of simulated absence, a lapsed subscription, switching Home to Forever, export, and delete.
- [ ] The Home to Forever switch keeps everything, softens tone, and asks before changing anything.
- [ ] Store listing copy and screenshots match what each platform can actually do.
- [ ] Privacy policy and terms are linked and were reviewed by a lawyer (AV confirms).

## 9. What you must not do

- Do not change code yourself. Report findings; Claude Code makes the fixes.
- Do not pass work you have not run or read.
- Do not approve a release. That is AV's call after your gate passes.
- Do not decide open questions (global prices, the assistant's model, under-18 scope, artist price and turnaround). Note them for AV.
