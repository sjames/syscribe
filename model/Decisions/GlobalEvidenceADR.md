---
type: ADR
id: ADR-SYS-EVXFER-002
name: "Global (config-less) results in product-line models: with evidence transfer on, a global pass counts for a Configuration only when the TestCase's slice is the same in every product"
status: proposed
tags:
  - results
  - variability
  - verification
---

## Context

GH #587, split from GH #584 (`ADR-SYS-EVXFER-001`, Open question 9, owner decision 2026-12-19:
"left as is by this ADR; whether to slice-check or deprecate config-less ingest in product-line models
is a separate issue"). Results ingested without `--config` count for every Configuration with no check.
With `[results] transfer` on, a result recorded for `CONF-A` must pass the slice check of
`ADR-SYS-EVXFER-001` rule 4 to count for `CONF-B`, and a global result does not have to pass it. The
facts below were checked at c11ba264 with `syscribe 0.66.0` on scratch copies of the models.

**How global evidence is stored.** `.syscribe/results.json` (`ResultsData`) has three global sections,
and each `by_config[<CONF>]` entry has the same three:

- `by_leaf` (+ `details`), written by `cargo-json` and `junit`. It is keyed by function and joined to a
  TestCase only at read time, through `testFunctions[].function`.
- `by_scenario`, written by `session-log`. It is keyed `"{TC}::{scenario}"`.
- `records` + `by_record` (+ `unmatched`), written by `records`, `robot`, `cucumber` and `plugin:`.
  `testCase` is resolved at ingest (`REQ-TRS-RESJOIN-001`). Each record stores `tcHash`/`reqHashes`
  taken on the base model, which `W091` reads.

`evidence_transfer::stamp` runs only under `--config`. A global record has no `sliceHash`, and a
`sliceHash` in the report is discarded (test `a_global_ingest_has_no_slice_and_a_supplied_slice_hash_is_discarded`).

**How it is joined.**

- `ResultsData::for_config(B)` overlays `B`'s own sections on the global ones. Per key, `B`'s own entry
  replaces the global one, even when the global one is worse.
- Without a Configuration, `verdict_for`, `scenario_verdict` and `testcase_record_verdict` take the
  worst over the global sections and every Configuration.
- `Transfer::analyse` reads only `by_config` sections. Its "direct record" set is `B`'s own section, so
  a global record never blocks a transfer. `apply` merges a transferred verdict with the global one
  for the same key, and the worse of the two is used. `W618` (divergence) ignores global records.
- `view_for_env` filters global records by environment, like per-Configuration ones. `by_leaf` and
  `by_scenario` carry no environment and are not filtered. So a function-level global pass also
  satisfies a member of a `runsOn:` plan.
- Several readers short-circuit to the plain global view when `by_config` is empty:
  `testplan::result_views`, `validate --all-configs`/`audit` (`query.rs`, `audit.rs`), `show`'s
  per-Configuration cell and `Transfer::effective_for_config`. A model with only global evidence
  therefore never builds a per-Configuration view.

**Which verdicts global evidence feeds.**

- `trace` (`[pass]`, unmarked, with or without `--config`).
- `matrix` columns.
- `testplan` verdicts and `W615`.
- `results failures`, `show`, LSP hover, `audit`, `safety-case`, `coverage tree`.
- `validate`'s results codes: `W010`, `W312`/`E319` (fail only), `W091`.
- The baseline manifest's readiness snapshot.

It does **not** feed:

- `requirement-coverage`. Its verdict classes (`executable`, `descriptive-only`, …) come from
  executable evidence. It reads the results sidecar only to list verdicts that rest on transfer.
- `W002`/`W003`/`W305`/`W300`. These ask whether an active TestCase exists and never read results.

Nothing in this ADR can move them.

**Who writes global evidence.**

- The CLI writes it whenever `--config` is omitted.
- MCP `ingest_results` (`cargo-json`/`junit`) has no `config` argument, so every MCP ingest is global.
- The web UI shows no verdicts. Its `/api/validation` findings include the results codes above.
- `ingest-results` says nothing when a product-line model receives a global ingest.

**The gap, reproduced.** Take `examples/evidence-transfer` (`transfer = "credit"`) and give
`Architecture::BrakeController` an inline entry with `appliesWhen: Features::Camera`.

- `ingest-results --format records --config CONF-ET-CAM cam.json`: `CONF-ET-BASE` shows
  `TC-ET-001 [unknown]` and matrix `▣`. `results transfer` says `refused: slice differs:
  Architecture::BrakeController differs`.
- The **same file** ingested without `--config`: `CONF-ET-BASE` shows `TC-ET-001 [pass]` and matrix
  `✓`. `results transfer` says "No record of another Configuration is a candidate".

The weaker statement (no product named) gets the stronger credit.

**What exists in the repository.**

- No product-line model in the repository has a results sidecar: `model/` (3 Configurations),
  `model_gti` (4), `examples/hple-multitier` (4, no TestCase), `examples/staged-configuration` (3, no
  TestCase), `examples/evidence-transfer` (2; its README ingests with `--config`).
  `examples/results-records` has no Configuration, so it is not a product line.
- The committed sidecars are `examples/chat-to-code/model` (junit, 17 functions, no Configuration),
  `qual/fixtures/TC-TRS-PLAN-005/model` (cargo-json, 1 function, 2 Configurations, transfer off; its
  `testplan` verdict `pass` is asserted by TC-TRS-PLAN-005, and `audit --plan` exit 0 by TC-TRS-PLAN-006)
  and `qual/fixtures/TC-TRS-OUT-009/results` (cargo-json, 2 functions, 1 Configuration).
- Only `examples/evidence-transfer` turns transfer on.
- So **no stored verdict in the repository moves** under any option below with the current settings.

**How variant the slices are.** Method: in a scratch copy, turn transfer on (`report`, integrity
limits opened). Ingest one whole-TestCase record per TestCase under each Configuration (kept apart by a
`condition`). Then read `results transfer --json` for each target, which uses the real slicer.

| Model | TestCases | same slice in every product that has it | in one product only | slice varies |
|---|---|---|---|---|
| `model/` (3 Configurations) | 792 | 789 | 2 (`TC-UAV-CARGO-001`, `TC-UAV-MAP-001`) | 1 (`TC-UAV-VAR-001`: `Interfaces::PowerPortReceiverDef`) |
| `model_gti` (4) | 41 | 23 | 2 (`TC-GTI-MPPT-002`, `TC-GTI-MPPT-003`) | 16 |
| `examples/evidence-transfer` (2) | 2 | 1 (`TC-ET-001`) | 1 (`TC-ET-002`) | 0 |
| `qual/fixtures/TC-TRS-PLAN-005` (2) | 1 | 1 (`TC-NAV-001`) | 0 | 0 |

The 16 `model_gti` TestCases whose slice varies, each with the first member that differs:

- `System::Software::StringMonitor`: `TC-GTI-CERT-001`, `TC-GTI-CERT-002`, `TC-GTI-ENV-002`,
  `TC-GTI-ENV-003`, `TC-GTI-GRID-001`, `TC-GTI-GRID-002`, `TC-GTI-PROT-IN-001`, `TC-GTI-PROT-US-001`.
- `System::Software::ArcFaultAnalyser`: `TC-GTI-MCU-001`, `TC-GTI-MCU-002`.
- One each:
  - `TC-GTI-COM-004`: `Interfaces::DrivePort`.
  - `TC-GTI-ENV-001`: `REQ-GTI-SYS-042`.
  - `TC-GTI-PLAT-001`: `REQ-GTI-SYS-061`.
  - `TC-GTI-SYS-001`: `REQ-GTI-SYS-005`.
  - `TC-GTI-SYS-002`: `REQ-GTI-HW-004`.
  - `TC-GTI-SYS-005`: `REQ-GTI-SYS-023`.

They are the integration and system tests: a TestCase that verifies a parent pulls in the satisfiers
of every descendant (`ADR-SYS-EVXFER-001` rule 1, item 2), and one of them is variant.

**What a slice check would move, hypothetically.** Ingest a pass for all 41 `model_gti` TestCases
without `--config`:

- *Today:* matrix 251/251 cells `✓`; all six TestPlans `pass`.
- *Under rule 1 below:* the 16 passes count for no Configuration. 132 matrix cells become `▣`:
  - `CONF-GTI-IN-M2-001` 34;
  - `CONF-GTI-IN-M3-001` 32;
  - `CONF-GTI-US-M2-001` 34;
  - `CONF-GTI-US-M3-001` 32.

  They fall on 37 requirements, including all eight `REQ-GTI-STK-*`. All six TestPlans
  (`TP-GTI-EXEC-IN-001`, `TP-GTI-EXEC-US-001`, `TP-GTI-IN-M2-001`, `TP-GTI-IN-M3-001`,
  `TP-GTI-US-M2-001`, `TP-GTI-US-M3-001`) go from `pass` to `incomplete`. Coverage percentages do not
  change, because "covered" means a non-draft member TestCase.
- *Under deprecation alone:* nothing moves.

**What "base-model slice" can mean.** The issue's option (a) needs a slice for a result that names no
product. There are two readings:

1. *The 150% slice.* Take the slicer on the unprojected model: placeholders stay symbolic and nothing
   is gated out. Projection removes gated elements and entries and substitutes placeholders. It keeps
   surviving elements unchanged, `appliesWhen:` included. So this slice equals `S(T, B)` exactly when
   nothing in `T`'s slice is gated out of `B` or substituted in `B`: `B` must hold *all* the slice's
   variant content. That credits the "fullest" product, not the one that was tested. It also has no
   build-variable member (rule 1, item 6), because there is no Configuration to resolve. And
   `Slicer::new` needs a Configuration.
2. *The invariant slice.* `S(T, C)` is the same for every complete Configuration `C` that contains
   `T`. This is the only claim a result that names no product can support: whatever product was
   tested, it was the same as `B` as far as the model knows. It needs nothing stored at ingest, works
   with today's slicer and stays sound in the same sense as `ADR-SYS-EVXFER-001`. It is computed at
   read time from the current model, like the transfer target's slice. Staleness of the result itself
   stays with `W091`.

## Decision

1. **With `[results] transfer` on (`report` or `credit`), a global pass counts for Configuration `B`
   only when the TestCase's slice is invariant.** For a TestCase `T` and a complete (not staged)
   Configuration `B` whose projection contains `T`, the global evidence of `T` counts for `B` when
   `S(T, C)` (`ADR-SYS-EVXFER-001` rule 1, items 1–4 and 6) hashes the same for every complete
   Configuration `C` whose projection contains `T`. For a record, item 5 (rig and unit part) also
   counts.
   - A TestCase contained in a single Configuration is invariant trivially. So is any TestCase in a
     model with fewer than two complete Configurations.
   - Otherwise the global `pass` and `waived` verdicts of `T` are **withheld** from `B` (see
     Open questions 2 and 3).
   - `fail`, `flaky`, `inconclusive`, `blocked`, `not-run` and `ignored` keep counting everywhere, as
     today. A failure seen on an unknown product is still a failure of the line.
2. **It applies to every global section** (see Open question 4). The check is on the TestCase, so it
   covers `by_leaf` (through `testFunctions:`), `by_scenario` and `records` alike. A function named by
   two TestCases can count for one and be withheld from the other.
3. **Read time, never written.** As in `ADR-SYS-EVXFER-001` rule 5, the check runs when a
   Configuration's effective results are built (`effective_for_config`). It is cached per model
   version and Configuration, and nothing in the sidecar changes. Turning transfer off restores
   today's view exactly. Every reader that short-circuits on an empty `by_config` (listed in Context)
   must build per-Configuration views when transfer is on and global evidence exists.
4. **Precedence.**
   - `B`'s own record still replaces the global one for the same key.
   - A transferred record and a counted global one for the same key still combine worst-wins.
   - A withheld global pass is not a "direct record" and does not block a transfer from another
     Configuration.
5. **Environments, conditions and units.** `view_for_env` still filters inside `B`'s effective
   results. A global record naming a rig that some product gates out makes the slice vary (item 5), so
   it is withheld. `by_leaf`/`by_scenario` keep having no environment.
6. **Marking.** A counted global verdict is shown as today, unmarked. A withheld one is shown and never
   counted:
   - `trace`/`testplan`: `TC-X [unknown; global pass withheld: slice varies (<first differing member>)]`.
   - `matrix --json`: `globalWithheld: true`.
   - `results transfer --config B` lists global candidates with the source `global` and `counted` or
     `withheld: <reason>`, and MCP `results_transfer` returns the same.
   - A new warning (provisionally `W620`, raised only with transfer on, draft TestCases exempt,
     `--deny`-gateable) is raised once per TestCase, naming the Configurations it is withheld from
     and the first differing member.
7. **Deprecation notice, not a deprecation.** In a model with two or more complete Configurations,
   `ingest-results` without `--config` prints one line on stderr. It names the number of matched
   TestCases whose slice varies and suggests `--config`. Exit status and output are unchanged, and no
   validation finding is raised. MCP `ingest_results` gains an optional `config` argument (parity with
   the CLI) and returns the same notice as `notice`. A global ingest stays a valid way to record host
   unit tests that do not vary.
8. **Migration.** A new `results attach --config <CONF> [--test <TC>…] [--dry-run]` moves global
   evidence of the named TestCases into `by_config[<CONF>]`. It stamps the slice of `CONF` as
   `--config` ingest does, refuses a record that `W091` reports stale, and is a guarded write. A
   report still on disk can instead be re-ingested with `--config`; `records_meta.source` names it.
9. **Divergence.** `W618` also compares a counted global record with a direct record of `B` for the
   same key when the slice is invariant (see Open question 7).
10. **Without transfer nothing changes.** With `transfer = "off"` (the default), global evidence counts
    for every Configuration as today (`REQ-TRS-CFGRES-001`). This keeps `ADR-SYS-EVXFER-001` rule 14
    for projects that have not opted in, and replaces it for projects that have.

## Consequences

- With transfer on, a global result can no longer vouch for a product it may not have tested. The
  `CONF-ET-BASE` gap in Context closes.
- Projects that turn transfer on and ingest system tests globally will see passes withheld. In
  `model_gti`, that is 16 of 41 TestCases and 132 matrix cells. The fix is to ingest per Configuration,
  which transfer then makes cheap for the invariant TestCases. `results attach` and the ingest notice
  are the path to it.
- Projects with transfer off see one stderr line per global ingest into a product line and nothing
  else.
- Compatibility at c11ba264: no stored verdict in the repository moves.
  - `crates/syscribe/tests/evidence_transfer.rs::global_evidence_is_unchanged` asserts rule 14. Its
    fixture slice is invariant, so its assertion still holds, but it must be renamed and complemented
    by a withheld case.
  - `REQ-TRS-EVXFER-003`'s "Global evidence unchanged" bullet and `ADR-SYS-EVXFER-001` rule 14 are
    narrowed to transfer off.
  - `REQ-TRS-CFGRES-001`'s "effective results" gains the exception.
  - `TC-TRS-PLAN-005`/`-006` (transfer off) are unaffected.
- Cost: a slice per (TestCase with global evidence, complete Configuration containing it), reusing
  the per-Configuration `Slicer` that transfer already builds. `model/` (792 TestCases, 3
  Configurations) ran the whole measurement above, including three full ingests, in 12.5 s.
- Discoverability (template, help, search, tasks, explain, agent guide, docs) applies to the new code,
  the notice, `results attach` and the MCP argument. The new code needs a row in both validation
  catalogues.

## Alternatives considered

- **(a) as the issue words it: records only, stamped against the 150% slice.** It credits the product
  that holds every variant, not the tested one. It needs a slicer without a Configuration and has no
  build member. It also leaves `cargo-json`/`junit`, the most common global source and the only MCP
  one, unchecked. Rejected in favour of rule 1.
- **(b) alone: warn, change no verdict.** The gap stays open in exactly the projects that asked for
  sound cross-variant evidence. Kept as the notice in rule 7, not as the fix.
- **Deprecate config-less ingest outright (error after a grace period) in product lines.** Host unit
  tests legitimately run once, and the invariant check already lets them count. Rejected.
- **Apply rule 1 whatever the transfer mode.** This is sound, but it moves verdicts in projects that
  never opted in. `model_gti` alone would lose 132 passing cells if it ingested globally. Kept as Open
  question 5.
- **Stamp global records with every Configuration's slice at ingest.** This adds ingest cost and
  sidecar size and covers records only. The read-time check gives the same answer for the current
  model. Rejected.

## Open questions

These are policy choices for the owner. Each lists the options and a recommendation.

1. **Which remedy.**
   - (a) The slice check of rule 1 when transfer is on.
   - (b) Deprecation only: a notice or warning, no verdict moves.
   - (c) Both: (a), plus the notice of rule 7.
   - (d) Neither: document the gap.

   *Recommendation:* (c). (a) closes the gap where it matters, and the notice steers new ingests to
   `--config` in every product line without moving a verdict.
2. **What "base-model slice" means.**
   - (i) The 150% slice, stamped at ingest.
   - (ii) The invariant slice: the same in every complete Configuration that contains the TestCase,
     checked at read time.
   - (iii) (ii), but required to equal the 150% slice as well.

   *Recommendation:* (ii). See Context: (i) credits the fullest product and has no build member, and
   (iii) would withhold every slice that holds a `{{Feature.param}}` placeholder even when all products
   bind it alike.
3. **Which global verdicts are withheld.**
   - (a) `pass` and `waived` only; the failure classes keep counting everywhere.
   - (b) Every verdict.

   *Recommendation:* (a). A failure on an unknown product is a failure of the line (`ADR-SYS-EVXFER-001`
   owner decision 6). A waiver is a claim about one product's risk (owner decision 5), so it is
   withheld with the pass.
4. **Which global sections.**
   - (a) Records only, as the issue says.
   - (b) Records, session-log scenarios and function-level results.

   *Recommendation:* (b). The check is per TestCase, so it costs no more. Leaving `cargo-json`/`junit`
   out would leave MCP's only ingest path unchecked.
5. **When it applies.**
   - (a) Only with `transfer = "report" | "credit"`.
   - (b) Always, in any model with two or more complete Configurations.
   - (c) Its own key, `[results] global_evidence = "unchecked" | "invariant"`, default `unchecked`.

   *Recommendation:* (a). Projects that have not opted in see no verdict move. A separate key can be
   added later if a project wants the check without transfer.
6. **Mode semantics for counted global evidence.**
   - (a) Invariant global evidence counts in `report` and `credit` alike. It is not transferred
     evidence, and the check only withholds.
   - (b) Under `report` it is shown without credit, like a transferred pass.
   - (c) Under `credit` it also needs `provenance.build.commit`, like a transferred pass.

   *Recommendation:* (a). Today it counts; the check removes credit only where the slice varies, so a
   project that turns on `report` to preview transfer does not lose its global unit-test passes.
7. **Divergence.**
   - (a) `W618` also compares a counted global record with a direct record of the same key.
   - (b) Leave `W618` to per-Configuration records.

   *Recommendation:* (a). A global pass with a direct fail on an invariant slice is the same soundness
   signal.
8. **The deprecation signal.**
   - (a) A stderr notice at ingest, plus the MCP `notice`.
   - (b) (a) plus a validation warning whenever the sidecar holds global evidence and the model has
     two or more complete Configurations.
   - (c) (b), becoming an error later.

   *Recommendation:* (a). Only `W620` (rule 6) is a finding, and only when a verdict is actually
   withheld. (b) would warn about variant-free unit tests forever.
9. **Migration.**
   - (a) Document re-ingest with `--config` only.
   - (b) Add `results attach --config` (rule 8), refusing stale records.
   - (c) (b) without the staleness refusal.

   *Recommendation:* (b). Reports are often gone by the time transfer is turned on, and attaching a
   stale result would launder it.
10. **Staged Configurations.**
    - (a) A staged Configuration is left out of the invariance set and takes global evidence only of
      TestCases invariant over the complete ones, with its own slice equal to theirs.
    - (b) It takes global evidence unchecked, as today.
    - (c) It takes none.

    *Recommendation:* (a). It matches `REQ-TRS-BT-031`: a partly bound selection is not a product and
    must not decide invariance, but it can still be shown what holds for all products.
