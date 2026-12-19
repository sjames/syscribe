---
type: Requirement
id: REQ-TRS-EVXFER-002
name: "A record ingested for a Configuration carries the hash of its verification slice in that Configuration"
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

When `ingest-results` stores result records for a Configuration (`--config`, with `--format records`, `robot`, `cucumber` or `plugin:<alias>`), each record matched to a TestCase shall carry the hash of that TestCase's verification slice in the Configuration's substituted projection, and the slice's members shall be stored so a later refusal can name the member that differs.

## Behavior

- **The slice** (`ADR-SYS-EVXFER-001` rule 1) is the set of `(canonical reference, projection hash)` pairs, taken on `projection::project` of the Configuration (placeholders bound): the TestCase as projected; every requirement it verifies and their `derivedFrom` descendants; every element satisfying one of those (`satisfies:` and coverage link types extending it); the structural closure of the satisfiers (owned members, `typedBy`/`supertype`/`redefines`/`subsets`/`references`, the types of inline usages, allocations touching them and their ends, connection ends) and the target element of any `{{Elem.attr}}` value reference in a member; the record's `TestEnvironment` and `unit.of` part definition; and the resolved build-variable set of the Configuration as one synthetic member. Each member is hashed with the projection exclusions of suspect links (`suspect::projection_hash`), so editorial fields and lifecycle status do not count. A member the projection does not contain is recorded as `absent`. The slice hash is BLAKE3 over the sorted pairs.
- **Storage.** The hash is stored on the record as `sliceHash`; the members are stored once per (TestCase, slice) in the Configuration's section under `slices`. Slices of records a later ingest supersedes are dropped with them.
- **Discarded when supplied.** A `sliceHash` a report carries is discarded, as `tcHash` is.
- **Taken whatever the mode.** The slice is stamped at every `--config` records ingest, so turning transfer on later needs no re-ingest.
- **No slice.** A record ingested without `--config`, a record whose TestCase is not in the Configuration's projection, a record from a sidecar written before this feature and every non-record result carry no slice and never transfer. Such sidecars keep loading unchanged.

## Documentation

The `ingest-results` help, the results page of the model guide, the evidence-transfer guide, the CLI reference.
