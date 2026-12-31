---
name: no-slop-design
description: Use when designing or judging anything visual — app screens, websites, posters, carousels, logos, video frames. Applies a handcrafted quality gate so output looks designed, not generated.
invocation: model
---

# No-Slop Design

AI slop has a look: purple gradients, box inside box inside box, icons
that mean nothing, spacing that almost lines up. The boss can smell it
even when they cannot name it. This skill is the gate it fails.

## When to use

- Designing screens, pages, posters, thumbnails, logos, brand assets.
- Judging a mock or a build before showing the boss.
- When the boss says "looks cheap", "looks AI", or rejects a version.

## Hard rules

1. **The sign-it test.** Every frame must pass: would a proud designer
   sign this? If any corner looks accidental, it is not ready to show.
2. **Assets before screens.** Build the icon and asset library first:
   every icon, logo, and image the design needs, collected and checked,
   before laying out a single screen. Missing assets improvised mid-build
   are where slop is born.
3. **Real logos, never approximations.** A brand or agent gets its real
   logo or a clean generic icon — never initials in a circle, never a
   redrawn lookalike, never emoji as UI icons.
4. **One system.** One spacing scale, one type hierarchy, one icon style,
   one corner radius family. Colour is seasoning: neutrals carry the
   layout, one accent does the talking, and semantic colours (approve
   green, reject/danger red) never get recoloured by a theme.
5. **No box-box layouts.** Use the screen: whitespace, grouping, and type
   size create structure. Nested bordered cards inside bordered cards is
   the default slop layout — flatten it.
6. **Icons readable without labels.** Bold enough, distinct enough. If an
   icon needs its caption to be understood, it is the wrong icon.
7. **Consistency is the brand.** Same character, same style, same colours
   across every screen, frame, and post. Drift between two screens of
   the same product reads as fake instantly.
8. **Hold below-bar work.** If it does not pass, say so and fix it before
   showing — do not present slop as "ready" and make the boss do your
   quality control.

## Workflow

1. Lock the direction from the approved mock (see mock-first): type,
   spacing, colour, icon style become tokens, not vibes.
2. Assemble the asset library with licences checked; note any asset you
   could not source honestly instead of faking it.
3. Build screens from shared components so spacing and type cannot drift
   per-screen.
4. Drift hunt: screenshot every screen at the same size, compare against
   the mock side by side — alignment, wrapping, icon weight, empty and
   error states, dark and light.
5. Fix drift, then show the boss real captures (see prove-done), naming
   any remaining gap in percent or plain words, honestly.

## What to show the boss

- Real captures, same size as the mock, side by side when claiming a match.
- What changed since the last version and what still is not right.
- One decision: approve the look, or which screen fails the test.

## Anti-patterns

- Gradient hero + glass cards + generic 3D blobs because "modern".
- Twelve fonts, four icon styles, rainbow accent colours.
- Welcome banners, duplicated numbers, decorative stats that say nothing.
- A beautiful empty state and a broken real-data state (or the reverse).
- Calling it "premium" in the message while the screenshot says otherwise.

## Invocation contract

This skill is **model-invoked**: the agent applies it on its own,
whenever the situation matches, without waiting to be asked. It must
never summon a user-invoked skill (mock-first, plain-verdict,
launch-gate, ask-boss, setup-bossbook) on its own — user-invoked
skills may call this one, never the reverse. It can suggest, in one
line, that the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, record the locked design direction and each
rejected version in the diary, so the next agent inherits the taste
instead of re-generating slop. BossBook works fully without crewdiary.
