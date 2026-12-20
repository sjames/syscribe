---
type: Requirement
id: REQ-TRS-PHOLD-004
name: "Executable scenario steps read feature-parameter placeholders under --config"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
tags:
  - variability
  - execution
---

A feature-parameter placeholder `{{Features::F.p}}` (`REQ-TRS-PHOLD-001`) in an executable scenario step shall be replaced, in a projection, by the value the parameter takes in that product, as the same placeholder in an executable state machine is, so that a step can state an expected value once in the feature model (GH #609, found in GH #591; owner decision 2026-12-20).

1. {#where} **Where.** Step lines (`Given`, `When`, `Then`, `And`, `But`, `*`) and `Examples:` table rows inside the `gherkin`/`feature`/`cucumber` blocks of a TestCase with a `subject:`, the lines that read design values (`REQ-TRS-ATTRREF-006` #steps). Feature, Rule, Background, Scenario and Examples titles are never substituted, so a scenario keeps its title, and its recorded results, across products. Doc strings stay literal. A gherkin block of a TestCase with no `subject:` documents and is never read.
2. {#value} **Value.** Under `--config` the step takes the parameter's binding in the Configuration, else its fixed `value:`, else its derived value, else its `default:`, exactly as the machine's expressions do. A placeholder that cannot be resolved stays as written, and the step errors with a message that quotes it.
3. {#units} **Units.** The substituted text is the text the same placeholder takes in a machine: the value as written, with the parameter's `unit:` appended only for `{{F.p|unit}}`. A unit is written after a bare placeholder (`When {{Features::Mppt::GlobalScan.scanPeriodS}} s elapses`), as in an `after:` of the machine, so the step and the machine read the parameter alike.
4. {#base} **No configuration.** Without `--config` the base model keeps the placeholder in the step, as it does in a machine: running the scenario errors with a message that quotes the placeholder and the scenario is not counted as passing. Every execution path (`simulate`, `compile`, `requirement-coverage`, `exec-coverage`, `mutate`, `inject`, `knockout`), for a placeholder in a step or in a machine, says why rather than reporting a parse error at the braces: the message reads `reads feature parameter Features::F.p: run with --config <CONF>`, followed by the ids of the model's Configurations when it has at most five, else by a pointer to `syscribe list Configuration`; the code is the one the path already uses (`E882` for a machine that cannot be lowered, the scenario's error for a step) (GH #611, owner decision 2026-12-20). `validate` checks the steps at the values the machines are checked at (`placeholders::machines_at_defaults`): the parameter's fixed value or default, with `validate --config` its binding, else a stand-in of the parameter's type with `W248` naming the TestCase. A placeholder that names no parameter is checked as `0`. In neither case is a parse error (`E886`) reported at the braces.
5. {#diagnostics} **Diagnostics.** The placeholder diagnostics of `REQ-TRS-PHOLD-001` apply to the steps as to the body: `E240` no FeatureDef or Configuration, `E241` an unknown feature or parameter (and a malformed reference), `E242` the TestCase is active in a configuration that does not select the feature, `E243`/`W245` unbound, `W246` a `runtime` parameter. A `{{Elem.attr}}` whose element is not a FeatureDef stays a design value (`REQ-TRS-ATTRREF-006`).
6. {#discover} **Discovery.** `feature <F>` lists the TestCase as a consumer of the parameter, and `links`/`refs` show its placeholder reference.
7. {#knockout} **Knockout.** The knockout scenario detector (D4, `REQ-TRS-KNOCKOUT-004`) re-runs a subject's scenarios when a probe of a parameter changes the substituted step lines of one of its TestCases, so a step that reads the parameter kills it as a machine that reads it does. A step that reads the same parameter as the machine cannot kill it: both change together and the scenario passes under every probe; an independent expected value (a number in another scenario) is still needed for that.

## Documentation

`syscribe help simulate`, `syscribe help knockout`, `syscribe help TestCase`, the variability, value-reference, state-machine and knockout guides, spec §9.
