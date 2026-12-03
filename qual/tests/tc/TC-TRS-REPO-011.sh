tc_TRS_REPO_011() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }
    _on() { printf '%s' "$out" | grep -E "^\| $1 " | grep -qF "$2"; }
    out=$("$SYSCRIBE" -m "$B/bad/model" validate 2>&1) && rc=0 || rc=$?

    _scn "a satisfying part with no level is E843"
    if _on E843 NoSil.md; then pass "E843 on NoSil"; else fail "no E843 on NoSil"; fi

    _scn "a lower level without breakdownAdr is W808"
    if _on W808 LowSil.md; then pass "W808 on LowSil"; else fail "no W808 on LowSil"; fi

    _scn "a derived requirement with no level is E842"
    if _on E842 REQ-BAD-003; then pass "E842 on REQ-BAD-003"; else fail "no E842 on REQ-BAD-003"; fi
    if printf '%s' "$out" | grep -qF 'sensing/model'; then fail "a finding names a peer file"; else pass "no finding on a peer file"; fi

    _scn "the clean hub raises none"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| (E841|E842|E843|W808) '; then fail "integrity finding on the clean hub"; else pass "no integrity finding on the clean hub"; fi
}
