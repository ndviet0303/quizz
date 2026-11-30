# Spec Delta

## Purpose

Runs Active Recall practice and timed exam sessions generated from a template, keeps progress on the server so a session survives reloads, scores it on submit, and shows history, result and review.

## ADDED Requirements

### Requirement: Session generation from a template
The system SHALL create a session for a signed-in user from a template they own or a public one by applying each rule in order (matching type/chapter/difficulty, without reusing a question), shuffling questions and choices per the template flags, copying `mode` and `time_limit_seconds`, and storing a full snapshot of the chosen questions.

#### Scenario: Random subset template
- **WHEN** a user starts a template with rule `{type:"default", count:10}` and `shuffle_questions = true` on a 76-question bank
- **THEN** the session has exactly 10 distinct questions and `status = "in_progress"`

#### Scenario: Ordered template
- **WHEN** a template has `shuffle_questions = false` and `shuffle_answers = false`
- **THEN** the questions appear in bank position order with choices in stored order

#### Scenario: No matching questions
- **WHEN** no bank question matches any rule
- **THEN** the response is 400 with message "Ngân hàng này chưa có câu hỏi nào phù hợp với chế độ luyện tập."

#### Scenario: Private template of another user
- **WHEN** a user starts a template that is neither theirs nor public
- **THEN** the response is 404

### Requirement: Persistent progress
The system SHALL accept `user_answers`, `elapsed_seconds` and `flagged_question_ids` updates on an in-progress session and return them on read, and SHALL refuse updates once the session is completed.

#### Scenario: Resume after reload
- **WHEN** the user answers question 3, reloads `/exam/{id}` and the page fetches the session
- **THEN** question 3 shows the saved answer and the timer continues from the saved `elapsed_seconds`

#### Scenario: Update completed session
- **WHEN** a PATCH targets a session with `status = "completed"`
- **THEN** the response is 409 with message "Phiên thi đã hoàn thành."

### Requirement: Server-side scoring on submit
The system SHALL score a submitted session with the ported scorer (choice answers exact or as sets, text answers normalised and matched against accepted variants), store `score`, `correct_count`, `wrong_count`, `unattempted_count`, `ended_at`, clamp `elapsed_seconds` to the time limit, and SHALL be idempotent.

#### Scenario: Mixed answers
- **WHEN** a 4-question session is submitted with 2 correct, 1 wrong and 1 blank answer
- **THEN** the response has `correct_count = 2`, `wrong_count = 1`, `unattempted_count = 1`, `score = 50`

#### Scenario: Text answer normalisation
- **WHEN** the expected answer is `"Hà Nội"` and the user typed `"  hà   nội "`
- **THEN** the question counts as correct

#### Scenario: Multiple-choice set comparison
- **WHEN** the expected answer is `["a","c"]` and the user selected `["c","a"]`
- **THEN** the question counts as correct, while `["a"]` counts as wrong

#### Scenario: Late submit of a timed exam
- **WHEN** a session with `time_limit_seconds = 600` is submitted with `elapsed_seconds = 650`
- **THEN** the stored `elapsed_seconds` is 600 and the session is scored normally

#### Scenario: Double submit
- **WHEN** submit is called twice
- **THEN** both responses carry the same score and `ended_at`

### Requirement: Exam player UI
The frontend SHALL show `/exam/[sessionId]` with a question navigator (numbers, answered state, flag marks), the current question with Markdown, radio/checkbox/text inputs by type, "Câu trước" / "Câu tiếp", a "Nộp bài" button with confirm, and in the right inspector: elapsed time or remaining time for timed exams, a flag toggle, and the Feynman note field.

#### Scenario: Practice mode instant check
- **WHEN** `mode = "practice"` and the user clicks "Kiểm tra đáp án"
- **THEN** the chosen answer is marked correct or wrong immediately, the explanation is shown, and the answer is locked for that question

#### Scenario: Exam mode hides feedback
- **WHEN** `mode = "exam"`
- **THEN** no "Kiểm tra đáp án" button or explanation is shown until the result page

#### Scenario: Timer reaches zero
- **WHEN** a timed exam's remaining time reaches 00:00
- **THEN** the session is submitted automatically and the browser navigates to `/result/{id}`

#### Scenario: Completed session opened in player
- **WHEN** the user opens `/exam/{id}` for a completed session
- **THEN** they are redirected to `/result/{id}`

### Requirement: Result, review and history pages
The frontend SHALL show `/result/[id]` with the title "Kết quả bài thi", the percentage and the counts Đúng / Sai / Chưa làm; `/review/[id]` listing every question with the user's answer, the correct answer and explanation; and `/history` with filters "Tất cả" / "Đang làm dở" / "Đã hoàn thành", each card showing "Thi thử" or "Ôn tập", "Điểm: {score}% ({correct}/{total})" or "Đã làm {attempted}/{total} câu", and actions "Xem kết quả" / "Xem lại" / "Tiếp tục".

#### Scenario: Empty history
- **WHEN** the user has no sessions
- **THEN** `/history` shows "Chưa có phiên thi nào" with the sentence "Hãy chọn một ngân hàng câu hỏi để bắt đầu luyện tập hoặc thi thử." and one action "Về Trang chủ"

#### Scenario: Delete from history
- **WHEN** the user confirms "Bạn có chắc chắn muốn xóa \"{name}\" khỏi lịch sử?"
- **THEN** the session is deleted and removed from the list
