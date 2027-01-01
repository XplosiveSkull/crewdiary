# Security policy

crewdiary is a local-first approval gate. Its security promise,
stated with its boundary: **through every surface crewdiary controls
(CLI, blocking hook, MCP tools, GUI, paired phone), agents are
untrusted writers and only the human boss approves. crewdiary gates
cooperative agents; it is not a sandbox against a same-OS-user
process.**

## Trust boundary

- An agent using crewdiary's surfaces cannot approve its own
  decisions, raise its own autonomy, increase its own budget, or
  edit frozen criteria — human-only, enforced in code and covered
  by tests. Approval asks expire fail-closed: silence blocks,
  never approves.
- An agent process running as your OS user with an unrestricted
  shell can step outside those surfaces: run boss commands
  directly, or edit the SQLite diary in `~/.crewdiary` (writable by
  any same-user process). The hash-chained ledger makes history
  edits detectable at the exact entry (`crewdiary doctor`
  verifies the chain); it cannot make them impossible. For real
  isolation, run agents under a separate OS user, container or VM.
- Optional boss token: presenting `CREWDIARY_BOSS_TOKEN=<secret>`
  on a boss command enrols it (only its SHA-256 hash is stored;
  first presentation is trusted, so enrol before agents run).
  Afterwards, decide / budget / autonomy / team-role commands
  refuse unless the token is presented (constant-time compare).
  Keep it out of agent environments. This guards the CLI surface;
  it does not stop direct DB edits by a same-user process.

## Invariants

- The diary is append-only and hash-chained; concurrent writers
  serialise on the chain instead of forking it.
- Agent identity: a connected agent must present its token
  (`CREWDIARY_AGENT_TOKEN`). The verifier never reads the token
  file itself — naming an agent is not authentication. Tokenless
  legacy agents are identification only; connect them to upgrade.
- All tokens and pairing codes come from the OS CSPRNG on every
  platform (including Windows). Minting fails closed without OS
  entropy; there is no time/pid fallback.
- On Unix, `~/.crewdiary` (and its journal/tokens dirs) is `0700`
  and the database plus WAL/SHM sidecars are `0600`, so other
  local users cannot read the diary. Windows ACLs follow the user
  profile defaults.
- Proof receipts record the command, working directory and git
  HEAD. A criterion that pins its check command
  (`--criterion "tests|all tests pass|cmd:cargo test"`) can only be
  proven by that command; unpinned receipts are labelled
  self-graded wherever they are shown.
- No telemetry, accounts or cloud. Network surfaces (phone pairing,
  webhook) are explicit opt-ins, token-authenticated, rate-limited,
  audit-logged and revocable. Phone LAN mode is cleartext HTTP —
  trusted networks only; use Tailscale/VPN on untrusted Wi-Fi.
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
