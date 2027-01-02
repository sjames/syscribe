# lsp — run a Language Server Protocol server over stdio for editors

`syscribe -m <root> lsp` starts a Language Server (LSP) that speaks
`Content-Length`-framed JSON-RPC 2.0 over **stdio**. It lets an LSP-capable editor
(VSCode and others) navigate and validate the Syscribe model bound at `-m`.

## SYNOPSIS
    syscribe -m <root> lsp

## USAGE

The server runs until it receives `shutdown` followed by `exit` and the client
closes stdin. It is intended to be spawned by an editor's LSP client, not
invoked interactively. It speaks only standard LSP methods — no custom
(non-LSP) protocol extensions (ADR-SYS-LSP-001) — so any LSP-capable client
works, not just a purpose-built extension.

## Capabilities

Advertised in `initialize`:


- **Diagnostics** (`textDocument/publishDiagnostics`) — the model validator's
  findings (`E***`/`W***`), republished on `textDocument/didOpen` and after a
  full model reload, and validated on type, before the document is saved (below).
- **SysML v2 text** (GH #645, `REQ-TRS-LSP-054`) — the `.sysml` and `.kerml` files of a `sysmlSubmodel: true`
  package are served too. *Diagnostics*: every finding `validate` reports on the file, placed on the first
  name its message quotes that the text holds (an unresolved `satisfy 'REQ-…'` on that id, a qualified
  name on the declaration of that element), a `W541` parse error on its line and column, and a finding
  that names nothing in the file on its first line. *Definition and references*: a requirement id in
  `satisfy`/`verify` leads to the requirement; a name leads to the element it means, a relative name
  looked up from the submodel package outward; an element read from SysML text is located at its
  declaration in that text, so references on a requirement list the SysML element that satisfies it
  there. *Completion*: after `satisfy` or `verify` (with or without `requirement` and an opening quote)
  the requirements of the model by stable id, each inserted in single quotes; nothing elsewhere.
  *Hover* answers as in Markdown. Rename is refused there (syscribe never rewrites SysML text), and the
  frontmatter capabilities below (outline, key completion, quick fixes, validate on type) apply to
  Markdown only: diagnostics of a `.sysml` file follow a save. Syscribe keeps no position for an element
  read from SysML text, so a position is found by searching the text for the name.
- **Validate on type** (GH #382) — unsaved buffers are validated. The open documents whose text
  differs from their file (or that have no file yet) are an overlay on the saved model. After an edit
  and a debounce (300 ms by default), the server reparses only the changed document and publishes in
  two passes. First comes the document-local pass: the findings its text decides alone (frontmatter
  YAML `E001`/`E002`, required fields `E004`, the type `E005`, the id pattern `E006`, enumerated
  values, unknown fields `W047`, body checks, …), kept with the whole-model findings last shown so
  nothing flickers. It takes a few milliseconds on a 10,000-element model. Then comes the whole-model
  pass for that document, and for every other open document whose findings changed, such as a child
  requirement whose `derivedFrom:` stops resolving when its parent's id is edited. The whole-model
  pass is an incremental revalidation (GH #429): the model is parsed once per load, only the edited
  documents are parsed again and spliced in, and its findings, which equal a full validation of the
  saved edit, are computed once per overlay state and reused by every open document's publish and by
  quick-fix verification. On a 10,000-element model it answers within 300 ms in a release build.
  Diagnostics carry the document version. The disk wins: `didSave` replaces the buffer by the saved file and reloads.
  `didClose` drops the document from the overlay, clears its diagnostics and recomputes the others
  from the saved state. Nothing is written. Set it in `initializationOptions`, at the top level or
  under `syscribe`: `validateOnType` (default `true`; `false` validates saved content only, for very
  large models) and `validateDebounceMs` (default 300, or `SYSCRIBE_LSP_VALIDATE_DEBOUNCE_MS`). In VS
  Code these are the settings `syscribe.validateOnType` and `syscribe.validateDebounceMs`. Both are
  read once, at startup: changing them takes a restart of the server (in VS Code, "Developer: Reload
  Window"), unlike `syscribe.configuration` below.
- **Configuration awareness** (GH #383) — the setting `syscribe.configuration` selects the product the
  editor works on: a `Configuration` id or qualified name (or a comma-separated feature set, as
  `validate --config` takes), empty for the whole model. It is read from `initializationOptions` and,
  live, from `workspace/didChangeConfiguration` (top level or under `syscribe`; with no settings the
  server asks `workspace/configuration` for the `syscribe` section when the client supports it).
  Changing it republishes every open document's diagnostics without a restart. A value that names
  nothing is reported once (`window/showMessage`) and the whole model is shown.
  - *Projected diagnostics*: with a configuration selected, diagnostics are the findings of
    `validate --config <C>`, including the escaping references `W019`/`E226` of that variant, over the
    same overlay of unsaved buffers (an unsaved edit that gates an element on or off shows at once).
    A document holding another product's `Configuration` keeps its whole-model findings.
  - *Inactive elements*: a document none of whose elements is active in the selection gets one
    informational diagnostic, "not active in CONF-X: `appliesWhen: Features::…`", tagged
    `Unnecessary` (editors grey the inactive document) with `data.inactiveIn`, instead of its findings.
  - *Hover and lens*: hovering an element (or its `appliesWhen:` key) adds whether it is active in the
    selected configuration and why (`why-active`: the effective condition, the package it is inherited
    from, each feature selected or not); the lens `active in N of M configurations` adds
    `· active in CONF-X` or `· not active in CONF-X`.
  - *Progress*: a client that declares `window.workDoneProgress` gets standard work-done progress
    (`window/workDoneProgress/create`, then `$/progress` begin and end) while a switch recomputes.
  - *VS Code*: a status-bar item shows the selected configuration (or "whole model"). Clicking it, or
    "Syscribe: Select configuration", lists the model's Configurations with their validation result,
    read through `syscribe.validateAllConfigurations`, and sets `syscribe.configuration`. "Syscribe:
    Validate all configurations" shows the summary and writes the rows to the Syscribe output.
  - With no configuration selected, the output is exactly that of a server without the setting.
- **Go to definition** (`textDocument/definition`) — resolves the qualified
  name or stable id under the cursor to its defining file.
- **Find references** (`textDocument/references`) — every element whose
  frontmatter cross-references the element under the cursor.
- **Hover** (`textDocument/hover`) — a resolved summary (type, id, qname,
  status) for the qualified name or stable id under the cursor.
- **Requirement hover** (GH #386) — on a `Requirement`, the summary goes on with the first three lines of
  its normative text, `reqDomain` and `reqClass`, its parents (`derivedFrom:`) and number of derived
  children, its satisfiers, and its verification state in the vocabulary of `coverage tree`: for a leaf
  `verified`, `planned`, `uncovered` or `na`; for a parent the roll-up `complete`, `partial`, `none` or
  `na` with the leaves verified, planned and uncovered below it, the direct tests and the parent rule.
  Each verifying TestCase follows with its status, level and last recorded verdict from the results
  sidecar (`pass`, `fail`, `waived`, `no result`), as `trace` shows it. With a configuration selected
  (below) the state and verdicts are those of its projection (`coverage tree --config`) and inactive
  satisfiers and tests are left out. Computed over the saved model once per reload and configuration.
- **Self-explaining diagnostics** (GH #386) — every diagnostic with a code carries
  `codeDescription.href`, the code's own row of the rule reference (`docs/validation/rules.md` as
  published), through its stable per-code anchor, the code lower-cased (e.g.
  `https://sjames.github.io/syscribe/validation/rules/#w005`), so the code is a link. The initialization option `docsBaseUrl` (top level or under `syscribe`) points it at
  other documentation, for offline or self-hosted docs: `https://docs.example.org/syscribe/` gives
  `…/validation/rules/#…`, a `file:` base gives `…/validation/rules/index.html#…` (the output of
  `mkdocs build`), and `""` turns the link off. Read once, at startup.
  - *Hover on a diagnostic*: hovering inside a published diagnostic's range adds, per code, its severity,
    the link, what the rule checks and its usual fix (the text of `syscribe explain <code>`, from the
    embedded rule catalogue `syscribe spec validation`), the quick fixes `textDocument/codeAction` offers
    for that code on this document, and the commands the explanation names.
  - *Related information*: a finding that involves another element carries `relatedInformation` pointing
    at it: the other element with the same id (`E101`) or qualified name (`E108`), the parents a derived
    requirement without `breakdownAdr:` comes from (`E310`), the still-proposed breakdown ADR (`W303`),
    the elements whose `satisfies:` lists a parent requirement (`E312`), and the inactive target of a
    reference escaping the selected configuration (`E226`/`W019`). Each location is the other
    element's `id:` line (its `name:` line for a name-identified element, the top of its file when it has
    neither), from the model the diagnostics were computed over, unsaved buffers included.
  - *Severity and tags*: `E` codes are errors, `W` codes warnings and `I` codes information. A finding
    about deprecated keys (`W075`, the transition keys `from:`/`to:`/`trigger:`; the set is read from the
    catalogue) is tagged `Deprecated` on the first such key, so the editor strikes it out.
  - A test fails the build if a code the tool can emit has no explanation, or if a code of the rule
    reference has no anchor or more than one.
- **Workspace symbol search** (`workspace/symbol`) — find elements by name,
  id, or qualified name across the whole model. Each symbol carries its package as `containerName`
  (the qualified name without its last segment) and a kind per element type, so an editor groups the
  results (GH #385). An id-identified element is named `<id> <label>` (`REQ-X-001 Braking distance`),
  so an editor that filters the results by name keeps a match on the id.
- **Trace navigation: type hierarchy** (`textDocument/prepareTypeHierarchy`, `typeHierarchy/supertypes`,
  `typeHierarchy/subtypes`, GH #385) — the requirement breakdown and the `supertype:` specialization
  between definitions in the editor's built-in Type Hierarchy view. The item is the element whose id or qualified name is under the cursor, else the document's own
  element. Supertypes are the parents its `derivedFrom:` names, in the order written; subtypes are its
  derived children, sorted by id. Expanding a parent again walks up the parent chain. A user-defined
  link type that `extends: derivedFrom` (with `coverage` on) counts as `derivedFrom:`, as in the
  `derivedChildren` reverse index, and its item's `detail` says `via <type>`. For an element with
  `supertype:` (a `PartDef`, `PortDef`, `ItemDef`, …), supertypes are its `supertype:` targets (a string
  or a list, in the order written, resolved from its own namespace as `E110` resolves them) and
  subtypes the elements whose `supertype:` names it; a library type that resolves to no element is not
  listed. Requirements keep `derivedFrom:`.
- **Trace navigation: call hierarchy** (`textDocument/prepareCallHierarchy`, `callHierarchy/incomingCalls`,
  `callHierarchy/outgoingCalls`, GH #385) — `satisfies:` and `verifies:` in the built-in Call Hierarchy
  view. Incoming calls of a requirement are its satisfiers, then its verifying tests; outgoing calls of
  a test are the requirements it verifies, and of a design element the requirements it satisfies.
  `fromRanges` are the frontmatter lines that name the element. A link type that `extends: satisfies`
  or `extends: verifies` counts as that link (`satisfies (via partSat)` in the `detail`). Each item's
  `detail` gives the relation, type, status and label; its `kind` follows the element type.
  - With a configuration selected (`syscribe.configuration`, below), elements not active in it are left
    out of both hierarchies, as the projected code lens leaves them out. With none selected the
    setting changes nothing.
  - In VS Code: "Show Type Hierarchy" and "Show Call Hierarchy" (context menu, or
    `Shift+Alt+H` for calls) on an id, or anywhere in a requirement's file.
- **Document links** (`textDocument/documentLink`, GH #385) — every stable id (`REQ-X-004`) and
  qualified name (`Parts::Brake`) that resolves becomes a link to the element's file, in the Markdown
  body and in the free-text frontmatter fields (`name`, `description`, `rationale`, `reason`, `note`,
  `notes`, `text`, `answer`, `recommended`, `summary`, `comment`, `justification`, `doc`). An item
  citation (`REQ-X#latency`, `REQ-X#5`, `REQ-X item 5`), read as `check-ref` and the `W092` scanner
  read it, links to the cited item's line (`#L<line>`). A token that resolves to nothing, a missing
  item and a single-segment name are not linked. Code fences are skipped except `gherkin`, `feature`
  and `cucumber` fences, as `{{Elem.attr}}` value references are read; inline code is scanned.
  Reference fields (`derivedFrom:`, `verifies:`, …) are left to go-to-definition. The tooltip names
  the element's id, type and label.
- **Outline** (`textDocument/documentSymbol`, GH #385) — the element (named by its id, else its name)
  with its top-level frontmatter fields, the Markdown headings nested by level, and in the body the
  Gherkin `Feature:`, `Rule:`, `Background:`, `Scenario:` and `Scenario Outline:` lines, nested and in
  document order under the heading they are written in, so a TestCase's outline lists its scenarios.
  A `StateDef`'s `subStates:` are listed as nested states, each with its transitions (`→ target`).
- **Folding** (`textDocument/foldingRange`, GH #385) — the frontmatter and every fenced block fold.
- **Completion** (`textDocument/completion`, ADR-SYS-LSP-002) — field-aware
  id/qname candidates inside cross-reference fields (`supertype`/`subsets`/
  `references`/`crosses`/`redefines` → same type, `typedBy` → the matching `*Def`, `satisfies`/
  `verifies`/`derivedFrom` → `Requirement`, `breakdownAdr` → `ADR`), plus enum
  candidates for `type:` and `status:`.
- **Field-name completion** (GH #381) — at a key position in the frontmatter (a new line, or a
  partial key with no `:` yet) the fields valid for the element's `type:`: required ones first, each
  with its type as `detail`, its description and allowed values as `documentation`, and a snippet
  (`key: ${1|a,b|}` for an enumerated field, a list or mapping scaffold for a structured one). Inside
  an entry of `quantities:`, `transitions:`, `parameters:`, a non-Configuration `features:` and the
  other structured fields, the entry's keys (`kind`/`value`/`unit`). A field already set is not
  offered again.
- **Element skeletons** (GH #381) — in an empty file, a "<Type> (skeleton)" item per type, and in a
  file holding only `type: <Type>`, that type's skeleton: the whole of `syscribe template <Type>`,
  with an unused id (the file name when it is a free id of the type, else the next free id for the
  prefix the directory's elements of that type use, as `next-id` counts it, live reservations
  skipped and nothing written) or, for a name-identified type, the file name as `name:`. Placeholder
  references left in the frontmatter (a TestCase's `verifies:` target) are tab stops to fill. An
  example reference the template carries in a cross-reference field (`typedBy:`, `allocatedTo:`,
  `featureModel:`, a Configuration's `features:` keys, a Zone's `members:`) is an empty tab stop, and so
  is a `-PREFIX-` placeholder id there (`fromZone: ZN-PREFIX-001`, `goal: SG-PREFIX-001`), except a
  TestCase's `verifies:` target, which stays a tab stop with its placeholder. A skeleton left unfilled
  names nothing that does not exist; commented examples stay as they are.
- **Field hover** (GH #381) — hovering a frontmatter key shows the field's type, whether it is
  required for this type, its description, its values with their meanings, the keys of an entry,
  and the validation codes that govern it (`breakdownAdr` → `E310`, `E311`, `W303`, …). A key of an
  entry (`kind` in a `quantities:` entry) shows that key and its values.
- **Value hints** (GH #381) — completing the value of an enumerated field (`status`, `testLevel`,
  `reqDomain`, `verificationMethod`, `silLevel`, `asilLevel`, and every field whose reference row
  lists its values) offers each value with a one-line meaning as `detail`.

  The field catalogue behind these four is read from `syscribe spec fields` (its tables, and its
  "Enumerated values" table for the meanings), `help <Type>` and `syscribe template`, and the
  codes from `syscribe spec validation`: there is no second list to keep up to date.
- **Rename** (`textDocument/prepareRename` + `textDocument/rename`) — rename a
  stable id (id-identified elements only) and every reference to it. The server
  never writes: it returns a `WorkspaceEdit` for the client to apply, after
  validating the result in memory (a malformed or colliding id is refused).
  Renaming a qualified name is a file move — use `move` or the MCP
  `move_element` tool.
- **Code lens** (`textDocument/codeLens`, ADR-SYS-LSP-003) — a display-only lens
  on the frontmatter: `N verifiedBy · N derivedChildren · N suspect links`. With a configuration
  selected (below) it counts the projection only: a verifier, child or suspect-link target that is not
  active in it is not counted. With none selected the lens is unchanged.
- **Code actions** (`textDocument/codeAction`, quick fixes) — for `E310` (a
  derived Requirement with no `breakdownAdr:`), one "Set breakdownAdr: …" edit
  per accepted ADR; for `W090` (suspect link), an "Accept as reviewed" command. Every
  quick fix names the code it answers in `data.code`.
- **Requirement quick fixes** (GH #384) — `textDocument/codeAction` also fixes the findings new
  authors meet most (`ADR-SYS-LSP-005`). Each is a `WorkspaceEdit` the editor applies; the server
  never writes. Each is first applied in memory and offered only if its finding goes away and no new
  finding appears. A file the fix creates may still have the gaps every new element has until it is
  linked (`W005`, `W104`, `W007`). An Information-level finding (`I…`, such as `I010` for a planned
  test whose source is not written yet) is never new: it withholds no fix and no title names it. Two
  actions are exempt: "Create draft TestCase" may leave its
  `W002`/`W305` until the test is activated, and "Create child requirement" is always offered and
  names in its title what it raises. Each title states the result ("Create draft TestCase
  TC-ABC-004 (L1) verifying REQ-ABC-004: new file …; activate it when written"). The fix most likely
  to be right is `isPreferred`, and so is a fix that is the only one for its finding. When nothing
  sensible fits, no action is offered.
  - **Lazy checking.** The server advertises `resolveProvider: true`. A client that lists `edit` in
    `codeAction.resolveSupport.properties` (VS Code does) gets the candidates at once, with no edit
    and a `data.syscribeFix` naming each. The check runs when one is picked (`codeAction/resolve`),
    over the model as it is then. A candidate that fails its check is returned with no edit: as a
    disabled action with the reason, or, for a client that does not show disabled actions, with a
    warning message giving the reason. Other clients get only the checked fixes, with their edits.
  - `W001` (no *shall*): "Rephrase with "shall"" replaces one word or phrase, only when the
    normative text is a single sentence. `must`, `will`, `should`, `needs to` and `is required to`
    become `shall`; `does not` becomes `shall not`; `is`/`are` become `shall be`; a third-person verb
    after "The <noun>" becomes `shall <verb>`. For several sentences, a client that shows disabled
    actions gets the guideline as the reason of a disabled action.
  - `W002`/`W305` (no verifying test): "Create draft TestCase" makes a new `TC-…` file. The id is
    the next free one after the requirement's own prefix (`REQ-TRS-LSP-014` → `TC-TRS-LSP-…`),
    counted as `next-id` counts it, with live reservations skipped and nothing reserved. The test is
    `status: draft` with `verifies:` set and a scenario stub from `scaffold-gherkin`. A draft does not
    verify, so the finding stays until you write the scenario and set `status: active`. Its level is
    L1 for a leaf and L4 for a parent; `analysis` gives L3, and `demonstration` or `asilLevel: D`
    give L5. The file goes beside the tests of neighbouring requirements.
  - `W300` (no satisfier): "Add `satisfies: REQ-…` to <element>" for up to three architecture
    elements of a compatible `domain` (`E313`). Elements that satisfy a sibling requirement rank
    first, then an exact domain, shared tags and name words.
  - `W005` (orphan): "Set derivedFrom: <parent>" for up to three candidate parents. The ranking is:
    same directory, a shared id prefix, already a parent, same `reqDomain`. Descendants and satisfied
    requirements are left out. The same action sets `breakdownAdr:` to the ADR the parent's other
    children name, else to the model's only accepted ADR, else to a new proposed ADR.
  - `E310`: also "Create proposed ADR ADR-… and set breakdownAdr".
  - Unresolved references (`E102`, `E103`, `E110`–`E114`, `E311`, `E502`, `E503`, `E714`,
    `E720`): "Did you mean '…'?" for up to three of the CLI's nearest matches of the expected type,
    and "Create <Type> 'X'": a skeleton of the expected type, identified or named as written. A
    reference with no expected type (`allocatedTo:`, `blockedBy:`) is never created.
  - Id pattern (`E006`, `E200`, `E300`, …): "Change id to …", the nearest valid id. It uses upper
    case and `-` separators, a prefix the type accepts (`[ids.prefixes]` included) and a three-digit
    number; if that id is taken, the next free number is used. The fix also rewrites every reference
    and renames the file when its name was the id.
  - Status outside the type's vocabulary (`E007`, `E304`, …): "Set status to `…`", the nearest
    values first.
  - Refactor (`refactor.extract`): "Create child requirement" makes a new `REQ-…` with
    `derivedFrom:` set to this requirement and the `breakdownAdr:` chosen as for `W005`. It is
    offered whatever it raises, and its title names each finding, e.g. "…; the parent will need an
    integration-level test (W305)".

  Actions that create or rename a file use `CreateFile`/`RenameFile` resource operations. They are
  offered only to a client that declares them (`workspace.workspaceEdit.resourceOperations`). With
  a configuration selected, candidates come from its projection and each fix is checked against the
  projected findings. A `context.only` filter is honoured.
- **Preview before write** (GH #426) — `syscribe/preview` (read-only) takes `{action: "bind" | "scaffold", …}` (the
  parameters of `syscribe bind` and `syscribe new`, camelCase) and returns the report (diff, findings added and
  resolved), `commitable`, a `WorkspaceEdit` the client can apply itself and an `undo` edit; nothing is written. The
  command `syscribe.apply` commits the same plan through `workspace/executeCommand` only when it adds no error, and
  returns the report and an undo edit; a rejected commit writes nothing.
- **Execute command** (`workspace/executeCommand`) — `syscribe.apply` (above) and `syscribe.suspectAccept
  <source> <target>` re-baselines one suspect link (the only LSP path that
  writes to disk), then reloads and republishes diagnostics.
- **Whole-product gate** (`syscribe.validateAllConfigurations`, GH #383) — read-only, no arguments; the
  result is `{configurations, result, summary}`: the rows of `validate --all-configs --json`
  (`configuration`, `errors`, `warnings`, `gated`, `result`), the worst result (`pass`, `gate` or
  `error`) and the closing line (`N configuration(s): a pass, b gate, c error`), computed over the
  model as diagnostics see it (unsaved buffers included).
- **Capabilities handshake** (`experimental`) — the `initialize` result carries the document of
  `syscribe capabilities --json` under `capabilities.experimental.syscribe`: tool version, commands and
  options, the published JSON contracts, optional capabilities (`stagedConfiguration`, …), MCP tools and the
  namespaced `syscribe/*` custom requests (ADR-SYS-LSP-004). A front end tests the capability it needs.
- **Change notification** (`syscribe/modelChanged`, GH #415) — sent to a client that set
  `capabilities.experimental.syscribe.modelChanged = true` in `initialize`. After a reload it lists the
  qualified names `added`, `changed` and `removed` and whether the feature model, any Configuration
  (`configurationsChanged`) or the set of validation findings (`validationChanged`) changed, so a panel
  refreshes only what moved. A burst of reloads is reported once after a quiet period (150 ms; override with
  `SYSCRIBE_LSP_NOTIFY_DEBOUNCE_MS`), a burst that ends where it began is not reported, and `sequence`
  increases by one per notification. The schema is `syscribe schema model-changed`.
- **Propagation request** (`syscribe/propagate`, GH #416) — read-only; params `{from?, select?, stage?}`, result
  the `propagate` payload (`syscribe schema propagate`): features forced on, forced off or free for a partial
  selection, without writing a file.
- **Explanation request** (`syscribe/explainFeature`, GH #417) — read-only; params `{feature, from?, select?}`,
  result the `explain-feature` payload (`syscribe schema explain-feature`): a feature's state for a partial
  selection, the choices and constraints (with kind, declaring feature and file) that cause it, and what would
  have to change to select it.
- **Tree request** (`syscribe/children`, GH #425) — read-only; params `{of?, view?, offset?, limit?}`, result the
  `children` payload (`syscribe schema children`): the direct children of a node with counters, one page per call,
  for the containment tree or the Configuration tree.
- **Impact request** (`syscribe/changeImpact`, GH #423) — params `{element, set?, parameter?}`; the edit is evaluated
  on a candidate copy and nothing is written. Result the `change-impact` payload (`syscribe schema change-impact`):
  per Configuration, validity before and after and projection changes.
- **Timeline request** (`syscribe/timeline`, GH #418) — read-only; params `{configuration}`, result the `timeline`
  payload (`syscribe schema timeline`): the `derivedFrom:` chain with what each stage decided, the effective values
  with provenance and what is still open.
- **Product-line completion** (GH #419) — `textDocument/completion` also knows the variability fields: feature
  qualified names and `FEAT-*` ids in `appliesWhen:`, a Configuration's `features:` keys, `requires:` and
  `excludes:`; parameter paths in `parameterBindings:` keys and `parameterConstraints:` expressions; the
  `enumValues:` of the parameter being bound; and the stage names of the binding-time vocabulary for `bindingTime:`,
  `latestBindingTime:` and `bindingStage:`. Items are documented (type, unit, range, default, window) and replace
  the whole token under the cursor.
- **Variability hover and lenses** (GH #420) — hovering `appliesWhen:` lists the Configurations the element is
  active in; hovering a `parameterBindings:` or `parameterNarrowing:` key of a Configuration shows the parameter's
  type, unit, range, window and default, the stage it is bound at and the parameter constraints it takes part in
  with their state. A code lens above a gated element reads `active in N of M configurations`; one on each
  parameter of a `FeatureDef` reads `bound at <stage> by <Configuration>` or `unbound — default …`.
- **Product-line quick fixes** (GH #421) — `textDocument/codeAction` also offers a fix for `E222` (the closest
  declared parameter), `E754` (remove the rebinding), `E751` (a valid `bindingStage`), `E752` (remove the binding or
  selection the stage cannot make), `E756` (a value inside what was narrowed), `W016` (`selections:` → `features:`)
  and `E201` on a `FeatureDef` (a derived `FEAT-*` id). Each is validated in memory first and offered only if the
  diagnostic goes away and no error appears; the server never writes the file.
- **Semantic tokens** (`textDocument/semanticTokens/full`, GH #422) — feature, parameter and stage references in the
  variability fields (`appliesWhen:`, a Configuration's `features:` and `parameterBindings:` keys, `requires:`,
  `excludes:`, a constraint's `expression:`, `bindingTime:`/`bindingStage:`). Legend, token types by index:
  0 `class` (a feature by qualified name), 1 `enumMember` (a feature by `FEAT-*` id), 2 `property` (a parameter
  path `<feature>.<parameter>`), 3 `keyword` (a binding-time stage). Modifier bit 0 `unresolved` marks a reference
  that names nothing in the model, so a typo shows before validation runs.
- **Health request** (`syscribe/health`, GH #428) — read-only; result the `health` payload
  (`syscribe schema health`) for a status-bar item, kept until the next reload.

The model state is disk-backed and reloads in full on `textDocument/didSave`
and `workspace/didChangeWatchedFiles`. The server keeps each open document's
text: completion and field hover work on what is typed before it is saved, a new
unsaved file gets its skeleton, and diagnostics validate the unsaved text through
the overlay (validate on type, above). Definition, references, rename, code lenses,
code actions, the type and call hierarchies and the custom requests read the saved state. Document
links, the outline and folding read the editor's text, so their ranges match what is on screen, and
resolve link targets over the saved state.
