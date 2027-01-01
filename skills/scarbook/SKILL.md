---
name: scarbook
description: Use whenever the user corrects the agent — 'never', 'always', 'from now on', 'I told you', Tanglish 'marupadiyum ... vendam', 'solliten' — and before repeating any action a correction touched. Compiles the correction into a trap (test, grep guard, gate hook, standing order) so the mistake cannot repeat. Correct once, never twice.
invocation: model
---

# ScarBook — correct once, never twice

## Hard rules
1. **A correction is an order, not a note.** Detect it (including
   Tanglish: marupadiyum, vendam, ini, solliten, thirumba), then compile it.
2. **Smallest trap that fits:** code pattern → grep guard/lint;
   risky action (publish/push/delete/pay/post) → crewdiary gate hook;
   build/test claim → a test; judgement → standing order + precedent rule.
3. **Replay-prove the trap.** Re-run the original mistake against the
   trap and show it BLOCKED before claiming the scar is installed.
4. **Log the scar** in the crewdiary ledger (`scar_recorded`): what
   happened, the boss's exact words, trap installed, replay proof.
5. **Before acting, check scars** for the action pattern. A firing scar
   stops the action and cites the correction — it never silently obeys
   and never silently ignores.
6. **Scars can be superseded, never deleted.** Boss changed his mind →
   new scar supersedes; history stays append-only.
7. Not every "no" is a scar. One-off choices go to Already Answered;
   scars are for corrections meant to hold.
