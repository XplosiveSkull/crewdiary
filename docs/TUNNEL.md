# Cloud agents via tunnel 🔒

Agents running elsewhere (cloud VM, hosted runner, another machine)
can log into your diary — through **your** tunnel, with **their**
token, agent-safe verbs only. Off by default.

## Safest route

```sh
crewdiary connect add generic --name cloud-agent   # token + Ask + budget cap
crewdiary tunnel serve --port 7879                 # loopback webhook
cloudflared tunnel --url http://127.0.0.1:7879    # OR: tailscale funnel 7879
```

Cloud agent then POSTs to `<tunnel-url>/log`:

```http
Authorization: Bearer <agent token>
{"agent":"cloud-agent","kind":"note","text":"finished the migration"}
```

Kinds: `run_start`, `run_end`, `decision`, `note`, `budget_check`.
That's the whole surface.

## Guarantees (enforced in code + tests)

- crewdiary itself **never opens a public port** — loopback only;
  the tunnel is yours, under your account, stoppable by you.
- **Token mandatory**: tokenless agents are refused on this surface
  even though local CLI tolerates them. Hashes only at rest.
- **Never-approve**: approve / autonomy / budget / guidance / delete
  verbs do not exist here. A leaked token can log noise as that
  agent — it cannot approve its own decisions or raise its budget.
- **Rate limit** 60 requests/minute/agent, 64KB body cap.
- **Audit**: every request + auth failure lands in the ledger
  (`tunnel_request` / `tunnel_auth_failed` events).
- **Revoke instantly**: `crewdiary connect revoke cloud-agent`.

## Honest warnings

Anyone with the tunnel URL + a leaked token can impersonate that
agent's logging. Keep tokens in the cloud agent's secret store, use
one agent identity per cloud worker, stop the tunnel when idle, and
prefer Tailscale (private tailnet) over a public Funnel/Cloudflare
URL when the agent can join your tailnet.
