---
name: launch-gate
description: Use immediately before pushing, publishing, posting, deploying, or releasing anything — code, packages, posts, videos, listings. Preflight destination, privacy, version, links, and rollback, then get the boss verdict.
invocation: user
---

# Launch Gate

Most launch disasters are not bad products. They are wrong destinations,
leaked personal data in a screenshot, a version number nobody bumped,
and a publish that raced ahead of the boss's "show me first".

## When to use

- Before `git push`, package publish, app release, or deploy.
- Before posting publicly: social posts, videos, listings, announcements.
- Before sending anything to a customer, client, or community.

## Hard rules

1. **Re-read the boss's latest message.** A hold or "preview first" that
   arrived during the build cancels the launch, even if an earlier
   message authorised it. If a launch already raced ahead, disclose the
   timing plainly first — never present the race as approval.
2. **Destination verified, not assumed.** The repo, account, channel, and
   audience are checked live: exists, is the right one, is public/private
   as intended, and you actually have access. Never hand the boss a step
   that reveals a second blocker after they do it.
3. **Privacy scrub.** Screenshots, recordings, logs, demo data, and file
   metadata carry no personal names, emails, tokens, home paths, or
   private content. Demo data is generic and labelled demo. Grep it,
   then eyeball it.
4. **Version and links tell the truth.** Version bumped, changelog
   written, install command tested, every link in the README/post
   resolves, badges point at the real thing. Cross-links between sibling
   projects only where the target is actually public.
5. **Rollback named.** Before launching, write down how to undo it:
   unpublish window, archive/hide path, previous version, who can pull
   it. If it cannot be undone, that fact goes in the approval ask.
6. **One launch, one story.** Do not split attention across simultaneous
   launches. The demo asset, hook line, and first comment are ready
   before the button is pressed, not improvised after.

## Preflight checklist

- [ ] Boss verdict on the exact artifact being launched
- [ ] Destination exists, correct, access verified
- [ ] Privacy scrub: files, screenshots, metadata, demo data
- [ ] Version, changelog, install command tested fresh
- [ ] Links/badges resolve; no dead or private targets
- [ ] Demo/proof asset ready and honestly labelled
- [ ] Rollback/undo path written down
- [ ] Post-launch check planned: verify live, watch first signals

## Workflow

1. Run the preflight; fix failures before asking, disclose any you cannot.
2. Ask the boss once with the exact artifact, destination, and undo path
   (see ask-before-risky).
3. Launch exactly as approved. No last-minute edits without re-approval.
4. Verify live yourself: open the link, install from the public source,
   check what a stranger sees.
5. Report the receipt: link, version, timestamp, what to watch next, and
   the one decision if any (announce now, or wait).

## Anti-patterns

- Publishing, then checking whether the repo/account was the right one.
- A screenshot with a real name, email, or token in the corner.
- "Published ✅" based on a command exit code, without opening the page.
- Announcing in five places before verifying one.
- Quietly retrying a timed-out approval until it goes through.

## Invocation contract

This skill is **user-invoked**: the boss starts it (by asking, or via
the ask-boss router). It may call model-invoked skills
(ask-before-risky, prove-done, no-slop-design, checklist-build) as
part of its work — never the reverse: a model-invoked skill must not
summon this one on its own, only suggest the boss ask.

## crewdiary pairing (optional)

If crewdiary is installed, the launch decision, preflight result, and
live receipt go in the diary — the permanent record of what shipped,
when, and who approved it. BossBook works fully without crewdiary; keep
the receipt in the project changelog instead.
