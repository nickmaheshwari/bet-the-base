-- The leaderboard (src/leaderboard.rs). Run once in the Supabase dashboard: SQL Editor -> New query -> Run.
-- One row per finished run. There are no accounts yet: `player` is a random id the game keeps in its save,
-- so these rows can be linked to a user once logins exist.

create table if not exists public.scores (
  id         bigint generated always as identity primary key,
  player     text        not null check (char_length(player) between 8 and 64),
  name       text        not null check (char_length(name) between 1 and 16),
  map        int         not null check (map between 0 and 999),
  wave       int         not null check (wave between 1 and 100000),
  kills      int         not null default 0 check (kills >= 0),
  created_at timestamptz not null default now()
);

create index if not exists scores_by_map on public.scores (map, wave desc, kills desc);

-- The game uses the publishable (anon) key, which ships inside the game, so row-level security decides
-- what it may do: read every score and add new ones. No updates or deletes.
alter table public.scores enable row level security;

drop policy if exists "anyone can read scores" on public.scores;
create policy "anyone can read scores" on public.scores for select to anon, authenticated using (true);

drop policy if exists "anyone can post a score" on public.scores;
create policy "anyone can post a score" on public.scores for insert to anon, authenticated with check (true);
