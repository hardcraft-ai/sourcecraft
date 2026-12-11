-- 0002: the catalogue as real tables. The schema is the truth: every field a column of its type, every list a
-- table with a key to its owner, what may be said kept by references and checks. The JSON store of 0001 is kept
-- aside as json_* until 0003 has moved what it holds and the move is proven; a later migration drops it.

alter table part rename to json_part;
alter table doc rename to json_doc;
alter table price rename to json_price;
alter table fact rename to json_fact;
alter table digest rename to json_digest;
alter table history rename to json_history;
-- Index and sequence names are the schema's, not the table's: they go aside with their tables.
alter index if exists part_pkey rename to json_part_pkey;
alter index if exists doc_pkey rename to json_doc_pkey;
alter index if exists price_pkey rename to json_price_pkey;
alter index if exists price_part rename to json_price_part;
alter index if exists fact_pkey rename to json_fact_pkey;
alter index if exists digest_pkey rename to json_digest_pkey;
alter index if exists history_pkey rename to json_history_pkey;
alter index if exists history_row rename to json_history_row;
alter sequence if exists price_n_seq rename to json_price_n_seq;
alter sequence if exists history_n_seq rename to json_history_n_seq;
drop view if exists parts, offers, prices, lots, needs, facts;
drop trigger if exists keep_part on json_part;
drop trigger if exists keep_doc on json_doc;
drop trigger if exists keep_fact on json_fact;
drop trigger if exists keep_digest on json_digest;
drop function if exists keep_part(), keep_doc(), keep_fact(), keep_digest();

-- Versions and history, for every table alike. Before a change: the version goes up, the time and who are stamped.
-- After it: what the row was goes to history. A change made with psql or an editor is kept the same way.
create table history (
  n bigserial primary key,
  at timestamptz not null default now(),
  who text,
  tbl text not null,
  op text not null check (op in ('UPDATE', 'DELETE')),
  row jsonb not null
);
create index history_row on history (tbl, (row->>'org'), (coalesce(row->>'id', row->>'part', row->>'name', row->>'mpn')), n);

create function stamp() returns trigger language plpgsql as $$
begin
  if tg_op = 'UPDATE' then
    if to_jsonb(new) - 'version' - 'changed' - 'who' = to_jsonb(old) - 'version' - 'changed' - 'who' then
      return new;
    end if;
    new.version := old.version + 1;
  end if;
  new.changed := now();
  new.who := coalesce(nullif(current_setting('sourcecraft.who', true), ''), current_user);
  return new;
end $$;

create function keep() returns trigger language plpgsql as $$
begin
  if tg_op = 'UPDATE' and old.version = new.version then
    return null;
  end if;
  insert into history (who, tbl, op, row)
    values (coalesce(nullif(current_setting('sourcecraft.who', true), ''), current_user), tg_table_name, tg_op, to_jsonb(old));
  return null;
end $$;

-- Every table below gets the three columns and the two triggers from this, at the end of the migration.
create function kept(tbl text) returns void language plpgsql as $$
begin
  execute format('alter table %I add column version integer not null default 1, add column changed timestamptz not null default now(), add column who text', tbl);
  execute format('create trigger stamp_%s before insert or update on %I for each row execute function stamp()', tbl, tbl);
  execute format('create trigger keep_%s after update or delete on %I for each row execute function keep()', tbl, tbl);
end $$;

-- The words that may be said. Tables, not checks, so that a form offers them as a choice and a new word is
-- added on purpose, in one place.

create table lifecycle (
  name text primary key,
  stage text not null check (stage in ('active', 'nrnd', 'last-buy', 'end-of-life', 'obsolete', 'restricted', 'unknown'))
);
insert into lifecycle values
  ('Active', 'active'), ('Not For New Designs', 'nrnd'), ('Not Recommended for New Designs', 'nrnd'),
  ('Last Time Buy', 'last-buy'), ('End of Life', 'end-of-life'), ('Discontinued', 'obsolete'), ('Obsolete', 'obsolete'),
  ('Restricted Availability', 'restricted');

create table seller (
  name text primary key check (name ~ '^[a-z][a-z0-9-]*$'),
  title text not null
);
insert into seller values ('digikey', 'DigiKey'), ('mouser', 'Mouser'), ('jlcpcb', 'JLCPCB'), ('lcsc', 'LCSC'), ('farnell', 'Farnell');

create table alternate_kind (name text primary key, rank integer not null unique, says text not null);
insert into alternate_kind values
  ('equal', 1, 'the same part under another number'),
  ('drop-in', 2, 'fits the board and does the job unchanged'),
  ('pin-compatible', 3, 'fits the footprint; the circuit or the firmware may need a look'),
  ('functional', 4, 'does the job; the board changes');

create table product_state (name text primary key, rank integer not null unique);
insert into product_state values ('poc', 1), ('dev', 2), ('pilot', 3), ('prod', 4), ('obsolete', 5);

create table purchase_state (name text primary key, rank integer not null unique, open boolean not null);
insert into purchase_state values ('draft', 1, true), ('ordered', 2, true), ('received', 3, false), ('cancelled', 4, false);

create table level (name text primary key, rank integer not null unique);
insert into level values ('bad', 1), ('warn', 2), ('info', 3), ('ok', 4);

-- An organisation and what it says of itself.

alter table org add column currency text check (currency ~ '^[A-Z]{3}$');

create table rate (
  org text not null references org on delete cascade,
  currency text not null check (currency ~ '^[A-Z]{3}$'),
  rate numeric not null check (rate > 0),
  primary key (org, currency)
);

create table rate_source (
  org text primary key references org on delete cascade,
  source text not null,
  stated date,
  read date
);

-- Parts.

create table part (
  org text not null references org on delete cascade,
  id text not null check (id ~ '^P[0-9]{4,}$'),
  mpn text not null check (mpn <> ''),
  maker text not null default '',
  description text not null default '',
  category text not null default '',
  package text not null default '',
  lifecycle text references lifecycle on update cascade,
  datasheet text,
  preferred boolean not null default false,
  generic boolean not null default false,
  note text,
  added timestamptz not null default now(),
  rev integer check (rev >= 1),
  footprint text,
  symbol text,
  rohs text, reach text, msl text, eccn text, hts text, origin text,
  primary key (org, id),
  unique (org, mpn, maker)
);

create table part_removed (
  org text not null references org on delete cascade,
  id text not null,
  mpn text not null,
  maker text not null default '',
  at timestamptz not null,
  why text not null,
  primary key (org, id)
);

create table part_link (
  org text not null,
  part text not null,
  n integer not null check (n >= 1),
  url text not null check (url ~ '^https?://'),
  primary key (org, part, n),
  foreign key (org, part) references part on delete cascade on update cascade
);

-- What a seller offers of a part, as last seen; its price breaks.
create table offer (
  org text not null,
  part text not null,
  seller text not null references seller on update cascade,
  code text not null check (code <> ''),
  rank integer not null default 1,
  url text,
  currency text check (currency ~ '^[A-Z]{3}$'),
  moq integer check (moq >= 0),
  stock integer check (stock >= 0),
  packaging text,
  lead_days integer check (lead_days >= 0),
  lifecycle text references lifecycle on update cascade,
  last_buy date,
  basic boolean,
  replacement text,
  not_normally_stocked boolean not null default false,
  rohs text, reach text, msl text, eccn text, hts text, origin text,
  seen timestamptz,
  primary key (org, part, seller, code),
  foreign key (org, part) references part on delete cascade on update cascade
);

create table offer_break (
  org text not null,
  part text not null,
  seller text not null,
  code text not null,
  qty integer not null check (qty >= 1),
  price numeric not null check (price >= 0),
  primary key (org, part, seller, code, qty),
  foreign key (org, part, seller, code) references offer on delete cascade on update cascade
);

create table alternate (
  org text not null,
  part text not null,
  mpn text not null,
  alt_part text,
  kind text references alternate_kind on update cascade,
  differs text,
  note text,
  primary key (org, part, mpn),
  foreign key (org, part) references part on delete cascade on update cascade,
  foreign key (org, alt_part) references part on update cascade deferrable initially deferred
);

-- The search for replacements of a part at risk, and what it found.
create table candidate_search (
  org text not null,
  part text not null,
  found timestamptz not null,
  source text not null,
  primary key (org, part),
  foreign key (org, part) references part on delete cascade on update cascade
);

create table candidate_reason (
  org text not null,
  part text not null,
  n integer not null,
  reason text not null,
  primary key (org, part, n),
  foreign key (org, part) references candidate_search on delete cascade on update cascade
);

create table candidate (
  org text not null,
  part text not null,
  mpn text not null,
  maker text not null default '',
  other_maker boolean not null default false,
  kind text not null references alternate_kind on update cascade,
  package text,
  stock integer check (stock >= 0),
  price numeric check (price >= 0),
  currency text check (currency ~ '^[A-Z]{3}$'),
  status text,
  via text,
  description text,
  url text,
  digikey text,
  rank integer not null,
  chosen_as text,
  primary key (org, part, mpn),
  foreign key (org, part) references candidate_search on delete cascade on update cascade,
  foreign key (org, chosen_as) references part on update cascade deferrable initially deferred
);

-- What to look at before taking a candidate.
create table candidate_check (
  org text not null,
  part text not null,
  mpn text not null,
  n integer not null,
  what text not null,
  primary key (org, part, mpn, n),
  foreign key (org, part, mpn) references candidate on delete cascade on update cascade
);

create table candidate_differs (
  org text not null,
  part text not null,
  mpn text not null,
  n integer not null,
  what text not null,
  primary key (org, part, mpn, n),
  foreign key (org, part, mpn) references candidate on delete cascade on update cascade
);

-- A part's revisions: what its footprint and symbol were at each.
create table part_rev (
  org text not null,
  part text not null,
  rev integer not null check (rev >= 1),
  at timestamptz not null,
  what text not null,
  footprint text,
  footprint_rev integer,
  symbol text,
  symbol_rev integer,
  primary key (org, part, rev),
  foreign key (org, part) references part on delete cascade on update cascade
);

-- The checks of a part's symbol, footprint and model.
create table part_check (
  org text not null,
  part text not null,
  checked date not null,
  fingerprint text not null,
  footprint text,
  symbol text,
  primary key (org, part),
  foreign key (org, part) references part on delete cascade on update cascade
);

create table part_check_line (
  org text not null,
  part text not null,
  n integer not null,
  level text not null references level on update cascade,
  what text not null,
  primary key (org, part, n),
  foreign key (org, part) references part_check on delete cascade on update cascade
);

-- The makers' change notices, and what a seller's own words gave away.
create table pcn (
  org text not null,
  part text not null,
  n integer not null,
  listed date not null,
  date date,
  type text not null,
  what text not null,
  link text,
  primary key (org, part, n),
  foreign key (org, part) references part on delete cascade on update cascade
);

create table notice (
  org text not null,
  part text not null,
  n integer not null,
  at timestamptz not null,
  seller text not null references seller on update cascade,
  kind text not null,
  what text not null,
  link text,
  primary key (org, part, n),
  foreign key (org, part) references part on delete cascade on update cascade
);

-- What the sellers said over time: a line for each look.
create table price_seen (
  n bigserial primary key,
  org text not null,
  part text not null,
  seller text not null references seller on update cascade,
  code text not null,
  at timestamptz not null,
  currency text check (currency ~ '^[A-Z]{3}$'),
  stock integer check (stock >= 0),
  lead_days integer check (lead_days >= 0),
  lifecycle text references lifecycle on update cascade,
  foreign key (org, part) references part on delete cascade on update cascade
);
create index price_seen_part on price_seen (org, part, at);

create table price_seen_break (
  n bigint not null references price_seen on delete cascade,
  qty integer not null check (qty >= 1),
  price numeric not null check (price >= 0),
  primary key (n, qty)
);

-- Products: the boards made.

create table product (
  org text not null references org on delete cascade,
  id text not null check (id ~ '^[a-z0-9][a-z0-9_-]*$'),
  rank integer not null default 1,
  name text not null default '',
  rev text not null default '',
  state text not null references product_state on update cascade,
  build integer not null default 0 check (build >= 0),
  held boolean not null default false,
  bom_file text,
  bom_at timestamptz,
  board_project text,
  board_read date,
  order_on date,
  order_boards integer check (order_boards >= 1),
  primary key (org, id)
);

create table product_state_change (
  org text not null,
  product text not null,
  at timestamptz not null,
  seq integer not null default 1,      -- 2, 3, .. for a change in the same second as the one before
  state text not null references product_state on update cascade,
  primary key (org, product, at, seq),
  foreign key (org, product) references product on delete cascade on update cascade
);

create table bom_line (
  org text not null,
  product text not null,
  refs text not null,
  line integer not null,
  qty integer not null check (qty >= 1),
  value text not null default '',
  footprint text not null default '',
  part text not null,
  part_rev integer,
  primary key (org, product, refs),
  foreign key (org, product) references product on delete cascade on update cascade,
  foreign key (org, part) references part on update cascade
);

create table board_differs (
  org text not null,
  product text not null,
  part text not null,
  what text not null,
  primary key (org, product, part, what),
  foreign key (org, product) references product on delete cascade on update cascade
);

-- What a product's bill cost, each time it was worked out.
create table product_cost (
  org text not null,
  product text not null,
  at timestamptz not null,
  seq integer not null default 1,      -- 2, 3, .. for one worked out in the same second as the one before
  cost numeric not null check (cost >= 0),
  currency text not null check (currency ~ '^[A-Z]{3}$'),
  lines integer not null,
  missing integer not null,
  bill text not null,
  why text not null,
  primary key (org, product, at, seq),
  foreign key (org, product) references product on delete cascade on update cascade
);

-- A board fab's quote: its total, its cost lines, the options chosen, and the figures of the board quoted.
create table quote (
  org text not null,
  product text not null,
  n integer not null check (n >= 1),
  at timestamptz not null,
  quoted_on date,
  fab text not null,
  rev text,
  board text,
  boards integer not null check (boards >= 1),
  total numeric not null check (total >= 0),
  a_board numeric,
  currency text not null check (currency ~ '^[A-Z]{3}$'),
  note text,
  parts_maker text,
  basic_kinds integer, extended_kinds integer, unknown_kinds integer, without_makers_number integer,
  parts_cost_a_board numeric, parts_currency text check (parts_currency ~ '^[A-Z]{3}$'),
  width numeric, height numeric, area_cm2 numeric, layers integer, thickness numeric, shaped boolean,
  cutouts integer, milled_mm numeric, track numeric, clearance numeric, hole numeric, vias integer,
  blind_vias integer, holes integer, parts_front integer, parts_back integer, sides integer, kinds integer,
  smd_joints integer, hole_joints integer, hole_parts integer, not_fitted integer,
  primary key (org, product, n),
  foreign key (org, product) references product on delete cascade on update cascade
);

create table quote_cost (
  org text not null,
  product text not null,
  n integer not null,
  item text not null,
  amount numeric not null,
  primary key (org, product, n, item),
  foreign key (org, product, n) references quote on delete cascade on update cascade
);

create table quote_option (
  org text not null,
  product text not null,
  n integer not null,
  name text not null,
  value text not null,
  primary key (org, product, n, name),
  foreign key (org, product, n) references quote on delete cascade on update cascade
);

-- What is needed and bought, and what is on the shelf.

create table purchase (
  org text not null references org on delete cascade,
  id text not null check (id ~ '^O[0-9]{4,}$'),
  seller text not null references seller on update cascade,
  number text,
  state text not null references purchase_state on update cascade,
  ref text,
  note text,
  created timestamptz not null,
  ordered timestamptz,
  received timestamptz,
  primary key (org, id)
);

create table need (
  org text not null references org on delete cascade,
  id text not null check (id ~ '^N[0-9]{4,}$'),
  part text,
  description text,
  qty numeric not null check (qty > 0),
  project text not null,
  ref text,
  note text,
  added timestamptz not null,
  purchase text,
  primary key (org, id),
  foreign key (org, part) references part on update cascade,
  foreign key (org, purchase) references purchase on update cascade,
  check (part is not null or coalesce(description, '') <> '')
);

create table lot (
  org text not null references org on delete cascade,
  id text not null check (id ~ '^L[0-9]{4,}$'),
  part text not null,
  qty numeric not null check (qty >= 0),
  remaining numeric not null check (remaining >= 0),
  price numeric check (price >= 0),
  currency text check (currency ~ '^[A-Z]{3}$'),
  seller text,
  code text,
  order_number text,
  invoice text,
  owner text,
  place text,
  date date not null,
  ref text,
  note text,
  primary key (org, id),
  foreign key (org, part) references part on update cascade,
  check (remaining <= qty)
);

-- The KiCad library the catalogue keeps: footprints and symbols as KiCad writes them, with the model and pictures.

create table footprint (
  org text not null references org on delete cascade,
  name text not null,
  rev integer not null check (rev >= 1),
  kicad_mod text not null,
  model_name text,
  step text,
  mesh text,
  svg text,
  source text not null,
  taken timestamptz not null,
  primary key (org, name)
);

create table symbol (
  org text not null references org on delete cascade,
  name text not null,
  rev integer not null check (rev >= 1),
  kicad_sym text not null,
  svg text,
  source text not null,
  taken timestamptz not null,
  primary key (org, name)
);

-- The watch's last word: made from the tables, kept so that the pages need not make it again.
create table warning (
  org text not null references org on delete cascade,
  n integer not null,
  part text not null,
  level text not null references level on update cascade,
  what text not null,
  flag text,
  primary key (org, n)
);

create table warning_used_by (
  org text not null,
  n integer not null,
  used_by text not null,
  primary key (org, n, used_by),
  foreign key (org, n) references warning on delete cascade
);

create table watch_run (
  org text primary key references org on delete cascade,
  at timestamptz not null
);

-- Public facts about parts, the same for everyone: read from the makers' documents, in the facts repository.

create table fact (
  maker text not null,
  mpn text not null,
  maker_name text not null,
  description text not null default '',
  lifecycle text references lifecycle on update cascade,
  marking text,
  package text,
  pins integer check (pins >= 1),
  pitch numeric check (pitch > 0),
  body_width numeric check (body_width > 0),
  body_length numeric check (body_length > 0),
  exposed_pad boolean,
  primary key (maker, mpn)
);

create table fact_read (
  maker text not null, mpn text not null, n integer not null,
  doc text not null,
  place text,
  read_on date,
  primary key (maker, mpn, n),
  foreign key (maker, mpn) references fact on delete cascade on update cascade
);

-- Which of the facts a reading gave.
create table fact_read_gave (
  maker text not null, mpn text not null, n integer not null,
  field text not null,
  rank integer not null,
  primary key (maker, mpn, n, field),
  foreign key (maker, mpn, n) references fact_read on delete cascade on update cascade
);

create table fact_design (
  maker text not null, mpn text not null, n integer not null,
  says text not null,
  primary key (maker, mpn, n),
  foreign key (maker, mpn) references fact on delete cascade on update cascade
);

create table fact_footprint (
  maker text not null, mpn text not null, footprint text not null,
  primary key (maker, mpn, footprint),
  foreign key (maker, mpn) references fact on delete cascade on update cascade
);

create table fact_symbol (
  maker text not null, mpn text not null, symbol text not null,
  primary key (maker, mpn, symbol),
  foreign key (maker, mpn) references fact on delete cascade on update cascade
);

-- A digest: a part's document read into plain words (Markdown); a text is a text.
create table digest (
  maker text not null,
  mpn text not null,
  body text not null,
  primary key (maker, mpn)
);

select kept(t) from unnest(array[
  'org', 'rate', 'rate_source', 'lifecycle', 'seller', 'alternate_kind', 'product_state', 'purchase_state', 'level',
  'part', 'part_removed', 'part_link', 'offer', 'offer_break', 'alternate', 'candidate_search', 'candidate_reason',
  'candidate', 'candidate_check', 'candidate_differs', 'part_rev', 'part_check', 'part_check_line', 'pcn', 'notice',
  'product', 'product_state_change', 'bom_line', 'board_differs', 'product_cost', 'quote', 'quote_cost', 'quote_option',
  'purchase', 'need', 'lot', 'footprint', 'symbol', 'fact', 'fact_read', 'fact_design', 'fact_footprint', 'fact_symbol',
  'fact_read_gave', 'digest'
]) t;
drop function kept(text);
