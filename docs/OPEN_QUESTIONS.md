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
- 2026-12-18 · Tenure: does "Days together" count a day with any interaction, or any calendar day since the first meeting? CLAUDE.md rule 2 says any interaction; roadmap says days "spent". AV asked to see this question on 2026-12-21; AV's instinct: count days together in Home mode, show "days remembered" in Forever mode, never a countdown. Awaiting AV's final answer.
- 2026-12-18 · Competitor map (claude.ai/artifact/JiwCkyMJCu1vmCpRdLpALo) is linked in CLAUDE.md v2 but not captured in docs/reference/. Paste it and it goes into the repo.
- 2026-12-18 · Who are the likeness-check artists, and what turnaround time is promised in copy? (CLAUDE.md s10: AV owns hiring and the turnaround promise.) Blocks any user-facing turnaround claim.
- 2026-12-18 · Yearly-plan prices for the v1.1 test: CLAUDE.md suggests ₹399 / ₹799 / ₹1,199 and says "suggested". Confirm before M8 builds the store products (AV creates products, not Claude).
- 2026-12-18 · Is the one-time likeness-check test range (₹299 to ₹499) a range Claude may show in admin/config seed, or a single price AV sets in the store later?

Resolved 2026-12-18 by CLAUDE.md v2: F-04 artist likeness check is a one-time purchase (product ID `likeness_check`); the earlier conflict note is closed.
- 2026-12-20 · App name, Android applicationId and iOS bundle ID are undecided. M0 uses placeholders (app.petcompanion / app.petcompanion.core / "Pet companion"). Please pick the real IDs before any store setup.
- 2026-12-20 · UniFFI (named in CLAUDE.md section 4) is licensed MPL-2.0: file-level copyleft, not GPL or AGPL. Used unmodified as a library. Confirm this is acceptable or ask for an ADR.
Resolved 2026-12-21 by AV: launch with English and Hindi only. The banned-phrase list for each language is written by a native speaker with grief sensitivity (a counsellor or a careful copywriter), engaged by AV, and Hermes checks against it. The builder never writes these lists. Until the Hindi list exists, a Hindi copy file is only checked against the English list.
Resolved 2026-12-21 by AV: yes, keep the comic dash in Home mode (warm, very Indian, the moment families will screenshot). Forever stays at the ear perk. No code change; already built that way.
Resolved 2026-12-21 by AV (Forever part): a Forever pet never sulks, firmly. AV's starting timings: 30 min drowsy, 3 h asleep, 24 h deep sleep, then tune with real usage. OPEN: what "deep sleep" at 24 h means (a new deeper sleep look?) and what Home does at 24 h (keep the little sulk of rule 1, or deep sleep too). Also see the 30-minute stage: today the pet settles to calm, not drowsy.
Resolved 2026-12-21 by AV: taps no more than 2 seconds apart, yes. Dinner window moves to 19:30 to 22:30 local (Indian homes eat late), and it must be user-changeable in settings (settings UI is M4). Core change queued for the M2 follow-up.
Resolved 2026-12-21 by AV: confirmed, on-device deletion removes the whole local database file (the honest delete, and it fits India's data protection rules). Show a clear "this can't be undone" confirmation screen before it happens. The backend delete in M2 carries the same confirmation screen.
Resolved 2026-12-21 by AV: keep the blanket ban. Those phrases sting anywhere in a grief product, and one rule everywhere is easier to police than a list of exceptions. No code change; already built that way.
- 2026-12-21 · Deep sleep at 24 h (from AV's timings): does "deep sleep" mean a new deeper sleep look for the pet (a new behaviour or mood), or the existing sleepy pet held longer? And in Home mode at 24 h, keep the little sulk rule 1 allows, or go to deep sleep there too?
- 2026-12-21 · 30-minute stage: AV called it "drowsy", but today the pet settles to calm (Content). Add a real drowsy look/stage at 30 min, or is "drowsy" just AV's word for the calm settle?
- 2026-12-21 · Hindi banned-phrase list: AV engages a native speaker with grief sensitivity to write it and Hermes checks against it; the builder does not write it. Needed before a Hindi copy file can pass the guard meaningfully; English-only until then.
