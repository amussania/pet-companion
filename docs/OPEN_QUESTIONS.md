# Open questions for AV

One per line, with date. Claude Code appends; never guesses the answer.

- 2026-12-17 · Global prices for Companion / Family / Forever and Smart are undecided. No price may be hardcoded.
- 2026-12-17 · Is the keepsake book also sold as a one-time purchase?
- 2026-12-17 · Which countries follow India, and when does the second region launch?
- 2026-12-17 · The assistant's model and its first jobs.
- 2026-12-17 · Offer an assistant top-up pack?
- 2026-12-17 · Are under-18 users in scope at launch? (The consent flow is built either way.)
- 2026-12-18 · Feature list draft 2 is now in docs/FEATURE_LIST.md (44 features). Resolved: the earlier "feature list unreachable" note.
- 2026-12-18 · F-44 Pet's own diary: is the daily line template-generated or AI-written? If AI, it carries the AI label and the high-grief-risk rules of rule 13.
- 2026-12-18 · Tenure: does "Days together" count a day with any interaction, or any calendar day since the first meeting? CLAUDE.md rule 2 says any interaction; roadmap says days "spent".
- 2026-12-18 · Competitor map (claude.ai/artifact/JiwCkyMJCu1vmCpRdLpALo) is linked in CLAUDE.md v2 but not captured in docs/reference/. Paste it and it goes into the repo.
- 2026-12-18 · Who are the likeness-check artists, and what turnaround time is promised in copy? (CLAUDE.md s10: AV owns hiring and the turnaround promise.) Blocks any user-facing turnaround claim.
- 2026-12-18 · Yearly-plan prices for the v1.1 test: CLAUDE.md suggests ₹399 / ₹799 / ₹1,199 and says "suggested". Confirm before M8 builds the store products (AV creates products, not Claude).
- 2026-12-18 · Is the one-time likeness-check test range (₹299 to ₹499) a range Claude may show in admin/config seed, or a single price AV sets in the store later?

Resolved 2026-12-18 by CLAUDE.md v2: F-04 artist likeness check is a one-time purchase (product ID `likeness_check`); the earlier conflict note is closed.
- 2026-12-20 · App name, Android applicationId and iOS bundle ID are undecided. M0 uses placeholders (app.petcompanion / app.petcompanion.core / "Pet companion"). Please pick the real IDs before any store setup.
- 2026-12-20 · UniFFI (named in CLAUDE.md section 4) is licensed MPL-2.0: file-level copyleft, not GPL or AGPL. Used unmodified as a library. Confirm this is acceptable or ask for an ADR.
- 2026-12-21 · Copy guard for other languages: the guard (core/crates/rules) already scans every file under docs/copy/, every language, but its banned phrases and first-person words are English. When Hindi or other languages are added, who supplies the banned-phrase list in that language (translator, AV)? Until then a Hindi file is only checked for the English phrases.
- 2026-12-21 · Quirk quiz, pressure cooker whistle (F-02): the quiz asks about a fear. In Home mode the brain plays it as a comic dash (whistle_dash); in Forever mode it only ever shows a curious ear perk (rule 7). Is a comic dash acceptable in Home mode, or should Home also stay at ear perk?
- 2026-12-21 · Neglect in Forever mode: rule 1 allows a pet to get "a little sulky" when left alone. The brain lets Home pets go sulky after 24 hours alone but keeps Forever pets at sleepy only, because the feature list says nothing in Forever mode should look sad because of the person. Confirm, and confirm the 30-minute / 3-hour / 24-hour timings are fine as starting values.
- 2026-12-21 · Brain timing starting values (core/crates/pet-brain/src/tuning.rs): post-dinner zoomies window 19:00 to 22:00 local, and the five-tap grumble needs taps no more than 2 seconds apart. Fine as starting values, or should a designer set them?
- 2026-12-21 · Account deletion on the device (X-02, M2): stored days-together rows cannot be deleted (schema triggers, rule 2), so deleting a pet or account on the device is expected to remove the whole local database file. Confirm that approach before M2 builds deletion.
- 2026-12-21 · Copy guard bans "nobody has" and "no one has" outright (QC brief s3, rule 16). That also blocks harmless lines such as "No one has a nose like Bruno's". Keep the blanket ban, or limit it to widget and feed copy?
