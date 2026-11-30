//! Answer checking and session scoring (port of the reference `exam-scorer`).

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use uuid::Uuid;

use crate::models::Question;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreSummary {
    pub total: usize,
    pub correct: usize,
    pub wrong: usize,
    pub unattempted: usize,
    pub percent: u32,
}

/// Trim, collapse inner whitespace, lowercase.
pub fn normalize_text_answer(val: &str) -> String {
    val.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// True when the answer holds at least one non-blank string.
pub fn is_attempted(answer: &Value) -> bool {
    match answer {
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(items) => items
            .iter()
            .any(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())),
        _ => false,
    }
}

fn strings(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s.as_str()],
        Value::Array(items) => items.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

pub fn is_correct(question: &Question, user: &Value) -> bool {
    if !is_attempted(user) {
        return false;
    }
    let choice_based = question.choices.as_ref().is_some_and(|c| !c.is_empty())
        && question.question_type != "fill_in_blank";

    if !choice_based {
        let user_text = match user {
            Value::String(s) => s.as_str(),
            Value::Array(a) if a.len() == 1 => match a[0].as_str() {
                Some(s) => s,
                None => return false,
            },
            _ => return false,
        };
        let user_norm = normalize_text_answer(user_text);
        if user_norm.is_empty() {
            return false;
        }
        return strings(&question.answer)
            .iter()
            .any(|variant| normalize_text_answer(variant) == user_norm);
    }

    match &question.answer {
        Value::Array(_) => {
            let expected: HashSet<&str> = strings(&question.answer).into_iter().collect();
            let actual: HashSet<&str> = strings(user).into_iter().collect();
            expected == actual
        }
        expected => user == expected,
    }
}

pub fn score_session(questions: &[Question], answers: &HashMap<Uuid, Value>) -> ScoreSummary {
    let (mut correct, mut wrong, mut unattempted) = (0, 0, 0);
    for q in questions {
        match answers.get(&q.id) {
            Some(a) if is_attempted(a) => {
                if is_correct(q, a) {
                    correct += 1;
                } else {
                    wrong += 1;
                }
            }
            _ => unattempted += 1,
        }
    }
    let total = questions.len();
    let percent = if total > 0 {
        (correct as f64 / total as f64 * 100.0).round() as u32
    } else {
        0
    };
    ScoreSummary {
        total,
        correct,
        wrong,
        unattempted,
        percent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn q(id: u128, qtype: &str, choices: Option<Vec<&str>>, answer: Value) -> Question {
        Question {
            id: Uuid::from_u128(id),
            bank_id: Uuid::nil(),
            r#type: "default".into(),
            question_type: qtype.into(),
            difficulty: "1".into(),
            chapter: None,
            question: format!("Q{id}"),
            image_url: None,
            choices: choices.map(|c| c.into_iter().map(String::from).collect()),
            answer,
            explanation: None,
            position: id as i32,
        }
    }

    fn single() -> Question {
        q(1, "single", Some(vec!["3", "4", "5"]), json!("4"))
    }
    fn multi() -> Question {
        q(
            2,
            "multiple",
            Some(vec!["2", "3", "4", "6"]),
            json!(["2", "3"]),
        )
    }

    #[test]
    fn normalizes_text() {
        assert_eq!(
            normalize_text_answer("  Hello   WORLD \t\n "),
            "hello world"
        );
        assert_eq!(normalize_text_answer("Tokyo"), "tokyo");
        assert_eq!(normalize_text_answer("   "), "");
    }

    #[test]
    fn attempted_rules() {
        for blank in [
            json!(null),
            json!(""),
            json!([]),
            json!("   "),
            json!("\t\n  "),
            json!(["   "]),
            json!([" ", "\t\n"]),
        ] {
            assert!(!is_attempted(&blank), "{blank}");
        }
        for filled in [
            json!("4"),
            json!(["2"]),
            json!(["2", "3"]),
            json!(["   ", "a"]),
        ] {
            assert!(is_attempted(&filled), "{filled}");
        }
    }

    #[test]
    fn single_choice_exact() {
        let s = single();
        assert!(is_correct(&s, &json!("4")));
        assert!(!is_correct(&s, &json!("3")));
        assert!(!is_correct(&s, &json!(null)));
        assert!(!is_correct(&s, &json!("")));
        // choice answers are compared exactly, no normalisation
        assert!(!is_correct(&s, &json!(" 4 ")));
        let tokyo = q(3, "single", Some(vec!["Tokyo", "Osaka"]), json!("Tokyo"));
        assert!(!is_correct(&tokyo, &json!("tokyo")));
        assert!(!is_correct(&tokyo, &json!("  Tokyo  ")));
    }

    #[test]
    fn multiple_choice_as_sets() {
        let m = multi();
        assert!(is_correct(&m, &json!(["2", "3"])));
        assert!(is_correct(&m, &json!(["3", "2"])));
        for wrong in [
            json!(["2"]),
            json!(["2", "3", "4"]),
            json!(["2", "4"]),
            json!(["2", "2"]),
            json!([]),
            json!(null),
        ] {
            assert!(!is_correct(&m, &wrong), "{wrong}");
        }
    }

    #[test]
    fn text_answers_are_normalised() {
        let fill = q(4, "fill_in_blank", None, json!("New York"));
        assert!(is_correct(&fill, &json!("  new   YORK ")));
        assert!(is_correct(&fill, &json!("NEW\t\nYORK")));
        assert!(is_correct(&fill, &json!(["  new   york  "])));
        assert!(!is_correct(&fill, &json!("Los Angeles")));
        assert!(!is_correct(&fill, &json!("   ")));
        assert!(!is_correct(&fill, &json!(["New York", "NYC"])));

        let no_choices = q(5, "single", Some(vec![]), json!("H2O"));
        assert!(is_correct(&no_choices, &json!(" h2o ")));
        assert!(!is_correct(&no_choices, &json!("CO2")));

        let hanoi = q(6, "fill_in_blank", None, json!("Hà Nội"));
        assert!(is_correct(&hanoi, &json!("  hà   nội ")));
    }

    #[test]
    fn fill_in_blank_variants_even_with_choices() {
        let v = q(
            7,
            "fill_in_blank",
            Some(vec!["Paris", "Lyon"]),
            json!(["Paris", "City of Light"]),
        );
        assert!(is_correct(&v, &json!("paris")));
        assert!(is_correct(&v, &json!("  city   of   LIGHT ")));
        assert!(!is_correct(&v, &json!("Lyon")));
        assert!(!is_correct(&v, &json!("   ")));
    }

    #[test]
    fn scores_and_rounds() {
        let q3 = q(3, "single", Some(vec!["Tokyo", "Osaka"]), json!("Tokyo"));
        let qs = [single(), multi(), q3];
        let answers = HashMap::from([(qs[0].id, json!("4")), (qs[1].id, json!(["2"]))]);
        assert_eq!(
            score_session(&qs, &answers),
            ScoreSummary {
                total: 3,
                correct: 1,
                wrong: 1,
                unattempted: 1,
                percent: 33
            }
        );
    }

    #[test]
    fn empty_session_is_zero() {
        assert_eq!(
            score_session(&[], &HashMap::new()),
            ScoreSummary {
                total: 0,
                correct: 0,
                wrong: 0,
                unattempted: 0,
                percent: 0
            }
        );
    }

    #[test]
    fn perfect_score_with_reordered_multi() {
        let qs = [single(), multi()];
        let answers = HashMap::from([(qs[0].id, json!("4")), (qs[1].id, json!(["3", "2"]))]);
        let s = score_session(&qs, &answers);
        assert_eq!((s.correct, s.percent), (2, 100));
    }
}
