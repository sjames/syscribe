# Changelog

All notable changes to the Syscribe VS Code extension are documented here.

## 0.3.0

- The SysML v2 text of a submodel (`sysmlSubmodel: true`) is served too: `.sysml` and `.kerml` files get
  diagnostics placed on the name a finding reports (a parse error on its line), go to definition from
  `satisfy 'REQ-…'`/`verify 'REQ-…'` to the requirement and from a type name to its declaration, find
  references from a requirement to the SysML element that satisfies it, hover, and completion of
  requirement ids after `satisfy`/`verify`. Needs `syscribe` 0.69.0 or later.
- The extension also activates in a workspace that holds `.sysml`/`.kerml` files, and a change of one on
  disk reloads the model. Diagnostics of a `.sysml` file follow a save; rename is not offered there.

## 0.2.0

- Auto-resolve the `syscribe` server binary: explicit `syscribe.serverPath` > `syscribe` on
  `PATH` > a managed copy downloaded from the [sjames/syscribe] GitHub releases and cached
  per-version in the extension's global storage. New `syscribe.version` setting pins a
  release (`"latest"` by default).
- `syscribe.serverPath` now defaults to empty (auto-resolve) instead of assuming `syscribe`
  is already on `PATH`.
- Marketplace packaging: icon, license, repository metadata, `.vscodeignore`.
- Bundled with esbuild (`dist/extension.js`) instead of shipping raw `tsc` output plus
  `node_modules` — cuts the packaged `.vsix` from 334 files / ~493 KB down to 8 files / ~94 KB.
- Activation is now bounded: a 15s timeout wraps the LSP handshake, and startup-failure
  notifications are no longer awaited (a real user ignoring the toast, or a headless host with
  no one to click it, would otherwise hang activation indefinitely). A network request timeout
  was added to the release-download path for the same reason.

[sjames/syscribe]: https://github.com/sjames/syscribe

## 0.1.0

- Initial pure-LSP client: spawns `syscribe lsp` over stdio
  (`ADR-SYS-LSP-001`). Diagnostics, go-to-definition, find-references, hover,
  workspace symbol search, completion, rename, codeLens/codeAction.
