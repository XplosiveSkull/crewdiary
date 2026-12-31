# Crewdiary Design — brainstorm + chosen direction (2026-12-25)

## Principles (non-negotiable)
1. **One screen answers three questions:** What needs me? What did my crew do?
   What's today? In that order — decisions first, always.
2. **Simple first, zero learning curve.** If a first-time user must read docs
   to understand the brief, the brief failed.
3. **Colour only for meaning.** Amber = waiting/attention, red = high urgency
   or stale, green = done/healthy. No decorative colour.
4. **Generous whitespace, clear hierarchy.** Big greeting, quiet labels,
   one accent. Whitespace is the luxury.
5. **Readable anywhere.** Phone width first-class; type scale 12/15/17/27/34.
6. **Empty states teach.** "Nothing planned" always shows the next command.
7. **Diary warmth.** It is the crew's diary — human, calm, a little golden —
   not a server monitoring wall.

## Three directions explored
### A. Calm paper-diary (light, cream, ink, serif)
Pros: matches the name, friendly to non-devs, printable/shareable.
Cons: light themes read "notes app", weaker at night (agents run at night),
budget/status colours wash out, less premium in screenshots.

### B. Dark command-centre (near-black, neon, dense grid)
Pros: dev-tool credibility, status colours pop.
Cons: cold, intimidating for the human it serves, diary soul lost,
density fights the one-screen-three-questions rule.

### C. Warm command diary (CHOSEN) — dark calm + golden warmth
Deep warm-dark background with a soft amber glow (morning light), serif-feel
display heading, rounded cards with gentle shadow, amber only where attention
is needed. Command-centre clarity, diary heart. Screenshots well day or
night, phone or desktop, and the amber = "waiting on you" meaning is learned
in one glance.

## CLI mirror of the same system
Same hierarchy in terminal: greeting → WAITING ON YOU → TODAY → RUNNING →
YESTERDAY → budget warnings. Colour only for urgency/status; NO_COLOR and
non-TTY respected; agent text sanitised so nothing can fake a status colour.
First-run empty brief teaches the 4 setup steps instead of showing blanks.

## Update 2026-12-25 — "Sky Glass" direction (design reference)
A reference design was reviewed
and said: this is the UI kind crewdiary should look and feel like. Verified
from the reel thumbnail + media understanding: sky-blue gradient scene with a
large warm orange cloud, frosted-glass (glassmorphism) panels, left sidebar
navigation with counts, oversized friendly greeting, a pill command/prompt
bar, thumbnail card rows, white text, calm premium feel.

Adopted as original implementation (principles, no copied assets/branding):
- Background: layered CSS gradients — deep blue → azure sky, warm orange
  cloud glow top-right (pure CSS, zero image assets, still single-file).
- Panels/cards/stats: frosted glass (translucent white, backdrop blur,
  1px light stroke, soft deep shadow, 18–22px radii).
- Layout: glass sidebar (brand, sections, live counts) + glass main panel;
  collapses to top chips on phone width.
- Hero: dateline eyebrow, 42px greeting, one-line sub, command pill
  summarising decisions waiting.
- Colour-for-meaning preserved: amber = waiting, red = high/stale,
  green = healthy/done; sky/orange is atmosphere, never status.
Supersedes the dark "Warm Command Diary" dashboard skin; content order
(What needs me → Today → Running → Yesterday → Budgets) unchanged.

## Update 2026-12-25 — lessons from 4 planner references
References verified via Instagram connector (captions + media understanding):
@ viiolini "Yanny Planner", @codewithimrannn "softhour", @smartduke_technologies
life-planner template, @notanotheragency.ai one-file 2027 planner. All four are
calm "whole life on one screen" 2027 planners. Lessons adopted as original
implementation (no assets/branding/code copied):
- **It keeps score** → Day Score ring in hero (decisions cleared + plan done +
  runs done, weighted), also in CLI brief + JSON.
- **Brain dump → organised** → `crewdiary dump "call studio tomorrow 18:30"`
  plain-words capture into the plan; command pill teaches it.
- **One calm screen, routines in sight** → This-week strip (Mon–Sun, activity
  pips, today highlighted) under the hero.
- **Streak / stop starting over** → 🔥 streak chip (consecutive active days).
- **Year-in-pixels** → Ledger Pixels: last 12 weeks of ledger activity as a
  pixel grid — the diary made visible.
- **Life wheel / report glance** → Crew report bars (success % per agent).
- **Sky follows your day + one-click dark** → dashboard auto night-sky after
  19:00/before 06:00, 🌙 toggle in sidebar.
- **All-clear celebration** → empty inbox is a calm 🌤️ card, not a blank.
Deliberately NOT adopted: health/habit tracking (water, sleep, supplements),
life-area radar, drag-and-drop editing, voice capture — crewdiary is the
human+agents command centre, not a life planner; static single-file brief
stays read-only and zero-network.

## Reference ranking — all 8 (2026-12-25) + mock directions
Verified via Instagram connector (caption + media understanding), ranked by
fit for crewdiary (human + AI agents, calm, one screen):
1. @notanotheragency.ai — ONE place, keeps score %, one file, personalise.
   → Day Score ring, single-file brief positioning.
2. @smartduke_technologies Pinvale/Dayline — sky follows day, tap-to-log,
   pinboard, focus dial, year-in-pixels, dark mode. → sky-by-hour, pins, pixels.
3. @ux.gauri — type it like you say it (weekday capture), flower per tick,
   goal→small steps, no pressure. → dump weekday parsing, Decision garden.
4. @codewithimrannn softhour — one calm screen, stop restarting Mondays.
   → streak, week strip, calm hierarchy.
5. @miss.anastasita PROJECT YOU — affirmation, life-in-numbers, goal %.
   → affirmation line, numbers strip.
6. @kartiklogs Yearline — goals as map, square per day, brain-dump auto-sort.
   → heatmap, dump; goals-map deferred (no goal data model yet).
7. @viiolini Yanny Planner — brain dump→week, routines in sight, life wheel.
   → week strip, crew bars; health tracking rejected (not our product).
8. Sky Glass reference — glass sidebar,
   greeting hero, command pill. → current dashboard skin.

Mock directions:
- A Sky Glass — sky gradient + frosted glass, score ring, pins, pixels, blooms.
  Best balance: calm + premium + already our skin. Recommended.
- B Paper Pinboard — cream tear-off diary, cork pinboard, serif, focus dial.
  Most ownable/diary-true; weaker at night, harder in pure CSS.
- C Night Command — dark glowing, affirmation, numbers, year heatmap, goals map.
  Most "million-dollar dashboard"; coldest, diary soul weakest.
Coding the chosen direction waits for his pick; current local build already
carries the feature lessons (score/dump/week/streak/pixels/pins/garden/numbers)
in the Sky Glass skin. Nothing published.

## Mock A "Sky Glass" — CHOSEN + CODED (2026-12-25)
Mock A was selected. Implemented faithfully in `src/html.rs` (single-file,
offline, read-only): sky gradient + orange cloud glow, dark frosted-glass
sidebar (brand, nav with live counts, crew status, quote, crew-lead footer;
collapses to top chips on phone), greeting hero beside Day Score glass card,
command pill ("Clear your head — type it like you'd say it", ⌘K + capture
chips), life-in-numbers strip, "Decisions needing your call" cards beside
"Crew tonight", week strip with today + score, Pinboard sticky notes with
tape beside "Your rhythm" (Ledger Pixels + Decision garden), Today /
Yesterday / Budget health panels, night-sky auto + 🌙 toggle.
Colour-for-meaning preserved; agent text escaped everywhere.
Not published — final look verdict pending before 0.2.1.

## Final design overhaul — checklist (2026-12-25)
Systematic polish pass over the Sky Glass dashboard + CLI. All items done:
- [x] Typography: documented type scale (11/12.5/13.5/15/17/20/25/36/52),
  system font stack, antialiasing, balanced headings, pretty paragraphs,
  tabular numbers everywhere, thousands separators on every count.
- [x] Grid/layout: 4pt spacing system, radius tokens (12/16/20/24/pill),
  shadow tokens, consistent panel padding (24) and gaps (14/16/20/24),
  breakpoints 1180/1020/760/430 (desktop/tablet/phone/small phone).
- [x] Text placement: agent-name ellipsis, anywhere-wrapping for long
  titles/options/pins, decision cards equal-height with command pinned to
  bottom, budget values wrap under on phone, empty states teach commands.
- [x] Icons: one inline-SVG set (24 viewBox, 1.8 stroke, round caps) for
  nav/spark/moon/arrow — mixed emoji removed from chrome; intentional
  emoji only where they are content (🌸 garden, 🔥 streak, 🌤️ all-clear).
- [x] Colour/contrast: dim/faint text raised (.88/.70), meaning pills
  deepened for contrast on glass, amber focus-visible rings, selection
  colour, hover/active states on nav, toggle, cards, pins.
- [x] Components: cards/pills/badges/buttons/ring/pinboard/pixels/garden/
  week strip share radius, border, shadow and spacing tokens.
- [x] Motion: 180ms ease transitions only; prefers-reduced-motion kills
  transitions, smooth scroll and pin tilt.
- [x] CLI mirror: one ◆ heading-marker family (emoji headings removed),
  aligned id/urgency/time columns, thousands separators, same language
  as dashboard (Day Score, dump capture, waiting-on-you).
Remaining imperfections (honest): no headless screenshot in this VM
(Chromium policy) so visual check is via the HTML file itself; ring is
static (no animated sweep, by reduced-motion-friendly choice); sidebar
nav anchors scroll within the single page (read-only brief, no routing).
Not published — design approval first, then 0.3.0.
