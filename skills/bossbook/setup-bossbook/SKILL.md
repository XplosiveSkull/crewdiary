---
name: setup-bossbook
description: Use once, when the boss first installs BossBook or says "set me up", "get started", or "how does this work?" Asks three plain questions — trust defaults, where verdicts should reach them, where the diary lives — one at a time, and saves the answers as standing guidance every agent reads.
invocation: user
---

# Setup BossBook

Three questions, asked like a person, answered in plain words. The
answers become standing rules, so the boss never has to repeat them to
the next agent.

## When to use

- First install, or the boss says "set me up" / "how does this work?"
- A new machine, a new agent, or the boss wants to change a default
  ("actually, ask me about everything from now on").
- Standing guidance is missing or empty and the boss agrees to set it.

Run it once. If answers already exist, show them and ask what to
change — never re-interrogate from zero.

## Hard rules

1. **One question at a time.** Wait for the answer before the next
   question. Three questions in one message is a form, and forms get
   abandoned.
2. **Plain words, tappable options.** No jargon: not "autonomy level"
   but "how much may I do without asking?" Every question carries two
   or three options written as the boss's reply, with the safe default
   marked as the recommendation.
3. **The boss's answers, word for word.** You are writing down their
   rules, not inventing rules for them. Never add a standing rule the
   boss did not choose, and never widen trust beyond what they picked.
4. **Safe default when unsure.** If the boss says "you decide", pick
   the option that asks more, not less, and say so.
5. **Confirm before saving.** Read the three answers back in one short
   summary and get a yes before writing anything.
6. **Prove it saved.** After writing, read the guidance back and show
   the boss their own rules. "Saved" without the read-back is a claim,
   not proof.

## The three questions

Ask in this order. Adapt the wording to the boss's language; keep the
meaning.

**1. Trust — how much may agents do without asking?**

> "How much should I do on my own?
> A) Look freely, ask before touching — I can read and draft anything,
> but publishing, paying, deleting, or sending always waits for you.
> (Recommended)
> B) Ask before most changes — even local edits wait for your word.
> C) Move fast on small things — only money, deletion, and anything
> public waits."

**2. Verdict channel — where should decisions reach the boss?**

> "When I need your verdict, where should it reach you?
> A) Here on this computer. B) On your phone. C) Both — phone for
> urgent, computer for the rest."

**3. Diary location — where do the records live?**

> "Your diary — every decision and proof, kept so agents remember —
> lives on this computer by default, in a folder only you control.
> A) Keep the default. (Recommended)
> B) Put it in a folder I choose.
> C) No diary for now — rules only, nothing recorded."

If the boss picks a folder, ask which one in plain words and confirm
the exact path back before using it. Never move an existing diary
without a separate, explicit yes — moving records is a risky action.

## Workflow

1. Check what already exists: run `crewdiary guidance show`. If rules
   are already there, show them and ask what to change instead of
   starting over. If crewdiary is not installed, say so plainly and
   offer the choice: install it (a risky action — ask first, show the
   exact command), or save the answers in a plain guidance file the
   agent reads each session.
2. Ask the three questions, one at a time, waiting for each answer.
3. Read the answers back as one short summary. Get a yes.
4. Save the answers into the standing guidance that
   `crewdiary guidance show` reads: the file `guidance.md` inside the
   diary home (`$CREWDIARY_HOME`, default `~/.crewdiary/`). Note the
   guidance command is read/edit only — `show` prints the file, `edit`
   opens it in the boss's editor; there is no write command. So, only
   after the boss's yes in step 3, write the marked setup block below
   into that file yourself, with the three answers in the boss's own
   words. This is the one exception to "agents never edit guidance":
   you are the boss's pen for words they just dictated and confirmed,
   nothing more. If guidance already exists, keep every existing rule
   and replace only the old block between the markers — never overwrite
   the boss's other standing rules. If the file does not exist yet,
   create it with a `# Standing guidance` heading, then the block.

   ```markdown
   <!-- bossbook-setup:start -->
   ## BossBook setup — my standing answers
   - Trust: <the option the boss picked, in their words>
   - Verdicts reach me: <here / phone / both>
   - Diary: <default folder / the folder they chose / rules only>
   <!-- bossbook-setup:end -->
   ```

   (The boss can hand-edit the same file any time with
   `crewdiary guidance edit`, which opens it in their editor.)
5. Read it back and verify: run `crewdiary guidance show`, check the
   printed block matches the three answers word for word, and show the
   boss their saved rules. If the read-back does not match, fix the
   block and read back again — setup is not done until the read-back
   matches.
6. End with one decision, not a manual: "You're set up. Want to try
   the first real task, or see an example of how a verdict looks?"

## What to show the boss

```text
You're set up. Your standing rules, saved and read back:
- Look freely, ask before touching: publish / pay / delete / send
  always waits for your verdict.
- Verdicts reach you: phone for urgent, computer for the rest.
- Diary: on this computer, default folder.
Every agent reads these before starting. Change them any time —
just tell me, or run: crewdiary guidance edit
```

## Anti-patterns

- A setup form: all questions at once, or questions about tools,
  models, or config files the boss should never have to know.
- Defaults chosen silently because asking felt slow.
- Saving answers without the read-back, or overwriting existing
  guidance to write the new block.
- Installing software, moving a diary, or pairing a phone as a
  "setup step" without its own explicit yes.
- Ending setup with a feature tour instead of one next decision.

## Invocation contract

This skill is **user-invoked**: the boss starts setup, or agrees to it
when offered. A user-invoked skill may call model-invoked skills
(ask-before-risky before an install, prove-done for the read-back).
The reverse never happens: a model-invoked skill must not start setup
on its own — it can offer, in one line, and wait.

## crewdiary pairing (optional)

Setup writes into crewdiary's standing guidance, which every connected
agent reads at session start — that is what makes the answers stick
across agents and sessions. Without crewdiary, save the same three
answers in a plain `guidance.md` where the agent will read it, and say
honestly that the diary and verdict inbox are not connected.
