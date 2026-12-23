---
type: Package
name: UserTypes
---

Requirements for user-defined element types (`[types.<Name>]` in `.syscribe.toml`, GH #637).
All derive from `REQ-TRS-USERTYPE-000` and are governed by `ADR-SYS-USERTYPE-001`
(`Decisions::UserTypesADR`). The scope covers declaring a type with its identity, fields,
lifecycle and admissible links; checking elements of a declared type; the authoring, reading and
discovery surfaces a declared type gets; the SysML v2 export mapping; and migration when a
declaration changes.

The member requirements are listed by `syscribe show Requirements::UserTypes` (generated from
this directory — not maintained here).
