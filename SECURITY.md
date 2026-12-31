# Security policy

crewdiary is a local-first approval gate. Its security promise:
**agents are untrusted writers; only the human boss approves.**

## Invariants

- Agents cannot approve their own decisions, raise their own
  autonomy, or increase their own budget — human-only, enforced in
  code and covered by tests.
- Approval asks expire fail-closed: silence blocks, never approves.
- The diary is append-only and hash-chained; `crewdiary doctor`
  verifies the chain.
- No telemetry, accounts or cloud. Network surfaces (phone pairing,
  webhook) are explicit opt-ins, token-authenticated, rate-limited,
  audit-logged and revocable.
- Agent-written text is scanned for secret shapes before entering
  the diary; hands redacts secrets before anything leaves the machine.

## Reporting a vulnerability

Please do **not** open a public issue for a security flaw. Use
GitHub's private vulnerability reporting on this repository
(Security tab → Report a vulnerability), or contact the maintainer
via their GitHub profile. Include version, OS, reproduction steps
and impact. Never include real tokens, keys or diary contents.

We aim to acknowledge within a few days and fix gate/ledger/pairing
issues as the highest priority.
