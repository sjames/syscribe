---
type: Requirement
id: REQ-TRS-BT-046
name: "The consumption edges of a realisation, and the derived build stage of build variables"
status: draft
reqDomain: software
reqClass: derived
verificationMethod: test
derivedFrom: [REQ-TRS-BT-000]
breakdownAdr: ADR-SYS-BT-003
tags:
  - variability
  - binding-time
---

Syscribe shall derive, for each element with a mechanism stage, the set of features and parameters it consumes (`ADR-SYS-BT-003` decisions 3 and 4). It shall give `buildExports:` and `buildVar:` the build stage as their mechanism stage without any field.

1. {#gate} **Gates.** An element with an effective stage consumes every feature named by its effective gate (its own `appliesWhen:` conjoined with every enclosing package's) and every feature named by the gate of one of its `features:` entries.
2. {#placeholder} **Placeholders.** An element consumes every parameter read by a `{{…}}` placeholder in its body, its entries, its typed fields, its tagged values or its state-machine fields, followed through `drives:` and `bindTo:` to the driver parameter and through `derivedFrom:` to the parameters the expression reads.
3. {#consumedby} **Declared readers.** An element consumes every parameter whose `consumedBy:` names the element, or names a path that the element's `implementedBy:` names or contains.
4. {#build} **Build stage.** The build stage is `[variability] build_stage` in `.syscribe.toml`, `compile` when the key is absent. A value that is not a stage of the effective vocabulary, or that is not a string, is `W757`, and `compile` applies.
5. {#buildedges} **Build edges.** A `FeatureDef` or `featureTree:` entry with `buildExports:` consumes its own selection at the build stage; a parameter with `buildVar:` consumes its own value at the build stage, followed as in item 2; a `CalculationDef` with `buildVar:` consumes, at the build stage, every parameter its body reads, including through the calculations it calls.
6. {#generator} **Generators.** A generator plugin has no derived stage.

**Acceptance criteria:**
- A `PartDef` with `appliesWhen: Features::Telemetry` and a body placeholder `{{Features::Propulsion.maxCurrentA}}` consumes `Telemetry` and `Propulsion.maxCurrentA`.
- A parameter with `consumedBy: src/telemetry.c` is consumed by the `PartDef` whose `implementedBy:` names `src/`.
- A placeholder `{{Features::Power.peakA}}`, where `peakA` drives `Features::Propulsion.maxCurrentA`, is consumed as `peakA` when it reads the driven parameter.
- With `[variability] build_stage = "flash"` and `flash` declared in `[bindingTimes]`, a parameter with `buildVar:` is consumed at `flash`; with `build_stage = "nosuch"` it is `W757` and consumed at `compile`.
