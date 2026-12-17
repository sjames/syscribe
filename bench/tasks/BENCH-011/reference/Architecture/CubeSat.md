---
type: PartDef
name: CubeSat
status: draft
features:
  - name: totalMass
    typedBy: ScalarValues::Real
    value: 4
    unit: kg
  - name: array
    type: Part
    typedBy: Architecture::SolarArray
  - name: battery
    type: Part
    typedBy: Architecture::Battery
  - name: pcdu
    type: Part
    typedBy: Architecture::PowerUnit
  - name: obc
    type: Part
    typedBy: Architecture::FlightComputer
  - name: wheels
    type: Part
    typedBy: Architecture::ReactionWheel
    multiplicity: '3'
  - name: sunSensor
    type: Part
    typedBy: Architecture::SunSensor
connections:
  - from: array.powerOut
    to: pcdu.solarIn
  - from: pcdu.batteryIo
    to: battery.powerIo
  - from: pcdu.busOut
    to: obc.powerIn
  - from: pcdu.busOut
    to: wheels.powerIn
  - from: obc.dataBus
    to: wheels.dataIn
  - from: sunSensor.dataOut
    to: obc.dataBus
exhibitsStates:
  - Behaviour::SatelliteModes
---

The 3U CubeSat.
