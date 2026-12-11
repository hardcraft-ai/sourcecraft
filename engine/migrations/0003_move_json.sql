-- 0003: what the JSON store of 0001 holds goes into the tables of 0002. First every field the JSON has is checked
-- against what the tables take: a field nowhere taken stops the move and is named, so that nothing is lost unseen.
-- Empty texts become nulls; a word the tables do not know (a lifecycle) is added as 'unknown' to be looked at.

set local sourcecraft.who = 'migration 0003';

-- A lifecycle word as the table says it, whatever its letters' case ('active' is 'Active'); empty is none.
create function pg_temp.life(w text) returns text language sql stable as $$
  select coalesce((select name from lifecycle where lower(name) = lower(nullif(trim(w), ''))), nullif(trim(w), ''))
$$;

do $check$
declare
  odd text;
begin
  select string_agg(distinct w, ', ') into odd from (
    select 'part.' || k as w from json_part, json_object_keys(body) k
      where k not in ('id', 'mpn', 'maker', 'description', 'category', 'package', 'lifecycle', 'datasheet', 'preferred', 'generic',
                      'note', 'added', 'rev', 'cad', 'compliance', 'links', 'sources', 'alternates', 'candidates', 'revs', 'view',
                      'pcns', 'notices')
    union all
    select 'part.cad.' || k from json_part, json_object_keys(case json_typeof(body->'cad') when 'object' then body->'cad' else '{}' end) k
      where k not in ('footprint', 'symbol')
    union all
    select 'part.compliance.' || k from json_part, json_object_keys(case json_typeof(body->'compliance') when 'object' then body->'compliance' else '{}' end) k
      where k not in ('rohs', 'reach', 'msl', 'eccn', 'hts', 'origin')
    union all
    select 'part.sources[].' || k from json_part, json_array_elements(body->'sources') s, json_object_keys(s) k
      where k not in ('seller', 'code', 'url', 'currency', 'moq', 'stock', 'packaging', 'lead_days', 'lifecycle', 'last_buy', 'basic',
                      'replacement', 'signals', 'compliance', 'seen', 'breaks')
    union all
    select 'part.sources[].signals: ' || g from json_part, json_array_elements(body->'sources') s,
           json_array_elements_text(case json_typeof(s->'signals') when 'array' then s->'signals' else '[]' end) g
      where g not in ('not normally stocked')
    union all
    select 'part.alternates[].' || k from json_part, json_array_elements(body->'alternates') a, json_object_keys(a) k
      where k not in ('mpn', 'part', 'kind', 'differs', 'note')
    union all
    select 'part.candidates.' || k from json_part, json_object_keys(case json_typeof(body->'candidates') when 'object' then body->'candidates' else '{}' end) k
      where k not in ('found', 'from', 'why', 'list')
    union all
    select 'part.candidates.list[].' || k from json_part, json_array_elements(body->'candidates'->'list') c, json_object_keys(c) k
      where k not in ('mpn', 'maker', 'other_maker', 'kind', 'package', 'stock', 'price', 'currency', 'status', 'via', 'description',
                      'url', 'digikey', 'differs', 'check', 'chosen', 'part')
    union all
    select 'part.revs[].' || k from json_part, json_array_elements(body->'revs') r, json_object_keys(r) k
      where k not in ('rev', 'at', 'what', 'footprint', 'footprint_rev', 'symbol', 'symbol_rev')
    union all
    select 'part.view.' || k from json_part, json_object_keys(case json_typeof(body->'view') when 'object' then body->'view' else '{}' end) k
      where k not in ('checked', 'checks', 'fingerprint', 'footprint', 'symbol')
    union all
    select 'part.view.checks[].' || k from json_part, json_array_elements(body->'view'->'checks') c, json_object_keys(c) k
      where k not in ('level', 'what')
    union all
    select 'part.pcns[].' || k from json_part, json_array_elements(body->'pcns') p, json_object_keys(p) k
      where k not in ('date', 'listed', 'type', 'what', 'link')
    union all
    select 'part.notices[].' || k from json_part, json_array_elements(body->'notices') p, json_object_keys(p) k
      where k not in ('at', 'seller', 'kind', 'what', 'link')
    union all
    select 'doc ' || name from json_doc
      where name not in ('catalogue', 'needs', 'products', 'stock', 'watch') and name not like 'lib-fp-%' and name not like 'lib-sym-%'
    union all
    select 'doc ' || name || '.' || k from json_doc, json_object_keys(body) k
      where (name = 'catalogue' and k not in ('currency', 'rates', 'rates_from', 'rates_on', 'rates_read', 'removed'))
         or (name = 'needs' and k not in ('needs', 'orders'))
         or (name = 'products' and k not in ('products'))
         or (name = 'stock' and k not in ('lots'))
         or (name = 'watch' and k not in ('at', 'warnings'))
         or (name like 'lib-fp-%' and k not in ('footprint', 'rev', 'kicad_mod', 'model_name', 'step', 'mesh', 'svg', 'source', 'taken'))
         or (name like 'lib-sym-%' and k not in ('symbol', 'rev', 'kicad_sym', 'svg', 'source', 'taken'))
    union all
    select 'products[].' || k from json_doc, json_array_elements(body->'products') p, json_object_keys(p) k
      where name = 'products' and k not in ('id', 'name', 'rev', 'state', 'states', 'build', 'held', 'bom', 'bom_from', 'board', 'order',
                                            'costs', 'quotes')
    union all
    select 'products[].bom[].' || k from json_doc, json_array_elements(body->'products') p, json_array_elements(p->'bom') b, json_object_keys(b) k
      where name = 'products' and k not in ('refs', 'qty', 'value', 'footprint', 'part', 'part_rev')
    union all
    select 'products[].quotes[].' || k from json_doc, json_array_elements(body->'products') p, json_array_elements(p->'quotes') q, json_object_keys(q) k
      where name = 'products' and k not in ('at', 'on', 'fab', 'rev', 'board', 'boards', 'total', 'a_board', 'currency', 'note', 'parts',
                                            'figures', 'lines', 'options')
    union all
    select 'products[].quotes[].figures.' || k from json_doc, json_array_elements(body->'products') p, json_array_elements(p->'quotes') q, json_object_keys(q->'figures') k
      where name = 'products' and k not in ('width', 'height', 'area_cm2', 'layers', 'thickness', 'shaped', 'cutouts', 'milled_mm', 'track',
                                            'clearance', 'hole', 'vias', 'blind_vias', 'holes', 'parts_front', 'parts_back', 'sides', 'kinds',
                                            'smd_joints', 'hole_joints', 'hole_parts', 'not_fitted')
    union all
    select 'products[].quotes[].parts.' || k from json_doc, json_array_elements(body->'products') p, json_array_elements(p->'quotes') q, json_object_keys(q->'parts') k
      where name = 'products' and k not in ('maker', 'basic_kinds', 'extended_kinds', 'unknown', 'without_makers_number', 'cost_a_board', 'currency')
    union all
    select 'products[].costs[].' || k from json_doc, json_array_elements(body->'products') p, json_array_elements(p->'costs') c, json_object_keys(c) k
      where name = 'products' and k not in ('at', 'v', 'currency', 'lines', 'missing', 'bill', 'why')
    union all
    select 'needs[].' || k from json_doc, json_array_elements(body->'needs') n, json_object_keys(n) k
      where name = 'needs' and k not in ('id', 'project', 'part', 'description', 'qty', 'ref', 'note', 'added', 'order')
    union all
    select 'orders[].' || k from json_doc, json_array_elements(body->'orders') o, json_object_keys(o) k
      where name = 'needs' and k not in ('id', 'ref', 'seller', 'number', 'state', 'created', 'ordered', 'received', 'note')
    union all
    select 'lots[].' || k from json_doc, json_array_elements(body->'lots') l, json_object_keys(l) k
      where name = 'stock' and k not in ('id', 'part', 'qty', 'left', 'price', 'currency', 'seller', 'code', 'order', 'invoice', 'owner',
                                         'place', 'date', 'ref', 'note')
    union all
    select 'warnings[].' || k from json_doc, json_array_elements(body->'warnings') w, json_object_keys(w) k
      where name = 'watch' and k not in ('part', 'level', 'what', 'flag', 'used_by')
    union all
    select 'price.' || k from json_price, json_object_keys(body) k
      where k not in ('at', 'seller', 'code', 'currency', 'stock', 'lead_days', 'lifecycle', 'breaks')
    union all
    select 'fact.' || k from json_fact, json_object_keys(body) k
      where k not in ('maker', 'mpn', 'description', 'lifecycle', 'marking', 'package', 'read', 'design', 'footprints', 'symbols')
    union all
    select 'fact.package.' || k from json_fact, json_object_keys(case json_typeof(body->'package') when 'object' then body->'package' else '{}' end) k
      where k not in ('name', 'pins', 'pitch', 'body', 'exposed_pad')
    union all
    select 'fact.read[].' || k from json_fact, json_array_elements(body->'read') r, json_object_keys(r) k
      where k not in ('doc', 'where', 'on', 'facts')
  ) x;
  if odd is not null then
    raise exception 'fields the tables do not take: %', odd;
  end if;
end $check$;

-- Words not known yet, kept so that the references hold; 'unknown' says they are to be looked at.
insert into lifecycle (name, stage)
  select distinct w, 'unknown' from (
    select pg_temp.life(body->>'lifecycle') w from json_part
    union all select pg_temp.life(s->>'lifecycle') from json_part, json_array_elements(body->'sources') s
    union all select pg_temp.life(body->>'lifecycle') from json_price
    union all select pg_temp.life(body->>'lifecycle') from json_fact
  ) x
  where w is not null
on conflict do nothing;

-- Organisations.
update org set currency = coalesce(nullif(d.body->>'currency', ''), 'EUR') from json_doc d where d.org = org.org and d.name = 'catalogue';

insert into rate (org, currency, rate)
  select d.org, k, v::text::numeric from json_doc d, json_each(d.body->'rates') e(k, v) where d.name = 'catalogue' and json_typeof(d.body->'rates') = 'object';
insert into rate_source (org, source, stated, read)
  select org, body->>'rates_from', nullif(body->>'rates_on', '')::date, nullif(body->>'rates_read', '')::timestamptz
  from json_doc where name = 'catalogue' and coalesce(body->>'rates_from', '') <> '';

-- Parts.
insert into part (org, id, mpn, maker, description, category, package, lifecycle, datasheet, preferred, generic, note, added, rev,
                  footprint, symbol, rohs, reach, msl, eccn, hts, origin)
  select org, id, body->>'mpn', coalesce(body->>'maker', ''), coalesce(body->>'description', ''), coalesce(body->>'category', ''),
         coalesce(body->>'package', ''), pg_temp.life(body->>'lifecycle'), nullif(body->>'datasheet', ''),
         coalesce((body->>'preferred')::boolean, false), coalesce((body->>'generic')::boolean, false), nullif(body->>'note', ''),
         coalesce(nullif(body->>'added', '')::timestamptz, changed), (body->>'rev')::integer,
         nullif(body->'cad'->>'footprint', ''), nullif(body->'cad'->>'symbol', ''),
         nullif(body->'compliance'->>'rohs', ''), nullif(body->'compliance'->>'reach', ''), nullif(body->'compliance'->>'msl', ''),
         nullif(body->'compliance'->>'eccn', ''), nullif(body->'compliance'->>'hts', ''), nullif(body->'compliance'->>'origin', '')
  from json_part;

insert into part_removed (org, id, mpn, maker, at, why)
  select d.org, r->>'id', r->>'mpn', coalesce(r->>'maker', ''), (r->>'at')::timestamptz, coalesce(r->>'why', '')
  from json_doc d, json_array_elements(d.body->'removed') r where d.name = 'catalogue';

insert into part_link (org, part, n, url)
  select p.org, p.id, l.n, l.url
  from json_part p, json_array_elements_text(case json_typeof(p.body->'links') when 'array' then p.body->'links' else '[]' end) with ordinality l(url, n);

-- One offer per seller's code: where a part says the same code twice, the one seen last is kept.
insert into offer (org, part, seller, code, url, currency, moq, stock, packaging, lead_days, lifecycle, last_buy, basic, replacement,
                   not_normally_stocked, rohs, reach, msl, eccn, hts, origin, seen)
  select distinct on (p.org, p.id, s->>'seller', s->>'code')
         p.org, p.id, s->>'seller', s->>'code', nullif(s->>'url', ''), nullif(s->>'currency', ''),
         round((s->>'moq')::numeric)::integer, round((s->>'stock')::numeric)::integer, nullif(s->>'packaging', ''),
         round((s->>'lead_days')::numeric)::integer, pg_temp.life(s->>'lifecycle'), nullif(s->>'last_buy', '')::date,
         (s->>'basic')::boolean, nullif(s->>'replacement', ''),
         coalesce((s->'signals')::jsonb ? 'not normally stocked', false),
         nullif(s->'compliance'->>'rohs', ''), nullif(s->'compliance'->>'reach', ''), nullif(s->'compliance'->>'msl', ''),
         nullif(s->'compliance'->>'eccn', ''), nullif(s->'compliance'->>'hts', ''), nullif(s->'compliance'->>'origin', ''),
         nullif(s->>'seen', '')::timestamptz
  from json_part p, json_array_elements(p.body->'sources') s
  order by p.org, p.id, s->>'seller', s->>'code', nullif(s->>'seen', '')::timestamptz desc nulls last;

insert into offer_break (org, part, seller, code, qty, price)
  select distinct on (o.org, o.part, o.seller, o.code, round((b->>0)::numeric)::integer)
         o.org, o.part, o.seller, o.code, round((b->>0)::numeric)::integer, (b->>1)::numeric
  from offer o
  join json_part p on p.org = o.org and p.id = o.part
  cross join json_array_elements(p.body->'sources') s
  cross join json_array_elements(case json_typeof(s->'breaks') when 'array' then s->'breaks' else '[]' end) b
  where s->>'seller' = o.seller and s->>'code' = o.code and nullif(s->>'seen', '')::timestamptz is not distinct from o.seen
  order by 1, 2, 3, 4, 5;

insert into alternate (org, part, mpn, alt_part, kind, differs, note)
  select p.org, p.id, a->>'mpn', nullif(a->>'part', ''), nullif(a->>'kind', ''), nullif(a->>'differs', ''), nullif(a->>'note', '')
  from json_part p, json_array_elements(p.body->'alternates') a;

insert into candidate_search (org, part, found, source)
  select org, id, (body->'candidates'->>'found')::timestamptz, body->'candidates'->>'from'
  from json_part where json_typeof(body->'candidates') = 'object';

insert into candidate_reason (org, part, n, reason)
  select p.org, p.id, w.n, w.reason
  from json_part p, json_array_elements_text(p.body->'candidates'->'why') with ordinality w(reason, n)
  where json_typeof(p.body->'candidates') = 'object';

insert into candidate (org, part, mpn, maker, other_maker, kind, package, stock, price, currency, status, via, description, url, digikey,
                       chosen_as, check_note)
  select distinct on (p.org, p.id, c->>'mpn')
         p.org, p.id, c->>'mpn', coalesce(c->>'maker', ''), coalesce((c->>'other_maker')::boolean, false), c->>'kind',
         nullif(c->>'package', ''), round((c->>'stock')::numeric)::integer, (c->>'price')::numeric, nullif(c->>'currency', ''),
         nullif(c->>'status', ''), nullif(c->>'via', ''), nullif(c->>'description', ''), nullif(c->>'url', ''), nullif(c->>'digikey', ''),
         case when coalesce((c->>'chosen')::boolean, false) then nullif(c->>'part', '') end, nullif(c->>'check', '')
  from json_part p, json_array_elements(p.body->'candidates'->'list') c
  where json_typeof(p.body->'candidates') = 'object'
  order by p.org, p.id, c->>'mpn';

insert into candidate_differs (org, part, mpn, n, what)
  select distinct on (p.org, p.id, c->>'mpn', d.n) p.org, p.id, c->>'mpn', d.n, d.what
  from json_part p, json_array_elements(p.body->'candidates'->'list') c,
       json_array_elements_text(case json_typeof(c->'differs') when 'array' then c->'differs' else '[]' end) with ordinality d(what, n)
  where json_typeof(p.body->'candidates') = 'object';

insert into part_rev (org, part, rev, at, what, footprint, footprint_rev, symbol, symbol_rev)
  select p.org, p.id, (r->>'rev')::integer, (r->>'at')::timestamptz, coalesce(r->>'what', ''), nullif(r->>'footprint', ''),
         (r->>'footprint_rev')::integer, nullif(r->>'symbol', ''), (r->>'symbol_rev')::integer
  from json_part p, json_array_elements(p.body->'revs') r;

insert into part_check (org, part, checked, fingerprint, footprint, symbol)
  select org, id, (body->'view'->>'checked')::timestamptz, body->'view'->>'fingerprint', nullif(body->'view'->>'footprint', ''),
         nullif(body->'view'->>'symbol', '')
  from json_part where json_typeof(body->'view') = 'object';

insert into part_check_line (org, part, n, level, what)
  select p.org, p.id, c.n, c.line->>'level', c.line->>'what'
  from json_part p, json_array_elements(p.body->'view'->'checks') with ordinality c(line, n)
  where json_typeof(p.body->'view') = 'object';

insert into pcn (org, part, n, listed, date, type, what, link)
  select p.org, p.id, x.n, (x.e->>'listed')::date, nullif(x.e->>'date', '')::date, x.e->>'type', x.e->>'what', nullif(x.e->>'link', '')
  from json_part p, json_array_elements(p.body->'pcns') with ordinality x(e, n);

insert into notice (org, part, n, at, seller, kind, what, link)
  select p.org, p.id, x.n, (x.e->>'at')::timestamptz, x.e->>'seller', x.e->>'kind', x.e->>'what', nullif(x.e->>'link', '')
  from json_part p, json_array_elements(p.body->'notices') with ordinality x(e, n);

-- The sellers' words over time, in the order they came; lines of parts no longer in the catalogue go with them.
insert into price_seen (n, org, part, seller, code, at, currency, stock, lead_days, lifecycle)
  select r.n, r.org, r.part, r.body->>'seller', r.body->>'code', (r.body->>'at')::timestamptz, nullif(r.body->>'currency', ''),
         round((r.body->>'stock')::numeric)::integer, round((r.body->>'lead_days')::numeric)::integer, pg_temp.life(r.body->>'lifecycle')
  from json_price r
  where exists (select 1 from part p where p.org = r.org and p.id = r.part);
select setval(pg_get_serial_sequence('price_seen', 'n'), coalesce((select max(n) from price_seen), 1));

insert into price_seen_break (n, qty, price)
  select distinct on (r.n, round((b->>0)::numeric)::integer) r.n, round((b->>0)::numeric)::integer, (b->>1)::numeric
  from json_price r join price_seen s on s.n = r.n,
       json_array_elements(case json_typeof(r.body->'breaks') when 'array' then r.body->'breaks' else '[]' end) b
  order by 1, 2;

-- Products.
insert into product (org, id, name, rev, state, build, held, bom_file, bom_at, board_project, board_read, order_on, order_boards)
  select d.org, p->>'id', coalesce(p->>'name', ''), coalesce(p->>'rev', ''), p->>'state', coalesce((p->>'build')::integer, 0),
         coalesce((p->>'held')::boolean, false), nullif(p->'bom_from'->>'file', ''), nullif(p->'bom_from'->>'at', '')::timestamptz,
         nullif(p->'board'->>'project', ''), nullif(p->'board'->>'read', '')::date, nullif(p->'order'->>'on', '')::date,
         (p->'order'->>'boards')::integer
  from json_doc d, json_array_elements(d.body->'products') p where d.name = 'products';

insert into product_state_change (org, product, at, state)
  select distinct on (d.org, p->>'id', (s->>'at')::timestamptz) d.org, p->>'id', (s->>'at')::timestamptz, s->>'state'
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'states') s where d.name = 'products';

insert into bom_line (org, product, refs, qty, value, footprint, part, part_rev)
  select d.org, p->>'id', b->>'refs', (b->>'qty')::integer, coalesce(b->>'value', ''), coalesce(b->>'footprint', ''), b->>'part',
         (b->>'part_rev')::integer
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'bom') b where d.name = 'products';

insert into board_differs (org, product, part, what)
  select distinct d.org, p->>'id', x->>'part', x->>'what'
  from json_doc d, json_array_elements(d.body->'products') p,
       json_array_elements(case json_typeof(p->'board'->'differs') when 'array' then p->'board'->'differs' else '[]' end) x
  where d.name = 'products';

insert into product_cost (org, product, at, cost, currency, lines, missing, bill, why)
  select distinct on (d.org, p->>'id', (c->>'at')::timestamptz)
         d.org, p->>'id', (c->>'at')::timestamptz, (c->>'v')::numeric, c->>'currency', (c->>'lines')::integer, (c->>'missing')::integer,
         c->>'bill', coalesce(c->>'why', '')
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'costs') c where d.name = 'products';

insert into quote (org, product, n, at, quoted_on, fab, rev, board, boards, total, a_board, currency, note,
                   parts_maker, basic_kinds, extended_kinds, unknown_kinds, without_makers_number, parts_cost_a_board, parts_currency,
                   width, height, area_cm2, layers, thickness, shaped, cutouts, milled_mm, track, clearance, hole, vias, blind_vias, holes,
                   parts_front, parts_back, sides, kinds, smd_joints, hole_joints, hole_parts, not_fitted)
  select d.org, p->>'id', q.n, (q.e->>'at')::timestamptz, nullif(q.e->>'on', '')::date, q.e->>'fab', nullif(q.e->>'rev', ''),
         nullif(q.e->>'board', ''), (q.e->>'boards')::integer, (q.e->>'total')::numeric, (q.e->>'a_board')::numeric, q.e->>'currency',
         nullif(q.e->>'note', ''),
         q.e->'parts'->>'maker', (q.e->'parts'->>'basic_kinds')::integer, (q.e->'parts'->>'extended_kinds')::integer,
         (q.e->'parts'->>'unknown')::integer, (q.e->'parts'->>'without_makers_number')::integer,
         (q.e->'parts'->>'cost_a_board')::numeric, nullif(q.e->'parts'->>'currency', ''),
         (f->>'width')::numeric, (f->>'height')::numeric, (f->>'area_cm2')::numeric, (f->>'layers')::integer, (f->>'thickness')::numeric,
         (f->>'shaped')::boolean, (f->>'cutouts')::integer, (f->>'milled_mm')::numeric, (f->>'track')::numeric,
         (f->>'clearance')::numeric, (f->>'hole')::numeric, (f->>'vias')::integer, (f->>'blind_vias')::integer, (f->>'holes')::integer,
         (f->>'parts_front')::integer, (f->>'parts_back')::integer, (f->>'sides')::integer, (f->>'kinds')::integer,
         (f->>'smd_joints')::integer, (f->>'hole_joints')::integer, (f->>'hole_parts')::integer, (f->>'not_fitted')::integer
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'quotes') with ordinality q(e, n),
       lateral (select q.e->'figures' as f) x
  where d.name = 'products';

insert into quote_cost (org, product, n, item, amount)
  select d.org, p->>'id', q.n, k, v::text::numeric
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'quotes') with ordinality q(e, n),
       json_each(case json_typeof(q.e->'lines') when 'object' then q.e->'lines' else '{}' end) l(k, v)
  where d.name = 'products';

insert into quote_option (org, product, n, name, value)
  select d.org, p->>'id', q.n, k, v
  from json_doc d, json_array_elements(d.body->'products') p, json_array_elements(p->'quotes') with ordinality q(e, n),
       json_each_text(case json_typeof(q.e->'options') when 'object' then q.e->'options' else '{}' end) o(k, v)
  where d.name = 'products';

-- Purchases, needs and lots. A purchase's state said in Finnish is said in the words of the table.
insert into purchase (org, id, seller, number, state, ref, note, created, ordered, received)
  select d.org, o->>'id', o->>'seller', nullif(o->>'number', ''),
         case lower(o->>'state') when 'saatu' then 'received' when 'peruttu' then 'cancelled' when 'tilattu' then 'ordered'
                                 when '' then 'draft' else lower(o->>'state') end,
         nullif(o->>'ref', ''), nullif(o->>'note', ''), (o->>'created')::timestamptz, nullif(o->>'ordered', '')::timestamptz,
         nullif(o->>'received', '')::timestamptz
  from json_doc d, json_array_elements(d.body->'orders') o where d.name = 'needs';

insert into need (org, id, part, description, qty, project, ref, note, added, purchase)
  select d.org, n->>'id', nullif(n->>'part', ''), nullif(n->>'description', ''), (n->>'qty')::numeric, n->>'project', nullif(n->>'ref', ''),
         nullif(n->>'note', ''), (n->>'added')::timestamptz, nullif(n->>'order', '')
  from json_doc d, json_array_elements(d.body->'needs') n where d.name = 'needs';

insert into lot (org, id, part, qty, remaining, price, currency, seller, code, order_number, invoice, owner, place, date, ref, note)
  select d.org, l->>'id', l->>'part', (l->>'qty')::numeric, (l->>'left')::numeric, (l->>'price')::numeric, nullif(l->>'currency', ''),
         nullif(l->>'seller', ''), nullif(l->>'code', ''), nullif(l->>'order', ''), nullif(l->>'invoice', ''), nullif(l->>'owner', ''),
         nullif(l->>'place', ''), (l->>'date')::date, nullif(l->>'ref', ''), nullif(l->>'note', '')
  from json_doc d, json_array_elements(d.body->'lots') l where d.name = 'stock';

-- The library.
insert into footprint (org, name, rev, kicad_mod, model_name, step, mesh, svg, source, taken)
  select org, body->>'footprint', (body->>'rev')::integer, body->>'kicad_mod', nullif(body->>'model_name', ''), nullif(body->>'step', ''),
         nullif(body->>'mesh', ''), nullif(body->>'svg', ''), body->>'source', (body->>'taken')::timestamptz
  from json_doc where name like 'lib-fp-%';

insert into symbol (org, name, rev, kicad_sym, svg, source, taken)
  select org, body->>'symbol', (body->>'rev')::integer, body->>'kicad_sym', nullif(body->>'svg', ''), body->>'source',
         (body->>'taken')::timestamptz
  from json_doc where name like 'lib-sym-%';

-- The watch's last word.
insert into watch_run (org, at) select org, (body->>'at')::timestamptz from json_doc where name = 'watch';
insert into warning (org, n, part, level, what, flag)
  select d.org, w.n, w.e->>'part', w.e->>'level', w.e->>'what', nullif(w.e->>'flag', '')
  from json_doc d, json_array_elements(d.body->'warnings') with ordinality w(e, n) where d.name = 'watch';
insert into warning_used_by (org, n, used_by)
  select distinct d.org, w.n, u
  from json_doc d, json_array_elements(d.body->'warnings') with ordinality w(e, n),
       json_array_elements_text(case json_typeof(w.e->'used_by') when 'array' then w.e->'used_by' else '[]' end) u
  where d.name = 'watch';

-- Public facts and digests.
insert into fact (maker, mpn, description, lifecycle, marking, package, pins, pitch, body_width, body_length, exposed_pad)
  select maker, mpn, coalesce(body->>'description', ''), pg_temp.life(body->>'lifecycle'), nullif(body->>'marking', ''),
         nullif(body->'package'->>'name', ''), (body->'package'->>'pins')::integer, (body->'package'->>'pitch')::numeric,
         (body->'package'->'body'->>0)::numeric, (body->'package'->'body'->>1)::numeric, (body->'package'->>'exposed_pad')::boolean
  from json_fact;
insert into fact_read (maker, mpn, n, doc, place, read_on)
  select f.maker, f.mpn, r.n, r.e->>'doc', nullif(r.e->>'where', ''), nullif(r.e->>'on', '')::date
  from json_fact f, json_array_elements(f.body->'read') with ordinality r(e, n);
insert into fact_read_gave (maker, mpn, n, field)
  select distinct f.maker, f.mpn, r.n, g
  from json_fact f, json_array_elements(f.body->'read') with ordinality r(e, n),
       json_array_elements_text(case json_typeof(r.e->'facts') when 'array' then r.e->'facts' else '[]' end) g;
insert into fact_design (maker, mpn, n, says)
  select f.maker, f.mpn, x.n, x.says from json_fact f, json_array_elements_text(f.body->'design') with ordinality x(says, n);
insert into fact_footprint (maker, mpn, footprint)
  select distinct f.maker, f.mpn, x from json_fact f, json_array_elements_text(f.body->'footprints') x;
insert into fact_symbol (maker, mpn, symbol)
  select distinct f.maker, f.mpn, x from json_fact f, json_array_elements_text(f.body->'symbols') x;
insert into digest (maker, mpn, body) select maker, mpn, body from json_digest;
