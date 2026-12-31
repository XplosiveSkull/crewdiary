# crewdiary live widget — pin it on your taskbar / home screen

`crewdiary widget` is a small, always-live card: Day Score ring, decisions
waiting on you (top one first), agents running now, today's plan, streak.
Sky Glass style, ~360px wide, refreshes itself.

## The three ways to run it

```sh
crewdiary widget                          # writes ./widget.html (auto-refreshing card)
crewdiary widget --watch                  # keeps regenerating widget.html = live data
crewdiary widget --serve                  # serves it at http://127.0.0.1:7878/ (this machine only)
crewdiary widget --term                   # live terminal card (q quits) — tmux / small terminal
crewdiary widget --interval 30            # refresh every 30s instead of 15s
```

How "live" works, honestly: the HTML card reloads itself every
`--interval` seconds (meta refresh). `--watch` regenerates the file behind
it from your ledger on the same interval, so each reload shows fresh data.
`--serve` skips the file and renders fresh on every reload. Both stop with
`q` or Ctrl-C. Nothing leaves your machine: `--serve` binds `127.0.0.1`
only, and it is the only network crewdiary ever opens — only when you ask.

Typical setup: one terminal (or login autostart) running
`crewdiary widget --watch --out ~/widget.html`, plus one pinned window
showing that file.

## Pin it — Windows

- **Browser app window (easiest):** run `crewdiary widget --serve`, open
  `http://127.0.0.1:7878/` in Edge/Chrome, then `⋯ → Apps → Install this
  site as an app` (Edge) or `Save and share → Create shortcut → Open as
  window` (Chrome). Resize to card size, right-click its taskbar icon →
  **Pin to taskbar**. It behaves like a small always-there app.
- **Desktop widget:** [Rainmeter](https://www.rainmeter.net/) can embed a
  web view skin pointing at the `--serve` URL or the `widget.html` file —
  that gives a true home-screen (desktop) widget. Rainmeter is a separate
  app; crewdiary itself ships no Windows tray/widget binary (see limits).
- **Autostart the watcher:** Task Scheduler → trigger "At log on" →
  `crewdiary widget --watch --out %USERPROFILE%\widget.html`.

## Pin it — macOS

- **Browser app window:** `crewdiary widget --serve`, open the URL in
  Chrome/Edge, install as app (above), keep it in the Dock. Safari:
  `File → Add to Dock` also works.
- **Desktop widget:** [Übersicht](https://tracesof.net/uebersicht/) widgets
  are HTML/CSS — point one at the `--serve` URL (or iframe the file) for a
  home-screen card. macOS Notification Center widgets require a signed
  native app bundle; crewdiary does not ship one (see limits).
- **Terminal card:** a small Terminal/iTerm window running
  `crewdiary widget --term`, or a tmux pane.

## Pin it — Linux

- **Browser app window:** same `--serve` + install-as-app flow; pin to
  dock/taskbar depending on your desktop.
- **Desktop widget:** Conky can render text; for the glass card use a
  web-widget layer your desktop provides, pointing at the `--serve` URL.
  KDE Plasma users can add a Web Browser widget with that URL.
- **Terminal card:** `crewdiary widget --term` in a small terminal or tmux
  pane — zero extra software.

## Phone home screen

The card is phone-width friendly. `--serve` is loopback-only by design, so
your phone cannot reach it over Wi-Fi — that is deliberate (your journal
never leaves the machine). A phone widget would need a sync/tunnel layer,
which is a later, opt-in phase, not silent network exposure.

## Honest limits

- **No native tray icon / OS widget yet.** A real Windows taskbar widget,
  macOS Notification Center widget, or Android/iOS home-screen widget each
  need native per-OS code (and signing). crewdiary is one Rust binary with
  no GUI dependencies; bolting on tray/GUI crates for three OSes would
  bloat it and risk the zero-network, single-binary promise. The
  browser-app-window + desktop-embed routes above get the same live card
  on screen today, on every OS, with no extra crewdiary code.
- **Read-only card.** Deciding still happens in the CLI
  (`crewdiary decide <id> approve`) — deliberate: approvals are human-only
  actions and should not be one stray tap on a widget.
- **Freshness = interval.** Data is at most `--interval` seconds old
  (default 15). Lower it if you like; rendering is a local SQLite read.
