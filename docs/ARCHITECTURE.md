# crewdiary — Architecture

One Rust binary, one SQLite database, Markdown journal files, embedded
assets and skills. Local-first: zero external network by default; local
servers bind loopback; LAN/Tailscale phone access and tunnels are explicit
opt-ins. Product context: [PRD.md](PRD.md). Phase plan: [ROADMAP.md](ROADMAP.md).

> Status honesty: this file describes the code in this repo. Published
> releases may lag the tree (README records the published version).
> `npx crewdiary setup` and release binaries are **not yet published**;
> hands drives a **mock desktop**; phone verdict is LAN/Tailscale PWA with
> **no cloud push**.

## System shape

```
 agents (Claude Code / Codex / OpenCode hooks · MCP · CLI log · webhook)
        │  report / ask                         ▲ verdict / guidance
        ▼                                       │
 ┌──────────────────── crewdiary (single binary) ────────────────────┐
 │ gate (hook.rs, engine.rs) ── decisions ──► app / CLI / phone PWA  │
 │ proof (proof.rs)  ledger (ledger.rs, db.rs)  precedent (engine.rs)│
 │ hands (src/hands/)  BossBook skills (skills/bossbook/, embedded)  │
 │ daemon · widget · notify · voice · team · tunnel (opt-in)         │
 └──────────────┬───────────────────────────────┬────────────────────┘
        ~/.crewdiary/crewdiary.db        journal/*.md + guidance.md
        (SQLite, WAL)                    (human-readable, portable)
```

Data home: `CREWDIARY_HOME`, else `~/.crewdiary` (`FOREMAN_HOME` honoured
as a legacy fallback). A fresh install starts empty — demo data only via
explicit `crewdiary demo seed`, labelled as demo.

## Module map (actual `src/` files)

| File | Responsibility |
|---|---|
| `main.rs` | CLI entry (clap): all subcommands, human vs agent surface split |
| `db.rs` | Data home, SQLite open/migrate, append-only `log_event`, text sanitising (`clean`/`clean_line`) |
| `ledger.rs` | Hash-chained ledger: SHA-256 entry hash over previous hash + canonical payload; chain verify; fail-closed expiry helpers |
| `proof.rs` | Proof receipts + frozen acceptance criteria; freshness/verdict (PASS/FAIL/UNKNOWN, UNPROVEN) |
| `engine.rs` | Precedent rules, standing orders, trust dial, panic freeze, report-card PNG, QR, zip backup, FTS search |
| `hook.rs` | Hook receiver: agent auto-logging; risky-action gate (block until verdict; reject/timeout = blocked) |
| `setup.rs` | `crewdiary setup` + setup prompt, claim leases, handover packets, QR pairing scopes, secret guard |
| `connect.rs` | Agent detection/connection (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse, generic), links (ics/todo/notes) |
| `mcp.rs` | MCP stdio server — agent-safe tools only (log, request decision, note, budget, read guidance/plan) |
| `app.rs` + `app_page.html` | Desktop app (Paper Ledger): Decide queue, crew board (drag-drop), journal, boss view, accent picker |
| `mobile.rs` | Phone PWA + pairing (6-digit code, hashed, single-use, expiring; read-only default, decide opt-in) |
| `brief.rs` | Morning Brief (terminal / JSON / HTML), Day Score, waiting/today/running/yesterday |
| `html.rs` | Single-file offline Sky Glass dashboard (`brief --html`), read-only, zero external assets |
| `widget.rs` | Live widget card (file / `--watch` / loopback `--serve` / terminal) |
| `journal.rs` | Deterministic journal drafting from the ledger (no LLM, no network); approved entries never overwritten |
| `features.rs` | Weekly review, report cards, recurring jobs, doctor, export/import |
| `daemon.rs` | Background watcher: ledger, due jobs, budgets, decisions, day-end journal draft, widget refresh |
| `notify.rs` | Local desktop notifications only (notify-send / osascript / PowerShell), opt-in |
| `dump.rs` / `voice.rs` | Brain-dump capture (plain words → plan); local voice transcription (whisper/vosk/user command, never cloud) |
| `team.rs` | Local multi-user roles (boss/admin/member/viewer); single-boss default unchanged |
| `tunnel.rs` | Opt-in loopback webhook for remote agents (per-agent token, rate-limited, audit-logged, agent-safe verbs only) |
| `demo.rs` | Labelled demo seed data |
| `assets_embedded.rs` | Icons/fonts/logo embedded in the binary (`.b64` sources decoded at build) |
| `hands/mod.rs` | crewdiary hands: click/type with verdict; risky verbs queue in Decision Inbox |
| `hands/model.rs` | UI-tree model (accessibility tree, not pixels); snapshot-scoped element refs |
| `hands/planner.rs` | Offline rule-based planner; a model may only rank candidates, never bypass risk policy |
| `hands/risk.rs` | Risk policy checked before every action; planner/model can escalate, never bypass |
| `hands/engine.rs` | Plan → risk-check → ask boss → act → audit; fail-closed; approval tokens minted only by human surfaces |
| `hands/driver.rs` | Driver trait + **mock driver** (3 mock apps). Real AT-SPI/UIA/AX drivers are Phase 7 |
| `hands/audit.rs` | Append-only, redacted hands audit ledger |

Outside `src/`: `skills/bossbook/` (9 skills: 7 core + `ask-boss` router +
`setup-bossbook`, plus `SCOPE.md` admission bar), `packaging/` (npm shim +
install scripts — unpublished), `tests/` (integration tests vs temp home).

## Data model (SQLite, `crewdiary.db`, WAL)

Append-only events + derived/current-state tables. Migrations are additive
(`add_column_if_missing`, `CREATE TABLE IF NOT EXISTS`) so old diaries
upgrade in place; the hash chain backfills pre-chain events preserving rows.

| Table | Holds |
|---|---|
| `events` | The ledger: `id, ts, kind, agent_id, project, payload_json, prev_hash, entry_hash`. DB triggers abort UPDATE/DELETE |
| `agents` | `name (unique), autonomy (watch/ask/auto), daily_budget_tokens, daily_budget_money, token_hash, kind, connected_at, owner_user_id` |
| `runs` | Agent work sessions: title, project, started/ended, status, summary, tokens, cost |
| `decisions` | Asks: title, context, options, urgency, status (pending/approved/rejected/answered/expired), answer, `decided_by`, `expires_at`, `criteria_json`, `criteria_frozen_at` |
| `proof_receipts` | `decision_id, run_id, label, command, exit_code, output_sha256, epoch, verdict` |
| `precedent_rules` | Boss-approved repeat-answer rules: pattern, action, created_by, active, hits (created in `engine.rs`) |
| `claims` | Task claim leases; partial unique index = one holder per task; heartbeat + expiry |
| `handovers` | Tried/failed/next packets, git commit + packet hash, delivered/seen/decided states |
| `schedule_items` | Plan/tasks: kind, date/time, agent, priority, status, source_key (link sync), owner |
| `jobs` | Recurring agent jobs: cadence, time, per-job token cap, enabled |
| `journal` | Per-date draft/approved status + Markdown path (files under `journal/`) |
| `settings` | Key/value (trust, freeze, notify, accents, …) |
| `users` / `devices` / `pairing_codes` | Team users, paired devices (scope report/decide, revocable), pairing codes — all tokens/codes stored **hashed** |
| `links` / `voice_notes` | Read-only calendar/todo/notes links; voice-note pipeline state |

Derived views (queries, not stored): Morning Brief, inbox, yesterday
summary, per-agent spend, decision history/precedent recall, report card.
Timestamps are local `YYYY-MM-DD HH:MM:SS` strings; "today" is the user's
local day (see DECISIONS.md — revisit if sync ever arrives; it is a
non-goal today).

## Security model

**Agents are untrusted writers.** Agent-supplied text is data, never
instructions to crewdiary: escaped in every HTML renderer, control/ANSI
characters stripped for terminal/Markdown, secret-shaped strings blocked by
the secret guard before entering the ledger (a safety net, not a guarantee).

**Human-only actions** (enforced in code, covered by tests): approve/reject
decisions, change autonomy/trust, change budgets, edit guidance/standing
orders, approve journal, force-release claims, flip device scope, panic
freeze/unfreeze. The agent surface is only: log run start/end, request
decision, claim/continue/release with handover, add note, read guidance,
read today's plan, check budget. MCP exposes exactly that surface — there
is no approve tool to call.

**Gate semantics.** Risky hook actions block until a verdict; reject,
timeout, or expiry = blocked (fail-closed), with the reason returned to the
agent. Decision expiry defaults: high 4h, normal 24h, low 72h. Panic
freeze blocks everything until the boss unfreezes. Standing orders and
precedent may auto-resolve only within boss-written rules; every automatic
verdict is ledger-stamped and reversible. Hands approval tokens are minted
only by human-facing surfaces; the planner cannot approve itself.

**Tokens hashed, revocable.** Agent tokens, user tokens, device tokens and
pairing codes are stored as SHA-256 hashes only. Pairing codes are
short-lived and single-use; paired devices are report-only until the boss
flips scope; revocation is one command. Agent token files for hooks live
under the data home with restrictive permissions; env var wins.

**Append-only hash chain.** Every ledger entry carries
`SHA-256(prev_hash ‖ canonical payload)`; SQLite triggers reject
UPDATE/DELETE on `events`. `doctor` verifies the chain and reports the
first broken link. This is tamper-*evident*, not tamper-proof: someone with
write access to the machine can rewrite the whole chain — the guarantee is
that agents and the app cannot quietly edit history.

**Network posture.** No telemetry, accounts, sync, or update pings. App and
widget servers bind loopback. Phone PWA requires explicit `--lan`/pairing
(LAN/Tailscale; boss machine awake; no cloud relay, no cloud push).
Tunnel webhook is off by default, loopback-only, per-agent token,
rate-limited, audit-logged, agent-safe verbs only — relaying it publicly is
the user's explicit choice.

**Honest limits.** Report-only agents (no blocking hook) can be recorded
but not physically stopped — labelled as such in setup/connect output.
The gate binds actions that pass through hooks/hands/MCP; an agent with
unrestricted shell outside those paths is outside the model, and docs must
say so.

## Decision records

| Decision | Choice | Why / trade-off |
|---|---|---|
| Local-first | SQLite + Markdown in `~/.crewdiary`; zero network default | Diary is sensitive; trust is the product. Cost: no cloud push/sync — accepted, stated plainly |
| Single binary | One Rust binary, no Electron, no DB server, no required daemon | One install, ~small footprint, works offline. Cost: UI is local web/terminal surfaces, not native widgets everywhere |
| SQLite (bundled rusqlite) | WAL, additive migrations, triggers for append-only | One file the user owns; atomic claim leases via partial unique index. Cost: single-machine concurrency model |
| Skills embedded | BossBook in-repo, installed by setup into each agent's skills folder | Rules travel with the gate; one version. Cost: per-harness install paths to maintain |
| npm platform packages (target) | `crewdiary` metapackage + `@crewdiary/cli-<os>-<cpu>` exact-pinned optionalDependencies, no postinstall download | `npx crewdiary setup` for non-coders; survives `--ignore-scripts`. **Current state:** `packaging/npm` is a single unpublished shim with a postinstall download — Phase 3 replaces it; do not claim the platform-package shape until it exists |
| No telemetry | Metrics only via opt-in local report the user shares | Privacy promise is absolute. Cost: product learning runs on beta + public signals (see BETA.md) |
| Deterministic journal | Template over ledger, no LLM | Diary must work offline and never invent. Cost: plainer prose |
| Chrono, local timestamps | Store local time strings | Simple, correct "today" for one machine. Revisit only if sync (non-goal) arrives |
| Licence discipline | MIT; adapt MIT/Apache/BSD/ISC patterns with attribution in THIRD_PARTY_NOTICES; GPL/AGPL/no-licence = ideas only, clean-room | Keeps the crate cleanly MIT |
