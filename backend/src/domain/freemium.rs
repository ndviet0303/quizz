//! Freemium gate (design D10): who may see the full item, and how much of it is previewed.

use std::collections::HashSet;

use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppResult;

/// How many of `n` pool entries / blocks a non-entitled viewer gets: `ceil(n / 2)`.
pub fn preview_len(n: usize) -> usize {
    n.div_ceil(2)
}

/// Splits Markdown on blank lines (`\n[ \t]*\n`) after trimming, like the reference `split`.
pub fn split_markdown_blocks(text: &str) -> Vec<String> {
    let owned = text.replace("\r\n", "\n");
    let s = owned.trim();
    if s.is_empty() {
        return vec![];
    }
    let b = s.as_bytes();
    let (mut blocks, mut start, mut i) = (Vec::new(), 0, 0);
    while i < b.len() {
        if b[i] == b'\n' {
            let mut j = i + 1;
            while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
                j += 1;
            }
            if j < b.len() && b[j] == b'\n' {
                blocks.push(s[start..i].to_string());
                start = j + 1;
                i = start;
                continue;
            }
        }
        i += 1;
    }
    blocks.push(s[start..].to_string());
    blocks
}

/// Free items, the author's own items and unlocked items are fully visible.
pub async fn entitled(
    pool: &PgPool,
    user: Option<Uuid>,
    author: Uuid,
    pricing: &str,
    item_type: &str,
    item_id: Uuid,
) -> AppResult<bool> {
    if pricing == "free" {
        return Ok(true);
    }
    let Some(user) = user else { return Ok(false) };
    if user == author {
        return Ok(true);
    }
    Ok(sqlx::query_scalar(
        "select exists(select 1 from template_unlocks where user_id = $1 and item_type = $2 and item_id = $3)",
    )
    .bind(user)
    .bind(item_type)
    .bind(item_id)
    .fetch_one(pool)
    .await?)
}

/// Ids among `ids` the viewer has unlocked, in one query (empty for anonymous viewers).
pub async fn unlocked_ids(
    pool: &PgPool,
    user: Option<Uuid>,
    item_type: &str,
    ids: &[Uuid],
) -> AppResult<HashSet<Uuid>> {
    let Some(user) = user else {
        return Ok(HashSet::new());
    };
    Ok(sqlx::query_scalar(
        "select item_id from template_unlocks where user_id = $1 and item_type = $2 and item_id = any($3)",
    )
    .bind(user)
    .bind(item_type)
    .bind(ids)
    .fetch_all(pool)
    .await?
    .into_iter()
    .collect())
}

/// Batch counterpart of [`entitled`], using the set from [`unlocked_ids`].
pub fn entitled_in(
    unlocked: &HashSet<Uuid>,
    user: Option<Uuid>,
    author: Uuid,
    pricing: &str,
    item_id: Uuid,
) -> bool {
    pricing == "free" || user == Some(author) || unlocked.contains(&item_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_half_rounded_up() {
        let got: Vec<usize> = [0, 1, 2, 3, 7, 76].map(preview_len).into();
        assert_eq!(got, [0, 1, 1, 2, 4, 38]);
    }

    #[test]
    fn splits_on_blank_lines() {
        assert!(split_markdown_blocks("  \n ").is_empty());
        assert_eq!(split_markdown_blocks("one"), ["one"]);
        assert_eq!(
            split_markdown_blocks("a\nb\n\nc\n \t\nd"),
            ["a\nb", "c", "d"]
        );
        assert_eq!(split_markdown_blocks("\n\na\n\nb\n\n"), ["a", "b"]);
        assert_eq!(split_markdown_blocks("a\r\nb\r\n\r\nc"), ["a\nb", "c"]);
    }
}
