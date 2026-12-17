# First prompt for Claude Code (M0 only)

Open Claude Code in `C:\Hermes\deliverables\pet-companion-repo` and paste the prompt below.

```
You are the builder for the Pet companion app. Work one milestone at a time. Start with M0.

Before writing any code, read these in order:
1. CLAUDE.md
2. docs/HERMES_QC_BRIEF.md
3. docs/HOW_QC_WORKS.md
4. docs/FEATURES.md
5. docs/BUILD_LOG.md, docs/QC_LOG.md, docs/OPEN_QUESTIONS.md, docs/copy/strings.en.json

Rules for this session:
- Build only M0 from CLAUDE.md section 7: repo skeleton, CI, toolchains, and the UniFFI "hello pet" called from Android, iOS and Windows. Nothing from M1 or later.
- The three claude.ai/artifact links in CLAUDE.md are not reachable. Do not fetch them and do not guess what is in them. If a decision is missing, append one dated line to docs/OPEN_QUESTIONS.md and use the copy already written in CLAUDE.md.
- Never break CLAUDE.md section 2 (the 13 hard rules). Never hardcode a price. All user-facing text goes in docs/copy/. No secrets in the repo.
- Check the machine first: cargo and rustup, Android SDK, Xcode. Only Windows tools exist on this machine. If a toolchain is missing, list it in docs/OPEN_QUESTIONS.md and stop and tell me before installing anything.
- Do not push, do not deploy, do not create a GitHub repository. Commit locally only.
- Keep changes small: one module per BUILD_LOG entry, under about 400 changed lines.

When M0 builds:
- Run the gate: node tools/qc-gate.js . --skip-tests   (it must print PASS)
- Append one docs/BUILD_LOG.md entry per change in the exact shape already in that file: dated heading, Files, Purpose, Rules enforced, Tests, Open questions, Ready for QC: yes
- Mark anything you are unsure of with // QC-NOTE: and one line
- Then stop and tell me, in plain words, what changed and paste the gate output.

If anything in CLAUDE.md conflicts with this prompt, stop and ask me.
```
