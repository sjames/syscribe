---
type: ADR
id: ADR-SYS-EVXFER-001
name: "Evidence transfer across variants: a result counts for another Configuration only when its verification slice hashes identically there"
status: accepted
tags:
  - results
  - variability
  - verification
amendments:
  - date: 2026-12-20
    by: sjames
    reason: 'Rule 14 narrowed by ADR-SYS-EVXFER-002: global evidence counts only on an invariant slice when transfer is on (GH #587)'
    ref: 107ccb44
    kind: scope-change
---

## Context

GH #584 (item 4 of the research survey, GH #552; `REQ-TRS-EVXFER-001`, `PI-EVXFER-001`). The 150%
model is a pangenome: core elements every Configuration has, shared ones some have, unique ones one
has. A result ingested for `CONF-A` (`ingest-results --config CONF-A`, `REQ-TRS-CFGRES-001`) today
counts for `CONF-A` only; `ResultsData::for_config` states it outright: "no configuration inherits
another's evidence". A product line with ten Configurations that differ only in, say, the camera
module must therefore run every software test ten times, or ingest it once without `--config`, which
makes it count for every Configuration with no check at all.

Bioinformatics transfers an annotation from one gene to another when the two are homologous. The
equivalent here: a result for `CONF-A` says something about `CONF-B` when everything the test and
the requirements it verifies depend on is the same in both projections. The owner chose this
direction from #552 on 2026-12-19, with an ADR on soundness first.

What exists:

- **Records** (`REQ-TRS-RESREC-001`, `REQ-TRS-RESJOIN-001`) are the only results tied to model
  content. At join, each record stores `tcHash` and `reqHashes`: `suspect::projection_hash` of the
  TestCase and of each verified requirement, taken on the **base (150%) model**. `W091` compares them
  with the current base model. Function-level results (`by_leaf`, cargo/JUnit) and session logs
  (`by_scenario`) carry no hash.
- **Per-Configuration evidence** sits in `by_config[<CONF>]`; `for_config` overlays it on the global
  sections. Global evidence (no `--config`) already counts for every Configuration, unchecked.
- **Projection** (`projection::project`) filters by `appliesWhen:`, drops gated inline entries
  (`features:`, `connections:`, metadata applications) and allocations, and substitutes
  `{{Feature.param}}` placeholders with the Configuration's `parameterBindings`. `project_raw` leaves
  placeholders symbolic, on purpose: suspect, `W091` and baseline hashes are taken on the base model.
- **Environments** (`REQ-TRS-RESENV-001`) select results inside a Configuration's effective results,
  never across Configurations. `TestPlan` `runsOn:` judges each listed rig.
- **Build variables** (`ADR-SYS-BUILD-001`, `build_config::resolve`) are the model-visible part of how
  a Configuration's binary differs from another's.
- **Baselines** (`ADR-SYS-BASELINE-001`) seal model content, not results; the manifest's readiness
  snapshot counts validation findings.

The stored `tcHash`/`reqHashes` cannot decide transfer: they are taken on the base model, so they are
the same for every Configuration by construction. Transfer needs a hash taken on the projection.

## Decision

1. **The verification slice.** For a TestCase `T` and a Configuration `C`, the slice `S(T, C)` is a set
   of `(canonical ref, hash)` pairs taken on the substituted projection `project(model, C)`:
   1. `T` itself, as projected (gated scenarios and inline entries gone, placeholders bound).
   2. Every requirement `T` verifies, and for each one its `derivedChildren` descendants. An
      integration test that verifies a parent is verified through what its children decompose into.
   3. Every element that satisfies one of those requirements (built-in `satisfies:` and any
      `[linkTypes]` type that `extends = "satisfies"` with coverage), as the projection's reverse
      index gives it.
   4. The **structural closure** of the elements in 3: owned members (the directory subtree),
      `typedBy`, `supertype`, `redefines`, `subsets`, `references`, the `Allocation` elements and
      `allocatedTo:`/`allocatedFrom:` targets that touch them, connection ends, and the target element
      of any `{{Elem.attr}}` value reference in a slice member. The closure follows the `Structural`
      references of `projection::outbound_refs` transitively, and does not follow traceability links
      out of the slice.
   5. The `TestEnvironment` of the record (when it names one) and the `unit.of` part definition (when
      the record names a unit).
   6. The **resolved build-variable set** of `C` (`build_config::resolve`), as one synthetic member.
      This is the only model-visible part of how `C`'s binary differs (see Open question 3 for the
      scope).

   Each member is hashed with the projection exclusions of `suspect::projection_hash` (editorial
   fields and lifecycle status left out), so `name`, `status`, `claimedBy`, `amendments` and similar
   fields do not block transfer. A member missing from either projection makes the slices differ.
   The slice hash is BLAKE3 over the sorted pairs.

2. **What is deliberately not in the slice.**
   - **The source content of `implementedBy:` files.** The paths are in the frontmatter and therefore
     in the hash. At any commit the files are the same bytes for every Configuration. Code differs
     between variants through the paths (hashed) or through build flags (member 6). Hashing file
     content would add staleness (the code changed since the run), not a cross-variant difference.
     Staleness applies to direct evidence in the same way and is outside this ADR.
   - **The build commit.** The target Configuration has no commit to compare with. A transferred
     verdict shows the source record's `provenance.build` so an assessor can see it (Open question 7
     asks whether it must be present).
   - **The rig as a hash member beyond item 5.** The rig keeps its RESENV meaning (rule 6).
   - **Requirements and elements outside the slice.** A difference elsewhere in the products does not
     block transfer. That is the purpose of the feature.

3. **Taking the source slice.** At `ingest-results --format records --config CONF-A` (and the
   `robot`/`cucumber`/plugin formats that go through the same join), the tool computes `S(T, CONF-A)`
   for each matched record and stores it with the record: `sliceHash` on the record, and the member
   pairs once per `(TestCase, Configuration)` in a `slices` table of that Configuration's sidecar
   section, so a refusal can name the member that differs. A value supplied in the report is
   discarded, as `tcHash` is. Records ingested without `--config`, records from before this feature
   and non-record results have no slice and are never transferred.

4. **The transfer rule.** A record `r` held under `by_config[A]` is a candidate for Configuration `B`
   (`A ≠ B`) when **all** of the following hold:
   - `r.sliceHash` equals `S(T, B)` computed now. The comparison is between the source as it was at
     ingest and the target as it is now. The source's current state does not matter: if `A`'s slice
     has since changed, `W091` or a re-run deals with that.
   - Neither `A` nor `B` is a staged Configuration with open features (`REQ-TRS-BT-031`); a partly
     bound selection is not a product.
   - `T` is active in `B`'s projection and does not set `transferable: false` (rule 9).
   - `B` has no direct record of its own for the same key (test, scenario, environment, condition,
     unit). A direct result always replaces a transferred one.
   - The verdict is transferable (rule 7) and no requirement in the slice is above the integrity
     threshold (rule 10).

   When several Configurations offer a candidate for the same key, the worst verdict is used
   (`result_records::worst`) and every source is listed.

5. **Transfer is computed at read time, never written.** `for_config(B)` (or a new
   `effective_for_config(B, model)` beside it, since the rule needs the model) adds the transferred
   records to `B`'s view, marked `transferredFrom: A`. Nothing is copied into `by_config[B]`. Turning
   the switch off restores today's view exactly. A model edit that breaks slice equality removes the
   transfer on the next read, with no stale copy left behind. Every transferred verdict can be
   checked from the sidecar plus the model.

6. **Environments, conditions and units keep their meaning.** A transferred record keeps its
   `environment`, `condition` and `unit`. Inside `B`'s effective results the RESENV filter applies
   unchanged: a `TestPlan` with `runsOn: [TE-HIL-01]` counts a transferred record from `TE-HIL-01`
   only. A rig that `B`'s projection gates out never vouches for `B`, because item 5 of the slice
   makes the slices differ. Rig health (`retired`, `calibrationStatus: expired`) applies as for a
   direct record. `minUnits` (`ADR-SYS-COVERAGE-001`) counts a transferred unit once, the same as a
   direct one, because the unit's part definition is in the slice.

7. **Which verdicts transfer.** `pass`, `fail`, `flaky` and `inconclusive` describe the product and
   transfer. Transferring a failure is the conservative direction, and it is the feature's cheapest
   alarm. `blocked` and `not-run` describe one session (the rig was down) and do not transfer.
   `waived` is decided by Open question 5.

8. **How a transferred verdict is marked.** A transferred verdict is never shown as a direct one:
   - `trace`, `requirement-coverage --config`, `testplan`: `TC-X [pass, transferred from CONF-A]`,
     after the existing rig suffix (`@ TE-HIL-01`).
   - `matrix`: a distinct cell state (`passing*`), with a footnote naming the sources. `--json` gives
     `transferredFrom: [CONF-A]` on every verdict that rests on transfer, and `direct: true|false`.
   - `results failures`: `<test> @ CONF-B (transferred from CONF-A)`.
   - A new `results transfer --config CONF-B [--test TC-X] [--json]` lists each candidate with
     `transferred` or `refused: <reason>` (the first differing slice member by qualified name, a
     staged configuration, an integrity level, `transferable: false`, a direct record present).
     MCP gets the same as a read-only tool.
   - `W615` and every message that names a test's verdict add the same suffix.

9. **Opt-in, at two levels.** The project turns it on in `.syscribe.toml` (`[results] transfer`, Open
   question 1). A TestCase can opt out with `transferable: false`. This is for a test whose outcome
   depends on something the model does not capture, such as calibration data loaded at run time. It
   is a recognised frontmatter key on `TestCase` only; on any other type it raises `W047`.

10. **Safety integrity.** A transfer is refused when a requirement in the slice (rule 1, items 2–3)
    carries an integrity level at or above the project threshold (Open question 4). The refusal is
    reported by `results transfer` and does not produce a finding: a missing transfer means a missing
    result, which the existing coverage codes already report.

11. **Divergence is a finding.** When `B` holds a direct record and a slice-identical record of `A`
    gives a different verdict class (pass against fail) for the same key, the slices claim the
    products are the same and the results show they are not. The model is missing something that
    matters, or the test is non-deterministic. A new warning (code assigned with the requirement,
    `--deny`-gateable, raised only when transfer is on) names both Configurations and the test. This
    is the feature's check on its own soundness.

12. **Interaction with `W091`.** Unchanged. `W091` compares a record's base-model hashes with the
    base model and reports on the TestCase whatever Configuration the record belongs to. A change that
    makes a record stale for `A` also changes `S(T, ·)` for every Configuration that contains the
    changed element, so the transfer stops silently. A transferred verdict therefore never needs its
    own staleness code. `trace` keeps showing `[stale]` on the source.

13. **Baselines.** A baseline seals model content, not results, so its seal does not change. Its
    manifest's readiness snapshot gains the transfer mode in force and, for a `frozenScope.config`
    baseline, the number of verdicts that rest on transfer and their source Configurations. Whether a
    `released` baseline may rely on them is Open question 8.

14. **Global evidence is unchanged.** Records ingested without `--config` still count for every
    Configuration without a slice check. This ADR covers only evidence that was recorded for a named
    Configuration (Open question 9).

## Consequences

- Without the switch nothing changes: no new field is required, sidecars written before this feature
  load unchanged, and no verdict moves.
- With it on, a Configuration that shares a slice with a tested one reports that test's evidence,
  visibly marked. A product line with many near-identical variants no longer has to choose between
  running every test N times and an unchecked global ingest.
- Ingest under `--config` does more work: one substituted projection per ingest and a slice per
  matched TestCase. A read of `B`'s view computes `B`'s slice for each candidate TestCase. Both are
  cached per model version (the incremental revalidator's version) and per Configuration.
- Evidence becomes easier to read as a claim about a product. The divergence warning (rule 11) gives
  the first measured signal of where the model under-specifies a variant.
- Soundness is limited by the model. Anything that changes behaviour and is visible neither in the
  slice nor in the build variables (data loaded at run time, an `#ifdef` driven by a variable the model
  does not export) breaks the guarantee. `transferable: false` and the divergence warning are the
  mitigations; the documentation must say so plainly.
- Follow-ups, requirement first: refine `REQ-TRS-EVXFER-001` and break it down under this ADR (slice
  computation and storage, the transfer rule and view, reporting, `results transfer`, divergence,
  baseline manifest), each with its codes in both validation catalogues and the discoverability
  checklist (template, help, search, tasks, explain, agent guide, docs).

## Alternatives considered

- **Compare the stored `tcHash`/`reqHashes`.** They are taken on the base model and are the same for
  every Configuration, so every result would transfer everywhere. Rejected as unsound.
- **The issue's minimal slice (TestCase, verified requirements, direct satisfiers only).** A satisfier
  is usually a `PartDef` whose variant content lives in sub-part files and inline entries with their
  own `appliesWhen:`. The owning file's hash does not change when a child file is gated differently.
  The structural closure (rule 1, item 4) closes this gap. Kept as an option in Open question 2.
- **Whole-projection equality.** Sound, but two Configurations whose projections are identical are
  the same product, so nothing would ever transfer. Rejected as useless.
- **A declared equivalence** (`evidenceFrom: CONF-A` on a Configuration, or a per-TestCase list of
  Configurations it holds for). An unchecked assertion that silently becomes wrong as the model
  changes; the hash checks the same thing on every read. Rejected.
- **Copy transferred records into `by_config[B]` at ingest.** Loses the difference between direct and
  transferred evidence once stored, does not undo when the model changes, and cannot be switched off.
  Rejected in favour of read-time computation (rule 5).
- **A feature-difference test** (transfer when no feature in which `A` and `B` differ appears in an
  `appliesWhen:` inside the slice). Misses parameter bindings, placeholder values, value references
  and build variables. The projection hash covers all of these the same way. Rejected.
- **Transfer function-level and session-log results too.** They carry no model hash and are not
  joined to a TestCase at ingest, so nothing can establish what they were about. Rejected. A producer
  that wants transfer emits records.
- **Hash `implementedBy:` file contents into the slice.** Gives no cross-variant information (rule 2)
  and duplicates a staleness check that direct evidence also lacks. Rejected; out of scope.

## Owner decisions (2026-12-19)

The owner answered the ten questions this ADR raised; each took the recommended option.

1. **Mode and default:** `[results] transfer = "off" | "report" | "credit"`, default `off`. `report`
   shows transferred verdicts in every reader without coverage credit; `credit` counts them.
2. **Slice depth:** as rule 1 states: the TestCase, the verified requirements and their derived
   descendants, the satisfiers with their structural closure, the rig and its unit's part, and
   value-reference targets. The trace neighbourhood (ADRs, hazards, goals) is not in the slice.
3. **Build variables:** the whole resolved build-variable set of the Configuration must match. A
   per-element `buildVars:` narrowing may come later if this blocks too much; ignoring them is
   rejected as unsound.
4. **Integrity threshold:** transfer is refused by default when a requirement in the slice is
   ASIL D, SIL 4 or DAL A; `transfer_max_asil`/`transfer_max_sil`/`transfer_max_dal` configure it,
   down to `QM`/`0`.
5. **Waivers:** a `waived` record never transfers.
6. **Non-pass verdicts:** a transferred `fail` counts as a failure for the target in every mode; a
   transferred pass earns credit only under `credit`.
7. **Provenance:** under `credit` the source record must carry `provenance.build.commit`, and
   `environment` when the target's plan has `runsOn:`.
8. **Released baselines:** may rely on transferred evidence, disclosed in the manifest;
   `baseline create --no-transferred` excludes it for a given release.
9. **Global evidence:** left as is by this ADR; whether to slice-check or deprecate config-less
   ingest in product-line models is a separate issue.
10. **Per-TestCase control:** opt-out, `transferable: false`, under the project switch.

## Addendum (2026-12-20)

Rule 14 and owner decision 9 are narrowed by ADR-SYS-EVXFER-002 (GH #587): with
`[results] transfer` set to `report` or `credit`, a config-less `pass` or `waived` counts for a
Configuration only when the TestCase's slice is invariant across the complete Configurations;
otherwise it is withheld (`W620`). With transfer off, global evidence is unchanged as stated here.
