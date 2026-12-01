//! Exam generation rules (port of the reference `exam-generator`).

use std::collections::HashSet;

use uuid::Uuid;

use rand::{Rng, seq::SliceRandom};

use crate::{
    error::{AppError, AppResult},
    models::{ExamRule, Question, Template},
};

pub const MSG_NO_MATCH: &str = "Ngân hàng này chưa có câu hỏi nào phù hợp với chế độ luyện tập.";

fn rule_matches(q: &Question, rule: &ExamRule) -> bool {
    let type_ok = q.r#type == rule.r#type || rule.r#type == "all" || rule.r#type == "default";
    let chapter_ok = match rule.chapter.as_deref() {
        Some(c) if !c.is_empty() => q.chapter.as_deref() == Some(c),
        _ => true,
    };
    let difficulty_ok = match rule.difficulty.as_deref() {
        Some(d) if !d.trim().is_empty() => q.difficulty == d,
        _ => true,
    };
    type_ok && chapter_ok && difficulty_ok
}

/// Questions a rule can draw from, in `(position, id)` order, skipping `used` ids.
pub fn rule_candidates<'a>(
    questions: &'a [Question],
    rule: &ExamRule,
    used: &HashSet<Uuid>,
) -> Vec<&'a Question> {
    let mut found: Vec<&Question> = questions
        .iter()
        .filter(|q| !used.contains(&q.id) && rule_matches(q, rule))
        .collect();
    found.sort_by_key(|q| (q.position, q.id));
    found
}

/// Deduplicated union of every rule's candidates in rule order (no count cut).
pub fn template_pool<'a>(questions: &'a [Question], rules: &[ExamRule]) -> Vec<&'a Question> {
    let mut seen = HashSet::new();
    let mut pool = Vec::new();
    for rule in rules {
        for q in rule_candidates(questions, rule, &seen) {
            pool.push(q);
        }
        // mark after the rule so a rule never hides its own candidates
        for q in &pool {
            seen.insert(q.id);
        }
    }
    pool
}

pub fn pool_count(questions: &[Question], rules: &[ExamRule]) -> usize {
    template_pool(questions, rules).len()
}

/// Shuffles every question's `choices` in place (questions without choices are untouched).
pub fn shuffle_choices(questions: &mut [Question], rng: &mut impl Rng) {
    for q in questions {
        if let Some(choices) = q.choices.as_mut() {
            choices.shuffle(rng);
        }
    }
}

/// Builds the question list for a session from a template (D9).
pub fn generate_from_template(
    questions: &[Question],
    template: &Template,
    rng: &mut impl Rng,
) -> AppResult<Vec<Question>> {
    let mut used = HashSet::new();
    let mut selected: Vec<Question> = Vec::new();
    for rule in &template.rules {
        let mut available = rule_candidates(questions, rule, &used);
        if template.shuffle_questions {
            available.shuffle(rng);
        }
        let take = usize::try_from(rule.count)
            .unwrap_or(0)
            .min(available.len());
        for q in &available[..take] {
            used.insert(q.id);
            selected.push((*q).clone());
        }
    }
    if selected.is_empty() {
        return Err(AppError::validation(MSG_NO_MATCH));
    }
    if template.shuffle_questions {
        selected.shuffle(rng);
    }
    if template.shuffle_answers {
        shuffle_choices(&mut selected, rng);
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: u128, ty: &str, chapter: Option<&str>, difficulty: &str) -> Question {
        Question {
            id: Uuid::from_u128(n),
            bank_id: Uuid::nil(),
            r#type: ty.into(),
            question_type: "single".into(),
            difficulty: difficulty.into(),
            chapter: chapter.map(Into::into),
            question: format!("Q{n}"),
            image_url: None,
            choices: Some(vec!["A".into(), "B".into()]),
            answer: serde_json::json!("A"),
            explanation: None,
            position: n as i32,
        }
    }

    fn rule(ty: &str, chapter: Option<&str>, difficulty: Option<&str>) -> ExamRule {
        ExamRule {
            r#type: ty.into(),
            count: 99,
            chapter: chapter.map(Into::into),
            difficulty: difficulty.map(Into::into),
        }
    }

    fn ids(v: &[&Question]) -> Vec<u128> {
        v.iter().map(|q| q.id.as_u128()).collect()
    }

    #[test]
    fn default_and_all_match_every_type() {
        let qs = vec![
            q(1, "a", None, "1"),
            q(2, "b", None, "1"),
            q(3, "c", None, "1"),
        ];
        for t in ["default", "all"] {
            let got = rule_candidates(&qs, &rule(t, None, None), &HashSet::new());
            assert_eq!(ids(&got), vec![1, 2, 3]);
        }
        let exact = rule_candidates(&qs, &rule("b", None, None), &HashSet::new());
        assert_eq!(ids(&exact), vec![2]);
    }

    #[test]
    fn chapter_filter() {
        let qs = vec![
            q(1, "a", Some("Ch1"), "1"),
            q(2, "a", Some("Ch2"), "1"),
            q(3, "b", Some("Ch1"), "1"),
        ];
        let got = rule_candidates(&qs, &rule("all", Some("Ch1"), None), &HashSet::new());
        assert_eq!(ids(&got), vec![1, 3]);
    }

    #[test]
    fn difficulty_compared_as_strings() {
        let qs = vec![
            q(1, "a", None, "easy"),
            q(2, "a", None, "2"),
            q(3, "a", None, "hard"),
        ];
        let got = rule_candidates(&qs, &rule("all", None, Some("2")), &HashSet::new());
        assert_eq!(ids(&got), vec![2]);
        // blank difficulty means "any"
        let any = rule_candidates(&qs, &rule("all", None, Some(" ")), &HashSet::new());
        assert_eq!(any.len(), 3);
    }

    #[test]
    fn used_ids_are_skipped_and_order_is_position_then_id() {
        let mut qs = vec![
            q(3, "a", None, "1"),
            q(1, "a", None, "1"),
            q(2, "a", None, "1"),
        ];
        qs[0].position = 0; // id 3 now first by position
        let used: HashSet<Uuid> = [Uuid::from_u128(1)].into();
        let got = rule_candidates(&qs, &rule("all", None, None), &used);
        assert_eq!(ids(&got), vec![3, 2]);
    }

    #[test]
    fn pool_dedupes_across_rules_in_rule_order() {
        let qs = vec![
            q(1, "a", Some("Ch1"), "1"),
            q(2, "a", Some("Ch1"), "1"),
            q(3, "b", Some("Ch2"), "1"),
        ];
        let rules = vec![rule("a", Some("Ch1"), None), rule("all", None, None)];
        let pool = template_pool(&qs, &rules);
        assert_eq!(ids(&pool), vec![1, 2, 3]);
        assert_eq!(pool_count(&qs, &rules), 3);
        assert_eq!(pool_count(&qs, &[]), 0);
    }

    fn template(rules: Vec<ExamRule>, shuffle_q: bool, shuffle_a: bool) -> Template {
        Template {
            id: Uuid::nil(),
            bank_id: Uuid::nil(),
            user_id: Uuid::nil(),
            name: "T".into(),
            description: None,
            mode: "practice".into(),
            time_limit_seconds: None,
            shuffle_questions: shuffle_q,
            shuffle_answers: shuffle_a,
            rules,
            is_public: false,
            pricing: "free".into(),
            school: None,
            published_at: None,
            pool_count: 0,
        }
    }

    fn counted(ty: &str, chapter: Option<&str>, count: i64) -> ExamRule {
        ExamRule {
            count,
            ..rule(ty, chapter, None)
        }
    }

    fn gen_ids(qs: &[Question], t: &Template) -> Vec<u128> {
        let out = generate_from_template(qs, t, &mut rand::rng()).unwrap();
        out.iter().map(|q| q.id.as_u128()).collect()
    }

    #[test]
    fn ordered_template_keeps_position_order_and_choices() {
        let qs = vec![
            q(3, "a", None, "1"),
            q(1, "a", None, "1"),
            q(2, "b", None, "1"),
        ];
        let t = template(vec![counted("a", None, 5)], false, false);
        assert_eq!(gen_ids(&qs, &t), vec![1, 3]);
        let out = generate_from_template(&qs, &t, &mut rand::rng()).unwrap();
        assert_eq!(out[0].choices, Some(vec!["A".to_string(), "B".to_string()]));
    }

    #[test]
    fn count_is_respected_and_capped() {
        let qs: Vec<_> = (1..=20).map(|n| q(n, "a", None, "1")).collect();
        let t = template(vec![counted("default", None, 10)], true, false);
        for _ in 0..20 {
            let ids = gen_ids(&qs, &t);
            assert_eq!(ids.len(), 10);
            assert_eq!(
                ids.iter().collect::<HashSet<_>>().len(),
                10,
                "no duplicates"
            );
        }
        let few = template(vec![counted("a", None, 50)], false, false);
        assert_eq!(gen_ids(&qs[..2], &few), vec![1, 2]);
    }

    #[test]
    fn chapter_rule_and_dedupe_across_rules() {
        let qs = vec![
            q(1, "a", Some("Ch1"), "1"),
            q(2, "a", Some("Ch1"), "1"),
            q(3, "b", Some("Ch2"), "1"),
        ];
        let t = template(
            vec![counted("a", Some("Ch1"), 2), counted("all", None, 3)],
            false,
            false,
        );
        assert_eq!(gen_ids(&qs, &t), vec![1, 2, 3]);
        let only = template(vec![counted("all", Some("Ch2"), 9)], false, false);
        assert_eq!(gen_ids(&qs, &only), vec![3]);
    }

    #[test]
    fn shuffled_answers_keep_the_same_choices() {
        let mut qs = vec![q(1, "a", None, "1")];
        qs[0].choices = Some((0..8).map(|n| n.to_string()).collect());
        let t = template(vec![counted("all", None, 1)], false, true);
        let out = generate_from_template(&qs, &t, &mut rand::rng()).unwrap();
        let mut got = out[0].choices.clone().unwrap();
        got.sort();
        let mut want = qs[0].choices.clone().unwrap();
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn nothing_matching_is_a_validation_error() {
        let qs = vec![q(1, "a", Some("Ch1"), "1")];
        let t = template(vec![counted("a", Some("Ch9"), 3)], false, false);
        match generate_from_template(&qs, &t, &mut rand::rng()) {
            Err(AppError::Validation(m)) => assert_eq!(m, MSG_NO_MATCH),
            other => panic!("unexpected {other:?}"),
        }
        assert!(
            generate_from_template(&[], &template(vec![], false, false), &mut rand::rng()).is_err()
        );
    }
}
