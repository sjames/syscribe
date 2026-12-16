Write the reusable vocabulary from which road-vehicle models will be built. Only kinds of things are needed, no concrete vehicles yet; keep them together as the vehicle definitions library.

Kinds of component: a vehicle, which has a mass (an ISQ mass value); a transmission and an axle assembly, neither described further for now; an axle, with a left mounting point and a right mounting point, each of which is an axle mount IF; a wheel, with a hub that is a wheel hub IF; and a lugbolt, which has a tightening torque (an ISQ torque value).

Kinds of interaction point, each carrying a single torque given as an ISQ torque value: the drive IF, through which drive torque comes in; the axle mount IF, through which transferred torque goes out; and the wheel hub IF, through which applied torque comes in.

Finally, mounting is the reusable description of how a wheel is mounted on an axle. It has two ends, an axle mount that is an axle mount IF and a hub that is a wheel hub IF, and torque flows from the axle mount's transferred torque to the hub's applied torque.
