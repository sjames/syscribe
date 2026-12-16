---
id: BENCH-EPL-002
domain: Photography Technique
difficulty: 2
constructs: [PartDef, ActionDef, Action, Part]
source: "sysml/src/examples/Camera Example/Camera.sysml"
---

Model how a camera takes a picture, keeping the activity separate from the camera's structure.

Put the activity in a package `PictureTaking`. It has an `Exposure` part definition, the thing
passed between the two steps of taking a picture. An action definition `Focus` has an output
parameter `xrsl` of type `Exposure`; an action definition `Shoot` has an input parameter `xsf` of
type `Exposure`. The action `takePicture` (no definition) consists of the step `focus`, typed by
`Focus`, followed by the step `shoot`, typed by `Shoot`, with a flow of `Exposure` from
`focus.xrsl` to `shoot.xsf`.

Outside that package, define a `Camera` part definition. It performs an action `takePicture`, with
multiplicity `*`, that subsets `PictureTaking::takePicture`. The camera has two parts, neither of
them typed: `focusingSubsystem`, which performs the `focus` step of `takePicture`, and
`imagingSubsystem`, which performs the `shoot` step.
