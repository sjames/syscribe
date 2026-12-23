//! Gherkin extraction robustness for executable scenarios (REQ-TRS-SMSCEN-001, review fixes).

use syscribe_model::sm_scen::{extract_scenarios, parse_step, vocabulary_findings, Cmd, Kw};

fn fenced(body: &str) -> String {
    format!("```gherkin\nFeature: f\n\n{body}```\n")
}

#[test]
fn a_multibyte_line_does_not_panic() {
    let doc = fenced("  Scenario: s\n    温度 is high\n    Given n is 5\n");
    let sc = extract_scenarios(&doc);
    assert_eq!(sc[0].steps.len(), 1);
    let _ = vocabulary_findings(&doc);
}

#[test]
fn background_steps_prefix_every_scenario() {
    let sc = extract_scenarios(&fenced("  Background:\n    Given n is 5\n\n  Scenario: a\n    Then n == 5\n\n  Scenario: b\n    Then n > 1\n"));
    assert_eq!(sc.len(), 2);
    assert!(sc.iter().all(|s| s.steps.len() == 2 && s.steps[0].text == "n is 5"));
}

#[test]
fn each_examples_table_has_its_own_header() {
    let sc = extract_scenarios(&fenced("  Scenario Outline: o\n    Then n == <v>\n\n    Examples:\n      | v |\n      | 0 |\n\n    Examples:\n      | v |\n      | 1 |\n"));
    let t: Vec<_> = sc.iter().map(|s| (s.title.clone(), s.steps[0].text.clone())).collect();
    assert_eq!(t, [("o [row 1]".to_string(), "n == 0".to_string()), ("o [row 2]".to_string(), "n == 1".to_string())]);
}

#[test]
fn an_escaped_pipe_is_part_of_the_cell() {
    let sc = extract_scenarios(&fenced("  Scenario Outline: o\n    Then s == '<v>'\n\n    Examples:\n      | v |\n      | a\\|b |\n"));
    assert_eq!(sc[0].steps[0].text, "s == 'a|b'");
}

#[test]
fn doc_strings_are_not_steps() {
    let sc = extract_scenarios(&fenced("  Scenario: s\n    Given n is 5\n    \"\"\"\n    Then n == 99\n    \"\"\"\n    Then n == 5\n"));
    assert_eq!(sc[0].steps.len(), 2);
}

#[test]
fn quoted_vocabulary_is_not_vocabulary() {
    assert_eq!(parse_step(Kw::Then, "s != \"x is in state y\""), Ok(Cmd::Expect("s != \"x is in state y\"".into())));
}

#[test]
fn empty_scenarios_and_outlines_without_rows_are_findings() {
    let f = vocabulary_findings(&fenced("  Scenario: empty\n\n  Scenario Outline: none\n    Then n == <v>\n"));
    assert_eq!(f.len(), 2, "{f:?}");
}

/// REQ-TRS-SMSCEN-002 (GH #635): the action step forms and what stays an expression.
#[test]
fn action_steps_parse_and_leave_expressions_alone() {
    use syscribe_model::sm_scen::RanCheck;
    let ran = |names: &[&str], check, since_start| Ok(Cmd::Ran { names: names.iter().map(|s| s.to_string()).collect(), check, since_start });
    assert_eq!(parse_step(Kw::Then, "action RingBell ran"), ran(&["RingBell"], RanCheck::Ran, false));
    assert_eq!(parse_step(Kw::Then, "action Pkg::RingBell did not run since the start"), ran(&["Pkg::RingBell"], RanCheck::NotRun, true));
    assert_eq!(parse_step(Kw::Then, "action A ran 3 times"), ran(&["A"], RanCheck::Times(3), false));
    assert_eq!(parse_step(Kw::Then, "action A ran 1 time since the start"), ran(&["A"], RanCheck::Times(1), true));
    assert_eq!(parse_step(Kw::Then, "action A ran once"), ran(&["A"], RanCheck::Times(1), false));
    assert_eq!(parse_step(Kw::Then, "action A ran twice"), ran(&["A"], RanCheck::Times(2), false));
    assert_eq!(parse_step(Kw::Then, "the actions A, B and C ran in this order"), ran(&["A", "B", "C"], RanCheck::InOrder, false));
    for bad in ["action A ran -1 times", "action A ran often", "the actions A ran in this order", "action ran", "action A B ran", "the actions A, B ran"] {
        assert!(parse_step(Kw::Then, bad).is_err(), "{bad}");
    }
    assert!(parse_step(Kw::When, "action A ran").is_err());
    assert!(parse_step(Kw::Given, "action A did not run").is_err());
    // a variable that happens to be called `action`, or a name that starts with it, is still an expression
    assert_eq!(parse_step(Kw::Then, "action == 2"), Ok(Cmd::Expect("action == 2".into())));
    assert_eq!(parse_step(Kw::Then, "action_ran == 1"), Ok(Cmd::Expect("action_ran == 1".into())));
    assert!(matches!(parse_step(Kw::Given, "action is 3"), Ok(Cmd::Set(..))));
}
