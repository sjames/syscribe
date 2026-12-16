---
id: BENCH-002
domain: Photography Technique
difficulty: 1
constructs: [PartDef, Requirement]
---

A camera maker wants to capture the exposure triangle of its entry-level body.

Define a `CameraBody` part definition made of two parts: `lens`, typed by a `Lens` part
definition, and `exposure`, typed by an `ExposureController` part definition.

The `Lens` part definition has a Real attribute `focalLength` of 50 mm.

The `ExposureController` part definition holds the three exposure settings: a Real attribute
`aperture` with the f-number 2.8 (no unit), a Real attribute `shutterSpeed` of 0.008 s, and an
Integer attribute `isoSetting` of 400.

One requirement applies, `REQ-PHOTO-001` ("Default exposure"): out of the box the camera shall
expose at f/2.8, 1/125 s and ISO 400. The `ExposureController` part definition satisfies
`REQ-PHOTO-001`.
