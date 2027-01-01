# crewdiary Design — Apple-premium glass

Direction approved by the maintainer 2027-01-01 (mock v2); premium pass
2027-01-01 deleted the three stacked legacy CSS generations. This file is
the contract for every screen; tokens live in the single `#glass` style
block in `src/app_page.html` — the only token source, zero raw hex outside
it (agent brand-logo colours in JS are real-logo assets, not UI tokens).

## 1. Intent
Audience: a non-coder boss checking agent verdicts in short bursts.
Mood: Apple-premium glass — frosted panels over calm blue-grey ambience,
SF-like system type, soft shadows, hairlines.
Principles: clarity (type hierarchy, AA text), deference (content first,
chrome recedes), depth (one glass layer, controls clearer than panels).
Airy spacing between real content (airy ≠ empty; zero empty halves),
numbers once and never contradicting (badge = headline count, same
source; the KPI line never repeats it), exact CD logo never redrawn.

## 2. Color (semantic tokens, light + dark)
Light: ambience #D9E2EC→#F5F5F7, glass rgba(255,255,255,.82), control
glass rgba(255,255,255,.60), ink #1D1D1F, ink-2 #3A3A40, meta #4F5257,
accent #0B6BCB, accent-text #0B5CAD.
Night: ambience #0B0C0E→#1B232E, glass rgba(30,32,37,.80), ink #F5F5F7,
meta #B9BCC4, accent #2F8CFF, accent-text #8CC8F5, on-accent #0A1F33
(dark ink on bright fills — white fails AA there).
Locked semantics, never recoloured by accent picker or theme:
approve green (#137333 / text #0F5C29), reject red (#B3261E / text
#9C1F18). Accent picker swaps `--accent-*` only; CD blue is first and
the default, then Teal, Rose, Amber, Sage — each named, each with an AA
text variant per theme. Custom colours derive text via `color-mix`
toward ink so labels stay readable. Every text pair measures ≥ WCAG AA
4.5:1 at worst-case glass compositing (peak-design `contrast.py`;
weakest pair 4.96:1, white on amber fill).

## 3. Type
System stack (-apple-system, "SF Pro Text", Inter, "Segoe UI", sans);
no bundled display fonts. 4 sizes: meta 12, body 14, title 17, hero 32.
Tabular numbers for counts, times, badges.

## 4. Spacing and grid
4px scale (4/8/12/16/20/24/32/40); group gaps ≥ 2× inner gaps.
Content-sized panels; Decide/Journal grids collapse under 1080px;
icon rail under 900px (labels visually hidden, still accessible;
search expands on focus); brain-dump pinned, content scrolls.

## 5. Shape and depth
Radius tiers: card 18, control 12, tile 10, pill 999 — concentric,
never mixed ad hoc. One soft shadow (+ lift on hover/floating).
Hairline borders before boxes; decision rows are hairline ledger rows,
not cards-in-cards; planner columns are wells, tasks are tiles.
Blur 28px, saturate 170%; reduced-transparency falls back to opaque,
reduced-motion disables transitions.

## 6. Components and states
Rail (control glass, bold 20px icons readable without text), truth-line
KPIs instead of stat tiles, Approve = filled green, Reject = strong
outlined red, designed empty states everywhere (queue, planner columns,
live feed, crew) — never blank card area. Settings is dense: appearance,
safety gate, privacy, keyboard — real controls only, no fake toggles.
Every action has pending/success/error feedback (toast + undo);
focus-visible ring in accent; every control keyboard-reachable,
including module reorder (grip + Arrow Up/Down) and planner tasks
(Arrow Left/Right).

## 7. Motion
Short and purposeful: view fade-rise, press scale .96–.98, spring
`cubic-bezier(.22,1.15,.36,1)`. Nothing decorative loops.

## 8. Voice
Plain boss language, English only. Labels name the decision; errors say
what happened and what to do; empty states say what will appear.

## 9. Never
Purple gradients, emoji icons, invented agent lettering (real logos or
generic marks), fake metrics, duplicate/contradicting numbers, empty
halves, raw hex outside the token block, changing the CD logo,
recoloured approve/reject, glass-on-glass blur, a second filled
primary competing with Approve in the Decide view.
