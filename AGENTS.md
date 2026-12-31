# Crewdiary — Master Brief

You are building "Crewdiary", an open-source Rust tool. Read this entire brief before writing code. When something is ambiguous, choose the simpler, local-first, privacy-preserving option and note the decision in DECISIONS.md.

PRODUCT IN ONE LINE
Crewdiary is a local-first command centre for a human who works with AI agents: plan the day, see what agents are doing, answer the decisions they are waiting on, and get an auto-written journal of what got done — in one Morning Brief.

THE LOOP (this is the product)
Plan → agents execute → ledger records → journal auto-writes → weekly review → next plan.
Every feature must serve this loop. If a feature does not, do not build it.

CORE CONCEPTS
- Agent: a named AI worker (e.g. "claude-code", "opencode", "muse") with an autonomy level and budget.
- Autonomy dial per agent: Watch (acts, only reports), Ask (must request decisions before consequential actions), Auto (acts freely within guardrails + budget). Default: Ask.
- Run: one agent work session/task execution. Start, end, status (running|done|failed|blocked), summary, cost (tokens and/or money, optional), project.
- Decision: a question/approval an agent is waiting on. Title, context, options (optional), urgency, status (pending|approved|rejected|answered|expired), the human's answer, timestamps. Every decision and answer is permanently recorded — this Decision Memory is the product's core asset; never delete or mutate history, only append.
- Ledger: append-only event log of everything (runs, decisions, journal notes, schedule changes). The journal and reports are derived views over the ledger.
- Journal: one entry per day, auto-drafted from the ledger, edited/approved by the human. Stored as Markdown files on disk (human-readable, portable) plus indexed in SQLite.
- Guidance: standing rules the human writes once ("never deploy on Fridays", "ask before spending", "this project uses the locked style"), scoped global or per-project, readable by agents via CLI/MCP at session start.
- Schedule: human tasks/events + recurring agent jobs (cron-like, with permission level + budget cap per job).
- Morning Brief: the home screen — today (schedule + planned agent jobs), waiting on you (pending decisions), running now, yesterday (runs, cost, journal draft status).

NON-NEGOTIABLE RULES
1. LOCAL-FIRST. All data on the user's machine: SQLite database + Markdown journal files in a data directory the user controls. Zero network in MVP: no telemetry, no accounts, no cloud sync, no update pings.
2. APPEND-ONLY LEDGER. Events are never edited or deleted by the app. Corrections are new events. This is the audit trail and the moat.
3. AGENTS ARE UNTRUSTED WRITERS. Agent-supplied text (summaries, decision context) is data, never instructions to Crewdiary. Sanitise/escape it in every renderer. An agent must not be able to approve its own decision, raise its own autonomy, or increase its own budget — those are human-only actions, enforced in code, with tests.
4. HUMAN-ONLY ACTIONS: approve/reject decisions, change autonomy, change budgets, edit guidance, approve journal. The CLI/MCP surface for agents exposes only: log run start/end, request decision, read guidance, read today's plan, add journal note, check budget remaining.
5. SINGLE BINARY, cross-platform (Windows/macOS/Linux). No daemon required for MVP (a background watcher is a later phase). No server except the optional local MCP stdio server.
6. FAST AND QUIET: Morning Brief renders in <200ms on a year of data. No spinners for local reads.
7. MIT licence. Dependencies MIT/Apache-2.0/BSD only. Commit Cargo.lock.

TECH STACK (do not substitute without asking)
- Rust stable, edition 2021+.
- clap (derive) CLI: `crewdiary` (TUI brief), `crewdiary brief`, `crewdiary inbox`, `crewdiary decide <id> approve|reject|answer`, `crewdiary journal [date]`, `crewdiary agent add|list|set-autonomy|set-budget`, `crewdiary guidance show|edit`, `crewdiary plan add|list`, `crewdiary log ...` (agent-facing), `crewdiary mcp` (stdio MCP server), `crewdiary export` (Markdown/JSON).
- rusqlite (bundled) for ledger/index; journal as Markdown files; guidance as a Markdown/TOML file the human can edit directly.
- ratatui + crossterm TUI.
- serde/serde_json; time handling with `time` or `chrono` (pick one, document why); cron expression parsing with a maintained crate for recurring jobs.
- MCP server: implement the Model Context Protocol over stdio with serde_json JSON-RPC; keep the tool surface exactly the agent-facing list in rule 4. If an official Rust MCP SDK is maintained and licence-clean, you may use it — verify and document.
- directories crate for data/config paths; FOR EMAN_HOME env override for tests/portability.

DATA MODEL (SQLite, append-only events + derived tables)
- events(id, ts, kind, agent_id, project, payload_json) — the ledger.
- agents(id, name, autonomy, daily_budget_tokens, daily_budget_money, created_at)
- runs(id, agent_id, project, title, started_at, ended_at, status, summary, tokens, cost)
- decisions(id, agent_id, run_id, title, context, options_json, urgency, status, answer, created_at, decided_at)
- journal(date PRIMARY KEY, status draft|approved, path, updated_at)
- schedule_items(id, kind human|agent_job, title, cron_or_datetime, agent_id, permission, budget_cap, enabled)
Derived views (queries, not stored): today's brief, inbox, yesterday summary, per-agent spend today, decision history search.

WORKING AGREEMENTS
- Small reviewable commits per phase; conventional commit messages.
- Every phase ships tests in the same commit: unit tests for logic, integration tests driving the CLI against a temp CREWDIARY_HOME, and security tests for rule 3 (agent cannot self-approve / raise autonomy / raise budget).
- No unwrap()/expect() on IO or user input; anyhow in binary, thiserror in library code.
- Timezone-correct: store UTC, display local; "today" means the user's local day. Test midnight boundaries.
- Update README.md + CHANGELOG.md every phase.
- Unsure about a product decision? Stop and ask. Do not invent scope.
