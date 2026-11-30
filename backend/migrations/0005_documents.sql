-- Markdown study documents, optionally attached to an exam template.

create table study_documents (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  title text not null,
  content_md text not null default '',
  template_id uuid references exam_templates(id) on delete set null,
  is_public boolean not null default false,
  pricing text not null default 'free' check (pricing in ('free', 'freemium')),
  published_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create index idx_documents_user on study_documents(user_id);
create index idx_documents_public on study_documents(is_public, published_at desc);

create trigger set_study_documents_updated_at before update on study_documents for each row execute function set_updated_at();
