---
type: Requirement
id: REQ-TRS-SYSMLV2-117
name: "export-sysml writes every string value as a correctly escaped string literal and reads back an enumeration literal's metadata"
status: draft
reqDomain: software
reqClass: derived
derivedFrom: [REQ-TRS-SYSMLV2-000]
breakdownAdr: Decisions::SysmlV2SubmodelADR
tags:
  - sysmlv2
  - export
---

`export-sysml` shall write the `value:` of an `Attribute`, an `Enumeration`, an inline feature and an
enumeration literal, and every string tagged value of a `metadata:` entry, so that the output parses
with `sysml-v2-parser` with no diagnostic and ingestion reads the same value back (GitHub #602):

1. **Expression or text.** A string `value:` shall be written unquoted, as an expression, only when it
   parses as an expression with an operator, parentheses, a qualified name or a feature chain *and*
   every bare name in it — a name not in a qualified name, not a called function, not a unit in
   `[…]` and not a keyword of the expression grammar — is the last segment of an element's qualified
   name or the `name:` of an entry of a frontmatter list (an inline feature, an enumeration literal, a
   parameter, a variable, …) in the exported model. Any other string shall be a string literal, so a
   file name such as `Cdd_Gateway.h` or a path such as `include/Cdd_Gateway.h`, which parse as a
   feature chain and a division but name nothing, is written `"Cdd_Gateway.h"`.
2. **Escapes.** A string literal shall be double-quoted with `\`, `"` and the control characters
   KerML names (newline, tab, carriage return, backspace, form feed) escaped (`\\`, `\"`, `\n`, `\t`,
   `\r`, `\b`, `\f`). A value written already quoted (`'"abc"'`) shall be the string literal of its
   text.
3. **Enumeration literal metadata.** A `values:` entry's `metadata:` shall be written as metadata
   annotations in the body of its `enum` literal (`enum on = 1 { @Tag { note = "x"; } }`) rather than
   reported as dropped.
4. **Enumeration multiplicity.** The multiplicity of an `Enumeration` usage shall be written before
   its typing (`enum modes [0..2] : Mode;`), the spelling `sysml-v2-parser` 0.62.0 reads.

The `@Syscribe…` annotation channels keep their single-quoted values, which ingestion reads as
written.
