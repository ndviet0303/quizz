# Spec Delta

## Purpose

Defines the application shell and visual rules every screen must follow so Exam Studio v2 looks and behaves like the macOS-Finder design system of the reference app.

## ADDED Requirements

### Requirement: Fixed four-part layout
Every page SHALL render inside a 260px left sidebar, a top toolbar (breadcrumb, search, actions, Pomodoro only), a workspace on an 8px grid with 32px padding, and an optional right inspector of 320px shown only when a page provides inspector content.

#### Scenario: Shell on every route
- **WHEN** any route under `/exams`, `/bank`, `/exam`, `/flashcards`, `/library`, `/documents`, `/history` renders
- **THEN** the sidebar has computed width 260px, the sidebar background is `rgba(244,245,245,0.8)`, and the inspector is absent unless the page sets it

#### Scenario: Inspector on exam player
- **WHEN** `/exam/[id]` renders
- **THEN** a right inspector is present with timer, flag and note sections and no popup is used for them

### Requirement: Design tokens and typography
The UI SHALL use the Inter font (weights 400-700), sentence-case headings sized 36/24/18/14/12, the single accent `#007aff`, neutral grays, the tokens `--color-sidebar`, `--color-border #d1d1d6`, `--color-muted #8e8e93`, `--color-success #34c759`, `--color-warning #ff9500`, `--color-error #ff3b30`, and radii 20px cards / 12px buttons and inputs / 24px folders / 20px dialogs.

#### Scenario: Token audit
- **WHEN** the built CSS is inspected
- **THEN** `--color-accent` resolves to `#007aff`, `--color-border` to `#d1d1d6` and the body font-family starts with `Inter`

#### Scenario: Headings are sentence case
- **WHEN** any page title renders
- **THEN** it is not styled uppercase and reads in sentence case (for example "Lịch sử thi")

### Requirement: Forbidden visual elements
The UI SHALL NOT use gradients, glassmorphism, purple, orange or pink colours, emojis, decorative illustrations, nested cards, floating or circular buttons, hero banners, or tables for browsing libraries; colour is used only for meaning (accent, success, warning, error).

#### Scenario: Gradient audit
- **WHEN** `grep -r "linear-gradient" frontend/app` runs
- **THEN** the only matches are inside `MacOSFolderIcon.vue`

#### Scenario: No browsing tables
- **WHEN** `/exams`, `/flashcards` or `/library` render with content
- **THEN** no `<table>` element is present in the workspace

### Requirement: Folder Card grid
Libraries of subjects, banks, decks, templates and documents SHALL be CSS grids of Folder Cards (folder icon, title, metadata, optional tag) with 24px gap and auto-fit columns; actions SHALL appear on hover or in a context menu, never as always-visible buttons; selected cards SHALL show a blue border and light blue background.

#### Scenario: Hover reveals actions
- **WHEN** the pointer rests on a bank card
- **THEN** a "…" action affordance appears and the card gains a subtle border and shadow without scaling beyond 1.0

### Requirement: Shared components and states
The frontend SHALL provide and reuse `UiButton` (primary, secondary, ghost), `UiInput`, `UiDialog` (centered, max width 640px), `UiSkeleton`, `EmptyState` (one sentence, one action), `ContextMenu` and `MarkdownView` (sanitised); loading SHALL use skeletons, API failures SHALL show the server message inline near the action, and a lost connection SHALL show "Không thể kết nối tới máy chủ. Vui lòng thử lại." with a "Thử lại" action.

#### Scenario: Offline list
- **WHEN** `GET /api/subjects` fails with a network error
- **THEN** the workspace shows the connection message and "Thử lại" refetches

#### Scenario: Dialog width
- **WHEN** any dialog opens
- **THEN** its panel is centered with max width 640px and radius 20px

### Requirement: Sidebar navigation and account
The sidebar SHALL list "Trang chủ", "Thư viện", "Tài liệu của tôi", "Flashcards", "Lịch sử thi", a "Môn học" section with folder-icon rows and a "+" to add, an "Import JSON / Excel" button, and a bottom account card with the display name and "Đăng xuất", or "Đăng nhập" when signed out; personal entries are hidden for anonymous visitors except "Thư viện" and "Đăng nhập".

#### Scenario: Anonymous sidebar
- **WHEN** a signed-out visitor opens `/library`
- **THEN** the sidebar shows "Thư viện" and "Đăng nhập" and does not list subjects or "Lịch sử thi"

#### Scenario: Selected subject
- **WHEN** the user opens `/exams?subject=<id>`
- **THEN** that subject row is highlighted with the accent background and white text
