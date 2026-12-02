tc_TRS_REPO_001() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }

    _scn "a composition with clashing peer package names is clean"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| E[0-9]+'; then fail "clean composition reported an error"; else pass "clean composition has no error"; fi
    if printf '%s' "$out" | grep -qF 'sensing/model'; then fail "a finding names a peer file"; else pass "no finding names a peer file"; fi

    _scn "a peer-internal defect is not reported by the composing model"
    if printf '%s' "$out" | grep -qF 'NoSuchThing'; then fail "peer-internal defect leaked into the composing model"; else pass "peer-internal defect stays the peer's"; fi

    _scn "a writing command refuses a peer element"
    local before; before=$(cat "$B/sensing/model/Reqs/REQ-SEN-001.md")
    "$SYSCRIBE" -m "$B/clean/model" set REQ-SEN-001 status=draft >/dev/null 2>&1 && rc=0 || rc=$?
    if [ "$rc" -ne 0 ]; then pass "set on a peer element exits non-zero"; else fail "set on a peer element succeeded"; fi
    if [ "$before" = "$(cat "$B/sensing/model/Reqs/REQ-SEN-001.md")" ]; then pass "peer file unchanged"; else fail "peer file was modified"; fi
}
