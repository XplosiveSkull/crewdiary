<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/assets/brand/banner.svg" alt="crewdiary — You are the boss. Your agents are the crew." width="100%">
</p>

<p align="center">
  <strong>Your AI agents report to you, ask before risky moves, prove done, and remember every verdict.</strong><br>
  A local-first GUI diary + approval gate for people who manage agents — coders and non-coders alike.<br>
  <strong>One app · 4 tools · 21 provider presets · 14 skills · 1 boss.</strong><br>
  Through the gate, agents cannot approve their own decisions — that rule is enforced in code, not in a prompt. (Trust boundary, honestly stated: crewdiary gates cooperative agents; it is not a sandbox against a same-user shell. See <a href="#trust-boundary--read-this">Trust boundary</a>.)
</p>

<p align="center">
  <a href="https://crates.io/crates/crewdiary"><img alt="crates.io version" src="https://img.shields.io/crates/v/crewdiary.svg?style=flat-square"></a>
  <a href="https://crates.io/crates/crewdiary"><img alt="crates.io downloads" src="https://img.shields.io/crates/d/crewdiary.svg?style=flat-square"></a>
  <a href="https://github.com/XplosiveSkull/crewdiary/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/XplosiveSkull/crewdiary/ci.yml?branch=main&style=flat-square&label=CI"></a>
  <a href="https://github.com/XplosiveSkull/crewdiary/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/XplosiveSkull/crewdiary?style=flat-square"></a>
  <a href="https://github.com/XplosiveSkull/crewdiary/blob/main/LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-blue?style=flat-square"></a>
  <img alt="Rust, single binary" src="https://img.shields.io/badge/Rust-single%20binary-orange?style=flat-square">
  <img alt="Local-first, no account" src="https://img.shields.io/badge/local--first-no%20account%2C%20no%20telemetry-22C55E?style=flat-square">
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/gui-decide.png" alt="crewdiary GUI — Decide screen: three decisions waiting, standing orders, crew status" width="100%">
</p>

<p align="center"><em>The boss screen. Decisions wait for you, standing orders guard the crew, nothing moves without your verdict.<br>Real app, generic demo data.</em></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/phone-verdict.png" alt="Phone verdict — decisions waiting with proof status, expiry countdown, one-tap Approve / Reject" width="280">
  &nbsp;&nbsp;
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/gui-phone.png" alt="crewdiary on phone — decisions waiting, approve from anywhere" width="280">
</p>

<p align="center"><em>A risky action stops. You decide from your phone. The diary remembers.</em></p>

## Install — pick your door

**Door 0 · The standalone app (boss door, zero terminal).**
Download the crewdiary app for Windows (.exe), macOS (.dmg) or Linux
(AppImage/.deb) from [Releases](https://github.com/XplosiveSkull/crewdiary/releases),
double-click, and you are the boss: native window, tray icon with
pending-verdict count, notifications when a decision waits, first-run
welcome that connects your agents for you. No terminal anywhere.
**v0.25.0 installers are live now** — Windows, macOS (Apple silicon
+ Intel) and Linux, on the
[v0.25.0 release](https://github.com/XplosiveSkull/crewdiary/releases/tag/v0.25.0).
*(Unsigned for now, so SmartScreen/Gatekeeper may warn until the
Microsoft Store / signing route lands.)*

**Door 1 · Paste one prompt (agent door).**
Give this to Claude Code, Codex, OpenCode, or any agent with a shell.
It installs crewdiary, connects itself, and brings you a test approval
to decide. You never touch a terminal.

```text
Set up crewdiary for me, end to end. crewdiary is my local-first diary +
boss gate for AI agents: you report to it, risky actions wait for my
approval, and the diary remembers every answer.

PRIVACY FIRST: crewdiary is fully local. No account, no cloud, no
telemetry. My diary lives on this machine in ~/.crewdiary.

RULES: never approve your own decisions — approving is my job. Never
edit my standing orders. Never put a key or password in chat or a
command. Stop and ask before any publish, push, deploy, delete or
spend during setup. If a step fails, say so plainly — never fake success.

STEPS: 1) Install: `cargo install crewdiary` if cargo exists (or keep
an existing `crewdiary --version`); if neither works, tell me plainly
and stop. 2) Run `crewdiary setup --yes` — it detects my agents,
connects each with backups, installs all 14 skills (BossBook rules + 5 memory skills), and ends with
a test decision waiting for me. 3) Run `crewdiary doctor`, show me the
result. 4) Show me the test decision with `crewdiary inbox` and let ME
approve or reject it. 5) Read `crewdiary guidance show` and
`crewdiary brief`, then report back in plain words.
```

**Door 2 · One command (developers).**

```sh
cargo install crewdiary
crewdiary setup        # detects your agents, connects them, proves the gate
crewdiary app          # open the GUI
```

**Door 3 · Download the app (Windows, macOS, Linux — live).**
Ready-made v0.25.0 installers are on
[GitHub Releases](https://github.com/XplosiveSkull/crewdiary/releases/tag/v0.25.0):
Windows `.exe`, macOS `.dmg` (Apple silicon + Intel), Linux
`.deb` + AppImage. Double-click and you are the boss.
*(Binaries are unsigned for now, so your OS may show a warning.)*

| OS | Installer | Status |
|---|---|---|
| Windows | NSIS `.exe` (standalone app) | ✅ Live in v0.25.0 — unsigned until Microsoft Store / signing lands, SmartScreen may warn |
| macOS | `.dmg` (Apple silicon + Intel) | ✅ Live in v0.25.0 — unsigned, Gatekeeper may warn |
| Linux | AppImage + `.deb` | ✅ Live in v0.25.0 |
| Any (developers) | `cargo install crewdiary` | crates.io paused while publisher info + credits are added — GitHub is the live door |
| Phone | Installable PWA by QR | Live, no APK by design |

**Door 4 · Just the rules.**
[BossBook](https://github.com/XplosiveSkull/crewdiary/tree/main/skills/bossbook) — fourteen agent skills for running
agents like a crew (nine BossBook rules plus five memory skills:
Already Answered, ScarBook, Receipts, Shift Change, Context Diet),
no binary required:

```sh
npx skills add XplosiveSkull/crewdiary
```

> **`npx crewdiary setup` is coming** — the npm package is built,
> unpublished; the Windows/macOS/Linux release assets it downloads
> are live in v0.25.0, npm publish is the remaining step. Until
> then, Doors 0–3 are the live install paths.
> We label what is real; that is the whole product.
>
> **Phone:** pair the installable PWA companion by QR
> (`crewdiary mobile pair --allow-decide`) — approve from your
> phone on your own network. There is no APK; the PWA is the
> phone door, by design (local-first, no cloud push).
>
> **Install doors today:** GitHub ✓ live · Windows/macOS/Linux
> installers ✓ live (v0.25.0, unsigned) · crates.io ⏸ paused
> (publisher info + credits) · npm ⏳ unpublished · phone PWA ✓ /
> APK — none.
> Setup is idempotent and reversible: re-running rewrites nothing;
> `crewdiary setup --undo` restores configs byte-identical and
> removes only the skills it added.

First verdict in about a minute: setup ends with a test decision in
your inbox. Approve or reject it — that is the entire job. Everything
after that is your crew reporting to you.

---

## Sound familiar?

You hired a swarm of AI agents to save time. Somehow **you** became
the busiest person on the team.

- **Five agents, five chats, five terminals.** You are the router —
  copy-pasting context between them, babysitting all day, switching
  windows just to find who is stuck on what.
- **"Done!" — it isn't.** The agent declares victory with total
  confidence. No proof. So you re-check everything yourself, which
  was the job you gave away.
- **Risky moves without asking.** Publish, delete, deploy, pay, send —
  done before you saw it. Or the opposite: permission asked for every
  tiny step, and your day is a hundred approval popups.
- **Context scattered everywhere.** Research in one chat, code in
  another, the decision you made yesterday in a third. Tomorrow the
  agent forgets your verdict and asks again. Or guesses.
- **Agents collide.** Two agents edit the same thing, duplicate the
  same task, contradict each other's work — and you find out last.
- **No daily record.** "What did my crew actually do today?" Nobody
  can answer. The work happened; the evidence is buried in chats.
- **Noise buries the signal.** Notifications everywhere, and the one
  approval that actually matters is lost in the pile.

Dashboards watch agents. Orchestrators run agents. Nobody sits where
*you* sit: the boss who has to decide, trust, and remember.

**crewdiary is the boss layer.** Every pain above maps to one feature:

| The pain | crewdiary |
|---|---|
| Babysitting five chats | **One inbox + Planner** — schedule and assign crew tasks, drag to done, see waiting/running/done in one place |
| "Done" with no proof | **Proof receipts** — a claim without a fresh, passing receipt is marked **UNPROVEN** |
| Risky moves, or asking about everything | **Decision Inbox + phone verdict** — agents ask before publish/delete/pay/send; approve or reject in one tap |
| Forgotten verdicts, repeat questions | **Precedent memory** — your answers become standing rules, recalled with receipts |
| Colliding, duplicated work | **Task scheduling with owners** — every task has one agent, one status, one record |
| No daily record | **Automatic journal + Morning Brief** — the crew reports every task; you read one brief |
| Notification noise | **Alert hygiene** — quiet hours, snooze and dedup; only real decisions reach you |

## Your crew writes your journal for you

**Every daily task your AI crew does is reported automatically into
one journal.** Research, builds, fixes, posts, decisions — logged by
the agents who did the work, in plain words, as the day happens. You
stop chasing ten chats to reconstruct your own day. You open one
Morning Brief, see what is waiting, running and done, and give your
verdicts. The journal is already written.

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/gui-journal.png" alt="crewdiary Journal — every daily task reported automatically by your AI crew" width="100%">
</p>

<p align="center"><em>One day, one journal, written by the crew. Real app, generic demo data.</em></p>

| Your crew does | The journal records |
|---|---|
| **Research agent** digs into a topic | Findings, sources and the recommendation — not just "research done" |
| **Coding agent** ships a build | What changed, test results, and proof receipts behind the claim |
| **Content agent** publishes a post | The post, where it went, and the numbers when they come in |
| **Any agent** hits a risky move | The ask, your verdict, and the precedent it sets for next time |
| **You** drag a Planner task to done | It lands in today's journal as a completed entry, receipts attached |

Every entry links back to its verdict, its proof and its precedent —
so "why did we do this?" always has an answer with a date on it.
Entries are append-only and hash-chained: history can be corrected
with a new entry, never quietly rewritten. It lives on your machine
as SQLite + Markdown. Your diary, your record, no lock-in.

*Honest mechanics:* connected agents report through real hooks
(Claude Code, Codex, OpenCode) or by calling crewdiary as they work
(Cursor, Gemini, Hermes and others are labelled report-only in
setup). Nothing is magically captured from chats crewdiary was never
connected to — if an agent is on the crew, its work lands in the
journal; that connection is the whole setup.

## Every feature, working for the boss

One app. Every feature exists so you decide less, trust more, and
never lose the record.

| Feature | What you get |
|---|---|
| **Task scheduling** | Assign work to agents with due times and standing orders; scheduled tasks land in the Planner and report back into the journal when done. |
| **Drag-drop Planner** | Drag tasks between Today / Running / Waiting / Done. Every move is logged; finished work becomes a journal entry with receipts. |
| **Automatic daily journal** | Research, builds, fixes, posts and decisions reported by your crew as the day happens — no chasing chats. |
| **Morning Brief** | One screen each morning: waiting on you, running now, done yesterday. Read it, give verdicts, start your day. |
| **Decision Inbox** | Risky actions stop and wait for your verdict, with expiry countdowns. Silence blocks — an expired ask never auto-approves. |
| **Phone verdict** | Pair by QR + code; big plain-language cards, one-tap Approve/Reject, deny-with-note, from anywhere on your network. |
| **Proof receipts** | "Done" must carry receipts checked against criteria frozen at approval. Stale or missing proof reads **UNPROVEN**. |
| **Precedent memory** | Your verdicts become standing precedent, recalled on the next similar ask with a "why this applied" receipt. |
| **Hash-chained diary** | Every entry chained to the last; `crewdiary doctor` verifies history and names the first broken link. |
| **14 skills installed by setup** | BossBook's nine rules (Ask. Show. Prove. Mock-first, ask-before-risky, plain verdicts, launch gate) plus five memory skills — see below. |
| **Hands safety gate** | Agents click and type for you, but Pay / Delete / Publish stop for your verdict, bound to the exact element approved. *(Mock desktop today; gate and safety contract real.)* |
| **Single-touch setup** | `crewdiary setup` detects and connects all your agents, installs all 14 skills into every detected agent (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse), with backups and one-command undo, and ends with a test verdict in about a minute. |
| **Statusline** | Pending verdicts, trust state and freeze status inside your terminal, always visible. |
| **Telegram verdict** | Decision cards in Telegram for bosses who live there. *(Adapter; phone PWA is the primary verdict surface.)* |
| **Alert hygiene** | Quiet hours, snooze, dedup and minimum-wait rules — your crew interrupts you only when it matters. |
| **Providers — the switch that asks the boss** | Switch Claude Code, Codex, Gemini CLI or OpenCode between ~20 provider presets in one click: pick preset, paste key, see the diff, approve. Only connection fields change — hooks, MCP and comments survive; backup + undo every time; agent-requested switches land in Decide, never self-approved; every switch gets a diary receipt and keys never enter the diary. Quota/balance cards are Phase 2 — labelled unknown until then. |
| **Dark / light + accent picker** | Both themes, your accent colour, dense GUI that uses every pixel. Approve stays green, Reject stays red — always. |

## Memory that enforces — five skills on one ledger

Your agents ask before they act, remember every answer, never repeat
a corrected mistake, prove "done", hand over cleanly, and start lean.
Five installable skills (`skills/`) on the same append-only ledger —
no separate app, no separate install. `crewdiary setup` installs
all five (with BossBook's nine — 14 total) into each connected
agent automatically.

### Already Answered — your agents never ask twice
"Which environment?" — you answered that on 12 Dec: *"staging only,
never prod."* crewdiary remembers, so your agent cites your own words
and proceeds instead of asking again (`crewdiary answered check`).
Changed your mind? It asks as a change — "Still staging, or switch?"
— never as if it were new. The AskUserQuestion hook blocks re-asks
at the gate (gate-capable agents).

### ScarBook — correct once, never twice
Correct your agent once and the correction becomes a trap
(`crewdiary scar record`): a gate hook, a guard, or a standing order
that fires at the exact repeat moment. Saving a note is not learning.
A scar is.

### Receipts — no proof, no done
"Done" is a claim. crewdiary freezes checkable criteria before work
and verifies artifacts after — diff, files, test exit codes
(`crewdiary proof check`). No proof, **NOT PROVEN** stamp, and the
agent continues or confesses.

### Shift Change — hand the shift, lose nothing
Usage limit hit mid-task? One packet (`crewdiary shift make`) —
goal, done, tried/failed, decisions, proof, next step,
must-not-change — and the next agent reads it back before touching
anything. No ack, no start.

### Context Diet — start lean, not from zero
Your agent re-reads your whole project every morning. crewdiary hands
it a budget-capped world model instead (`crewdiary diet`) — key
files, entry points, your decisions and scars — and shows the
estimated tokens saved, labelled as an estimate.

## One app, every screen

A full GUI, dense by design — every pixel earns its place, no empty
halves. Decide, Journal, Planner, Crew, Report, Connect, Hands,
Settings. Dark and light mode, accent colour picker (Approve stays
green, Reject stays red — always), panic freeze one tap away.

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/gui-planner.png" alt="Planner — drag the work, keep the receipts" width="49%">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/gui-settings.png" alt="Settings — standing orders, appearance, accent colour, safety" width="49%">
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/demo-verdict.png" alt="Real phone verdict — a risky action stopped for the boss" width="240">
</p>

<p align="center"><em>Real app screens, generic demo data throughout.</em></p>

## How it works — Report. Ask. Remember.

| | What happens |
|---|---|
| **Report** | Every agent logs runs, decisions and handovers into one append-only, hash-chained diary on your machine. A Morning Brief tells you what is waiting, running, and done. |
| **Ask** | Risky actions — publish, deploy, delete, spend, send — **stop** and wait for your verdict in the Decision Inbox or on your paired phone. Silence blocks; an expired ask never auto-approves. |
| **Remember** | Your verdicts become precedent. The next similar ask shows how you answered before — and routine calls get faster without getting looser. |

**Ask. Show. Prove.** is the rule book your agents work under:
[BossBook](https://github.com/XplosiveSkull/crewdiary/tree/main/skills/bossbook), nine installable skills
(ask-boss router, mock-first, ask-before-risky, prove-done,
plain-verdict, no-slop-design, checklist-build, launch-gate,
setup-bossbook) written for owners, not programmers. Setup also
installs the five memory skills above — 14 skills total, one install.

### The pieces that make it a system, not a dashboard

- **Phone verdict** — pair by QR + code; big plain-language cards,
  one-tap Approve/Reject, deny-with-note, expiry countdown, quiet
  hours. High-urgency approvals take a deliberate second tap; rejecting
  is always one tap. *(LAN/Tailscale only — no cloud push, by design.)*
- **Proof receipts** — "done" must carry receipts (command, exit code,
  output hash, timestamp) checked against criteria frozen when you
  approved the work. Stale or missing proof reads **UNPROVEN** in your
  inbox. PASS / FAIL / UNKNOWN — UNKNOWN is an honest answer here.
- **Precedent memory** — verdicts you mark, or three consistent
  verdicts, become standing precedent with a recall receipt ("why this
  applied"). Hard-risk actions never auto-approve, precedent or not.
- **Hash-chained diary** — every verdict is chained to the one before
  it. `crewdiary doctor` verifies the chain and names the first broken
  link. History is append-only; corrections are new entries.
- **Hands that ask** — `crewdiary hands` clicks and types for you, but
  Pay / Delete / Publish always stop in your inbox first, approval is
  bound to the exact element you approved (layout shifted? nothing is
  clicked), and secrets are redacted before anything leaves the
  machine. *(Honest label: hands drives a mock desktop today; the
  safety contract and gate are real, real OS drivers are next.)*
- **Morning Brief** — waiting on you, today, running now, yesterday,
  on top of the automatic journal above. You read; the crew already
  wrote.
- **Trust controls** — per-agent autonomy dial (Watch / Ask / Auto),
  budget caps, standing orders, panic freeze. Through crewdiary's
  surface, agents cannot raise their own autonomy or budget —
  human-only commands, enforced in code, tested. An optional boss
  token (`CREWDIARY_BOSS_TOKEN`) additionally guards decide / budget /
  autonomy / team-role commands. See the trust boundary below.

## See it in 15 seconds

<p align="center">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/demo-pair.png" alt="Pair your phone in three steps" width="240">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/demo-verdict.png" alt="Risky action stopped for your verdict" width="240">
  <img src="https://raw.githubusercontent.com/XplosiveSkull/crewdiary/main/docs/images/demo-all-clear.png" alt="All clear — nothing waiting on you" width="240">
</p>

<p align="center"><em>Pair, verdict, all clear. Real screenshots, generic data.</em></p>

```text
Good morning — Morning Brief
────────────────────────────────────────────────────────────
WAITING ON YOU (2)
   #3 [HIGH] Publish the release? — codex (waiting 12m, expires in 3h 48m)
       Proof: PROVEN · tests green · precedent: you approved the last one
   #4 [normal] Delete the old branch? — claude-code (waiting 40m)
RUNNING NOW (1)   #6 hermes — background watch (38m)
YESTERDAY         3 done · 1 blocked · 2 decisions made · journal: draft
```

## How crewdiary compares

Other tools each do one half of this job well. crewdiary is the loop.

| | Approval gate | Proof of done | Verdict memory | Boss rules (skills) | Phone verdict | Local-first, no account |
|---|:---:|:---:|:---:|:---:|:---:|:---:|
| **crewdiary** | yes | receipts | precedent | BossBook + memory (14) | paired phone | yes |
| Approval / firewall tools | yes | — | — | — | sometimes (cloud) | varies |
| Agent memory engines | — | — | sessions | — | — | varies |
| Skills packs | — | — | — | coder-framed | — | yes |
| Computer-use drivers | sometimes | — | — | — | — | varies |
| Chat / dashboard apps | — | — | chat history | — | cloud | — |

No bashing: if you only need one column, use the specialist. If you
are the human accountable for what your agents ship, you need the row.

## Architecture

One Rust binary. No Electron, no database server, no account, zero
network by default. SQLite + Markdown journal in `~/.crewdiary` — your
machine, your diary, no lock-in.

```text
Your crew (Claude Code · Codex · OpenCode · Cursor · Gemini · Hermes)
        │  report · ask
        ▼
  crewdiary gate ── risky = stop ──►  You, the boss (GUI · phone · brief)
        │                                   │ approve / reject
        ▼                                   ▼
  Hash-chained diary (SQLite + Markdown) ◄──┘
        │
        ├── precedent ──► next similar ask
        ├── Morning Brief + journal
        └── hands (click/type, gate first)

  14 skills: BossBook + memory (Ask. Show. Prove. Remember.) ──► your crew
```

Gate-capable agents (Claude Code, Codex, OpenCode) get a real blocking
hook. The rest are honestly labelled report-only in setup — we never
claim a gate that isn't there. Full detail:
[ARCHITECTURE](https://github.com/XplosiveSkull/crewdiary/blob/main/docs/ARCHITECTURE.md) ·
[CONNECT](https://github.com/XplosiveSkull/crewdiary/blob/main/docs/CONNECT.md) ·
[HOOKS](https://github.com/XplosiveSkull/crewdiary/blob/main/docs/HOOKS.md)

## Quickstart

```sh
cargo install crewdiary
crewdiary setup              # connect your crew, prove the gate, first verdict
crewdiary app                # open the GUI
crewdiary brief              # your Morning Brief
crewdiary inbox              # decisions waiting on you
crewdiary decide 3 approve   # unblock an agent
crewdiary mobile pair --allow-decide   # verdicts from your phone
crewdiary doctor             # health + diary chain verification
crewdiary answered check "which environment?"  # never ask twice
crewdiary scar list          # corrections compiled into traps
crewdiary shift make         # handoff packet for the next agent
crewdiary diet               # lean session-start world model
crewdiary demo seed          # optional: a realistic crew story to explore
```

## FAQ

**I don't code. Is this for me?**
Yes — that is the point. Door 1 above: paste one prompt, your agent
installs its own boss. Your job stays idea, judgement, approval.
BossBook was written by a non-coder shipping real software this way.

**Is my diary private?**
Local-first means local: SQLite + Markdown on your machine, no
account, no telemetry, no cloud sync, no update pings, zero network
by default. Phone pairing is LAN/Tailscale with hashed, revocable,
single-use codes. Agent-written notes are scanned for key shapes
before they enter the diary.

**Which agents work with it?**
Claude Code, Codex and OpenCode get real blocking gates today.
Cursor, Gemini, Hermes and Muse connect report-only (labelled as
such). Anything with a shell can report via the CLI; there is also a
local MCP server (`crewdiary mcp`).

**Can an agent approve itself or loosen its own leash?**
Not through crewdiary: approving, autonomy and budgets are human-only
commands, enforced in code and covered by tests, and an expired
approval blocks — silence is never a yes. But read the trust boundary
below: an agent with an unrestricted shell as your OS user is outside
what any local tool can sandbox.

**What is honestly not finished?**
`npx crewdiary setup` (npm unpublished), signed binaries
(Windows/macOS/Linux v0.25.0 installers are live but unsigned),
real desktop
drivers for hands (mock desktop today, safety contract real), cloud
push notifications (none — local-first), no APK (the PWA is the
phone door), and measured skill lift (BossBook + memory skills:
evals simulated so far, live-agent run pending; the eval harness in
[`evals/`](https://github.com/XplosiveSkull/crewdiary/tree/main/evals)
exists to measure it properly — no lift number is claimed).
We would rather label a limit than sell you a claim.

**Why not just use chat approvals?**
Chat scrolls away. crewdiary gives every ask an expiry, every verdict
a permanent chained record, every "done" a proof check, and every
repeat question a precedent. That memory is the asset that compounds.

## Trust boundary — read this

crewdiary is a **gate for cooperative agents, not a sandbox**. It
enforces its rules on every surface it controls — CLI, blocking hook,
MCP tools, GUI, paired phone: an agent using those surfaces cannot
approve its own decision, raise its autonomy or budget, or edit
frozen criteria, and silence always blocks.

What it cannot do: an agent process running as **your OS user with an
unrestricted shell** can step outside those surfaces — run boss
commands directly, or edit the SQLite diary in `~/.crewdiary`
(the hash chain makes history edits *detectable* at the exact entry,
not impossible). No purely local tool can prevent that; real
isolation needs an OS boundary (separate user, container, VM) around
the agent.

Hardening that ships today:

- **Boss token (optional):** present `CREWDIARY_BOSS_TOKEN=<secret>`
  on a boss command once to enrol it (only its SHA-256 hash is
  stored). From then on, decide / budget / autonomy / team-role
  commands refuse unless the token is presented. Keep it in your
  password manager, present it per command, and never put it in an
  agent's environment. Enrol before agents run — first presentation
  is trusted. This guards the CLI surface; it does not stop a
  same-user process editing the DB directly.
- **Agent tokens are presented, never self-read:** a connected agent
  must present `CREWDIARY_AGENT_TOKEN`; the verifier never reads the
  token file itself. Tokenless legacy agents are identification
  only, not authentication — connect them to upgrade.
- **Tokens come from the OS CSPRNG** on every platform (including
  Windows) and minting fails closed without OS entropy — no
  time/pid fallback.
- **Diary permissions:** on Unix, `~/.crewdiary` is `0700` and the
  database `0600`, so other local users cannot read it.
- **Proof grading is labelled:** pin the check command in a frozen
  criterion (`--criterion "tests|all tests pass|cmd:cargo test"`) and
  only that command can prove it; unpinned receipts are shown as
  **self-graded**. Receipts record command, cwd and git HEAD.
- **Phone pairing is trusted-network only:** LAN mode is cleartext
  HTTP; pair on Wi-Fi you trust or over Tailscale/VPN.

Full policy: [SECURITY.md](https://github.com/XplosiveSkull/crewdiary/blob/main/SECURITY.md).

## Roadmap

Shipped: Apple-premium glass GUI + diary + gate + phone verdict +
BossBook (9 skills) + five memory skills + setup auto-installs all
14 skills + proof receipts + hash-chained ledger + precedent memory
+ hands safety contract + eval harness — on
[crates.io](https://crates.io/crates/crewdiary) and
[GitHub Releases](https://github.com/XplosiveSkull/crewdiary/releases).

Next: npm publish
(`npx crewdiary setup`), real OS drivers for hands, measured
live-agent skill evals, signed binaries. Detail:
[ROADMAP](https://github.com/XplosiveSkull/crewdiary/blob/main/docs/ROADMAP.md) ·
[CHANGELOG](https://github.com/XplosiveSkull/crewdiary/blob/main/CHANGELOG.md)

## Contributing

Issues and pull requests welcome — see
[CONTRIBUTING](https://github.com/XplosiveSkull/crewdiary/blob/main/CONTRIBUTING.md)
and
[SECURITY](https://github.com/XplosiveSkull/crewdiary/blob/main/SECURITY.md).
Ground rules: local-first, append-only, agents never self-approve
through the gate, every change ships tests, honest labels for mock
vs real — and for the trust boundary.

## Star it if your agents need a boss

If an agent has ever published without asking, claimed done without
proof, or asked you the same question twice — star the repo so the
next boss finds it, and install it before your next session.

Created and maintained by
**[XplosiveSkull](https://github.com/XplosiveSkull)** — built in the
open with an AI crew, under the rule that became the product: agents
write the diary, ask before risky moves, and cannot approve
themselves through the gate.

## Licence

[MIT](https://github.com/XplosiveSkull/crewdiary/blob/main/LICENSE).
Free and open source. Third-party patterns credited in
[THIRD_PARTY_NOTICES](https://github.com/XplosiveSkull/crewdiary/blob/main/THIRD_PARTY_NOTICES.md).
