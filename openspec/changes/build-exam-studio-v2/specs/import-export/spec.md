# Spec Delta

## Purpose

Moves banks and flashcard decks in and out of the app as JSON or Excel files in the same formats the reference app used, so existing files keep working.

## ADDED Requirements

### Requirement: Bank JSON import
The system SHALL import a bank from a JSON file shaped `{metadata{subject,bankName?,version,author?}, examTemplates[], questions[]}` into the given subject, assigning fresh ids, inferring `question_type` when absent, and adding the three default templates ("Luyện tập nhanh (10 câu)", "Luyện tập tiêu chuẩn (20 câu)", "Luyện tập toàn bộ") when the file has none.

#### Scenario: Import reference bank
- **WHEN** a user uploads `itss_uml.json` with `subject_id`
- **THEN** the response is 201 with 76 questions, 2 templates, every question `question_type = "single"` and `difficulty = "Trung bình"`

#### Scenario: Invalid JSON
- **WHEN** the file is not valid JSON
- **THEN** the response is 400 with message "Invalid JSON format"

#### Scenario: Missing subject metadata
- **WHEN** `metadata.subject` is blank and no `bank_name` is given
- **THEN** the response is 400 with a message naming `metadata.subject`

### Requirement: Bank Excel import
The system SHALL import a bank from an .xlsx whose `Questions` sheet (or first sheet containing a `question` column) has the columns `id,type,difficulty,chapter,question,imageUrl,choices,answer,explanation` (case-insensitive), parsing choices split by `|` or newline or as a JSON array, answers matched against choices, and an optional `Metadata` sheet.

#### Scenario: Pipe-separated choices
- **WHEN** a row has `choices = "A | B | C"` and `answer = "B"`
- **THEN** the question is imported as `single` with choices `["A","B","C"]` and answer `"B"`

#### Scenario: Multi-answer row
- **WHEN** a row has `choices = "A | B | C"` and `answer = "A | C"`
- **THEN** the question is imported as `multiple` with answer `["A","C"]`

#### Scenario: Row without question text
- **WHEN** row 5 has an id or answer but empty question text
- **THEN** the response is 400 with message "Row 5 in Questions sheet is missing \"question\" text"

#### Scenario: File too large or wrong type
- **WHEN** the upload exceeds 5 MB or is neither `.json` nor `.xlsx`
- **THEN** the response is 400 with message "Chỉ hỗ trợ file .json hoặc .xlsx tối đa 5 MB."

### Requirement: Bank export
The system SHALL export a bank as JSON (`{id, metadata, examTemplates, questions}` with camelCase keys identical to the import format) or as .xlsx with `Questions` and `Metadata` sheets, as an attachment named after the bank slug.

#### Scenario: JSON round-trip
- **WHEN** a bank is exported as JSON and the file is imported again into another subject
- **THEN** the new bank has the same number of questions and templates and identical question texts and answers

#### Scenario: Excel export headers
- **WHEN** a bank is exported as xlsx
- **THEN** the `Questions` sheet's first row is exactly `id,type,difficulty,chapter,question,imageUrl,choices,answer,explanation`

### Requirement: Deck import and export
The system SHALL import decks from JSON (`{metadata{title,…}, cards[{front,back,tags?}]}`, single object or array's first element) or .xlsx (`Vocabulary` or first sheet; header aliases such as kanji/front/term, hiragana/reading, meaning/back, note, example, tags, imageUrl; or 2-3 column positional rows) and export them in the same shapes.

#### Scenario: Import reference vocabulary workbook
- **WHEN** a user uploads `Tong_hop_tu_vung_IT_Nihongo.xlsx` with `title = "IT Nihongo"`
- **THEN** the response is 201 with at least one card whose `front.kanji` and `back.meaning` are non-empty

#### Scenario: Row missing meaning
- **WHEN** a row has a front term but no meaning column value
- **THEN** the response is 400 with message "Row {n} is missing flashcard meaning"

### Requirement: Import and export UI
The frontend SHALL offer "Import JSON / Excel" in the sidebar and on bank/flashcard pages as a dialog titled "Import ngân hàng câu hỏi" (or "Import bộ thẻ") with a file picker, subject selector and optional name, show the API error inline, and offer "Xuất JSON" / "Xuất Excel" actions that download the file.

#### Scenario: Import success navigation
- **WHEN** a bank import succeeds from the dialog
- **THEN** the dialog closes and the browser navigates to `/exams?subject=<subject_id>` showing the new bank card
