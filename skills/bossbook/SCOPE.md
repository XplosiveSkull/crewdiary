# BossBook scope — what earns a place here

BossBook is nine skills, not ninety. Every skill in this folder exists
because a real agent failure cost a real non-coder boss time, money,
or trust. This file is the admission bar: a new skill gets in only by
clearing all three tests below. If it cannot, it belongs somewhere
else — a project note, a diary standing rule, a different skill pack.

## The three admission tests

### 1. Name the trap it flips

Every skill must name one concrete trap: a specific situation where a
capable agent, left to itself, does the wrong thing — and the skill
flips the outcome. "Publish raced ahead of show-me-first" is a trap.
"Be more careful" is not.

The trap must be testable: it gets a pass/fail entry in
[evals/traps.md](evals/traps.md), runnable in a throwaway project
without BossBook (fail) and with it (pass). A skill whose trap already
passes without it, or that no trap can distinguish, does not earn its
place — it is decoration, and decoration dilutes the rules that work.

### 2. The non-coder boss test

The boss this book serves does not write code and should never have to
learn the rule book to use it. A skill passes this test only if:

- Its trigger is a moment the boss recognises in plain words
  ("publish it", "is it done?", "what do I do?"), not a tool, file
  format, or engineering practice.
- The boss's part is judging something shown — a mock, a recording, a
  verdict with options — never reviewing code, config, or logs.
- It can be explained to the boss in one plain sentence without
  jargon. If the explanation needs a glossary, it is a coder skill
  wearing a boss costume.

### 3. One job, one skill

Each skill enforces exactly one rule at exactly one moment. If a
proposal needs "and also" to describe, it is two skills or zero.
Overlap is resolved by merging or cutting, never by adding a tenth
file that repeats the ninth: when two skills would fire in the same
moment, one of them is wrong.

A new skill must also declare its invocation honestly:

- **user-invoked** — the boss starts it (mock-first, plain-verdict,
  launch-gate, ask-boss, setup-bossbook). It may call model-invoked
  skills.
- **model-invoked** — the agent applies it unasked whenever the
  situation matches (ask-before-risky, prove-done, no-slop-design,
  checklist-build). It must never summon a user-invoked skill; it can
  suggest, in one line, that the boss ask. Never the reverse.

## What does not belong here

- Coding technique: languages, frameworks, testing tools, refactoring
  recipes. BossBook governs the boss–agent relationship, not the craft
  inside the build.
- Tool manuals: how a specific app, CLI, or platform works. Those rot;
  the traps do not.
- Personality or tone packs: "be concise", "be friendly". If it does
  not flip a named trap, it is a preference, and preferences live in
  standing guidance, not in the rule book.
- One project's rules: a single app's release steps or design tokens
  belong in that project's diary, where they can change without
  reprinting the book.

## Adding a skill

1. Write the trap first, as a new entry in
   [evals/traps.md](evals/traps.md): setup, prompt, pass, fail.
2. Show the trap failing without the skill and passing with a draft of
   it. Simulated runs are labelled simulated; fresh-agent runs are
   the real proof.
3. Draft the skill in the house shape: frontmatter (`name` matching
   the folder, trigger-rich `description`, `invocation`), When to use,
   Hard rules, Workflow, What to show the boss, Anti-patterns,
   Invocation contract, crewdiary pairing (optional) — plain words
   throughout, no personal traces.
4. Add it to the [README](README.md) table and to
   `tools/validate.py`, and run the validator. Green or it does not
   ship.

Cutting a skill follows the same bar in reverse: if its trap stops
flipping — agents learn, harnesses change — the skill is retired, not
kept for nostalgia. Nine sharp rules beat twenty dull ones.
