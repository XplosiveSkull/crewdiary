# Crewdiary Roadmap — Super App Plan (7 phases)

> **Promise: You are the boss. Your agents are the crew. Report. Ask. Remember.**
> One repo, one crate, one install (`npx crewdiary setup` is the primary
> door **when published** — see Phase 3; until then cargo/crates.io is the
> live door). Product: [PRD.md](PRD.md) · Architecture:
> [ARCHITECTURE.md](ARCHITECTURE.md) · Beta: [BETA.md](BETA.md) ·
> Design: [DESIGN-SYSTEM.md](DESIGN-SYSTEM.md) (history: [DESIGN.md](DESIGN.md)).

Every phase runs the same gates: checklist first → mock/spec before code →
unit + integration tests, clippy/fmt clean → fresh-install QA in a temp
home → builder bug-hunt before showing → real screenshots/recording,
labelled mock vs real → privacy grep (no personal traces, no telemetry) →
THIRD_PARTY_NOTICES for adapted patterns → **no push/publish without a
verdict** → version + changelog per phase. A phase is done only when its
exit criteria are demonstrated, not merely coded.

Honest starting point: diary + gate + hooks + BossBook core + phone PWA
are live in published releases; proof receipts / hash chain / expiry and
BossBook router+setup are in-tree ahead of publish; npm + binaries are
**not yet published**; hands is a **mock desktop**; phone is LAN/Tailscale
with **no cloud push**.

## Phase 1 — Trust core
BossBook structure (ask-boss router, setup-bossbook, invocation contract,
SCOPE.md) + proof receipts with frozen criteria + hash-chained ledger with
fail-closed expiry. Kills fake-done; the diary becomes proof.

Exit criteria:
- [ ] 9 BossBook skills validate; user- vs model-invoked declared per skill;
      a vague boss request routes via ask-boss to one plain decision.
- [ ] "Done" without a fresh passing receipt renders **UNPROVEN** in inbox
      and brief; stale/forged-mtime receipts rejected; UNKNOWN allowed.
- [ ] Criteria frozen at approval cannot be edited by an agent afterwards
      (boss edit = new diary entry).
- [ ] Ledger chain verifies end-to-end; a tampered entry is reported at
      the exact index by `doctor`; migration preserves existing diaries.
- [ ] Expired asks are BLOCKED (never auto-approved), agent is told, diary
      records the expiry; freeze/unfreeze are chained entries.
- [ ] Fresh-install QA + tests green; release notes label what is new vs
      previously published.

## Phase 2 — Hands that bind
Hands safety contract: snapshot-scoped refs, pre-input guard, diff-only
returns, secret redaction before any tree leaves the machine.

Exit criteria:
- [ ] Snapshot returns `snapshot_id` + scoped refs; bare/stale refs fail
      with typed `STALE_REF`; ambiguous labels fail with
      `AMBIGUOUS_TARGET` + candidates.
- [ ] Layout-shift test (Save moves, Delete lands under cursor): guard
      re-resolves role+label+bounds, sends **nothing**
      (`input_emitted:false`), returns fresh snapshot + plain hint.
- [ ] Approval binds to the approved element; risky/background-stealing
      actions queue a Decision Inbox verdict; planner cannot self-approve.
- [ ] Diary stores snapshot id, selector, action and diff; secrets are
      redacted in tree, diff and audit.
- [ ] Still honestly labelled **mock driver** everywhere until Phase 7.

## Phase 3 — Install like a product
Biome-shape npm platform packages + checksum installers + release matrix.
The install story becomes true.

Exit criteria:
- [ ] `npx crewdiary setup` works on a clean machine with only Node:
      metapackage shim resolves exact-pinned `@crewdiary/cli-<os>-<cpu>`,
      **no postinstall download** (works with `--ignore-scripts`/pnpm).
- [ ] Missing platform package → plain-language error naming the package
      and the fix, non-zero exit, no stack dump; version handshake refuses
      mismatched binary.
- [ ] Release binaries for Windows/macOS/Linux with unified SHA-256
      checksums; shell + PowerShell installers verify checksums; unsigned
      status stated plainly until signing exists.
- [ ] README install doors match reality the day each door opens — no door
      labelled live before it resolves; setup → first verdict < 60s of
      boss effort in fresh-install QA.
- [ ] Publish order scripted (platform packages first, metapackage last);
      rollback/undo (`setup --undo`) verified.

## Phase 4 — Boss surfaces
Phone asymmetric verdict UX + deny-with-note + alert hygiene; CLI
statusline; hook event-map completion.

Exit criteria:
- [ ] Phone: deny is one tap, approve requires unlocked intent, risky
      asks open the full card; deny-with-note reaches the agent; expiry
      countdown visible; silence never approves.
- [ ] Alert hygiene: dedup, quiet hours, snooze, minimum-duration — no
      duplicate buzzing for one ask; still **no cloud push** (LAN/Tailscale
      PWA; WebPush only if it stays self-hosted/local-first).
- [ ] `crewdiary statusline`: pending verdicts · trust · freeze state,
      config preview before merge.
- [ ] Hook event map: SessionStart bootstrap (BossBook routing),
      PermissionRequest gate, PreCompact backup, Stop validation —
      gate-capable vs report-only labelled per harness.
- [ ] Screenshot gate (DESIGN-SYSTEM.md) passes for app, phone, CLI.

## Phase 5 — Memory moat
Precedent receipts + admission policy + consolidate dry-run; provenance
links from verdict → session → proof.

Exit criteria:
- [ ] Every precedent application carries a "why this applied" receipt the
      boss can inspect and revoke in one action.
- [ ] Admission policy: a verdict becomes precedent only by boss action or
      boss-set threshold; supersede-never-delete; history stays readable.
- [ ] `consolidate --dry-run` shows proposed merges/supersessions and
      changes nothing; applying is a boss verdict, ledger-stamped.
- [ ] Interruptions-saved metric (opt-in local) is visible to the boss;
      repeat identical asks trend to zero in beta.
- [ ] No precedent can widen autonomy/budget or override standing orders,
      freeze, or expiry — tested.

## Phase 6 — Measured claims
Eval harness with deterministic graders; BossBook lift measured, not
simulated; no-slop countable tests; screenshot proof attached to verdicts;
optional Telegram verdict adapter.

Exit criteria:
- [ ] Trap evals run against fresh agents with/without BossBook; pass
      rates + sample sizes published in-repo; simulated results retired or
      labelled simulated.
- [ ] Evidence tiers in the diary (receipt / screenshot / claim) — claims
      never render as proof.
- [ ] No-slop design checks are countable and run in CI where mechanical;
      visual verdicts attach a real screenshot.
- [ ] Telegram adapter (if shipped): allow/deny/always cards, always-allow
      = scoped, expiring diary rule; local-first core unchanged, adapter
      off by default.
- [ ] Every public claim in README traces to a measured result or is
      labelled aspiration.

## Phase 7 — Real drivers + launch
Real hands drivers behind the Phase 2 contract (Linux AT-SPI first —
testable in CI-like environments — then Windows UIA, macOS AX); combined
demo; launch pack; vertical rule packs after.

Exit criteria:
- [ ] Linux AT-SPI driver passes the Phase 2 contract tests against real
      apps (stale ref, ambiguity, layout shift, diff, redaction).
- [ ] Windows UIA / macOS AX drivers ship only when they pass the same
      contract on real hardware; until then labelled coming, mock retained
      for demo/tests.
- [ ] Permissions doctor explains OS accessibility grants in plain words;
      missing permission fails closed with the fix named.
- [ ] Combined demo (setup → ask → phone verdict → proof → diary) recorded
      from the real app, generic data, labelled honestly.
- [ ] Launch pack ready (Show HN / release notes / beta findings from
      BETA.md); 10-user beta exit review done before public launch claims.

## Non-goals (all phases)
Chat UI, orchestrator, model routing, cloud accounts/dashboard/sync/push
relay, telemetry, generic task manager, app-store builds before demand.
Every feature must serve **Report. Ask. Remember.**

## Risks
- Scope creep into a generic planner — the loop test rejects it.
- Auto-resolution eroding trust — boss-set rules only, logged, reversible.
- Tunnel/adapter surface expanding attack area — agent-safe verbs, tokens
  per agent/device, off by default.
- Install claims running ahead of reality — Phase 3 exit criteria gate
  the README doors.
- Design drift across app/phone/CLI/README — one design system +
  screenshot gates (DESIGN-SYSTEM.md).

---

## Archive — earlier roadmap notes (2025-12-25 grill, preserved)

The notes below predate the Super App Plan. Items since shipped (MCP
server, hooks, desktop notify, phone PWA, Decision Memory, hash chain)
are covered by the phases above; the grill questions remain the standing
uninstall test for every release.
### Grill + brainstorm (2026-12-25)

## The grill: why would a stranger uninstall in 60 seconds?
1. **Empty first run.** No agents = empty brief = "so what?" Mitigated: demo seed;
   next: `crewdiary init` guided first-agent setup + copy-paste agent snippet.
2. **Agents don't log themselves.** Value depends on wiring. Next: MCP server
   (native tool calls, no shell), hooks for Claude Code/OpenCode, `crewdiary
   snippet <tool>` printing ready config.
3. **No notifications.** Decisions wait silently. Next: optional local desktop
   notify on high-urgency decision (still zero network).
4. **Terminal-only home.** HTML dashboard is a file, not a place. Next: ratatui
   TUI brief; later optional localhost dashboard with decide buttons.
5. **Trust.** "Another agent tool?" Answer must stay: local-first, zero network,
   append-only, agents can't promote themselves — keep proving it in README/tests.
6. **Windows path.** HOME fallback fixed; test on Windows CI before claiming it.

## Shipped in 0.2.0
Weekly review, agent report card, recurring jobs (daily/weekdays/weekly +
due list + per-job token cap), Decision Memory in inbox (similar past answers),
doctor health check, single-file export/import backup, deep-audit hardening
(negative/NaN budget bypass, path traversal, ANSI injection, race-safe
decide/run-end, DB-level append-only triggers, indexes, busy timeout).

## Follow-up ideas, ranked (impact / effort)
| Idea | Impact | Effort | Notes |
|---|---|---|---|
| MCP stdio server (agent surface only) | High | Med | The wiring unlock; tools = log/decision/guidance/budget |
| `crewdiary init` + snippets per agent tool | High | Low | Kills empty-first-run |
| TUI Morning Brief (ratatui) | High | Med | The screenshot/share surface |
| Desktop notify on high-urgency decision | Med | Low | Local only, opt-in |
| Decision Memory auto-approve routine (opt-in, rules + history match, always logged) | High | Med | Moat layer 1; human sets thresholds, never silent |
| Report card trends + budget forecasting | Med | Low | "claude-code burns cap by Thursday" |
| Job runner hooks (due jobs → decision request) | Med | Med | Guardrails: cap + autonomy gate |
| Tunnel for cloud agents (per-agent token, agent-safe actions only) | High | High | Moat/trust sensitive; design doc first |
| Provider usage adapters (poll cost APIs, keys local) | Med | High | Only with explicit user keys |
| Open protocol spec (5 verbs, versioned) | Med | Low | Moat layer 3; publish spec in repo |
| Job/guardrail template gallery | Low | Med | Moat layer 4; after users exist |
| Signed ledger export (hash chain) | Med | Med | Audit trust for teams later |

## Moat sequence
1. Decision Memory (started: similar-past surfacing) → routine pre-approval.
2. Agent Report Card (started) → trust scores guide autonomy suggestions.
3. Open protocol → other tools speak crewdiary.
4. Template marketplace → only after a user base; never before.

## Risks
- Scope creep into generic task manager — every feature must serve the loop.
- Auto-approve eroding trust — opt-in, logged, reversible, human thresholds.
- Tunnel expanding attack surface — agent-safe surface only, tokens per agent.
- Name/search: crewdiary is clean today; keep publishing to hold it.

## Reference lessons applied (2026-12-25, 4 planner reels)
Shipped locally (0.2.1 candidate, awaiting design review): Day Score
ring, brain-dump capture (`crewdiary dump`), week strip, streak chip, Ledger
Pixels heatmap, crew success bars, sky-by-hour + night toggle, all-clear card.
Positioning lesson: every reference sells calm + one screen + personal system;
crewdiary's wedge stays the same calm for a human *plus their agents* — the
only planner whose crew writes the diary. Future: AI-interview onboarding
(`crewdiary init` asks 5 questions, writes guidance + first plan), shareable
Morning Brief card image, personalisation (accent colour/name in brief).

## Mobile path (2026-12-25)

Now: installable phone PWA (pairing, read-only default, decide opt-in)
+ responsive glass desktop (windows stack on small screens).
Later: Tauri mobile shell (iOS/Android) reusing the same Rust core +
glass UI, only after desktop installers ship via GitHub Releases and
there are real users asking. No app-store build before that; the PWA
is the honest mobile app today. Push stays local/web-notification;
true APNs/FCM would need a hosted relay (documented, not built).
