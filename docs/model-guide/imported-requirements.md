# Imported Requirements and Overlays

Requirements written in another tool (IBM DOORS Next, Polarion, Jama, a supplier's specification) are
owned by that tool: the model must not change their text, but it still has to say things the source
knows nothing about — the variants a requirement applies to, its domain, what it is derived from, its
lifecycle status here. `ADR-SYS-OVERLAY-001` splits each imported requirement into two files so that the
source and the model never write the same file.

## Base files and overlays

A package whose `_index.md` declares `importedFrom: <label>` is an **imported package**. Every element
file in its directory subtree — the `_index.md` files included — is a read-only **base file**, written
only by an importer. The label is free text naming the source (`reqif`, `dng`, `polarion`); it is shown as
provenance and no rule depends on its value.

A base file holds only the **source-owned** fields:

| Field | Notes |
|---|---|
| `type`, `id`, `name` | `id` stays stable across re-imports |
| body | the source text |
| `extRef` | the source's identifier (`reqif:<id>` for `import-reqif`) |
| `sourceStatus` | optional, the source tool's status; no rule reads it |
| `origin` | optional `{document, importedAt}` strings; informational, never checked |
| `importedFrom` | on a package `_index.md` only |

Every other field is **local** and lives in an **overlay** (`type: Overlay`) outside the imported
subtree, by default at the same relative path under `Overlays/` (`[overlays] dir` in `.syscribe.toml`):

<!-- syscribe-example: skip reason="an Overlay only attaches to a base file in an importedFrom: package, which a single snippet cannot show; examples/reqif-overlay/ is the validated example" -->
```yaml
---
type: Overlay
overlays: REQ-IMP-001        # the base's stable id (a package: its qualified name)
baseHash: blake3:…           # the base as it was when these decisions were made
status: approved
reqClass: system
reqDomain: software
appliesWhen: FEAT-FA
---

Local notes — shown after the source text, never instead of it.
```

At load time the overlay is merged into its base, so everything downstream sees one ordinary
`Requirement`. An overlay only adds fields; setting a source-owned field in it is `E572`, and a local
field written into a base file is `E574`. When no overlay sets `status`, the merged element is `draft`.

`set`, `applies-when`, `suspect accept`, MCP `update_element` and every other writer of a local field
write the overlay (creating it, with `baseHash`, when there is none). A base file itself is refused to
every writer except an importer. When the base changes after the overlay's `baseHash` was recorded, the
overlay is **stale** (`W570`): review the local decisions against the new text, then run
`syscribe overlay accept <id>`. `syscribe overlay list` shows every overlay as `current`, `stale` or
`unbaselined` (or `dangling`/`invalid`/`duplicate` when it is not merged).

## Importing with `import-reqif`

`syscribe import-reqif <file.reqif> --into <package>` writes base files when the target package is
imported — it declares `importedFrom:`, or it does not exist yet and the import creates it with
`importedFrom: reqif`:

- each base file holds `type`, `id`, `name`, `extRef`, `origin: {document, importedAt}` (the ReqIF file
  name and an RFC 3339 UTC time) and the source text;
- a new requirement also gets a seeded overlay with `status: draft`, the `--class`/`--domain` values and
  its `baseHash`; an existing overlay is never modified or deleted;
- `--update` rewrites the whole base file from the source — no partial rewrite, and a body extended by
  hand is not kept (put local text in the overlay's notes);
- the `extRef` join that keeps ids stable looks only inside the `--into` package, so two imported
  documents with the same foreign ids never touch each other's base files;
- new ids skip every id an overlay names, even a dangling one (`next-id` does the same), so an orphaned
  overlay never attaches to an unrelated new requirement;
- a requirement of the package whose `reqif:<id>` is no longer in the document is reported as
  `missing in source`; `--prune` deletes its base file and leaves its overlay, which then raises `E570`
  so that a person decides what happens to the local decisions. `--prune` on a package that is not
  imported is refused (exit 1, nothing written).

Into an existing package without `importedFrom:`, `import-reqif` behaves as it always has (one ordinary
`Requirement` file per object, `--update` refreshing only the name and body).

## Adopting an earlier import

`syscribe import-reqif --adopt <package> [--label <label>] [--dry-run]` converts a package imported with
an earlier `import-reqif` and edited since:

- it sets `importedFrom: <label>` (default `reqif`) on the package `_index.md`;
- it moves every local field of each element file — nested `_index.md` files included — into a new
  overlay at the default location, with `baseHash` over the resulting base;
- source-owned lines and bodies are left exactly as they are;
- a body extended locally (headings or code fences) is copied whole into the overlay's local notes, and
  the file is listed, so the next full-rewrite `--update` loses nothing.

It refuses (exit 1, nothing written) when the package is already imported, when an overlay it would
create already exists (or another overlay already names that target), or when an element other than a
`Requirement` or a package carries local fields. `--dry-run` prints, per file, the fields that would move
and whether the body is copied. `--commit`/`--by` commit the files it wrote. There is no reverse command:
remove `importedFrom:` and edit the overlays back by hand (every overlay of the subtree then raises
`E571`, so the change cannot go unnoticed).

## Importer contract

Nothing in validation or in the write paths depends on which tool wrote a base file. A DNG/OSLC sync
script, a Polarion exporter or a project's own tool takes part by following five rules — it needs no
Syscribe command and computes no hash:

1. **Mark the package** with `importedFrom: <label>` on its `_index.md`.
2. **Write only source-owned fields** in each file: `type`, `id`, `name`, the body, `extRef`, and
   optionally `sourceStatus` and `origin: {document, importedAt}`. Any other field is `E574`.
3. **Keep ids stable** across re-imports: overlays are keyed by id, and a changed id leaves the old
   overlay dangling (`E570`).
4. **Never reuse an id that an overlay names**, even one whose requirement was removed: the orphaned
   overlay would silently attach to an unrelated requirement.
5. **Write nothing outside its `importedFrom:` subtree** — in particular never an overlay; overlays
   belong to the model.

`validate` checks rule 2 (`E574`), and every write to a base file is visible as `W570` on its overlay. An
outside importer runs outside Syscribe, so Syscribe's guard on base files does not apply to it.

## Annotating an imported requirement

Never edit a file under an `importedFrom:` package. Write the local fields with the CLI, which writes the
overlay:

```bash
syscribe -m model/ applies-when REQ-IMP-001 --set FEAT-FA
syscribe -m model/ set REQ-IMP-001 breakdownAdr=ADR-OEM-001    # before derivedFrom: set refuses a new E310
syscribe -m model/ set REQ-IMP-001 derivedFrom.add REQ-STK-001
syscribe -m model/ set REQ-IMP-001 status=approved
syscribe -m model/ set REQ-IMP-001 name=Mine        # refused (exit 1): change it in the source and re-import
```

Verify and satisfy an imported requirement from your own elements exactly as a native one
(`verifies: [REQ-IMP-001]`, `satisfies: [REQ-IMP-001]`). After a re-import changed its text:

```bash
syscribe -m model/ validate --deny W570             # exit 2: the overlay is stale
syscribe -m model/ overlay show REQ-IMP-001         # the overlay's fields and a diff of the source text
syscribe -m model/ overlay accept REQ-IMP-001       # after re-reviewing the local fields
```

## See also

- `syscribe help Overlay`, `syscribe template Overlay`, `syscribe help import-reqif`, `syscribe help overlay`
- `syscribe help tasks` (section "Imported requirements")
- `syscribe explain E570` … `E574`, `W570` … `W572`
- `ADR-SYS-OVERLAY-001`; spec §8.24 (format, merge semantics, codes) and §21.6 (importing)
- The worked example `examples/reqif-overlay/` — a ReqIF document, an imported package, overlays with
  `appliesWhen:` and an approved, verified and satisfied requirement
