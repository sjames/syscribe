tc_TRS_REPO_006() {
    local B="$1/TC-TRS-REPO" out rc
    _scn() { SCENARIO_NAME="$1"; printf "  ▶ %s\n" "$1"; }
    out=$("$SYSCRIBE" -m "$B/bad/model" validate 2>&1) && rc=0 || rc=$?

    _scn "an ambiguous trailing-segment reference is W514"
    local w; w=$(printf '%s' "$out" | grep -E '^\| W514' || true)
    if [ "$(printf '%s' "$w" | grep -c 'Ambiguous.md')" -eq 1 ] \
       && printf '%s' "$w" | grep -qF 'Products::Probe' && printf '%s' "$w" | grep -qF 'SensingModule::Probe'; then
        pass "one W514 on Ambiguous.md naming both candidates"
    else fail "no single W514 naming both Probe candidates"; fi
    if printf '%s' "$out" | grep -E '^\| E512' | grep -qF 'Ambiguous.md'; then fail "E512 on the ambiguous reference"; else pass "no E512 for it"; fi

    _scn "unambiguous forms are silent"
    if printf '%s' "$w" | grep -qE 'ByMount.md|ByPeerName.md'; then fail "W514 on a mount path or peer qname"; else pass "mount path and peer qname raise no W514"; fi

    _scn "the clean composition raises no W514"
    out=$("$SYSCRIBE" -m "$B/clean/model" validate 2>&1) && rc=0 || rc=$?
    if printf '%s' "$out" | grep -qE '^\| W514'; then fail "W514 on the clean hub"; else pass "no W514 on the clean hub"; fi
}
