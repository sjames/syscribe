# sample — t-wise sampling: interaction coverage and the Configurations that close it

## SYNOPSIS
    syscribe -m <root> sample [--t 1|2|3] [--seed N] [--base <CONF>] [--max-configs N]
                              [--write <dir>] [--id-prefix CONF-<AREA>] [--no-slices] [--json]

## DESCRIPTION
A fault that appears only when two features are combined is found only if some product
combines them. `sample` measures how many valid combinations of `t` feature decisions
(t-tuples: pairs for `--t 2`, the default) the authored Configurations contain, and proposes
valid products that, together with them, contain every one: a t-wise covering sample, the
pairwise or combinatorial interaction testing FeatureIDE's YASA, IncLing and ICPL samplers do
(ADR-SYS-SAMPLE-001).

The **interaction universe** is the concrete features that vary between valid products: not
abstract, not `retired`, neither core (in every product) nor dead (in none); deprecated
features stay in it. A t-tuple gives `t` of them a value each, selected or not; it is
**valid** when some valid product contains it (the SAT engine decides, as for
`feature-check --deep`). Only valid tuples are to be covered.

**Authored Configurations count.** Every Configuration that is complete (not staged with open
features), not `retired` and a valid product, drafts included, covers the tuples its
effective selection contains (features it does not name are not selected). The report lists
the ones that do not count and why.

**Proposals.** One product at a time: the first uncovered tuple, then every uncovered tuple the
solver accepts alongside it, then the remaining features completed toward the values the
uncovered tuples still need. Tuples are ordered by feature qualified name and shuffled by a
fixed PRNG seeded by `--seed` (default 0): the same model, `t` and seed give byte-identical
output on every platform. Each proposal is checked as `validate` checks a Configuration
(E216–E220, E244, E221/W025, E75x) on the model as it would be with the proposals written;
one that would not validate is listed as dropped, its tuples as uncovered.

**Parameters** are not factors of the sample. A proposal binds only a required parameter of
a selected feature that has no `default:`/`fallback:`/value, to the lower bound of its
`range:` (narrowed by the base) or its first `enumValues:` literal; one that breaks a
`parameterConstraints:` entry is retried with the upper bound (last literal), then dropped,
naming the constraint.

**--base <CONF>** samples only what an `approved` or `released` Configuration leaves open: its
residual at its stage (`residual --config`), or what it does not name when unstaged. Its
decisions and the selections of its `subConfigurations:` are fixed facts; each proposal is a
child `derivedFrom: <CONF>` that names only open features (so never E754) and copies the
base's `subConfigurations:`; the complete Configurations derived from it count as covering.
A model with cross-tier constraints (a `requires:`/`excludes:` naming a lower-tier feature)
needs `--base`: without it the command names those constraints and exits 1.

**newSlices.** For each proposal, the number of TestCases in its projection whose verification
slice (ADR-SYS-EVXFER-001 rule 1) differs from their slice in every authored complete
Configuration: the tests the proposal actually needs to run. A proposal with 0 covers
interactions that no test observes, and the report says so. `--no-slices` skips it (on a
large test set it is the slowest part). Nothing is ingested or stored.

**Limits.** `t` is 1, 2 or 3. A run whose candidate tuples, C(n, t) · 2^t for n features in
the universe, exceed 10 000 000 is refused, naming n, the count and a smaller `--t` or a
`--base` that narrows the universe; so is a feature model of more than 5000 features.
`--max-configs` (default 1000) stops the generation and lists the tuples left uncovered.

**Writing.** Without `--write` nothing is written. With `--write <dir>` (relative to the model
root, or an absolute path inside it; anything else is refused) each proposal becomes a
Configuration with `status: draft`, an id as `next-id <id-prefix>` gives it (default
`CONF-SAMPLE`), the catalogue's `featureModel:`, a `features:` map naming its decisions (the
effective selection closes the rest), `tags: [sampled]` and a body recording the command,
`t`, the seed, the binary version and the tuples it covers. The write goes through the
guarded-write engine: any new error refuses it and nothing is written. Re-running then
proposes nothing — the written proposals count as authored. With `[results] transfer` on, a
notice says that global evidence is now judged over more products (ADR-SYS-EVXFER-002).
Promote a proposal (`set <CONF> status=approved`) or delete it once reviewed.

**Gate.** `.syscribe.toml` `[variability] interaction_coverage = <t>` makes `validate` warn
W255 once when the non-draft complete Configurations leave valid t-tuples uncovered (written
proposals count once promoted out of `draft`); gate with `--deny W255`.

Exit 0; 1 on a usage error, a refusal, or a proposal that was dropped or could not be written
with `--write`.

## OPTIONS
    --t <1|2|3>              the interaction strength (default 2)
    --seed <N>               the PRNG seed of the tuple order (default 0)
    --base <CONF>            sample what an approved/released Configuration leaves open
    --max-configs <N>        stop after N proposals (default 1000)
    --write <dir>            write the proposals as draft Configurations under <dir>
    --id-prefix <CONF-AREA>  the id prefix of written proposals (default CONF-SAMPLE)
    --no-slices              do not compute newSlices
    --json                   {t, base, universe[], candidateTuples, validTuples, coveredTuples,
                             authored[{id, counted, reason}], uncoveredTuples[[{feature,
                             selected}]], seed, proposals[{id, file, features{},
                             selection[], parameterBindings{}, newTuples, covers[],
                             newSlices?}], dropped[{selection, reason, constraints,
                             tuples}], coveredAfter, stoppedByMaxConfigs, remainingTuples[]}

## EXAMPLES
    syscribe -m examples/ple-fixture/model sample
    syscribe -m examples/ple-fixture/model sample --t 3 --json
    syscribe -m model_gti/ sample --write Configurations/Sampled
    syscribe -m examples/staged-configuration/model sample --base CONF-UAV-DEPLOY-001

## SEE ALSO
    feature-check, configure, residual, matrix, validate
