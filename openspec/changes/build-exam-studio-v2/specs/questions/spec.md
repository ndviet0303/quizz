# Spec Delta

## Purpose

Manages the individual questions inside a bank, with type-specific answer validation so that every stored question can be scored.

## ADDED Requirements

### Requirement: Question types and validation
The system SHALL store questions of `question_type` `single`, `multiple` or `fill_in_blank` with text, optional chapter, difficulty (default "1"), optional explanation and optional image URL, and SHALL reject inputs whose choices/answer do not fit the type.

#### Scenario: Single choice
- **WHEN** the owner posts `{question_type:"single", question:"2+2?", choices:["3","4"], answer:"4"}`
- **THEN** the response is 201 with `position` one greater than the current maximum in the bank

#### Scenario: Single choice answer not among choices
- **WHEN** `answer` is not one of `choices` for a `single` question
- **THEN** the response is 400 with message "Đáp án đúng phải nằm trong danh sách lựa chọn."

#### Scenario: Multiple choice
- **WHEN** the owner posts `{question_type:"multiple", choices:["a","b","c"], answer:["a","c"]}`
- **THEN** the response is 201 and `answer` is stored as the array `["a","c"]`

#### Scenario: Fill in the blank with variants
- **WHEN** the owner posts `{question_type:"fill_in_blank", question:"Thủ đô của Việt Nam?", answer:["Hà Nội","Ha Noi"]}`
- **THEN** the response is 201 with `choices = null`

#### Scenario: Too few choices
- **WHEN** a `single` or `multiple` question has fewer than 2 choices
- **THEN** the response is 400 with message "Vui lòng nhập ít nhất hai lựa chọn."

#### Scenario: Invalid image URL
- **WHEN** `image_url` is `"//evil.example/x.png"` or `"ftp://x"`
- **THEN** the response is 400 with message "Link ảnh không hợp lệ. Vui lòng nhập đường dẫn tương đối bắt đầu bằng / hoặc URL http(s):// hợp lệ."

### Requirement: Question update and delete
The system SHALL let the bank owner update any field of a question (re-validating the whole question) and delete it; sessions already generated SHALL keep their snapshot of the old question.

#### Scenario: Edit after a session exists
- **WHEN** the owner changes the text of a question that appears in an in-progress session
- **THEN** `GET /api/sessions/{id}` still returns the original text in `questions`

#### Scenario: Delete question
- **WHEN** the owner deletes a question
- **THEN** the response is 204 and the bank's `question_count` decreases by one

### Requirement: Question manager UI
The frontend SHALL show the "Quản lý câu hỏi" tab as a list with search, chapter and type filters, a "Thêm câu hỏi mới" dialog, and an edit dialog "Sửa câu hỏi" with the fields Câu hỏi, Hình thức câu hỏi (Một đáp án / Nhiều đáp án / Điền vào chỗ trống), Chương / Chủ đề, Nhãn phân loại (Rule), Độ khó, Link Ảnh (tuỳ chọn), Lựa chọn, Đáp án đúng, Giải thích; question text and explanation render Markdown.

#### Scenario: Add single-choice question
- **WHEN** the user fills the dialog with two choices, marks one as correct and saves
- **THEN** the list shows the new question at the bottom and the bank card count increases

#### Scenario: Missing question text
- **WHEN** the user saves with an empty question field
- **THEN** the dialog shows "Vui lòng nhập nội dung câu hỏi." and nothing is sent
