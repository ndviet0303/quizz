//! Interleaved practice: alternate between chapters instead of blocking by topic (design D13).

use rand::{Rng, seq::SliceRandom};

use crate::{
    error::{AppError, AppResult},
    models::Question,
};

pub const MSG_TOO_FEW_CHAPTERS: &str = "Ngân hàng cần ít nhất 2 chương để trộn xen kẽ.";
const NO_CHAPTER: &str = "Chưa phân chương";

/// Round-robin over shuffled chapter groups; returns the questions and the chapter count.
pub fn interleave(
    questions: Vec<Question>,
    count: usize,
    rng: &mut impl Rng,
) -> AppResult<(Vec<Question>, usize)> {
    let mut groups: Vec<(String, Vec<Question>)> = Vec::new();
    for q in questions {
        let key = q
            .chapter
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .unwrap_or(NO_CHAPTER)
            .to_string();
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, items)) => items.push(q),
            None => groups.push((key, vec![q])),
        }
    }
    if groups.len() < 2 {
        return Err(AppError::validation(MSG_TOO_FEW_CHAPTERS));
    }
    let chapters = groups.len();
    groups.shuffle(rng);
    let mut queues: Vec<std::vec::IntoIter<Question>> = groups
        .into_iter()
        .map(|(_, mut items)| {
            items.shuffle(rng);
            items.into_iter()
        })
        .collect();

    let mut out = Vec::new();
    'fill: while out.len() < count {
        let mut took = false;
        for queue in &mut queues {
            if let Some(q) = queue.next() {
                out.push(q);
                took = true;
                if out.len() == count {
                    break 'fill;
                }
            }
        }
        if !took {
            break;
        }
    }
    Ok((out, chapters))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn q(n: u128, chapter: Option<&str>) -> Question {
        Question {
            id: Uuid::from_u128(n),
            bank_id: Uuid::nil(),
            r#type: "default".into(),
            question_type: "single".into(),
            difficulty: "1".into(),
            chapter: chapter.map(Into::into),
            question: format!("Q{n}"),
            image_url: None,
            choices: None,
            answer: serde_json::json!("A"),
            explanation: None,
            position: n as i32,
        }
    }

    fn bank(sizes: &[(&str, u128)]) -> Vec<Question> {
        let mut n = 0;
        sizes
            .iter()
            .flat_map(|(ch, k)| (0..*k).map(move |_| ch).collect::<Vec<_>>())
            .map(|ch| {
                n += 1;
                q(n, Some(ch))
            })
            .collect()
    }

    #[test]
    fn alternates_between_chapters() {
        for _ in 0..30 {
            let (out, k) =
                interleave(bank(&[("A", 4), ("B", 4), ("C", 4)]), 9, &mut rand::rng()).unwrap();
            assert_eq!((out.len(), k), (9, 3));
            assert!(out.windows(2).all(|w| w[0].chapter != w[1].chapter));
        }
    }

    #[test]
    fn uneven_groups_start_with_three_different_chapters() {
        for _ in 0..30 {
            let (out, _) =
                interleave(bank(&[("A", 5), ("B", 1), ("C", 1)]), 7, &mut rand::rng()).unwrap();
            assert_eq!(out.len(), 7);
            let first: std::collections::HashSet<_> =
                out[..3].iter().map(|q| q.chapter.clone()).collect();
            assert_eq!(first.len(), 3);
        }
    }

    #[test]
    fn count_caps_at_what_exists() {
        let (out, _) = interleave(bank(&[("A", 2), ("B", 1)]), 50, &mut rand::rng()).unwrap();
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn needs_two_chapters() {
        let one = bank(&[("A", 3)]);
        match interleave(one, 5, &mut rand::rng()) {
            Err(AppError::Validation(m)) => assert_eq!(m, MSG_TOO_FEW_CHAPTERS),
            other => panic!("{other:?}"),
        }
        // blank chapters all collapse into one group
        let blanks = vec![q(1, None), q(2, Some("  ")), q(3, Some(""))];
        assert!(interleave(blanks, 3, &mut rand::rng()).is_err());
        // blank + a real chapter is two groups
        let (out, k) = interleave(vec![q(1, None), q(2, Some("A"))], 2, &mut rand::rng()).unwrap();
        assert_eq!((out.len(), k), (2, 2));
    }
}
