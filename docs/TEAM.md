# Team / multi-user 👑

Single-boss is the default and stays exactly as before. Add people
only when you want a crew of humans around the crew of agents.

## Add your team

```sh
crewdiary team add alex            # first user = boss (token shown once)
crewdiary team add priya --role member
crewdiary team add guest --role viewer
crewdiary team list
```

Each person gets a token (hashed at rest, shown once) and runs:

```sh
CREWDIARY_USER=priya CREWDIARY_USER_TOKEN=<token> crewdiary brief
```

Claimed identity is verified on **every** command, reads included.
No identity in team mode = read-only viewer.

## Roles

| Role   | Can do |
|--------|--------|
| boss   | everything, incl. team management |
| admin  | approve decisions, manage agents/tasks/phones |
| member | assign/manage **own** agents' tasks, own dumps/schedule |
| viewer | read-only |

- Only boss/admin approve decisions. **Agents never can** — unchanged.
- Members add agents (owned by them automatically) or the boss gives
  them one: `crewdiary team own <agent> <user>`.
- The last boss can't be demoted or disabled.
- Every consequential action is audit-logged with the actor
  (`decided_by`, ledger `actor` fields): who did what, permanently.

## Honest limits

This is **local multi-user**: everyone shares one crewdiary home
(one machine / shared folder / SSH into the boss machine). There are
no cloud accounts and no sync server — that's the local-first deal.
Remote teammates reach it via their own VPN/SSH, or their agents log
in via the tunnel (docs/TUNNEL.md) while humans use the phone PWA
(docs/MOBILE.md).
