---
name: prove-done
description: Use whenever reporting work as finished, fixed, shipped, or ready — features, bug fixes, designs, videos, documents. No claim of done without evidence the boss can see, plus honest limits.
invocation: model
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

## Proof receipts (when crewdiary is installed)

Screenshots persuade; receipts settle. When the work hangs off a
crewdiary decision, "done" is checked mechanically, line by line:

1. **Freeze the bar before building.** When the boss approves, the
   acceptance criteria are frozen onto the decision in plain words:
   `crewdiary proof freeze --decision <id> --criterion "tests|all tests pass"`
   (one `--criterion "label|plain words"` per line). Frozen means
   frozen: the agent cannot edit the criteria afterwards — only the
   boss can revise them, and the revision is recorded in the diary as
   a new entry, never a quiet edit. If the bar feels wrong mid-build,
   ask; do not move it yourself.
2. **Capture a receipt per line.** Run each check through crewdiary so
   the result is recorded, not claimed:
   `crewdiary proof capture --label tests -- cargo test`
   The receipt stores the command, its exit code, a hash of its real
   output, and the time inside the receipt — so freshness cannot be
   faked by touching a file, and yesterday's green run does not prove
   today's build.
3. **Check before claiming.** `crewdiary proof check --decision <id>`
   gives one verdict per frozen line: **PASS** (fresh, passing
   receipt), **FAIL** (fresh receipt, check failed), or **UNKNOWN**
   (no receipt, or the receipt is stale). UNKNOWN is an honest answer,
   never rounded up to PASS. Until every line passes fresh, the report
   is marked **UNPROVEN** — say so in those words, name the lines that
   are not proven, and do not ask for a ship verdict on an UNPROVEN
   report unless the boss explicitly accepts the gap.

Receipts prove the checkable lines; they do not replace showing the
boss the real thing. A green receipt plus no recording still fails
rule 1 for a visual claim.

## Anti-patterns

- "All tests pass" when the tests never touched the broken flow.
- A beautiful screenshot of a screen that crashes on the next click.
- Cropping out the error, the empty state, or the unfinished corner.
- Reporting a scheduled/published state you did not verify live.
- Editing frozen criteria to match what got built, re-running a check
  until it passes and reporting only the green run, or presenting a
  stale receipt as fresh proof.
- Long feature lists as a substitute for one working demo.

## Invocation contract

This skill is **model-invoked**: the agent applies it on its own,
whenever the situation matches, without waiting to be asked. It must
never summon a user-invoked skill (mock-first, plain-verdict,
launch-gate, ask-boss, setup-bossbook) on its own — user-invoked
skills may call this one, never the reverse. It can suggest, in one
line, that the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, attach the proof to the decision or journal
entry it belongs to, so "why did we ship this?" has an answer months
later. BossBook works fully without crewdiary; attach proof in chat.
