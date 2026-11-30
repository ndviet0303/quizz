-- Feynman self-explanation notes, one per (user, target).

create table feynman_notes (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  target_type text not null check (target_type in ('question', 'card')),
  target_id uuid not null,
  content text not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (user_id, target_type, target_id)
);

create trigger set_feynman_notes_updated_at before update on feynman_notes for each row execute function set_updated_at();
