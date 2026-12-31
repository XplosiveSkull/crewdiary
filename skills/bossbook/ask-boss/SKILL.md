---
name: ask-boss
description: Use when the boss asks a vague question — "what do I do?", "I'm stuck", "where do I start?", "help me decide", "what's next?" — or does not know which BossBook rule applies. Routes the situation to the right BossBook skill and ends in one plain decision with options.
invocation: user
---

# Ask Boss

The boss should never need to know the rule book to use the rule book.
When the question is vague, this skill finds which rule fits, applies
it, and brings back one decision — not a tour of the options.

## When to use

- The boss asks "what do I do?", "I'm stuck", "where do I start?",
  "what's next?", or "help me decide".
- The boss describes a mess — too many things waiting, a build gone
  wrong, an agent that shipped without asking — without naming a rule.
- The boss is new to BossBook and does not know what to ask for.

Invoking this skill can be as plain as asking the vague question out
loud. No command name, no technical words needed from the boss.

## Hard rules

1. **Route, don't lecture.** Never answer with a list of skills and ask
   the boss to pick one. Picking the right rule is the agent's job.
2. **One decision at the end.** Whatever the route, the reply ends in
   exactly one plain decision with two to four options the boss can
   answer in a tap or a word. Everything else is parked, visibly.
3. **Facts before options.** Look at what is actually waiting — pending
   verdicts, the last proof shown, what changed since — before asking.
   Never route from the boss's vague words alone when the real state is
   checkable.
4. **Name the rule you picked, in one line.** "This is a launch
   decision, so I'm stopping before anything goes public." The boss
   learns the system by seeing it work, not by studying it.
5. **A vague question is never approval.** "What do I do?" does not
   authorise publishing, paying, deleting, or sending. If the route
   reaches a risky action, it stops and asks like always.
6. **Recommend, don't just list.** One option is marked as the
   recommendation, with the reason in one plain sentence.

## Routing table

| The boss's situation | Route to | The decision usually is |
|---|---|---|
| "Where do I start?" / new project, new idea | checklist-build, then mock-first | Approve the plan, or change the goal first |
| "How will it look?" / design feels wrong | mock-first + no-slop-design | Approve the mock, or name what fails |
| "It looks cheap / like AI made it" | no-slop-design | Fix the named faults, or rework the direction |
| "Is it done? / Can I tell the client?" | prove-done | Ship on this proof, or hold for the missing piece |
| "Should I publish / post / send / pay?" | launch-gate + ask-before-risky | Go now, or hold — with the exact thing shown |
| "The agent did something without asking" | ask-before-risky | Undo it, keep it, or tighten the standing rule |
| "Too much is waiting on me" | plain-verdict | The single most unblocking decision; rest parked |
| "I don't trust what it's telling me" | prove-done | Show proof now, or mark the claim unproven |
| First time here / nothing set up yet | setup-bossbook | Answer the first setup question |

If two rows fit, take the riskier one first: a pending publish beats a
design question, a broken proof beats a new idea. Say which one you
took and that the other is parked.

## Workflow

1. Read the real state: what is waiting for a verdict, what was last
   shown, what changed since the boss last looked.
2. Match the situation to one row of the routing table. If nothing
   fits, say so plainly and ask the one question that would place it.
3. Apply that skill's rules to the situation — show the mock, run the
   proof, preflight the launch — doing the reversible work yourself.
4. Reply in plain-verdict form: result first, proof or exact artifact,
   limits in one line, then the one decision with options and a
   recommendation.

## What to show the boss

```text
You're not stuck on the build — you're stuck on one verdict.
The update is ready and checked (recording attached, tests 46/46).
One limit: phone approval is untested.
Decision: Publish now (my recommendation — the limit is minor),
or hold until phone approval is tested?
```

## Anti-patterns

- Answering "what do I do?" with a menu of skills or a status dump.
- Five decisions in one message because five things are waiting.
- Routing to the comfortable topic while a risky action sits pending.
- Treating the vague question as a yes and proceeding.
- Asking the boss technical questions to decide the route — check the
  state yourself; ask only what only the boss knows.

## Invocation contract

This skill is **user-invoked**: the boss starts it, even if only by
asking a vague question in plain words. A user-invoked skill may call
model-invoked skills (ask-before-risky, prove-done, no-slop-design,
checklist-build) as part of its work. The reverse never happens: a
model-invoked skill must not summon this router, or any user-invoked
skill, on its own — it can suggest the boss ask, nothing more.
Routing onward to another user-invoked skill (mock-first,
plain-verdict, launch-gate) is fine: the boss started here, so the
boss's word carries through the route.

## crewdiary pairing (optional)

If crewdiary is installed, read the inbox and diary first — the pending
verdicts are usually the real answer to "what do I do?" — and record
the decision the boss makes so the next vague question starts from
fact. BossBook works fully without crewdiary; check the project state
directly instead.
