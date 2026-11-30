-- Flashcard decks, cards and per-user SM-2 progress.

create table flashcard_decks (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  subject_id uuid references subjects(id) on delete set null,
  title text not null,
  description text,
  version text not null default '1.0',
  visibility text not null default 'private' check (visibility in ('private', 'public')),
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table flashcards (
  id uuid primary key default gen_random_uuid(),
  deck_id uuid not null references flashcard_decks(id) on delete cascade,
  user_id uuid not null references users(id) on delete cascade,
  front jsonb not null,
  back jsonb not null,
  tags text[] not null default '{}',
  position integer not null default 0,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table card_progress (
  user_id uuid not null references users(id) on delete cascade,
  card_id uuid not null references flashcards(id) on delete cascade,
  deck_id uuid not null references flashcard_decks(id) on delete cascade,
  ease_factor double precision not null default 2.5,
  interval_days integer not null default 0,
  repetitions integer not null default 0,
  lapses integer not null default 0,
  next_review_at timestamptz not null default now(),
  last_reviewed_at timestamptz,
  primary key (user_id, card_id)
);

create index idx_decks_user on flashcard_decks(user_id);
create index idx_decks_subject on flashcard_decks(subject_id) where subject_id is not null;
create index idx_flashcards_deck_pos on flashcards(deck_id, position);
create index idx_flashcards_user on flashcards(user_id);
create index idx_card_progress_due on card_progress(user_id, deck_id, next_review_at);
create index idx_card_progress_card on card_progress(card_id);
create index idx_card_progress_deck on card_progress(deck_id);

create trigger set_flashcard_decks_updated_at before update on flashcard_decks for each row execute function set_updated_at();
create trigger set_flashcards_updated_at before update on flashcards for each row execute function set_updated_at();
