# Spec Delta

## Purpose

Builds mixed practice sessions that alternate between a bank's chapters so the learner must switch topics rather than block-practise one.

## ADDED Requirements

### Requirement: Interleaved mix session
The system SHALL create a practice session from a bank the user owns by grouping questions by chapter (blank → "Chưa phân chương"), shuffling each group, and taking questions round-robin across groups until `count` (default 20, 1-200) or exhaustion, with `source = "mix"` and `template_name = "Trộn xen kẽ {n} câu · {k} chương"`.

#### Scenario: Alternating chapters
- **WHEN** a bank has 3 chapters with at least 4 questions each and the user requests `count = 9`
- **THEN** the session has 9 questions and no two consecutive questions share a chapter

#### Scenario: Uneven groups
- **WHEN** chapters hold 5, 1 and 1 questions and `count = 7`
- **THEN** the session has 7 questions and the first three come from three different chapters

#### Scenario: Fewer than two chapters
- **WHEN** every question in the bank has the same chapter or none
- **THEN** the response is 400 with message "Ngân hàng cần ít nhất 2 chương để trộn xen kẽ."

### Requirement: Mix action UI
The frontend SHALL offer "Trộn xen kẽ" on the bank page opening a small dialog with a count input (default 20) and a "Bắt đầu" button, and SHALL show the API error inline when mixing is not possible.

#### Scenario: Start mix
- **WHEN** the user confirms the dialog on a bank with several chapters
- **THEN** the browser navigates to `/exam/{sessionId}` whose header reads "Trộn xen kẽ 20 câu · {k} chương"
