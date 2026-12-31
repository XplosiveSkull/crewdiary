# crewdiary — Design System

One system across app, phone, CLI and README. This file is the contract;
[DESIGN.md](DESIGN.md) is the dated exploration history (Sky Glass,
planner references, mock directions) and does not override this file.

> **Honest current state:** tokens are **not yet shared in code.** Each
> surface hard-codes its own values today (app: `src/app_page.html`, phone:
> `src/mobile.rs`, dashboard: `src/html.rs`, widget: `src/widget.rs`).
> The tables below extract the actual values in use, name the drift, and
> set the target. **Proposed tokens file for the integrator:**
> `src/tokens.rs` exposing one `TOKENS_CSS` string (CSS custom properties)
> injected by app/phone/dashboard/widget renderers, generated from a
> single Rust struct so CLI colours read the same constants. Until that
> lands, any colour/spacing change must be made in every surface listed
> here, in the same commit, and pass the screenshot gate.

## Principles

1. **Decisions first.** Every surface answers, in order: What needs me?
   What did my crew do? What's today?
2. **Colour only for meaning.** Approve = green, Reject = red, waiting =
   amber. Atmosphere (paper warmth, sky) is never status.
3. **No box-box.** No nested bordered boxes inside boxes. Separate with
   whitespace, hairlines and type hierarchy; one card level maximum.
4. **Plain language.** Boss words, not mechanism words: "Waiting on you",
   "Approve", "Reject", "Prove it". No jargon, no stack traces, no
   unexplained codes. Empty states teach the next action.
5. **Diary warmth, command clarity.** Warm paper + serif display in the
   app; calm, high-contrast, thumb-first on the phone; same hierarchy in
   the terminal.
6. **Real assets only.** Real agent logos from the icon library, never
   initials-in-a-circle substitutes, never copied reference assets.
7. **Honest rendering.** Agent text is escaped/sanitised everywhere; mock
   data and mock surfaces are labelled mock; screenshots show the real
   app with generic data.

## Tokens — target (canonical)

Approve green / Reject red are **locked semantics**; the hexes below are
the canonical target each surface converges to (phone keeps a brighter
pair for dark-background contrast — same hues, documented variant).

| Token | Value | Use |
|---|---|---|
| `--canvas` | `#F7F2E8` | App background (warm paper) |
| `--surface` | `#FDFAF3` | Cards, search, dump pill |
| `--rail` | `#F8F2E7` | App sidebar |
| `--ink` | `#191613` | Primary text |
| `--ink-2` | `#5C554A` | Secondary text |
| `--ink-3` | `#7A7264` | Labels, meta |
| `--hairline` | `#E7DCC8` | Borders/dividers on paper |
| `--accent` | `#E89B00` | Brand amber, waiting badge |
| `--accent-text` | `#D98A00` | Amber text/emphasis on paper |
| `--approve` | `#2E6B34` on `#DDEBD8` | Approve (app, light) — **locked green** |
| `--reject` | `#A64A3A` on `#F6E3DC` | Reject (app, light) — **locked red** |
| `--approve-phone` | `#1E9E4A`, white text | Approve (phone, dark) |
| `--reject-phone` | `#E03224`, white text | Reject (phone, dark) |
| `--waiting` | `#8A5600` / phone `#FF9F0A` | Waiting/attention |
| `--phone-bg` | `#0F0F10`, card `#17181A`, text `#F4F6FA` | Phone PWA (dark) |

Type: display `"Instrument Serif", Georgia, serif` (diary headlines,
decision titles, ledger numbers); UI `"Geist", -apple-system, "Segoe UI",
sans-serif`; mono `ui-monospace, "SF Mono", Menlo, monospace` (commands,
ids). Phone uses system sans only (no webfont download — local-first).
Scale in use: 11 label / 12–13 meta / 14–15 body / 15.5 subline /
20–22 card titles / 28 phone H1 / 38 ledger numerals / 44–62 hero.
Tabular numbers everywhere counts appear.

Spacing: 4pt base — 4/8/12/16/24/32/48 (`--s1…--s12` in app). Card
padding 20–22, row padding 20, section gaps 24–28, phone card padding 16,
verdict buttons ≥60px tall (phone) / ≥48px general touch target.

Radius: control 8–10, card 14–16 (phone 20), pill 999. Shadow: one soft
card shadow `0 1px 3px rgba(90,70,40,.05)` on paper; phone
`0 8px 30px rgba(0,0,0,.25)`. Motion: ≤180–300ms ease, killed by
`prefers-reduced-motion`.

## Tokens — current state per surface (extracted, with drift)

| Surface | Reality today | Drift to fix |
|---|---|---|
| App (`app_page.html`) | Base `:root` (`#F6F4EF` canvas, `--approve:#177245`, `--reject:#B3261E`, radius 16/10) is overridden by the Paper Ledger layer (`#F7F2E8/#FDFAF3/#191613`, accent `#E89B00`, approve `#DDEBD8/#2E6B34`, reject `#F6E3DC/#A64A3A`, card radius 14) plus later drift-fix layers with many one-off hexes (`#F9F2EA`, `#EDE3D2`, `#FEFBF5`…) | Two token generations in one file; later layers win by cascade order. Integrator: collapse to one `:root` from `src/tokens.rs`, delete dead base values |
| Phone (`mobile.rs`) | Self-contained dark CSS: bg `#0F0F10`, card `#17181A`, approve `#1E9E4A`, reject `#E03224`, waiting `#FF9F0A`, radius 20/16/999, system font | No shared tokens; green/red hues match semantics but not app hexes (intentional dark variant — keep, but source from tokens file) |
| Dashboard (`html.rs`) | Sky Glass: blue gradient + orange glow, glass panels, own radius/type tokens (DESIGN.md checklist) | Different skin by design (shareable brief); status colours must still map to approve/reject/waiting semantics |
| Widget (`widget.rs`) | Sky Glass mini-card, own hexes (`#4ADE80` green, `#FFB454` amber) | Green/amber not the locked pair; align via tokens |
| CLI (`main.rs`/`brief.rs`) | ◆ heading family, colour only for urgency/status, `NO_COLOR` + non-TTY respected, agent text sanitised | Keep; map ANSI colours to the same semantics (green approve/done, red reject/high, amber waiting) |

## Drift rules

- **Approve is always green, Reject always red** — every surface, every
  theme, accent picker included. The accent picker may change brand
  amber; it may never recolour verdicts.
- Waiting is amber; done/healthy is the approve green family; high
  urgency/stale is the reject red family. No decorative status colour.
- No box-box layouts; if a design needs a border inside a border, it
  needs whitespace and a heading instead.
- Bold, readable icons from the icon library; an icon that needs a label
  to be understood gets a label. Real logos only.
- Plain language check: a non-coder reads every boss-facing string aloud
  without asking what a word means. Commands shown are copy-paste exact.
- One mock is the contract: build matches the approved mock, drift is
  hunted by the builder (measured, not eyeballed) before showing.
- New hex/radius/spacing values enter through this file first, then code;
  one-off values in a surface are drift by definition.

## Screenshot gate (every surface, every release)

Capture from the **real app with generic demo data**, labelled as such.
Mock/preview images are labelled mock and never substitute. Check each:

**App** — [ ] Decide queue first, verdict buttons green/red locked
[ ] no box-box, hairlines only [ ] long agent titles wrap, no clipping/
overlap at desktop + 640px [ ] empty states teach the next command
[ ] accent picker does not recolour verdicts [ ] real agent logos
[ ] counts tabular, thousands separators.

**Phone** — [ ] verdict card readable at arm's length, buttons ≥60px
[ ] deny one tap, approve deliberate, deny-with-note reachable
[ ] expiry countdown visible [ ] read-only vs decide scope obvious
[ ] safe-area padding, works at 380px [ ] all-clear state is calm, not blank.

**CLI** — [ ] brief order: waiting → today → running → yesterday
[ ] `NO_COLOR` and piped output clean [ ] agent text cannot fake status
colour/ANSI [ ] ids/urgency/time columns aligned [ ] first-run empty
brief teaches setup.

**README** — [ ] hero image is current real app (generic data, labelled)
[ ] install doors match what is actually published (npm/binaries only
when live; hands labelled mock; phone labelled LAN/Tailscale, no cloud
push) [ ] BossBook skill count matches repo [ ] no personal data, names,
or traces in any image/text [ ] alt text describes each image.

A surface that fails any box does not ship in that release; the failure
is named in the release notes or the release waits.
