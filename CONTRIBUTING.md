# Contributing to crewdiary

Thanks for helping. crewdiary is a local-first Rust binary: a diary,
approval gate and precedent memory for a human who manages AI agents.
**You are the boss. Your agents are the crew.**

## Build & test

```sh
cargo build --release
cargo test
cargo clippy --all-targets
cargo fmt --check
```

## Ground rules (non-negotiable)

- **Local-first.** No telemetry, accounts, cloud sync or network by
  default. Anything networked is an explicit, labelled opt-in.
- **Append-only diary.** History is never edited or deleted, only
  appended. Corrections are new entries.
- **Agents are untrusted writers.** An agent must never approve its
  own decision, raise its own autonomy, or increase its own budget.
  Human-only actions stay human-only, enforced in code with tests.
- **Honest labels.** Mock vs real, report-only vs gate-capable,
  simulated vs measured — label it in code, docs and UI. Never claim
  a gate, driver or metric that does not exist yet.
- **Every change ships tests** and updates README.md + CHANGELOG.md.
- Keep the binary lean; dependency licences MIT/Apache-2.0/BSD only.
  Adapted third-party patterns get credited in THIRD_PARTY_NOTICES.md.
- Plain language for boss-facing surfaces. No jargon in setup, phone
  or inbox copy; one decision at a time; Enter means yes.
- **English only in this repository** — code, comments, docs, skills,
  commit messages, issues and pull requests. crewdiary is built for a
  global audience; keep every shipped word in English.

## Reporting bugs

Open a GitHub issue with your OS, `crewdiary --version`, the exact
command, and what you expected vs what happened. Never paste tokens,
keys or diary contents into an issue. Security issues: see
[SECURITY.md](SECURITY.md).

## Pull requests

Small and reviewable, conventional commit messages, tests in the same
PR. If a change touches the gate, ledger, pairing or hands safety
contract, say explicitly how the safety invariant is preserved.
