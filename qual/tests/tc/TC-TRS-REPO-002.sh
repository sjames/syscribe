tc_TRS_REPO_002() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }
    out=$("$SYSCRIBE" -m "$B/bad/model" validate 2>&1) && rc=0 || rc=$?

    _scn "a missing port on a peer-typed part is W056"
    if printf '%s' "$out" | grep -E '^\| W056' | grep -qF 'nosuchport'; then pass "W056 names nosuchport"; else fail "no W056 for sensing.nosuchport"; fi

    _scn "a missing local part is E127, never E512"
    if printf '%s' "$out" | grep -E '^\| E127' | grep -qF 'nosuchpart'; then pass "E127 names nosuchpart"; else fail "no E127 for nosuchpart.command"; fi
    if printf '%s' "$out" | grep -qE '^\| E512'; then fail "E512 reported for a local member error"; else pass "no E512"; fi

    _scn "ports owned or inherited by the peer type are accepted"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| (W056|E127)'; then fail "valid peer ports reported"; else pass "sensing.command and inherited sensing.status accepted"; fi
}
