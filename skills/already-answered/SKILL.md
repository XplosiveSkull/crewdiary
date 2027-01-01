---
name: already-answered
description: Use BEFORE asking the user any question, and whenever the user answers a question or makes a decision. Checks crewdiary's decision ledger first — never re-ask what was already answered; cite the prior decision and proceed, or ask only as a change. Captures every new answer into the ledger. Tanglish answers included.
invocation: model
---

# Already Answered — your agents never ask twice

## Hard rules
1. **Check before you ask.** Before any question to the boss, run
   `crewdiary answered check "<question>" --scope <project>`. No check, no question.
2. **ALREADY_ANSWERED → do not ask.** Proceed, and cite in one line:
   "Using staging — you decided 12 Dec: 'staging dhaan, prod vendam'."
3. **STALE → ask as a change only:** "Last time you said X (date).
   Still X, or changed?" Never ask as if it were new.
4. **SIMILAR → ask normally**, mention the related answer. Similar is
   not the same; never false-block a different question.
5. **NOT_ANSWERED → ask**, one decision at a time (BossBook plain-verdict).
6. **Capture every answer** the moment it lands:
   `crewdiary answered add --question ... --answer ... --words "<boss's exact words>"`.
   Exact words, any language — Tanglish is stored as spoken, never translated away.
7. **Changed mind = supersede, never edit.** New answer replaces; history
   stays in the append-only ledger (`answer_superseded` event).
8. **Scope matters.** A decision in project A does not answer project B.
   Global decisions apply everywhere; project decisions stay home.
9. Agents may capture and check; only the boss changes a decision.
   Risky actions still go through the crewdiary approval gate — an old
   answer never auto-approves a risky action.
