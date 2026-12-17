---
type: Requirement
id: REQ-TRS-HARNESS-003
name: "A PlanningItem claim expires claim_ttl after claimedAt and an expired claim is taken over"
status: draft
reqDomain: software
reqClass: system
breakdownAdr: Decisions::HarnessADR
tags:
  - cli
  - planning
  - agents
---

A `PlanningItem` claim shall last `[agents] claim_ttl` (default `24h`), measured from `claimedAt`; the value shall
be parsed like `[ids] reservation_ttl` (a positive whole number and one of `s`, `m`, `h`, `d`), and a malformed
value shall be reported as `W762` while the default applies. A claim whose `claimedAt` is past `claimedAt +
claim_ttl` is expired; a claim whose `claimedAt` is missing or does not parse is not.

1. {#next} `next` shall offer an item whose only obstacle is an expired claim, marked with `expiredClaim: {by, at}`
   and a hazard.
2. {#w311} An expired claim shall not make an item active work for `W311`.
3. {#takeover} `claim` by another claimant shall take an expired claim over, refresh `claimedBy`/`claimedAt`, and
   say `took over <PI>'s expired claim by <who> (claimed <when>)`; a live claim shall still be refused, the message
   saying when it expires.
4. {#unchanged} `release` and a re-claim by the same claimant shall be unchanged; there shall be no new field.
5. {#visible} `show` shall mark an expired `claimedAt`, and `list PlanningItem --json` shall carry `claimExpired`.

(GH #485, `ADR-SYS-HARNESS-001` decision 3.)
