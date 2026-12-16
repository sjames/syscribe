---
type: Requirement
id: REQ-TRS-OVERLAY-013
name: "The imported-package and overlay feature shall be discoverable from the tool and documented"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-OVERLAY-000]
breakdownAdr: ADR-SYS-OVERLAY-001
tags:
  - overlay
  - import
---

The feature **shall** ship with:

- `syscribe template Overlay` and `syscribe help Overlay` (fields, the source-owned/local
  split, codes);
- `help --search overlay` and `help --search imported` hits, and a `help tasks` entry
  "annotate an imported requirement";
- `syscribe explain` for `E570`–`E574` and `W570`–`W572`;
- rows for every new code in `prompts/spec/validation.md` and `docs/validation/rules.md`;
- agent guidance (the authoring prompt and the model guide) saying never to edit a file under
  an `importedFrom:` package and to use `set`, which writes the overlay;
- the spec: `importedFrom:` in the `Package` fields, a new overlay section, the importer
  contract, and the changed `import-reqif` behaviour in §21.6;
- a worked example `examples/reqif-overlay/` that validates clean.

**Acceptance criteria:** the catalogue tests (`catalogue_tests`, `validation_docs_catalogue`) pass with the new codes; `help Overlay`,
`template Overlay` and `explain W570` print non-empty output; the example validates with exit 0.
