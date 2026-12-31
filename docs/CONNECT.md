# Connect your crew — set once, the diary maintains itself

**The promise:** you link each agent **once**. From then on the agent logs
its own day automatically — what it did today, its own task list, its
questions for you — and crewdiary compiles it into your Morning Brief,
live widget and auto-written journal. You just read and decide.

```
You (once):  crewdiary connect add <agent>  →  paste 1 snippet  →  test
Agent (daily, automatic):
  session start → run-start + today's tasks (its own list)
  during work   → notes, decision requests instead of guessing
  tasks finish  → task-done
  session end   → run-end with "what I did today" summary
Daemon (always): watches jobs/budgets/decisions, drafts the journal at
  day end, keeps the widget fresh — even if you never open the app.
You (daily, 30 seconds): Morning Brief → answer decisions → approve journal.
```

## The safest route (why it's built this way)

- **Local-first.** Everything lives in `~/.crewdiary` on your machine.
  No cloud, no account, no external network — ever.
- **Least privilege.** A connected agent can only: log runs, maintain
  *its own* tasks, add notes, request decisions, check its budget, read
  guidance and today's plan. It can **never** approve its own decisions,
  raise its autonomy or budget, edit guidance, complete your tasks, or
  delete history. Enforced in code, covered by tests.
- **Per-agent identity.** Connecting issues a token; only its SHA-256
  hash is stored. Revoke anytime: `crewdiary connect revoke <agent>` —
  the token dies immediately everywhere. History stays (append-only).
- **Safe defaults.** Autonomy defaults to **Ask**; a daily budget cap
  (5M tokens) is **on** by default. Change them only as the human:
  `crewdiary agent set-autonomy/set-budget`.
- **Snippets contain no secrets** (except the one-time token line you
  save yourself), and the wizard **never writes into another tool's
  config** unless you pass `--write-to <folder>` explicitly. Read the
  snippet before pasting — it's plain instructions, nothing hidden.
- **Audit trail.** Every agent action is an append-only ledger event.
  See everything: `crewdiary brief`, `inbox --history`, `review`.

### Threat model, plainly

| Risk | Answer |
|---|---|
| Agent goes rogue / prompt-injected | It can only write diary entries and *ask*. Consequential actions still need your approval in the inbox; budget caps bound spend; revoke kills its identity in one command. |
| Token leaks | Token only lets someone write diary entries as that agent on this machine. Rotate: `connect add <type> --name <agent> --rotate-token`. |
| Cloud/remote agent | Webhook is **advanced, off by default**, loopback-only (127.0.0.1), token required. Exposing it beyond your machine (tunnel) is your explicit choice — understand that anyone with the token can then write as that agent. Prefer local agents. |
| Data loss | `crewdiary export backup.json`; journal is plain Markdown files you own. |

## Per agent — exact steps

Every flow is the same 4 steps: **1)** `connect add` registers the agent
(autonomy + budget), **2)** paste the snippet where shown, **3)**
`connect test` round-trip, **4)** it appears in Brief/widget/journal.

### Muse (Meta Muse personal agent)

```sh
crewdiary connect add muse --name my-agent --write-to ./crewdiary-skill
crewdiary connect test my-agent
```

`--write-to` creates the `crewdiary-ops` SKILL.md for Muse (or paste the
printed block into Muse's standing instructions yourself). Add a
scheduled morning/evening check-in in Muse that logs a run and files
decisions — the diary then writes itself daily. Token: save the printed
`CREWDIARY_AGENT_TOKEN` in Muse's environment for crewdiary commands.

### Hermes (Nous Hermes agent)

```sh
crewdiary connect add hermes --autonomy ask --budget-money 5
crewdiary connect test hermes
```

Paste the MCP JSON into Hermes' MCP config and the instruction block
into its standing/system prompt.

### Codex

```sh
crewdiary connect add codex
crewdiary connect test codex
```

Instruction block → `AGENTS.md` in your project (or `--write-to .`).
MCP JSON → `~/.codex/config.toml` under `mcp_servers`.

### Claude Code

```sh
crewdiary connect add claude-code --budget-money 10
crewdiary connect test claude-code
```

Instruction block → `CLAUDE.md` (project, or `~/.claude/CLAUDE.md`).
MCP JSON → `.mcp.json`.

### OpenCode / Cursor / Gemini CLI

```sh
crewdiary connect add opencode   # AGENTS.md + opencode.json MCP
crewdiary connect add cursor     # .cursor/rules/crewdiary.md + .cursor/mcp.json
crewdiary connect add gemini     # GEMINI.md + ~/.gemini/settings.json MCP
```

### Any other agent

```sh
crewdiary connect add generic --name my-agent
```

Three routes, safest first: **MCP** (native tools, stdio, no network),
**CLI verbs** (instruction block or shell wrapper), **loopback webhook**
(advanced — see threat model):

```sh
crewdiary daemon start --webhook        # 127.0.0.1 only, off by default
curl -X POST 127.0.0.1:7879/log \
  -H "Authorization: Bearer $CREWDIARY_AGENT_TOKEN" \
  -d '{"agent":"my-agent","kind":"note","text":"hello diary"}'
```

Verbs: `run_start`, `run_end`, `decision`, `note`, `budget_check`
(+ MCP-only `add_my_task`, `complete_my_task`, `list_my_tasks`,
`read_guidance`, `read_today_plan`).

### API provider spend

```sh
crewdiary connect add api-provider --name openai --budget-money 20
```

crewdiary never calls the provider; you (or a script) log usage runs and
the budget alerts/watchdog do the rest.

## Link your own things

```sh
crewdiary link add ics ~/calendar.ics   # events → your plan (read-only)
crewdiary link add todo ~/todo.md       # - [ ] checkboxes → plan
crewdiary link add notes ~/notes        # recent .md notes → journal notes
crewdiary link list                     # daemon keeps them synced
```

Todo format: `- [ ] Buy plum cake 2026-12-26 17:00`. Calendar recurring
events sync their first occurrence only. Sync is idempotent — re-syncing
never duplicates. Files are never modified.

## Daemon — tracking that survives closing everything

```sh
crewdiary daemon start      # background; survives app/widget/terminal close
crewdiary daemon status
crewdiary daemon stop
crewdiary daemon install-guide   # auto-start on login, per OS
```

The daemon watches due jobs, budget thresholds (80%/100%), high-urgency
decisions and stale runs; drafts the journal at day end (21:00, or
catch-up next morning); syncs linked things; regenerates
`~/.crewdiary/widget.html` so your pinned taskbar/home-screen card is
always live. Alerts land in `~/.crewdiary/daemon.log` and the ledger.

## You're the boss — assign, adjust, get reminded

```sh
crewdiary assign codex "Fix login bug" --priority high --due 2026-12-26
crewdiary task list                 # every open task, whole crew + yours
crewdiary task reassign 4 hermes    # adjust the plan anytime
crewdiary task reschedule 4 --at 15:00
crewdiary task cancel 4
crewdiary schedule add "09:00 dentist"   # your day; brief/widget remind you
crewdiary guidance edit             # preferences/rules in one place;
                                    # agents read the latest at session start
```

The Morning Brief's **Boss view** shows each agent in one line — did
today, doing now, blocked, waiting on you, open tasks, next task. The
dashboard and widget carry the same view. Reminders surface in the
brief/widget and the daemon log (30 min before); crewdiary does not send
OS pop-up notifications or anything off-machine.
