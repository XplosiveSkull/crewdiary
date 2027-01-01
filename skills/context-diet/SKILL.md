---
name: context-diet
description: Use at session start on any project, and whenever the agent is about to re-read a whole codebase to rebuild context. Injects a budget-capped world model (key files, entry points, decisions) instead of the re-perception tax; reports estimated tokens saved, labelled as estimate.
invocation: model
---

# Context Diet — stop paying the re-perception tax

## Hard rules
1. **Model first, grep second.** Start from the crewdiary world model
   (`crewdiary diet <project>`); read files only
   when the model says they matter.
2. **Budget-capped always.** The model fits its token budget or it is
   trimmed — a diet that bloats is just another context dump.
3. **Decisions ride along.** The model carries current decisions and
   scars from the ledger, so lean context never means forgotten orders.
4. **Savings are estimates.** Report chars/4 estimates labelled as
   estimates, never as a measured bill.
5. Update the model when structure changes; stale model = wrong turns.
