---
type: Requirement
id: REQ-TRS-VARVAL-009
name: "validate checks a bound value against its data type in every stored Configuration"
status: draft
reqDomain: software
reqClass: system
verificationMethod: test
derivedFrom: [REQ-TRS-VARVAL-001]
breakdownAdr: ADR-SYS-VARVAL-001
tags:
  - variability
---

`validate` without `--config` shall check every value bound to a feature parameter
(`REQ-TRS-VARVAL-004`) against the data type of its feature in each stored `Configuration`, and
report a violation once per value naming the Configurations and their values (GH #625).

1. {#value} **Value.** For each stored Configuration the value is the parameter's effective value
   there: the binding, else the fixed value, else the derived value, else the default.
2. {#checks} **Checks.** The value is checked as a literal written in its place is: the range,
   converted to the type's unit, and the pattern of the feature's effective type and of the entry
   (`E682`), the literals of an enumeration type (`E684`), and an `AttributeDef` default against its
   own type (`E681`).
3. {#skip} **Skipped.** A Configuration in which the element or entry is not active (its own or an
   enclosing entry's `appliesWhen:`, or a package condition), in which the parameter's feature is
   not selected, or at whose `bindingStage:` the parameter is still open (`REQ-TRS-BT-043`)
   checks nothing; nor does one in which the parameter has no value (`E243`/`W245` report that).
4. {#message} **Message.** The finding is reported on the owner's file and names the placeholder,
   the value and the Configurations that give it, for example
   `… is bound to {{Features::Radio.channel}}, which is 150 in CONF-DEMO-002, outside the range [1, 100] of Types::Channel`;
   Configurations that give the same value share one finding.
5. {#lens} **One finding per lens.** `validate --config` and `validate --all-configs` name the
   Configuration in the same form and report the violation once, not once from the base check and
   again from the substituted projection.
