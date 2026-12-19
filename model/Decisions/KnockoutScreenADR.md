---
type: ADR
id: ADR-SYS-KNOCKOUT-001
name: "Knockout screens for design values: perturb one value in memory and grade the model by which in-process checks notice"
status: proposed
tags:
  - verification
  - research
  - value-references
---

## Context

GH #585 (item 3 of the research survey, GH #552; `REQ-TRS-KNOCKOUT-001`, `PI-KNOCKOUT-001`). A
gene-essentiality screen knocks out one gene at a time and records which phenotypes change; a gene
whose loss changes nothing is not essential under the conditions tested. The model equivalent:
change one design value at a time and record which checks change their outcome. A value whose
change nothing notices is a design value that nothing in the model verifies. `mutate`
(`REQ-TRS-SMMUT-001`) already does this for the *implementation* of a state machine, judging its
scenarios; this ADR does it for the *specification*, judging the checks that read a value.

What exists, and what it can see:

- **Value references** (`REQ-TRS-ATTRREF-001`, `value_refs.rs`). `attributes_of` enumerates the
  addressable attributes of an element: a `features:` entry's `value:` (else `default:`, nested by
  dotted path), an `Attribute`/`AttributeDef` child, a tagged value `Stereotype.key`, and the budget
  fields of `FIELD_ATTRS` (`ram`, `flash`, `period`, `wcet`, `failureRate`, …). Each `Attr` carries
  the file and the path in that file that holds the value. `refs <Elem>.<attr>` lists the uses
  (`{{Elem.attr}}`), the literal copies (`W095`) and the stale copies (`W096`). Rendering a
  reference only changes text; nothing evaluates it.
- **Constraints** (`REQ-TRS-PARAM-001`, `constraints.rs`). `check_all` evaluates `Constraint` usages
  and `requires:`/`assume:` clauses over an environment built by `attribute_env`: a feature with a
  `value:` (not a `default:`) and an `Attribute` element's `value:`. Tagged values, budget fields and
  default-only features are not in it. `constraints sweep` re-evaluates the set with names rebound
  (`--set`); it reports, it does not judge.
- **Budgets** (`REQ-TRS-BUD-007`, `budgets.rs`). The roll-up reads the `FIELD_ATTRS` and gives each
  hardware row a use against its limit and each `budgetChecks:` entry an outcome `pass`/`fail`/`no
  data`.
- **`parameterConstraints:`** (`E221`/`W025`), evaluated per Configuration over feature parameters.
- **Build variables** (`ADR-SYS-BUILD-001`). `build_config::resolve` exports feature parameters and
  `CalculationDef` results with a `buildVar:` to the build. This is the one path by which a model
  value reaches code.
- **Executable scenarios.** A TestCase with a `subject:` machine, action or composite runs in-process
  (`simulate`, `requirement-coverage`, `exec-coverage`). A machine reads **feature parameters**, as
  placeholders substituted under `--config`. It does **not** read design values: a `{{Elem.attr}}`
  in a guard is not substituted, and `extract_scenarios` reads the raw body, so a step that writes
  `{{Elem.attr}}` is not rendered before it runs. Today no executable check can notice a design
  value that is not a feature parameter.

Two real models show the gap. `model_auto` has no value references and one constraint file.
`model_gti` has no `Constraint` usages; its design values are the grid-profile feature parameters
that the protection machines read. A manual screen of the US M3 Configuration, editing a copy of
the model and re-running the protection TestCase, gives:

| Parameter | +10 % | −10 % | Outcome |
|---|---|---|---|
| `reconnectDelayS` | 4 scenarios fail | — | noticed |
| `overVoltagePu` | 3 fail | 3 fail | noticed in both directions |
| `clearingMs` | 8 fail | 1 fails | noticed in both directions |
| `underFreqHz` | 23 fail | 4 fail | noticed in both directions |
| `islandClearS` | none | none | unnoticed |
| `nominalFrequencyHz` | none | none | unnoticed |
| `Mppt::GlobalScan.scanPeriodS` | none, even at 0 or 300 | | unnoticed |

`scanPeriodS` is the screen's intended catch. The MPPT machine hard-codes `after: "600 s"`, which
is the parameter's default, so the India Configuration binds 300 and the model of that product
still scans every 600 s. The MPPT TestCase passes because it also asserts 600. Nothing in the model
can see this today. On the self-model the battery check
`capacityWh >= minCapacityWh` (133.56 Wh against 50 Wh) survives ±10 % and ×0.5 and fails only at
×0. That is a value under a loose, one-sided bound, which is different from a value that nothing
checks.

## Decision

1. **Subjects.** A knockout subject is one scalar slot that can be written as `{{X.y}}`:
   - a **design value**: any `Attr` of `value_refs::attributes_of` whose value is numeric
     (`numeric_value`) or boolean, on an element that is active in the lens (rule 9);
   - a **feature parameter** `<Feature>.<param>`, under a Configuration: its binding, else its fixed
     value, else its default. A derived or `bindTo:` parameter is not a subject. It is recomputed from
     its source, so it propagates a probe to its consumers.

   A string, a list, an attribute with no value, or an expression that is not a plain number is
   `not-screened`, with the reason. The whole-model screen (no argument) takes every subject of a
   non-draft holder. Open question 1 asks whether to narrow that population.

2. **The probe is made in memory, never on disk.** For each probe the holder element's frontmatter
   is cloned with the one scalar replaced (`Attr.file` + `Attr.own_path`; for a feature parameter,
   the Configuration's `parameterBindings` entry or the parameter's default). The text keeps its
   unit word or `unit:`, so dimension and type never change. Every detector reads that perturbed
   copy. The model files, the sidecars and the index are never written, as with `mutate`. The
   constraint detector may implement the probe as `sweep`'s `--set` override when the attribute is
   in `attribute_env`; the result is identical and avoids a clone.

3. **Probes: a fixed, deterministic ladder in three rings.** For a numeric value `v` written with
   `d` decimal places:
   - **near:** `v × 1.1` and `v × 0.9`, rounded to `d + 1` places. A value typed
     `ScalarValues::Integer` (or written without decimals and so typed) rounds to an integer; when the
     rounding gives back `v`, the probe is `v ± 1`. When `v = 0` the near ring is `± 1` unit of the
     last written digit, the literal shift `mutate` uses.
   - **far:** `v × 2` and `v × 0.5`. When the attribute declares a `range:` (feature parameters, and
     `range:` on a feature entry), add both bounds (boundary-value analysis).
   - **knockout:** `0`, and `−v` when the attribute's dimension permits a sign (not an affine
     temperature, not a declared non-negative range).

   A boolean has one probe, its negation, in the near ring. A probe that falls outside a declared
   `range:` is moved to the bound, or skipped when the bound equals `v`. A probe that duplicates an
   earlier one is dropped. Probes are computed in decimal on the written text, so `1.2 × 1.1` is
   `1.32` and not a binary float. For an affine unit (°C, °F) the ring factors apply to the absolute
   (kelvin) magnitude. Order, rounding and the list are fixed, so the same model gives the same
   probes on every run and machine. There is no random seed.

4. **Detectors.** A detector is something that *judges*: it has an outcome that a probe can flip. It
   is first evaluated on the unperturbed lens.
   - **D1 constraints.** Every result of `constraints::check_all`. It notices a probe when its status
     moves between `pass` and `fail`/`error`, in either direction. A check that is `unresolved` on the
     unperturbed model cannot notice anything and is listed as such.
   - **D2 budgets.** Each roll-up row's over-limit state and each `budgetChecks:` outcome
     (`pass`/`fail`; a move to or from `no data` is not a flip, because no data means nothing was
     judged).
   - **D3 parameter constraints.** Each `parameterConstraints:` entry evaluated for the lens's
     Configuration (feature parameters only).
   - **D4 executable scenarios.** Every scenario of a TestCase active in the lens whose subject's
     lowered machine, action or composite reads the subject. Today that means a feature-parameter
     placeholder in a guard, assignment, initial value or duration. A probe is noticed when a scenario
     that passed on the unperturbed lens fails or errors. Scenarios that fail on the unperturbed lens
     are excluded and listed; the screen is not aborted, unlike `mutate`, because a whole-model
     screen must not stop on one red test. Plants are allowed: each probe is one fresh run. Only
     scenarios that read the subject are re-run.
   - **D5 validation findings (opt-in, `--findings`).** Through the incremental `Revalidator` with
     the holder's file text overlaid, the finding set of the perturbed lens is compared with the
     unperturbed one. Codes that react to *any* edit of content are excluded, because they would
     report every value as noticed: suspect and stale-content codes (`W090`, `W091`, `W096`,
     `W520`/`E520`, `W324`), the copy check `W095` and render-time `E331`. The excluded list is a
     constant in the knockout module and is printed with `--findings`.

   A detector may notice a probe that it does not read directly: a derived parameter, a composed
   calculation or a sibling budget can carry the probe to it. The report names the detector, not
   the path the probe took.

   **Indicators** are recorded but never count as noticing:
   - **I1 mentions.** Each element whose body or Gherkin block renders the subject as `{{X.y}}`:
     a TestCase, a Requirement, other prose.
   - **I2 export.** The probe changes the Configuration's resolved build-variable set
     (`build_config::resolve`), so the value reaches code. Code tests may check it, but nothing
     in-process can judge them.
   - **I3 unwired literal copies.** A numeric literal equal to the subject's value, inside a
     machine's expressions, in a scenario step, or in a constraint expression of an element the
     holder links to (same matching as `W095`: `value_refs::same`, `is_noise`). This is what found
     `scanPeriodS`: the machine states the number instead of reading the parameter.

5. **Grades.** Each subject in a lens gets exactly one grade. From best to worst:

   | Grade | Meaning |
   |---|---|
   | `killed` | a decisive detector (D1–D5) noticed a near-ring probe |
   | `loose` | a decisive detector noticed only far- or knockout-ring probes: the value is checked, with slack |
   | `exported` | no detector noticed any probe, but the value reaches the build (I2) |
   | `mentioned-only` | no detector noticed and nothing exports it, but a Requirement or TestCase mentions it (I1) |
   | `unnoticed` | none of the above |
   | `not-screened` | not a numeric or boolean value, or inactive in the lens, with the reason |

   Every graded subject lists the detectors that noticed it, grouped by kind (`constraint`, `budget`,
   `parameterConstraint`, `scenario`, `finding`), and for each the first probe that flipped it in
   each direction. That gives the bracket `[last survived, first killed]` above and below the value.
   `--slack` refines each bracket by bisection, to the written precision and at most 20 runs per
   direction. The report then gives the value at which a check first flips, which is the margin
   that `REQ-TRS-BUD-007` reports for budgets. Indicators are listed under every grade. The **knockout
   score** of a lens is (`killed` + `loose`) / (graded subjects − `not-screened`).

6. **CLI.** A new read-only command, separate from `mutate`:

       syscribe -m <root> knockout [<Elem>.<attr> | <Feature>.<param>]...
           [--under <package>] [--config <C> | --all-configs]
           [--detectors constraints,budgets,params,scenarios] [--findings]
           [--rings near|far|all] [--slack] [--min-score <pct>] [--record] [--json]

   Each argument resolves like `refs <Elem>.<attr>` (`value_refs::resolve_element`; an ambiguous
   name is a usage error that lists the candidates). Without an argument the whole lens is screened
   (`--under` restricts the holders to a package subtree). The text report has one row per subject:
   grade, detectors, bracket and indicators. Survivors (`unnoticed`, `mentioned-only`) come first,
   with their copies. `--json` gives `{lens, subjects:[{subject, holder, file, value, unit, grade,
   probes:[{ring, value, noticedBy:[…]}], detectors, indicators, bracket}], baselineFailing,
   score}`. Exit status: 0 done; 1 usage error; 2 when the score is below `--min-score`, the same
   convention as `mutate`. `--record` keeps the result in `<model>/.syscribe/knockout.json` (rule 8).
   It is the only write, and it never touches model files.

   `refs <Elem>.<attr>` gains a *Knockout* line with the recorded grade when a fresh record exists.
   MCP gets a read-only `knockout` tool with the same arguments except `--record`. It returns the
   JSON and is bounded by a subject cap and a timeout, because the whole-model screen with scenarios
   is the expensive case. The discoverability checklist applies (help, search, tasks, explain, agent
   guide, docs).

7. **Warning code (opt-in, `--deny`-gateable).** A new warning, code assigned with the requirement
   (`W333` is free, next to the value-reference codes), raised by `validate` when
   `[references] knockout = true`, on a subject that is `unnoticed` or `mentioned-only`, whose holder
   is not draft, and that is a *claimed design value*. Open question 2 settles that population;
   the recommendation is a value cited by `{{X.y}}` from a non-draft Requirement or TestCase, or a
   feature parameter bound by a non-draft Configuration. The finding names the subject, the
   Configuration, the mentions and any unwired copy (I3), so the fix is visible: wire the copy to
   the value, or add a check. `loose` and `exported` never raise it. Open question 3 asks whether
   `exported` should.

8. **Record and freshness.** As for `mutation.json`, a record replaces the earlier one with the same
   subject, lens and hash, and the newest 100 per subject are kept. The hash is BLAKE3 over the
   `suspect::projection_hash` of the holder, of every detector element that noticed it, and of the
   machines and TestCases of D4. An entry whose hash no longer matches is stale. A record that
   cannot be read is never overwritten (`--record` exits 1), as with `mutation.json`. How
   `validate` obtains the D4 verdicts is Open question 4.

9. **Product lines.**
   - `--config C` screens on `project(model, C)` with placeholders substituted. A holder that is
     gated out is `not-screened: inactive in C`. A feature parameter's probe replaces C's binding, and
     the parameter's `range:` bounds the ladder.
   - Without `--config`, the base (150 %) model is screened. Design values are screened. Feature
     parameters are screened at their defaults with D1–D3 only, because a machine on the base model
     sees the placeholder text and cannot run; D4 for a feature parameter needs a Configuration.
   - `--all-configs` screens each Configuration and prints a subject × Configuration grade matrix.
     The overall grade of a subject is its **worst** grade over the Configurations that contain it: a
     value that one product leaves unchecked is unchecked in that product. A staged Configuration
     with open features (`REQ-TRS-BT-031`) is skipped and listed. Its open parameters are not
     subjects.
   - Hierarchical Configurations (`subConfigurations:`) are screened at the tier that binds the
     parameter. A probe never crosses into a peer repo.

10. **What is out of scope.** No external process runs: cargo or JUnit tests, Robot, Cucumber, rigs
    and plugins are not detectors. Running them would need a build with the probed value injected,
    one build and run per probe, a test environment and non-deterministic timing. It would also
    make a read-only model query into a CI job that syscribe would have to orchestrate. The `exported`
    grade (I2) marks the values for which such a campaign would mean something. A later issue may
    add `knockout plan` to emit perturbed build-variable sets for a CI to run, with the results
    ingested as records keyed by probe. This ADR does not decide that. Pairs of probes (double
    knockouts, which find values that are only checked together) are not screened. The cost is
    quadratic, and single knockouts answer the issue's question.

## Consequences

- A new, deterministic in-process measure of how well the specification checks its own numbers,
  complementing `mutate`'s measure of how well scenarios check a machine. On `model_gti` it would
  report `scanPeriodS`, `islandClearS` and `nominalFrequencyHz` as unnoticed in the US M3 product,
  and point at the MPPT machine's literal `600 s` as an unwired copy.
- Nothing changes without the command or the opt-in key: no new required field, no coverage
  verdict moves. `requirement-coverage` is unchanged; Open question 6 asks whether it should show
  the grades.
- Cost scales as subjects × probes × the detectors that read each subject. D1–D3 and I1–I3 are
  cheap (`check_all` is a pass over the model; the budget roll-up is linear). D4 dominates, and it
  re-runs only the scenarios whose machine reads the subject. D5 goes through the incremental
  `Revalidator`. The whole-model screen with D4 belongs in CI, not in `validate` (Open question 4).
- Design values that are not feature parameters stay invisible to D4 until machines and scenario
  steps can read them. That is a separate, enabling change: render `{{Elem.attr}}` in executable
  scenario steps and substitute it in machine expressions before lowering. It is listed as a
  follow-up (Open question 5), not part of this decision.
- Follow-ups, requirement first: refine `REQ-TRS-KNOCKOUT-001` and break it down under this ADR
  (subjects and probes, detectors D1–D3, D4, D5, grades and report, `--all-configs`, record, the
  warning, MCP), each with its codes in both validation catalogues and the discoverability
  checklist.

## Alternatives considered

- **Extend `mutate` (`mutate <Elem>.<attr>`).** `mutate` seeds faults into one machine and judges
  that machine's scenarios. Knockout perturbs a value and judges every check in the model. The two
  have different subjects, grades, records and lenses, and one command for both would make each
  harder to explain. Rejected. The scenario runner, the `.syscribe/*.json` record conventions and
  the `--min-score` gate are shared instead.
- **Edit the files on disk and run `validate`.** Slow, races with other writers and agents, can
  leave a perturbed model behind on a crash, and makes every content-hash code fire. Rejected for
  the in-memory probe (rule 2).
- **Random perturbation (fuzzing).** Gives a different answer on each run, which a `--deny` gate and
  a record cannot use. Rejected for the fixed ladder (rule 3).
- **Any change in the finding set counts.** `W090`/`W091`/`W096`/baseline drift fire on every edit,
  so every value would be `killed`. Rejected. D5 is opt-in with an explicit exclusion list.
- **A mention counts as verification.** Rendering a value in a scenario's text changes words, not
  an outcome. A non-executable TestCase that cites a value has not checked it. Rejected: a mention
  is the indicator `mentioned-only`, ranked below every decisive grade.
- **Out-of-range and type probes.** A probe outside a declared `range:` or with another unit is
  noticed by the range or dimension check. That shows the declaration is enforced, not that the
  design value is checked. Rejected: probes stay inside type, unit and range.
- **Symbolic sensitivity (solve each constraint for the critical value).** Exact for D1 linear
  expressions, but it cannot see scenarios, budgets or composed calculations. Bisection (`--slack`)
  gives the same number for monotone detectors and works for all of them. Rejected as the primary
  mechanism; an implementation may use it as a shortcut for D1.
- **A single factor (±10 % only).** It cannot tell a loose bound from no check. The battery capacity
  example survives ±10 % and ×0.5. Rejected for three rings and the `loose` grade.
- **Run external tests as detectors.** See rule 10. Rejected for this ADR, to be reconsidered as a
  `knockout plan` campaign.

## Open questions

1. **Screen population (the no-argument run).**
   (a) every numeric or boolean subject of a non-draft holder;
   (b) only subjects some element cites as `{{X.y}}`, plus feature parameters;
   (c) (a) for the report, (b) for the warning and the score.
   *Recommendation: (c).* The report should show everything, including port widths and limits
   inside a `ConstraintDef`, but a score and a gate over every number in the model would be mostly
   noise.
2. **Which unnoticed values raise the warning.**
   (a) any `unnoticed`/`mentioned-only` subject of a non-draft holder;
   (b) only claimed design values: cited from a non-draft Requirement or TestCase, or a feature
   parameter bound by a non-draft Configuration;
   (c) only subjects that some element marks with a new `designValue: true`.
   *Recommendation: (b).* No new field, and it targets exactly the values the model says matter.
3. **Does `exported` satisfy the warning?**
   (a) yes, code tests may check it;
   (b) no, it raises the warning with the export named;
   (c) it raises a separate, weaker informational finding.
   *Recommendation: (a)* for now. syscribe cannot judge code tests, and (b) would fire on every
   build parameter of a product line. Revisit if `knockout plan` lands.
4. **How `validate` gets the verdicts behind the warning.**
   (a) compute everything in `validate` when opted in;
   (b) read only a fresh `.syscribe/knockout.json` and stay silent without one;
   (c) a hybrid: compute D1–D3 and the indicators in `validate` (cheap), and take D4/D5 kills from a
   fresh record. A subject whose only possible killers are scenarios and that has no fresh record
   is graded on D1–D3 alone.
   *Recommendation: (c).* It keeps `validate` fast and does not hide a whole-model scenario run
   inside it. A CI gate runs `knockout --record` and then `validate --deny W333`.
5. **Executable consumption of design values.**
   (a) out of scope: D4 covers feature parameters only, and design values get D1–D3 and D5;
   (b) in scope: render `{{Elem.attr}}` in scenario steps and substitute it in machine expressions
   before lowering, so that D4 applies to design values too.
   *Recommendation: (a)* for this ADR, with (b) as its own requirement next. It changes what
   machines mean and deserves its own review, and the screen is already useful without it.
6. **Coverage interaction.**
   (a) none: knockout is a separate report;
   (b) `requirement-coverage` and `trace` show the knockout grade of each value that a requirement
   cites, without changing the verdict;
   (c) a requirement whose cited values are all `unnoticed` cannot be `executable`.
   *Recommendation: (b).* Visible, and no coverage number moves on a new heuristic.
7. **Is `loose` verified?**
   (a) yes, any decisive kill counts;
   (b) no, only a near-ring kill counts, and `loose` raises the warning too;
   (c) yes by default, with `[references] knockout_ring = "near"` to require tight checks.
   *Recommendation: (c).* A one-sided limit with slack is a real check, and a project that wants
   tight bounds can ask for them.
8. **Ring factors.** 10 % / ×2 / 0 and sign, fixed, or configurable per project (for example
   `[references] knockout_near = 0.05`)?
   *Recommendation:* fixed in the first version. Comparable records matter more than tuning;
   revisit with data.
9. **Enumerations.** Screen enum-typed subjects (feature parameters with `enumValues`, attributes
   typed by an `EnumerationDef`) by probing every other literal in the near ring, or leave them
   `not-screened`?
   *Recommendation:* screen them. A profile `region` value that no scenario distinguishes is
   exactly the kind of unchecked value this screen is for, and the probe set is finite and
   deterministic.
