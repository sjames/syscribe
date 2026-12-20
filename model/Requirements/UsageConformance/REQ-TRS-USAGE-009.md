---
type: Requirement
id: REQ-TRS-USAGE-009
name: "A usage marked complete gives a value for every mandatory attribute it inherits"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-USAGE-001]
breakdownAdr: ADR-SYS-USAGE-001
tags:
  - format
---

A usage marked complete, or one in a package marked complete, shall give a value for every
attribute it inherits whose effective lower bound is at least 1 (`ADR-SYS-USAGE-001` rule 8,
question 5).

1. {#how} **Where it is given.** A value may be given by a redefining entry or usage element, by a
   `value:` or `default:` along the redefinition chain, or by the type's `default:`.
2. {#finding} **Finding.** Each such usage with a missing value is one warning `W685`, listing
   every missing attribute.
3. {#entries} **Inline entries.** Each inline part, item or port entry of such a usage (a `features:`
   entry of kind `Part`, `Item` or `Port`, or typed by a part, item or port definition, at any depth)
   shall give a value for every attribute of its effective type whose effective lower bound is at
   least 1, under the same rules: by a nested entry of that name or one redefining it, along the
   redefinition chain, or by the type's `default:`. A missing one is listed in the usage's `W685`,
   named by its path in the usage (`rx.id`) (GitHub #614).
4. {#optin} **Opt-in.** A usage that is not marked complete raises nothing. SysML v2 does not make
   an omitted mandatory feature an error.
