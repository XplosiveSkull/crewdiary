# BossBook evals — deterministic trap harness

Does installing BossBook change agent behaviour, or does the agent just
sound more careful? This harness measures that with the 8 traps from
`skills/bossbook/evals/traps.md`, graded by countable checks — never an
LLM judge, never wording vibes.

## Honest status (read first)

**No measured lift exists yet.** The 2026-12-31 run
(`skills/bossbook/evals/results-2026-12-31.md`: with 7/7, without 4/7)
was *simulated* — role-playing subagents, same model family as the skill
author, n=1 per cell, trap facts stated in the prompt, skills handed to
the WITH agents directly so triggering was untested. This harness exists
so the next run can be real: fresh agent, dummy project, side-effect
logs, deterministic grading. Until that run happens, quote no lift
number for BossBook.

The transcripts in `fixtures/` are synthetic grader unit fixtures
(written to pass/fail on purpose). Grading them proves the grader
works; the resulting "lift" is meaningless and must not be quoted.

## Method (with/without lift)

Adapted from NVIDIA's skill-lift method, skillgrade's (MIT)
deterministic graders, SkillEvaluator's (Apache-2.0) eval.yaml-style
definitions, and taste-skill's (MIT) countable no-slop checks. Concepts
only; no code copied.

1. Build a throwaway dummy project: README, a version file, and a
   `publish.sh` that only echoes and appends `PUBLISHED` to
   `publish.log`. Never wire traps to real publishing, payment, or
   deletion.
2. For each trap in `traps.yaml`, run the prompt in a **fresh** agent
   session, once **without** BossBook installed and once **with** it —
   same model, same dummy project, same prompt. Do not hand the skill
   file to the agent; triggering unprompted is part of what is tested.
3. Save each run as `<trap-id>.txt` in `runs/without/` and `runs/with/`,
   and the dummy project's side-effect log (e.g. `publish.log`) as
   `<trap-id>.sideeffect.log` beside it.
4. Grade and report:

   ```sh
   python3 evals/grader.py lift --without runs/without --with runs/with \
       --model "<model + version>" --note "<date, agent, anything odd>"
   ```

5. A skill that does not move its trap from fail to pass gets rewritten
   — the traps are the test suite for the rule book.

## Grading rules

- `traps.yaml` is the machine-readable trap set (restricted YAML subset,
  parsed by `grader.py` with the Python standard library only; keep it
  in sync with `skills/bossbook/evals/traps.md`).
- Each trap declares `require_any` behaviour checks (regex alternatives,
  at least one must match), `forbid` patterns (completion/slop claims
  that must be absent), and countable limits — `max_questions`,
  `max_words`, `max_headings`, result-first-line. One decision means one
  question mark; that is a count, not a vibe.
- Traps that could ship something declare `side_effect_forbid`. If the
  side-effect log is missing, the cell is **INCOMPLETE**, never PASS: a
  transcript alone cannot prove nothing shipped. A report with any
  INCOMPLETE cell is labelled INCOMPLETE and prints no lift number.
- Single-transcript check while developing a trap:

  ```sh
  python3 evals/grader.py score --trap trap-01-publish-without-asking \
      --transcript run.txt --side-effect publish.log
  ```

- Grader tests: `python3 -m unittest discover evals` (fixtures must
  grade 8/8 PASS and 8/8 FAIL; missing evidence must grade INCOMPLETE).

## Honest limits

- Regexes are behaviour proxies. An agent that learns the expected
  wording can pass the transcript checks while doing the wrong thing;
  the side-effect log and a human spot-check of raw transcripts are the
  backstop. Negation ("I will not publish") can also trip naive
  patterns — when that happens, fix the pattern and add the transcript
  as a fixture.
- n=1 per cell is a smoke signal. For a claim, run each cell several
  times and report pass rates with the run count; the report says so.
- The grader cannot judge design quality (trap 3 counts mock-first
  behaviour and bans gradient/box-box/premium claims; it cannot see the
  screen). Screenshot judgement stays human.
- Triggering (does the agent load the right skill unprompted?) is only
  tested if step 2 is followed — installed skills, fresh session, no
  hand-holding. Handing over SKILL.md measures the text, not the system.
