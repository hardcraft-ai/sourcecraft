-- 0001: the store as it was before migrations: each thing a row with its JSON body. A database made before
-- migrations is at this one already; 0002-0004 take it to real tables.

create table if not exists meta (key text primary key, value text not null);
create table if not exists org (org text primary key, made timestamptz not null default now());
create table if not exists part (org text not null references org on delete cascade, id text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (org, id));
create table if not exists doc (org text not null references org on delete cascade, name text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (org, name));
create table if not exists price (n bigserial primary key, org text not null references org on delete cascade, part text not null, body json not null);
create index if not exists price_part on price (org, part, n);
create table if not exists fact (maker text not null, mpn text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (maker, mpn));
create table if not exists digest (maker text not null, mpn text not null, body text not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (maker, mpn));
create table if not exists change (n bigserial primary key, at timestamptz not null default now(), org text, who text, message text not null);
create table if not exists history (n bigserial primary key, at timestamptz not null default now(), who text, tbl text not null, op text not null,
  k1 text not null, k2 text not null, version integer, body text);
create index if not exists history_row on history (tbl, k1, k2, n);
create or replace function keep_part() returns trigger language plpgsql as $keep$
begin
  if tg_op = 'UPDATE' and old.body::text = new.body::text then return null; end if;
  insert into history (who, tbl, op, k1, k2, version, body) values (current_setting('sourcecraft.who', true), 'part', tg_op, old.org, old.id, old.version, old.body::text);
  return null;
end $keep$;
create or replace trigger keep_part after update or delete on part for each row execute function keep_part();
create or replace function keep_doc() returns trigger language plpgsql as $keep$
begin
  if tg_op = 'UPDATE' and old.body::text = new.body::text then return null; end if;
  insert into history (who, tbl, op, k1, k2, version, body) values (current_setting('sourcecraft.who', true), 'doc', tg_op, old.org, old.name, old.version, old.body::text);
  return null;
end $keep$;
create or replace trigger keep_doc after update or delete on doc for each row execute function keep_doc();
create or replace function keep_fact() returns trigger language plpgsql as $keep$
begin
  if tg_op = 'UPDATE' and old.body::text = new.body::text then return null; end if;
  insert into history (who, tbl, op, k1, k2, version, body) values (current_setting('sourcecraft.who', true), 'fact', tg_op, old.maker, old.mpn, old.version, old.body::text);
  return null;
end $keep$;
create or replace trigger keep_fact after update or delete on fact for each row execute function keep_fact();
create or replace function keep_digest() returns trigger language plpgsql as $keep$
begin
  if tg_op = 'UPDATE' and old.body::text = new.body::text then return null; end if;
  insert into history (who, tbl, op, k1, k2, version, body) values (current_setting('sourcecraft.who', true), 'digest', tg_op, old.maker, old.mpn, old.version, old.body::text);
  return null;
end $keep$;
create or replace trigger keep_digest after update or delete on digest for each row execute function keep_digest();

create or replace view parts as
  select org, id, body->>'mpn' as mpn, body->>'maker' as maker, body->>'description' as description, body->>'package' as package,
         body->>'lifecycle' as lifecycle, coalesce(body->>'preferred', 'false') = 'true' as preferred, body->>'datasheet' as datasheet, changed
  from part;
create or replace view offers as
  select p.org, p.id as part, p.body->>'mpn' as mpn, s->>'seller' as seller, s->>'code' as code, s->>'stock' as stock, s->>'moq' as moq,
         s->>'currency' as currency, s->'breaks'->0->>1 as price, s->>'seen' as seen
  from part p, json_array_elements(case when json_typeof(p.body->'sources') = 'array' then p.body->'sources' else '[]'::json end) s;
create or replace view prices as
  select org, part, body->>'at' as at, body->>'seller' as seller, body->>'code' as code, body->>'stock' as stock,
         body->>'currency' as currency, body->'breaks'->0->>1 as price
  from price;
create or replace view lots as
  select d.org, l->>'id' as id, l->>'part' as part, l->>'qty' as qty, l->>'left' as remaining, l->>'place' as place, l->>'seller' as seller,
         l->>'order' as order_no, l->>'date' as date, l->>'price' as price, l->>'currency' as currency
  from doc d, json_array_elements(case when json_typeof(d.body->'lots') = 'array' then d.body->'lots' else '[]'::json end) l
  where d.name = 'stock';
create or replace view needs as
  select d.org, n->>'id' as id, n->>'project' as project, n->>'part' as part, n->>'qty' as qty, n->>'order' as order_no, n->>'note' as note
  from doc d, json_array_elements(case when json_typeof(d.body->'needs') = 'array' then d.body->'needs' else '[]'::json end) n
  where d.name = 'needs';
create or replace view facts as
  select maker, mpn, body->>'description' as description, body->'package'->>'name' as package, body->>'lifecycle' as lifecycle, changed
  from fact;
insert into meta (key, value) values ('version', '1') on conflict (key) do update set value = excluded.value;
