# PRD — Five crewdiary features on one ledger (v0.1)

Maintainer direction (2027-01-01): all 5 brainstorm ideas INTO crewdiary,
not standalone apps. One repo, one crate, one install.

## Combined promise
**Your agents ask before they act, remember every answer, never repeat
a corrected mistake, prove "done", hand over cleanly, and start lean.**
Correct once → never twice → never ask twice → proof or NOT PROVEN →
clean handoff → lean context.

## The problem
Everyone working with AI agents has become the agent's memory, QA and
babysitter: repeat yourself, re-correct the same mistake, re-answer the
same question, re-check "done", lose everything at handoff, pay the
re-perception tax every session. Existing memory tools store and recall;
none enforce. crewdiary already owns the enforcement ground: append-only
hash-chained ledger (`events`, no-update/no-delete triggers in
`src/db.rs`), decisions store (`decisions` table), approval gate
(`src/hook.rs` PreToolUse, exit 2), precedent rules (`src/engine.rs`),
proof receipts (`src/proof.rs`), handovers + claim leases, FTS search.

## How the five share the foundation
| Feature | Reads | Writes (ledger event) | Gate |
|---|---|---|---|
| ScarBook | scars + precedent_rules | `scar_recorded`, `scar_fired` | hook.rs PreToolUse block |
| Already Answered | `decisions` (title/answer/decided_at, scope via runs.project) | `answer_captured`, `answer_superseded` | AskUserQuestion hook block + cite |
| Receipts | frozen criteria | `proof_checked` (existing proof.rs) | Stop hook NOT PROVEN |
| Shift Change | decisions + scars + proof | `handover_packet` (existing handovers) | ack-or-no-start |
| Context Diet | project scan + ledger decisions/scars | `world_model_built` | session-start injection, budget cap |

No parallel database. Captured answers and scars are append-only
ledger events; the staging JSONL fallbacks were deleted at merge.

## Wedge / hero flow
Monday morning, new session. Agent starts to ask "which env?" — gate
stamps ALREADY ANSWERED with the boss's own words. It tries last week's
mistake — scar fires. It claims done — receipts verify. Limit hits —
baton packet + ack. Next agent starts from the world model, not zero.

## MVP (merged v0.1)
5 skills (`skills/<name>/SKILL.md` beside `skills/bossbook/`), Rust
subcommands `crewdiary answered|scar|diet|shift` plus existing
`crewdiary proof`, hook wiring in `src/hook.rs`, unit tests and eval
traps against the binary. Already Answered is deepest (real
decisions-table reader + AskUserQuestion gate).

## Non-goals v0.1
Embeddings/vector DB, cloud sync, separate repo/crate/package, semantic
matching beyond token+synonym (fail-safe = ask), auto-approving risky
actions from old answers (gate stays boss-only), transcript conversion.

## Data model additions at merge
- `decisions`: reuse as-is; scope from `runs.project`; supersession via
  `answer_superseded` events (decisions are permanent history already).
- New event kinds only: scar_recorded/fired, answer_captured/superseded,
  handover_packet, world_model_built. No schema migration required for
  v0.1; a `scars` view can come later from events.
- New CLI: `crewdiary answered check|add`, `crewdiary scar record|check`,
  `crewdiary diet` — thin wrappers over existing db/hook/engine modules.

## What cannot fit / honest limits
- Chat-answer capture outside crewdiary's gate (plain chat replies) needs
  the skill + UserPromptSubmit hook; crewdiary cannot see chats it is not
  hooked into. Skill discipline covers it; enforcement is hook-deep only.
- Semantic question matching is not in v0.1; far rephrasings fail safe
  to asking. Embeddings would break the ~10MB/local-first budget.
- Context Diet savings are estimates (chars/4), never a measured bill.
- Skill triggering by fresh agents is untested until a live trial.
