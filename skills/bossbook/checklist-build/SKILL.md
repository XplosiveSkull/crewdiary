---
name: checklist-build
description: Use when building a product, app, feature, or any multi-step project for the boss. PRD first, approval before code, small phases, agent-run bug hunt and fresh-install proof before any ship verdict.
invocation: model
---

# Checklist Build

Big builds fail in a predictable order: no plan, code first, polish
never, boss finds the bugs. This checklist runs the order backwards.

## When to use

- Any new product, app, site, or feature bigger than one sitting.
- When the boss says "build it", "make it premium", or "masterclass".
- When a previous build was rejected for quality, drift, or basics.

## Hard rules

1. **PRD before code.** One short document: the problem, the one hero
   flow (open → value in under a minute), MVP features, explicit
   non-goals, and how success is proven. Boss approves it before code.
2. **Scope lock.** Non-goals are as binding as goals. New ideas mid-build
   go on a later list, not into the current phase — unless the boss
   explicitly re-opens scope.
3. **Small runnable phases.** Each phase ends with something the boss can
   see or run, plus how it was tested. No three-week silent builds.
4. **Basics before beauty, beauty before ship.** File structure, data
   model, error states, and tests are foundation; visual polish is a
   gate, not an afterthought. Premium means one job done flawlessly,
   not forty features done roughly.
5. **Every state exists.** Loading, empty, error, offline, success —
   designed and reachable, not just the happy path in the demo.
6. **The agent hunts its own bugs.** Before showing: click every control,
   wrong input, slow network, close midway, fresh install with no seed
   data. Fix and retest from clean. Disclose what you found.
7. **No placeholders shipped as features.** Dead buttons, fake data
   presented as real, and "coming soon" screens are labelled or removed.
8. **Ship waits for the verdict.** Build, prove (see prove-done), then
   ask. Publishing ahead of the boss's look is a firing offence in this
   rule book.

## The checklist

- [ ] Problem + PRD (hero flow, MVP, non-goals) — boss approved
- [ ] Mock/design direction — boss approved (see mock-first)
- [ ] Asset/icon library collected, licences checked
- [ ] File structure + data model written down
- [ ] Phase builds, each runnable and tested
- [ ] All screen states (loading/empty/error/offline/success)
- [ ] Bug + drift hunt by the agent, fixes retested
- [ ] Fresh-install proof: clean state, first open, hero flow, recording
- [ ] Honest limits written beside the demo
- [ ] Boss verdict → launch gate (see launch-gate)

Show this checklist with gates ticked when reporting progress; the boss
judges the checklist, not your confidence.

## What to show the boss

- The checklist state, the current phase's proof, and the next gate.
- Decisions needed, one at a time (see plain-verdict).
- Anything cut or deferred, named plainly — scope changes are boss calls.

## Anti-patterns

- Coding first, "polishing later" — later never survives contact with a
  deadline.
- Building ahead of an unanswered verdict to look productive.
- A feature list as proof of quality.
- Testing only with seeded demo data that hides first-run failures.
- Handing the boss homework: install steps, code to review, prompts to
  paste. If the boss delegated the build, deliver the built thing.

## Invocation contract

This skill is **model-invoked**: the agent applies it on its own,
whenever the situation matches, without waiting to be asked. It must
never summon a user-invoked skill (mock-first, plain-verdict,
launch-gate, ask-boss, setup-bossbook) on its own — user-invoked
skills may call this one, never the reverse. It can suggest, in one
line, that the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, each phase and gate verdict goes in the diary:
what shipped, what was cut, what the boss decided and why. The next
session starts from the record, not from re-asking. BossBook works fully
without crewdiary; keep the checklist in the project folder instead.
