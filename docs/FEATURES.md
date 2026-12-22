# Feature ledger: what was supposed to be built, and where the proof is

This is the answer to "how do we know the app does what it was supposed to do".
Source: `docs/FEATURE_LIST.md` (transcribed from Features.pdf, draft 2, 44 features), reconciled against `CLAUDE.md` (the v2 rulebook).
Feature IDs F-01 to F-44 follow the feature list's order. Plans and versions are copied from it.

Status: `TODO` not started · `BUILT` code landed, tests in BUILD_LOG · `PASS` Hermes QC entry passed · `DONE` (commitments only)
A feature is only "done" when the Evidence cell names a test file that exists and passed, or a QC_LOG entry.

Claude Code builds only from this ledger plus CLAUDE.md. A milestone's rows are the scope of that milestone.
If a feature is not a row here, it was not supposed to be built.

## Launch scope (v1.0): the 28 features built in M1 to M10

| ID | Feature | Ver | Plan | Milestone | Care | Status | Evidence (test / file / QC entry) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| F-01 | The first meeting (reveal, shareable clip; Forever: press play, never autoplay) | v1.0 | Free | M4, M7 | care | BUILT (M4 part) | M4 part, without the shareable clip (docs/OPEN_QUESTIONS.md 2026-12-22): core/crates/pet-brain/src/meeting.rs; apps/android/app/src/main/java/app/petcompanion/ui/MeetingScreen.kt. Grief safety: core/crates/pet-brain/tests/m4_behaviours.rs f01_home_plays_the_first_meeting_and_forever_waits_for_the_person; core/crates/ffi/tests/companion.rs f01_the_first_meeting_waits_in_forever_mode_and_is_played_once; apps/android/app/src/test/java/app/petcompanion/flow/FlowTest.kt theFirstMeetingWaitsForPlayUnlessTheCoreSaysOtherwise (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-02 | Quirk quiz maps answers to traits and behaviour | v1.0 | ₹49 | M1, M4 | | PASS (M1 part), BUILT (M4 part) | M1 model and mapping: core/crates/pet-model/src/quiz.rs, core/crates/pet-brain/src/quiz.rs; core/crates/pet-brain/tests/quiz_mapping.rs. M4 quiz screens: apps/android/app/src/main/java/app/petcompanion/ui/NewPetScreens.kt; core/crates/ffi/tests/companion.rs f02_the_quiz_offers_every_question_and_every_answer_is_accepted; core/crates/ffi/tests/copy_keys.rs; apps/android/app/src/test/java/app/petcompanion/flow/FlowTest.kt skippedQuizQuestionsAreLeftOut (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build. M1 part passed: docs/QC_LOG.md 2026-12-21 14:10 IST; CI run 50762409268 green (windows, android, ios) |
| F-03 | Coat from a photo, "does this look like Bruno?" tweak step | v1.0 | ₹49 | M3 | care | PASS | M3 backend: backend/crates/pet-studio/src/{photos,jobs,answer,worker,templates,tweaks,images}.rs, gemini/{key,wire,client}.rs (Nano Banana 3, 1K, key from GEMINI_API_KEY only), backend/crates/db/migrations/0002_pet_studio.sql, backend/crates/api/src/routes/studio.rs; backend/crates/api/tests/f03_coat_and_tweak.rs (22: upload validation by magic bytes and size, private photos behind signed links, job lifecycle on the fake queue and worker, template choice, failure and retry, tweak step adjustments always free, tweak repaint is a new job, limits from config and a usage ledger that deletion cannot reset, deletion mid-painting, every owner route needs a session and touches only the owner's things, export, grief-safe copy); backend/crates/api/tests/m3_gemini_key_hygiene.rs (4); pet-studio unit tests (21); backend/crates/api/tests/data_coverage.rs (studio tables exported and deleted). Generator faked in every test; never run against the live API. Screens are M4/M7 |
| F-04 | Artist likeness check: opt-in paid job, artist queue, internal review page | v1.0 | One-time | M3, M8 | care | PASS (M3 part) | M3 backend: backend/crates/pet-studio/src/{likeness,artist}.rs, backend/crates/api/src/routes/artist.rs (/internal/studio, artist role, off /v1; public ALB answers 404 for /internal/*: infra/alb.tf); backend/crates/api/tests/f04_likeness_check.rs (9: only an unlocked finished painting enters the queue, once; production unlock fails closed; review routes refuse no session (401) and non-artists (403), artists allowed; oldest first and parallel claims never collide; an artist sees only the claimed job's photo and paintings; every view and change audited with who, which job and when, refused attempts too; fix checked from its bytes; artist or owner account deletion). Payment (likeness_check purchase) is M8; no artists or prices seeded; no turnaround in copy |
| F-05 | Answers to its name (tap on phones, voice on Windows) | v1.0 | ₹49 | M4, M6, M7 | | BUILT (M4 part) | M4 part (tap, and a Call button; voice is M6): core/crates/pet-brain/tests/m4_behaviours.rs f05_a_tap_is_answered_like_its_name; core/crates/ffi/tests/companion.rs f05_calling_its_name_brings_the_pet_over. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-06 | Favourite spots (screen home spot; widget / Lock Screen / Island on iPhone) | v1.0 | ₹49 | M4, M6, M7 | | BUILT (M4 part) | M4 part (home spot on the Android screen): core/crates/pet-brain/src/spots.rs; core/crates/pet-brain/tests/m4_behaviours.rs f06_every_sleeping_spot_has_its_own_home_on_screen; core/crates/ffi/tests/companion.rs f06_and_f10_the_pet_lives_where_it_was_dropped; apps/android/app/src/test/java/app/petcompanion/stage/StageTest.kt (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-09 | Types along with you (key-press count only, never content, never leaves device) | v1.0 | ₹49 | M6 | | TODO | |
| F-10 | Pick up and drop (Forever lands softly) | v1.0 | ₹49 | M4, M6 | care | BUILT (M4 part) | M4 part (Android): Grief safety: core/crates/pet-brain/tests/m4_behaviours.rs f10_home_shakes_itself_off_and_forever_lands_softly; core/crates/ffi/tests/companion.rs f06_and_f10_the_pet_lives_where_it_was_dropped; apps/android/app/src/test/java/app/petcompanion/stage/StageTest.kt and TouchClassifierTest.kt (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-11 | Taskbar strip (quiet mode) | v1.0 | ₹49 | M6 | | TODO | |
| F-12 | Morning hello (first unlock of the day) | v1.0 | ₹49 | M4 | | BUILT | core/crates/pet-brain/tests/m4_behaviours.rs f12_only_the_first_unlock_of_the_morning_is_the_hello and f12_a_bedtime_after_midnight_keeps_the_hello_for_the_morning; core/crates/ffi/tests/companion.rs f12_one_morning_hello_a_day_even_when_android_restarts_the_app. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-13 | Feeding and treats (peckish, never harms; biscuit, curd rice) | v1.0 | ₹49 | M4 | high | BUILT | Grief safety: core/crates/pet-brain/tests/m4_rules_props.rs any_time_without_food_ends_happily_with_one_treat and every_reachable_state_is_gentle; core/crates/ffi/tests/companion.rs f13_feeding_is_off_in_forever_mode_until_the_person_turns_it_on (high grief risk: opt-in) and f13_a_week_away_and_a_restart_end_in_one_happy_treat; core/crates/pet-brain/tests/m4_behaviours.rs f13_a_peckish_pet_sits_by_its_bowl_and_eats_happily. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-14 | Petting (wag, purr, roll over, soft vibration) | v1.0 | ₹49 | M4 | | BUILT | core/crates/pet-brain/tests/m4_behaviours.rs f14_petting_wags_purrs_or_rolls_over; core/crates/ffi/tests/companion.rs f14_touch_is_answered_with_touch_unless_switched_off_or_on_do_not_disturb. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-15 | Five tap grumble (comic only in Forever) | v1.0 | ₹49 | M4 | care | BUILT | Grief safety: core/crates/pet-brain/tests/m4_behaviours.rs f15_the_grumble_is_comic_and_one_treat_or_pet_wins_it_back; core/crates/pet-brain/tests/rule7_forever_props.rs. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-16 | Sleep with you (bedtime, snores, respects do not disturb) | v1.0 | ₹49 | M4 | | BUILT | core/crates/pet-brain/tests/m4_behaviours.rs f16_the_pet_sleeps_from_bedtime_to_wake_time, f16_it_yawns_as_bedtime_comes_near, f16_do_not_disturb_keeps_an_idle_pet_still; core/crates/ffi/tests/companion.rs f16_and_dinner_follow_the_settings_and_survive_a_restart. No snore sound yet. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-17 | Fetch and play (ball; cursor chase on Windows) | v1.0 | ₹49 | M4, M6 | | BUILT (M4 part) | M4 part (ball; cursor chase is M6): core/crates/pet-brain/tests/m4_behaviours.rs f17_fetch_is_a_chase_and_a_trot_back; apps/android/app/src/test/java/app/petcompanion/stage/StageTest.kt (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-18 | Little surprises (zoomies, stolen icon, odd naps; none frightening in Forever) | v1.0 | ₹49 | M4 | | BUILT | core/crates/pet-brain/tests/m4_behaviours.rs f18_surprises_are_rare_varied_and_never_frightening. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-19 | Days together (monotonic counter, never resets) | v1.0 | ₹49 | M1, M9 | | PASS | M1 counter and storage: core/crates/store/src/days.rs, core/crates/store/migrations/0001_initial.sql, core/crates/pet-model/src/days.rs; core/crates/store/tests/days_together_props.rs; core/crates/rules/tests/rule2_days_together.rs; core/crates/pet-model/tests/days_together_props.rs. Display is M9; docs/QC_LOG.md 2026-12-21 14:10 IST; CI run 50762409268 green (windows, android, ios) |
| F-20 | Pet reminders (stretch, water, bedtime; max 2 a day, quiet hours) | v1.0 | ₹49 | M4 | | BUILT | core/crates/rules/src/reminders.rs; core/crates/pet-brain/tests/reminders.rs (cap and quiet hours, property tests); core/crates/ffi/tests/companion.rs f20_never_more_than_two_a_day_whatever_happens and f20_a_clock_that_jumps_ahead_and_back_does_not_reset_the_cap (real database, restarts). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-21 | Celebrates you (happy spin after a nudge) | v1.0 | ₹49 | M4 | | BUILT | core/crates/pet-brain/tests/m4_behaviours.rs f21_finishing_a_nudge_gets_a_happy_spin; apps/android/app/src/main/java/app/petcompanion/reminders/Receivers.kt. Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-23 | Family nudges (note carried by the pet; receiver controls) | v1.0 | ₹99 | M5 | | TODO | |
| F-24 | Family circle (up to 5 people, two-way consent) | v1.0 | ₹99 | M5 | | TODO | |
| F-25 | Live family widget (only care that happened; never "nobody fed Bruno") | v1.0 | ₹99 | M5, M7 | care | TODO | |
| F-27 | Festivals and birthdays (Diwali, Holi, Rakhi, pet birthday, gotcha day; never the date passed) | v1.0 | ₹49 | M9 | care | TODO | |
| F-32 | Memory jar (chosen resurfacing only) | v1.0 | ₹49 | M9 | care | TODO | |
| F-33 | Rest and pause (free forever; nothing changes while away) | v1.0 | Free | M4 | | BUILT | core/crates/pet-brain/tests/m4_rules_props.rs rest_and_pause_freeze_everything; core/crates/ffi/tests/companion.rs f33_nothing_changes_during_a_rest_not_even_days_together and f33_a_rest_that_ended_while_the_app_was_closed_is_over_when_it_opens; apps/android/app/src/test/java/app/petcompanion/flow/FlowTest.kt aPauseTakesThePetOffOtherApps (written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| F-34 | Gentle support (Tele MANAS 14416 link always reachable) | v1.0 | Free | M9 | | TODO | |
| F-38 | Bond levels (unlock habits, never decays) | v1.0 | ₹49 | M9 | | TODO | |
| F-40 | Accessories (earned by care or sold plainly; no gems) | v1.0 | ₹49 | M9 | | TODO | |

Count: 28 rows. (44 minus the 16 post-launch rows below.)

## Cross-cutting commitments (not numbered features, same proof rule)

| ID | Commitment | Rule | Milestone | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| X-01 | Age gate and verified parental consent before any account exists | rule 11 | M2 | PASS | backend/crates/accounts/src/{age_gate,signup,consent}.rs; schema CHECK minor_needs_parental_consent in backend/crates/db/migrations/0001_accounts.sql; backend/crates/api/tests/x01_age_gate_and_consent.rs; backend/crates/accounts/src/age_gate.rs (unit tests); backend/crates/db/tests/migrations.rs; backend/crates/api/src/config.rs (MINOR_SIGNUPS has no default, unit tests). Hermes QC: docs/QC_LOG.md 2026-12-21 17:22 IST. Parent verifier provider and consent email are open for AV (docs/OPEN_QUESTIONS.md 2026-12-21); until then under-18 sign-up fails closed |
| X-02 | Export all memories, delete account, rest/pause from settings in two taps | rule 10 | M2, M4 | PASS (M2 part), BUILT (M4 part) | M2 backend: backend/crates/accounts/src/{export,deletion,own_data,data}.rs; backend/crates/api/tests/x02_export_and_delete.rs; backend/crates/api/tests/data_coverage.rs (every table is exported and deleted or listed as holding no account data, and deletion empties each owned table of the account); backend/crates/api/tests/sessions.rs (tokens expire and revoke). Hermes QC: docs/QC_LOG.md 2026-12-21 17:22 IST. S3 and cache deletion proved against fakes (no module writes there in M2). M4 part: apps/android/app/src/main/java/app/petcompanion/ui/SettingsScreens.kt (rest, pause, export and delete, each two taps from the room); core/crates/store/src/erase.rs; core/crates/store/tests/care_and_erase.rs erasing_removes_the_whole_file_and_its_side_files; core/crates/ffi/tests/companion.rs x02_deleting_leaves_nothing_on_the_device and x02_what_is_on_the_phone_can_be_removed_without_opening_it; apps/android/app/src/test/java/app/petcompanion/flow/FlowTest.kt (delete, phone-only removal, full export; written, not run). Android tests, lint and the APK have not run yet: no Android SDK here, CI is the first build |
| X-03 | Copy guard scans every string file and language at build time | rules 3, 6, 7 | M1 | PASS | core/crates/rules/src/copy_guard.rs (called from core/crates/ffi/build.rs, so a banned line fails every app build); core/crates/rules/tests/copy_guard.rs; core/crates/rules/tests/gate_sync.rs; docs/QC_LOG.md 2026-12-21 14:10 IST; CI run 50762409268 green (windows, android, ios) |
| X-04 | Home / Forever mode is explicit and every behaviour respects it | rules 7, 8 | M1 | PASS | core/crates/pet-model/src/mode.rs (no Default); core/crates/rules/src/forever.rs (choke point); core/crates/pet-model/tests/model.rs; core/crates/rules/tests/rule7_forever.rs; core/crates/pet-brain/tests/rule7_forever_props.rs; docs/QC_LOG.md 2026-12-21 14:10 IST; CI run 50762409268 green (windows, android, ios) |
| X-05 | One entitlement record from Play, StoreKit 2, Razorpay; lapse goes to basics | rule 9 | M8 | TODO | |
| X-06 | Switch Home to Forever keeps everything, softens tone, asks first | rules 7, 8 | M9 | TODO | |
| X-07 | Deterministic QC gate runs on every change (tools/qc-gate.js) | QC brief | M0 | DONE | tools/qc-gate.js, .github/workflows/qc-gate.yml |
| X-08 | iOS builds in CI only (no Mac on this machine); CI cannot deploy to production | QC brief s4 | M0 | PASS | .github/workflows/ci.yml (windows, android, ios jobs; contents: read, no secrets, no deploy step); core/crates/ffi/tests/hello_pet.rs; docs/QC_LOG.md 2026-12-20 11:12 IST; CI run 50616823506 all three jobs green |
| X-09 | Typing reaction counts keys only: no key, text, app name or window title stored or sent; opt-in, tray switch | rule 14 | M6 | TODO | |
| X-10 | Greetings: both sides tap, Forever off until owner turns on, under-18 off unless parent turns on, discovery token only | rule 15 | M11 | TODO | |
| X-11 | Family widget shows only care that happened (never absence) | rule 16 | M5, M7 | TODO | |
| X-12 | Rejected list stays refused: no pet voice or first-person letters, no loot boxes/gems, no NFTs, no aging-out, no leaderboards | section 9 | all | TODO | |
| X-13 | Every post-launch feature sits behind its named flag until its milestone | section 6, 7 | M11+ | TODO | |

## Post-launch (M11 to M14): the 16 features behind feature flags

Built in their own milestone, only after v1.0 (M10) has passed and AV says go. Flag names are suggestions for the backend flag set; rename freely, but keep one flag per feature.

| ID | Feature | Ver | Plan | Milestone | Care | Flag name |
| --- | --- | --- | --- | --- | --- | --- |
| F-26 | Pet visits | v1.1 | ₹99 | M11 | | `pet_visits` |
| F-29 | Tap to greet (Nearby / Multipeer / QR; Forever off until owner turns on) | v1.1 | Free | M11 | care | `tap_to_greet` |
| F-30 | Friend stamps | v1.1 | Free | M11 | | `friend_stamps` |
| F-07 | Their real sounds | v1.2 | ₹99 | M12 | high | `real_sounds` |
| F-22 | How was your day (one-tap mood; never diagnoses) | v1.2 | ₹49 | M12 | care | `mood_checkin` |
| F-28 | Shared memory wall (any member can hide a memory) | v1.2 | ₹99 | M12 | care | `memory_wall` |
| F-31 | Perks up near friends (both apps open) | v1.2 | Free | M12 | | `nearby_friends` |
| F-36 | Anniversary care (opt-in date chosen by owner) | v1.2 | ₹149 | M12 | care | `anniversary_care` |
| F-39 | Tricks | v1.2 | ₹99 | M12 | | `tricks` |
| F-41 | The pet's corner (bed, bowl, blanket) | v1.2 | ₹99 | M12 | | `pet_corner` |
| F-08 | Grows up with them (Home mode only) | v1.3 | ₹49 | M13 | | `grows_up` |
| F-35 | Keepsake book | v1.3 | ₹149 | M13 | | `keepsake_book` |
| F-37 | Notes inspired by the pet (AI labelled, off by default) | v1.3 | ₹149 | M13 | high | `ai_notes` |
| F-43 | Real pet care log (Home mode) | v1.3 | ₹99 | M13 | | `care_log` |
| F-44 | Pet's own diary | v1.3 | ₹49 | M13 | | `pet_diary` |
| F-42 | Name-triggered assistant (assistant speaks as itself; pet never talks) | v2.0 | ₹149 | M14 | care | `assistant` |

Count: 16 rows. 28 + 16 = 44.

M11 also switches on the yearly-plan test (built in M8, off at launch). M14 also launches Mac, iPad, watches and TVs (M15) — those platforms are not features in the 44; each needs its own ledger section when AV scopes it.

## Mapping notes (read before starting a milestone)

- The roadmap's "v1.0 launch" is the end of M10, not M0. Version labels are release scope; milestones are the build order.
- M0 has no numbered feature: it delivers X-07 (gate) and X-08 (CI builds). M2 has none: X-01, X-02. M8 has none: X-05 and the F-04 purchase.
- M1 builds only core logic and the trait mapping for F-02 and F-19. Their UI and evidence land in M4 and M9.
- M3 builds the painting pipeline and the tweak step (F-03), plus the artist likeness check queue and internal review page for F-04. Payment hooks up in M8.
- M4 is Android only. Windows-only rows (F-09, F-11) wait for M6. Rows shared across platforms list every milestone.
- M5 adds the family care activity feed and the Android live family widget (F-25). M7 adds the iPhone widget / Lock Screen / Island forms of F-01, F-05, F-06, F-25. Nothing on iPhone may imply the pet roams over other apps.
- M6 adds the Windows typing reaction (F-09) under rule 14: Raw Input key-down count in memory only; no key, text, app name or window title ever stored, logged or sent.
- M11 greetings follow rule 15: both people tap, Forever off until owner turns on, under-18 accounts off unless the parent turns it on, discovery shares a short-lived token only.
- Any row whose Care column says `care` or `high` needs a grief-safety test, not just a UI test.
