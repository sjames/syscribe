---
type: Requirement
id: REQ-TRS-EVXFER-008
name: "With evidence transfer on, a global pass counts for a Configuration only when the TestCase's verification slice is the same in every product that contains it"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-002
tags:
  - results
  - variability
---

With `[results] transfer` set to `report` or `credit`, a global (`ingest-results` without `--config`) `pass` or `waived` verdict of TestCase `T` shall count for complete Configuration `B` only when the verification slice of `T` (`ADR-SYS-EVXFER-001` rule 1) hashes the same in every complete Configuration whose projection contains `T`. Otherwise it shall be withheld from `B`.

## Behavior

- **Scope.** The check covers every global section: function-level verdicts (joined through `testFunctions:`), session-log scenarios and records. For a record, its rig and unit part are slice members.
- **Trivially invariant.** A TestCase contained in one complete Configuration, or a model with fewer than two complete Configurations, passes the check.
- **Failures still count.** `fail`, `flaky`, `inconclusive`, `blocked`, `not-run` and `ignored` global verdicts count for every Configuration, as without transfer.
- **Read time.** The check runs when a Configuration's effective results are built, is cached per model version and Configuration, and writes nothing. With `transfer = "off"` every reader is exactly as before (`REQ-TRS-CFGRES-001`).
- **Precedence.** A record of `B`'s own replaces the global one with the same key. A withheld global pass does not block a transfer from another Configuration. A transferred and a counted global verdict for the same key combine worst-wins.
- **Every reader.** Readers that build the plain global view when no Configuration has evidence of its own (`testplan`, `W615`, `validate --all-configs`, `audit`, `show`) build per-Configuration views when transfer is on and global evidence exists.
- **Staged Configurations.** A staged Configuration with open features is left out of the invariance set. It takes a global pass only when the TestCase is invariant over the complete Configurations and its own slice equals theirs.

## Rationale

GH #587. Without it, a result that names no product counts for a product that a `--config` ingest of the same report would be refused for.
