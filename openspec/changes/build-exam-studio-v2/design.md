# Design

## Context

See proposal.md - Why. Constraints that shape the approach:

- Greenfield repo: only `DESIGNSYSTEM.md`, `UIRULE.md`, `openspec/` and the git-ignored `_reference/Exam-Engine/` exist. New code never imports from `_reference/`; it ports logic and copies assets.
- The reference data model is `_reference/Exam-Engine/supabase/migrations/0001_initial_schema.sql` (profiles, subjects, question_banks, questions, exam_templates, exam_sessions, question_stats, flashcard_decks, flashcards, card_progress). Its algorithms live in `src/lib/srs/sm2.ts`, `src/lib/exam-generator/index.ts`, `src/lib/exam-scorer/index.ts`, `src/lib/export/index.ts`, `src/lib/export/flashcard-io.ts`, `src/lib/validation/index.ts`, `src/lib/rate-limit/index.ts`, each with a vitest file under `tests/unit/`.
- Seed sources: `data/ITNihongo2.json` (subject "IT Nihongo 2", 56 questions, 16 templates, chapters, difficulty "1", type "default"), `data/itss_uml.json` (subject "ITSS", bankName "UML Trắc nghiệm", 76 questions, 2 templates, no chapters, difficulty "Trung bình", type "multiple-choice"), `data/flashcards.json` (array with one deck "Từ vựng IT cơ bản", 42 cards `{front:{kanji,hiragana}, back:{meaning}}`). `data/Tong_hop_tu_vung_IT_Nihongo.xlsx` has a `Vocabulary` sheet (deck import format); `data/Ôn tập ITNihongo2 (1).xlsx` has a `Quiz` sheet in the raw pre-conversion layout and is not a valid bank import.
- Design tokens: `src/app/globals.css` (`--color-accent: #007aff`, `--color-sidebar: rgba(244,245,245,0.8)`, `--color-border: #d1d1d6`, `--color-muted: #8e8e93`, `--color-success: #34c759`, `--color-warning: #ff9500`, `--color-error: #ff3b30`, plus the 3D flip utilities). Folder icon: `src/components/icons/MacOSFolderIcon.tsx`.
- Toolchain on this machine: cargo 1.92, node 24, npm 11, pnpm 12, Docker 29 with Compose v5, no `sqlx-cli`, no `psql`. Latest crates at planning time: axum 0.8, sqlx 0.9, argon2 0.6, jsonwebtoken 12, calamine 0.39, rust_xlsxwriter 0.105; npm: nuxt 4, tailwindcss 4, vitest 5, @playwright/test 1.65.
- `openspec/config.yaml` rules: tasks include unit tests (cargo test, vitest), typecheck/lint, build checks and Playwright E2E. Vietnamese UI copy, English identifiers.

## Goals / Non-Goals

**Goals:**
- One authoritative implementation of each rule in Rust (auth, ownership, scoring, SM-2, 50% gate, orders). The client never decides entitlement or score.
- Port, do not reinvent: SM-2, generator, scorer, import/export parsers and their unit tests.
- Every task group leaves `backend` compiling with passing tests and `frontend` type-checking and building.

**Non-Goals:**
- Everything listed under "Out of scope" in proposal.md.
- Horizontal scaling concerns (the auth rate limiter is in-process memory).

## Decisions

### D1 Repository layout and runtime ports
`backend/` is a single Cargo crate `exam-studio-api` with `src/main.rs` (server), `src/bin/seed.rs`, `src/lib.rs` (exports `build_app(pool, config) -> axum::Router` for tests), `migrations/`, `seed/` (copied data), `tests/` (integration). `frontend/` is a Nuxt 4 app using the `app/` directory (`app/layouts`, `app/pages`, `app/components`, `app/composables`, `app/assets/css/main.css`) with `tests/unit` (vitest) and `tests/e2e` (Playwright). Root: `docker-compose.yml` (service `db`: `postgres:17`, `55432:5432`, user/password/db `exam_studio`, volume `pgdata`), `.env.example` (`DATABASE_URL=postgres://exam_studio:exam_studio@localhost:55432/exam_studio`, `JWT_SECRET=change-me-32-chars-minimum`, `PORT=8080`, `FRONTEND_ORIGIN=http://localhost:3000`, `COOKIE_SECURE=false`). Backend reads `.env` with `dotenvy`; frontend reads `NUXT_PUBLIC_API_BASE` (default `http://localhost:8080/api`). Alternative rejected: Cargo workspace with separate crates for domain and API - more files for no gain at this size.

### D2 Crate and package choices (pinned majors)
- Rust: `axum = "0.8"` (path params use `/{id}` syntax), `tokio` (full), `sqlx = "0.8"` with features `runtime-tokio, tls-rustls, postgres, uuid, chrono, json, migrate` (0.9 was released recently; 0.8's API is the one the executor can rely on - upgrade later), `argon2 = "0.5"` (Argon2id default params, `PasswordHasher`/`PasswordVerifier` traits, `SaltString::generate(&mut OsRng)`), `jsonwebtoken = "9"` (HS256, `encode`/`decode` with `Validation::default()`), `serde`, `serde_json`, `uuid` (v4, serde), `chrono` (serde), `rand = "0.8"` (`SliceRandom::shuffle`), `tower-http = "0.6"` (cors, trace), `axum-extra = "0.10"` feature `cookie` (`CookieJar`), `calamine = "0.26"` (read .xlsx), `rust_xlsxwriter = "0.79"` (write .xlsx), `thiserror`, `tracing`, `tracing-subscriber`, `dotenvy`, `regex`. If `cargo add` resolves a newer major, keep the newer one and adapt - but do not downgrade below these.
- Queries use the non-macro API (`sqlx::query_as::<_, T>(..)` with `#[derive(sqlx::FromRow)]`) so compilation never needs a live `DATABASE_URL`. Alternative rejected: `query!` macros - they require `.sqlx` offline data or a DB at compile time, which complicates the executor's loop.
- Frontend: `nuxt` 4, `vue` 3, `typescript`, `vue-tsc`, `tailwindcss` 4 + `@tailwindcss/vite` registered in `nuxt.config.ts` `vite.plugins` (not `@nuxtjs/tailwindcss`, which targets v3 config), `lucide-vue-next`, `marked` + `dompurify` for Markdown (questions, explanations, documents), `vitest`, `@nuxt/test-utils`, `@playwright/test`, `@nuxt/eslint`. No Pinia: auth state is a `useState`-based composable. Inter is loaded with a `<link>` to Google Fonts in `nuxt.config.ts` `app.head`. Excel parsing stays on the backend (D7) so the frontend has no `xlsx` dependency.

### D3 Error contract and validation
Every non-2xx response is `{"error":{"code":"<snake_case>","message":"<Vietnamese sentence>"}}` produced by one `AppError` enum in `backend/src/error.rs` implementing `IntoResponse`: `validation_error` 400, `unauthorized` 401, `forbidden` 403, `not_found` 404, `conflict` 409, `rate_limited` 429 (with `Retry-After`), `internal` 500. Request bodies are `serde` structs; field checks (lengths, enums, URL format for `image_url`: must start with `/` but not `//`, or be `http(s)://`) live in small `validate()` methods returning `AppError::Validation(msg)`. Every list endpoint returns a bare JSON array; every single-resource endpoint returns the object. Timestamps are RFC 3339 strings; ids are UUID strings.

### D4 API surface (method, path, auth, body → response)
Auth levels: `anon` (no token needed), `user` (valid token required, 401 otherwise), `owner` (user + the row's `user_id` must match, 404 otherwise - never 403, to avoid leaking existence).

Auth
- `POST /api/auth/register` anon `{email, password, display_name?}` → 201 `{user:{id,email,display_name,created_at}, token}` + `Set-Cookie`. Email trimmed+lowercased, unique (409 `conflict`), password 8-128 chars, display_name defaults to the part before `@`.
- `POST /api/auth/login` anon `{email, password}` → 200 same shape; wrong credentials 401 `unauthorized` "Email hoặc mật khẩu không đúng."
- `POST /api/auth/logout` anon → 204 + cookie cleared (`Max-Age=0`).
- `GET /api/auth/me` user → 200 user.

Subjects / banks / templates / questions
- `GET /api/subjects` user → `[{id,name,slug,bank_count,created_at}]`
- `POST /api/subjects` user `{name}` → 201 subject; slug = lowercase, non-alphanumerics (Unicode letters kept) collapsed to `-`; duplicate slug 409.
- `PATCH /api/subjects/{id}` owner `{name}`; `DELETE /api/subjects/{id}` owner → 204 (cascades banks).
- `GET /api/banks?subject_id=` user → `[{id,subject_id,title,description,version,author,question_count,template_count,updated_at}]`
- `POST /api/banks` user `{subject_id,title,description?}` → 201 BankSummary.
- `GET /api/banks/{id}` owner → `BankDetail {id,subject_id,subject_name,title,description,version,author,templates:[Template],questions:[Question],created_at,updated_at}`
- `PATCH /api/banks/{id}` owner `{title?,description?,version?,author?}`; `DELETE /api/banks/{id}` owner → 204.
- `POST /api/banks/{id}/templates` owner `TemplateInput {name,description?,mode:'practice'|'exam',time_limit_seconds?,shuffle_questions,shuffle_answers,rules:[{type,count,chapter?,difficulty?}]}` → 201 Template (`{...input, id, bank_id, is_public, pricing, published_at, pool_count}`); rules must be non-empty, count ≥ 1, time limit ≥ 1 if present.
- `PATCH /api/templates/{id}` owner: any TemplateInput field plus `is_public?`, `pricing?:'free'|'freemium'`; `DELETE /api/templates/{id}` owner → 204, or 409 `conflict` "Không thể xóa mẫu đề đã có người mở khóa. Hãy chuyển mẫu đề về riêng tư." when `template_unlocks` rows exist for it.
- `POST /api/banks/{id}/questions` owner `QuestionInput {type?:'default', question_type:'single'|'multiple'|'fill_in_blank', difficulty?:'1', chapter?, question, image_url?, choices?:[string], answer: string|[string], explanation?}` → 201 Question (`position` = max+1). Validation: `question` non-empty; `single` → ≥2 choices and `answer` is one of them; `multiple` → ≥2 choices and `answer` is a non-empty array of choices; `fill_in_blank` → `answer` is a non-empty string or non-empty array of accepted variants, `choices` ignored and stored null.
- `PATCH /api/questions/{id}` owner (same input, all optional, re-validated as a whole); `DELETE /api/questions/{id}` owner → 204.
- `GET /api/banks/{id}/mistakes` owner → `[{question_id, question, chapter, difficulty, attempts, wrong_count, is_flagged}]` sorted by wrong_count desc, attempts desc, only `wrong_count > 0 OR is_flagged`.

Import / export
- `POST /api/banks/import` user multipart `file` (.json or .xlsx, ≤ 5 MB), fields `subject_id`, `bank_name?` → 201 BankDetail. 400 `validation_error` with the parser message on bad files.
- `GET /api/banks/{id}/export?format=json|xlsx` owner → file download (`Content-Disposition: attachment; filename="<slug>.json|.xlsx"`).
- `POST /api/decks/import` user multipart `file`, fields `title?`, `subject_id?` → 201 DeckDetail. `GET /api/decks/{id}/export?format=` owner (or public deck) → download.

Sessions
- `POST /api/sessions` user `{template_id}` → 201 SessionDetail. Allowed when the template is the caller's or `is_public`. Freemium gate applies (D10).
- `POST /api/sessions/mistakes` user `{bank_id}` owner → 201 session from mistakes (D12); 400 "Bạn chưa có câu hỏi nào trả lời sai trong ngân hàng này." when empty.
- `POST /api/sessions/mix` user `{bank_id, count?:20}` owner → 201 (D13); 400 "Ngân hàng cần ít nhất 2 chương để trộn xen kẽ." when fewer than two chapters.
- `GET /api/sessions?bank_id=&status=` user → `[SessionSummary {id,bank_id,bank_title,template_name,mode,source,status,time_limit_seconds,elapsed_seconds,question_count,attempted_count,score,correct_count,wrong_count,unattempted_count,started_at,ended_at}]` newest first.
- `GET /api/sessions/{id}` owner → `SessionDetail = SessionSummary + {questions:[Question snapshot incl. answer+explanation], user_answers:{[question_id]: string|string[]}, flagged_question_ids:[string]}`.
- `PATCH /api/sessions/{id}` owner `{user_answers?, elapsed_seconds?, flagged_question_ids?}` → 200 SessionSummary; 409 when already completed.
- `POST /api/sessions/{id}/submit` owner → 200 SessionDetail with score; idempotent (second call returns the stored result). Clamps `elapsed_seconds` to `time_limit_seconds` when set; updates `question_stats` (D12).
- `DELETE /api/sessions/{id}` owner → 204.

Flashcards
- `GET /api/decks` user → own decks ∪ public decks: `[{id,title,description,subject_id,visibility,is_owner,card_count,due_count,updated_at}]`.
- `POST /api/decks` user `{title,description?,subject_id?}` → 201; `PATCH /api/decks/{id}` owner `{title?,description?,subject_id?,visibility?:'private'|'public'}`; `DELETE /api/decks/{id}` owner → 204 (cascades cards and progress).
- `GET /api/decks/{id}` user, own or public → `DeckDetail {…summary, cards:[{id,front:{text?,kanji?,hiragana?,image_url?},back:{meaning,note?,example?},tags:[string],position}], progress:{[card_id]: {ease_factor,interval_days,repetitions,lapses,next_review_at,last_reviewed_at,box}}, box_counts:{"1":n,"2":n,"3":n,"4":n,"5":n}}`.
- `POST /api/decks/{id}/cards` owner CardInput → 201; `PATCH /api/cards/{id}` owner; `DELETE /api/cards/{id}` owner → 204. Front must have at least one of text/kanji/hiragana/image_url; `back.meaning` non-empty.
- `POST /api/cards/{id}/review` user (deck own or public) `{rating:'again'|'hard'|'good'|'easy'}` → 200 progress with `box`.

Notes
- `GET /api/notes?target_type=question|card&target_ids=a,b,c` user → `[{target_type,target_id,content,updated_at}]` (own only).
- `PUT /api/notes/{target_type}/{target_id}` user `{content}` → 200 note; empty/whitespace content deletes the row and returns 204.

Library, documents, orders
- `GET /api/library/templates?q=` anon → `[LibraryTemplate {id,name,description,pricing,author_name,subject_name,bank_title,pool_count,preview_count,entitled,published_at}]` sorted by published_at desc; `q` matches name/bank_title/subject_name case-insensitively.
- `GET /api/library/templates/{id}` anon → LibraryTemplate + `questions:[{id,question_type,chapter,difficulty,question,image_url,choices}]` (never `answer`/`explanation`), gated by D10; 404 if not public and caller is not the author.
- `GET /api/library/documents?q=` anon → `[LibraryDocument {id,title,pricing,author_name,template:{id,name}|null,block_count,preview_blocks,entitled,published_at}]`.
- `GET /api/library/documents/{id}` anon → LibraryDocument + `content_md` gated by D10.
- `GET /api/documents` user → own `[{id,title,is_public,pricing,template_id,updated_at}]`; `POST /api/documents` user `{title,content_md,template_id?}` → 201; `GET /api/documents/{id}` owner → full; `PATCH /api/documents/{id}` owner `{title?,content_md?,template_id?,is_public?,pricing?}`; `DELETE /api/documents/{id}` owner → 204 or 409 when unlocks exist. `template_id` must reference a template the caller owns or a public one.
- `POST /api/orders` user `{item_type:'template'|'document', item_id}` → 201 `Order {id,item_type,item_id,amount_vnd:10000,currency:'VND',status,qr_payload,created_at,paid_at}`; returns the existing pending order (200) if one exists for (user,item); 409 `already_unlocked` if entitled already; 400 if the item is free, not public, or the caller is its author.
- `POST /api/orders/{id}/confirm` owner → 200 `{order, unlocked:true}`; idempotent; inserts into `template_unlocks` `ON CONFLICT DO NOTHING`.

### D5 Database schema (SQLx migrations in `backend/migrations/`)
Files, in order, each a plain SQL file run by `sqlx::migrate!("./migrations")` at server start and in `#[sqlx::test(migrations = "./migrations")]`:
1. `0001_users_subjects_banks.sql`: `users(id uuid pk default gen_random_uuid(), email text not null, password_hash text not null, display_name text not null, created_at, updated_at)` with `unique index users_email_lower on users(lower(email))`; `subjects`, `question_banks` (no `visibility`, no `share_token`, no `source_bank_id`), `questions` (`question_type` check, `difficulty text not null default '1'`, `choices jsonb`, `answer jsonb not null`, `position int`), `exam_templates` (reference columns + `is_public boolean not null default false`, `pricing text not null default 'free' check (pricing in ('free','freemium'))`, `published_at timestamptz`). Copy the `set_updated_at()` trigger function and the indexes from the reference (`idx_questions_bank_pos`, `idx_questions_bank_filters`, `idx_templates_bank`). Drop `pg_trgm`.
2. `0002_sessions_stats.sql`: `exam_sessions` as reference plus `source text not null default 'template' check (source in ('template','mistake','mix'))`, `template_name text`, `bank_title text`, `flagged_question_ids jsonb not null default '[]'`; `question_stats` as reference.
3. `0003_flashcards.sql`: `flashcard_decks` (visibility `private|public`, no share_token), `flashcards`, `card_progress` as reference (`ease_factor numeric(4,2)` read as `f64` via `rust_decimal`-free cast: declare the column `double precision` instead).
4. `0004_notes.sql`: `feynman_notes(id uuid pk, user_id fk cascade, target_type text check in ('question','card'), target_id uuid not null, content text not null, created_at, updated_at, unique(user_id,target_type,target_id))`.
5. `0005_documents.sql`: `study_documents(id, user_id fk cascade, title text not null, content_md text not null default '', template_id uuid references exam_templates(id) on delete set null, is_public boolean default false, pricing text default 'free' check, published_at, created_at, updated_at)`.
6. `0006_orders_unlocks.sql`: `orders(id uuid pk, user_id fk cascade, item_type text check in ('template','document'), item_id uuid not null, amount_vnd integer not null default 10000, currency text not null default 'VND', status text not null default 'pending' check in ('pending','paid'), provider text not null default 'vietqr_sim', qr_payload text not null, created_at, paid_at)` with index `(user_id,item_type,item_id,status)`; `template_unlocks(user_id fk cascade, item_type, item_id, order_id uuid references orders(id), created_at, primary key(user_id,item_type,item_id))`.
All `*_id` foreign keys cascade on delete exactly as the reference. `item_id` is polymorphic (no FK); D4 forbids deleting items that have unlocks.

### D6 Auth mechanics
- Hash with `argon2::Argon2::default()` (Argon2id, default params) and a random salt; verify with `PasswordVerifier::verify_password`.
- JWT HS256, claims `{sub: user_id, exp, iat}`, lifetime 7 days, secret `JWT_SECRET` (startup fails if shorter than 32 bytes). Cookie `exam_studio_token`: `HttpOnly; SameSite=Lax; Path=/; Max-Age=604800; Secure` when `COOKIE_SECURE=true`.
- Precedence: `Authorization: Bearer <token>` header wins; otherwise the cookie. Two extractors in `backend/src/auth/extractor.rs`: `AuthUser(User)` (401 when absent or invalid) and `MaybeUser(Option<User>)` (never fails; an invalid token counts as anonymous). Both load the user row so deleted users are rejected.
- Guest boundary: only `GET /api/library/*`, `POST /api/auth/*` and `GET /api/health` accept anonymous callers.
- Rate limit `POST /api/auth/login` and `POST /api/auth/register`: 10 requests per 60 s per client IP (sliding window, port of `src/lib/rate-limit/index.ts` into `backend/src/rate_limit.rs`, `Mutex<HashMap<String, Vec<Instant>>>`, pruned at 5,000 keys). Client IP = `x-forwarded-for` first value or the socket address.
- CORS: `CorsLayer` allowing origin `FRONTEND_ORIGIN`, credentials, methods GET/POST/PATCH/PUT/DELETE, headers content-type/authorization.
Alternative rejected: server-side sessions table - JWT keeps the API stateless and the request asked for JWT.

### D7 Import/export on the backend
`backend/src/domain/bank_io.rs` ports `parseBankFromJsonString`, `parseBankFromXlsxBuffer`, `exportBankToJson`, `exportBankToXlsxBuffer` and the Zod schema rules from `src/lib/validation/index.ts`; `backend/src/domain/deck_io.rs` ports `flashcard-io.ts` (header aliases, 3-column positional fallback, `Vocabulary`/`Metadata` sheets). Contract kept verbatim: Questions sheet headers `id,type,difficulty,chapter,question,imageUrl,choices,answer,explanation`; Metadata sheet `subject,bankName,version,author`; choices/answers joined with ` | ` or JSON-encoded when an item contains `|`, newline or outer whitespace; default templates `tpl_10`, `tpl_20`, `tpl_all` ("Luyện tập nhanh (10 câu)", "Luyện tập tiêu chuẩn (20 câu)", "Luyện tập toàn bộ") when a bank has none. JSON export shape equals the reference `QuestionBank` object (`id, metadata{subject,bankName,version,author}, examTemplates[], questions[]`) so files round-trip between the two apps; imported ids are not trusted: every question/template gets a fresh UUID, and `question_type` is inferred when absent (choices present → `multiple` if `answer` is an array else `single`; no choices → `fill_in_blank`). Alternative rejected: Excel on the frontend with `xlsx` - the backend must validate anyway, so parsing twice buys nothing.

### D8 Seed command
`backend/src/bin/seed.rs` (`cargo run --bin seed`) connects with `DATABASE_URL`, runs migrations, then: if a user with email `seed@exam-studio.local` exists, prints `already seeded` and exits 0. Otherwise it creates that user (display_name "Exam Studio", password = random 32-byte hex hashed - no one logs in as it), then for each of `backend/seed/ITNihongo2.json` and `backend/seed/itss_uml.json` creates the subject (`metadata.subject`) and bank (`metadata.bankName` or subject) via the same `bank_io::parse_bank_json` path as import, publishes every template (`is_public=true, pricing='free', published_at=now()`), except the ITSS template named "Kiểm tra toàn bộ (76 câu)" which is published as `freemium`; imports `backend/seed/flashcards.json` as a `public` deck; creates one study document from `backend/seed/documents/uml-guide.md` (title "Hướng dẫn ôn tập UML", 10 Markdown paragraphs written by the executor, Vietnamese, no emojis) attached to the freemium template, `is_public=true, pricing='freemium'`. Re-seeding after edits means `docker compose down -v` first. The raw `Quiz` .xlsx is not seeded (wrong layout); `Tong_hop_tu_vung_IT_Nihongo.xlsx` is copied to `frontend/tests/e2e/fixtures/` as an import fixture only.

### D9 Sessions and scoring
- Generation (`backend/src/domain/generator.rs`): port of `generateExamSession`: for each rule, candidates = bank questions where `type == rule.type` or rule.type ∈ {`all`,`default`}, filtered by chapter/difficulty string equality, excluding already-used ids, ordered by `(position, id)`; pick `min(count, len)` - the first N when `shuffle_questions=false`, N random when true; then shuffle the whole list when `shuffle_questions`, shuffle each `choices` array when `shuffle_answers`. Empty result → 400 "Ngân hàng này chưa có câu hỏi nào phù hợp với chế độ luyện tập."
- `questions_snapshot` stores the full question objects (with `answer`, `explanation`, shuffled choices) so a session survives later edits. `mode` and `time_limit_seconds` are copied from the template.
- Scoring (`backend/src/domain/scorer.rs`): port of `normalizeTextAnswer` (trim, collapse whitespace, lowercase), `isQuestionAttempted`, `isQuestionCorrect` (choice-based = has choices and not `fill_in_blank`; array answers compare as sets; text answers accept any variant) and `scoreExamSession` (`score_percent = round(correct/total*100)`). The frontend ports only `normalizeTextAnswer` and `isQuestionCorrect` to `frontend/app/utils/scorer.ts` for practice-mode instant feedback and the review page; the stored score always comes from the server.
- Timed exam: the client counts down from `time_limit_seconds - elapsed_seconds` and calls submit at zero; the server clamps `elapsed_seconds = min(elapsed, time_limit)` and accepts the submit regardless of lateness (no server timer).
- Progress saves: the player PATCHes after every answer change (debounced 500 ms for text input) and every 10 s with `elapsed_seconds`; the last-write-wins model is acceptable for a single user.

### D10 Freemium gate (server-side, deterministic)
- Entitlement `entitled(user, item) = item.pricing == 'free' || user == item.author || template_unlocks has (user, item_type, item_id)`. Anonymous users are entitled only to free items. Author always sees 100%.
- Template pool: `pool(template) = ` the deduplicated union, in rule order, of each rule's candidate list (D9 rule matching, ordered `(position, id)`, no count cut). `pool_count = len(pool)`, `preview_count = ceil(pool_count / 2)` (`(n + 1) / 2` in integer math), `preview = pool[..preview_count]`. Library detail returns `preview` when not entitled and `pool` when entitled; session generation for a non-entitled caller runs D9 over `preview` instead of the whole bank. A template with an empty pool has `preview_count = 0`.
- Document: `blocks = content_md.split(/\n[ \t]*\n/)` after trimming; `block_count = len`, `preview_blocks = ceil(block_count / 2)`, `content_md` returned = `blocks[..preview_blocks].join("\n\n")` when not entitled. A code fence containing blank lines may be cut mid-block in the preview; accepted.
- Gated responses carry `entitled:false`, `pool_count`/`block_count` and `preview_count`/`preview_blocks` so the UI can say "Xem trước 19/38 câu" without ever receiving the rest. Locked content is absent from the JSON, not blanked.
- Implemented once in `backend/src/domain/freemium.rs` (`fn preview_len(n: usize) -> usize`, `fn split_markdown_blocks(&str) -> Vec<String>`), with unit tests for n ∈ {0,1,2,3,76}.

### D11 Simulated VietQR checkout
`POST /api/orders` validates the item (public, freemium, caller not author, not entitled) then inserts `orders(status='pending', amount_vnd=10000, qr_payload)`; `qr_payload = format!("vietqr-sim|EXAMSTUDIO|{order_id}|10000|VND")`. `POST /api/orders/{id}/confirm` in one transaction: `UPDATE orders SET status='paid', paid_at=now() WHERE id=$1 AND user_id=$2 AND status='pending'` then `INSERT INTO template_unlocks ... ON CONFLICT DO NOTHING`; already-paid orders return the same 200. No gateway, no webhook, no QR image (the UI shows the payload in a monospace box with the button "Tôi đã chuyển khoản (mô phỏng)"). Price is a constant `UNLOCK_PRICE_VND: i32 = 10_000` in `backend/src/routes/orders.rs`, stored per order so later price changes do not rewrite history.

### D12 Weak-spot drill source and stats update
On submit, for every question in the snapshot: if attempted → `question_stats` upsert `attempts += 1`, `wrong_count += 1` when incorrect, `last_attempted_at = now()`; if the id is in `flagged_question_ids` → `is_flagged = true` (upsert even when unattempted). Drill session (`POST /api/sessions/mistakes`): questions = current bank questions whose stats have `wrong_count > 0`, ordered by `wrong_count desc, attempts desc`, all of them, `shuffle_questions=true, shuffle_answers=true, mode='practice', source='mistake', template_name = "Ôn tập {n} câu hay sai"`. Port of `generateMistakeReviewSession`. Stats never decrement; the drill list simply shrinks as `wrong_count` stays but the UI shows the ratio `Sai {wrong}/{attempts} lượt`. Alternative rejected: deriving mistakes from completed sessions on each request - the reference did that client-side; `question_stats` already exists for it.

### D13 Interleaving mix algorithm
`POST /api/sessions/mix {bank_id, count=20}` (`count` 1..200): group bank questions by `chapter` (null/blank → "Chưa phân chương"); require ≥ 2 groups; shuffle each group; round-robin over the groups in shuffled group order, taking one question per group per pass until `count` or exhaustion; `shuffle_answers=true`, `mode='practice'`, `source='mix'`, `template_name="Trộn xen kẽ {n} câu · {k} chương"`. Implemented in `backend/src/domain/interleave.rs` with a unit test asserting no two consecutive questions share a chapter when every group has ≥ 2 questions. Limitation: single bank only (cross-bank mixing is not needed by the seed data and was not requested).

### D14 SM-2 and Leitner boxes
`backend/src/domain/sm2.rs` ports `calculateNextReview` exactly (quality again=0, hard=3, good=4, easy=5; `again` → ease −0.2 (min 1.3), interval 0, repetitions 0, lapses+1, next = now + 10 min; otherwise ease += 0.1 − diff·(0.08 + diff·0.02), interval 1 → 6 → round(prev·ease), hard ×0.8 (min 1), easy ×1.3 (min 1)). Progress rows are created on first review (`createInitialCardProgress` equivalents: ease 2.5, interval 0, repetitions 0). Leitner box is derived, not stored: `box(interval_days) = 1 if 0 | 2 if 1..=3 | 3 if 4..=7 | 4 if 8..=21 | 5 if ≥ 22`; unseen cards count as box 1. Rationale: one scheduler (SM-2) owns timing; boxes are a visualization/filter of the same state, so they can never disagree. Alternative rejected: separate Leitner counter per card - two schedulers would drift. The deck page shows "Hộp 1…Hộp 5" counts and lets the user study "Thẻ đến hạn" (default), "Tất cả", or one box.

### D15 Feynman notes and Pomodoro
Notes: one row per (user, target). The exam player and review page show an inspector section "Giải thích theo cách của bạn" with a textarea saved on blur (PUT); the flashcard back shows the same under the meaning. Notes are private to their author and are not exported. Pomodoro: `frontend/app/composables/usePomodoro.ts` holds `{phase:'idle'|'focus'|'break', endsAt:number|null}` in `useState` mirrored to `localStorage` key `exam-studio.pomodoro`; focus = 25 min, break = 5 min, transition automatically; the toolbar shows a ghost button with `mm:ss` (idle label "Pomodoro"), click toggles start/pause, a second small "Đặt lại" appears while running. No backend, no notifications API (tab title gets a `(Nghỉ)` prefix during break).

### D16 Frontend architecture and shell
- `frontend/app/composables/useApi.ts`: `$fetch.create({ baseURL: runtimeConfig.public.apiBase, credentials: 'include', onResponseError → throws ApiError{code,message} })`. `useAuth.ts`: `useState<User|null>('auth-user')`, `fetchMe()` on app mount via `app/plugins/auth.client.ts`, `login/register/logout`. Pages that need a user use `definePageMeta({ middleware: 'auth' })` with `app/middleware/auth.ts` redirecting to `/login?next=`.
- `app/layouts/default.vue`: `aside` 260px (`bg-sidebar`, traffic-light dots, nav: "Trang chủ" `/exams`, "Thư viện" `/library`, "Tài liệu của tôi" `/documents`, "Flashcards" `/flashcards`, "Lịch sử thi" `/history`, section "Môn học" with `MacOSFolderIcon` rows, "Import JSON / Excel" button, user card with "Đăng xuất" or "Đăng nhập"), `header` toolbar (breadcrumb slot, search slot, actions slot, `PomodoroButton`), `main` workspace (`px-8 py-8`), optional `aside` inspector (320px) via a `#inspector` slot.
- Components: `MacOSFolderIcon.vue` (SVG copied 1:1 incl. its two gradients - the request mandates the icon as-is; DESIGNSYSTEM's "no gradients" applies to UI chrome), `FolderCard.vue` (icon, title, metadata line, optional tag, hover actions, 24px grid gap), `UiButton.vue` (variants `primary|secondary|ghost`, radius 12px), `UiInput.vue` (radius 12px, border changes to accent on focus), `UiDialog.vue` (centered, max-w 640px, radius 20px), `UiSkeleton.vue`, `EmptyState.vue` (folder icon, one sentence, one action), `MarkdownView.vue` (`marked` → `DOMPurify.sanitize`), `ContextMenu.vue` (right-click or "…" button).
- Tokens: `app/assets/css/main.css` = `@import "tailwindcss"; @theme { …exact values from globals.css… }` plus the four flip utilities; body font-family `Inter, -apple-system, …`. Headings sentence case; sizes 36/24/18/14/12.
- Pages: `/` → redirect `/exams`; `/login`, `/register`; `/exams?subject=` (subjects grid or banks grid); `/bank/[id]` (tabs "Luyện tập" templates + "Ôn câu hay sai" + "Trộn xen kẽ" actions, "Quản lý câu hỏi", "Câu hay sai"; export menu); `/exam/[sessionId]` (player with inspector: timer, flag, Feynman note); `/result/[sessionId]`; `/review/[sessionId]`; `/history`; `/flashcards`, `/flashcards/[deckId]`; `/library` (two Folder Card sections: "Mẫu luyện tập" and "Tài liệu"), `/library/templates/[id]`, `/library/documents/[id]`; `/documents`, `/documents/new`, `/documents/[id]/edit`.

### D17 Testing strategy
- Backend unit tests next to each `domain/*.rs` (ported from `tests/unit/sm2.test.ts`, `exam-generator.test.ts`, `exam-scorer.test.ts`, `flashcard-io.test.ts`, `validation-export.test.ts`, `rate-limit.test.ts`) plus `freemium.rs` and `interleave.rs` tests. Integration tests in `backend/tests/*.rs` use `#[sqlx::test(migrations = "./migrations")]` (needs `DATABASE_URL` pointing at the Docker DB; sqlx creates and drops a database per test) and `tower::ServiceExt::oneshot` against `build_app`. Gate: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
- Frontend: vitest for `utils/scorer.ts`, `utils/leitner.ts` (box label), `composables/usePomodoro.ts`; `vue-tsc --noEmit`; `eslint .`; `nuxt build`. Playwright E2E in `frontend/tests/e2e/*.spec.ts` against the running stack (`playwright.config.ts` `webServer` array starting `cargo run` in `../backend` and `nuxt dev`), run after `cargo run --bin seed`. Gate: `npm run lint && npm run typecheck && npm run test && npm run build && npm run test:e2e`.

## Risks / Trade-offs

- [sqlx 0.9 / axum 0.8 API drift from the executor's memory] → pin majors in D2, read `cargo doc --open` output for signatures, keep queries non-macro.
- [JWT cannot be revoked before expiry] → 7-day lifetime, logout clears the cookie; acceptable for this product.
- [Last-write-wins session saves] → single-user data; the player serialises PATCH calls.
- [Polymorphic `item_id` without FK] → deletion of items with unlocks is refused (409); unpublishing is the supported path.
- [Preview may cut a Markdown code fence] → accepted; the preview is marked "Xem trước" and the author can arrange paragraphs.
- [Seed is all-or-nothing by user existence] → documented reset `docker compose down -v`.
- [Folder icon gradient vs. "no gradients"] → the request pins the icon; everything else stays flat.
- [In-memory rate limiter resets on restart and is per-process] → fine for one instance; swap for a shared store when scaling.

## Migration Plan

Greenfield: `docker compose up -d db`, `cd backend && cargo run` (runs migrations on start), `cargo run --bin seed`, `cd frontend && npm install && npm run dev`. Rollback = `docker compose down -v`.

## Open Questions

- Whether a public deck should also be listable in `/library` (currently only visible on `/flashcards` as "Bộ thẻ mẫu"). Default chosen: not in the library; does not affect specs for templates/documents.
