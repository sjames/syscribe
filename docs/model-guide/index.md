# Modeling Guide

`GUIDE · OVERVIEW`

This guide walks through building a Syscribe model from scratch — from a directory skeleton to a fully traced, validated system description.

Working with a coding agent? [Start a project with an agent](new-project.md) is the shorter way in.

## Prerequisites

- The `syscribe` binary. The [README](https://github.com/sjames/syscribe#installation) has an install script, prebuilt binaries and source builds.
- A text editor with YAML syntax highlighting
- For the web browser only: `syscribe-server`, which is built from source and needs a stable Rust toolchain

## Directory skeleton

```
model/
  _index.md          # root namespace (type: Namespace or Package)
  Requirements/
    _index.md        # Requirements package
  Verification/
    _index.md
  Decisions/
    _index.md
  MySystem/
    _index.md
```

Each `_index.md` declares the package:

```yaml
---
type: Package
name: Requirements
---

System requirements for the XYZ project.
```

## Running the validator

```bash
syscribe -m model/
```

This prints a full Markdown report to stdout with all errors, warnings, and a traceability matrix. Pipe it to a file for review:

```bash
syscribe -m model/ > reports/validation.md
```

## Running the web browser

```bash
syscribe-server -m model/
# Listening on http://127.0.0.1:3000
```

The server watches the model directory for changes and reloads automatically.

## Typical workflow

1. **Identify stakeholder goals** — write parent `Requirement` elements with `REQ-SYS-000` style IDs
2. **Decompose requirements** — create child requirements with `derivedFrom:` and `breakdownAdr:`
3. **Write an ADR** for each decomposition decision — the validator enforces this (E310)
4. **Build the architecture** — create `PartDef`, `PortDef`, `InterfaceDef` elements
5. **Assign requirements** — add `satisfies:` and `domain:` to architecture elements
6. **Link implementation** — add `implementedBy:` on `Part`/`PartDef`/`Interface`/`InterfaceDef` to point at the source artifact that realises each element (§12.8); the validator flags missing paths with `W023`
7. **Write test cases** — create `TestCase` elements with `verifies:` and Gherkin bodies
8. **Draw diagrams** — create `Diagram` elements; add `layout:` for SVG rendering
9. **Validate** — run the validator; fix all errors; review warnings

### Going further: a product line

If the system ships in more than one configuration, model the whole family as one **150% model** instead of copying it per product:

10. **Declare a feature model** — add `FeatureDef` elements under `Features/` (XOR/`or`/optional groups, `requires:`/`excludes:`, typed `parameters:`)
11. **Condition the variants** — add `appliesWhen:` to the elements (parts, requirements, test cases) that belong only to some products
12. **Name the products** — add `Configuration` elements (`CONF-*`) selecting one variant per group
13. **Analyse and certify** — `feature-check --deep` proves the feature model is sound; `validate --config <C>` certifies one product; `validate --all-configs` gates the whole family in CI

See the [Variability & Product Lines](variability.md) guide for the full treatment, and the worked example below.

## Worked example — the UAV product line

The bundled `model/` is a UAV product line you can run every command against:

```bash
syscribe -m model/ feature-check --deep                      # feature model is sound
syscribe -m model/ matrix                                    # Requirement × Configuration grid
syscribe -m model/ validate --all-configs                    # certify every product
syscribe -m model/ diff --config CONF-UAV-SURVEY-001 \
                        --config CONF-UAV-DELIVERY-001        # what differs between products
syscribe -m model/ links UAV::Avionics::FlightController     # see its implementedBy code link
syscribe -m model/ refs firmware/flight_control/             # which elements that code realises
```

Its shape:

- **Feature model** (`model/Features/`) — three mandatory XOR groups (`Propulsion` = Quad ⊕ Hex, `Payload` = Survey ⊕ Mapping ⊕ Delivery, `DataLink` = LoRa ⊕ Cellular ⊕ Satcom), an optional `DualFlightController`, cross-tree constraints (`Delivery`/`DualFlightController` `requires` `Hex`), and a typed parameter (`Delivery.payloadCapacityKg`).
- **Configurations** (`model/Configurations/`) — three products: `CONF-UAV-SURVEY-001`, `CONF-UAV-MAPPING-001`, `CONF-UAV-DELIVERY-001`.
- **Conditioned elements** — variant parts (`PropulsionChoices`, `PayloadChoices`, `DataLinkChoices`, `BackupFlightController`) and variant requirements/tests (`REQ-UAV-MAP-001`, `REQ-UAV-CARGO-001`, `REQ-UAV-REDUN-001`) carry `appliesWhen:`, all derived under `ADR-SYS-PLE-001`.
- **Implementation trace** — architecture elements point at `repo:firmware/...` via `implementedBy:`.

## Further reading

- [Start a project with an agent](new-project.md) — an empty model, the MCP connection, the `[agents]` policy, and the `next`/`claim`/`done` loop
- [Requirements & Test Cases](requirements.md) — stable IDs, lifecycle, Gherkin
- [Traceability](traceability.md) — the seven §12 rules, including `implementedBy:`/`W023`, plus suspect-link detection (`traceBaselines:`/`W090`, the `suspect` commands) and link provenance and review (`linkProvenance:`, `link-review`)
- [Requirement Lint & Glossary](requirement-lint.md) — check requirement statements for vague, open-ended and unverifiable wording (`req-lint`, W110–W119); define project words as `Term`s or on a `Glossary` sheet
- [Value References](value-references.md) — cite a design value as `{{Elem.attr}}` instead of copying it; `E331`, copied values (`W095`), stale copies from git history (`W096`), `refs Elem.attr`
- [Architecture Decisions](adrs.md) — ADR lifecycle and breakdown rules
- [State Machines](state-machines.md) — `StateDef` transitions, hierarchy/parallel regions, the `W070`–`W079` and `W929` completeness checks
- [System Composition](system-composition.md) — executing the parts of a composite together: `send` effects, port connections with delay, bindings, part-qualified scenarios (`E930`–`E934`, `W936`)
- [FMU Plants (FMI)](fmi-plants.md) — co-simulating FMI 2.0/3.0 Co-Simulation FMUs with a state machine behind the `fmi` build feature (`E888`, `E889`, `E966`, `I011`)
- [In-process Plants](plant-models.md) — `PlantDef` plants written in the expression language and standard library plants, run in a composite with no toolchain (`E938`, `E939`)
- [Action Flows](action-flows.md) — executable `ActionDef`s: token semantics, scenarios, coverage, mutation
- [Variability & Product Lines](variability.md) — feature models, `appliesWhen`, `matrix`, `feature-check`, the `--config` lens
- [Multi-Repository Composition](multi-repo.md) — `[repos]`, `repoImports:`, cross-repo resolution, the `E510`–`E515`/`W510`–`W512` reproducibility gates, git-submodule integration
- [Native SysMLv2 Submodels](sysmlv2-submodel.md) — `sysmlSubmodel: true`, in-process `.sysml`/`.kerml` parsing, `satisfy`/`verify`/`@SyscribeFeature` cross-references, the `W540`–`W542` diagnostics
- [Foreign-Format Plugins (stdio)](stdio-plugins.md) — `foreignFormat:`, `[plugins.<alias>]`, the JSON stdio envelope, `E550`/`E551`/`W550`–`W553`/`E108`
- [Generators (stdio)](generators.md) — `kind = "generator"`, `syscribe generate`, the generator protocol, the `.syscribe-generated.json` manifest, `--check` drift, `E554`/`W554`; the resolved `variability` contract and `options` for platform configuration files (Android aconfig), `--print-request`, `--stage`, the published request/response schemas
- [MagicGrid](magicgrid.md) — the B/W/S × 1-4 overlay (`mg_` custom fields), MoEs/MoPs, logical/physical layers, the `magicgrid` / `trade-study` reports
- [Annotated-Source Ingestion](annotated-source.md) — `annotationFormat:` packages, comment markers carrying frontmatter, `implementedBy:` auto-fill, `E560`/`E561`/`W560`–`W563`
- [Link Types](link-types.md) — project-declared relationships (`[linkTypes]`, `links:`), `extends`/`relax`/`coverage`, the `follow` command, `E630`–`E636`
- [Suspect links design note](../design/suspect-links.md) — why content baselines, what is hashed, and how `suspect accept` fits review workflows
- [Test Plans](testplans.md) — `TestPlan` scope, membership and configuration targeting
- [Custom Fields](custom-fields.md) — `custom_fields:` metadata and `--where` queries
- [Build System Integration](build-export.md) — `build-config`, `buildExports`, per-configuration build variables
- [Safety Analysis](safety-analysis.md) — HARA/TARA, fault trees, FMEA, attack trees, the safety case
- [LLM Workflow](llm-workflow.md) — authoring models with an LLM and the validator in the loop
- [Agent Harnesses](agent-harnesses.md) — wiring syscribe into Claude Code, `AGENTS.md` and Cursor
- [Definitions & Usages](definitions-and-usages.md) — a usage gives a definition's feature a value by redefining it, checked against the definition
- [Behavioural Models](behaviour-models.md) — `models:` from an architecture element to the state machines and actions that describe it
- [Executable Evidence](executable-evidence.md) — TestCases that run in-process (`simulate`) as verification evidence: `requirement-coverage`, `exec-coverage`
- [Evidence Transfer Across Variants](evidence-transfer.md) — `[results] transfer`, crediting one variant's test results to another
- [Knockout Screens](knockout.md) — which tests notice when a design value is changed (`knockout`, `W333`)
- [Documents](documents.md) — `type: Document` templates rendered from the model (`doc build`, `doc build --check`)
- [Imported Requirements & Overlays](imported-requirements.md) — `importedFrom:` packages, `type: Overlay`, `sourceStatus:`
- [Code in Other Git Repositories](code-in-other-repositories.md) — `implementedBy:`/`sourceFile:` and commit evidence that live in another checkout
- [User-Defined Element Types](user-types.md) — project types in `[types.<Name>]` (id prefix, statuses, typed fields), `syscribe types`, `E770`/`E771`/`W770`–`W772`
- [Recurring Checks and Expiry Dates](recurrence.md) — `recurs:`, `completions:`, expiring date fields and the `due` agenda (`E780`–`E782`, `W780`–`W783`)
- [Model-Format Capabilities](../reference/capabilities.md) — every capability name with its `since`, for `[syscribe] requires`
