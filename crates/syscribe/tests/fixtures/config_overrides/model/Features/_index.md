---
type: FeatureModel
name: Features
featureTree:
  - name: Nav
    id: FEAT-OV-NAV
  - name: Nav.Gps
    id: FEAT-OV-GPS
    mandatory: true
    parameters:
      - name: rate
        type: Integer
        range: "1..100"
  - name: Nav.Map
    id: FEAT-OV-MAP
  - name: Log
    id: FEAT-OV-LOG
    parameters:
      - name: level
        type: Integer
        range: "0..5"
  - name: Wdt
    id: FEAT-OV-WDT
    parameters:
      - name: timeoutMs
        type: Integer
        range: "10..1000"
---

`Nav` is optional, with a mandatory member `Gps` and an optional member `Map`; `Log` and `Wdt`
are optional, each with one parameter.
