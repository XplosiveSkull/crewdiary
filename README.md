<p align="center"><img src="assets/crewdiary-logo-512.png" alt="crewdiary logo" width="144"></p>

# Crewdiary

## Agents write the diary. They can never approve themselves.

Risky moves stop and wait for your verdict. You approve or reject in one screen — agents cannot approve their own decisions, raise their own budget, or promote themselves.

<p align="center">
<a href="https://crates.io/crates/crewdiary"><img alt="crates.io version" src="https://img.shields.io/crates/v/crewdiary.svg"></a>
<a href="https://crates.io/crates/crewdiary"><img alt="crates.io downloads" src="https://img.shields.io/crates/d/crewdiary.svg"></a>
<a href="https://github.com/XplosiveSkull/crewdiary"><img alt="GitHub repository" src="https://img.shields.io/badge/GitHub-XplosiveSkull%2Fcrewdiary-black"></a>
<a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-blue"></a>
</p>

## Install — pick your door

**Door A — paste one prompt (easiest, non-coders).** Give the setup
prompt below to your agent; it installs and connects everything, then
shows you a test approval to decide. You never touch a terminal.

**Door B — one command.** If you have Node (most agent users do):

```sh
npx crewdiary setup
```

That downloads the ready-made app, finds your agents, connects them,
gives them the rule book, and proves the approval step — one confirm,
one undo command. *(npm package lands with the 0.14.0 release.)*

**Door C — download the app.** Ready-made Windows (.exe zip), macOS
and Linux builds on
[GitHub Releases](https://github.com/XplosiveSkull/crewdiary/releases)
— unzip, run `crewdiary setup`. *(Binaries land with the 0.14.0
release; unsigned for now, so Windows/macOS may show a warning.)*

**Door D — developers.** `cargo install crewdiary` ·
[crates.io](https://crates.io/crates/crewdiary)

## One system, three parts

- **BossBook — the rules.** Nine installable skills for non-coders
  who manage AI agents like a crew: ask-boss router, mock first, ask
  before risky, prove done. `crewdiary setup` installs them for you,
  or grab just the rules: `npx skills add XplosiveSkull/crewdiary`
  ([BossBook README](skills/bossbook/README.md)).
- **crewdiary — the diary + gate.** Agents report, risky actions wait
  for your verdict (computer or paired phone), every decision is
  remembered in a hash-chained, tamper-evident diary. "Done" must
  carry proof receipts against frozen criteria, or it reads UNPROVEN.
  Approval asks expire fail-closed: silence blocks, never approves.
- **crewdiary hands — the hands.** Clicks and types for you; pay,
  delete, send and publish always stop in your Decision Inbox first.
  *(v0.14 drives a mock desktop — real desktop driver is next; the
  gate is real.)*

**Ask. Show. Prove.**

## See it

![crewdiary demo — approve, reject, journal, planner, crew, report](https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/demo.svg)

![Decision inbox — two decisions waiting on you](https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/screenshot-decide.svg)

![Crew boss view — autonomy, trust dial, connect your crew](https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/screenshot-crew.svg)

*Real app, generic demo data. Your diary never leaves your machine.*

Built for the solo builder running 3+ AI agents daily. Not a chat app,
not a tunnel, not a calendar replacement, not another Linear: a
journal + planner + drag-drop crew board you and your AI team maintain
together, so you always know who did what, who is blocked, and what
needs your verdict.

**Report. Ask. Remember.** Every agent you run reports into one local
ledger, asks before it acts beyond its leash, and briefs you each
morning. Agents can't approve their own decisions, raise their own
budget, or promote themselves — those are human-only, enforced in code.
You don't manage tasks anymore. You manage a crew.

Crewdiary is a local-first command centre for a human who works with
AI agents: a Morning Brief, a Decision Inbox, an append-only Agent
Ledger, budgets, and a daily journal your crew writes for you — in one
lightweight Rust binary. No Electron, no database server, no account,
zero external network. Your machine, your diary.

```
☀ Good morning — Morning Brief  Wednesday, 31 December 2026
────────────────────────────────────────────────────────────

⏳ WAITING ON YOU (2)
   #3 [HIGH] Approve the example release plan? — muse (waiting 7h)
       Example plan is ready for your review.
       options: approve | changes first
   #4 [normal] Publish the 0.13.2 polish release? — claude-code (waiting 6h)
       Logo fixed, README aligned, tests green.
       options: publish | wait | changes first

📅 TODAY
   ○ 08:30  Morning brief + clear decision inbox [you]
   ○ 13:46  Example status check [muse]
   ○ 15:00  Journal + weekly review [claude-code]
   ○ 19:00  Review example plan [you]

▶ RUNNING NOW (1)
   #6 muse — Example background watch (38m)

🌙 YESTERDAY
   3 done · 1 failed · 1 blocked · 2248000 tokens · $6.26 · 2 decisions made
   Journal: draft  →  crewdiary journal show, then approve
```

## Install with your agent — paste one prompt

**Paste one prompt. Your agent sets up its own boss.** Copy this into
Claude Code, Codex, OpenCode or any agent with a shell
(same text: `crewdiary setup-prompt`):

```text
Set up crewdiary for me, end to end. crewdiary is my local-first diary + boss gate for AI agents: you report to it, risky actions wait for my approval, and the diary remembers every answer.

PRIVACY FIRST (so you can answer if I ask): crewdiary is fully local. No account, no cloud, no telemetry, zero network by default. My diary lives on this machine in ~/.crewdiary. Nothing is uploaded.

RULES YOU MUST FOLLOW:
- Never approve your own decisions. Approving is my job, always.
- Never edit standing orders / guidance. You read them; only I write them.
- Never put a key, token or password in this chat, in a command, or in shell history. If a login is needed, give me the link and I do it myself.
- Stop and ask me before any publish, push, deploy, delete or spend during setup.
- If a step fails, diagnose it, fix what is safe, and tell me plainly what is still open. Do not fake success.

STEPS:
1. Install crewdiary, easiest first: if `crewdiary --version` already works, keep it. Else if Node is present, use `npx crewdiary` for every crewdiary command below. Else if cargo is present, `cargo install crewdiary`. If none work, tell me plainly and stop — do not install toolchains without asking.
2. Run `crewdiary setup --yes` (or `npx crewdiary setup --yes`). One command does everything: detects my agents (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse), connects each one with backups, installs the BossBook rule book (7 boss skills: mock-first, ask-before-risky, prove-done, plain-verdict, no-slop-design, checklist-build, launch-gate) into each agent that has a skills folder, and writes a setup manifest (`crewdiary setup --undo` reverses all of it).
3. Run `crewdiary doctor` and show me the result.
4. Prove the gate: the setup ends with a test decision waiting in my inbox. Show me it with `crewdiary inbox` and let ME approve or reject it (`crewdiary decide <id> approve`). Do not decide it yourself.
5. Read `crewdiary guidance show` and `crewdiary brief`, then report back in plain words: which agents are connected, which are gate-capable vs report-only, what is waiting for me, and anything still open.

From then on, every session: log run-start, claim tasks before working them (`crewdiary log claim --agent <you> --task <id>`), hand over with tried/failed/next when you release or get stuck, and ask via `crewdiary log decision` instead of guessing.
```

Or do it yourself in one command: `crewdiary setup` detects every
installed agent, connects them all (config backups first, manifest
written, `crewdiary setup --undo` reverses it), installs the
crewdiary skill/instructions, runs doctor, and ends with a test gate
waiting for your verdict. Gate-capable agents (Claude Code, Codex,
OpenCode) get a real blocking hook; the rest are honestly labelled
report-only.

### Claims, handovers, pairing (0.13)

- **Claim lease:** agents claim tasks before working them —
  `crewdiary log claim --agent codex --task 3` (45-minute lease,
  heartbeat with `log continue`, expiry auto-releases, first claim
  wins atomically). Board + brief show holder + countdown. Only the
  boss can force-release: `crewdiary task force-release 3`.
- **Handover packet:** release/stuck requires tried/failed/next; the
  packet is pinned to the git commit + SHA-256, and delivered / seen /
  decided are tracked as separate states. The next claimer reads it
  first.
- **QR pairing:** `crewdiary pair` prints a QR + URL + short code for
  a phone or second machine. Report-only by default; the boss flips
  scope with `crewdiary pair scope <id> decide`, revokes with
  `crewdiary pair revoke <id>`. Hub mode is LAN/Tailscale only — the
  boss machine must be awake, there is no cloud relay.
- **Secret guard:** agent-written notes, decisions and handovers are
  scanned for key shapes before they enter the ledger; a hit blocks
  and stores nothing. A safety net, not a guarantee.

## The loop

```
Plan → agents execute → ledger records → journal auto-writes
  ↑                                            ↓
  └──────────── weekly review ←────────────────┘
```

Every feature serves this loop. Planners manage *your* tasks. Agent
dashboards watch *their* internals. Crewdiary sits where you sit: one screen
for your day and your crew — what's waiting on you, what's running, what got
done, what it cost.

## Quickstart (60 seconds)

```sh
cargo install crewdiary        # or: cargo build --release (single binary)

crewdiary demo seed              # a realistic crew story, instantly
crewdiary app                    # Paper Ledger app: decide queue, crew board, journal (accent picker)
crewdiary brief                  # your Morning Brief
crewdiary brief --html brief.html  # single-file offline dashboard
crewdiary inbox                  # decisions waiting on you
crewdiary decide 3 approve       # unblock an agent
crewdiary journal show           # yesterday's diary, written by the crew
```

## Connect your crew — set once, the diary maintains itself

```sh
crewdiary connect                 # wizard: what's detected, what's connected
crewdiary connect add claude-code # or muse | hermes | codex | opencode |
                                  # cursor | gemini | generic
crewdiary connect test claude-code
crewdiary daemon start            # keeps tracking even if app/widget closes
crewdiary link add ics ~/calendar.ics   # your calendar/todo/notes, read-only
```

Link each agent **once** (paste one snippet). From then on it logs its
own day automatically — run-start + its own task list at session start,
notes/decisions during work, run-end summary at the end — and the
daemon drafts the journal at day end. You just read the Morning Brief
and answer decisions. Agents can never approve their own decisions or
raise autonomy/budget; tokens are hashed and revocable
(`crewdiary connect revoke <agent>`). Full guide + threat model:
[docs/CONNECT.md](docs/CONNECT.md).

### Auto-log hooks: agents write the journal, risky actions stop for you

No chat, no terminal, no model proxy, no tunnelling — agents keep
their own brains and auto-log structured entries (did / decided /
blocked / spent) to the journal. Manual logging is the death of a
diary, so hooks write it. Paste the hook config once
(`crewdiary connect add claude-code|codex|opencode` prints it) and:

- sessions + tool use auto-log to the diary;
- **risky actions** (publish / deploy / delete / spend / push…) **block**
  until you approve in the app/inbox — reject or timeout = blocked
  (exit 2, reason told to the agent);
- the app shows a **JOURNAL LIVE** feed, a 3-column drag-drop crew
  board, and a decision journal (why each call was made) as it happens.

Gate-capable: Claude Code, Codex (Bash today), OpenCode (plugin).
Report-only: Muse (closed), generic webhook, MCP agents — labelled
honestly in every snippet. Patterns + timeout: `crewdiary gate`.
Full guide + limits: [docs/HOOKS.md](docs/HOOKS.md).

Wire up a real agent manually — it only needs five verbs:

```sh
crewdiary agent add claude-code
crewdiary agent set-budget claude-code --tokens 5000000 --money 10

# agent side (from scripts, hooks, or an MCP wrapper):
RUN=$(crewdiary log run-start --agent claude-code --project myapp --title "Fix login bug")
crewdiary log decision --agent claude-code --title "Ship the fix?" \
    --context "tests green, diff is 12 lines" --options "ship|wait" --urgency high
crewdiary log run-end --run $RUN --status done --summary "login fixed" --tokens 84000 --cost 0.31
crewdiary budget check --agent claude-code   # exit 2 if over budget
```

## What you get

- **Morning Brief** — waiting on you, today, running now, yesterday, budget
  warnings. Terminal, `--json`, or a screenshot-worthy single-file HTML
  dashboard (dark theme, zero external assets, works offline).
- **Decision Inbox** — agents ask instead of guessing. Every question and
  your answer is permanent, searchable history. This Decision Memory is the
  asset that compounds.
- **Agent Ledger** — append-only event log of every run, decision, and note.
  Corrections are new events; history is never rewritten.
- **Auto-journal** — each day's Markdown diary drafted deterministically from
  the ledger: what the crew did, decisions you made, notes, tomorrow.
  You edit and approve; approved entries are never overwritten.
- **Autonomy dial** — per agent: **Watch** (acts, only reports), **Ask**
  (requests decisions before consequential actions), **Auto** (acts within
  guardrails + budget). Plus daily token/money budget caps.
- **Standing guidance** — write your rules once in `guidance.md`; every agent
  reads them at session start (`crewdiary guidance show`).
- **Weekly review + report card** — `crewdiary review` (what the crew did,
  spent, decided) and `crewdiary report` (success rate + cost per agent).
- **Brain dump** — `crewdiary dump "call studio tomorrow 18:30"` captures a
  thought in plain words straight into your plan. Day Score, streak, week
  strip and Ledger Pixels keep the whole picture on one calm screen.
- **Recurring jobs** — `crewdiary job add --agent muse --title "Morning scan"
  --cadence weekdays --at 08:00`, `job list --due`, per-job token caps.
- **Decision Memory** — the inbox surfaces how you answered similar questions
  before, so routine calls get faster.
- **Doctor + backup** — `crewdiary doctor` health check; `crewdiary export
  backup.json` single-file backup, `import` into a fresh home.
- **Boss view + assignments** — every agent's brief in one place (did /
  doing / blocked / waiting on you / open tasks). Assign from one place:
  `crewdiary assign codex "Fix login bug" --priority high`, then
  `crewdiary task list|reassign|reschedule|priority|cancel` to adjust the
  plan around your schedule. Agents pick assignments up in their task list.
- **Your schedule + reminders** — `crewdiary schedule add "09:00 dentist"`;
  brief and widget surface what's coming up, the daemon logs a reminder
  30 minutes before. Desktop pop-ups opt-in: `crewdiary notify on`
  (notify-send/osascript/PowerShell, local only).
- **Live widget** — `crewdiary widget` writes a compact Sky Glass card
  (Day Score, waiting decisions, running agents, today, streak) that
  refreshes itself; `--watch` keeps its data live, `--serve` hosts it on
  127.0.0.1 only, `--term` is a live terminal card. Pin it on your
  taskbar/home screen: see `docs/WIDGET.md`.
- **Phone companion** — `crewdiary mobile pair` + `mobile serve --lan`:
  installable Sky Glass PWA on your home screen, paired by 6-digit code,
  read-only by default (`--allow-decide` is your explicit choice),
  revocable devices, web notifications. See `docs/MOBILE.md`.
- **Remote agents (advanced, off by default)** — loopback webhook with
  per-agent token, rate limited, audit-logged, agent-safe verbs only.
  crewdiary is not a tunnel; exposing it is your explicit choice.
- **Voice dump** — `crewdiary dump --voice note.m4a` or
  `voice watch ~/voice-notes`: local transcription (whisper/vosk/your
  command), never cloud, lands in the plan. See `docs/VOICE.md`.
- **Team mode** — `crewdiary team add priya --role member`: boss/admin/
  member/viewer, own-agent permissions, full audit of who did what.
  Single-boss default unchanged. See `docs/TEAM.md`.

## Safety story

- **Local-first, yours only.** A fresh install starts empty: no bundled
  user data, no pre-seeded agents or journal. SQLite + Markdown live in
  `~/.crewdiary` (override with `CREWDIARY_HOME`). No telemetry, accounts,
  sync or update pings, and no network by default. Local app/widget servers
  bind to loopback; LAN phone access and tunnels are explicit opt-ins.
  Example data appears only if you run `crewdiary demo seed` yourself, and
  it is labelled demo data.
- **Agents can't promote themselves.** The agent-facing surface is only
  `log` + `budget check` + reading guidance. Approving decisions, changing
  autonomy, and raising budgets are human-only commands — enforced in code,
  covered by tests.
- **Append-only.** The ledger has no update/delete path. What happened,
  happened.
- **No lock-in.** Your journal is plain Markdown files; your data is a
  SQLite database you own.

## Status

**0.13.3** — current release on [crates.io](https://crates.io/crates/crewdiary)
and [GitHub](https://github.com/XplosiveSkull/crewdiary): setup prompt +
one-command setup, claim leases, handover packets, QR pairing, secret
guard, precedent engine, standing orders, panic freeze, trust dial,
hook gate, drag-drop crew board, decision journal. tests green,
clippy-clean. History: [CHANGELOG.md](CHANGELOG.md) · Next:
[docs/ROADMAP.md](docs/ROADMAP.md).


## Credits

Created and maintained by **[XplosiveSkull](https://github.com/XplosiveSkull)** — the boss behind the crew. Crewdiary was built in the open with an AI crew, under one rule that became the product itself: agents write the diary, ask before risky moves, and can never approve themselves.

## Contributing

Issues and pull requests welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).
Note: font/logo binaries are stored as `.b64` text in this repo and
decoded by `build.rs` at compile time, so a plain `cargo build` from a
clone just works.

## Licence

[MIT](LICENSE). Free and open source.

## Migration from the "Foreman" codename

crewdiary was developed under the working codename *Foreman* and renamed
on 2026-12-25 (the old name was already taken). If you ran the codename
build, move `~/.foreman` to `~/.crewdiary` and rename `foreman.db` inside
it to `crewdiary.db`. The `FOREMAN_HOME` environment variable is still
honoured as a fallback for `CREWDIARY_HOME`.
