# Spec Delta

## Purpose

Provides flashcard decks with SM-2 spaced repetition and Leitner box visualisation so a user reviews each card at the right time.

## ADDED Requirements

### Requirement: Deck and card CRUD
The system SHALL let a user create, update, delete their decks (title required, optional description, subject, visibility `private` or `public`) and cards (front needs at least one of text/kanji/hiragana/image_url; back needs `meaning`), and SHALL list the user's own decks together with all public decks, marking `is_owner`.

#### Scenario: Create deck and card
- **WHEN** a user creates a deck "JLPT N3" and posts a card `{front:{kanji:"情報",hiragana:"じょうほう"}, back:{meaning:"thông tin"}}`
- **THEN** both respond 201 and `GET /api/decks/{id}` returns `card_count = 1` and `due_count = 1`

#### Scenario: Card without front content
- **WHEN** a card is posted with an empty front object
- **THEN** the response is 400 with message "Mặt trước thẻ phải có nội dung"

#### Scenario: Editing a public deck of another user
- **WHEN** user B posts a card to user A's public deck
- **THEN** the response is 404

### Requirement: SM-2 review scheduling
The system SHALL update a card's progress for the caller on `rating` again/hard/good/easy using the SM-2 port: `again` resets repetitions and interval to 0, lowers ease by 0.2 (minimum 1.3), adds a lapse and schedules in 10 minutes; passing ratings advance the interval 1 → 6 → round(previous × ease) days with hard ×0.8 and easy ×1.3 (minimum 1 day) and adjust ease by the SM-2 formula.

#### Scenario: First review good
- **WHEN** an unseen card is rated `good` at time T
- **THEN** progress is `repetitions = 1`, `interval_days = 1`, `ease_factor = 2.5`, `next_review_at = T + 1 day`

#### Scenario: Second review easy
- **WHEN** a card with `repetitions = 1, interval_days = 1, ease_factor = 2.5` is rated `easy`
- **THEN** `interval_days = 8` (round(6 × 1.3)) and `ease_factor = 2.6`

#### Scenario: Again after progress
- **WHEN** a card with `repetitions = 3, interval_days = 15, ease_factor = 2.6` is rated `again` at T
- **THEN** `repetitions = 0`, `interval_days = 0`, `ease_factor = 2.4`, `lapses` increases by 1 and `next_review_at = T + 10 minutes`

#### Scenario: Progress is per user
- **WHEN** users A and B both review the same public card
- **THEN** each sees only their own progress on `GET /api/decks/{id}`

### Requirement: Leitner boxes derived from interval
The system SHALL report a `box` from 1 to 5 for every card, derived from `interval_days` (0 → 1, 1-3 → 2, 4-7 → 3, 8-21 → 4, 22+ → 5; unseen cards → 1), and `box_counts` per deck.

#### Scenario: Box after easy chain
- **WHEN** a card reaches `interval_days = 8`
- **THEN** its `box` is 4

#### Scenario: Box resets on again
- **WHEN** a box-4 card is rated `again`
- **THEN** its `box` is 1

### Requirement: Due queue and study UI
The frontend SHALL show `/flashcards` as a Folder Card grid (own decks, then "Bộ thẻ mẫu" for public decks of others) with "{n} thẻ" and "{n} thẻ cần ôn" / "Đã ôn xong", and `/flashcards/[deckId]` with a flip card, modes "Thẻ đến hạn" (default), "Tất cả" and per-box filters "Hộp 1" … "Hộp 5", rating buttons "Quên" / "Khó" / "Nhớ" / "Dễ" with the next interval label ("10 phút", "1 ngày", "{n} ngày"), and an inspector showing box counts.

#### Scenario: Nothing due
- **WHEN** a deck has no card with `next_review_at <= now`
- **THEN** the page shows "Bạn đã ôn hết thẻ đến hạn." with the action "Ôn tất cả"

#### Scenario: Rating advances queue
- **WHEN** the user rates the current card
- **THEN** the next due card is shown and the inspector box counts update without a full reload
