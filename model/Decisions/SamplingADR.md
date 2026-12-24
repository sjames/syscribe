---
type: ADR
id: ADR-SYS-SAMPLE-001
name: "t-wise sampling proposes Configurations that, with the authored ones, cover every valid interaction of t features, deterministically and with the existing SAT engine"
status: accepted
tags:
  - variability
  - feature-model
  - verification
amendments:
  - date: 2026-12-24
    by: sjames
    reason: Parameter repair also tries the constraints' literals and authored Configuration values before dropping a proposal (addendum 2026-12-24)
    kind: clarification
---

## Context

GH #620 item 1, from the PLE standards review of 2026-12-22. `validate --all-configs`, `matrix` and
the evidence machinery (`ADR-SYS-EVXFER-001`/`-002`) cover the Configurations someone wrote. A
fault that appears only when two features are combined is found only if some authored Configuration
happens to combine them. Product-line testing tools address this by generating a small set of valid
products that together contain every valid combination of `t` features (a t-wise covering array).

### What exists today

- The SAT engine (`batsat`, `ADR-FM-002`; `crates/syscribe-model/src/solver.rs`) with assumptions,
  projected model enumeration (`next_model_projected`) and failed-assumption cores; the clause
  encoding of the feature tree and cross-tree constraints (`feature_model.rs`, `build_encoding`),
  used by `feature-check --deep`, `--count` and `--enumerate`, with a size guard of 5000 features
  (`MAX_DEEP_FEATURES`). Core, dead and false-optional features are already computed.
- `--enumerate` lists every valid product; it is feasible only for small models (`model_gti/` has
  816 products, capped at 100 000).
- Staged chains (`ADR-SYS-BT-001`): `residual` and `configure --stage` compute what a staged
  Configuration leaves open; cross-tier consolidation (`ADR-SYS-HPLE-002`) treats the selections of
  `subConfigurations:` as fixed facts in `feature-check --deep`.
- Evidence transfer (`ADR-SYS-EVXFER-001`): a result counts for another Configuration when the
  TestCase's verification slice hashes identically there; `ADR-SYS-EVXFER-002` limits global
  evidence to slices invariant over every *complete* Configuration.

**Survey.** Pairwise (t = 2) coverage of the authored Configurations, over the concrete features that
vary between valid products (neither core nor dead), counted with a scratch script from
`feature-check --enumerate --json` and `matrix --features --json` on c92b0fe7. The greedy counts
are a Chvátal-style greedy over the full enumeration, an estimate of what a sampler gives:

| Model | Valid products | Varying features | Valid pairs | Authored | Pairs covered by them | Greedy sample alone | Products to add to the authored ones |
|---|---|---|---|---|---|---|---|
| `model/` | 24 | 9 | 132 | 3 | 96 (73 %) | 10 | 7 |
| `model_gti/` | 816 | 13 | 299 | 4 | 238 (80 %) | 10 | 5 |
| `examples/ple-fixture` | 34 | 7 | 79 | 4 | 45 (57 %) | 7 | 5 |

So every model in the repository leaves 20–43 % of its valid feature pairs untested by any product,
and 5–7 added products close the gap.

### Standards and tools

The owner's requirement: variability work is checked against ISO/IEC 26580/26550/26558,
pure::variants, Gears, FeatureIDE and Kconfig, and divergences are justified.

| Source | Sampling | Syscribe position |
|---|---|---|
| Kuhn, Wallace, Gallo, *Software fault interactions and implications for software testing*, IEEE TSE 30(6), 2004 | Empirically, most interaction faults involve few factors; this is the basis of t-wise testing | Adopted: `t` is small (1–3) |
| Chvátal, *A greedy heuristic for the set-covering problem*, Math. of Operations Research 4(3), 1979; Johansen, Haugen, Fleurey, *Properties of realistic feature models make combinatorial testing of product lines feasible*, MODELS 2011 (SPLCAT) | Greedy set cover over valid t-tuples, validity checked with a SAT solver | Adopted: the baseline algorithm |
| Johansen, Haugen, Fleurey, *An algorithm for generating t-wise covering arrays from large feature models*, SPLC 2012 (ICPL) | Chvátal with pruning of invalid tuples and core/dead features, parallel | Adopted: core/dead features excluded, invalid tuples found by SAT before covering |
| Garvin, Cohen, Dwyer, *Evaluating improvements to a meta-heuristic search for constrained interaction testing*, Empirical SE 16(1), 2011 (CASA) | Simulated annealing, smaller samples, randomised | Not adopted: non-deterministic by default and slower; size is not the main goal here |
| Al-Hajjaji, Krieter, Thüm, Lochau, Saake, *IncLing: efficient product-line testing using incremental pairwise sampling*, GPCE 2016 | Products generated one at a time, each covering as many uncovered pairs as possible | Adopted: one product at a time, so an existing (authored) set can be extended |
| Krieter, Thüm, Schulze, Ochoa, Saake, Leich, *YASA: yet another sampling algorithm*, VaMoS 2020 | Deterministic, iterative, start from an initial sample, scales to large models | Adopted: deterministic; the authored Configurations are the initial sample |
| FeatureIDE | Offers ICPL, Chvátal, IncLing, YASA and CASA as sampling algorithms; samples are written as configuration files | Adopted: proposals are written as ordinary Configurations |
| Medeiros, Kästner, Ribeiro, Gheyi, Apel, *A comparison of 10 sampling algorithms for configurable systems*, ICSE 2016 | t-wise samples find most interaction bugs at moderate size | Supports `t = 2` as the default |
| Kconfig / Kbuild | `randconfig` (random valid-intended configuration, reproducible with `KCONFIG_SEED`), `allyesconfig`, `allnoconfig`; no t-wise sampling | Adopted: the seed for reproducibility. Divergence: coverage, not randomness, is the goal |
| pure::variants, BigLever Gears | No t-wise sampling found in their public documentation (to be confirmed with the vendors); variants are authored | Divergence: a sampler is added |
| ISO/IEC 26550:2015 | Domain testing and application testing processes; the reuse of domain test assets across products | Adopted: sampling plans which member products to test at domain level |
| ISO/IEC 26580:2021, ISO/IEC 26558:2017 | No sampling strategy prescribed in the clauses reviewed for GH #620 (not re-checked for this ADR) | No conflict |

## Decision

1. **A new command, `sample`.**
   `syscribe -m <root> sample [--t 1|2|3] [--seed N] [--base <CONF>] [--max-configs N] [--write <dir>] [--id-prefix CONF-<AREA>] [--json]`.
   It reads the model, writes nothing unless `--write` is given, and exits 0 (1 on a usage error or a
   refused write). `feature-check` stays a check: its exit codes mean findings (question 1).

2. **The interaction universe.** The concrete features (not abstract) that vary between valid
   products: core and dead features are excluded (computed with the solver as `--deep` does), and
   so are `retired` features (`ADR-SYS-FEATLIFE-001`). A t-tuple is an assignment of `true`/`false`
   to `t` features of the universe; it is **valid** when some valid product contains it (one SAT
   call with assumptions). Only valid tuples are to be covered.

3. **Authored Configurations count.** Before generating, the sampler computes the tuples already
   covered by the effective selections of the authored Configurations that are complete (not staged
   with open features) and not `retired`. It generates only for what is left, and reports the
   coverage of the authored set (`covered/valid` per `t`) whether or not it generates anything.

4. **Algorithm and determinism.** One product at a time (IncLing/YASA style): start from the first
   uncovered tuple in a canonical order, add uncovered tuples that the solver accepts as compatible
   (assumptions), then complete the product with the solver, preferring the polarity of the tuples
   still uncovered. Tuples are ordered by feature qualified name, shuffled by a PRNG seeded by
   `--seed` (default 0). The same model, `t` and seed give byte-identical output on every platform.

5. **Parameters.** A sampled Configuration binds no parameter it does not have to: a required
   parameter without a `default:`/`fallback:` is bound to the lower bound of its `range:`, or the
   first `enumValues:` literal, and a candidate that breaks a `parameterConstraints:` entry is
   repaired by trying the other bound, then dropped and reported. Parameter values are not factors
   of the covering array (question 4).

6. **Staged chains and cross-tier consolidation: `--base`.** With `--base <CONF>`, the universe is
   the features `<CONF>` leaves open (its residual at its stage, or its free choices when unstaged),
   every decision of `<CONF>` is a fixed fact, and each proposal is a child `derivedFrom: <CONF>`
   that decides only open features, so it never overrides a staged decision (`E754`). The base
   must be `approved` or `released`, as `derivedFrom:` requires (`E215`); another base is refused. The base's
   `subConfigurations:` are copied to each proposal (they are not inherited) and their selections are
   fixed facts, as in `feature-check --deep`. A model whose features have cross-tier constraints
   (`requires:`/`excludes:` naming a lower-tier feature) needs `--base`; without it the command
   names the constraints and stops.

7. **Output.** Without `--write`, a list (text or `--json`): per proposal the feature selection, the
   number of tuples it newly covers, and the totals. With `--write <dir>` (inside the model), each
   proposal becomes a `Configuration` with `status: draft`, an id from `next-id <id-prefix>` (default
   `CONF-SAMPLE`), `featureModel:` of the model's catalogue root, a `features:` map naming only its
   choices (the effective selection closes the rest), `tags: [sampled]`, and a body recording the
   command, `t`, seed, binary version and the tuples it covers. Writes go through the guarded-write
   engine; a proposal that would not validate is not written. Re-running on a model that already
   contains the written proposals proposes nothing new: they now count as authored (decision 3).

8. **Size limits.** `t` is 1, 2 or 3. The command refuses when the number of valid-tuple candidates
   (C(n, t) · 2^t for n features in the universe) exceeds 10^7, naming n and a smaller `t` or a
   `--base` that narrows the universe; `--max-configs` (default 1000) stops generation and reports
   the tuples left uncovered. The 5000-feature guard of `--deep` applies.

9. **Evidence.** For each proposal, `sample --json` reports `newSlices`: the TestCases in its
   projection whose verification slice (`ADR-SYS-EVXFER-001` rule 1) differs from their slice in
   every authored complete Configuration, that is, the tests a proposal actually needs to run. A
   proposal with `newSlices: 0` covers new interactions that no test observes; the report says so.
   The proposals are computed in memory; nothing is ingested or attached.

10. **Additive.** A new command and new draft Configurations only when asked. No validation code is
    added in this ADR; a coverage gate is question 7.

## Consequences

- A product line can see what fraction of valid feature interactions its authored products cover,
  and close the gap with a handful of generated products (5–7 for the repository's models).
- **Written proposals are ordinary Configurations.** They join `matrix`, `validate --all-configs`,
  `W011`/`W012` and, once complete, the invariance set of `ADR-SYS-EVXFER-002`: with
  `[results] transfer` on, more complete products make a global pass invariant less often. That is
  sound (the real product line already contains those products) but it can withhold global passes
  that counted before; the command prints a notice when `--write` adds complete Configurations to a
  model with `[results] transfer` on.
- `newSlices` reuses the slice machinery; for large test sets it is the dominant cost and can be
  skipped with `--no-slices`.
- The worked example is `examples/ple-fixture`; no sampled Configuration is added to `model/` or
  `model_gti/`.
- No code is written under this ADR until it is accepted. Requirements `REQ-TRS-SAMPLE-000..006`
  are drafts.

### Relation to the other GH #620 decisions

- **`ADR-SYS-FEATLIFE-001` (feature lifecycle)** fixes the universe: retired features are outside
  it, and the analysis treats them as deselected. Question 3 decides whether deprecated features
  are inside it. Implementing the lifecycle first avoids sampling products that select a retired
  feature.
- **`ADR-SYS-GEN-003` (runtime guards)**: with `--base` on a staged Configuration, the sample is a
  set of runtime states of that product that cover the t-wise interactions of its open features;
  the guards reject the states outside the valid space, the sample tests the states inside it.

## Alternatives considered

- **`feature-check --sample t=2`** (the wording of GH #620). `feature-check` is a gate whose exit
  status means findings, with `--deny` and `--max-warnings`; generation does not fit it, and
  `--write` would make a check command write. Kept as question 1(a).
- **Random sampling only (`randconfig`).** Cheap and reproducible with a seed, but no coverage
  guarantee and no use of the authored set. Rejected as the default.
- **Enumerate every product.** Exact, but exponential: feasible for the repository's models and not
  for an industrial catalogue. `--enumerate` remains for the small case.
- **An external sampler through a plugin** (export DIMACS/FeatureIDE XML, read back configuration
  files). Keeps the core small but loses staged chains, cross-tier facts, authored coverage and
  slices, which are the parts specific to Syscribe. Rejected for the core; an export for external
  tools can be added later.
- **CASA-style meta-heuristic for minimum size.** Smaller samples, at the cost of determinism and
  time. Rejected: reviewability of a deterministic output matters more than a few products.

## Owner decisions (2026-12-23)

The owner chose the recommended option (marked in the list below) on every question on 2026-12-23.


1. **Command.**
   - (a) `feature-check --sample t=2`, as GH #620 words it.
   - **(b) Recommended:** a new `sample` command; `feature-check` stays a check.
   - (c) `configure --sample`.
2. **Output and recording.**
   - **(a) Recommended:** a list by default; `--write <dir>` writes draft Configurations tagged
     `sampled` with the generation recorded in the body, no new field.
   - (b) A list only; the author copies what they want.
   - (c) As (a), plus an optional `sampledBy: {t, seed, version}` field on the Configuration so
     readers can filter sampled products.
3. **Universe.**
   - **(a) Recommended:** every concrete, varying, non-retired feature, deprecated ones included
     (a deprecated feature is still in released products and still needs its interactions tested).
   - (b) As (a), without deprecated features.
   - (c) Only features something consumes (`appliesWhen:`, a placeholder, `buildExports:`,
     `consumedBy:`): a feature that changes nothing in the model cannot interact in it. Offered as a
     `--relevant` flag under (a).
4. **Parameters.**
   - **(a) Recommended:** features only; parameters bound as decision 5.
   - (b) Opt-in `--params boundary`: each ranged parameter contributes its bounds and each
     enumerated parameter its literals as factor values of the covering array, constrained by
     `parameterConstraints:`.
   - (c) (b) by default.
5. **Which authored Configurations count as covering.**
   - **(a) Recommended:** every complete, non-retired Configuration, drafts included.
   - (b) Only `approved` and `released` ones.
   - (c) None unless `--credit-authored`.
6. **Cross-tier consolidation.**
   - **(a) Recommended:** `--base` required when cross-tier constraints exist; lower-tier selections
     are fixed facts.
   - (b) Treat the distinct `subConfigurations:` sets used by authored Configurations as one more
     factor, so each lower-tier product is combined with the upper features.
7. **A coverage gate in `validate`.**
   - (a) None: `sample` reports coverage on demand.
   - **(b) Recommended:** opt-in `[variability] interaction_coverage = <t>`: `validate` warns
     (a new `W` code, gateable with `--deny`) once per model when the non-draft complete
     Configurations leave valid t-tuples uncovered, naming the count and `sample` to close it.
   - (c) Always on for models with a feature model.
8. **Evidence report (decision 9).**
   - **(a) Recommended:** `newSlices` per proposal, skippable with `--no-slices`.
   - (b) Also prefer, among equally covering candidates, the one with the fewest new slices
     (evidence-aware sampling).
   - (c) No evidence report.

## Addendum (2026-12-24)

Parameter repair (decision 5) is wider than written. When a proposal breaks a parameter constraint, the sampler tries the other bound of the parameter, then each number in the constraints that read the parameter, then the values authored Configurations bind it to: only values in the parameter's range, at most 8 rounds. Only then is the proposal dropped. Without it no product of `model_gti` could be proposed: its constraints `PC-GTI-NOMVOLT-US`/`-IN` require `nominalLineVoltageV` to be exactly 208 or 415. REQ-TRS-SAMPLE-004 states the order.
