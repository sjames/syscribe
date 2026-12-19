---
type: PlanningItem
id: PI-EVXFER-001
name: "Evidence transfer across variants (GH #552, GH #584)"
status: done
itemType: feature
achieves: [REQ-TRS-EVXFER-001]
evidence:
  - ref: TC-TRS-EVXFER-001
  - ref: TC-TRS-EVXFER-002
  - ref: TC-TRS-EVXFER-003
  - ref: TC-TRS-EVXFER-004
  - ref: TC-TRS-EVXFER-005
  - ref: TC-TRS-EVXFER-006
  - ref: TC-TRS-EVXFER-007
  - path: repo:crates/syscribe-model/src/evidence_transfer.rs
  - path: repo:crates/syscribe/tests/evidence_transfer.rs
  - path: repo:crates/syscribe/tests/evidence_transfer_example.rs
  - path: repo:examples/evidence-transfer
tags:
  - results
  - variability
---

After pangenomes and homology-based annotation transfer: the 150% model has core, shared and unique elements, and evidence on an identical slice need not be produced twice. The most novel candidate of the survey, and the one with the largest soundness risk.

Steps: an ADR first, on when transfer is sound (what the slice must include: allocated hardware, bound parameters, the TestEnvironment); then the hash comparison on `projection_hash`, display in `matrix`/`trace`, and an opt-in switch for verdict roll-ups.

Decided in `ADR-SYS-EVXFER-001` (accepted with the owner's ten decisions, GH #584), broken down into `REQ-TRS-EVXFER-002`..`-007`.

Done: the slice and its hash stamped at every `--config` records ingest (`evidence_transfer.rs`, `slices` in the sidecar; old sidecars load and do not transfer); `[results] transfer = off|report|credit` with the integrity thresholds; the read-time view (`Transfer::effective_for_config`) used by `validate`, `audit`, `trace`, `matrix` (`passing*`), `testplan`, `show`, `requirement-coverage`, `results failures`, the LSP hover and `W615`; `results transfer` and MCP `results_transfer`; `W618`/`W619`; the baseline manifest's `readiness.evidenceTransfer` and `baseline create --no-transferred`; `transferable:` on TestCase. Documentation: both validation catalogues, the spec (results chapter), `fields.md` (TestCase and `[results]`), `help results`/`ingest-results`/`baseline`/`mcp`/`tasks`, `template TestCase`, the generated agent guide (a rule when transfer is on), `create-model.md`, `docs/model-guide/evidence-transfer.md`, `docs/guides/tests.md`, the CLI reference, the worked example `examples/evidence-transfer/`.

Not done, by design: global evidence (records without `--config`) keeps counting for every Configuration unchecked (GH #587).

