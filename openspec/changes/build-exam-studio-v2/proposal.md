# Proposal

## Why

The reference app `_reference/Exam-Engine` (Next.js + Supabase + IndexedDB) proves the product (quiz, timed exams, SM-2 flashcards, JSON/Excel import) but is tied to Supabase, keeps scoring and the mistake data on the client, and has no community library or paid unlock. Exam Studio v2 rebuilds it on a Rust API + PostgreSQL that owns every rule (auth, scoring, SRS, the 50% freemium gate) and a Nuxt front end that keeps the macOS-Finder design system verbatim. The repo is empty today, so this change bootstraps everything.

## What Changes

- New monorepo layout: `backend/` (Axum + SQLx, migrations in `backend/migrations/`), `frontend/` (Nuxt 4 + Vue 3 + TypeScript + Tailwind v4), `docker-compose.yml` (PostgreSQL 17 on host port 55432), `.env.example`.
- Auth: email + password register/login/logout, Argon2id hashes, HS256 JWT returned in the body and set as an HttpOnly cookie; `Authorization: Bearer` or the cookie authenticates; anonymous users may read the public library only.
- Personal subjects, question banks, exam templates (rules by type/chapter/difficulty, practice/exam mode, time limit, shuffle flags) and questions (`single`, `multiple`, `fill_in_blank`, chapter, difficulty, explanation, image URL).
- JSON and Excel (.xlsx) import/export of banks and flashcard decks, parsed and validated on the backend (ported from `src/lib/export/*` and `src/lib/validation`).
- Idempotent `cargo run --bin seed` that loads `backend/seed/*.json` (copied from `_reference/Exam-Engine/data/`) into a system account and publishes them to the community library.
- Study sessions persisted in PostgreSQL: Active Recall (practice, instant check) and Timed Exam (scored on submit, server-side clamp to the time limit), flags, resume after reload, history, review.
- Flashcards: SM-2 scheduler ported from `src/lib/srs/sm2.ts`, plus Leitner boxes 1-5 derived from the SM-2 interval, per-user progress, due queue.
- Mistake-driven weak-spot drill from per-user `question_stats`; interleaving mix sessions that round-robin across a bank's chapters; Feynman self-explanation notes on questions and cards; client-only Pomodoro 25/5 timer in the toolbar.
- Studocu-style community library: authors publish exam templates and Markdown study documents (optionally attached to a template) as Free or Freemium; listing and detail pages readable without login.
- Freemium gate enforced by the API: freemium items return only the first half (ceil(n/2) questions or Markdown blocks) until the caller is the author or holds a `template_unlocks` row; simulated VietQR checkout creates a pending `orders` row (10,000 VND) and an idempotent confirm endpoint marks it paid and inserts the unlock.
- Design-system shell: 260px sidebar, toolbar (breadcrumb, search, actions, Pomodoro), 8px-grid workspace, optional right inspector, Folder Card grids, tokens copied from `globals.css`, `MacOSFolderIcon` ported 1:1.

Out of scope (deferred, not needed by the request): Supabase sync and guest-to-account migration, share tokens / unlisted links / bank cloning (`0003_share_and_clone.sql`), image upload to object storage (questions keep an `image_url` string), KaTeX math rendering, the per-chapter/difficulty analytics panel (only the mistake list is kept because the drill needs it), bank-to-deck conversion, question reordering, pagination, a real payment gateway, QR image rendering (the simulated payload is shown as text), password reset and email verification.

## Capabilities

### New Capabilities
- `auth`: register, login, logout, current-user lookup, JWT cookie/Bearer, guest access boundary, auth rate limiting.
- `subjects-and-banks`: personal subjects, question banks and exam templates CRUD with ownership checks.
- `questions`: question CRUD inside a bank with type-specific validation.
- `import-export`: JSON/XLSX import and export of banks and decks.
- `seeding`: idempotent seed of sample banks, deck, templates and a document into a system account.
- `study-sessions`: practice and timed-exam sessions generated from templates, persisted progress, server-side scoring, history and review.
- `flashcards-srs`: decks, cards, SM-2 review scheduling, Leitner box derivation, due queue.
- `weak-spot-drill`: per-user mistake statistics and drill sessions built from them.
- `interleaving`: mix sessions that alternate questions across chapters.
- `feynman-notes`: per-user self-explanation notes on questions and cards.
- `pomodoro`: client-side 25/5 focus timer in the toolbar.
- `community-library`: publishing, listing and reading public templates and study documents.
- `freemium-unlock`: free/freemium pricing, 50% gate, simulated VietQR order and unlock.
- `design-system-shell`: layout, tokens, Folder Card grid, states and copy rules the UI must follow.

### Modified Capabilities
(none; the project has no specs yet)

## Impact

- New code only: `backend/**`, `frontend/**`, `docker-compose.yml`, `.env.example`. Nothing imports from `_reference/` (it is git-ignored); seed JSON, the Vocabulary .xlsx fixture, `globals.css` tokens and the folder SVG are copied in.
- Data: 15 PostgreSQL tables (`users`, `subjects`, `question_banks`, `questions`, `exam_templates`, `exam_sessions`, `question_stats`, `flashcard_decks`, `flashcards`, `card_progress`, `feynman_notes`, `study_documents`, `orders`, `template_unlocks`, plus `_sqlx_migrations`).
- API: ~55 JSON endpoints under `/api` on port 8080 (see design.md D4 for the table). The frontend dev server runs on port 3000.
- Dependencies: Rust crates axum, tokio, sqlx (postgres), argon2, jsonwebtoken, calamine, rust_xlsxwriter, tower-http, serde, uuid, chrono, rand; npm packages nuxt, vue, tailwindcss + @tailwindcss/vite, lucide-vue-next, marked, dompurify, vitest, @playwright/test, vue-tsc, @nuxt/eslint.
- Risk: large greenfield surface; mitigated by ordering tasks so each group compiles and is tested before the next, and by porting the reference's algorithms and unit tests instead of inventing them.
