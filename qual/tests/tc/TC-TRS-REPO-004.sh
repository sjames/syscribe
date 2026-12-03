tc_TRS_REPO_004() {
    local M="$1/TC-TRS-REPO/clean/model" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }

    _scn "check-ref resolves a peer stable id and a mount path"
    for r in REQ-SEN-001 Sensing::SensorUnit; do
        out=$("$SYSCRIBE" -m "$M" check-ref "$r" 2>&1) && rc=0 || rc=$?
        if [ "$rc" -eq 0 ] && ! printf '%s' "$out" | grep -qF 'unresolved' && printf '%s' "$out" | grep -qF 'sensing'; then pass "check-ref $r resolves in repo sensing"; else fail "check-ref $r: $out"; fi
    done

    _scn "show prints a peer element"
    out=$("$SYSCRIBE" -m "$M" show REQ-SEN-001 2>&1) && rc=0 || rc=$?
    if [ "$rc" -eq 0 ] && printf '%s' "$out" | grep -qF 'Sense temperature' && printf '%s' "$out" | grep -qF 'sensing'; then pass "show prints the peer requirement and its repo"; else fail "show REQ-SEN-001 failed"; fi

    _scn "links shows the type of a peer target"
    out=$("$SYSCRIBE" -m "$M" links Products::HomeHub 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -F 'Sensing::SensorUnit' | grep -qF '(unresolved)'; then fail "links still shows (unresolved)"; else pass "links no longer shows (unresolved)"; fi
    if printf '%s' "$out" | grep -F 'Sensing::SensorUnit' | grep -qF 'PartDef'; then pass "links shows PartDef for the peer target"; else fail "links does not show the peer target's type"; fi

    _scn "find includes peer elements; list only with --repos"
    out=$("$SYSCRIBE" -m "$M" find SensorUnit 2>&1) && rc=0 || rc=$?
    if ! printf '%s' "$out" | grep -qF 'No matches' && printf '%s' "$out" | grep -F 'SensorUnit' | grep -qF 'sensing'; then pass "find lists the peer SensorUnit with its repo"; else fail "find misses the peer SensorUnit"; fi
    out=$("$SYSCRIBE" -m "$M" list PartDef 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qF '| Board |'; then fail "list without --repos includes the peer Board"; else pass "list stays local"; fi
    out=$("$SYSCRIBE" -m "$M" list PartDef --repos 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -F '| Board |' | grep -qF 'sensing'; then pass "list --repos includes the peer Board"; else fail "list --repos misses the peer Board"; fi

    _scn "who-verifies, trace and impact accept a peer root"
    for c in who-verifies trace impact; do
        out=$("$SYSCRIBE" -m "$M" $c REQ-SEN-001 2>&1) && rc=0 || rc=$?
        if [ "$rc" -eq 0 ] && printf '%s' "$out" | grep -qF 'TC-HUB-001'; then pass "$c REQ-SEN-001 names TC-HUB-001"; else fail "$c REQ-SEN-001 (rc=$rc) does not name TC-HUB-001"; fi
    done
}
