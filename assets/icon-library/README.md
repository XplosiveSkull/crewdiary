# Icon library

Single source of truth. Never redraw an icon inline, never use initials for an agent.

## brand (1)

`crewdiary`

## ui (80)

`activity`, `archive`, `arrow-right`, `arrow-up`, `bell`, `book-open`, `bookmark`, `bot`, `brain`, `calendar-check`, `calendar-days`, `chart-column`, `check`, `chevron-right`, `circle-check-big`, `circle-dot`, `clock`, `database`, `download`, `ellipsis`, `external-link`, `eye`, `feather`, `file-text`, `flag`, `flame`, `gauge`, `grip-vertical`, `hand`, `history`, `hourglass`, `house`, `inbox`, `info`, `keyboard`, `layers`, `leaf`, `link`, `list-checks`, `list-todo`, `lock`, `message-circle`, `mic`, `monitor`, `moon`, `notebook-pen`, `notebook-tabs`, `palette`, `paperclip`, `pause`, `pencil`, `pin`, `play`, `plug-zap`, `plus`, `refresh-cw`, `search`, `send`, `settings`, `shield-check`, `smartphone`, `sparkles`, `square-pen`, `stamp`, `star`, `sun`, `target`, `terminal`, `timer`, `trash-2`, `triangle-alert`, `trophy`, `undo-2`, `upload`, `users`, `waves`, `wifi-off`, `workflow`, `x`, `zap`

## agents (36)

`claude-code`, `claude`, `cline`, `codex`, `copilot`, `crewai`, `cursor`, `deepseek`, `devin`, `discord`, `docker`, `gemini`, `generic-agent`, `github`, `gitlab`, `grok`, `hermes`, `huggingface`, `langchain`, `linear`, `mcp`, `meta`, `mistral`, `n8n`, `notion`, `ollama`, `openai`, `opencode`, `perplexity`, `qwen`, `replit`, `rust`, `telegram`, `whatsapp`, `windsurf`, `zed`

## illustrations (3)

`blank-journal`, `calm-diary`, `crew-waiting` — original crewdiary line vectors (MIT), empty states only.

## Rules
- Brand: `brand/crewdiary.svg` is the locked logo, byte-identical everywhere (rail, favicon, README, app icon).
- UI: Lucide stroke icons (ISC, lucide-static), one weight/size per surface.
- Agents: real brand marks (Lobe Icons MIT / Simple Icons CC0 geometry; trademarks belong to owners, identification only). Unknown agent -> `agents/generic-agent.svg`, never initials.
- Adding an icon: add file here + regenerate manifest.json + update docs/THIRD_PARTY_NOTICES.md in the same change.
