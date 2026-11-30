-- Simulated VietQR orders and per-user unlocks. item_id is polymorphic (no FK).

create table orders (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references users(id) on delete cascade,
  item_type text not null check (item_type in ('template', 'document')),
  item_id uuid not null,
  amount_vnd integer not null default 10000,
  currency text not null default 'VND',
  status text not null default 'pending' check (status in ('pending', 'paid')),
  provider text not null default 'vietqr_sim',
  qr_payload text not null,
  created_at timestamptz not null default now(),
  paid_at timestamptz
);
create index idx_orders_lookup on orders(user_id, item_type, item_id, status);

create table template_unlocks (
  user_id uuid not null references users(id) on delete cascade,
  item_type text not null check (item_type in ('template', 'document')),
  item_id uuid not null,
  order_id uuid references orders(id),
  created_at timestamptz not null default now(),
  primary key (user_id, item_type, item_id)
);
