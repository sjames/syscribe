# Syscribe Format Specification — Reference Index

Markdown-SysML: a SysMLv2-compatible systems modeling format. Each `.md` file is one
model element; YAML frontmatter declares the type and metadata; the Markdown body is
the element's documentation. Directory path encodes namespace ownership.

## Sections

| Command | Contents |
|---|---|
| `syscribe spec types` | Element type inventory, SysML keyword mapping, native type schemas |
| `syscribe spec fields` | Frontmatter field reference |
| `syscribe spec namespace` | Directory conventions, cross-reference syntax, multiplicity rules |
| `syscribe spec validation` | Every validation rule code, one row each (errors `E…`, warnings `W…`, info `I…`, MagicGrid `MG…`) |
| `syscribe spec traceability` | Traceability rules R-001–R-007 |
| `syscribe spec safety` | Safety/security analysis elements: HARA, TARA, FTA, FMEA |
| `syscribe spec behaviour` | Executable behaviour: state machines, action flows, plants (`PlantDef`, FMU), `models:`, verification composites |
| `syscribe spec evidence` | Executable evidence: `simulate`, `@verifies`, `requirement-coverage`, `exec-coverage` |
| `syscribe spec diagrams` | Diagram elements, derived views (`include:`, `style:`, `layout:`), context and actors, export |
| `syscribe spec export` | Schema of `export` and `export --resolved` (bodies, effective parameter values, reverse links, build identity) |
| `syscribe spec variability` | Feature models, `Configuration`, `appliesWhen:`, parameters and `{{Features::…param}}` placeholders |
| `syscribe spec import` | Imported read-only requirements (`importedFrom:`), overlays (`type: Overlay`), `import-reqif` into an imported package, `--adopt`, and the importer contract |

**Variability / product lines (§9, opt-in).** `FeatureDef` + `Configuration` + `appliesWhen:` model a product line (the 150% model). Tools: `matrix` (Requirement × Configuration coverage), `feature-check` / `feature-check --deep` (holistic + SAT-backed analysis), `configure` (assisted configuration), and the `--config` projection lens (`validate`/`list`/`export --config`, `validate --all-configs`, `diff`). Inert when no `FeatureDef` is present (no variability checks run); `--config` on such a model is a usage error unless it names a stored `Configuration`. See `spec fields` and `spec validation`.

## Core rules (memorise these)

1. Model root directory → root namespace. Each subdirectory → one `package`.
2. Qualified name = `::` path from root, e.g. `UAV::Avionics::FlightController`.
3. `_index.md` represents the containing directory's package; it has no own QName segment.
4. Cross-references use qualified names or stable IDs (`REQ-*`, `TC-*`, `ADR-*`, etc.).
5. OSLC link direction: the downstream/derived artifact always holds the reference field.
6. Reverse indices (`verifiedBy`, `derivedChildren`, `satisfiedBy`) are computed by the
   parser — **never written to disk**.

## ID pattern quick reference

| Element type | Pattern | Example |
|---|---|---|
| `Requirement` | `REQ(-[A-Z0-9]{2,12})*-[0-9]{3,8}` | `REQ-UAV-FC-001` |
| `TestCase` | `TC(-[A-Z0-9]{2,12})*-[0-9]{3,8}` | `TC-SCHED-001` |
| `ADR` | `ADR(-[A-Z0-9]{2,12})*-[0-9]{3,8}` | `ADR-SW-SCHED-001` |
| `TestPlan` | `TP(-[A-Z0-9]{2,12})+-[0-9]{3,8}` | `TP-DELIVERY-INTEGRATION-001` |
| `ReviewRecord` | `RR-*` | `RR-SW-ARCH-001` |
| `TradeStudy` | `TRD-*` | `TRD-COMM-001` |
| `FeatureDef` (PLE) | `FEAT(-[A-Z0-9]{2,12})+` (no numeric suffix required) | `FEAT-ABS` |
| `Asset` | `ASSET-*` | `ASSET-KERNEL-001` |
| `Zone` / `Conduit` (IEC 62443) | `ZN-*` / `CD-*` | `ZN-CTRL-001` / `CD-EXT-001` |
| `HazardousEvent` | `HE-*` | `HE-BRAKE-001` |
| `SafetyGoal` | `SG-*` | `SG-BRAKE-001` |
| `DamageScenario` | `DS-*` | `DS-BRAKE-001` |
| `ThreatScenario` | `TS-*` | `TS-CAN-001` |
| `CybersecurityGoal` | `CSG-*` | `CSG-CAN-001` |
| `SecurityControl` | `SC-*` | `SC-CAN-001` |
| `VulnerabilityReport` | `VR-*` | `VR-CAN-001` |
| `FaultTree` | `FT-*` | `FT-BRAKE-001` |
| `FaultTreeGate` | `FTG-*` | `FTG-BRAKE-001` |
| `FaultTreeEvent` | `FTE-*` | `FTE-BRAKE-001` |
| `FMEASheet` | `FMEA-*` | `FMEA-BRAKE-001` |
| FMEA row (inside an `FMEASheet`) | `FM-*` | `FM-BRAKE-001` |
| `TARASheet` | `TARA-*` | `TARA-GW-001` |
| `AttackTree` / `AttackTreeGate` / `AttackStep` | `AT-*` / `ATG-*` / `ATS-*` | `AT-CAN-001` / `ATG-CAN-001` / `ATS-CAN-001` |
| `ConfirmationMeasure` | `CM-*` | `CM-BRAKE-001` |
| `Argument` (GSN) | `ARG-*` | `ARG-BRAKE-001` |
| `AssumptionOfUse` | `AOU-*` | `AOU-BRAKE-001` |
| `Configuration` (PLE) | `CONF(-[A-Z0-9]{2,12})+` (no numeric suffix required) | `CONF-HEX-001`, `CONF-GTI-US-M3` |
| `PlanningItem` | `PI(-[A-Z0-9]{2,12})*-[0-9]{3,8}` | `PI-HPLE-001` |
| `Baseline` | `BL(-[A-Z0-9]{2,12})+` (no numeric suffix required) | `BL-2026-07` |
| `ResidualRisk` | `RISK(-[A-Z0-9]{2,12})+-[0-9]{3,8}` (a category segment required) | `RISK-GTI-004` |
| a project type (`[types.<Name>]` in `.syscribe.toml`) | its declared `idPrefix` (`<PREFIX>(-[A-Z0-9]{2,12})*-[0-9]{3,8}`); no `idPrefix` = name-identified | `HAB-001` — `syscribe types` lists them |

## Status values

| Element | Allowed statuses |
|---|---|
| `Requirement` | `draft` · `review` · `approved` · `implemented` · `verified` |
| `TestCase` | `draft` · `review` · `approved` · `active` · `retired` |
| `TestPlan` | `draft` · `review` · `approved` · `active` · `retired` |
| `ADR` | `proposed` · `accepted` · `deprecated` · `superseded` |
| `ReviewRecord` | `open` · `closed` · `waived` |
| `PlanningItem` | `todo` · `in_progress` · `blocked` · `done` (required, else `E707`/`E708`) |
| `Configuration` | `status:` required (`E201`) but not enum-checked; a `derivedFrom:` base must be `approved` or `released` |
| `Baseline` | `draft` · `approved` · `released` · `superseded` (drift: `released` → `E520`, `approved` → `W520`, `draft` silent) |
| Safety/security (HE, SG, Asset, DS, TS, CSG, SC, VR, FT, FMEA, TARA, AT, ARG, AOU) | `status:` required but not enum-checked (use `draft`/`review`/`approved`) |
| `ConfirmationMeasure` | `planned` · `in_progress` · `completed` (else `E924`) |
| `Zone` / `Conduit` | `draft` · `review` · `approved` · `deprecated` (else `E926`; `targetSL`/`achievedSL` must be 1–4, else `E925`) |
| `ResidualRisk` | `proposed` · `accepted` · `mitigated` · `rejected` |
| a project type (`[types.<Name>]`) | its declared `statuses` (default `draft` · `active` · `retired`; `[]` = no status); `syscribe types` / `help <Type>` |
| Other elements | no mandated status field |
