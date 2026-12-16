---
type: Action
name: takePicture
subActions:
  - name: focus
    typedBy: PictureTaking::Focus
    multiplicity: '1'
  - name: shoot
    typedBy: PictureTaking::Shoot
    multiplicity: '1'
flowConnections:
  - from: focus.xrsl
    to: shoot.xsf
    item: Exposure
successionConnections:
  - after: focus
    before: shoot
---

Taking a picture: focus, then shoot.
