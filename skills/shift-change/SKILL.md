---
name: shift-change
description: Use when handing work to another agent or tool — usage limit hit, switching Claude/Codex/Cursor, session ending mid-task — and when receiving such a handoff. Builds a judgement packet (goal, done, tried/failed, decisions, proof, next step, must-not-change); receiver must read back before starting.
invocation: model
---

# Shift Change — hand the shift, lose nothing

## Hard rules
1. **Packet, not transcript.** Goal, done, tried/failed, decisions with
   reasons, proof, next step, must-not-change. A chat dump is not a handoff.
2. **Incomplete packet = no handoff.** Every field filled or the packet
   refuses to build (`crewdiary shift make`).
3. **Ack before work.** Receiving agent reads back goal + next step +
   must-not-change; mismatch or expired packet → stop and ask, never guess.
4. Packets are crewdiary handover records (`handover_packet` event) with
   claim leases — one holder at a time, expiry fail-closed.
5. Decisions inside the packet cite the ledger; the receiver inherits
   Already Answered + scars, so it never re-asks or repeats.
