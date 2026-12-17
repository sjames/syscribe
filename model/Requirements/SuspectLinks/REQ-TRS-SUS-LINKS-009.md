---
type: Requirement
id: REQ-TRS-SUS-LINKS-009
name: "Baselines of elements without a file of their own live on their anchor package"
status: draft
reqDomain: software
reqClass: system
derivedFrom: [REQ-TRS-SUS-LINKS-000]
breakdownAdr: Decisions::SuspectLinksADR
tags:
  - traceability
  - suspect-links
---

Some elements have no `.md` file of their own: the elements a `foreignFormat:` plugin
emits (`ADR-SYS-PLUGIN-002`), the elements of an `annotationFormat:` package
(`ADR-SYS-ANNOTATE-001`) and the elements read from the `.sysml`/`.kerml` files of a
`sysmlSubmodel: true` package (`ADR-SYS-SYSMLV2-001`). The suspect-link baselines of such
an element shall be stored on the **anchor** — the package `_index.md` that declares the
plugin, the annotation format or the submodel — in the map `elementBaselines:`, keyed by
the element's qualified name, each value a map of the same shape as `traceBaselines:`
(REQ-TRS-SUS-LINKS-001) (GH #573):

```yaml
elementBaselines:
  "Interfaces::com::example::car::media::MediaItem":
    "Interfaces/com/example/car/media/MediaItem.aidl#MediaItem": "blake3:9f2a3c1d…"
```

- `suspect accept <element> <target>`, `--all` and `--all-unbaselined` shall write the
  baseline of such an element there, for every kind of target, code symbols
  (`path#symbol`) included. `--all-unbaselined` never overwrites an existing entry.
- `validate` (`W090`) and `suspect list` shall read it there; the MCP `suspect_list` and
  `suspect_accept` tools shall do the same. An element's own `traceBaselines:` (if its
  source format carries one) is still read for a key the anchor has no entry for.
- The anchor's own `traceBaselines:` holds the baselines of the anchor's own links only. A
  key there that is really a link target of one of its elements (written by an earlier
  release) is not read for that element: the element's link is unbaselined until it is
  accepted again.
- The `FeatureDef`s a `type: FeatureModel` sheet's `featureTree:` explodes into (§9.6a) have the
  same problem — they carry the sheet's file but no frontmatter of their own in it — and are
  handled the same way, with the sheet as their anchor.
- `elementBaselines:` on any element other than such an anchor (the `_index.md` of one of the
  three package kinds, or a `FeatureModel` sheet with `featureTree:`) is an unrecognized
  field, `W047`.
- An `elementBaselines:` entry keyed by a qualified name that is not an element without a
  file of its own under that anchor (it was renamed or removed) is warning `W097`.
- `elementBaselines:` is excluded from the suspect projection (REQ-TRS-SUS-LINKS-002), so
  accepting a link never makes links to the anchor suspect.
- Rows of an FMEA/TARA sheet are not affected: their links still cannot be baselined.
