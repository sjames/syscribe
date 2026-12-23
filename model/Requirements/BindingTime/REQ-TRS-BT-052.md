---
type: Requirement
id: REQ-TRS-BT-052
name: "params check names the guard of every rule it judges, so a generated guard can be tested against it"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-GEN-003
tags:
  - variability
  - binding-time
  - generators
---

`params check --json` shall add the key `guard`, holding the guard `id` of `REQ-TRS-BT-050`, to each `E763`, `E764` and `W755` finding and to each `undetermined` and `undeterminedRules` entry, and for a values file of the contract's stage a guard's `expr` shall evaluate to false exactly when `params check` reports a finding with that `guard` id (`ADR-SYS-GEN-003` decision 5).

1. {#file} **Values file.** The equivalence holds for a values file exported by `params export` at a stage in the guard's `checkAt`, with every item of the guard set and every closed item left at its exported value, for a guard whose `status` is `breakable` and whose `expr` is not null.
2. {#mandatory} **Mandatory rule.** An `E216` finding carries `rule:mandatory:<member>` followed by `:<parent>` for a member with a parent; no guard has that id.
3. {#file-findings} **File findings.** A finding about the file itself (`E204`, `E205`, `E206`, `E760`, `E761`, `E762`, `W751`) has no `guard` key.

**Acceptance criteria:**
- A values file for `CONF-UAV-FLIGHT-001` in `examples/generators/aconfig` that sets `Geofence` true and `rateHz` to 1 gives an `E764` finding with `guard: PC-UAV-GEOFENCE-RATE`.
- A values file exported for `CONF-UAV-BUILD-001` at stage `load` and edited to select `LegacyLink` with `Telemetry` gives an `E763` finding with `guard: rule:excludes:FEAT-UAV-LEGACY:FEAT-UAV-TELEM`.
- For every guard of the aconfig example, evaluating `expr` on each of the guard's `example` assignments yields false, and `params check` on a file built from that assignment reports that guard.
