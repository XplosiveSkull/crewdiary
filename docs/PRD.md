# crewdiary — Product Requirements

> **Promise: You are the boss. Your agents are the crew. Report. Ask. Remember.**
>
> One repo, one crate, one install. Primary install path (target):
> `npx crewdiary setup`. See "Honest status" — not every door is published yet.

## Honest status (read first)

| Capability | State |
|---|---|
| Diary, Decision Inbox, approval gate, hooks, BossBook core skills, phone PWA | Live in published crates.io releases (README records 0.13.3 as current published) |
| BossBook router + setup skills (9 skills total in `skills/bossbook/`: 7 core + `ask-boss` + `setup-bossbook`) | In repo; setup/README copy may still say "7" until the integrator aligns it |
| Proof receipts, frozen criteria, hash-chained ledger, fail-closed expiry | In repo (Trust Core work, Cargo version ahead of published); not a published claim until released |
| `npx crewdiary setup`, downloadable binaries | **Coming, not yet published.** Packaging exists in `packaging/`; do not market as live until the npm package and release binaries actually resolve |
| crewdiary hands (click/type) | **Mock desktop driver.** The risk gate and Decision Inbox verdict are real; real OS drivers (Linux AT-SPI, Windows UIA, macOS AX) are roadmap Phase 7 |
| Phone verdict | Installable PWA over LAN/Tailscale, boss machine awake. **No cloud push, no relay.** Read-only by default; deciding is an explicit boss choice |
| Telemetry / accounts / cloud sync | None. By design, permanently (see Non-goals) |

## Problem

A non-coder running several AI agents has no boss's chair:

1. **Agents act or stall.** Risky moves (publish, delete, spend, send) either
   happen without a human verdict, or the agent stops and asks in a chat
   thread that scrolls away. There is no single inbox of "waiting on you".
2. **"Done" is a claim.** Agents report completion in prose. Nothing binds
   the claim to a check that actually ran, so fake-done is discovered late.
3. **Nothing is remembered.** Yesterday's verdict ("never deploy on Friday")
   is re-asked tomorrow. Each agent session starts with amnesia about the
   boss's past decisions.
4. **No diary.** Work is scattered across tools. The human cannot answer
   "who did what, who is blocked, what needs me?" in one screen.
5. **Setup is coder-shaped.** Wiring hooks, tokens and rules per agent tool
   assumes terminal fluency the target user does not have.

Existing tools split the problem: approval firewalls don't keep a diary,
memory engines don't gate actions, task managers track the human's tasks
(not the crew's), and skills packs have no enforcement or record. crewdiary's
bet is the combined loop in boss language, local-first.

## Primary user — the non-coder boss

- Runs 2+ AI agents (coding or general) most days; directs, does not code.
- Judges by seeing: mock/preview first, plain words, one decision at a time.
- Cares about outcomes and risk, not internals: "Is it done? Prove it.
  What do you need from me?"
- Will not maintain config files, read stack traces, or babysit a daemon.
- Owns one main machine; phone is the verdict remote, not a second desk.

Secondary users: solo developers who want the same gate + diary for their
own agents; small teams later (team mode exists locally; single-boss is the
default and the design centre).

## Jobs to be done

1. **When** an agent wants to do something risky, **I want** it to stop and
   ask me in one place, in plain words, **so** nothing irreversible happens
   without my verdict.
2. **When** an agent says "done", **I want** proof attached (a check that
   ran, with a result I can trust), **so** I don't re-verify by hand.
3. **When** I start my day, **I want** one brief — waiting on me, running
   now, yesterday, today — **so** I can run the crew in minutes.
4. **When** I answer a question once, **I want** the crew to remember it as
   precedent/standing order, **so** I'm interrupted less over time, never
   more.
5. **When** I'm away from my desk, **I want** to give verdicts from my
   phone, **so** the crew doesn't stall — without my diary leaving my
   machine.
6. **When** I set this up, **I want** one command (or one pasted prompt to
   my agent) and a test verdict to prove it works, **so** I never touch
   config.

## The loop (every feature must serve it)

```
Plan → agents execute → Report (ledger) → Ask (gate) → verdict
  ↑                                                    ↓
  └──────── Remember (precedent, journal, review) ─────┘
```

Modules serving the loop: diary + approval gate, BossBook skills (the rule
book agents follow), hands (click/type, gated), phone verdict PWA, proof
receipts, hash-chained ledger, precedent / trust dial / standing orders,
hooks (agents auto-report; risky tool calls block).

## Principles

1. **Agents can never approve themselves** — nor raise their own autonomy,
   budget, or edit standing orders. Human-only actions, enforced in code,
   covered by tests.
2. **Fail closed.** Silence, timeout, or expiry never approves. An expired
   ask is blocked, and the diary records it.
3. **Proof over prose.** "Done" needs a receipt or is labelled UNPROVEN.
   UNKNOWN is an honest verdict; never force a fake binary.
4. **Local-first, no telemetry.** SQLite + Markdown on the boss's machine.
   No account, no cloud, no update pings. LAN/Tailscale phone access and
   tunnels are explicit opt-ins.
5. **Append-only memory.** History is never edited or deleted by the app;
   corrections are new entries. The ledger is hash-chained so tampering is
   detectable.
6. **Plain language.** Boss-facing text names the decision and the cost,
   not the mechanism. Jargon is a bug.
7. **One install, one system.** Diary, gate, BossBook and hands ship as one
   repo/crate/install — not four products to wire together.
8. **Honest labels.** Mock vs real, gate-capable vs report-only, coming vs
   live — stated wherever the user meets it.
9. **Interrupt less over time.** Precedent and standing orders convert
   repeat verdicts into boss-set rules; every automatic verdict is logged
   and reversible.

## Success metrics

Measured locally / in beta only — the product ships **no telemetry**, so
these come from opt-in local reports the user chooses to share (see
[BETA.md](BETA.md)) and from public signals (downloads, stars, issues).

| Metric | Definition | Target |
|---|---|---|
| Activation | Time from starting setup to first real verdict given (test gate counts if user-decided) | Median **< 60s** of boss effort; ≥80% of beta users reach first verdict in session 1 |
| Setup success | Setup completes with ≥1 agent connected + doctor green, no manual config edits | ≥90% first try in beta |
| Retention | Bosses giving ≥1 verdict in a week, week over week (opt-in local count) | ≥50% of activated beta users still verdicting in week 4 |
| Trust: interruptions saved | Asks resolved by precedent/standing order instead of interrupting, as share of all asks; plus repeat-question rate | Rising share over 4 weeks; repeat identical asks → near zero |
| Trust: gate integrity | Risky actions executed without verdict / self-approvals | **Zero.** Any occurrence is a sev-1 bug |
| Proof rate | "Done" reports carrying a fresh passing receipt ÷ all "done" reports | ≥80% for connected gate-capable agents; UNPROVEN always labelled |
| Verdict latency | Median time an ask waits for the boss | Falling after phone pairing; no target that pressures auto-approve |
| Diary completeness | Agent sessions with run-start + run-end in ledger ÷ sessions detected | ≥95% for hook-connected agents |

Guardrails: never optimise verdict latency or interruptions-saved by
weakening the gate; never count a simulated/mock result as proof; report
sample sizes with every beta number.

## Non-goals

- **Not a chat app, orchestrator, or model router.** Agents keep their own
  brains and tools; crewdiary is the diary + gate around them.
- **Not a cloud product.** No accounts, hosted dashboard, cloud sync, or
  cloud push relay. If it needs a server we run, it doesn't ship.
- **Not a generic task manager / calendar replacement.** Planning exists
  only to serve the crew loop.
- **Not a tunnel.** Exposing the webhook is the user's explicit choice with
  their own relay; crewdiary never opens a public port itself.
- **No telemetry, ever** — including "anonymous" usage analytics.
- **No silent auto-approval.** Automation only via boss-written standing
  orders/precedent, always logged, always reversible.
- **No app-store native app** before the PWA + desktop installers prove
  demand (see [ROADMAP.md](ROADMAP.md)).

## Key requirements (summary)

- Setup: one command / one pasted prompt; detects agents, backs up configs,
  installs BossBook, ends with a test verdict; one undo command.
- Gate: risky verbs block until verdict; expiry fail-closed (high 4h /
  normal 24h / low 72h defaults); panic freeze stops everything.
- Proof: criteria frozen at approval; receipts `{command, exit, output
  hash, epoch}`; stale/failing ⇒ UNPROVEN.
- Memory: precedent recall with "why this applied" receipt; standing
  orders boss-written; trust dial per agent (Watch / Ask / Auto).
- Surfaces: desktop app, CLI, phone PWA, statusline (roadmap), Morning
  Brief. Decisions first on every surface.
- Hands: snapshot-scoped element refs; approval binds to the element;
  layout shift ⇒ nothing is clicked (Phase 2 contract; mock driver today).
