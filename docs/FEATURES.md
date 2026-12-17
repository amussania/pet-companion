# Feature ledger (what was supposed to be built, and where the proof is)

This is the answer to "how do we know the app does what it was supposed to do".
Every feature in the product has an ID here. Claude Code may not build anything that is not
on this list (CLAUDE.md section 9). Hermes checks the proof column on every milestone gate.

Status values: `TODO` (not started) · `BUILT` (code landed, tests in BUILD_LOG) · `PASS` (Hermes passed the QC entry) · `LATER` (flagged, post M10)

| ID | Feature | Plan | Milestone | Status | Evidence (test / file / QC entry) |
| --- | --- | --- | --- | --- | --- |
| F-01 | Photo upload, painted pet on body templates, "looks like them?" tweak step | Companion | M3 | TODO | |
| F-02 | Quirk quiz drives personality traits | Companion | M1, M4 | TODO | |
| F-03 | Pet brain: mood and behaviour, never sick/thin/gone | Free basics | M1 | TODO | |
| F-04 | Days together counter, never decreases | Companion | M1, M9 | TODO | |
| F-05 | First-meeting reveal | Companion | M4 | TODO | |
| F-06 | Android overlay pet: favourite spots, feeding, petting, five-tap grumble, sleep, fetch, surprises, morning hello | Companion | M4 | TODO | |
| F-07 | Rest and pause a pet (free forever) | Free | M4 | TODO | |
| F-08 | Pet reminders, max 2 pet-initiated notifications a day, quiet hours | Companion | M4 | TODO | |
| F-09 | Family circle up to 5, invite with two-way consent, leave anytime | Family | M5 | TODO | |
| F-10 | Family nudges: receiver controls, quiet hours, daily cap, delivered once to active device | Family | M5 | TODO | |
| F-11 | Presence: pet on one device at a time, hand-off, sleep elsewhere | Companion | M5 | TODO | |
| F-12 | Windows companion: desktop roaming, on-device voice wake, tray controls, click-through | Companion | M6 | TODO | |
| F-13 | iPhone: in-app pet, widgets, Lock Screen, Live Activity, nudges (no overlay, no background voice) | Companion | M7 | TODO | |
| F-14 | Billing: Play, StoreKit 2, Razorpay UPI Autopay -> one entitlement; lapse goes to basics | Free | M8 | TODO | |
| F-15 | Festivals, memory jar, bond levels, accessories, days together, gentle support link (Tele MANAS 14416) | Companion+ | M9 | TODO | |
| F-16 | Age gate and verified parental consent before any data is stored | Free | M2 | TODO | |
| F-17 | Export all memories and delete account from settings, two taps | Free | M2 | TODO | |
| F-18 | Home and Forever modes, every feature in both, Forever gentler | Free | M1+ | TODO | |
| F-19 | AI notes (opt-in, labelled), assistant (quota per plan), tricks, pet visits, real sounds, keepsake book, anniversary care | Forever and Smart / Family | LATER | LATER | |

Rules that span every feature: CLAUDE.md section 2 (13 hard rules) and HERMES_QC_BRIEF.md section 3 (banned copy).
Open items that are not decided yet: docs/OPEN_QUESTIONS.md.
