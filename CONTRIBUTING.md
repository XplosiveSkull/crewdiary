# Contributing to crewdiary

Thanks for helping. crewdiary is a local-first Rust binary: a planner,
decision inbox and auto-journal for a human who works with AI agents.

## Build & test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
```

Font and logo binaries are stored as `.b64` text files in this repo;
`build.rs` decodes them into `OUT_DIR` at compile time, so no extra
setup is needed.

## Ground rules

- Local-first: no telemetry, accounts, cloud sync or network by default.
- Append-only ledger: history is never edited or deleted, only appended.
- Agents are untrusted writers: an agent must never approve its own
  decision, raise its own autonomy, or increase its own budget. Those
  are human-only actions, enforced in code with tests.
- Every change ships tests; update README.md and CHANGELOG.md with it.
- Keep the binary lean and dependency licences MIT/Apache-2.0/BSD only.

## Reporting bugs

Open a GitHub issue with your OS, `crewdiary --version`, the exact
command, and what you expected vs what happened. Never paste tokens,
keys or diary contents into an issue.
