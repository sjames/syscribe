---
type: Requirement
id: REQ-TRS-USERTYPE-002
name: "A declared type shall be id-identified when it declares an idPrefix and name-identified otherwise, with ids checked, allocated and resolved like built-in ids"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-USERTYPE-000]
breakdownAdr: ADR-SYS-USERTYPE-001
tags:
  - user-types
---

When a declared type sets `idPrefix: P`, an element of that type **shall** require `id:` and
`name:` (absent: `E004`), its `id` **shall** match `^P(-[A-Z0-9]{2,12})*-[0-9]{3,8}$` with the
digit cap of `[ids] max_digits` (mismatch: `E006`), and a duplicate id **shall** raise `E101`.
`next-id P-<AREA>` (with `--reserve`/`--release`), `check-ref` and every reference field
**shall** resolve and allocate these ids as they do for `REQ-*`.

`[ids.prefixes]` **shall** accept an id-identified declared type as a key, adding prefixes to it,
instead of raising `W046`.

When a declared type has no `idPrefix`, the file stem **shall** be its identity segment, checked
by `W042`, and the element **shall** resolve by qualified name.

**Acceptance criteria:** `HAB-001` validates; `HAB-1` raises `E006`; two `HAB-001` files raise
`E101`; `next-id HAB-RUN` returns `HAB-RUN-001` in an empty model; `[ids.prefixes] Habit =
["HB"]` makes `HB-001` valid with no `W046`; `People/Ana.md` of a name-identified type resolves as
`People::Ana`.
