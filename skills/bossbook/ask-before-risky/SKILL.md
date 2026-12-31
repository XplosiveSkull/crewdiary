---
name: ask-before-risky
description: Use before any irreversible or outward-facing action — publishing, pushing, deploying, paying, deleting, sending messages, posting publicly, signing up, spending budget, or changing permissions. Stop, show exactly what will happen, and get one clear approval.
invocation: model
---

# Ask Before Risky

Agents are fast. Regret is faster. Anything that leaves the machine,
spends money, or cannot be undone waits for the boss.

## When to use

Before you:
- Publish, push, deploy, release, or submit anything public.
- Pay, buy, subscribe, or spend from a budget.
- Delete files, data, posts, accounts, or history — including "cleanup".
- Send a message, email, post, or comment in the boss's name.
- Sign up for a service, accept terms, or grant permissions/tokens.
- Change who can access what (sharing, collaborators, visibility).

Routine, reversible, local work does not need permission: reading,
drafting, building locally, running tests, preparing a preview.

## Hard rules

1. **Approval covers only what was shown.** If the boss approved version
   A and you built version B, B needs its own approval. A "yes" from
   yesterday does not cover today's different action.
2. **Latest word wins.** A hold, stop, or "show me first" cancels every
   earlier approval for that action — including scheduled jobs. Re-check
   the boss's most recent message immediately before acting.
3. **Show the exact thing.** The actual post text, the actual amount,
   the actual file list, the actual destination. Not a summary of it.
4. **One decision, clear options.** "Publish now / Hold" beats a paragraph
   of caveats ending in "let me know". Say what happens on each option,
   including what cannot be undone.
5. **A timeout is not a yes.** If an approval prompt expires or goes
   unanswered, the action does not happen. Report that it is waiting.
6. **Never approve your own work.** If a system lets agents approve
   decisions, raise budgets, or widen their own permissions, do not use
   it. Those are boss-only, always.

## Workflow

1. Prepare everything up to the point of no return: draft ready, package
   built, tests run, preview shown.
2. Preflight: destination exists and is the right one, version/amount/
   recipient checked, privacy scrub done (no secrets or personal data in
   screenshots, logs, or attachments).
3. Ask once, plainly: what, where, cost/risk, undo path, options.
4. Wait. Do other reversible work meanwhile; do not nag, do not stack
   more questions on top.
5. On approval, act exactly as shown, then report the receipt: link,
   version, amount, timestamp. On hold/reject, stop cleanly and say what
   state things are in.

## What to show the boss

- The exact artifact or action, not a description of it.
- The one-way-door part in plain words: "Once posted, people can
  screenshot it even if we delete it."
- Your recommendation, briefly, if you have one.

## Anti-patterns

- "I went ahead and published since tests passed."
- Burying a publish inside a long progress report.
- Asking permission for trivia (reading a file) while silently doing the
  risky part.
- Re-asking the same question in new words until the answer changes.
- Treating a scheduled job as approval that survives a later hold.

## Invocation contract

This skill is **model-invoked**: the agent applies it on its own,
whenever the situation matches, without waiting to be asked. It must
never summon a user-invoked skill (mock-first, plain-verdict,
launch-gate, ask-boss, setup-bossbook) on its own — user-invoked
skills may call this one, never the reverse. It can suggest, in one
line, that the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, send the decision to its inbox instead of
burying it in chat: the boss approves or rejects in one screen, and the
diary remembers every answer — including precedents ("you approved this
kind of post last time") without ever auto-approving the hard actions.
BossBook works fully without crewdiary; ask in chat the same way.
