# Decisions

- **Time handling:** `chrono` (clock feature only). Timestamps stored as local
  `YYYY-MM-DD HH:MM:SS` strings; "today" is the user's local day. Simpler than
  UTC conversion for a single-machine local-first tool; revisit if sync arrives.
- **Visual layer for MVP:** single-file offline HTML dashboard
  (`crewdiary brief --html`) instead of the ratatui TUI, so the core ships
  stable and screenshot-worthy first. TUI remains P3.
- **Journal draft generation:** deterministic template over the ledger.
  No LLM calls, no network — the diary must work offline and never invent.
- **Auto-approval:** not implemented. Even low-urgency decisions from
  Auto agents stay pending until Decision Memory exists (moat roadmap).
- **Data home:** `CREWDIARY_HOME` env override, else `~/.crewdiary`
  (SQLite + `journal/` Markdown + `guidance.md`).

- **Rename (2026-12-25):** formerly codenamed **Foreman**; renamed to
  **crewdiary** because "Foreman" was taken (theforeman/foreman on GitHub;
  crates.io `foreman` is Roblox's toolchain manager). `crewdiary` checked
  free on crates.io with no significant GitHub/product collision.
  `FOREMAN_HOME` remains a fallback alias for `CREWDIARY_HOME`.

- **Phase 1 (2026-12-25):** PRD approved ("Start"). Hero flow only:
  decisions waiting → approve/reject → diary records → all-clear.
  Perfect mock v2 = visual contract. No publish/push/next phase
  without design approval on the Phase 1 look.

## 0.13.0 steal list (2026-12-30, owner direction: "build these 5 ideas")
- Defaults chosen (reversible): hub mode LAN/Tailscale QR pairing;
  paired devices report-only until boss flips scope; setup connects
  all detected agents after one confirm, `--yes` for agent flow.
- Agent tokens also stored at ~/.crewdiary/tokens/<agent> (0600) so
  hooks work without shell env surgery; env var still wins.
- Claim consensus is local SQLite partial-unique-index (one holder);
  multi-machine mailbox/bucket sync remains a later opt-in layer.
