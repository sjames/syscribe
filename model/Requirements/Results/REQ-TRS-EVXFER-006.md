---
type: Requirement
id: REQ-TRS-EVXFER-006
name: "Slice-identical records that disagree raise a warning, and malformed transfer settings are reported"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-EVXFER-001]
breakdownAdr: ADR-SYS-EVXFER-001
tags:
  - results
  - variability
---

With evidence transfer on, `validate` shall warn when two Configurations whose slices of a TestCase are identical record a pass and a fail for it, and shall report malformed transfer settings rather than silently applying them.

## Behavior

- **`W618`** (warning, raised only when transfer is on, `--deny`-gateable): two Configurations hold direct records for the same key of a TestCase whose stored source slice equals the other's current slice, and one records `pass` while the other records `fail`. The finding is on the TestCase and names both Configurations, the test, scenario and environment. A TestCase with `transferable: false` and staged Configurations are not checked. It is the feature's check on its own soundness: the model misses a difference between the products, or the test is not deterministic.
- **`W619`** (warning): a malformed `[results] transfer` / `transfer_max_asil` / `transfer_max_sil` / `transfer_max_dal` entry (reported against `.syscribe.toml`, the default kept), or a `transferable:` on a TestCase that is not `true` or `false` (read as false).

## Documentation

Both rows in `prompts/spec/validation.md` and `docs/validation/rules.md`, `explain W618` / `explain W619`.
