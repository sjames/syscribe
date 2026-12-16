---
type: ADR
id: ADR-SYS-OVERLAY-001
name: "Imported requirements are read-only; local fields live in a separate Overlay file merged at load time"
status: accepted
tags:
  - import
  - reqif
  - overlay
---

## Context

Requirements are often written in another tool (IBM DOORS Next, Polarion, Jama) and brought in with `import-reqif` (§21.6). The source tool owns their text. The model still has to say things the source tool knows nothing about: which product variants a requirement applies to (`appliesWhen:`), its domain, what it is derived from, its lifecycle status here, its custom links.

Today the importer writes ordinary `Requirement` files and people add those fields by editing them. That breaks in three ways:

- **Re-import and local edits fight over one file.** `import-reqif --update` has to guess which parts to rewrite. It keeps every other frontmatter field and leaves a body alone once someone has added headings or code fences to it, so a changed source text can be silently dropped.
- **Nothing stops editing the source text.** A local edit to an imported requirement's wording passes validation. The model then disagrees with the system of record and nobody is told.
- **Local decisions go stale without notice.** An `appliesWhen:` or `derivedFrom:` chosen for the old wording is not re-reviewed when the source text changes.

The same need exists for other elements the model cannot edit: `[repos]` peer elements (`ADR-SYS-REPO-001`), plugin-synthesized elements (`ADR-SYS-PLUGIN-002`) and annotated-source elements (`ADR-SYS-ANNOTATE-001`). This ADR solves it for imported requirements first, so that the mechanism can be extended to those later.

## Decision

1. **The source and the model each own their own file.** An imported requirement is split into two files:
   - the **base** file, written only by an importer and read-only to everything else;
   - an optional **overlay** file (`type: Overlay`), written by people and tools and never touched by an importer once it exists.

   At load time the walker merges each overlay into its base, so everything downstream sees one ordinary `type: Requirement` element. No new requirement type is added, so `verifies:`, `derivedFrom:`, coverage, `W002`/`W305`, the matrix, PLE projection, baselines and `achieves:` work unchanged. How the walker does this:
   - A pre-pass finds every `type: Overlay` file before any element is built.
   - It matches each overlay to its base by **exact** stable id, or exact qualified name for a package. The `Resolver` does not exist yet at that point, so there is no fuzzy or trailing-segment matching.
   - The merge works on the YAML mappings before they are deserialized into `RawFrontmatter`. A typed `RawFrontmatter` cannot tell an authored key from a defaulted one, and `E572`/`E574` and the per-field origin need exactly that.
   - It records, per merged field, whether the value came from the base, the overlay or a default.
   - It computes `baseHash` (point 5) from the base mapping before the merge.
   - It strips `overlays:` and `baseHash:` from the merged element.
   - It keeps the overlay body in its own `RawElement` slot (like `locale_docs`), and records the overlay path on the element.
   - It runs before `tagged_values::finish_walk`, `derive_pass` and `config_inherit`.
   - A dangling overlay (`E570`) or a duplicate one (`E573`) is merged into nothing and never becomes an element.

2. **An imported package is declared, not guessed.** `importedFrom: <label>` is a new `Package` field (§8.1). It is not SysMLv2: SysMLv2 has no notion of content owned by another tool. Like `foreignFormat:` and `annotationFormat:`, it is set on a package's `_index.md` and covers the whole subtree:
   - Every element file in the subtree is a base file. That includes the `_index.md` itself, so package-level local fields go in an overlay too.
   - The label is free text naming the source (`reqif`, `dng`, `polarion`). It is shown as provenance, and no rule depends on its value. An empty or non-string label is `W572`; the field is then ignored and the subtree is not imported.
   - `import-reqif --into <package>` sets the field when it creates the package. Any other importer sets it the same way (see point 11).
   - Removing `importedFrom:` makes the subtree editable again. Every overlay that targets it then raises `E571`, so the change cannot go unnoticed.

3. **Field ownership is fixed, and overlays are add-only.**
   - A base file holds only **source-owned** fields: `type`, `id`, `name`, the body, `extRef`, `sourceStatus`, and an optional informational `origin:` block (`{document, importedAt}`). A package base also holds `importedFrom`. Syscribe does not require `origin:`. It checks only its shape (a map whose two optional keys are strings) and never its values; a malformed block is `W572` and is ignored.
   - `sourceStatus` and `origin` are added to the suspect projection's excluded keys (`suspect.rs` `EXCLUDED_KEYS`). So a re-import that only re-stamps `importedAt`, or a change of source status, never raises `W090`. No rule reads either field.
   - Every other field is **local** and may appear only in the overlay. That includes `status`, `reqClass`, `reqDomain`, `appliesWhen`, `derivedFrom`, `breakdownAdr`, `refines`, `links:`, tags, safety classification, custom fields, `traceBaselines` and `amendments`. A local field in a base file is `E574`, judged on the keys actually written in the file.
   - An overlay can therefore only add fields. It can never override or remove one, and setting a source-owned field (or `importedFrom`) in an overlay is `E572`. There is no precedence rule because the two files never set the same field.
   - **`status` is local.** It is this model's lifecycle and verification state, not the source tool's. When no overlay sets it, the merge injects `status: draft` into the merged frontmatter, marked as a default. Every existing draft check (`status == "draft"`) and the required-field check `E004` then work unchanged, and an importer never has to write overlays.

4. **An overlay is keyed by its target.**
   - `overlays: <ref>` names the base element. For a requirement it is the stable id, and the overlay file is named `<id>.md`. A package has no stable id, so a package overlay names the package by its qualified name and is written as the `_index.md` of the mirrored directory under `[overlays] dir`.
   - Only a `Requirement` or `Package` base file can be overlaid in this phase. Any other target, including a `[repos]` peer element, is `E571`, with a message saying which targets phase 1 supports.
   - An overlay is not an element in its own right. It has no qualified name of its own, appears in no listing or index, and cannot be referenced.
   - It may live anywhere in the model outside an `importedFrom:` subtree (`W571` inside one). By default tools write it to `[overlays] dir` (default `Overlays/`) at the same relative path as the base. Since overlays are found by their `overlays:` field, moving an overlay file by hand changes nothing.
   - The overlay's body is **local notes**. It is shown in its own section after the source text, never replaces or joins it, and is searched by `find`. It is not part of the suspect projection, so editing local notes never raises `W090`. It **is** part of the baseline seal, because a baseline freezes everything the model says, editorial content included. The baseline manifest records the overlay path next to the base path.
   - An importer must keep ids stable across re-imports, because overlays are keyed by id. It must also never reuse an id that an overlay names, even a dangling one, or an orphaned overlay would silently attach to an unrelated requirement. `import-reqif` and `next-id` both treat ids named by overlays as taken.

5. **Syscribe hashes its own copy of the base, and a change flags the overlay for re-review.**
   - The importer writes the whole base file again from the source. There is no partial rewrite and no guessing.
   - `baseHash:` is `blake3:<hex>`, computed by `element_hash` over the base file's own mapping before the merge, with `origin` and `sourceStatus` excluded. So it covers `type`, `id`, `name`, `extRef` and the body. Unlike the suspect projection, it includes `name` and `extRef`: a renamed source requirement is something local decisions should be reviewed against. The importer computes no hash and writes none.
   - Syscribe records `baseHash` when it creates an overlay (from any write command, `import-reqif` or `--adopt`) and when `overlay accept <id|qname> | --all` refreshes it after review, the same pattern as `suspect accept`. Writing a local field to an existing overlay never refreshes `baseHash`.
   - Any later change to the base, whether from a re-import or a hand edit, makes the overlay's `baseHash` stale. That is `W570`: the local decisions were made against different text. It is draft-suppressed on the merged status.
   - An overlay written by hand without `baseHash` is *unbaselined*: silent in `validate`, like an unbaselined suspect link. `overlay list [--json]` shows every overlay as `current`, `stale` or `unbaselined`. `overlay show <id|qname>` prints its fields and, with git, a diff of the base text since it last matched `baseHash`.
   - When `import-reqif` creates a new requirement, it seeds an overlay with `status: draft`, its `--class`/`--domain` values and `baseHash`. It never modifies an existing overlay.
   - An object that has disappeared from the source document is reported as `missing in source`. `--prune` deletes its base file, which leaves its overlay dangling (`E570`) on purpose, so that a person decides what happens to the local decisions.
   - In an `importedFrom:` package, the `extRef` join that keeps ids stable covers only that package's subtree. Two imported documents with overlapping foreign ids cannot overwrite each other's base files.

6. **Read-only is enforced on every write path.** Most writers write directly to the element's file, which after the merge is the base. Two mechanisms are added:
   - **A local write target.** Each merged element carries the path its local fields are written to: the overlay, or the path where its overlay will be created. Every command that writes a local field uses it, and creates the overlay (with `baseHash`) when there is none. This covers `set`, `applies-when --set/--clear`, `suspect accept` (`traceBaselines`), `bind`, `params`, `amendment.add` and every other `set` operation, `claim`/`release` if the type ever allows them, MCP `update_element`, the guarded MCP write tools, web `PUT`/`PATCH` and LSP code actions. The result names the file it wrote. `--expect-hash` compares against the merged element's `contentHash` from `show`.
   - **A guard on base files.** An `fsio` guard (`fsio::set_guard`) refuses any write, rename or delete of a base file, or the creation of a new element file inside an `importedFrom:` subtree. It is installed for every process, and only the importer code path is exempt. A refused write exits 1 (see the exit-code decision for GH #444).
   - `set` on a source-owned field is refused with "change it in <label> and re-import". `move` of an imported element is refused. MCP `delete_element`/`move_element` and web `DELETE` of one are refused.
   - `move` of a native element rewrites references inside overlay files as well as element files, and never rewrites inside a base file. `mv.rs` `reference_edits` gains the overlay files, and its writes go through `fsio`. A reference from a base body to a moved native element is left as it is, because it belongs to the source text.
   - A text editor can still change a base file directly. Syscribe does not block that, and does not try to tell a hand edit from a re-import. An overlaid element shows the change as `W570`, and `syscribe log` (git) shows who made it.

7. **Findings go where they can be fixed.** After validation, a post-pass moves findings about an imported element to the right file:
   - A finding whose subject is source-owned content stays on the base file, and its message gains the hint "fix in <label> and re-import". The codes this covers are listed in one table in the code, starting with `E001`, `E002`, `E006`, `E012`, `E023` and `W042`.
   - Every other finding about an imported element (`W300`, `E209`, `E310`, …) is moved to its overlay when it has one, and otherwise stays on the base.
   - Draft suppression uses the merged element's status, including the injected default.
   - `W324` (amendments) runs over the **overlay** file's git history, with a projection of the overlay's local fields: a guarded status set in the overlay, followed by a later change to the overlay's local fields without an amendment, raises it. A change to source-owned content never raises `W324`; `W570` covers it.

8. **Provenance is shown.** `show`, `export-html` and the web detail panel mark an element as imported (the `importedFrom:` label, plus `origin:` when present), mark each field as coming from the base, the overlay or a default, give the overlay's path, show `stale` when `W570` applies, and render the local notes. MCP `get_element` gains `imported` (`{label, origin?}`) and `overlay` (`{path, baseHash, state}`) objects. The change is additive only, and `show` gains no new option.

9. **New validation codes, emitted only when an `importedFrom:` package or a `type: Overlay` file exists:**

   | Code | Condition |
   |---|---|
   | `E570` | An overlay has no `overlays:` field, or its target matches nothing, including a requirement pruned from the source. |
   | `E571` | An overlay's target is not a `Requirement` or `Package` base file in an `importedFrom:` package: a native element (edit it directly), another element type, or a `[repos]` peer element (not supported in phase 1). |
   | `E572` | An overlay sets a source-owned field (`type`, `id`, `name`, `extRef`, `origin`, `sourceStatus`) or `importedFrom`. The field is ignored and the rest is merged. |
   | `E573` | Two overlays name the same target. Neither is merged. |
   | `E574` | A base file carries a local field, such as `status` written into an imported file. |
   | `W570` | Stale overlay: the base changed since the overlay's `baseHash`. Review it, then run `overlay accept`. Draft-suppressed; block on it with `--deny W570`. |
   | `W571` | An overlay sits inside an `importedFrom:` subtree, where a re-import could overwrite it. |
   | `W572` | A malformed `importedFrom:` value (empty or not a string) or `origin:` block (not a map, an unknown key, a non-string value). It is ignored. |

10. **Adoption is opt-in and additive.** Models without `importedFrom:` produce no new finding, and the output of `validate` and of every command on an existing element is unchanged. For requirements already imported with today's tool, `import-reqif --adopt <package> [--label <label>]` makes the one-time switch:
    - it marks the package;
    - it moves every local field from each base into a new overlay with its `baseHash`;
    - it leaves the source-owned content as it is.

    A body that people extended locally (today's `body_is_enriched`) would be lost at the next full-rewrite `--update`. So adopt copies such a body into the overlay's local notes and lists those files. It refuses (exit 1, nothing written) if the package is already imported or an overlay it would create already exists. `--dry-run` shows the plan first. There is no reverse command; removing `importedFrom:` and editing the overlays back is a manual step.

11. **Any importer can write base files; `import-reqif` is the built-in one.** Nothing in this design depends on which tool wrote the files. A DNG/OSLC sync script, a Polarion exporter or a project's own tool takes part by following a five-rule contract:
    1. mark the package with `importedFrom: <label>`;
    2. write each file with only the source-owned fields of point 3;
    3. keep ids stable across re-imports;
    4. never reuse an id that an overlay names;
    5. never write outside its `importedFrom:` subtree.

    It needs no Syscribe command and computes no hash. `validate` checks rule 2 (`E574`), and `W570` reports the effect of every write. An outside importer is not covered by Syscribe's `fsio` guard exemption, and needs none, because it does not run inside Syscribe.

12. **Phase 1 scope.** Only `Requirement` bases (and their packages) on disk are covered. The merge is written against elements in general, so later phases can widen what an overlay may target without changing the format. Two kinds of element have no base file on disk: `[repos]` peer elements (for example `appliesWhen:` on a supplier requirement) and `foreignFormat:`/`annotationFormat:` elements, which are built in memory at load time. They need their own `baseHash` source and are left to a later phase. LSP diagnostics are published on overlay files as on any model file; overlay-specific hover and completion are out of scope.

## Rejected alternatives

- **A new `ImportedRequirement` type.** Every consumer of `Requirement` would have to be widened to accept it: `verifies:`/`E104`, `derivedFrom:`, coverage, `W002`/`W305`, the matrix, PLE projection, `achieves:`, baselines. The project has already had to widen `E104` three times for provenance sets. Merging at load time leaves all of them untouched.
- **A sidecar next to the base (`DNG-4521.overlay.md` in the imported folder).** The importer owns that folder. A re-import or `--prune` could delete or overwrite local decisions, and a reviewer cannot tell which files belong to whom.
- **Overlays that may override base fields.** That needs precedence rules, and it lets the model quietly disagree with the system of record. Add-only keeps that disagreement impossible by construction. A wrong source value is fixed at the source.
- **Read-only by path in `.syscribe.toml`.** It is less self-describing than a package declaration, it does not travel with the files, and it duplicates the `foreignFormat:`/`annotationFormat:` pattern in a weaker form.
- **An importer-written content hash (`origin.hash`) to detect edits made outside the importer.** Every importer, including outside ones, would have to reproduce Syscribe's hashing exactly, or run a Syscribe `seal` command after writing. It would also say nothing that `baseHash` doesn't: what matters is whether the base changed since the local decisions were reviewed, not who changed it. Git already records who changed it.
- **Keeping the source tool's status as `status`.** The verification and approval gates (`W300`, `W324`, baselines, `W310`) are about this model's state. A requirement approved in DOORS has still not been verified here.

## Consequences

- The meaning of `import-reqif --update` changes inside an `importedFrom:` package: it rewrites the whole base file. Outside such a package it behaves as it does today. The release notes and §21.6 have to say so.
- Writes go to two places. Most writers write to the element's file directly rather than through `syscribe_model::mutate`, so each one has to use the local write target (point 6), and the `fsio` guard is the backstop for any writer that is missed. `move` gains overlay files in its reference rewriting.
- A reviewer sees a source change as `W570` on the overlay, with a diff available from `overlay show <id>` (base text at `baseHash` from git, against the current text). That needs git, as `W096` does. Without git, the finding still fires but no diff is shown.
- New surface to cover (see the discoverability checklist): `syscribe template Overlay`, `help Overlay`, `help --search overlay`, a `tasks` entry ("annotate an imported requirement"), `explain E570`–`E574`/`W570`–`W572`, the agent guide (never edit a file under `importedFrom:`; use `set`, which goes to the overlay), the spec (§21.6 plus a new overlay section), `prompts/spec/validation.md`, `docs/validation/rules.md`, and a worked example `examples/reqif-overlay/`.
- Requirements `REQ-TRS-OVERLAY-000`..`013` (`Requirements::Overlay`) and test cases `TC-TRS-OVERLAY-*` (`Verification::Overlay`) follow from this ADR, before any implementation.
