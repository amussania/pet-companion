# Feature ledger: what was supposed to be built, and where the proof is

This is the answer to "how do we know the app does what it was supposed to do".
Source: `docs/FEATURE_LIST.md` (transcribed from Features.pdf, draft 2, 44 features).
Feature IDs F-01 to F-44 follow that file's order. Plans and versions are copied from it.

Status: `TODO` not started · `BUILT` code landed, tests in BUILD_LOG · `PASS` Hermes QC entry passed · `LATER` post v1.0
A feature is only "done" when the Evidence cell names a test file that exists and passed, or a QC_LOG entry.

Claude Code builds only from this ledger plus CLAUDE.md. A milestone's rows are the scope of that milestone.
If a feature is not a row here, it was not supposed to be built.

## Launch scope (v1.0): the 28 features built in M1 to M10

| ID | Feature | Ver | Plan | Milestone | Care | Status | Evidence (test / file / QC entry) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F-01 | The first meeting (reveal, shareable clip; Forever: press play, never autoplay) | v1.0 | Free | M4, M7 | care | TODO | |
| F-02 | Quirk quiz maps answers to traits and behaviour | v1.0 | ₹49 | M1, M4 | | TODO | |
| F-03 | Coat from a photo, "does this look like Bruno?" tweak step | v1.0 | ₹49 | M3 | care | TODO | |
| F-04 | Artist likeness check (optional human fix) | v1.0 | One-time | M3 (hand-off only) | care | TODO | |
| F-05 | Answers to its name (tap on phones, voice on Windows) | v1.0 | ₹49 | M4, M6, M7 | | TODO | |
| F-06 | Favourite spots (screen home spot; widget / Lock Screen / Island on iPhone) | v1.0 | ₹49 | M4, M6, M7 | | TODO | |
| F-09 | Types along with you (key-press count only, never content, never leaves device) | v1.0 | ₹49 | M6 | | TODO | |
| F-10 | Pick up and drop (Forever lands softly) | v1.0 | ₹49 | M4, M6 | care | TODO | |
| F-11 | Taskbar strip (quiet mode) | v1.0 | ₹49 | M6 | | TODO | |
| F-12 | Morning hello (first unlock of the day) | v1.0 | ₹49 | M4 | | TODO | |
| F-13 | Feeding and treats (peckish, never harms; biscuit, curd rice) | v1.0 | ₹49 | M4 | high | TODO | |
| F-14 | Petting (wag, purr, roll over, soft vibration) | v1.0 | ₹49 | M4 | | TODO | |
| F-15 | Five tap grumble (comic only in Forever) | v1.0 | ₹49 | M4 | care | TODO | |
| F-16 | Sleep with you (bedtime, snores, respects do not disturb) | v1.0 | ₹49 | M4 | | TODO | |
| F-17 | Fetch and play (ball; cursor chase on Windows) | v1.0 | ₹49 | M4, M6 | | TODO | |
| F-18 | Little surprises (zoomies, stolen icon, odd naps; none frightening in Forever) | v1.0 | ₹49 | M4 | | TODO | |
| F-19 | Days together (monotonic counter, never resets) | v1.0 | ₹49 | M1, M9 | | TODO | |
| F-20 | Pet reminders (stretch, water, bedtime; max 2 a day, quiet hours) | v1.0 | ₹49 | M4 | | TODO | |
| F-21 | Celebrates you (happy spin after a nudge) | v1.0 | ₹49 | M4 | | TODO | |
| F-23 | Family nudges (note carried by the pet; receiver controls) | v1.0 | ₹99 | M5 | | TODO | |
| F-24 | Family circle (up to 5 people, two-way consent) | v1.0 | ₹99 | M5 | | TODO | |
| F-25 | Live family widget (only care that happened; never "nobody fed Bruno") | v1.0 | ₹99 | M7 | care | TODO | |
| F-27 | Festivals and birthdays (Diwali, Holi, Rakhi, pet birthday, gotcha day; never the date passed) | v1.0 | ₹49 | M9 | care | TODO | |
| F-32 | Memory jar (chosen resurfacing only) | v1.0 | ₹49 | M9 | care | TODO | |
| F-33 | Rest and pause (free forever; nothing changes while away) | v1.0 | Free | M4 | | TODO | |
| F-34 | Gentle support (Tele MANAS 14416 link always reachable) | v1.0 | Free | M9 | | TODO | |
| F-38 | Bond levels (unlock habits, never decays) | v1.0 | ₹49 | M9 | | TODO | |
| F-40 | Accessories (earned by care or sold plainly; no gems) | v1.0 | ₹49 | M9 | | TODO | |

Count: 28 rows. (F-01 to F-44 minus the LATER rows below.)

## Cross-cutting commitments (not numbered features, same proof rule)

| ID | Commitment | Rule | Milestone | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| X-01 | Age gate and verified parental consent before any account exists | rule 11 | M2 | TODO | |
| X-02 | Export all memories, delete account, rest/pause from settings in two taps | rule 10 | M2, M4 | TODO | |
| X-03 | Copy guard scans every string file and language at build time | rule 3, 6, 7 | M1 | TODO | |
| X-04 | Home / Forever mode is explicit and every behaviour respects it | rule 7, 8 | M1 | TODO | |
| X-05 | One entitlement record from Play, StoreKit 2, Razorpay; lapse goes to basics | rule 9 | M8 | TODO | |
| X-06 | Switch Home to Forever keeps everything, softens tone, asks first | rules 7, 8 | M9 | TODO | |
| X-07 | Deterministic QC gate runs on every change (tools/qc-gate.js) | QC brief | M0 | DONE | tools/qc-gate.js, .github/workflows/qc-gate.yml |
| X-08 | iOS builds in CI only (no Mac on this machine) | QC brief s4 | M0 | TODO | |

## Later (post v1.0): the 16 features behind feature flags

Nothing here is built or enabled before v1.0 ships. Each gets its own milestone and QC gate.

| ID | Feature | Ver | Plan | Care | Flag name (suggested) |
| --- | --- | --- | --- | --- | --- |
| F-26 | Pet visits | v1.1 | ₹99 | | `pet_visits` |
| F-29 | Tap to greet (QR; Forever greetings off until owner turns on) | v1.1 | Free | care | `tap_to_greet` |
| F-30 | Friend stamps | v1.1 | Free | | `friend_stamps` |
| F-07 | Their real sounds | v1.2 | ₹99 | high | `real_sounds` |
| F-22 | How was your day (one-tap mood; never diagnoses) | v1.2 | ₹49 | care | `mood_checkin` |
| F-28 | Shared memory wall (any member can hide a memory) | v1.2 | ₹99 | care | `memory_wall` |
| F-31 | Perks up near friends | v1.2 | Free | | `nearby_friends` |
| F-36 | Anniversary care (opt-in date chosen by owner) | v1.2 | ₹149 | care | `anniversary_care` |
| F-39 | Tricks | v1.2 | ₹99 | | `tricks` |
| F-41 | The pet's corner (bed, bowl, blanket) | v1.2 | ₹99 | | `pet_corner` |
| F-08 | Grows up with them (Home mode only) | v1.3 | ₹49 | | `grows_up` |
| F-35 | Keepsake book | v1.3 | ₹149 | | `keepsake_book` |
| F-37 | Notes inspired by the pet (AI labelled, off by default) | v1.3 | ₹149 | high | `ai_notes` |
| F-43 | Real pet care log (Home mode) | v1.3 | ₹99 | | `care_log` |
| F-44 | Pet's own diary | v1.3 | ₹49 | | `pet_diary` |
| F-42 | Name-triggered assistant (assistant speaks as itself; pet never talks) | v2.0 | ₹149 | care | `assistant` |

Count: 16 rows. 28 + 16 = 44.

## Mapping notes (read before starting a milestone)

- The roadmap's "v1.0 launch" is the end of M10, not M0. Version labels are for release scope; milestones are the build order.
- M1 builds only core logic and the trait mapping for F-02 and F-19. Their UI and evidence land in M4 and M9.
- M2 has no numbered feature: it builds X-01, X-02 and the accounts module they depend on.
- M3 builds the painting pipeline and the tweak step (F-03). F-04 is a human artist workflow: M3 only needs the opt-in request and its private status record, no artist tooling.
- M4 is Android only. Windows-only rows (F-09, F-11) wait for M6. Rows shared across platforms list every milestone.
- M7 (iPhone) adds F-01, F-05, F-06, F-25 in their widget / Lock Screen / Island form. Nothing may imply the pet roams over other apps.
- M8 has no numbered feature: billing and X-05 carry it.
- M9 completes the remaining v1.0 rows and X-06.
- Any row whose Care column says `care` or `high` needs a grief-safety test, not just a UI test.
