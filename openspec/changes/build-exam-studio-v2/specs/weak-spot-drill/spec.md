# Spec Delta

## Purpose

Tracks which questions each user gets wrong and turns them into a focused drill session so mistakes drive what gets practised next.

## ADDED Requirements

### Requirement: Per-user question statistics
The system SHALL, on every session submit, increment `attempts` for each attempted question, `wrong_count` for each incorrect one, set `last_attempted_at`, and set `is_flagged` for every question id in `flagged_question_ids`, keyed by (user, question).

#### Scenario: Stats after one submit
- **WHEN** a user submits a session with question Q answered wrong and question R flagged but unanswered
- **THEN** `GET /api/banks/{id}/mistakes` lists Q with `attempts = 1, wrong_count = 1` and R with `attempts = 0, wrong_count = 0, is_flagged = true`

#### Scenario: Stats accumulate
- **WHEN** the same user answers Q correctly in a later session
- **THEN** Q shows `attempts = 2, wrong_count = 1`

### Requirement: Mistake drill session
The system SHALL build a practice session from all current bank questions the user has `wrong_count > 0` on, ordered by wrong_count then attempts descending before shuffling, with `source = "mistake"` and `template_name = "Ôn tập {n} câu hay sai"`.

#### Scenario: Drill created
- **WHEN** a user with 5 wrong questions in a bank posts `/api/sessions/mistakes {bank_id}`
- **THEN** the response is 201 with 5 questions, `mode = "practice"`, `template_name = "Ôn tập 5 câu hay sai"`

#### Scenario: No mistakes yet
- **WHEN** the user has no wrong answers in that bank
- **THEN** the response is 400 with message "Bạn chưa có câu hỏi nào trả lời sai trong ngân hàng này."

#### Scenario: Deleted question excluded
- **WHEN** a wrong question has since been deleted from the bank
- **THEN** it is absent from the drill and from the mistakes list

### Requirement: Mistakes tab UI
The frontend SHALL show the bank tab "Câu hay sai" with each question, "Sai {wrong}/{attempts} lượt", an "Đã đánh dấu" tag for flagged ones, and a primary action "Ôn tập {n} câu hay sai"; when empty it SHALL show "Tuyệt vời! Bạn chưa có câu hỏi nào trả lời sai."

#### Scenario: Start drill from tab
- **WHEN** the user clicks "Ôn tập 5 câu hay sai"
- **THEN** the browser navigates to `/exam/{sessionId}` of the new drill session
