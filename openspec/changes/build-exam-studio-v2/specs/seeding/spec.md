# Spec Delta

## Purpose

Populates a fresh database with the sample banks, deck, templates and one study document so the library and flashcards have content on first run.

## ADDED Requirements

### Requirement: Idempotent seed command
The system SHALL provide `cargo run --bin seed` that runs migrations, then creates the system account `seed@exam-studio.local` ("Exam Studio") with its sample content only when that account does not exist, exiting 0 with `already seeded` otherwise.

#### Scenario: First run
- **WHEN** the seed runs on an empty database
- **THEN** it creates subjects "IT Nihongo 2" and "ITSS", banks "IT Nihongo 2" (56 questions, 16 templates) and "UML Trắc nghiệm" (76 questions, 2 templates), the public deck "Từ vựng IT cơ bản" (42 cards), and the document "Hướng dẫn ôn tập UML"

#### Scenario: Second run
- **WHEN** the seed runs again
- **THEN** it prints `already seeded`, exits 0 and row counts are unchanged

### Requirement: Seeded content is published
The seed SHALL publish every template of both banks as public and free, except "Kiểm tra toàn bộ (76 câu)" which SHALL be public and freemium, and SHALL publish the document as public and freemium attached to that template.

#### Scenario: Library after seed
- **WHEN** an anonymous client calls `GET /api/library/templates`
- **THEN** it lists 18 templates, exactly one with `pricing = "freemium"`, and `GET /api/library/documents` lists one document with `pricing = "freemium"` and `template.name = "Kiểm tra toàn bộ (76 câu)"`

#### Scenario: Seed deck visible to users
- **WHEN** a signed-in user calls `GET /api/decks`
- **THEN** the list contains "Từ vựng IT cơ bản" with `is_owner = false`
