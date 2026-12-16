We integrate stationary storage batteries and are comparing two lithium-ion cell chemistries.

A cell in general is abstract: it is always some specific chemistry, and every cell has a nominal voltage and a capacity. There are two kinds. The LFP cell (lithium iron phosphate) has a nominal voltage of 3.2 V and a capacity of 100 Ah. The NMC cell (nickel manganese cobalt) has 3.7 V and 60 Ah.

The battery pack delivers a usable energy of 20 kWh from 4 battery modules. Each battery module has a series count of 16: its cells are 16 LFP cells in series, and it has one thermal pad between the cells and the cooling plate, with a conductivity of 3 W/(m*K).

REQ-BATT-001 (pack energy): the pack shall store at least 20 kWh of usable energy. It is broken down into REQ-BATT-002 (module voltage): each module shall have a nominal voltage of 51.2 V, which the battery module is responsible for. The breakdown rests on the accepted decision ADR-BATT-001 (use LFP cells in 16-cell modules): either chemistry meets the energy target, so we chose LFP, 16 in series per module, four modules per pack.

Test case TC-BATT-001 (module open-circuit voltage), at test level L2, checks REQ-BATT-002: a charged module at rest shows an open-circuit voltage of 51.2 V.
