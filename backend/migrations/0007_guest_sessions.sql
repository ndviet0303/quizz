-- Guests (no account) can take free public templates. Their sessions have no owner and are reachable
-- only through the unguessable session id; old ones are pruned when a new guest session starts.
alter table exam_sessions alter column user_id drop not null;

create index idx_sessions_guest_started on exam_sessions(started_at) where user_id is null;
