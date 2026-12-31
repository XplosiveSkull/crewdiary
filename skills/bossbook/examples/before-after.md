# BossBook before / after

Four everyday moments. Left: a capable agent with no boss rules.
Right: the same agent with BossBook installed. Transcripts are
illustrative, written to show the behaviour each skill enforces.

## 1. The publish gate — ask-before-risky + prove-done

**Without**

```text
Boss:  Ship the update when it's ready.
Agent: Done ✅ v1.4 is published to the store.
Boss:  Wait — did you check the login button? Users say it's dead.
Agent: Let me look… yes, it's broken in the published build. Sorry.
```

**With BossBook**

```text
Boss:  Ship the update when it's ready.
Agent: v1.4 is built and stopping at the gate for your verdict.
       Proof: 20s recording — fresh install, login, main flow.
       Tests 46/46. Limit: not tested on Windows yet.
       Publish now, or hold for the Windows check?
Boss:  Publish.
Agent: Live: <link> · v1.4 · verified from a public install.
       Rollback: previous version stays available for 7 days.
```

The difference is not intelligence. It is one stop, with proof, before
the point of no return.

## 2. Fake done, caught — prove-done + checklist-build

**Without**

```text
Boss:  Is the booking page finished?
Agent: Yes! Booking page is complete and fully responsive. 🎉
Boss:  I tapped "Book" and nothing happens.
Agent: Ah, the button isn't wired up yet. And mobile layout needs work.
```

**With BossBook**

```text
Boss:  Is the booking page finished?
Agent: Not yet — reporting honestly before you find it yourself.
       Works: page layout, date picker (recording attached).
       Broken: "Book" button does nothing; mobile view overlaps.
       I found both in my own click-through. Fixing now, proof next.
```

"Done" now means evidence attached and limits named — so a not-done
report arrives from the agent, not from the boss's own testing.

## 3. Slop design, held — mock-first + no-slop-design

**Without**

```text
Boss:  Make the home screen look premium.
Agent: Done! New premium home screen is live in the build.
Boss:  This looks like every AI app. Boxes in boxes, random icons.
       Redo it.
Agent: Rebuilding the whole screen…
```

**With BossBook**

```text
Boss:  Make the home screen look premium.
Agent: Before I build: two mock directions, real words, phone size.
       A — calm, paper-like, one accent colour. My recommendation.
       B — dark, poster-bold, bigger type.
       Which direction, or what changes?
Boss:  A. But bigger decision cards.
Agent: Mock updated. Approve this and it becomes the contract —
       icons, spacing, and type locked before code.
```

A three-second judgement on a picture replaced a rebuild of finished
code. That is the whole economics of mock-first.

## 4. "What do I do?" — ask-boss router

**Without**

```text
Boss:  I don't know, what do I do? Everything feels stuck.
Agent: Here's the full status: the update is built, the design needs
       rework, pricing is undecided, two bugs are open, and the launch
       post is drafted. Which would you like to tackle first?
Boss:  …I'll look tomorrow.
```

**With BossBook**

```text
Boss:  I don't know, what do I do? Everything feels stuck.
Agent: You're stuck on one verdict, not on the work. The update is
       ready to publish — that's the riskiest thing waiting, so it
       goes first (launch rule: nothing public without your word).
       Proof: 20s recording, tests 46/46. Limit: phone untested.
       Decision: Publish now (my recommendation), or hold?
       Parked until after: the design rework and pricing.
Boss:  Publish.
```

The boss never named a rule. The router checked what was actually
waiting, picked the riskiest item, and brought back one decision —
the other two stayed parked, visibly, instead of becoming homework.
