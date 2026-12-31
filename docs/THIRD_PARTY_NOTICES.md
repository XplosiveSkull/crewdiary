# Third-party notices

crewdiary is MIT. The app page bundles the following assets inline
(zero network at runtime):

- **Phosphor Icons** (hand, notebook, calendar-check, users-three,
  chart-bar, plug, magnifying-glass) — MIT licence.
  https://github.com/phosphor-icons/core
- **Geist Sans** — SIL Open Font License 1.1.
  https://github.com/vercel/geist-font
- **Instrument Serif** — SIL Open Font License 1.1.
  https://github.com/Instrument/instrument-serif

Design direction adapted (concepts, no copied assets) from the
unslop references credited in the project notes: heydamir/unslop
(CC BY 4.0), felipebasurto/unslop-ui (MIT), Open Design
(Apache-2.0) craft/anti-ai-slop rules.

- **Agent brand icons** (identify agents only; marks are trademarks of
  their owners, no endorsement implied): Claude Code, Codex, Gemini and
  Hermes Agent drawings from Lobe Icons (MIT, lobehub/lobe-icons);
  Meta, OpenCode, Cursor and GitHub Copilot geometry from Simple Icons
  (CC0 1.0 file licence; trademark rights not waived).

- **Icon library** (`assets/icon-library/`, see its README + manifest.json):
  UI icons from Lucide (ISC); agent/platform marks from Lobe Icons
  (MIT drawings) and Simple Icons (CC0 file licence), trademarks of
  their owners, identification only.

## Adapted patterns (own code/words, structure credited)

- **mattpocock/skills** (MIT) — BossBook skill structure: router skill,
  setup skill, user- vs model-invoked contract, scope admission bar.
  https://github.com/mattpocock/skills
- **obra/superpowers** (MIT) — SessionStart bootstrap routing line.
  https://github.com/obra/superpowers
- **agent-done-or-not** (MIT) — proof receipt schema
  {command, exit_code, output_sha256, epoch, label} + freshness gate.
  https://github.com/mohamedzhioua/agent-done-or-not
- **proof-loop** (MIT) — frozen acceptance criteria, per-criterion
  PASS/FAIL/UNKNOWN verdicts. https://github.com/LeoStehlik/proof-loop
- **Aegis** (MIT) — hash-chained audit ledger + fail-closed approval
  expiry patterns. https://github.com/Justin0504/Aegis

## Super App phases 2–7 additions
- agent-desktop (Apache-2.0), Hybrid-Computer-Use (MIT),
  computer-use-linux (MIT), Ghosthand (MIT) — hands safety-contract
  patterns, own code.
- Biome (MIT/Apache-2.0), cargo-dist patterns — npm platform-package
  shape, own code.
- Pushary / anotifier concepts (ideas only, no code, no cloud) —
  phone alert hygiene.
- ccstatusline (MIT) — statusline segment concept.
- memoripy / memmesh (Apache-2.0) — precedent admission/consolidate
  concepts, own code.
- skillgrade (MIT), SkillEvaluator (Apache-2.0), taste-skill (MIT) —
  eval grader + no-slop countable-test concepts, own code.
- tlive (MIT) — Telegram notify/ask pattern, own code.
