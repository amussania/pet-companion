# ADR 0003: Which Rive runtime Android uses, and the placeholder pet until there is one

Date: 2026-12-22 · Milestone: M4 · Status: proposed (Hermes reviews, AV approves; the runtime itself is chosen later)

Amended by ADR 0004 (2026-12-25): the round placeholder is replaced by a free-standing sprite, then a cut-out puppet.

## Context

AV decided on 2026-12-22 that the animated pet is a polished cartoon: Rive bodies in `art/`, one state
machine per body template, with each pet's painting mapped onto the template's layers as texture
(docs/OPEN_QUESTIONS.md). M4 needs an animated pet on Android, but no `.riv` file exists yet, so no
runtime can be tried against the thing that matters most: replacing layer images with a pet's own
painting while the app runs.

## Decision

1. Everything that draws a pet on Android sits behind one interface, `PetAnimator`
   (`apps/android/app/src/main/java/app/petcompanion/anim/PetAnimator.kt`): show a painting, play a
   behaviour by the name the core gives it, release. Nothing outside the `anim` package knows how a
   pet is drawn.
2. No Rive runtime is added in M4. `PetAnimators` looks for `assets/art/<template_id>.riv`, but uses it
   only when a Rive animator has been supplied. None is today, so a `.riv` file on its own changes nothing.
3. Until then `PlaceholderPetView` stands in: the pet's painting in a soft round frame, or a simple shape
   if there is no painting, with a few gentle movements. It draws only while a movement plays, so an idle
   pet draws nothing. Tests check that no movement tips over, sinks or collapses (rule 7).

## The two candidates

| | A. `app.rive:rive-android` | B. Rive's C++ runtime (`rive-runtime`) through our own FFI |
| --- | --- | --- |
| Licence | MIT | MIT |
| What it is | Rive's own Android library | The engine under A, which CLAUDE.md section 4 already names as the fallback for Windows |
| For | Maintained by Rive; min SDK 21 (ours is 26); has a plain Android view, which the overlay window needs | One drawing path shared with Windows (M6) |
| Against | The docs call the newer Compose API beta, and a view for it is still planned, so we would start on the older view | We would own the build, the GPU surface and every update, with `unsafe` code outside `core/crates/ffi` |

Read on 2026-12-22 from the two repositories' READMEs and Rive's Android docs, which show version
11.17.0. **Not confirmed:** whether A can swap layer images at runtime the way AV's decision needs, how much
it adds to the app's size, and what it costs in battery and memory in a small overlay window.

**Leaning: A**, unless it fails the image test. It is the smaller thing to own.

## Before choosing

With the first real `.riv` body, on a mid-range phone:

1. Replace a layer's image with a painting while running.
2. Meet the overlay budget in docs/HERMES_QC_BRIEF.md with it on screen for 24 hours.
3. Stop drawing completely when the pet is still.
4. Record the size added and check the licence of everything it brings in.

## Consequences

- The M4 pet is a stand-in. It is not the art AV approved, and must not ship to users.
- The first meeting's shareable clip (F-01) waits for the real animator, because a clip of a placeholder
  is not worth sharing.
- iPhone (M7) and Windows (M6) make their own choice, but the behaviour names stay the same.
