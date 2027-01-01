# crewdiary Design — Apple-premium glass

Direction approved by the maintainer 2027-01-01 (mock v2). This file is the
contract for every screen; tokens live in `src/app_page.html` (`#glass-v3`
style block, the single token source).

## 1. Intent
Audience: a non-coder boss checking agent verdicts in short bursts.
Mood: Apple-premium glass — frosted panels over calm blue-grey ambience,
SF-like system type, soft shadows, hairlines.
Principles: airy spacing between real content (airy ≠ empty; zero empty
halves), one glass layer only, numbers once and never contradicting
(badge = headline count, same source), exact CD logo never redrawn.

## 2. Color (semantic tokens, light + dark)
Light: ambience #D9E2EC→#F5F5F7, glass rgba(255,255,255,.80), control
glass rgba(255,255,255,.62), ink #1D1D1F, ink-2 #3A3A40, meta #4F5257,
accent #0B6BCB, accent-text #0B5CAD.
Night: ambience #0B0C0E→#1C242F, glass rgba(28,30,34,.78), ink #F5F5F7,
meta #B9BCC4, accent #2F8CFF, accent-text #7FC4F0.
Locked semantics, never recoloured by accent picker or theme:
approve green (#137333 / text #0F5C29), reject red (#B3261E / text
#9C1F18). Accent picker swaps `--accent-*` only. Every text token
measures ≥ WCAG AA 4.5:1 (worst-case glass compositing; verify with
peak-design `contrast.py`).

## 3. Type
System stack (-apple-system, "SF Pro Text", Inter, "Segoe UI", sans).
4 sizes: meta 12, body 14, title 17, hero 28. Tabular numbers for
counts, times, badges.

## 4. Spacing and grid
4px scale (4/8/12/16/20/24/32/40). Content-sized panels; grid columns
collapse to one under 1000px; brain-dump pinned, content scrolls.

## 5. Shape and depth
Radius: card 18, control 12, pill 999. One shadow. Hairline borders
before boxes; no card inside a card; no glass-on-glass. Blur 28px,
saturate 170%; reduced-transparency falls back to opaque.

## 6. Components and states
Rail (control glass), decision rows separated by hairlines, Approve =
filled green, Reject = strong outlined red, truth line instead of stat
tiles, designed empty states (never blank card area). Every action has
pending/success/error feedback; focus-visible ring in accent.

## 7. Motion
Short, purposeful; `prefers-reduced-motion` disables transitions.

## 8. Voice
Plain boss language, English only. Labels name the decision; errors say
what happened and what to do; empty states say what will appear.

## 9. Never
Purple gradients, emoji icons, invented agent lettering (real logos or
generic marks), fake metrics, duplicate/contradicting numbers, empty
halves, raw hex outside the token block in new code, changing the CD
logo, recoloured approve/reject.
