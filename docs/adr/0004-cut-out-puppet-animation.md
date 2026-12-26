# ADR 0004: A free-standing sprite now, then a cut-out puppet drawn by our own code

Date: 2026-12-25 · Milestone: M4 · Status: accepted for test builds (AV's decision of 2026-12-24); the look itself still needs AV's approval

Amends ADR 0003: its points 2 and 3 (what stands in until there is a Rive body). `PetAnimator` stays as it is.

## Context

ADR 0003 put a round-framed painting on screen until an artist's Rive body exists. On the phone it read
as a badge, not a pet: AV, 2026-12-24, "Laila lives in a circle, not a pet roaming the screen".
There is still no `.riv` file, and no date for one.

## Decision

AV, 2026-12-24: no Rive for now.

1. **Sprite stopgap** (`SpritePetView`). The pet's painting is drawn free-standing, in its own shape,
   with no circle and no frame. It faces the way it walks and bobs with each step. With no painting yet,
   the plain shape stays.
2. **Cut-out puppet** (`anim/puppet`). A body made of a few picture layers (body, tail, head, legs,
   eyelids), each with a pivot and a drawing order, moved by a few sums in plain Kotlin. If a body has no
   puppet, the sprite is used.
3. Both are drawn with Android's own `Canvas`. **No third-party dependency is added**, so there is no new
   licence to name.
4. Test builds only, until AV approves the look.

Rive is put off, not ruled out. The place for a Rive animator in `PetAnimators` stays.

## Why

- It can be tried on a phone now, with art that exists now.
- The movements are few and gentle, so they do not need an animation engine.
- Poses are plain data. Tests can go through every one and check rule 7, which cannot be done as directly
  with a state machine inside a `.riv` file.
- This is **not** a claim that Rive's licence costs money. The Rive runtimes are MIT (ADR 0003). By AV's
  account, only clean exports from Rive's editor cost money; that price was not checked for this ADR.

## What it must meet

The budget in docs/HERMES_QC_BRIEF.md section 6, measured on a mid-range phone for 24 hours, for the sprite
and again for the puppet:

- a steady 60 frames a second while moving
- under 1% CPU and under 80 MB of memory with the overlay idle
- no more than 3% extra battery over 24 hours

**None of this was measured when this was written** (see the update below). To help meet it, nothing is drawn unless a motion or a walk is on: every motion
runs once and stops, and the steps are driven by the walk itself, so they end with it. A walk now redraws
the pet on every frame, where before it only moved the window, so a run done with the round placeholder does
not count for this one.

Update, 2026-12-26: measured with the sprite on a phone, the idle overlay took 2.4% to 4.5% of one core
(docs/QC_LOG.md), which misses the budget. Memory (65 to 73 MiB) and battery (0.32% over 24 hours, projected from
14 h 41 m) met theirs. Every idle look replays a short motion, and each motion and walk drew at the screen's full
rate. Now both step about 14 times a second (`anim/Steps.kt`), a motion that a walk hides is not drawn, and the
sprite skips a pose that would not move anything by a pixel. That gives up the 60 frames a second above; whether
that is acceptable is AV's to say (docs/OPEN_QUESTIONS.md, 2026-12-26). The CPU cost after this change is not measured yet.

## How the puppet works

- `assets/puppet/<template_id>/manifest.json` lists the layers: part, file, place, pivot and drawing order.
  Anything missing or odd in it means no puppet, and the sprite is shown. So does a layer that cannot be read.
- `PetAnimators` picks: Rive if there is ever one, then the puppet, then the sprite. Nothing outside `anim`
  knows which it got.
- The place in the window is worked out from the layers, so that no pose pushes one out of the 96dp window.
- `tools/puppet_layers.py` (Pillow, dev-time only, not shipped) cuts a transparent sprite into prototype
  layers by hand-given boxes. They are for trying the movements, not final art.

## Rule 7

No pose leans more than 15 degrees, goes below the ground line, or gets flatter than 0.7 of its height.
`MotionTest` and `WalkTest` check every sprite pose. `PuppetPoseTest` checks every puppet pose, where the 15
degrees are for the lean of the whole pet and the turn of a part added together, tail included.

## Limits

- The sprite and any layers cut from it are **not shippable art**.
- A painting with a painted background shows as a rectangle. Only a transparent PNG stands free, and the
  art provider's paintings are not transparent today.
- A cut-out cannot really curl up. The nap lies low, tucks the head and tail in and shuts the eyes. A curled
  drawing from the artist would be better.
- Turning away is a mirror picture, so a pet drawn from the front still shows its face. A drawing from
  behind would be better.
- Layers belong to a body template, so for now every pet with that body looks the same and its own painting
  is not shown. That must be solved before any puppet ships.
- No layers are in the repository. Whether to add prototype ones is AV's call (docs/OPEN_QUESTIONS.md).
- Which way a painting looks is not recorded anywhere, so left is assumed.
- The first meeting's shareable clip (F-01) still waits for approved art.
- CLAUDE.md sections 3 and 4 and docs/HERMES_QC_BRIEF.md still say Rive. AV is asked to approve new wording
  in docs/OPEN_QUESTIONS.md, 2026-12-24.
