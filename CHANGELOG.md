# Changelog

## 0.25.0 — 2027-01-02 — Providers: the switch that asks the boss
- **Provider switch core (Phase 1)**: Claude Code, Codex, Gemini CLI and OpenCode switch between ~20 presets (Anthropic, OpenAI, Kimi, DeepSeek, GLM, MiniMax, OpenRouter, Bedrock, NIM, SiliconFlow, Groq, Together, Fireworks, Mistral, xAI, Gemini, Qwen, StepFun, Ollama, LM Studio, Custom) — pick preset, paste key, diff preview, approve. Key-fields-only edits preserve hooks/MCP/comments where the format allows (JSONC/TOML limits stated in-app); atomic write, backup before every switch, one-click undo.
- **Boss gate**: agent-requested switches (`crewdiary provider request`) land in Decide and execute only on boss approval with the key presented at approve time — keys are never stored in the diary, ledger, settings or exports (masked ••••last4 only), only in the tool's own config. Every switch/undo/import writes a diary receipt; precedent counts shown on the sheet.
- **Import existing**: current tool config imported read-only as saved "default", nothing overwritten. Providers screen in the glass GUI (light + dark); quota/balance honestly labelled unknown until Phase 2.
- GitHub-only release: crates.io publishing paused until publisher info + credits are added.

## 0.24.1 — 2027-01-02 — Installer release + CI green
- **App installer release**: standalone Tauri app version synced across core, desktop shell and npm wrapper; Linux `.deb` installer built and attached to the GitHub Release with `SHA256SUMS`. Windows NSIS / macOS `.dmg` / AppImage build in CI once the app-release workflow is pasted and the version tag is pushed; Microsoft Store MSIX route remains prepared in `packaging/msix/`.
- **CI flake fixed**: integration tests no longer collide on pid-derived ports (tunnel + phone tests shared one port under parallel runs) — every test now takes a unique free port, HTTP reads time out instead of hanging, and the hands verdict window is hardened for loaded CI runners. CI green.

## 0.24.0 — 2027-01-01 — Standalone app (Tauri), zero terminal
- **crewdiary app**: Tauri v2 native window wrapping the same Apple-glass GUI + Rust core in-process (token-guarded loopback, no browser, no console on Windows). Tray icon with pending-verdict tooltip + Open/Freeze/Start-at-login/Quit, native notifications when decisions arrive, single-instance, window size/position remembered, close-to-tray, `crewdiary://` deep link, auto-updater wired to GitHub Releases (signing key is a maintainer secret step — see docs).
- First-run welcome in the GUI: connect agents (all 14 skills) → test verdict → Decide screen. Errors as GUI cards, never terminal text.
- Core refactored to a library (`src/lib.rs` + `desktop` facade); CLI unchanged for agents. Installer targets: Windows NSIS .exe, macOS .dmg (arm+intel), Linux AppImage+.deb via CI app-release workflow.
- **Microsoft Store route prepared**: MSIX packaging in `packaging/msix/` (manifest with Partner Center identity placeholders, exact CD-logo assets, `pack.ps1` builds unsigned `.msix`/`.msixupload` on a Windows runner; the Store signs on publish, giving a verified publisher with no SmartScreen warning). Store listing + privacy pack prepared; submission is a maintainer account step.

## 0.23.1 — 2027-01-01 — Full-test flaw fixes
- Settings view no longer renders shifted with a blank band (`#settings` hash anchored to the card id; renamed).
- Decide note placeholder and Journal live-log labels no longer truncate.
- `shift ack` accepts the `.md` packet path (resolves the `.md.json` sibling).

## 0.23.0 — 2027-01-01 — One setup, fourteen skills, finished glass
- Single-touch setup now installs **all 14 skills** into every detected agent (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse): BossBook's nine rules plus the five memory skills from 0.22.0 (already-answered, scarbook, receipts, shift-change, context-diet). Idempotent, config backups taken, `crewdiary setup --undo` restores configs byte-identical and removes only the skills setup added.
- GUI glass finalised: legacy CSS generations deleted, one glass token block in `src/app_page.html` is the only token source; Apple-premium glass across Decide, Journal, Planner, Settings, light + dark. A blocked-localStorage kill-switch that could blank every view is fixed; deny-with-note added to the GUI.
- Install doors hardened: release workflow gains a combined `SHA256SUMS.txt`, macOS arm64 runner pinned; install scripts and the npm shim verify SHA-256 before extracting. README install doors label exactly what is live.
- Security audit sweep (2027-01-01): OS-CSPRNG tokens fail-closed on every platform, agent-token verifier no longer self-presents, optional CREWDIARY_BOSS_TOKEN guard + honest trust-boundary copy, atomic ledger transactions, import column allowlist + export secret exclusion, gate evasion shapes + empty-hook fail-closed + auto gated on publish/delete/payment, phone cookie 30 days + LAN trusted-network warning, GUI hash routing + error state, app-token redirect/cookie, telegram token off argv, 0700/0600 data permissions, hook secret redaction, proof receipts pinned/self-graded labels, cargo-audit CI job. Behaviour: auto agents now stop for publish/delete/payment; empty hook payloads block.
- Tests 103/103 unit + 40/40 integration, clippy clean, full-app recording test 70/70 checks pass.

### Not in this release (honest labels)
- Windows/macOS release binaries: workflow prepared, awaiting maintainer workflow paste + tag build. Linux release asset is older v0.21.0; crates.io is newest.
- npm package: built, unpublished — needs maintainer npm account; publishes only after matching release assets exist. Phone door is the installable PWA; no APK.
- Measured skill lift: evals remain simulated; live-agent eval pending. No lift number is claimed. Hands still drives a mock desktop; safety contract real.

## 0.22.1 — 2027-01-01 — Apple-premium glass UI
- GUI redesign: frosted glass panels over calm blue-grey ambience, one design-token source (DESIGN.md), airy spacing with zero empty card halves across Decide, Journal, Planner and Settings, light + dark.
- Audit fixes: decision badge and headline share one count, stat tiles replaced by a single truth line (numbers rendered once), contrast raised to WCAG AA on every text token, Reject strengthened, accent default aligned to the CD blue.
- README GUI screenshots refreshed from the real glass app. Legacy CSS generations remain aliased under the token layer; their deletion is a documented follow-up cleanup.

## 0.22.0 — 2027-01-01 — Memory that enforces (five skills, one ledger)
- Already Answered (`crewdiary answered check|add|list|hook`): ask-gate over the decisions store + captured answers; ALREADY_ANSWERED cites the boss's exact words, STALE asks as a change, supersession never edits history. AskUserQuestion blocked at the hook gate.
- ScarBook (`crewdiary scar detect|record|check|list`): corrections (Tanglish included) compile to the smallest trap; repeats block in the PreToolUse hook with the boss's words cited.
- Shift Change (`crewdiary shift make|ack`): judgement handoff packet, incomplete refused, readback ack, expiry fail-closed.
- Context Diet (`crewdiary diet`): budget-capped world model, estimated savings labelled as estimates.
- Receipts skill wired to existing `crewdiary proof`; five skills in `skills/` beside BossBook; PRD in docs/PRD-five-features.md. No schema migration — new ledger event kinds only.

## 0.21.1 — Icon + design consistency
- Phone PWA icon is now the locked CD brand asset byte-for-byte (assets/crewdiary-logo.svg via include_str!), replacing a hand-drawn variant; favicon + apple-touch-icon added to phone pages.
- Design tokens aligned to docs/DESIGN-SYSTEM.md values (phone dark palette, per-surface Approve/Reject); doctor no longer prints raw CSS.

## 0.21.0 — Real drivers + launch prep
- Linux AT-SPI readiness probe in `hands doctor` (library + session bus); Windows UIA / macOS AX honestly labelled not wired, behind the same safety contract.
- Launch pack drafts (docs/LAUNCH.md) — nothing posted; maintainer's own words rule.

## 0.20.0 — Measured claims
- Eval harness (evals/): 8 trap definitions, deterministic grader, lift method with INCOMPLETE labelling — simulated results are never presented as measured lift.
- Telegram verdict adapter (`crewdiary telegram --decision N [--dry-run]`); token from @BotFather, local-first, dry-run safe.

## 0.19.0 — Memory moat
- Precedent admission policy (boss-marked immediate; otherwise 3 consistent boss verdicts/90d, contrary resets, hard-risk never auto), recall receipts, `precedent consolidate --dry-run` supersede-never-delete proposals.

## 0.18.0 — Boss surfaces
- Phone: deny-with-note, asymmetric friction (high-urgency approve = two taps, reject = one), alert hygiene (quiet hours/snooze/min-wait/dedup).
- `crewdiary statusline` one-line segment (FREEZE first, pending verdicts, trust).
- Design tokens source (src/tokens.rs) + screenshot gates (docs/DESIGN-SYSTEM.md).

## 0.17.0 — Install like a product
- Biome-shape npm packaging scaffold (packaging/npm-biome/): metapackage + platform packages, no postinstall download, version-mismatch refusal. Not published yet — needs npm scope verification.
- Release workflow + checksum installers in repo (workflow push needs maintainer permission).

## 0.16.0 — Hands that bind
- Safety contract: snapshot refs @s1:e8, STALE_REF/AMBIGUOUS_TARGET, pre-input guard (input_emitted:false on layout shift), diff-only returns, secret redaction, background-steal always asks.
- `crewdiary hands snapshot|act` CLI with approval loop through the Decision Inbox.

## 0.15.0 — Trust Core: proof receipts, hash-chained diary, BossBook system
- Proof receipts + frozen criteria: freeze plain-language criteria on a decision (`crewdiary proof freeze`), agents attach mechanical receipts (`proof capture --label tests -- cargo test`), `proof check` gives PASS/FAIL/UNKNOWN per criterion; stale or failing proof marks the ask UNPROVEN in brief/inbox/phone. Criteria revision is boss-only and diary-recorded.
- Hash-chained verdict ledger: every diary event chains to the previous hash (pre-0.15 history backfilled, preserved); `crewdiary doctor` verifies the chain and names the first broken entry. Approval expiry fail-closed (high 4h / normal 24h / low 72h): silence blocks, never approves; phone cards show the countdown.
- BossBook becomes a system: ask-boss router + setup-bossbook skills (9 total, embedded in setup), invocation contract, SCOPE.md admission bar, SessionStart bootstrap routing agents to the rule book.
- Patterns adapted with attribution (THIRD_PARTY_NOTICES.md): mattpocock/skills, superpowers, agent-done-or-not, proof-loop, Aegis — all MIT, own code/words.

## 0.14.0 — Phone verdict, BossBook in setup, hands, one-command install
- Phone verdict first-class: verdict-first phone screen (big plain-language cards with context, one-tap Approve/Reject, result + all-clear states), QR pairing with plain steps, report-only default, hashed single-use codes, revoke. LAN/Tailscale only — no cloud push relay.
- Single-touch onboarding: `crewdiary setup` connects every detected agent (gate hooks where supported), installs the BossBook rule book (7 skills, embedded in the binary) into Claude Code/Codex/Muse skills folders, proves the gate with a test decision, offers phone pairing, prints a plain-words summary; one undo reverses everything. Idempotent.
- `crewdiary hands` (tappra merged, one repo one crate): click/type with risky verbs stopping in the Decision Inbox (CLI or phone verdict), deny-list, kill switch, audit ledger. Honest limit: mock desktop + offline planner; real desktop driver not wired yet.
- Easy install: npm wrapper (`npx crewdiary setup`, downloads the ready-made binary), GitHub Release binaries for Windows/macOS/Linux with checksums, download-mode install scripts. Unsigned for now (SmartScreen/macOS warnings possible).

## 0.13.3 — Logo/icons fix, full audit, credits
- App rail logo + favicon now use the exact locked CD mark (no crooked embedded copy, no crop/stretch); icon-library brand SVG synced byte-identical; one icon-size grid across nav, agent tiles, search and buttons; emoji glyphs removed; boss avatar is a user icon; mobile Standing Orders order fixed.
- Full codebase bug sweep + audit: tests, clippy, security and privacy checks (see release notes).
- Credits section added: created and maintained by XplosiveSkull.
- Audit fix: report-card date no longer hardcodes a timezone (uses your saved timezone or this machine's); GitHub clone build fixed (base64 assets decode to the right path).

## 0.13.2 — Repo polish: logo + README
- Logo redrawn as clean geometry (symmetric C arc, straight D stem, dot seated on the bowl axis, optically centred); SVG + PNG assets regenerated consistently for app, README and crates.
- README: centred badges, current status, contributing guide, stale demo text removed.

## 0.13.1 — Cross-links + screenshots (docs only)
- README: crates.io + GitHub badges/links both ways, real-app screenshots and demo recording (generic demo data).
- Cargo metadata: repository + homepage point to the GitHub repo.

## 0.13.0 — Steal list: easy setup, claims, handovers, QR pairing
- QA fixes: `crewdiary brief | head` no longer panics (SIGPIPE default restored); `pair list` shows pending pairing state before redemption; app search shows a live match count (Esc clears); pair warns when the detected address is not LAN/Tailscale.
- Setup prompt: `crewdiary setup-prompt` + README copy block — paste one prompt, your agent sets up its own boss (privacy lines, keys never in chat, doctor + test-gate proof, agent never self-approves).
- `crewdiary setup [--yes] [--undo]`: detects Claude Code/Codex/OpenCode/Cursor/Gemini/Hermes/Muse, connects all idempotently with config backups, installs skill/instructions + gate hooks where supported, writes a setup manifest, ends with doctor + test gate. Undo restores configs byte-identical and revokes setup tokens.
- Claim leases: `log claim/continue/release/stuck/done` on plan tasks, 45-minute lease + heartbeat + expiry auto-release, atomic first-claim-wins, holder + countdown on board/brief, boss-only force-release.
- Handover packets: tried/failed/next required on release/stuck, pinned by git commit + SHA-256, delivered/seen/decided tracked separately, next claimer reads it first.
- QR pairing: `crewdiary pair` (QR + URL + short code), per-device token, report-only default scope, boss-only scope flip + revoke, LAN/Tailscale hub guidance.
- Secret guard on agent-written notes/decisions/handovers: key shapes blocked before the ledger, nothing stored (safety net, not a guarantee).

## 0.12.0 — Engine build (~9.3 MB, real value only)
- Precedent Engine v2: boss-marked rules auto-answer soft gates, diary-stamped, revocable; hard actions never auto.
- Standing Orders enforced in the gate for every autonomy (keyword + `regex:` lines), red-stamp context.
- Trust dial: level + reasons per agent; probation demotes auto→ask in the gate.
- Panic Freeze (app + CLI): blocks every agent tool call until the boss unfreezes.
- One-click Claude Code hook install (settings merge + backup) and Test gate in the app (works on a fresh install: the test agent auto-registers on Ask).
- Report-card PNG export, connect QR, zip backup, full-text diary search (`crewdiary search`).
- Full icon library (120), logo and Geist/Instrument Serif fonts embedded and served by the binary.


## Unreleased — Phase 1 hero flow (PRD approved 2026-12-25, verdict pending)

- Refine within 10MB budget (2026-12-26, binary 5.0MB): Precedent chip on
  Decide rows (past similar call from the real ledger), Standing Orders
  module in the app (boss-only save, agents read), per-agent trust record
  chips (real approved/rejected counts, probation note, no fake score),
  keyboard `/` search + `?` shortcuts (still no single-key approve), and
  visual fineness: layered shadows, meaning-only glow on the waiting
  queue/approve, focus rings, tabular numbers.

- Polish + modules + live monitor (2026-12-26): fineness pass vs mock
  (dateline, urgent pill, status-dot truth, mobile queue head, dark
  contrast, empty-state vector). Icon library 81 -> 120 (80 Lucide ISC
  UI + 36 agent marks + 3 original illustrations + brand). FounderOS-style
  drag-drop dashboard modules (order saved locally), live action/log
  monitor (5s poll, pause, Decisions/Runs/Journal filters, fresh-row
  highlight). Lightweight: single Rust binary, vanilla JS, no framework.
- Privacy scrub: removed all maintainer/personal traces from app, demo,
  docs and examples. Fresh installs start empty with only the user's own
  data; demo data is explicit (`demo seed`) and labelled. No telemetry;
  network features are loopback by default, LAN/tunnel opt-in only.

- Approved mock is the visual contract. Fixed truncated
  nav + missing badge (render crash), restored exact CD logo tile, agent
  tile colours per mock, removed single-key approve/reject, Decide
  double-submit lock, loading/empty/no-match/error-retry/offline states,
  44px touch targets, functional Settings section. Tests 34/34.

## 0.10.0 — Paper Ledger (unpublished, verdict pending)

- New app design, approved from the unslop mock
  (2026-12-25): diary = paper. Warm off-white canvas with paper
  grain, Instrument Serif diary headline, Geist UI type, amber
  accent used as seasoning, Decide as numbered ledger rows (not
  tiles), no welcome banner, numbers once. Dark-dashboard
  generations (amber hero / v10 near-black) removed.
- Phosphor icons (MIT) in the rail; Geist + Instrument Serif
  (OFL 1.1) bundled inline — zero network, works offline.
  See docs/THIRD_PARTY_NOTICES.md.
- Accent colour picker (swatches + custom + match device);
  Approve green / Reject red stay locked. Locked CD logo in rail.
- Journal/planner intact: drag-drop crew board (moves are ledger
  events), brain dump, assign, decision journal, boss view,
  report, connect wizard with honest gate/report-only labels.

## Superseded unreleased — v10 premium UI overhaul (rejected: "pure AI slop")

- One token system replaces the three stacked CSS generations:
  near-black #0f0f10, one saturated accent hero (decisions waiting),
  rest neutral, bold numbers/small muted labels, white-pill active
  nav in every theme, pill geometry, no rainbow icon tints, no
  glass-everywhere. Blush/Sky/Dark Night restyled in the same system;
  Paper/Night/Auto folded into them.
- Hero is the single Approve/Reject surface (inbox starts at #2);
  all-clear hero goes calm neutral. Fake "Trust Score" removed —
  KPI cards show real counts only, day score appears once.
- Planner bars are honest task order (no invented clock times);
  accent picker shows all colours, follows into focus/selection/
  bars/avatars, hero text flips by luminance; theme+accent apply
  before first paint (no sky flash). Logo2 CD + blue dot asset in
  rail, favicon and phone icon. Phone PWA: near-black, Approve
  green / Reject red locked. Board cards move by arrow keys too.

## Earlier unreleased — amber hero design lock (verdict pending, not published)

- New default **Amber Hero** theme from the design-reel mock: near-black
  charcoal, one saturated hero accent card ("N decisions waiting on
  you" + next decision with green Approve / red Reject), Crew Today +
  Trust Score cards, white-pill sidebar with CD logo, greeting hero.
- Accent picker dots in the top bar (amber/blue/pink/purple/green):
  one colour change drives hero + accents everywhere; semantic
  approve/reject colours stay locked. Sky/Blush/Paper/Night/Dark Night
  themes unchanged in Settings.
- Planner timeline: one row per agent, muted task bars, hour grid,
  live Now marker; bars drag to the board below to reschedule.
- Journal/planner framing throughout (Decide / Journal / Planner /
  Crew / Report / Settings). No tunnel framing.

## 0.9.0 — journal/planner fixes (unpublished, verdict pending)

- Framing corrected: journal + planner + drag-drop crew board for you
  and your AI team. Not a tunnel, not chat, not a calendar replacement,
  not board parity with Linear. LIVE TUNNEL strip renamed JOURNAL LIVE.
- 3-column drag-drop board lens (To do / Doing / Done) over crew tasks;
  moves are ledger events.
- Decision journal view: why each call was made, who approved.
- Accent colour picker (swatches + custom + match device); approve
  green / reject red stay locked. CD logo in the rail.
- Structured auto-log entries (did / decided / blocked / spent);
  demo seed starts with board + decision journal alive.
- One-line positioning in app + README; solo-builder audience stated.


## 0.8.0 — One Tunnel MVP (unreleased, awaiting verdict)

- **Hook receiver**: `crewdiary hook <claude-code|codex|opencode|generic>`
  reads hook JSON on stdin and auto-logs sessions/tool use to the diary.
  No chat UI, no terminal, no model proxy — agents report through one door.
- **The gate**: risky pre-tool actions (publish/deploy/delete/spend/push…)
  file a decision and BLOCK until the boss approves/rejects or the
  timeout fails closed. Exit 0 = allow, exit 2 = blocked with the reason
  told to the agent (Claude Code/Codex/OpenCode convention). Leash:
  watch = report-only, ask = soft+hard gated, auto = hard only.
  Boss-configurable patterns + timeout: `crewdiary gate`.
- **Self-approve impossible** (tested): the hook has no approve verb, and
  a verdict in the requesting agent's own name is refused. Malformed
  payloads and token failures fail closed on pre-tool calls.
- **Connect snippets**: paste-ready hook configs for Claude Code
  (`settings.json`), Codex (`hooks.json`), OpenCode (plugin TS) and
  generic wrapper/webhook curl — each honestly labelled gate-capable vs
  report-only (Muse = report-only, closed agent). CLI wizard, snippet
  command and app Connect sheet all carry them.
- **Live feed**: `/api/state` gains `feed[]` (hook/gate/tunnel events);
  the app shows a LIVE TUNNEL strip, 4s refresh, typed notes preserved.
- **Merged design** (Design2 Linear layout + Design1 bold icons): left
  icon rail, Decide priority-queue hero with mono gate proposal blocks,
  Crew boss view right, Diary ledger rows bottom, header theme pills
  Auto/Sky/Blush/Dark Night (Paper/Night kept in settings), Dark Night
  graded Linear near-black with hairlines. Premium glass + locked
  semantic colours kept.
- Fix: parallel first-open of a fresh home (hook + app) no longer races
  migrations ("duplicate column").
- Tests 23 → 34 (hook parse/log, gate approve/reject/timeout, risky
  patterns + leash, self-approve, snippet labels, CLI gate end-to-end).
  Docs: docs/ONE-TUNNEL.md. Not published — verdict first.

## 0.7.0 — Premium glass design system (unreleased, awaiting look verdict)

- **Candy pastel killed**: refined neutral palette, one accent, Apple
  system semantic colours (green/red/orange) locked in every theme.
  Icon tiles are neutral frosted glass with tinted bold SVG glyphs —
  popping without gradient candy. No emoji anywhere in the UI.
- **Real glassmorphism**: backdrop blur + saturation, translucency
  layers, specular top-edge highlights, hairline borders, layered
  soft shadows. SF-like typography hierarchy (system font first,
  weights 500/600/700, tight tracking).
- **Transition animations**: staggered panel entrance, spring easing
  on hover/press/sheets/palette/toast, approve/reject card exit,
  theme crossfade (View Transitions where supported),
  `prefers-reduced-motion` respected.
- Icon-first layout and all six themes kept, each premium-graded:
  Auto, Sky, Paper, Night, Blush (muted rose), Dark Night.

## 0.6.0 — Icon-first asymmetric layout (unreleased, awaiting look verdict)

- **Box-box layout killed**: the draggable equal-tile window grid is
  gone. Full-screen asymmetric layout sized by importance — Decide is
  the hero zone, Your Crew + Today support on the right, Diary strip +
  Report Card along the bottom. One spacing scale (4/8/16/24/32).
- **Bold popping icon system**: large gradient icon tiles per module
  and action (hand = decide, crown = crew, sun = today, book = diary,
  trophy = report, bolt = brain dump, plug = connect) in a left icon
  rail with waiting badge — recognisable without reading text.
  Semantic colours locked in every theme (approve green, reject red,
  waiting amber, incl. Blush and Dark Night).
- **Ease/convenience UX**: brain-dump bar in the header, big
  approve/reject verdict buttons, ⌘K command palette, keyboard
  shortcuts shown on the icons (1–5 zones, D dump, A/X verdict,
  C connect), connect/theme as slide-over sheets, mobile icon dock.
- Themes unchanged: Auto (device light/dark + accent), Sky, Paper,
  Night, Blush, Dark Night. Glass identity kept.
## 0.5.0 — Glass desktop workspace (unreleased, awaiting look verdict)

- **`crewdiary app` is now a glass desktop**: draggable/resizable
  module windows (Brief, Decision Inbox, Boss view, Diary, Agents,
  Brain Dump, Report Card), a dock to open/close modules, layout
  remembered per device, top bar hero = "N decisions waiting on you".
  FounderOS-style command centre in one lightweight Rust binary —
  no Electron, no Postgres, no Redis, no account.
- **Grill P0 fixes**: Dark Night/Night contrast (cards, fields, pills
  readable), Blush approve stays semantic green, decision cards carry
  context + options + optional diary note, approve/reject toast with
  **Undo** (history stays in the append-only ledger), theme switcher
  moved into Settings, believable generic demo crew.
- **Connect wizard in the app**: pick tool (detected tools marked),
  name + autonomy (Ask default, budget capped), copy-paste snippet.
- **Themes**: Auto (device light/dark + accent), Sky, Paper, Night,
  Blush, Dark Night. Mobile: windows stack, dock scrolls; phone PWA
  safe-area + tap-target + dark-scheme polish.
- Release profile: LTO + strip for a smaller single binary.

## 0.4.0 — Glass app + installers (2026-12-25)

- **`crewdiary app`**: glassmorphism desktop experience in one binary —
  sidebar crew, Morning Brief, Decision Inbox (approve/reject), Boss
  view, Today, Diary timeline, brain dump, assign task. Serves on
  127.0.0.1 only, per-launch token guards every API call.
- **Themes**: Auto (system light/dark + device accent colour), Sky
  Glass, Paper Journal, Night Command, Blush (pink), Dark Night
  (dark moody). Manual switcher, remembered.
- **Installers**: Linux .deb + tarball with desktop entry; Windows
  zip + install.ps1 (Start Menu shortcut); macOS tarball + install.sh.
  GitHub Actions release workflow builds all three OSes on a version tag.
- Demo seed genericised for public users.


## 0.3.0 — Sky Glass, connect system, phone, tunnel, voice, team (2026-12-25)

### First 4 gaps fixed

Phone/push, cloud tunnel, voice dump, team/multi-user.
All local-first, opt-in, safest defaults.
- **Phone + push:** `crewdiary mobile pair|serve|devices|revoke` —
  installable Sky Glass PWA, 6-digit single-use pairing code (5 min,
  hashed, rate-limited), device tokens hashed + revocable, read-only
  by default (`--allow-decide` explicit), loopback default / `--lan`
  with warning, web notifications. `crewdiary notify on|off|test` —
  daemon desktop pop-ups via notify-send/osascript/PowerShell.
  True APNs/FCM needs hosted relay: design documented, not built in
  (docs/MOBILE.md).
- **Cloud agents:** `crewdiary tunnel guide|status|serve` — loopback
  webhook relayed by user's Cloudflare Tunnel/Tailscale Funnel;
  token mandatory (tokenless refused), 60/min/agent rate limit, 64KB
  cap, audit events, agent-safe verbs only (docs/TUNNEL.md). Daemon
  webhook shares the hardened dispatch.
- **Voice dump:** `crewdiary dump --voice <file>`, `voice add|watch|
  config|status` — pluggable local transcriber (whisper/whisper-cpp/
  vosk auto-detect or custom `{file}` command, no shell), transcript
  -> brain-dump parser -> plan; watch-folder for phone voice notes
  via synced folder, processed/failed moves, never deletes
  (docs/VOICE.md).
- **Team/multi-user:** `crewdiary team add|list|role|disable|enable|
  token|own|whoami` — boss/admin/member/viewer, identity via
  CREWDIARY_USER(+TOKEN) verified on every command, members manage
  own agents only, only boss/admin approve, last-boss protection,
  actor audit in ledger. Single-boss default unchanged (docs/TEAM.md).
- 21 integration tests (4 new: team permissions, voice stub pipeline,
  mobile pairing/read-only/revoke, tunnel token/agent-safe).

### Connect system + daemon

- **`crewdiary connect`** wizard + `connect add muse|hermes|claude-code|
  codex|opencode|cursor|gemini|mcp|generic|api-provider`: detection,
  per-agent token identity (SHA-256 hash stored, shown once), autonomy
  default Ask, budget cap default on (5M tokens/day), copy-paste
  instruction block + MCP config JSON, `--write-to` opt-in file write,
  `connect test` round-trip, `connect revoke` (token dies immediately).
- **`crewdiary mcp`** stdio MCP server, agent-safe tools only
  (log/decision/note/budget/guidance/plan + own tasks) — no
  approve/autonomy/budget tools, test-enforced.
- **Agents maintain their own day**: `log task-add/task-done/task-list`
  (own tasks only); snippet protocol = session-start run + tasks,
  notes/decisions during, run-end summary. Brief/widget/journal reflect
  it automatically.
- **`crewdiary daemon start|stop|status|run|install-guide`**:
  background tracking surviving app/widget close — due jobs, budget
  80/100% alerts, high-urgency decisions, stale runs, day-end journal
  draft, link sync, widget regeneration; PID/log/state files; optional
  loopback-only webhook (off by default, token required).
- **`crewdiary link add ics|todo|notes`**: read-only, idempotent sync of
  calendar events, markdown checkboxes and recent notes into
  plan/journal.
- Guide + threat model: docs/CONNECT.md.
- **Boss view** in brief/dashboard/widget (did/doing/blocked/waiting/
  open tasks per agent) + coming-up reminders.
- `crewdiary assign <agent> "task" [--due] [--at] [--priority]` and
  `crewdiary task list|reassign|reschedule|priority|cancel|done`;
  `crewdiary schedule add "09:00 dentist"` + daemon 30-min reminders
  (local only; no OS pop-ups). 17 integration tests.

### Live widget

- **Live widget mode** ("taskbar/home screen live run
  aaganum like a widget"): `crewdiary widget` compact Sky Glass card
  (Day Score ring, waiting count + top decision, running agents, today,
  streak) as single-file auto-refreshing HTML; `--watch` regenerates it
  live, `--serve` hosts it on 127.0.0.1 only (opt-in, the only network
  crewdiary opens), `--term` live ANSI card for tmux/small terminals
  (`q` quits). Pinning guides + honest OS limits in `docs/WIDGET.md`.
  Read-only by design — decisions stay CLI human-only actions.

### Sky Glass + brain dump

approved final look and directed publish. Minor bump: new `dump`
command + Day Score + full dashboard redesign since 0.2.0.
- **Mock A Sky Glass coded** (selected design): faithful dashboard rebuild —
  glass sidebar with counts + crew status, greeting + Day Score card,
  command pill, decision cards beside Crew tonight, week strip, pinboard +
  rhythm (pixels/garden), night toggle. Single-file offline, escaped.
- **Reference lessons (4 planner reels):** Day Score ring, `crewdiary dump`
  brain-dump capture (understands "tomorrow" + times), this-week strip,
  streak chip, Ledger Pixels (12-week activity grid), crew success bars,
  sky-follows-your-day + one-click night toggle, all-clear celebration card.
  Sky Glass dashboard skin. 11 integration tests.

## 0.2.0 — audit + crew intelligence (2026-12-25)

- **New:** `crewdiary review` weekly review, `crewdiary report` agent report
  card (success rate + cost), recurring `job` commands (daily/weekdays/weekly,
  due list, per-job token cap), Decision Memory in the inbox (similar past
  answers surfaced), `crewdiary doctor` health check, single-file
  `export`/`import` backup (ledger + journal + guidance).
- **Deep audit fixes:** negative/NaN/inf budgets and run costs rejected
  (budget-bypass), guidance project path-traversal blocked, ANSI/terminal
  injection from agent text stripped, Markdown structure injection in journal
  sanitised, race-safe decide/run-end (atomic status transition), append-only
  ledger enforced by DB triggers, indexes + busy timeout for concurrent
  agents, journal draft edits backed up before re-draft, approve only touches
  front-matter, plan/job time validation, EDITOR with arguments, Windows
  USERPROFILE home fallback.
- 10 integration tests, clippy `-D warnings` clean, rustfmt clean.
- Roadmap + adversarial grill in `docs/ROADMAP.md`.

## Unreleased (rename, shipped in 0.1.0 line)

- Renamed from the working codename "Foreman" to **crewdiary**
  (2026-12-25; old name was taken). Data home is now `~/.crewdiary`
  (`CREWDIARY_HOME` override; `FOREMAN_HOME` still honoured as fallback).
  Existing `~/.foreman` data: move the folder to `~/.crewdiary` and rename
  `foreman.db` to `crewdiary.db`.

## 0.1.0 — MVP

- Agent management with autonomy dial (Watch/Ask/Auto) and daily budgets.
- Agent-facing logging CLI: run start/end, notes, decision requests.
- Decision Inbox with permanent, append-only decision history.
- Morning Brief (terminal + `--json` + single-file offline HTML dashboard).
- Auto-written daily journal drafts (Markdown), approve flow, approved
  entries never overwritten.
- Standing guidance file agents read at session start.
- Demo seed with a realistic crew story.
- Local-first: SQLite + Markdown on your machine, zero network.

### Build pass 2026-12-26 — real-browser proof, adaptive theme

- Root-cause layout fixes found by real Chromium capture (not preview
  render): Crew Now vertical text wrap (parent flex + overflow-wrap),
  Journal/Crew order swap, Decide card empty stretch, washed row
  contrast, fixed-px type too small on large screens (fluid scale).
- Adaptive theme: System / Paper / Night in Settings, follows OS,
  accent picker follows headline/badge; Approve green / Reject red
  locked in every theme. Purposeful 150–300ms motion, reduced-motion
  respected. Mobile order: headline → Decide → Crew → Journal.
- Human journal labels, badge hides at zero, crew ordering.
- Rust single binary, no Electron/framework: 5.0 MB, tests 34/34,
  clippy clean. Publish/push still verdict-gated.
