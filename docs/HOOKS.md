# Auto-log hooks — agents write the journal

crewdiary is not a chat app, not a terminal, and not a model proxy.
Your agents keep their own brains and interfaces. They report to
crewdiary journal: hook events in, structured diary entries + gate out. Not a tunnel, not chat.

```
Claude Code ──hooks──┐
Codex ───────hooks───┤
OpenCode ────plugin──┼──► crewdiary hook <source> ──► diary (append-only)
Generic ─────wrapper─┤         │
Cloud agent ─webhook─┘         └─ risky action? ─► decision inbox ─► boss verdict
                                                        approve = run · reject/timeout = blocked
Muse (closed) ── skill/CLI reporting only (no hook exists to gate with)
```

## The gate

`crewdiary hook <claude-code|codex|opencode|generic>` reads the
agent's hook JSON from stdin:

- **Session start/stop, tool use, prompts** → auto-logged to the diary
  (runs opened/closed, one-line summaries; prompt heads capped at 160
  chars — the diary is not a prompt hoard).
- **Risky pre-tool actions** (publish / deploy / delete / spend /
  push / …) → a high-urgency decision lands in your inbox and the
  hook **blocks** until you approve or reject in the app or with
  `crewdiary decide <id> approve|reject`. Exit `0` = allow,
  exit `2` = blocked, reason on stderr (the agent reads it).
- **Non-risky actions** log and allow immediately — no friction.
- **Timeout** (default 240s) and **malformed payloads** fail closed:
  blocked, with the reason told to the agent.
- **Self-approve is impossible**: the hook surface has no approve
  verb, and a verdict recorded in the requesting agent's own name is
  refused by the gate. Tested.

### The leash (autonomy decides what gates)

| Autonomy | Risky (soft) | Destructive/spend (hard) |
|----------|--------------|--------------------------|
| `watch`  | report only  | report only              |
| `ask` (default) | **gate** | **gate**            |
| `auto`   | allow + log  | **gate**                 |

Hard patterns include `rm -rf`, `drop table`, `terraform destroy`,
`kubectl delete`, force-push, `mkfs`, … Soft patterns include
`publish`, `deploy`, `git push`, `send email`, `payment`, `delete`, …

Your own patterns (human-only):

```sh
crewdiary gate                              # show leash, patterns, timeout
crewdiary gate patterns --add "ship to prod"
crewdiary gate patterns --add "!wipe the bucket"   # ! = hard
crewdiary gate patterns --reset
crewdiary gate timeout 120                  # seconds before fail-closed
```

## Connect (copy-paste snippets)

```sh
crewdiary connect add claude-code   # registers agent + prints hook config
crewdiary connect snippet codex     # just the snippets
crewdiary connect snippet opencode
crewdiary connect snippet generic
```

Or use the app's Connect sheet — same snippets, with honest labels:

| Agent | Capability | How |
|-------|-----------|-----|
| Claude Code | **gate-capable** | `PreToolUse` hook in `~/.claude/settings.json` (matcher `.*`, timeout 600s) |
| Codex | **gate-capable** | `PreToolUse` in `~/.codex/hooks.json` — today Codex gates Bash; the surface is young and expanding |
| OpenCode | **gate-capable** | plugin `.opencode/plugin/crewdiary.ts`, `tool.execute.before` throws on block |
| Generic / CI | gate **iff** your wrapper honours exit code 2; webhook is report-only | shell wrapper or loopback webhook (`docs/TUNNEL.md`) |
| Muse | **report-only** | closed agent: skill + CLI logging, no hook gate exists |
| Hermes / Cursor / Gemini / MCP | report-only | instruction block + MCP tools (no approve verb, by design) |

First hook contact auto-registers the agent on the `ask` leash with a
safe budget cap, so the tunnel works before you finish connecting.
Once you connect with a token (`crewdiary connect add …`), the hook
must present it via `CREWDIARY_AGENT_TOKEN` — the snippets show where.

## Live feed

The app (`crewdiary app`) shows a **JOURNAL LIVE** strip: hook reports
and gate verdicts stream in as they happen (4s refresh, typed notes
survive re-renders). Gate decisions appear in the Decide hero with the
full command in a mono block. `/api/state` carries the same feed as
`feed[]` for anything else on your machine.

## Honest limits

- Hook APIs are young. Codex hooks currently gate Bash; other tools
  may slip past the gate until Codex widens coverage. Claude Code and
  OpenCode gate every tool the matcher/plugin sees.
- Pattern matching is substring-based, not a sandbox. A determined
  agent can phrase around it (`python -c …`). The gate is a boss's
  checkpoint for honest agents, not a security boundary against a
  hostile one. Keep autonomy on `ask` for agents you don't fully trust.
- The gate blocks the agent's tool call while it waits. If you're
  away, the timeout blocks the action — the agent is told why and can
  ask again. Nothing risky runs unattended by default.
- crewdiary never sees your model traffic, prompts in full, or API
  keys. Local SQLite + Markdown only, zero external network.
