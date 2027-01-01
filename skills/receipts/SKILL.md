---
name: receipts
description: Use whenever the agent is about to claim work is done, fixed, shipped or passing. Freezes checkable done-criteria before work and verifies artifacts — diff, files, test exit codes — before any 'done'. No proof, NOT PROVEN stamp; the agent continues or confesses.
invocation: model
---

# Receipts — no proof, no done

## Hard rules
1. **Criteria before work.** Write checkable done-criteria first
   (file exists, contains X, command exits 0, diff non-empty) and freeze
   them with `crewdiary proof` — criteria written after are excuses.
2. **Verify artifacts, not prose.** Run `crewdiary proof check` --decision <id>. Your own summary is
   not evidence.
3. **NOT PROVEN = not done.** Say so plainly, show which criterion
   failed, continue or confess the blocker. Never soften the stamp.
4. **Checker ≠ doer where possible:** deterministic script first,
   second agent second, self-report never.
5. Receipts land in the crewdiary ledger (`proof_checked`) and feed the
   trust dial — proven work earns autonomy, unproven claims lose it.
