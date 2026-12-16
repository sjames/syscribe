# next-id — next available stable ID for a prefix

## SYNOPSIS
    syscribe -m <root> next-id <id-prefix>

## DESCRIPTION
Prints the next non-colliding stable ID for a prefix (Requirement, TestCase, ADR,
and the safety/security id families), so a new element gets a unique id.

The number is one past the highest in use — by an element's `id`, or named by an overlay's
`overlays:` (ADR-SYS-OVERLAY-001), even a dangling overlay whose requirement was pruned from
its source, so a new requirement never inherits an orphaned overlay.

## EXAMPLES
    syscribe -m model/ next-id REQ-UAV-NAV
    syscribe -m model/ next-id TC-SCHED

## SEE ALSO
    template, check-ref
