# Phone companion + notifications 📱

Your crew diary on your phone — as an installable PWA served from your
own computer. No app store, no account, no cloud.

## Pair your phone (2 minutes)

```sh
crewdiary mobile pair                 # prints a 6-digit code (5 min, single use)
crewdiary mobile serve --lan          # same Wi-Fi as your phone
```

Open the printed URL on the phone, enter the code, then browser menu →
**Add to Home Screen**. The Sky Glass brief (Day Score, waiting
decisions, today, crew) now lives on your home screen like an app.

- **Read-only by default** (safest). To approve/reject from the phone:
  `crewdiary mobile pair --allow-decide` — your explicit choice.
- Device tokens are hashed at rest, revocable instantly:
  `crewdiary mobile devices` / `crewdiary mobile revoke <id>`.
- Pairing codes: 5-minute expiry, single use, hashed, brute-force
  rate-limited (5 attempts/minute).
- Default bind is loopback (this machine only). `--lan` exposes the
  pairing page to your Wi-Fi — pair, then restart without `--lan`, or
  keep the daemon/widget for daily use and serve only when needed.
  Away from home: use your own Tailscale/WireGuard to reach it; don't
  port-forward it to the internet.

## Notifications

- **Desktop pop-ups** (daemon alerts: decisions, budgets, reminders):
  `crewdiary notify on` — uses notify-send / osascript / PowerShell
  toast already on your machine. `crewdiary notify test` to check.
- **Phone web notifications**: while the PWA is open it polls every
  30s and notifies when a new decision lands (browser permission).
- **True push (APNs/FCM)** needs a hosted relay with Apple/Google
  credentials — that breaks local-first, so it is **not built in and
  off by design**. Optional self-hosted relay design, if you ever
  want it: a tiny server you run holds only device push tokens +
  "something is waiting" pings (no diary content); crewdiary daemon
  POSTs a content-free ping; the phone then fetches the brief from
  your machine over your VPN/tunnel. Content never leaves your
  machine; the relay learns only timing. Build it only if the PWA +
  desktop notifications prove not enough.
