# Spec Delta

## Purpose

Organises a user's study material as subjects (folders) that contain question banks, each with its own exam templates; everything here is private to its owner.

## ADDED Requirements

### Requirement: Subject CRUD
The system SHALL let a signed-in user create, rename, list and delete their own subjects; names are 1-120 characters, slugs are derived from the name, and deleting a subject SHALL delete its banks, questions, templates and sessions.

#### Scenario: Create subject
- **WHEN** a user posts `{name:"Tiếng Nhật"}` to `/api/subjects`
- **THEN** the response is 201 with `slug = "tiếng-nhật"` and `bank_count = 0`

#### Scenario: Duplicate subject name
- **WHEN** the same user creates a second subject whose slug already exists
- **THEN** the response is 409 with message "Môn học này đã tồn tại."

#### Scenario: Delete cascades
- **WHEN** a user deletes a subject that contains two banks
- **THEN** the response is 204 and `GET /api/banks?subject_id=<id>` returns 404 for the subject

### Requirement: Bank CRUD with ownership
The system SHALL let a user create banks inside their subjects, list them with `question_count` and `template_count`, read a bank with its questions and templates, update title/description/version/author, and delete it; another user's bank SHALL answer 404.

#### Scenario: Create and read bank
- **WHEN** a user creates `{subject_id, title:"Đề thi thử 01"}` and then calls `GET /api/banks/{id}`
- **THEN** the detail has `title = "Đề thi thử 01"`, `version = "1.0"`, `questions = []` and `templates = []`

#### Scenario: Foreign bank hidden
- **WHEN** user B calls `GET /api/banks/{id}` for a bank owned by user A
- **THEN** the response is 404

#### Scenario: Bank in a subject the caller does not own
- **WHEN** a user creates a bank with another user's `subject_id`
- **THEN** the response is 404

### Requirement: Exam template CRUD
The system SHALL let the bank owner create, update and delete templates with name, optional description, mode `practice` or `exam`, optional positive `time_limit_seconds`, shuffle flags, and at least one rule `{type, count ≥ 1, chapter?, difficulty?}`; the response SHALL include `pool_count`, the number of distinct bank questions the rules match.

#### Scenario: Template with chapter rule
- **WHEN** the owner creates a template with one rule `{type:"default", count:10, chapter:"Chương 1"}` on a bank with 4 questions in "Chương 1"
- **THEN** the response is 201 with `pool_count = 4`

#### Scenario: Template without rules
- **WHEN** a template is created with `rules: []`
- **THEN** the response is 400 with message "Cần ít nhất một quy tắc lấy câu hỏi."

#### Scenario: Delete template that has unlocks
- **WHEN** the owner deletes a template that has at least one row in `template_unlocks`
- **THEN** the response is 409 with message "Không thể xóa mẫu đề đã có người mở khóa. Hãy chuyển mẫu đề về riêng tư."

### Requirement: Subjects and banks browsing UI
The frontend SHALL show `/exams` as a Folder Card grid of subjects (metadata "{n} ngân hàng") and `/exams?subject=<id>` as a grid of banks (metadata "{n} mục"), with a search input filtering by name, an empty state "Chưa có dữ liệu" / "Chưa có ngân hàng nào", skeleton cards while loading, and context-menu actions for rename/delete with a confirm dialog.

#### Scenario: Empty workspace
- **WHEN** a new user opens `/exams`
- **THEN** they see the folder empty state with the sentence "Bạn chưa có môn học nào." and one action "Thêm môn học"

#### Scenario: Delete bank from context menu
- **WHEN** the user chooses "Xóa ngân hàng" on a bank card and confirms "Bạn có chắc chắn muốn xóa ngân hàng này không? Dữ liệu không thể khôi phục."
- **THEN** the card disappears and the subject's bank count decreases by one

### Requirement: Bank detail page
The frontend SHALL show `/bank/[id]` with a breadcrumb "Trang chủ / {subject} / {bank}", tabs "Luyện tập", "Quản lý câu hỏi", "Câu hay sai", template cards showing mode, time limit and "{pool_count} câu" with a "Bắt đầu" action, and toolbar actions "Mẫu đề mới", "Xuất JSON", "Xuất Excel", "Trộn xen kẽ", "Ôn câu hay sai".

#### Scenario: Start from template
- **WHEN** the owner clicks "Bắt đầu" on a template card
- **THEN** a session is created and the browser navigates to `/exam/{sessionId}`
