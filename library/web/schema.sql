-- The parts library's database: what parts.hardcraft.ai shows, and nothing else. Every table is public by nature: the
-- page's own role reads them all and writes none. library/load.py fills it.
create table if not exists footprint (name text primary key, body text not null, svg text not null);
create table if not exists model (footprint text primary key references footprint, step text not null, png bytea not null);
create table if not exists symbol (name text primary key, svg text not null);
create table if not exists supply (name text primary key, pos int not null, body text not null);
create table if not exists part (
  id text primary key check (id ~ '^[A-Za-z0-9][A-Za-z0-9_.+-]*$'),
  pos int not null,                           -- order on the page, the most used first
  title text not null, grp text not null, words text not null default '',
  symbol text references symbol, body text,   -- the symbol as this part's own, null for a part without one
  footprint text not null references footprint,
  basis text,                                 -- what a part without a datasheet of its own is drawn from
  changed timestamptz not null default now(),
  find text generated always as (regexp_replace(lower(title || ' ' || id || ' ' || footprint || ' ' || grp || ' ' || words), '(\d)\s*x\s*(\d)', '\1x\2', 'g')) stored);
-- The same part from several makers (2N7002, LM358 ...): each has a row, a datasheet and a life of its own. The name of the
-- family is put here only when the pins were found the same (library/load.py, families.json).
alter table part add column if not exists family text;
-- Fingerprints of what is drawn, so that a program that took a part can tell when it has changed.
alter table footprint add column if not exists sum text generated always as (md5(body)) stored;
alter table model add column if not exists sum text generated always as (md5(step)) stored;
alter table part add column if not exists sum text generated always as (md5(coalesce(body, ''))) stored;
-- What was read in the datasheet of a drawn part, as library/agree.py passed it: enough to draw it again.
create table if not exists reading (part text primary key references part on delete cascade, facts jsonb not null);
-- The maker's datasheet the facts were read from. Never filled in from memory or by guess.
create table if not exists source (
  part text primary key references part on delete cascade,
  maker text not null check (maker <> ''), url text not null check (url like 'https://%'), revision text not null check (revision <> ''),
  pins_page int not null check (pins_page > 0), package_page int not null check (package_page > 0),
  package_url text check (package_url like 'https://%'),     -- when the maker draws the package on a sheet of its own
  reads int not null check (reads in (1, 2)),                -- readers working apart who got the same
  note text);
-- When the maker's document was fetched, when it was last seen to say the same (library/refresh.py), and its fingerprint.
alter table source add column if not exists fetched date;
alter table source add column if not exists checked date;
alter table source add column if not exists sha256 text;
-- When the maker gives the pins in a file of its own instead of a page of the datasheet.
alter table source add column if not exists pins_url text check (pins_url like 'https://%');
alter table source add column if not exists pins_doc text;
alter table source alter column pins_page drop not null;
do $$ begin
  alter table source add constraint source_pins check (pins_page is not null or pins_url is not null and pins_doc is not null);
exception when duplicate_object then null; end $$;
-- Boards that were made, soldered and work. same_footprint: the board carried the footprint given here; without it the
-- board proves the part and its pins, not our pads. What stands here is published: only what the reporter wishes shown.
create table if not exists proven (
  id int generated always as identity primary key, part text not null references part on delete cascade,
  same_footprint boolean not null, who text not null check (who <> ''), board text not null check (board <> ''), day date not null,
  link text check (link like 'https://%'), unique (part, board, who));
-- Digests, in our own words, of what the maker writes beside the datasheet: its errata sheets, and its development kits,
-- which show how the part is meant to be used. One row a document, for all the parts it covers.
create table if not exists doc (
  id text primary key check (id ~ '^[A-Za-z0-9][A-Za-z0-9_.+-]*$'), kind text not null check (kind in ('errata', 'kit')),
  maker text not null check (maker <> ''), title text not null check (title <> ''), url text not null check (url like 'https://%'),
  revision text not null, day text, fetched date not null, sha256 text,
  reads int not null check (reads in (1, 2)),               -- 2: another reader held the digest against the document
  covers text[] not null check (cardinality(covers) > 0),   -- how the order numbers of the parts begin, capitals and digits only; =NUMBER is that number alone
  facts jsonb not null);
-- Which parts a document tells of: found by the number, so that a part drawn later has its errata at once.
create or replace view part_doc as
  select p.id as part, d.id as doc from part p join source s on s.part = p.id left join reading r on r.part = p.id
    cross join lateral (select regexp_replace(upper(coalesce(r.facts->>'mpn', p.id)), '[^A-Z0-9]', '', 'g') as mpn) n
    join doc d on d.maker = s.maker and exists (select from unnest(d.covers) c
      where case when c like '=%' then '=' || n.mpn = c else starts_with(n.mpn, c) end);
