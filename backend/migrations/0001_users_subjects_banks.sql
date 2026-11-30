-- Users, subjects, question banks, questions, exam templates.

create or replace function set_updated_at()
returns trigger
language plpgsql
as $$
begin
  new.updated_at = now();
  return new;
end;
$$;

create table users (
  id uuid primary key default gen_random_uuid(),
  email text not null,
  password_hash text not null,
  display_name text not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create unique index users_email_lower on users (lower(email));

create table subjects (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  name text not null,
  slug text not null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (user_id, slug)
);

create table question_banks (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  subject_id uuid not null references subjects(id) on delete cascade,
  title text not null,
  description text,
  version text not null default '1.0',
  author text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table questions (
  id uuid primary key default gen_random_uuid(),
  bank_id uuid not null references question_banks(id) on delete cascade,
  user_id uuid not null references users(id) on delete cascade,
  type text not null default 'default',
  question_type text not null default 'single' check (question_type in ('single', 'multiple', 'fill_in_blank')),
  difficulty text not null default '1',
  chapter text,
  question text not null,
  image_url text,
  choices jsonb,
  answer jsonb not null,
  explanation text,
  position integer not null default 0,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table exam_templates (
  id uuid primary key default gen_random_uuid(),
  bank_id uuid not null references question_banks(id) on delete cascade,
  user_id uuid not null references users(id) on delete cascade,
  name text not null,
  description text,
  mode text not null default 'practice' check (mode in ('practice', 'exam')),
  time_limit_seconds integer check (time_limit_seconds is null or time_limit_seconds > 0),
  shuffle_questions boolean not null default true,
  shuffle_answers boolean not null default true,
  rules jsonb not null default '[]'::jsonb,
  is_public boolean not null default false,
  pricing text not null default 'free' check (pricing in ('free', 'freemium')),
  published_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index idx_subjects_user on subjects(user_id);
create index idx_banks_user_subject on question_banks(user_id, subject_id);
create index idx_banks_subject on question_banks(subject_id);
create index idx_questions_bank_pos on questions(bank_id, position);
create index idx_questions_user on questions(user_id);
create index idx_questions_bank_filters on questions(bank_id, type, chapter, difficulty);
create index idx_templates_bank on exam_templates(bank_id);
create index idx_templates_user on exam_templates(user_id);
create index idx_templates_public on exam_templates(is_public, published_at desc);

create trigger set_users_updated_at before update on users for each row execute function set_updated_at();
create trigger set_subjects_updated_at before update on subjects for each row execute function set_updated_at();
create trigger set_question_banks_updated_at before update on question_banks for each row execute function set_updated_at();
create trigger set_questions_updated_at before update on questions for each row execute function set_updated_at();
create trigger set_exam_templates_updated_at before update on exam_templates for each row execute function set_updated_at();
