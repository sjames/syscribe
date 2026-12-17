# who-verifies — which test cases cover a requirement

## SYNOPSIS
    syscribe -m <root> who-verifies <req-id> [--config <C>]

## DESCRIPTION
Lists the TestCases that verify a requirement, with their test level, Gherkin
scenario count, and status.

A requirement with `budgetChecks:` also gets a **Budget analysis** line: whether
the budget roll-up verifies it (`verificationMethod: analysis` and every check
passes, REQ-TRS-BUD-007) — budget analysis, not a TestCase — and each check with
its utilisation, limit and result.

Evidence status: this command lists every TestCase that links to the requirement
whatever its status (draft, approved, active, retired). `audit` and `matrix`
count non-draft TestCases; `verification-depth` and `behavioral-coverage` count only `active`
ones, so a requirement can be listed here and still read as unverified there.

## OPTIONS
    --config <C>    Configuration lens (REQ-TRS-PROJ-001): answer over only the
                    elements active in configuration C (a stored Configuration
                    id/qname or an ad-hoc 'Features::A,Features::B' set).
                    Inactive elements are omitted; if the start element itself
                    is inactive in C the command exits 1 naming it.

## EXAMPLES
    syscribe -m model/ who-verifies REQ-UAV-SAFE-001

## SEE ALSO
    trace, verification-depth, why
