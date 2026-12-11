-- 0003: the engine's way into the tables. The engine thinks of a part, a document (the stock, the needs, the
-- products, the watch, the catalogue's own settings, a footprint or symbol of the library), a line of price
-- history and a fact each as one JSON value. These functions make that value from the rows and take a value
-- apart into them. The tables stay the truth: a row changed with psql or an editor is in the next value read.
--
-- A value read carries a tag (an md5 of the value). A write names the tag it read: when the rows have changed
-- since (another session, an editor), the write is refused, so that nothing is written over unseen. A write of a
-- value that is not there yet names no tag, and is refused when the thing has come meanwhile.
--
-- A field the tables do not take is refused with its name: nothing is kept aside, nothing lost unseen.

-- Helpers.

create function arr(j json) returns json language sql immutable as $$
  select case json_typeof(j) when 'array' then j else '[]'::json end
$$;

create function obj(j json) returns json language sql immutable as $$
  select case json_typeof(j) when 'object' then j else '{}'::json end
$$;

create function blank(t text) returns text language sql immutable as $$
  select nullif(trim(t), '')
$$;

create function num(j json) returns numeric language sql immutable as $$
  select case json_typeof(j) when 'number' then j::text::numeric when 'string' then nullif(trim(j #>> '{}'), '')::numeric end
$$;

create function whole(j json) returns integer language sql immutable as $$
  select round(num(j))::integer
$$;

create function yes(j json) returns boolean language sql immutable as $$
  select case json_typeof(j) when 'boolean' then j::text::boolean when 'string' then nullif(j #>> '{}', '')::boolean end
$$;

create function tag(j json) returns text language sql immutable as $$
  select case when j is null then null else md5(j::text) end
$$;

-- The fields of an object no column takes, said as one text; nothing when there are none.
create function odd(j json, known text[], what text) returns text language sql immutable as $$
  select string_agg(what || '.' || k, ', ' order by k) from json_object_keys(obj(j)) k where k <> all(known)
$$;

-- A lifecycle word as the table says it, whatever the case of its letters; a word not known is added to be looked at.
create function life(w text) returns text language plpgsql as $$
declare
  got text;
begin
  if blank(w) is null then
    return null;
  end if;
  select name into got from lifecycle where lower(name) = lower(trim(w));
  if got is null then
    insert into lifecycle (name, stage) values (trim(w), 'unknown') on conflict do nothing;
    got := trim(w);
  end if;
  return got;
end $$;

-- The same for the time: a text as a time, empty as none.
create function at(j json) returns timestamptz language sql immutable as $$
  select nullif(j #>> '{}', '')::timestamptz
$$;

-- The entries of a list stamped with a time, each with its place among those of the same second (1, 2, ..).
create function seq_rows(a json) returns table (v json, seq integer) language sql immutable as $$
  select e.v, (row_number() over (partition by at(e.v->'at') order by e.r))::integer from json_array_elements(a) with ordinality e(v, r)
$$;

create function day(j json) returns date language sql immutable as $$
  select nullif(j #>> '{}', '')::date
$$;

create function stamp_text(t timestamptz) returns text language sql immutable as $$
  select to_char(t at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
$$;

create function stamp_ms(t timestamptz) returns text language sql immutable as $$
  select to_char(t at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
$$;

-- Parts. ---------------------------------------------------------------------------------------------------------

create function part_json(o text, i text) returns json language sql stable as $$
  select json_strip_nulls(json_build_object(
    'id', p.id,
    'mpn', p.mpn,
    'maker', p.maker,
    'description', p.description,
    'package', p.package,
    'category', p.category,
    'lifecycle', coalesce(p.lifecycle, ''),
    'datasheet', coalesce(p.datasheet, ''),
    'preferred', p.preferred,
    'alternates', coalesce((select json_agg(json_build_object('part', a.alt_part, 'mpn', a.mpn, 'kind', a.kind, 'differs', a.differs,
                                                              'note', a.note) order by k.rank nulls last, a.mpn)
                            from alternate a left join alternate_kind k on k.name = a.kind
                            where a.org = p.org and a.part = p.id), '[]'),
    'links', coalesce((select json_agg(l.url order by l.n) from part_link l where l.org = p.org and l.part = p.id), '[]'),
    'sources', coalesce((select json_agg(json_build_object(
        'seller', s.seller, 'code', s.code, 'url', s.url, 'stock', s.stock, 'moq', s.moq, 'currency', s.currency,
        'breaks', coalesce((select json_agg(json_build_array(b.qty, b.price) order by b.qty) from offer_break b
                   where b.org = s.org and b.part = s.part and b.seller = s.seller and b.code = s.code), '[]'),
        'seen', stamp_text(s.seen), 'packaging', s.packaging, 'last_buy', s.last_buy, 'lead_days', s.lead_days,
        'lifecycle', s.lifecycle, 'basic', s.basic, 'replacement', s.replacement,
        'compliance', case when coalesce(s.rohs, s.reach, s.msl, s.eccn, s.hts, s.origin) is not null then
                        json_build_object('rohs', s.rohs, 'reach', s.reach, 'msl', s.msl, 'eccn', s.eccn, 'hts', s.hts, 'origin', s.origin) end,
        'signals', case when s.not_normally_stocked then json_build_array('not normally stocked') end
      ) order by s.rank, s.seller, s.code) from offer s where s.org = p.org and s.part = p.id), '[]'),
    'cad', json_build_object('footprint', p.footprint, 'symbol', p.symbol),
    'added', stamp_text(p.added),
    'note', p.note,
    'generic', case when p.generic then true end,
    'compliance', case when coalesce(p.rohs, p.reach, p.msl, p.eccn, p.hts, p.origin) is not null then
                    json_build_object('rohs', p.rohs, 'reach', p.reach, 'msl', p.msl, 'eccn', p.eccn, 'hts', p.hts, 'origin', p.origin) end,
    'notices', (select json_agg(json_build_object('at', stamp_text(x.at), 'seller', x.seller, 'kind', x.kind, 'what', x.what, 'link', x.link)
                                order by x.n) from notice x where x.org = p.org and x.part = p.id),
    'pcns', (select json_agg(json_build_object('date', coalesce(x.date::text, ''), 'listed', x.listed, 'type', x.type, 'what', x.what,
                                               'link', x.link) order by x.n) from pcn x where x.org = p.org and x.part = p.id),
    'view', (select json_build_object('footprint', c.footprint, 'symbol', c.symbol,
                                      'checks', coalesce((select json_agg(json_build_object('level', l.level, 'what', l.what) order by l.n)
                                                          from part_check_line l where l.org = c.org and l.part = c.part), '[]'),
                                      'checked', c.checked, 'fingerprint', c.fingerprint)
             from part_check c where c.org = p.org and c.part = p.id),
    'rev', p.rev,
    'revs', (select json_agg(json_build_object('rev', r.rev, 'at', stamp_text(r.at), 'footprint', r.footprint, 'symbol', r.symbol,
                                               'what', r.what, 'footprint_rev', r.footprint_rev, 'symbol_rev', r.symbol_rev) order by r.rev)
             from part_rev r where r.org = p.org and r.part = p.id),
    'candidates', (select json_build_object('found', stamp_text(cs.found), 'from', cs.source,
                     'why', coalesce((select json_agg(w.reason order by w.n) from candidate_reason w where w.org = cs.org and w.part = cs.part), '[]'),
                     'list', coalesce((select json_agg(json_build_object(
                         'mpn', c.mpn, 'maker', c.maker, 'other_maker', c.other_maker, 'kind', c.kind, 'package', c.package,
                         'stock', c.stock, 'price', c.price, 'currency', c.currency, 'status', c.status, 'via', c.via,
                         'description', c.description, 'url', c.url,
                         'differs', coalesce((select json_agg(d.what order by d.n) from candidate_differs d
                                              where d.org = c.org and d.part = c.part and d.mpn = c.mpn), '[]'),
                         'digikey', c.digikey,
                         'check', (select json_agg(k.what order by k.n) from candidate_check k
                                   where k.org = c.org and k.part = c.part and k.mpn = c.mpn),
                         'chosen', case when c.chosen_as is not null then true end, 'part', c.chosen_as) order by c.rank)
                       from candidate c where c.org = cs.org and c.part = cs.part), '[]'))
                   from candidate_search cs where cs.org = p.org and cs.part = p.id)
  ))
  from part p where p.org = o and p.id = i
$$;

create function part_put(o text, i text, b json, known text) returns text language plpgsql as $$
declare
  now_is json := part_json(o, i);
  bad text;
begin
  if tag(now_is) is distinct from known then
    raise exception 'part % % was changed by another session meanwhile: nothing written, run the command again', o, i;
  end if;
  if b->>'id' is distinct from i then
    raise exception 'part % %: the value names part %', o, i, b->>'id';
  end if;
  select string_agg(x, ', ') into bad from (
    select odd(b, array['id', 'mpn', 'maker', 'description', 'category', 'package', 'lifecycle', 'datasheet', 'preferred', 'generic',
                        'note', 'added', 'rev', 'cad', 'compliance', 'links', 'sources', 'alternates', 'candidates', 'revs', 'view',
                        'pcns', 'notices'], 'part') x
    union all select odd(b->'cad', array['footprint', 'symbol'], 'cad')
    union all select odd(b->'compliance', array['rohs', 'reach', 'msl', 'eccn', 'hts', 'origin'], 'compliance')
    union all select odd(v, array['seller', 'code', 'url', 'currency', 'moq', 'stock', 'packaging', 'lead_days', 'lifecycle', 'last_buy',
                                  'basic', 'replacement', 'signals', 'compliance', 'seen', 'breaks'], 'sources[]') from json_array_elements(arr(b->'sources')) v
    union all select odd(v->'compliance', array['rohs', 'reach', 'msl', 'eccn', 'hts', 'origin'], 'sources[].compliance') from json_array_elements(arr(b->'sources')) v
    union all select 'sources[].signals: ' || g from json_array_elements(arr(b->'sources')) v, json_array_elements_text(arr(v->'signals')) g
                where g <> 'not normally stocked'
    union all select odd(v, array['mpn', 'part', 'kind', 'differs', 'note'], 'alternates[]') from json_array_elements(arr(b->'alternates')) v
    union all select odd(b->'candidates', array['found', 'from', 'why', 'list'], 'candidates')
    union all select odd(v, array['mpn', 'maker', 'other_maker', 'kind', 'package', 'stock', 'price', 'currency', 'status', 'via', 'description',
                                  'url', 'digikey', 'differs', 'check', 'chosen', 'part'], 'candidates.list[]')
                from json_array_elements(arr(b->'candidates'->'list')) v
    union all select odd(v, array['rev', 'at', 'what', 'footprint', 'footprint_rev', 'symbol', 'symbol_rev'], 'revs[]') from json_array_elements(arr(b->'revs')) v
    union all select odd(b->'view', array['checked', 'checks', 'fingerprint', 'footprint', 'symbol'], 'view')
    union all select odd(v, array['level', 'what'], 'view.checks[]') from json_array_elements(arr(b->'view'->'checks')) v
    union all select odd(v, array['date', 'listed', 'type', 'what', 'link'], 'pcns[]') from json_array_elements(arr(b->'pcns')) v
    union all select odd(v, array['at', 'seller', 'kind', 'what', 'link'], 'notices[]') from json_array_elements(arr(b->'notices')) v
  ) y where x is not null;
  if bad is not null then
    raise exception 'part % %: fields the tables do not take: %', o, i, bad;
  end if;

  insert into org (org) values (o) on conflict do nothing;
  insert into part as t (org, id, mpn, maker, description, category, package, lifecycle, datasheet, preferred, generic, note, added, rev,
                         footprint, symbol, rohs, reach, msl, eccn, hts, origin)
  values (o, i, b->>'mpn', coalesce(b->>'maker', ''), coalesce(b->>'description', ''), coalesce(b->>'category', ''),
          coalesce(b->>'package', ''), life(b->>'lifecycle'), blank(b->>'datasheet'), coalesce(yes(b->'preferred'), false),
          coalesce(yes(b->'generic'), false), blank(b->>'note'), coalesce(at(b->'added'), now()), whole(b->'rev'),
          blank(b->'cad'->>'footprint'), blank(b->'cad'->>'symbol'),
          blank(b->'compliance'->>'rohs'), blank(b->'compliance'->>'reach'), blank(b->'compliance'->>'msl'),
          blank(b->'compliance'->>'eccn'), blank(b->'compliance'->>'hts'), blank(b->'compliance'->>'origin'))
  on conflict (org, id) do update set
    mpn = excluded.mpn, maker = excluded.maker, description = excluded.description, category = excluded.category,
    package = excluded.package, lifecycle = excluded.lifecycle, datasheet = excluded.datasheet, preferred = excluded.preferred,
    generic = excluded.generic, note = excluded.note, added = excluded.added, rev = excluded.rev, footprint = excluded.footprint,
    symbol = excluded.symbol, rohs = excluded.rohs, reach = excluded.reach, msl = excluded.msl, eccn = excluded.eccn,
    hts = excluded.hts, origin = excluded.origin;

  -- Links.
  delete from part_link where org = o and part = i and n > json_array_length(arr(b->'links'));
  insert into part_link (org, part, n, url)
    select o, i, n, url from json_array_elements_text(arr(b->'links')) with ordinality l(url, n)
  on conflict (org, part, n) do update set url = excluded.url;

  -- Offers: one per seller's code; where a value says the same code twice, the one seen last stands.
  create temp table if not exists put_offer (seller text, code text, rank integer, v json) on commit drop;
  delete from put_offer;
  insert into put_offer
    select distinct on (v->>'seller', v->>'code') v->>'seller', v->>'code', r, v
    from json_array_elements(arr(b->'sources')) with ordinality x(v, r)
    order by v->>'seller', v->>'code', at(v->'seen') desc nulls last;
  delete from offer x where x.org = o and x.part = i and not exists (select 1 from put_offer n where n.seller = x.seller and n.code = x.code);
  insert into offer (org, part, seller, code, rank, url, currency, moq, stock, packaging, lead_days, lifecycle, last_buy, basic, replacement,
                     not_normally_stocked, rohs, reach, msl, eccn, hts, origin, seen)
    select o, i, n.seller, n.code, n.rank, blank(n.v->>'url'), blank(n.v->>'currency'), whole(n.v->'moq'), whole(n.v->'stock'), blank(n.v->>'packaging'),
           whole(n.v->'lead_days'), life(n.v->>'lifecycle'), day(n.v->'last_buy'), yes(n.v->'basic'), blank(n.v->>'replacement'),
           coalesce((n.v->'signals')::jsonb ? 'not normally stocked', false),
           blank(n.v->'compliance'->>'rohs'), blank(n.v->'compliance'->>'reach'), blank(n.v->'compliance'->>'msl'),
           blank(n.v->'compliance'->>'eccn'), blank(n.v->'compliance'->>'hts'), blank(n.v->'compliance'->>'origin'), at(n.v->'seen')
    from put_offer n
  on conflict (org, part, seller, code) do update set
    rank = excluded.rank, url = excluded.url, currency = excluded.currency, moq = excluded.moq, stock = excluded.stock, packaging = excluded.packaging,
    lead_days = excluded.lead_days, lifecycle = excluded.lifecycle, last_buy = excluded.last_buy, basic = excluded.basic,
    replacement = excluded.replacement, not_normally_stocked = excluded.not_normally_stocked, rohs = excluded.rohs,
    reach = excluded.reach, msl = excluded.msl, eccn = excluded.eccn, hts = excluded.hts, origin = excluded.origin, seen = excluded.seen;
  delete from offer_break x where x.org = o and x.part = i and not exists (
    select 1 from put_offer n, json_array_elements(arr(n.v->'breaks')) k
    where n.seller = x.seller and n.code = x.code and whole(k->0) = x.qty);
  insert into offer_break (org, part, seller, code, qty, price)
    select distinct on (n.seller, n.code, whole(k->0)) o, i, n.seller, n.code, whole(k->0), num(k->1)
    from put_offer n, json_array_elements(arr(n.v->'breaks')) k
    order by n.seller, n.code, whole(k->0)
  on conflict (org, part, seller, code, qty) do update set price = excluded.price;

  -- Alternates.
  delete from alternate x where x.org = o and x.part = i
    and not exists (select 1 from json_array_elements(arr(b->'alternates')) v where v->>'mpn' = x.mpn);
  insert into alternate (org, part, mpn, alt_part, kind, differs, note)
    select distinct on (v->>'mpn') o, i, v->>'mpn', blank(v->>'part'), blank(v->>'kind'), blank(v->>'differs'), blank(v->>'note')
    from json_array_elements(arr(b->'alternates')) v
  on conflict (org, part, mpn) do update set alt_part = excluded.alt_part, kind = excluded.kind, differs = excluded.differs, note = excluded.note;

  -- Candidates: the search, its reasons, what it found in its order, and how each differs.
  if json_typeof(b->'candidates') = 'object' then
    insert into candidate_search (org, part, found, source) values (o, i, at(b->'candidates'->'found'), b->'candidates'->>'from')
    on conflict (org, part) do update set found = excluded.found, source = excluded.source;
    delete from candidate_reason where org = o and part = i and n > json_array_length(arr(b->'candidates'->'why'));
    insert into candidate_reason (org, part, n, reason)
      select o, i, n, r from json_array_elements_text(arr(b->'candidates'->'why')) with ordinality w(r, n)
    on conflict (org, part, n) do update set reason = excluded.reason;
    delete from candidate x where x.org = o and x.part = i
      and not exists (select 1 from json_array_elements(arr(b->'candidates'->'list')) v where v->>'mpn' = x.mpn);
    insert into candidate (org, part, mpn, maker, other_maker, kind, package, stock, price, currency, status, via, description, url,
                           digikey, rank, chosen_as)
      select distinct on (c->>'mpn') o, i, c->>'mpn', coalesce(c->>'maker', ''), coalesce(yes(c->'other_maker'), false), c->>'kind',
             blank(c->>'package'), whole(c->'stock'), num(c->'price'), blank(c->>'currency'), blank(c->>'status'), blank(c->>'via'),
             blank(c->>'description'), blank(c->>'url'), blank(c->>'digikey'), r,
             case when coalesce(yes(c->'chosen'), false) then blank(c->>'part') end
      from json_array_elements(arr(b->'candidates'->'list')) with ordinality l(c, r)
      order by c->>'mpn', r
    on conflict (org, part, mpn) do update set
      maker = excluded.maker, other_maker = excluded.other_maker, kind = excluded.kind, package = excluded.package,
      stock = excluded.stock, price = excluded.price, currency = excluded.currency, status = excluded.status, via = excluded.via,
      description = excluded.description, url = excluded.url, digikey = excluded.digikey, rank = excluded.rank,
      chosen_as = excluded.chosen_as;
    delete from candidate_check x where x.org = o and x.part = i and not exists (
      select 1 from json_array_elements(arr(b->'candidates'->'list')) c, json_array_elements_text(arr(c->'check')) with ordinality d(w, n)
      where c->>'mpn' = x.mpn and d.n = x.n);
    insert into candidate_check (org, part, mpn, n, what)
      select distinct on (c->>'mpn', d.n) o, i, c->>'mpn', d.n, d.w
      from json_array_elements(arr(b->'candidates'->'list')) c, json_array_elements_text(arr(c->'check')) with ordinality d(w, n)
      order by c->>'mpn', d.n
    on conflict (org, part, mpn, n) do update set what = excluded.what;
    delete from candidate_differs x where x.org = o and x.part = i and not exists (
      select 1 from json_array_elements(arr(b->'candidates'->'list')) c, json_array_elements_text(arr(c->'differs')) with ordinality d(w, n)
      where c->>'mpn' = x.mpn and d.n = x.n);
    insert into candidate_differs (org, part, mpn, n, what)
      select distinct on (c->>'mpn', d.n) o, i, c->>'mpn', d.n, d.w
      from json_array_elements(arr(b->'candidates'->'list')) c, json_array_elements_text(arr(c->'differs')) with ordinality d(w, n)
      order by c->>'mpn', d.n
    on conflict (org, part, mpn, n) do update set what = excluded.what;
  else
    delete from candidate_search where org = o and part = i;
  end if;

  -- Revisions.
  delete from part_rev x where x.org = o and x.part = i
    and not exists (select 1 from json_array_elements(arr(b->'revs')) v where whole(v->'rev') = x.rev);
  insert into part_rev (org, part, rev, at, what, footprint, footprint_rev, symbol, symbol_rev)
    select distinct on (whole(v->'rev')) o, i, whole(v->'rev'), at(v->'at'), coalesce(v->>'what', ''), blank(v->>'footprint'),
           whole(v->'footprint_rev'), blank(v->>'symbol'), whole(v->'symbol_rev')
    from json_array_elements(arr(b->'revs')) v order by whole(v->'rev')
  on conflict (org, part, rev) do update set at = excluded.at, what = excluded.what, footprint = excluded.footprint,
    footprint_rev = excluded.footprint_rev, symbol = excluded.symbol, symbol_rev = excluded.symbol_rev;

  -- The checks of its symbol, footprint and model.
  if json_typeof(b->'view') = 'object' then
    insert into part_check (org, part, checked, fingerprint, footprint, symbol)
      values (o, i, day(b->'view'->'checked'), b->'view'->>'fingerprint', blank(b->'view'->>'footprint'), blank(b->'view'->>'symbol'))
    on conflict (org, part) do update set checked = excluded.checked, fingerprint = excluded.fingerprint,
      footprint = excluded.footprint, symbol = excluded.symbol;
    delete from part_check_line where org = o and part = i and n > json_array_length(arr(b->'view'->'checks'));
    insert into part_check_line (org, part, n, level, what)
      select o, i, n, c->>'level', c->>'what' from json_array_elements(arr(b->'view'->'checks')) with ordinality l(c, n)
    on conflict (org, part, n) do update set level = excluded.level, what = excluded.what;
  else
    delete from part_check where org = o and part = i;
  end if;

  -- Change notices.
  delete from pcn where org = o and part = i and n > json_array_length(arr(b->'pcns'));
  insert into pcn (org, part, n, listed, date, type, what, link)
    select o, i, n, day(e->'listed'), day(e->'date'), e->>'type', e->>'what', blank(e->>'link')
    from json_array_elements(arr(b->'pcns')) with ordinality x(e, n)
  on conflict (org, part, n) do update set listed = excluded.listed, date = excluded.date, type = excluded.type, what = excluded.what,
    link = excluded.link;
  delete from notice where org = o and part = i and n > json_array_length(arr(b->'notices'));
  insert into notice (org, part, n, at, seller, kind, what, link)
    select o, i, n, at(e->'at'), e->>'seller', e->>'kind', e->>'what', blank(e->>'link')
    from json_array_elements(arr(b->'notices')) with ordinality x(e, n)
  on conflict (org, part, n) do update set at = excluded.at, seller = excluded.seller, kind = excluded.kind, what = excluded.what,
    link = excluded.link;

  return tag(part_json(o, i));
end $$;

create function part_drop(o text, i text, known text) returns boolean language plpgsql as $$
begin
  if known is not null and tag(part_json(o, i)) is distinct from known then
    raise exception 'part % % was changed by another session meanwhile: nothing taken away, run the command again', o, i;
  end if;
  delete from price_seen where org = o and part = i;
  delete from part where org = o and id = i;
  return found;
end $$;

-- A line of a part's price history, as the engine reads and adds them.
create function price_json(r price_seen) returns json language sql stable as $$
  select json_strip_nulls(json_build_object(
    'at', stamp_text(r.at), 'seller', r.seller, 'code', r.code, 'stock', r.stock, 'currency', r.currency,
    'breaks', coalesce((select json_agg(json_build_array(b.qty, b.price) order by b.qty) from price_seen_break b where b.n = r.n), '[]'),
    'lead_days', r.lead_days, 'lifecycle', r.lifecycle))
$$;

create function price_add(o text, i text, b json) returns void language plpgsql as $$
declare
  bad text := odd(b, array['at', 'seller', 'code', 'currency', 'stock', 'lead_days', 'lifecycle', 'breaks'], 'price');
  k bigint;
begin
  if bad is not null then
    raise exception 'price of % %: fields the tables do not take: %', o, i, bad;
  end if;
  insert into price_seen (org, part, seller, code, at, currency, stock, lead_days, lifecycle)
    values (o, i, b->>'seller', b->>'code', coalesce(at(b->'at'), now()), blank(b->>'currency'), whole(b->'stock'), whole(b->'lead_days'),
            life(b->>'lifecycle'))
    returning n into k;
  insert into price_seen_break (n, qty, price)
    select distinct on (whole(x->0)) k, whole(x->0), num(x->1) from json_array_elements(arr(b->'breaks')) x order by whole(x->0);
end $$;

-- Documents. -----------------------------------------------------------------------------------------------------

create function lib_doc(kind text, name text) returns text language sql immutable as $$
  select 'lib-' || kind || '-' || regexp_replace(replace(trim(name), ':', '__'), '[^A-Za-z0-9._-]', '-', 'g')
$$;

create function doc_body(o text, d text) returns json language sql stable as $$
  select case
    when d = 'catalogue' then (
      select json_strip_nulls(json_build_object(
        'currency', g.currency,
        'rates', (select json_object_agg(r.currency, r.rate order by r.currency) from rate r where r.org = g.org),
        'rates_from', s.source, 'rates_on', s.stated, 'rates_read', s.read,
        'removed', (select json_agg(json_build_object('id', x.id, 'mpn', x.mpn, 'maker', x.maker, 'at', stamp_text(x.at), 'why', x.why)
                                    order by x.at, x.id) from part_removed x where x.org = g.org)))
      from org g left join rate_source s on s.org = g.org where g.org = o)
    when d = 'stock' then (
      select json_build_object('lots', coalesce(json_agg(json_strip_nulls(json_build_object(
        'id', l.id, 'part', l.part, 'qty', l.qty, 'left', l.remaining, 'ref', l.ref, 'place', l.place, 'seller', l.seller, 'code', l.code,
        'order', l.order_number, 'invoice', l.invoice, 'currency', l.currency, 'date', l.date, 'note', l.note,
        'owner', l.owner, 'price', l.price)) order by l.id), '[]'))
      from lot l where l.org = o having count(*) > 0)
    when d = 'needs' then (
      select json_build_object(
        'needs', coalesce((select json_agg(json_strip_nulls(json_build_object(
            'id', n.id, 'project', n.project, 'part', coalesce(n.part, ''), 'description', n.description, 'qty', n.qty, 'ref', coalesce(n.ref, ''),
            'note', coalesce(n.note, ''), 'order', n.purchase, 'added', stamp_ms(n.added))) order by n.id) from need n where n.org = o), '[]'),
        'orders', coalesce((select json_agg(json_strip_nulls(json_build_object(
            'id', p.id, 'ref', p.ref, 'seller', p.seller, 'number', p.number, 'state', p.state, 'note', p.note,
            'created', stamp_ms(p.created), 'ordered', stamp_ms(p.ordered), 'received', stamp_ms(p.received))) order by p.id)
          from purchase p where p.org = o), '[]'))
      where exists (select 1 from need where org = o) or exists (select 1 from purchase where org = o))
    when d = 'products' then (
      select json_build_object('products', json_agg(json_strip_nulls(json_build_object(
        'id', p.id, 'name', p.name, 'state', p.state, 'rev', p.rev, 'build', p.build, 'held', case when p.held then true end,
        'bom', coalesce((select json_agg(json_build_object('qty', b.qty, 'refs', b.refs, 'value', b.value, 'footprint', b.footprint,
                                                           'part', b.part, 'part_rev', b.part_rev) order by b.line)
                         from bom_line b where b.org = p.org and b.product = p.id), '[]'),
        'states', coalesce((select json_agg(json_build_object('state', s.state, 'at', stamp_text(s.at)) order by s.at, s.seq)
                            from product_state_change s where s.org = p.org and s.product = p.id), '[]'),
        'bom_from', case when p.bom_file is not null or p.bom_at is not null then
                      json_build_object('file', p.bom_file, 'at', stamp_text(p.bom_at)) end,
        'quotes', (select json_agg(json_strip_nulls(json_build_object(
                     'on', q.quoted_on, 'fab', q.fab, 'boards', q.boards, 'total', q.total, 'currency', q.currency, 'a_board', q.a_board,
                     'lines', (select json_object_agg(c.item, c.amount order by c.item) from quote_cost c
                               where c.org = q.org and c.product = q.product and c.n = q.n),
                     'options', (select json_object_agg(x.name, x.value order by x.name) from quote_option x
                                 where x.org = q.org and x.product = q.product and x.n = q.n),
                     'board', q.board,
                     'figures', json_build_object('width', q.width, 'height', q.height, 'area_cm2', q.area_cm2, 'layers', q.layers,
                                  'thickness', q.thickness, 'shaped', q.shaped, 'cutouts', q.cutouts, 'milled_mm', q.milled_mm, 'track', q.track,
                                  'clearance', q.clearance, 'hole', q.hole, 'vias', q.vias, 'blind_vias', q.blind_vias, 'holes', q.holes,
                                  'parts_front', q.parts_front, 'parts_back', q.parts_back, 'sides', q.sides, 'kinds', q.kinds,
                                  'smd_joints', q.smd_joints, 'hole_joints', q.hole_joints, 'hole_parts', q.hole_parts, 'not_fitted', q.not_fitted),
                     'parts', case when q.parts_maker is not null then json_build_object('maker', q.parts_maker, 'basic_kinds', q.basic_kinds,
                                  'extended_kinds', q.extended_kinds, 'unknown', q.unknown_kinds, 'without_makers_number', q.without_makers_number,
                                  'cost_a_board', q.parts_cost_a_board, 'currency', q.parts_currency) end,
                     'note', q.note, 'at', stamp_text(q.at), 'rev', q.rev)) order by q.n)
                   from quote q where q.org = p.org and q.product = p.id),
        'order', case when p.order_on is not null or p.order_boards is not null then
                   json_build_object('on', p.order_on, 'boards', p.order_boards) end,
        'costs', (select json_agg(json_build_object('at', stamp_text(c.at), 'v', c.cost, 'currency', c.currency, 'lines', c.lines,
                                                    'missing', c.missing, 'bill', c.bill, 'why', c.why) order by c.at, c.seq)
                  from product_cost c where c.org = p.org and c.product = p.id),
        'board', case when p.board_project is not null then json_build_object('project', p.board_project, 'read', p.board_read,
                   'differs', coalesce((select json_agg(json_build_object('part', x.part, 'what', x.what) order by x.part, x.what)
                                        from board_differs x where x.org = p.org and x.product = p.id), '[]')) end
      )) order by p.rank, p.id))
      from product p where p.org = o having count(*) > 0)
    when d = 'watch' then (
      select json_build_object('at', stamp_text(w.at),
        'warnings', coalesce((select json_agg(json_strip_nulls(json_build_object('level', x.level, 'part', x.part, 'what', x.what,
                              'used_by', coalesce((select json_agg(u.used_by order by u.used_by) from warning_used_by u
                                                   where u.org = x.org and u.n = x.n), '[]'), 'flag', x.flag)) order by x.n)
                              from warning x where x.org = w.org), '[]'))
      from watch_run w where w.org = o)
    when d like 'lib-fp-%' then (
      select json_strip_nulls(json_build_object('footprint', f.name, 'kicad_mod', f.kicad_mod, 'svg', f.svg, 'source', f.source,
                                                'taken', stamp_text(f.taken), 'model_name', f.model_name, 'step', f.step, 'mesh', f.mesh,
                                                'rev', f.rev))
      from footprint f where f.org = o and lib_doc('fp', f.name) = d)
    when d like 'lib-sym-%' then (
      select json_strip_nulls(json_build_object('symbol', s.name, 'kicad_sym', s.kicad_sym, 'svg', s.svg, 'source', s.source,
                                                'taken', stamp_text(s.taken), 'rev', s.rev))
      from symbol s where s.org = o and lib_doc('sym', s.name) = d)
  end
$$;

create function doc_put(o text, d text, b json, known text) returns text language plpgsql as $$
declare
  bad text;
  pr json;
  pos bigint;
begin
  if tag(doc_json(o, d)) is distinct from nullif(known, '') then
    raise exception '% of % was changed by another session meanwhile: nothing written, run the command again', d, o;
  end if;
  insert into org (org) values (o) on conflict do nothing;

  if d = 'catalogue' then
    bad := odd(b, array['currency', 'rates', 'rates_from', 'rates_on', 'rates_read', 'removed'], 'catalogue');
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    update org set currency = blank(b->>'currency') where org = o;
    delete from rate x where x.org = o and not exists (select 1 from json_object_keys(obj(b->'rates')) k where k = x.currency);
    insert into rate (org, currency, rate) select o, k, num(v) from json_each(obj(b->'rates')) e(k, v)
      on conflict (org, currency) do update set rate = excluded.rate;
    if blank(b->>'rates_from') is null then
      delete from rate_source where org = o;
    else
      insert into rate_source (org, source, stated, read) values (o, b->>'rates_from', day(b->'rates_on'), day(b->'rates_read'))
        on conflict (org) do update set source = excluded.source, stated = excluded.stated, read = excluded.read;
    end if;
    delete from part_removed x where x.org = o and not exists (select 1 from json_array_elements(arr(b->'removed')) v where v->>'id' = x.id);
    insert into part_removed (org, id, mpn, maker, at, why)
      select o, v->>'id', coalesce(v->>'mpn', ''), coalesce(v->>'maker', ''), at(v->'at'), coalesce(v->>'why', '')
      from json_array_elements(arr(b->'removed')) v
    on conflict (org, id) do update set mpn = excluded.mpn, maker = excluded.maker, at = excluded.at, why = excluded.why;

  elsif d = 'stock' then
    select string_agg(x, ', ') into bad from (
      select odd(b, array['lots'], 'stock') x
      union all select odd(v, array['id', 'part', 'qty', 'left', 'price', 'currency', 'seller', 'code', 'order', 'invoice', 'owner', 'place',
                                    'date', 'ref', 'note'], 'lots[]') from json_array_elements(arr(b->'lots')) v) y where x is not null;
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    delete from lot x where x.org = o and not exists (select 1 from json_array_elements(arr(b->'lots')) v where v->>'id' = x.id);
    insert into lot (org, id, part, qty, remaining, price, currency, seller, code, order_number, invoice, owner, place, date, ref, note)
      select o, v->>'id', v->>'part', num(v->'qty'), num(v->'left'), num(v->'price'), blank(v->>'currency'), blank(v->>'seller'),
             blank(v->>'code'), blank(v->>'order'), blank(v->>'invoice'), blank(v->>'owner'), blank(v->>'place'), day(v->'date'),
             blank(v->>'ref'), blank(v->>'note')
      from json_array_elements(arr(b->'lots')) v
    on conflict (org, id) do update set part = excluded.part, qty = excluded.qty, remaining = excluded.remaining, price = excluded.price,
      currency = excluded.currency, seller = excluded.seller, code = excluded.code, order_number = excluded.order_number,
      invoice = excluded.invoice, owner = excluded.owner, place = excluded.place, date = excluded.date, ref = excluded.ref, note = excluded.note;

  elsif d = 'needs' then
    select string_agg(x, ', ') into bad from (
      select odd(b, array['needs', 'orders'], 'needs') x
      union all select odd(v, array['id', 'project', 'part', 'description', 'qty', 'ref', 'note', 'added', 'order'], 'needs[]')
                  from json_array_elements(arr(b->'needs')) v
      union all select odd(v, array['id', 'ref', 'seller', 'number', 'state', 'created', 'ordered', 'received', 'note'], 'orders[]')
                  from json_array_elements(arr(b->'orders')) v) y where x is not null;
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    insert into purchase (org, id, seller, number, state, ref, note, created, ordered, received)
      select o, v->>'id', v->>'seller', blank(v->>'number'),
             case lower(coalesce(blank(v->>'state'), 'draft')) when 'saatu' then 'received' when 'peruttu' then 'cancelled'
                                                               when 'tilattu' then 'ordered' else lower(coalesce(blank(v->>'state'), 'draft')) end,
             blank(v->>'ref'), blank(v->>'note'), coalesce(at(v->'created'), now()), at(v->'ordered'), at(v->'received')
      from json_array_elements(arr(b->'orders')) v
    on conflict (org, id) do update set seller = excluded.seller, number = excluded.number, state = excluded.state, ref = excluded.ref,
      note = excluded.note, created = excluded.created, ordered = excluded.ordered, received = excluded.received;
    delete from need x where x.org = o and not exists (select 1 from json_array_elements(arr(b->'needs')) v where v->>'id' = x.id);
    insert into need (org, id, part, description, qty, project, ref, note, added, purchase)
      select o, v->>'id', blank(v->>'part'), blank(v->>'description'), num(v->'qty'), v->>'project', blank(v->>'ref'), blank(v->>'note'),
             coalesce(at(v->'added'), now()), blank(v->>'order')
      from json_array_elements(arr(b->'needs')) v
    on conflict (org, id) do update set part = excluded.part, description = excluded.description, qty = excluded.qty,
      project = excluded.project, ref = excluded.ref, note = excluded.note, added = excluded.added, purchase = excluded.purchase;
    delete from purchase x where x.org = o and not exists (select 1 from json_array_elements(arr(b->'orders')) v where v->>'id' = x.id);

  elsif d = 'products' then
    select string_agg(x, ', ') into bad from (
      select odd(b, array['products'], 'products') x
      union all select odd(p, array['id', 'name', 'rev', 'state', 'states', 'build', 'held', 'bom', 'bom_from', 'board', 'order', 'costs',
                                    'quotes'], 'products[]') from json_array_elements(arr(b->'products')) p
      union all select odd(v, array['refs', 'qty', 'value', 'footprint', 'part', 'part_rev'], 'products[].bom[]')
                  from json_array_elements(arr(b->'products')) p, json_array_elements(arr(p->'bom')) v
      union all select odd(p->'board', array['project', 'read', 'differs'], 'products[].board')
                  from json_array_elements(arr(b->'products')) p
      union all select odd(p->'bom_from', array['file', 'at'], 'products[].bom_from') from json_array_elements(arr(b->'products')) p
      union all select odd(p->'order', array['on', 'boards'], 'products[].order') from json_array_elements(arr(b->'products')) p
      union all select odd(v, array['at', 'v', 'currency', 'lines', 'missing', 'bill', 'why'], 'products[].costs[]')
                  from json_array_elements(arr(b->'products')) p, json_array_elements(arr(p->'costs')) v
      union all select odd(q, array['at', 'on', 'fab', 'rev', 'board', 'boards', 'total', 'a_board', 'currency', 'note', 'parts', 'figures',
                                    'lines', 'options'], 'products[].quotes[]')
                  from json_array_elements(arr(b->'products')) p, json_array_elements(arr(p->'quotes')) q
      union all select odd(q->'figures', array['width', 'height', 'area_cm2', 'layers', 'thickness', 'shaped', 'cutouts', 'milled_mm', 'track',
                                               'clearance', 'hole', 'vias', 'blind_vias', 'holes', 'parts_front', 'parts_back', 'sides',
                                               'kinds', 'smd_joints', 'hole_joints', 'hole_parts', 'not_fitted'], 'products[].quotes[].figures')
                  from json_array_elements(arr(b->'products')) p, json_array_elements(arr(p->'quotes')) q
      union all select odd(q->'parts', array['maker', 'basic_kinds', 'extended_kinds', 'unknown', 'without_makers_number', 'cost_a_board',
                                             'currency'], 'products[].quotes[].parts')
                  from json_array_elements(arr(b->'products')) p, json_array_elements(arr(p->'quotes')) q) y where x is not null;
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    delete from product x where x.org = o and not exists (select 1 from json_array_elements(arr(b->'products')) v where v->>'id' = x.id);
    for pr, pos in select v, r from json_array_elements(arr(b->'products')) with ordinality x(v, r) loop
      insert into product (org, id, rank, name, rev, state, build, held, bom_file, bom_at, board_project, board_read, order_on, order_boards)
        values (o, pr->>'id', pos, coalesce(pr->>'name', ''), coalesce(pr->>'rev', ''), pr->>'state', coalesce(whole(pr->'build'), 0),
                coalesce(yes(pr->'held'), false), blank(pr->'bom_from'->>'file'), at(pr->'bom_from'->'at'), blank(pr->'board'->>'project'),
                day(pr->'board'->'read'), day(pr->'order'->'on'), whole(pr->'order'->'boards'))
      on conflict (org, id) do update set rank = excluded.rank, name = excluded.name, rev = excluded.rev, state = excluded.state, build = excluded.build,
        held = excluded.held, bom_file = excluded.bom_file, bom_at = excluded.bom_at, board_project = excluded.board_project,
        board_read = excluded.board_read, order_on = excluded.order_on, order_boards = excluded.order_boards;
      delete from product_state_change x where x.org = o and x.product = pr->>'id'
        and not exists (select 1 from seq_rows(arr(pr->'states')) v where at(v.v->'at') = x.at and v.seq = x.seq);
      insert into product_state_change (org, product, at, seq, state)
        select o, pr->>'id', at(v.v->'at'), v.seq, v.v->>'state' from seq_rows(arr(pr->'states')) v
      on conflict (org, product, at, seq) do update set state = excluded.state;
      delete from bom_line x where x.org = o and x.product = pr->>'id'
        and not exists (select 1 from json_array_elements(arr(pr->'bom')) v where v->>'refs' = x.refs);
      insert into bom_line (org, product, refs, line, qty, value, footprint, part, part_rev)
        select o, pr->>'id', v->>'refs', n, whole(v->'qty'), coalesce(v->>'value', ''), coalesce(v->>'footprint', ''), v->>'part',
               whole(v->'part_rev')
        from json_array_elements(arr(pr->'bom')) with ordinality l(v, n)
      on conflict (org, product, refs) do update set line = excluded.line, qty = excluded.qty, value = excluded.value,
        footprint = excluded.footprint, part = excluded.part, part_rev = excluded.part_rev;
      delete from board_differs x where x.org = o and x.product = pr->>'id' and not exists (
        select 1 from json_array_elements(arr(pr->'board'->'differs')) v where v->>'part' = x.part and v->>'what' = x.what);
      insert into board_differs (org, product, part, what)
        select o, pr->>'id', v->>'part', v->>'what' from json_array_elements(arr(pr->'board'->'differs')) v
      on conflict do nothing;
      delete from product_cost x where x.org = o and x.product = pr->>'id'
        and not exists (select 1 from seq_rows(arr(pr->'costs')) c where at(c.v->'at') = x.at and c.seq = x.seq);
      insert into product_cost (org, product, at, seq, cost, currency, lines, missing, bill, why)
        select o, pr->>'id', at(c.v->'at'), c.seq, num(c.v->'v'), c.v->>'currency', whole(c.v->'lines'), whole(c.v->'missing'),
               c.v->>'bill', coalesce(c.v->>'why', '')
        from seq_rows(arr(pr->'costs')) c
      on conflict (org, product, at, seq) do update set cost = excluded.cost, currency = excluded.currency, lines = excluded.lines,
        missing = excluded.missing, bill = excluded.bill, why = excluded.why;
      delete from quote where org = o and product = pr->>'id' and n > json_array_length(arr(pr->'quotes'));
      insert into quote (org, product, n, at, quoted_on, fab, rev, board, boards, total, a_board, currency, note,
                         parts_maker, basic_kinds, extended_kinds, unknown_kinds, without_makers_number, parts_cost_a_board, parts_currency,
                         width, height, area_cm2, layers, thickness, shaped, cutouts, milled_mm, track, clearance, hole, vias, blind_vias,
                         holes, parts_front, parts_back, sides, kinds, smd_joints, hole_joints, hole_parts, not_fitted)
        select o, pr->>'id', n, coalesce(at(q->'at'), now()), day(q->'on'), q->>'fab', blank(q->>'rev'), blank(q->>'board'), whole(q->'boards'),
               num(q->'total'), num(q->'a_board'), q->>'currency', blank(q->>'note'),
               blank(q->'parts'->>'maker'), whole(q->'parts'->'basic_kinds'), whole(q->'parts'->'extended_kinds'), whole(q->'parts'->'unknown'),
               whole(q->'parts'->'without_makers_number'), num(q->'parts'->'cost_a_board'), blank(q->'parts'->>'currency'),
               num(f->'width'), num(f->'height'), num(f->'area_cm2'), whole(f->'layers'), num(f->'thickness'), yes(f->'shaped'),
               whole(f->'cutouts'), num(f->'milled_mm'), num(f->'track'), num(f->'clearance'), num(f->'hole'), whole(f->'vias'),
               whole(f->'blind_vias'), whole(f->'holes'), whole(f->'parts_front'), whole(f->'parts_back'), whole(f->'sides'),
               whole(f->'kinds'), whole(f->'smd_joints'), whole(f->'hole_joints'), whole(f->'hole_parts'), whole(f->'not_fitted')
        from json_array_elements(arr(pr->'quotes')) with ordinality x(q, n), lateral (select obj(q->'figures') f) y
      on conflict (org, product, n) do update set at = excluded.at, quoted_on = excluded.quoted_on, fab = excluded.fab, rev = excluded.rev,
        board = excluded.board, boards = excluded.boards, total = excluded.total, a_board = excluded.a_board, currency = excluded.currency,
        note = excluded.note, parts_maker = excluded.parts_maker, basic_kinds = excluded.basic_kinds, extended_kinds = excluded.extended_kinds,
        unknown_kinds = excluded.unknown_kinds, without_makers_number = excluded.without_makers_number,
        parts_cost_a_board = excluded.parts_cost_a_board, parts_currency = excluded.parts_currency, width = excluded.width,
        height = excluded.height, area_cm2 = excluded.area_cm2, layers = excluded.layers, thickness = excluded.thickness,
        shaped = excluded.shaped, cutouts = excluded.cutouts, milled_mm = excluded.milled_mm, track = excluded.track,
        clearance = excluded.clearance, hole = excluded.hole, vias = excluded.vias, blind_vias = excluded.blind_vias, holes = excluded.holes,
        parts_front = excluded.parts_front, parts_back = excluded.parts_back, sides = excluded.sides, kinds = excluded.kinds,
        smd_joints = excluded.smd_joints, hole_joints = excluded.hole_joints, hole_parts = excluded.hole_parts, not_fitted = excluded.not_fitted;
      delete from quote_cost x where x.org = o and x.product = pr->>'id' and not exists (
        select 1 from json_array_elements(arr(pr->'quotes')) with ordinality y(q, n), json_object_keys(obj(q->'lines')) k
        where y.n = x.n and k = x.item);
      insert into quote_cost (org, product, n, item, amount)
        select o, pr->>'id', y.n, k, num(v) from json_array_elements(arr(pr->'quotes')) with ordinality y(q, n), json_each(obj(q->'lines')) e(k, v)
      on conflict (org, product, n, item) do update set amount = excluded.amount;
      delete from quote_option x where x.org = o and x.product = pr->>'id' and not exists (
        select 1 from json_array_elements(arr(pr->'quotes')) with ordinality y(q, n), json_object_keys(obj(q->'options')) k
        where y.n = x.n and k = x.name);
      insert into quote_option (org, product, n, name, value)
        select o, pr->>'id', y.n, k, v from json_array_elements(arr(pr->'quotes')) with ordinality y(q, n), json_each_text(obj(q->'options')) e(k, v)
      on conflict (org, product, n, name) do update set value = excluded.value;
    end loop;

  elsif d = 'watch' then
    select string_agg(x, ', ') into bad from (
      select odd(b, array['at', 'warnings'], 'watch') x
      union all select odd(v, array['part', 'level', 'what', 'flag', 'used_by'], 'warnings[]') from json_array_elements(arr(b->'warnings')) v
    ) y where x is not null;
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    -- The watch's last word is made again whole each time: what it said before is not history.
    delete from warning where org = o;
    insert into warning (org, n, part, level, what, flag)
      select o, n, v->>'part', v->>'level', v->>'what', blank(v->>'flag') from json_array_elements(arr(b->'warnings')) with ordinality w(v, n);
    insert into warning_used_by (org, n, used_by)
      select distinct o, n, u from json_array_elements(arr(b->'warnings')) with ordinality w(v, n), json_array_elements_text(arr(v->'used_by')) u;
    insert into watch_run (org, at) values (o, coalesce(at(b->'at'), now())) on conflict (org) do update set at = excluded.at;

  elsif d like 'lib-fp-%' then
    bad := odd(b, array['footprint', 'rev', 'kicad_mod', 'model_name', 'step', 'mesh', 'svg', 'source', 'taken'], d);
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    if lib_doc('fp', b->>'footprint') <> d then raise exception '%: the value is of footprint %', d, b->>'footprint'; end if;
    insert into footprint (org, name, rev, kicad_mod, model_name, step, mesh, svg, source, taken)
      values (o, b->>'footprint', coalesce(whole(b->'rev'), 1), b->>'kicad_mod', blank(b->>'model_name'), blank(b->>'step'), blank(b->>'mesh'),
              blank(b->>'svg'), coalesce(b->>'source', ''), coalesce(at(b->'taken'), now()))
    on conflict (org, name) do update set rev = excluded.rev, kicad_mod = excluded.kicad_mod, model_name = excluded.model_name,
      step = excluded.step, mesh = excluded.mesh, svg = excluded.svg, source = excluded.source, taken = excluded.taken;

  elsif d like 'lib-sym-%' then
    bad := odd(b, array['symbol', 'rev', 'kicad_sym', 'svg', 'source', 'taken'], d);
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    if lib_doc('sym', b->>'symbol') <> d then raise exception '%: the value is of symbol %', d, b->>'symbol'; end if;
    insert into symbol (org, name, rev, kicad_sym, svg, source, taken)
      values (o, b->>'symbol', coalesce(whole(b->'rev'), 1), b->>'kicad_sym', blank(b->>'svg'), coalesce(b->>'source', ''),
              coalesce(at(b->'taken'), now()))
    on conflict (org, name) do update set rev = excluded.rev, kicad_sym = excluded.kicad_sym, svg = excluded.svg, source = excluded.source,
      taken = excluded.taken;

  else
    raise exception 'no document % in a catalogue: catalogue, stock, needs, products, watch, lib-fp-*, lib-sym-*', d;
  end if;

  -- '' when what was written leaves the document empty, so none is there to read.
  return coalesce(tag(doc_json(o, d)), '');
end $$;

create function doc_drop(o text, d text, known text) returns boolean language plpgsql as $$
begin
  if nullif(known, '') is not null and tag(doc_json(o, d)) is distinct from known then
    raise exception '% of % was changed by another session meanwhile: nothing taken away, run the command again', d, o;
  end if;
  if d like 'lib-fp-%' then
    delete from footprint where org = o and lib_doc('fp', name) = d;
  elsif d like 'lib-sym-%' then
    delete from symbol where org = o and lib_doc('sym', name) = d;
  else
    raise exception '% of %: a catalogue''s document is emptied, not taken away', d, o;
  end if;
  return found;
end $$;

-- The documents a catalogue has, by name.
create function doc_names(o text) returns setof text language sql stable as $$
  select 'catalogue' from org g where g.org = o and (g.currency is not null or exists (select 1 from rate where org = o)
                                                  or exists (select 1 from rate_source where org = o) or exists (select 1 from part_removed where org = o))
  union all select 'stock' where exists (select 1 from lot where org = o)
  union all select 'needs' where exists (select 1 from need where org = o) or exists (select 1 from purchase where org = o)
  union all select 'products' where exists (select 1 from product where org = o)
  union all select 'watch' where exists (select 1 from watch_run where org = o)
  union all select lib_doc('fp', name) from footprint where org = o
  union all select lib_doc('sym', name) from symbol where org = o
$$;

-- A document as the engine sees it: none when the catalogue has nothing of that kind.
create function doc_json(o text, d text) returns json language sql stable as $$
  select case when exists (select 1 from doc_names(o) n where n = d) then doc_body(o, d) end
$$;

-- Public facts. --------------------------------------------------------------------------------------------------

create function fact_json(fm text, fn text) returns json language sql stable as $$
  select json_strip_nulls(json_build_object(
    'mpn', f.mpn, 'maker', f.maker_name, 'description', f.description,
    'package', case when coalesce(f.package, f.pins::text, f.pitch::text, f.body_width::text, f.exposed_pad::text) is not null then
                 json_build_object('name', f.package, 'pins', f.pins, 'pitch', f.pitch,
                                   'body', case when f.body_width is not null then json_build_array(f.body_width, f.body_length) end,
                                   'exposed_pad', f.exposed_pad) end,
    'marking', f.marking, 'lifecycle', f.lifecycle,
    'footprints', (select json_agg(x.footprint order by x.footprint) from fact_footprint x where x.maker = f.maker and x.mpn = f.mpn),
    'symbols', (select json_agg(x.symbol order by x.symbol) from fact_symbol x where x.maker = f.maker and x.mpn = f.mpn),
    'design', (select json_agg(x.says order by x.n) from fact_design x where x.maker = f.maker and x.mpn = f.mpn),
    'read', (select json_agg(json_build_object('doc', r.doc, 'where', r.place,
                                               'facts', (select json_agg(g.field order by g.rank) from fact_read_gave g
                                                         where g.maker = r.maker and g.mpn = r.mpn and g.n = r.n),
                                               'on', r.read_on) order by r.n)
             from fact_read r where r.maker = f.maker and r.mpn = f.mpn)))
  from fact f where f.maker = fm and f.mpn = fn
$$;

create function fact_put(fm text, fn text, b json, known text) returns text language plpgsql as $$
declare
  bad text;
begin
  if tag(fact_json(fm, fn)) is distinct from known then
    raise exception 'fact % % was changed by another session meanwhile: nothing written, run the command again', fm, fn;
  end if;
  select string_agg(x, ', ') into bad from (
    select odd(b, array['maker', 'mpn', 'description', 'lifecycle', 'marking', 'package', 'read', 'design', 'footprints', 'symbols'], 'fact') x
    union all select odd(b->'package', array['name', 'pins', 'pitch', 'body', 'exposed_pad'], 'fact.package')
    union all select odd(v, array['doc', 'where', 'on', 'facts'], 'fact.read[]') from json_array_elements(arr(b->'read')) v) y where x is not null;
  if bad is not null then
    raise exception 'fact % %: fields the tables do not take: %', fm, fn, bad;
  end if;
  insert into fact (maker, mpn, maker_name, description, lifecycle, marking, package, pins, pitch, body_width, body_length, exposed_pad)
    values (fm, fn, coalesce(blank(b->>'maker'), fm), coalesce(b->>'description', ''), life(b->>'lifecycle'), blank(b->>'marking'),
            blank(b->'package'->>'name'), whole(b->'package'->'pins'), num(b->'package'->'pitch'), num(b->'package'->'body'->0),
            num(b->'package'->'body'->1), yes(b->'package'->'exposed_pad'))
  on conflict (maker, mpn) do update set maker_name = excluded.maker_name, description = excluded.description,
    lifecycle = excluded.lifecycle, marking = excluded.marking, package = excluded.package, pins = excluded.pins, pitch = excluded.pitch,
    body_width = excluded.body_width, body_length = excluded.body_length, exposed_pad = excluded.exposed_pad;
  delete from fact_read where maker = fm and mpn = fn and fact_read.n > json_array_length(arr(b->'read'));
  insert into fact_read (maker, mpn, n, doc, place, read_on)
    select fm, fn, r, v->>'doc', blank(v->>'where'), day(v->'on') from json_array_elements(arr(b->'read')) with ordinality x(v, r)
  on conflict (maker, mpn, n) do update set doc = excluded.doc, place = excluded.place, read_on = excluded.read_on;
  delete from fact_read_gave g where g.maker = fm and g.mpn = fn and not exists (
    select 1 from json_array_elements(arr(b->'read')) with ordinality x(v, r), json_array_elements_text(arr(v->'facts')) f
    where r = g.n and f = g.field);
  insert into fact_read_gave (maker, mpn, n, field, rank)
    select distinct on (r, f) fm, fn, r, f, k
    from json_array_elements(arr(b->'read')) with ordinality x(v, r), json_array_elements_text(arr(v->'facts')) with ordinality y(f, k)
    order by r, f, k
  on conflict (maker, mpn, n, field) do update set rank = excluded.rank;
  delete from fact_design where maker = fm and mpn = fn and fact_design.n > json_array_length(arr(b->'design'));
  insert into fact_design (maker, mpn, n, says)
    select fm, fn, r, s from json_array_elements_text(arr(b->'design')) with ordinality x(s, r)
  on conflict (maker, mpn, n) do update set says = excluded.says;
  delete from fact_footprint x where x.maker = fm and x.mpn = fn and not exists (select 1 from json_array_elements_text(arr(b->'footprints')) f where f = x.footprint);
  insert into fact_footprint (maker, mpn, footprint) select distinct fm, fn, f from json_array_elements_text(arr(b->'footprints')) f on conflict do nothing;
  delete from fact_symbol x where x.maker = fm and x.mpn = fn and not exists (select 1 from json_array_elements_text(arr(b->'symbols')) f where f = x.symbol);
  insert into fact_symbol (maker, mpn, symbol) select distinct fm, fn, f from json_array_elements_text(arr(b->'symbols')) f on conflict do nothing;
  return tag(fact_json(fm, fn));
end $$;
