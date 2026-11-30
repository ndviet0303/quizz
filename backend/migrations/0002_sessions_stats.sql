-- Study sessions and per-question statistics.
-- score is double precision (not numeric) so it maps to f64 without extra crates.

create table exam_sessions (
  id uuid primary key default gen_random_uuid(),
  bank_id uuid not null references question_banks(id) on delete cascade,
  template_id uuid references exam_templates(id) on delete set null,
  user_id uuid not null references users(id) on delete cascade,
  mode text not null default 'practice' check (mode in ('practice', 'exam')),
  status text not null default 'in_progress' check (status in ('in_progress', 'completed')),
  time_limit_seconds integer,
  elapsed_seconds integer not null default 0,
  started_at timestamptz not null default now(),
  ended_at timestamptz,
  questions_snapshot jsonb not null,
  user_answers jsonb not null default '{}'::jsonb,
  score double precision,
  correct_count integer not null default 0,
  wrong_count integer not null default 0,
  unattempted_count integer not null default 0,
  source text not null default 'template' check (source in ('template', 'mistake', 'mix')),
  template_name text,
  bank_title text,
  flagged_question_ids jsonb not null default '[]'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table question_stats (
  user_id uuid not null references users(id) on delete cascade,
  bank_id uuid not null references question_banks(id) on delete cascade,
  question_id uuid not null references questions(id) on delete cascade,
  attempts integer not null default 0,
  wrong_count integer not null default 0,
  is_flagged boolean not null default false,
  last_attempted_at timestamptz,
  primary key (user_id, question_id)
);

create index idx_sessions_user_bank on exam_sessions(user_id, bank_id, started_at desc);
create index idx_sessions_bank on exam_sessions(bank_id);
create index idx_sessions_template on exam_sessions(template_id) where template_id is not null;
create index idx_sessions_user_status on exam_sessions(user_id, status);
create index idx_stats_user_bank_wrong on question_stats(user_id, bank_id, wrong_count desc);
create index idx_stats_question on question_stats(question_id);
create index idx_stats_bank on question_stats(bank_id);

create trigger set_exam_sessions_updated_at before update on exam_sessions for each row execute function set_updated_at();
