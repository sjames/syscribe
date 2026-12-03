tc_TRS_REPO_012() {
    local M="$1/TC-TRS-REPO/clean/model" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }

    _scn "requirement-coverage --repos adds referenced peer requirements"
    out=$("$SYSCRIBE" -m "$M" requirement-coverage --repos 2>&1) && rc=0 || rc=$?
    local l; l=$(printf '%s' "$out" | grep -F 'REQ-SEN-001' || true)
    if printf '%s' "$l" | grep -qF 'sensing' && ! printf '%s' "$l" | grep -qF 'unverified'; then pass "REQ-SEN-001 listed, repo sensing, not unverified"; else fail "REQ-SEN-001 line: $l"; fi
    if printf '%s' "$out" | grep -F 'REQ-SEN-PARENT-001' | grep -qF 'sensing'; then pass "REQ-SEN-PARENT-001 listed with repo"; else fail "REQ-SEN-PARENT-001 missing"; fi
    if printf '%s' "$out" | grep -qF 'REQ-SEN-SIL-001'; then fail "unreferenced REQ-SEN-SIL-001 listed"; else pass "unreferenced peer requirement absent"; fi

    _scn "the JSON carries the repo"
    out=$("$SYSCRIBE" -m "$M" requirement-coverage --repos --json 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '"repo": *"sensing"'; then pass "JSON carries repo sensing"; else fail "JSON lacks \"repo\": \"sensing\""; fi

    _scn "coverage --repos counts the local verification"
    out=$("$SYSCRIBE" -m "$M" coverage --repos 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qF 'REQ-SEN-001' && printf '%s' "$out" | grep -F 'REQ-SEN-001' | grep -qF 'sensing'; then pass "coverage --repos names REQ-SEN-001 with its repo"; else fail "coverage --repos misses REQ-SEN-001"; fi
    if printf '%s' "$out" | sed -n '/^## Unverified leaf/,/^## /p' | grep -qF 'REQ-SEN-001'; then fail "REQ-SEN-001 listed as unverified"; else pass "REQ-SEN-001 not unverified"; fi

    _scn "without --repos nothing changes"
    out=$("$SYSCRIBE" -m "$M" requirement-coverage 2>&1; "$SYSCRIBE" -m "$M" coverage 2>&1)
    if printf '%s' "$out" | grep -qF 'REQ-SEN'; then fail "a peer requirement appears without --repos"; else pass "no peer requirement without --repos"; fi
}
