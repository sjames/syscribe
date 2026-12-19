---
type: Package
name: ValueReferences
---

Requirements for referencing a named attribute value from prose and TestCase scenarios
instead of copying the number (GH #452): the `{{Elem.attr}}` syntax and its rendering,
the `E331` check, the copied-value (`W095`) and stale-copy (`W096`) findings, and the
`refs Elem.attr` listing.

The knockout screen (GH #585, `ADR-SYS-KNOCKOUT-001`) asks the converse question of a
value: which in-process checks notice when it changes. Its subjects, probes, detectors,
grades, record, the `W333` warning and its readers are specified here too.
