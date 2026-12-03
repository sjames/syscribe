tc_TRS_REPO_007() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }

    _scn "check-ref resolves a peer item anchor"
    out=$("$SYSCRIBE" -m "$B/clean/model" check-ref 'REQ-SEN-001#report-temp' 2>&1) && rc=0 || rc=$?
    if [ "$rc" -eq 0 ] && printf '%s' "$out" | grep -q '^resolved' && printf '%s' "$out" | grep -qF 'sensing'; then pass "REQ-SEN-001#report-temp resolves in repo sensing"; else fail "check-ref peer anchor (rc=$rc): $out"; fi

    _scn "check-ref refuses a missing peer item"
    out=$("$SYSCRIBE" -m "$B/clean/model" check-ref 'REQ-SEN-001#no-such-item' 2>&1) && rc=0 || rc=$?
    if [ "$rc" -eq 1 ] && printf '%s' "$out" | grep -qF 'report-temp'; then pass "missing anchor exits 1 listing report-temp"; else fail "missing peer anchor (rc=$rc): $out"; fi

    _scn "a local citation of a missing peer item is W092"
    out=$("$SYSCRIBE" -m "$B/bad/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -E '^\| W092' | grep -F 'REQ-BAD-002' | grep -qF 'no-such-item'; then pass "W092 on REQ-BAD-002"; else fail "no W092 for the missing peer item"; fi
    if printf '%s' "$out" | grep -qF 'sensing/model'; then fail "a finding names a peer file"; else pass "no finding on a peer file"; fi

    _scn "a resolving peer citation is silent"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| W092'; then fail "W092 on the clean hub"; else pass "no W092 on the clean hub"; fi
}
