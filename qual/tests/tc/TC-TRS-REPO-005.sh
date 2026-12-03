tc_TRS_REPO_005() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }
    _on() { printf '%s' "$out" | grep -E "^\| $1 " | grep -qF "$2"; }

    _scn "wrong peer targets raise the local codes"
    out=$("$SYSCRIBE" -m "$B/bad/model" validate 2>&1) && rc=0 || rc=$?
    for pair in "E104 TC-BAD-001" "E129 TC-BAD-001" "E105 REQ-BAD-001" "W303 REQ-BAD-002" \
                "E312 HomeHub" "E313 HomeHub" "E315 HomeHub"; do
        set -- $pair
        if _on "$1" "$2"; then pass "$1 on $2"; else fail "$1 missing on $2"; fi
    done
    if _on E311 "does not resolve to an ADR"; then pass "E311 (not an ADR) on REQ-BAD-001"; else fail "E311 'does not resolve to an ADR' missing"; fi
    if _on E316 "not a Requirement"; then pass "E316 (not a Requirement) on Monitor"; else fail "E316 'not a Requirement' missing"; fi
    if printf '%s' "$out" | grep -qF 'sensing/model'; then fail "a finding names a peer file"; else pass "every finding is on a local file"; fi

    _scn "valid peer targets raise no false error"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| E31[1-6]'; then fail "false E311–E316 on the clean hub"; else pass "no E311–E316 on the clean hub"; fi
}
