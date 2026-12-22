---
type: FeatureModel
name: Features
featureTree:
  - name: Platform
    mandatory: true
    groupKind: alternative
  - name: Platform.Arm
  - name: Platform.Riscv
  - name: Sensors
    groupKind: or
    cardinality: "2"
  - name: Sensors.Imu
  - name: Sensors.Gps
  - name: Sensors.Lidar
  - name: Extras
  - name: Extras.Logging
  - name: Extras.Tracing
crossTreeConstraints:
  - feature: Extras.Tracing
    requires: [Extras.Logging]
  - feature: Platform.Riscv
    excludes: [Sensors.Lidar]
---

`Platform` is a mandatory alternative group; `Sensors` an `or` group whose `cardinality: "2"`
means exactly two; `Extras` an optional feature with optional children.
