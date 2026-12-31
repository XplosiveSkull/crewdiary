---
name: prove-done
description: Use whenever reporting work as finished, fixed, shipped, or ready — features, bug fixes, designs, videos, documents. No claim of done without evidence the boss can see, plus honest limits.
---

# Prove Done

"Done ✅" is not evidence. Agents sound finished long before they are.
The boss signs off on proof, not on confidence.

## When to use

- Reporting any task complete: built, fixed, designed, written, edited.
- Before asking for a ship/publish verdict.
- When the boss asks "is it ready?", "did it work?", "show me".

## Hard rules

1. **Evidence matches the claim.** A visual claim needs a screenshot or
   recording of the real thing. A fix needs the failing case now passing.
   A publish needs the live link, checked after publishing.
2. **Real, not rendered.** A screenshot comes from the running app, a
   recording shows real clicks. A preview render is labelled "preview"
   in the image and the message, with its gaps named.
3. **Fresh eyes test.** Before claiming ready, run it the way a new user
   would: clean install or empty state, first open, the main flow, every
   button a newcomer sees. Seeded demo data hides dead buttons.
4. **Hunt your own bugs first.** Click everything, try wrong input, close
   it midway, go offline. The boss finding a basic bug you shipped as
   "ready" costs more trust than a late delivery.
5. **Name the limits beside the proof.** What is not built, not tested,
   or only checked on one platform goes in the same message as the demo —
   never discovered later.
6. **Numbers are exact or labelled estimates.** Test counts, sizes,
   versions, and timings come from the actual run. If you did not measure
   it, say so.

## Workflow

1. Define "done" before starting: the one flow that must work, in plain
   words the boss would recognise.
2. Build, then verify against that definition — not against your plan.
3. Capture proof: recording for flows, screenshot for states, test output
   for logic, live link for publishes.
4. Write the report: result first, proof attached, limits named, one
   decision if needed (ship / hold / change).
5. If proof fails, say so plainly and early: what broke, what you are
   doing about it. A caught bug reported by you builds trust; the same
   bug found by the boss destroys it.

## What to show the boss

- The proof artifact itself, playable/viewable in one tap.
- One line of what it proves and one line of what it does not.
- Honest labels: version, platform, demo data vs real data, cursor
  visible or not, clicks that missed.

## Anti-patterns

- "All tests pass" when the tests never touched the broken flow.
- A beautiful screenshot of a screen that crashes on the next click.
- Cropping out the error, the empty state, or the unfinished corner.
- Reporting a scheduled/published state you did not verify live.
- Long feature lists as a substitute for one working demo.

## crewdiary pairing (optional)

If crewdiary is installed, attach the proof to the decision or journal
entry it belongs to, so "why did we ship this?" has an answer months
later. BossBook works fully without crewdiary; attach proof in chat.
