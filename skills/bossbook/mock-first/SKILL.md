---
name: mock-first
description: Use before building or changing anything the boss will see — screens, pages, posters, carousels, videos, logos, layouts. Show a mock and get a verdict before writing production code or generating final assets.
invocation: user
---

# Mock First

The boss cannot judge code. The boss can judge a picture in three seconds.
So the picture comes first, every time.

## When to use

- Any new screen, page, dashboard, landing page, or redesign.
- Posters, carousels, thumbnails, storyboards, video frames, logos.
- Any change where "does it look right?" is the real question.
- When the boss says "show me", "how will it look", or has rejected a
  previous version's look.

Skip only for invisible work: a bug fix with no visual change, a refactor,
a data migration. If in doubt, mock it — a mock is cheaper than a rebuild.

## Hard rules

1. **No production code before a verdict.** A mock is a picture, a static
   HTML page, a storyboard sheet, or a wireframe with real words in it.
   It is not the app with fake data pretending to be finished.
2. **Label the mock as a mock.** In the image or message itself, not in a
   footnote. A preview presented as a real screenshot is a lie, even a
   small one.
3. **Real words, real sizes.** No lorem ipsum, no "Title goes here".
   Use the actual headline, the actual numbers, the longest realistic
   name. Layouts break on real text; find that out in the mock.
4. **One perfect mock beats three rough ones** — unless the boss asked for
   directions. When directions are asked, make them genuinely different
   (layout, colour, type), not three shades of the same idea.
5. **The approved mock is the contract.** Fonts, spacing, colours, icon
   style, and text placement in the mock are what the build must match.
   Measure them; do not eyeball from memory later.
6. **A hold stops everything.** If the boss has not answered, do not build
   ahead "to save time". Silence is not approval.

## Workflow

1. Restate the job in one sentence: who sees this, what must they feel or
   do in the first three seconds?
2. Build the mock at the real size (phone width for phone, 1080×1920 for
   a vertical video frame, README width for a README hero).
3. Hunt your own drift before showing: alignment, spacing rhythm, icon
   consistency, text wrapping, contrast. The boss should never be the
   first person to spot a crooked margin.
4. Show the mock with exactly one question: approve, or what changes?
   Name what is real in the mock and what is placeholder.
5. On approval, record the verdict (see crewdiary pairing) and build to
   the mock. On changes, revise the mock first — not the code.

## What to show the boss

- The mock itself, full size, not a thumbnail of a thumbnail.
- One line: what it is, what is placeholder, what decision you need.
- If comparing directions: the difference in plain words ("A is calm and
  premium, B is loud and poster-like"), then your recommendation and why.

## Anti-patterns

- Building the whole app, then asking "how's the look?" — the most
  expensive way to hear "redo it".
- A mock so polished it hides that nothing works yet.
- Three options that differ only in accent colour.
- Quietly changing the design during the build because it was "easier".
- Asking the boss to imagine it: "picture a blue header here…" — draw it.

## Invocation contract

This skill is **user-invoked**: the boss starts it (by asking, or via
the ask-boss router). It may call model-invoked skills
(ask-before-risky, prove-done, no-slop-design, checklist-build) as
part of its work — never the reverse: a model-invoked skill must not
summon this one on its own, only suggest the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, log the mock verdict as a decision so the
approved direction is remembered: what was shown, what the boss picked,
what was rejected. Future agents read the diary instead of re-asking.
BossBook works fully without crewdiary; the diary just makes verdicts stick.
