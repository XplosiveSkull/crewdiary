# Crewdiary Roadmap — grill + brainstorm (2026-12-25)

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
