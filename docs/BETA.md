# crewdiary — 10-User Beta Script

Goal: learn whether a non-coder boss can set crewdiary up, give a first
verdict in under a minute of effort, and still be verdicting in week 4 —
without the product collecting any telemetry. Product context:
[PRD.md](PRD.md). This is a research script, not a launch announcement.

## Ground rules (state them to every participant)

- **No telemetry.** crewdiary sends nothing anywhere. Beta metrics come
  only from what the participant chooses to share: session observation,
  answers, and an opt-in local report they generate and send themselves.
- Their diary stays on their machine. We never ask for the database,
  journal files, tokens, or screenshots containing real work — generic or
  redacted material only.
- Honest labels up front: which install door they are using (npm/binaries
  only once published; otherwise cargo/agent-prompt), hands is a mock
  desktop, phone verdict needs LAN/Tailscale with the boss machine awake
  and has no cloud push.
- They can stop any time; `crewdiary setup --undo` reverses setup.
- Nothing they approve in beta tasks touches real accounts: use demo/
  sandbox tasks for publish/delete/spend simulations.

## Recruiting (10 users)

Mix, in priority order:

| Slot | Who | Why |
|---|---|---|
| 4 | Non-coders running 2+ AI agents weekly (creators, founders, operators) | The primary user; if they fail, the product fails |
| 3 | Solo developers using coding agents daily | Gate/proof depth, hook coverage |
| 2 | Agent-tool power users (multi-harness: e.g. Claude Code + Codex + OpenCode) | Claim leases, handovers, precedent across tools |
| 1 | Phone-first user (rarely at a desk) | PWA verdict + alert hygiene stress |

Screen with three questions: Which agents do you run, how often? When did
an agent last do (or nearly do) something you wished it had asked about?
How do you know when it's really done? Recruit where agent users already
are (project issues/discussions, agent-tool communities, direct invites);
no paid panels. Record OS + agent tools per participant — install and hook
coverage results are meaningless without them. Exclude anyone who would
need us to handle their credentials; setup must be doable by them/agent.

## Session 1 — setup + first verdict (45 min, observed)

Facilitator observes, does not drive. Note timestamps for activation
(setup start → first verdict) and every point the participant reads
instructions twice or asks "what does this mean?"

1. **Cold start (5m).** Show only the README install doors. Ask: "Which
   door would you pick, and what do you expect to happen?" Note whether
   coming-vs-live labels are understood.
2. **Setup (15m).** They run their chosen door (`npx crewdiary setup` once
   published, paste-one-prompt, download, or cargo). Success = ≥1 agent
   connected, BossBook installed, doctor green, zero manual config edits.
   Record gate-capable vs report-only labelling comprehension.
3. **First verdict (5m).** The setup test gate waits in the inbox. They
   approve or reject it themselves. Activation time stops here.
4. **Risky ask (10m).** Their agent attempts a simulated risky action
   (sandbox publish/delete). It must block; they verdict from the app,
   then repeat and verdict from the paired phone (if applicable). Ask
   what they believed would happen if they did nothing (correct answer:
   nothing — expiry blocks).
5. **Proof check (5m).** Agent reports "done" twice: once with a receipt,
   once without. Can they spot UNPROVEN and explain the difference?
6. **Diary read (5m).** Morning Brief + journal draft. "Tell me what your
   crew did and what needs you." Time to correct answer; note jargon.

## Weeks 1–4 — live use (light touch)

- Participants use crewdiary for real agent work. One 15-minute check-in
  per week; no feature pitches, no leading questions.
- Weekly tasks (rotate): set one standing order; revoke one precedent;
  panic-freeze and unfreeze; find last Tuesday's verdict; pair/revoke a
  phone; read the weekly review and name one surprise.
- Incident rule: any risky action executed without a verdict, any
  self-approval, any diary data leaving the machine = stop, treat as
  sev-1, disclose to all participants.

## Questions (ask verbatim; record answers, not summaries)

Session 1:
- "In your own words, what is crewdiary for?"
- "What do you think happens if you ignore an ask?"
- "Which screen would you open first tomorrow morning? Why?"
- "What word or label confused you most?"
- "What would make you uninstall this tonight?"

Weekly:
- "How many times did the crew interrupt you this week? Too many, too few,
  about right — which interruption was pointless?"
- "Did 'done' ever turn out not done? Did proof catch it?"
- "Did it ask you something you'd already answered before?"
- "What did you stop checking because crewdiary checks it?"
- "On a scale of 1–10, how much do you trust the gate? What would move it
  one point?"

Exit (week 4):
- "Would you keep it installed? Would you recommend it to another boss?
  What would you warn them about?"
- "Which one thing should we fix before strangers install this?"

## Feedback loop

1. **Capture:** one note per participant per session (timestamps, verbatim
   quotes, task pass/fail). No diary contents.
2. **Triage weekly:** classify as gate-integrity (sev-1, fix before
   anything), activation blocker, comprehension (copy/labels), trust,
   proof, phone, design drift, or wish. Wishes do not enter the roadmap
   unless they serve Report/Ask/Remember.
3. **Fix + verify:** blockers fixed in the next build; the participant who
   hit it re-tests that task first at the next check-in.
4. **Close the loop:** tell participants what changed because of them;
   publish an anonymised beta summary (sample sizes included) before
   launch claims. Simulated results are labelled simulated, never merged
   with beta numbers.

## Metrics (opt-in, local only)

Participants may run a local report and paste/send the output themselves;
nothing is transmitted by the app. Until a `crewdiary beta-report` command
exists, facilitators collect these by observation + participant count —
do not invent a command in participant instructions.

| Metric | Source |
|---|---|
| Activation time (setup → first verdict) | Observed, session 1 |
| Setup success / door used / OS / agents connected | Observed |
| Weekly verdicts, asks resolved by precedent/standing order, repeat asks | Participant-shared local counts |
| Proof rate (done with fresh receipt ÷ done) | Participant-shared local counts |
| Gate-integrity incidents | Participant report; target zero |
| Week-4 retention (still verdicting) | Check-ins |

Report medians with n=10 stated; never percentages without the count
behind them. Targets live in [PRD.md](PRD.md#success-metrics).

## Exit criteria for beta

- ≥8/10 reach first verdict in session 1; median boss effort < 60s.
- Zero gate-integrity incidents unresolved.
- ≥5/10 still giving weekly verdicts in week 4.
- Top 3 comprehension failures fixed and re-tested.
- Every public claim updated to match what beta actually proved
  (install doors, hands mock, phone limits).
