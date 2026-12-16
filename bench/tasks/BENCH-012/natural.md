Our four-arm urban intersection gets a new intersection controller; it has 8 vehicle and 8 pedestrian signal heads, 4 side-road loop detectors, 8 push buttons and a preemption receiver (range 500 m). A signal head in general is abstract: it takes an integer aspect command on its command input; lamp power 12 W. A vehicle signal head is a kind of signal head with lens diameter 300 mm; a pedestrian signal head is a kind that has a countdown.

The controller's vehicle command output drives all vehicle heads, its pedestrian command output all pedestrian heads. Loops and buttons report presence from their detection output into the controller's loop and button input. The receiver's preempt output sends the integer approach to the controller's preempt input. Controller: min green 7 s, all red 2 s, ped clearance 12 s.

The phase cycle starts in main green; a ped call moves it to all red; clearance elapsed moves all red to side green, and side green back to main green. A preempt request moves main or side green to preempted; preempt cleared returns to main green.

REQ-ISC-001 (safe phase sequencing): greens never conflict. Accepted ADR-ISC-001 (fixed all-red interval with receiver-based preemption) breaks it into REQ-ISC-002 (all-red interval), 2 s all-red at every phase change, met by the controller; REQ-ISC-003 (preemption range), emergency vehicles detected 500 m before the stop line, met by the receiver.

Test TC-ISC-001 (all-red timing), level L2, checks REQ-ISC-002: a ped call in main green gives 2 s all red first. TC-ISC-002 (preemption at 500 m), level L3, checks REQ-ISC-003: preemption begins 500 m out. TC-ISC-003 (conflict monitor), level L4, checks REQ-ISC-001: 10000 random phase requests yield no conflicting greens.
