# Spec Delta

## Purpose

Lets authors publish their exam templates and Markdown study documents to a public library that anyone can browse, in the style of Studocu.

## ADDED Requirements

### Requirement: Publish and unpublish templates
The system SHALL let a template's owner set `is_public` and `pricing` (`free` or `freemium`); publishing sets `published_at`, and unpublishing hides the template from the library while keeping existing unlocks.

#### Scenario: Publish free
- **WHEN** the owner PATCHes `{is_public:true, pricing:"free"}`
- **THEN** the template appears in `GET /api/library/templates` with a non-null `published_at`

#### Scenario: Unpublish
- **WHEN** the owner PATCHes `{is_public:false}`
- **THEN** `GET /api/library/templates/{id}` returns 404 for everyone except the owner

### Requirement: Study documents
The system SHALL let a signed-in user create, edit, list and delete Markdown study documents (title 1-200 chars, `content_md`, optional attached template they own or that is public) and publish them with `is_public` and `pricing` like templates; deleting a document with unlocks SHALL be refused with 409.

#### Scenario: Create with attached template
- **WHEN** a user posts `{title:"Ghi chú UML", content_md:"# UML\n\nSơ đồ lớp…", template_id}` with a public template id
- **THEN** the response is 201 and `GET /api/documents/{id}` returns the full `content_md` and the template summary

#### Scenario: Attach a private template of someone else
- **WHEN** `template_id` belongs to another user and is not public
- **THEN** the response is 404

### Requirement: Library listing and search
The system SHALL list public templates and documents newest first with author name, subject/bank, pricing, counts and `entitled`, filtered by `q` against name, title, bank title and subject (case-insensitive), readable without login.

#### Scenario: Search
- **WHEN** an anonymous client calls `GET /api/library/templates?q=uml`
- **THEN** every result's name, bank_title or subject_name contains "uml" ignoring case

#### Scenario: Empty library
- **WHEN** there are no public items
- **THEN** both list endpoints return `[]` and the `/library` page shows "Thư viện chưa có nội dung công khai."

### Requirement: Library detail never exposes answers
The template detail endpoint SHALL return questions without `answer` and `explanation` fields regardless of entitlement.

#### Scenario: Author reads detail
- **WHEN** the author calls `GET /api/library/templates/{id}`
- **THEN** every question object lacks the keys `answer` and `explanation`

### Requirement: Library pages
The frontend SHALL show `/library` with two Folder Card sections "Mẫu luyện tập" and "Tài liệu", each card with author, "{pool_count} câu" or "{block_count} đoạn", and a tag "Miễn phí" or "Freemium"; `/library/templates/[id]` with description, the question list and a "Luyện tập" button (redirecting to login when signed out); `/library/documents/[id]` rendering the Markdown and linking the attached template.

#### Scenario: Signed-out practice attempt
- **WHEN** a signed-out visitor clicks "Luyện tập" on a template detail
- **THEN** they are sent to `/login?next=/library/templates/{id}`

#### Scenario: My documents page
- **WHEN** a signed-in user opens `/documents`
- **THEN** they see their documents as cards with "Công khai" / "Riêng tư" tags, a "Tài liệu mới" action, and an editor at `/documents/[id]/edit` with title, Markdown textarea, live preview, template picker, visibility and pricing controls
