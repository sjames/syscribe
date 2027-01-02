# Syscribe for VS Code

A thin, pure-LSP client: it spawns `syscribe lsp` over stdio and does nothing else
(`ADR-SYS-LSP-001`). Every capability — diagnostics, navigation, completion, rename — is
standard LSP served by the `syscribe` binary itself, so this extension is intentionally
small.

Open any `.md` file in a workspace containing a [Syscribe] model
(a `.syscribe.toml` and/or a `model/` directory) to get the list below. The SysML v2 text of a
submodel (`.sysml`/`.kerml` files of a `sysmlSubmodel: true` package) is served as well; see
[SysML v2 text](#sysml-v2-text) for what works there.

- **Diagnostics** — validation findings (`E***`/`W***`) on open and save, and on unsaved edits after a
  short pause: first the findings the file decides alone, then the whole model's, including those an
  edit causes in other open files (`syscribe.validateOnType`).
  Each code links to its rule in the documentation (`syscribe.docsBaseUrl`); hovering the finding
  explains the rule, its usual fix and the quick fixes on offer. A duplicate id, a missing
  `breakdownAdr:` and similar findings list the other element involved (click it to jump there);
  `I***` findings show as information, and a deprecated key (`W075`) is struck through.
- **Go to definition** / **find references** on a qualified name or stable id.
- **Hover** — resolved element summary (type, id, qname, status); on a frontmatter key, the
  field's documentation: type, whether it is required, values and the validation codes that govern it.
  On a requirement: the first lines of its text, `reqDomain`, its parents, children and satisfiers, and
  whether it is `verified`, `planned` or `uncovered` (as `syscribe coverage tree` says), with each
  verifying test's last recorded verdict.
- **Workspace symbol search** (`Ctrl+T` / `Cmd+T`) across the whole model, grouped by package
  (`containerName`) with an icon per element type; an id-identified element is listed as `<id> <name>`.
- **Trace navigation in the built-in hierarchy views** — no extra UI:
  - **Show Type Hierarchy** (context menu) on a requirement, or anywhere in its file, is the
    breakdown: supertypes are the parents its `derivedFrom:` names, subtypes its derived children.
  - **Show Call Hierarchy** (`Shift+Alt+H`) is `satisfies:`/`verifies:`: incoming calls of a requirement
    are its satisfiers and its verifying tests; outgoing calls of a test are the requirements it
    verifies, of a design element those it satisfies.
  - Custom link types that `extends` these links count too (`via <type>`); with a configuration
    selected, elements not active in it are left out.
- **Links in prose** — stable ids and qualified names in the body and in text fields (`name:`,
  `reason:`, …) are `Ctrl`/`Cmd`+click links; `REQ-X#slug` opens the cited item's line. Code fences are
  skipped, Gherkin fences are not.
- **Outline and folding** — the Outline view lists the element, its fields, the headings, a TestCase's
  Gherkin scenarios in order and a StateDef's states; the frontmatter and fenced blocks fold.
- **Completion** inside cross-reference fields (`derivedFrom:`, `verifies:`, `supertype:`, ...)
  and enum fields (`status:`, `testLevel:`, `reqDomain:`, ..., each value with its meaning);
  frontmatter field names for the element's `type:` (required first, as snippets); and, in an
  empty or `type:`-only file, a whole-element skeleton with the next free id (example references left
  as empty tab stops).
- **Rename** (`F2`) on a stable id, rewritten safely across every referencing file.
- **CodeLens / CodeAction** (lightbulb) on findings like `E310`/`W090`, and quick fixes for the
  common requirement findings: create a verifying TestCase (`W002`/`W305`), add `satisfies:`
  (`W300`), set a parent (`W005`), create a proposed ADR (`E310`), "did you mean" and create for an
  unresolved reference, fix an id or a status, rephrase with *shall* (`W001`), and the refactor
  "Create child requirement". Every fix is checked by the server before it is offered.
- **Configuration status bar** — the status-bar item shows the selected configuration
  (`syscribe.configuration`, or "whole model"); click it, or run **Syscribe: Select configuration**, to
  pick one of the model's Configurations (each shown with its validation result). **Syscribe: Validate
  all configurations** shows the result of `syscribe validate --all-configs` and writes the rows to the
  Syscribe output. A switch shows progress while diagnostics are recomputed.

[Syscribe]: https://github.com/sjames/syscribe

## SysML v2 text

In the `.sysml` and `.kerml` files of a package with `sysmlSubmodel: true` (needs `syscribe` 0.69.0 or
later):

- **Diagnostics**: every finding `validate` reports on the file, placed on the name it reports: an
  unresolved `satisfy 'REQ-…'` on that id, a finding about an element on its declaration, a parse error
  (`W541`) on its line and column. A finding that names nothing in the file sits on its first line.
  They follow a save, not each keystroke: the text is read by the SysML v2 parser as a whole file.
- **Go to definition**: from `satisfy 'REQ-…'` or `verify 'REQ-…'` to the requirement, and from a type
  or element name to its declaration, in this file or another.
- **Find references**: on a requirement's id, the SysML elements that satisfy or verify it are listed
  with the Markdown ones, each at its declaration.
- **Hover** on an id or a name, as in Markdown.
- **Completion** of requirement ids after `satisfy` and `verify`, inserted in the quotes SysML needs.

Not offered there: rename (syscribe never rewrites SysML text), quick fixes, the outline and the
frontmatter completions, which belong to Markdown elements. VS Code has no SysML language of its own, so
syntax colouring comes from a SysML extension if you install one; this extension works with or without it.

## The `syscribe` binary

This extension needs the `syscribe` CLI, built with the `lsp` subcommand, to actually run
anything. It resolves one automatically, in order:

1. **`syscribe.serverPath`**, if set — used as-is (absolute path or a name on `PATH`).
2. **`syscribe` on `PATH`**, if found.
3. Otherwise, a **managed copy** is downloaded from the [GitHub releases] of this project
   and cached in the extension's global storage, keyed by release tag and platform — so this
   only happens once per version, not on every window reload. Use `syscribe.version` to pin a
   specific release instead of always tracking `"latest"`.

[GitHub releases]: https://github.com/sjames/syscribe/releases

## Settings

| Setting | Default | Description |
|---|---|---|
| `syscribe.serverPath` | `""` (auto) | Explicit path to the `syscribe` binary. Leave empty to auto-resolve. |
| `syscribe.version` | `"latest"` | Release tag to download when auto-resolving and no `syscribe` is on `PATH`. |
| `syscribe.modelRoot` | `""` (auto) | Model root passed as `-m <path>`. Leave empty to let the server auto-discover it (`.syscribe.toml` walk-up). |
| `syscribe.validateOnType` | `true` | Validate unsaved edits as you type (after `syscribe.validateDebounceMs`). Turn off for very large models: diagnostics then follow saved content only. Read at startup: restart the server to apply (Developer: Reload Window). |
| `syscribe.validateDebounceMs` | `300` | Idle time (ms) after an edit before unsaved text is validated. Read at startup: restart the server to apply (Developer: Reload Window). |
| `syscribe.docsBaseUrl` | `https://sjames.github.io/syscribe/` | The documentation a diagnostic's code links to (`validation/rules/#<section>`). Set it to a self-hosted copy, or to the output of `mkdocs build` as a `file://` URL (then `validation/rules/index.html` is linked) for offline use; empty for no link. Read at startup: restart the server to apply. |
| `syscribe.configuration` | `""` (whole model) | The product (`Configuration` id or qualified name) to work on. Diagnostics become those of `syscribe validate --config <C>`, files of elements not active in it are greyed with a "not active in …" hint, and hover and the activation lens say whether an element is active and why. Applies at once, without a restart. |

The server also answers the command `syscribe.validateAllConfigurations` (`workspace/executeCommand`): the
rows of `syscribe validate --all-configs --json`, the worst result and the summary line. The status-bar
picker and **Syscribe: Validate all configurations** use it.

## Commands

| Command | Description |
|---|---|
| **Syscribe: Select configuration** (`syscribe.selectConfiguration`) | Pick the configuration to work on (or the whole model); sets `syscribe.configuration`. Also the status-bar item's click. |
| **Syscribe: Validate all configurations** (`syscribe.runValidateAllConfigurations`) | Validate every Configuration and show the summary; the rows go to the Syscribe output. |

## Developing this extension

1. `npm install`
2. Open this folder (`editors/vscode/`) in VS Code.
3. Press **F5** (or Run → Start Debugging). This compiles the extension and opens an
   **Extension Development Host** window with it loaded.
4. In that new window, open a folder containing a Syscribe model (e.g. the repo root, or
   `model/` itself) and open any `.md` file under it.

Set `syscribe.serverPath` to `target/debug/syscribe` or `target/release/syscribe` to use a
locally built binary (`cargo build -p syscribe` from the repo root) instead of the
auto-resolved one while iterating on the server.

### Tests

- `npm test` — fast unit tests (platform/target-mapping logic), plain Node/Mocha, no VS Code
  host required.
- `npm run test:integration` — downloads a throwaway VS Code build and runs an
  Extension-Development-Host smoke test (extension activates cleanly). Full LSP behavior
  (diagnostics, navigation, completion, rename, ...) is covered server-side by
  `crates/syscribe/tests/lsp_*.rs`, not duplicated here.

### Packaging

`npm run build:vsix` produces a `.vsix` (via `vsce package`, which esbuild-bundles
`dist/extension.js` first — `vscode-languageclient` and its dependencies are inlined, so the
shipped package carries no `node_modules`) for local sideloading or manual Marketplace upload.
