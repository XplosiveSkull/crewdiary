# BossBook

## Ask. Show. Prove.

**You are the boss. Your AI agents are the crew.**

BossBook is a set of seven installable skills for people who build with
AI agents but do not write code themselves. It does not teach you
programming and it does not turn your agent into an engineering
department. It puts you in the owner's chair: the agent shows before it
ships, asks before it risks, and proves before it claims done.

Built from rules earned the hard way — rejected designs, a publish that
raced ahead of a "show me first", demos that looked ready and were not —
by a non-coder who shipped real Rust apps by managing an AI crew.

## The publish moment

Without BossBook:

```text
You:   Publish the update.
Agent: Done ✅ Published v1.4.
       (No proof shown. You find the broken button from a user.)
```

With BossBook:

```text
You:   Publish the update.
Agent: Ready to publish v1.4 — stopping for your verdict.
       Proof: 20s recording of the real app + tests 46/46.
       Limit: phone approval not tested yet.
       Publish now, or hold?
You:   Publish.
Agent: Live: <link> · v1.4 · verified from a fresh install.
```

## Install — just the rules

With the skills CLI (installs into Claude Code, Codex, Cursor and other
agents that read the Agent Skills format):

```bash
npx skills add XplosiveSkull/crewdiary
```

> Note: the skills CLI discovers skills inside a repo; if it does not
> list the BossBook skills from this repository layout, use the manual
> copy below — it always works.

Manual copy — clone this repo and copy the skill folders you want:

```bash
git clone https://github.com/XplosiveSkull/crewdiary
# Claude Code (personal, all projects):
cp -r crewdiary/skills/bossbook/*/ ~/.claude/skills/
# Codex (personal, all projects):
cp -r crewdiary/skills/bossbook/*/ ~/.agents/skills/
```

Project-only installs go in `.claude/skills/` (Claude Code) or
`.agents/skills/` (Codex) inside the project instead. Check your agent's
docs if a path differs in your version.

## The seven skills

| Skill | The rule it enforces |
|---|---|
| [mock-first](mock-first/SKILL.md) | See it before it's built. Mock, verdict, then code — the mock is the contract. |
| [ask-before-risky](ask-before-risky/SKILL.md) | Publish, pay, delete, send, spend: stop and ask, with the exact thing shown. |
| [prove-done](prove-done/SKILL.md) | No "done" without evidence: recording, screenshot, test receipt, honest limits. |
| [plain-verdict](plain-verdict/SKILL.md) | Result first, plain words, one decision at a time, tappable options. |
| [no-slop-design](no-slop-design/SKILL.md) | The sign-it test: asset library first, real logos, one system, hold below-bar work. |
| [checklist-build](checklist-build/SKILL.md) | PRD first, approval before code, small phases, fresh-install proof before ship. |
| [launch-gate](launch-gate/SKILL.md) | Preflight before anything goes public: destination, privacy scrub, rollback. |

See them in action: [before/after transcripts](examples/before-after.md).
Test whether they change your agent's behaviour: [eval traps](evals/traps.md).

## The full boss system

BossBook is the rule book. It lives inside
[crewdiary](../../README.md), the diary and approval gate where your
agents report what they did, risky actions wait in one inbox for your
verdict, and every decision is remembered — agents can never approve
themselves. Its sibling tappra gives agents hands that click and type,
but stop and ask the boss before Pay, Delete, or Send.

```text
BossBook   the rules   — ask, show, prove
crewdiary  the diary   — report, approve, remember
tappra     the hands   — act, but ask before risky
```

BossBook works on its own, in any agent, with no other install. The
diary just makes your verdicts stick.

## Licence

MIT, same as crewdiary. See [LICENSE](../../LICENSE).
