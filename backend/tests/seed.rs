use exam_studio_api::seed::run_seed;
use sqlx::PgPool;

async fn count(pool: &PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = "./migrations")]
async fn seeds_the_sample_content_once(pool: PgPool) {
    assert!(run_seed(&pool).await.unwrap(), "first run seeds");

    let subjects: Vec<String> = sqlx::query_scalar("select name from subjects order by name")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(subjects, ["IT Nihongo 2", "ITSS"]);

    let banks: Vec<(String, i64, i64)> = sqlx::query_as(
        "select b.title, (select count(*) from questions q where q.bank_id = b.id), \
         (select count(*) from exam_templates t where t.bank_id = b.id) from question_banks b order by b.title",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        banks,
        [
            ("IT Nihongo 2".to_string(), 56, 16),
            ("UML Trắc nghiệm".to_string(), 76, 2)
        ]
    );

    // every template is public and free except the 76-question one
    assert_eq!(
        count(&pool, "select count(*) from exam_templates where is_public").await,
        18
    );
    assert_eq!(
        count(
            &pool,
            "select count(*) from exam_templates where pricing = 'freemium'"
        )
        .await,
        1
    );
    let freemium: String =
        sqlx::query_scalar("select name from exam_templates where pricing = 'freemium'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(freemium, "Kiểm tra toàn bộ (76 câu)");
    assert_eq!(
        count(
            &pool,
            "select count(*) from exam_templates where published_at is null"
        )
        .await,
        0
    );

    let (title, visibility, cards): (String, String, i64) = sqlx::query_as(
        "select d.title, d.visibility, (select count(*) from flashcards f where f.deck_id = d.id) from flashcard_decks d",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (title.as_str(), visibility.as_str(), cards),
        ("Từ vựng IT cơ bản", "public", 42)
    );

    let (doc_title, pricing, public, template, blocks): (String, String, bool, String, i32) = sqlx::query_as(
        "select s.title, s.pricing, s.is_public, t.name, array_length(regexp_split_to_array(trim(s.content_md), E'\\n[ \\t]*\\n'), 1) \
         from study_documents s join exam_templates t on t.id = s.template_id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(doc_title, "Hướng dẫn ôn tập UML");
    assert_eq!((pricing.as_str(), public), ("freemium", true));
    assert_eq!(template, "Kiểm tra toàn bộ (76 câu)");
    assert_eq!(blocks, 10);

    // the second run changes nothing
    let before = (
        count(&pool, "select count(*) from users").await,
        count(&pool, "select count(*) from questions").await,
        count(&pool, "select count(*) from exam_templates").await,
        count(&pool, "select count(*) from flashcards").await,
        count(&pool, "select count(*) from study_documents").await,
    );
    assert!(!run_seed(&pool).await.unwrap(), "second run is a no-op");
    let after = (
        count(&pool, "select count(*) from users").await,
        count(&pool, "select count(*) from questions").await,
        count(&pool, "select count(*) from exam_templates").await,
        count(&pool, "select count(*) from flashcards").await,
        count(&pool, "select count(*) from study_documents").await,
    );
    assert_eq!(before, after);
    assert_eq!(before, (1, 132, 18, 42, 1));
}
