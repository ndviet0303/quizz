# Spec Delta

## Purpose

Lets a learner write a short explanation in their own words next to a question or flashcard, applying the Feynman technique, and keeps it private to them.

## ADDED Requirements

### Requirement: Note upsert per target
The system SHALL store at most one note per (user, target_type `question`|`card`, target_id) of up to 4,000 characters, creating or replacing it on PUT and deleting it when the content is blank.

#### Scenario: Create and update
- **WHEN** a user PUTs "Tính sẵn sàng = hệ thống dùng được khi cần" to `/api/notes/question/{id}` and later PUTs a new text
- **THEN** the second response returns the new content and `GET /api/notes?target_type=question&target_ids={id}` returns exactly one note

#### Scenario: Blank content deletes
- **WHEN** a user PUTs `{content:"   "}` for an existing note
- **THEN** the response is 204 and the note no longer appears in the list

#### Scenario: Notes are private
- **WHEN** user B lists notes for a question user A annotated
- **THEN** user B's list is empty

### Requirement: Note field in player, review and flashcards
The frontend SHALL show a section "Giải thích theo cách của bạn" with a textarea in the exam player inspector, on the review page per question, and on the flashcard back, pre-filled with the saved note and saved on blur with a quiet "Đã lưu" caption.

#### Scenario: Save on blur
- **WHEN** the user types a note and focuses elsewhere
- **THEN** a PUT is sent and the caption "Đã lưu" appears for 2 seconds

#### Scenario: Reopen later
- **WHEN** the same question appears in a new session
- **THEN** the textarea already contains the saved note
