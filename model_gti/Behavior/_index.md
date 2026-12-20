---
type: Package
name: Behavior
---

Executable behaviour of the protection chain and the MPPT tracker. The chain is a composite of state machines on one virtual clock (`syscribe simulate`, `inject`); the numbers in the machines are the grid-profile defaults, all tagged unverified in the regulatory matrix (Analysis). Two regional variants differ only in their limits and reconnect delay.

The machines read the grid-profile values and the global-scan period as `{{Features::…}}` placeholders, so they run with `--config`. The regional TestCases write the values of their profile as numbers: a step may read a feature parameter too under `--config` (GH #609), but a step that reads the same parameter as the machine changes with it and would not notice a wrong value, so the numbers are the independent expected values. Modelling limits: continuous signals (anti-islanding perturbation, waveforms) are not modelled, grid loss is a sample with zero voltage.
