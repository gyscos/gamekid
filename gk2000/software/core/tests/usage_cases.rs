//! Runs the shared cases of `usage-cases.json` (also run by the console's tests).

use std::collections::BTreeMap;

use gamekid_core::{Document, Play, PlayerId, Standing, standings};
use serde::Deserialize;

const TOLERANCE: f64 = 0.001;

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    config: Document,
    segments: Vec<Play>,
    now: f64,
    expected: BTreeMap<PlayerId, Standing>,
}

fn is_close(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() <= TOLERANCE,
        (None, None) => true,
        _ => false,
    }
}

fn matches(actual: &Standing, expected: &Standing) -> bool {
    actual.availability == expected.availability
        && is_close(Some(actual.today_s), Some(expected.today_s))
        && is_close(Some(actual.session_s), Some(expected.session_s))
        && is_close(actual.left_s, expected.left_s)
        && is_close(actual.session_left_s, expected.session_left_s)
        && is_close(actual.day_left_s, expected.day_left_s)
        && is_close(actual.back_at, expected.back_at)
}

#[test]
fn shared_usage_cases() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/usage-cases.json")).unwrap();
    let cases: Cases = serde_json::from_str(&text).unwrap();
    assert!(!cases.cases.is_empty());
    let mut failures = Vec::new();
    for case in &cases.cases {
        assert!(case.config.problems().is_empty(), "{}: invalid config", case.name);
        let actual = standings(&case.config, &case.segments, case.now).unwrap();
        assert_eq!(actual.keys().collect::<Vec<_>>(), case.expected.keys().collect::<Vec<_>>(), "{}", case.name);
        for (player, expected) in &case.expected {
            let actual = &actual[player];
            if !matches(actual, expected) {
                failures.push(format!("{} / {player}:\n  expected {expected:?}\n  actual   {actual:?}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "{} failing:\n{}", failures.len(), failures.join("\n"));
}
