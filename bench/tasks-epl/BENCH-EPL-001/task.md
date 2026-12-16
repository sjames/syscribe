---
id: BENCH-EPL-001
domain: Embedded Device
difficulty: 3
constructs: [AttributeDef, PortDef, Part, Action]
source: "sysml/src/examples/Flashlight Example/Flashlight Example.sysml"
---

Model a handheld flashlight in its context of use: a person switches it on, it emits light, and
the light is reflected by whatever it is pointed at.

Two attribute definitions describe what is exchanged: `OnOffCmd` (the switch command) and `Light`.
They travel through two port definitions: `OnOffCmdPort`, with an outgoing attribute `onOffCmd`
typed by `OnOffCmd`, and `LightPort`, with an outgoing attribute `light` typed by `Light`.

The scene is a part `context` (no definition) containing three parts, none of them typed:

- `user`, with a port `onOffCmdPort` typed by `OnOffCmdPort`;
- `flashlight`, with a port `onOffCmdPort` typed by the conjugate of `OnOffCmdPort` and a port
  `lightPort` typed by `LightPort`;
- `reflectingSource`, with a port `lightPort` typed by the conjugate of `LightPort`.

Inside `context`, an interface connection named `userToFlashlight` connects
`user.onOffCmdPort` to `flashlight.onOffCmdPort`.

The behaviour is an action `illuminateRegion` (no definition) made of three steps:
`sendOnOffCmd`, with an output `onOffCmd` of type `OnOffCmd`; `produceDirectedLight`, with an
input `onOffCmd` and an output `light` of type `Light`; and `reflectLight`, with an input `light`
of type `Light`. A flow `onOffCmdFlow` goes from `sendOnOffCmd.onOffCmd` to
`produceDirectedLight.onOffCmd` and a flow `lightFlow` from `produceDirectedLight.light` to
`reflectLight.light`; each is also a succession, so the steps run in that order. The user performs
`illuminateRegion`, and so do the flashlight and the reflecting source.
