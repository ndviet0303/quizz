# Spec Delta

## Purpose

Enforces the freemium model on the server: freemium items show only their first half until the reader is the author or has paid the simulated 10,000 VND unlock.

## ADDED Requirements

### Requirement: Entitlement rule
A caller SHALL be entitled to a public item when its pricing is `free`, when the caller is its author, or when a `template_unlocks` row exists for (caller, item_type, item_id); anonymous callers are entitled only to free items.

#### Scenario: Author always sees 100%
- **WHEN** the author of a freemium template with 76 pool questions calls `GET /api/library/templates/{id}`
- **THEN** the response has `entitled = true`, `questions.length = 76`, `pool_count = 76`, `preview_count = 38`

#### Scenario: Free item for anonymous
- **WHEN** an anonymous client reads a free template
- **THEN** `entitled = true` and all pool questions are returned

### Requirement: Template preview is exactly the first half
For a non-entitled caller the system SHALL return only the first `ceil(pool_count / 2)` questions of the template's deterministic pool (rule order, then bank position) and SHALL omit the rest from the response body.

#### Scenario: Anonymous reads freemium template
- **WHEN** an anonymous client reads a freemium template whose pool has 76 questions
- **THEN** `entitled = false`, `questions.length = 38`, and the response body contains none of the 38 locked question ids

#### Scenario: Logged-in but not unlocked
- **WHEN** a signed-in non-author user without an unlock reads the same template
- **THEN** the response is identical in shape to the anonymous one: 38 questions, `entitled = false`

#### Scenario: Odd pool
- **WHEN** the pool has 7 questions
- **THEN** a non-entitled caller receives 4

#### Scenario: Unlocked user
- **WHEN** a user who holds an unlock reads the template
- **THEN** `entitled = true` and all 76 questions are returned

#### Scenario: Sessions respect the gate
- **WHEN** a non-entitled user starts a session from the freemium template whose rule asks for 76 questions
- **THEN** the session contains at most 38 questions, all from the preview half

### Requirement: Document preview is the first half of blocks
For a non-entitled caller the system SHALL split `content_md` into blocks on blank lines and return only the first `ceil(block_count / 2)` blocks joined by blank lines, with `block_count` and `preview_blocks` in the response.

#### Scenario: Anonymous reads freemium document
- **WHEN** a freemium document has 10 blocks
- **THEN** an anonymous reader receives 5 blocks, `block_count = 10`, `preview_blocks = 5`, `entitled = false`, and the text of block 6 is absent from the body

#### Scenario: Author reads own document
- **WHEN** the author reads it through the library endpoint
- **THEN** all 10 blocks are returned with `entitled = true`

### Requirement: Simulated VietQR order
The system SHALL create a pending order of 10,000 VND for a signed-in non-author on a public freemium item, returning the existing pending order when one exists, 409 when already entitled, and 400 when the item is free, not public, or the caller's own.

#### Scenario: Create order
- **WHEN** a user posts `{item_type:"template", item_id}` to `/api/orders`
- **THEN** the response is 201 with `amount_vnd = 10000`, `currency = "VND"`, `status = "pending"` and a non-empty `qr_payload`

#### Scenario: Repeat before paying
- **WHEN** the same user posts the same item again
- **THEN** the response is 200 with the same order id

#### Scenario: Already unlocked
- **WHEN** an unlocked user posts an order for that item
- **THEN** the response is 409 with `error.code = "already_unlocked"`

#### Scenario: Author orders own item
- **WHEN** the author posts an order for their own item
- **THEN** the response is 400 with message "Bạn là tác giả của nội dung này."

### Requirement: Confirm payment and unlock
The system SHALL let the order's owner confirm it, marking it `paid` with `paid_at` and inserting the unlock in the same transaction; confirming twice SHALL return the same result, and another user's order SHALL answer 404.

#### Scenario: Confirm unlocks instantly
- **WHEN** the user posts `/api/orders/{id}/confirm`
- **THEN** the response is 200 with `order.status = "paid"`, `unlocked = true`, and the next `GET /api/library/templates/{item_id}` returns all questions with `entitled = true`

#### Scenario: Confirm twice
- **WHEN** confirm is posted again for the paid order
- **THEN** the response is 200 with the same `paid_at` and only one `template_unlocks` row exists

### Requirement: Unlock UI
The frontend SHALL show on gated detail pages a notice "Xem trước {preview}/{total} câu" (or "đoạn") with a primary button "Mở khóa 10.000 ₫", open a dialog "Thanh toán qua VietQR (mô phỏng)" showing the `qr_payload` in a monospace box and the button "Tôi đã chuyển khoản (mô phỏng)", and after confirmation reload the item showing 100% with the tag "Đã mở khóa".

#### Scenario: Signed-out unlock attempt
- **WHEN** a signed-out visitor clicks "Mở khóa 10.000 ₫"
- **THEN** they are redirected to `/login?next=` the current page

#### Scenario: Full flow
- **WHEN** a signed-in user confirms the simulated transfer
- **THEN** the dialog closes, the notice disappears, the question count equals `pool_count` and the "Luyện tập" button starts a full session
