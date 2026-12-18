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
- **Validate on type** (GH #382) — unsaved buffers are validated. The open documents whose text
  differs from their file (or that have no file yet) are an overlay on the saved model. After an edit
  and a debounce (300 ms by default), the server reparses only the changed document and publishes in
  two passes. First comes the document-local pass: the findings its text decides alone (frontmatter
  YAML `E001`/`E002`, required fields `E004`, the type `E005`, the id pattern `E006`, enumerated
  values, unknown fields `W047`, body checks, …), kept with the whole-model findings last shown so
  nothing flickers. It takes a few milliseconds on a 10,000-element model. Then comes the whole-model
  pass for that document, and for every other open document whose findings changed, such as a child
  requirement whose `derivedFrom:` stops resolving when its parent's id is edited. Diagnostics carry
  the document version. The disk wins: `didSave` replaces the buffer by the saved file and reloads.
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
  - With no configuration selected, the output is exactly that of a server without the setting.
- **Go to definition** (`textDocument/definition`) — resolves the qualified
  name or stable id under the cursor to its defining file.
- **Find references** (`textDocument/references`) — every element whose
  frontmatter cross-references the element under the cursor.
- **Hover** (`textDocument/hover`) — a resolved summary (type, id, qname,
  status) for the qualified name or stable id under the cursor.
- **Workspace symbol search** (`workspace/symbol`) — find elements by name,
  id, or qualified name across the whole model.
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
  on the frontmatter: `N verifiedBy · N derivedChildren · N suspect links`.
- **Code actions** (`textDocument/codeAction`, quick fixes) — for `E310` (a
  derived Requirement with no `breakdownAdr:`), one "Set breakdownAdr: …" edit
  per accepted ADR; for `W090` (suspect link), an "Accept as reviewed" command.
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
code actions and the custom requests read the saved state.
