---
type: Requirement
id: REQ-TRS-EVXFER-003
name: "A slice-identical record of another Configuration counts for the target at read time, under the project's transfer mode"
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

A record held for Configuration `A` shall be reported, and under `credit` counted, as evidence for Configuration `B` when the record's slice hash equals `B`'s slice of the same TestCase now, and the conditions below hold. Transfer is computed at read time and never written.

## Behavior

- **Opt-in mode.** `[results] transfer = "off" | "report" | "credit"` in `.syscribe.toml`, default `off`. With `off` every reader is exactly as before. With `report` transferred verdicts are shown in every reader and a transferred pass earns no coverage credit. With `credit` a transferred pass counts as a direct one does.
- **Failures always count.** A transferred `fail` (and `flaky`, `inconclusive`) counts as a failure for the target in `report` and `credit`.
- **Verdicts.** `pass`, `fail`, `flaky` and `inconclusive` transfer; `blocked`, `not-run` and `ignored` describe one session and do not; a `waived` record never transfers.
- **Refusals.** A record does not transfer when: it has no slice; `A` or `B` is a staged Configuration with open features; the TestCase is not in `B`'s projection; the TestCase sets `transferable: false` (a recognised key on `TestCase` only, `W047` elsewhere; a non-boolean is `W619` and read as false); `B` holds a direct record with the same key (test, scenario, environment, condition, unit), which always replaces a transferred one; a requirement or satisfier in the slice carries an integrity level above the project threshold; or the slices differ.
- **Integrity threshold.** By default ASIL D, SIL 4 and DAL A are refused; `transfer_max_asil` (`QM`…`D`), `transfer_max_sil` (0…4) and `transfer_max_dal` (`E`…`A`) set the highest level that may transfer. A refusal is not a finding.
- **Provenance under credit.** A transferred pass earns credit only when the source record carries `provenance.build.commit`, and `provenance.environment` when a plan of the TestCase in `B`'s projection, or the TestCase itself, has `runsOn:`. Otherwise it is shown without credit, with the reason.
- **Several sources.** When several Configurations offer a candidate for the same key, the worst verdict is used and every source is listed.
- **Read-time view.** `B`'s effective results are its `for_config` view plus the transferred records, each marked with its sources; nothing is copied into `B`'s section, so a model edit that breaks slice equality removes the transfer on the next read. Environments, conditions and units keep their meaning inside the view (`runsOn:` and rig health apply as for a direct record).
- **Global evidence.** Records ingested without `--config` never transfer. With `transfer = "off"` they count for every Configuration as before; with `report` or `credit` a global pass counts for a Configuration only on an invariant slice (`REQ-TRS-EVXFER-008`, `ADR-SYS-EVXFER-002`).
- **Coverage under credit only.** `validate` (with `--config`, `--all-configs`, and `TestPlan` views of named Configurations), `audit`, `matrix`, `coverage` and the plan verdicts take the transferred view; only under `credit` does a transferred pass give coverage.

## Documentation

The evidence-transfer guide, the `.syscribe.toml` reference (`[results]`), the `TestCase` help and template (`transferable:`), the spec.
