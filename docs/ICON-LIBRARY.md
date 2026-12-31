# Icon library

Single source of truth: `assets/icon-library/` (README + `manifest.json`
+ `contact-sheet.html` there). 44 UI icons (Lucide, ISC), 36 agent/platform
logos (Lobe Icons MIT drawings / Simple Icons CC0 geometry; trademarks of
their owners, identification only), 1 brand mark (locked CD logo).

Rules: known agent → its real logo, never initials/emoji/redrawn marks.
Unknown agent → `agents/generic-agent.svg`. New agent/icon = add file +
manifest entry (+ alias) + third-party notice in the same change.
The app page inlines icons it displays (`AGENT_ICONS` in
`src/app_page.html`, zero network) and must stay in sync with the library,
generic fallback included.
