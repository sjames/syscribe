tc_TRS_REPO_003() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }

    _scn "n2 lists a peer-typed part"
    out=$("$SYSCRIBE" -m "$B/clean/model" n2 Products::HomeHub 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qF '(no parts in scope)'; then fail "n2 still reports no parts"; else pass "n2 has parts in scope"; fi
    if printf '%s' "$out" | grep -qF 'SensorUnit' && printf '%s' "$out" | grep -qF 'repo sensing'; then pass "n2 lists SensorUnit tagged repo sensing"; else fail "n2 does not list the peer SensorUnit with its repo"; fi

    _scn "n2 JSON carries the repo"
    out=$("$SYSCRIBE" -m "$B/clean/model" n2 Products::HomeHub --format json 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '"repo": *"sensing"'; then pass "n2 JSON carries repo sensing"; else fail "n2 JSON lacks \"repo\": \"sensing\""; fi

    _scn "connectivity reaches the peer element"
    out=$("$SYSCRIBE" -m "$B/clean/model" connectivity Products::HomeHub 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qF 'featureTyped' && printf '%s' "$out" | grep -qF 'SensorUnit'; then pass "connectivity has a featureTyped edge to SensorUnit"; else fail "connectivity does not reach the peer SensorUnit"; fi
}
