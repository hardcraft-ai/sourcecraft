-- Whose part a seller sells under its code: one number may be several makers' part (the original and its copies), and an offer
-- for another maker's was kept as the part's own with nothing to tell it by. The maker as the seller names it, with part_json
-- and part_put as in 0003 and it read and written; offers there already take theirs when the seller is next asked.
alter table offer add column maker text;

create or replace function part_json(o text, i text) returns json language sql stable as $$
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
        'maker', s.maker, 'lifecycle', s.lifecycle, 'basic', s.basic, 'replacement', s.replacement,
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

create or replace function part_put(o text, i text, b json, known text) returns text language plpgsql as $$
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
    union all select odd(v, array['seller', 'code', 'maker', 'url', 'currency', 'moq', 'stock', 'packaging', 'lead_days', 'lifecycle', 'last_buy',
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
  insert into offer (org, part, seller, code, maker, rank, url, currency, moq, stock, packaging, lead_days, lifecycle, last_buy, basic, replacement,
                     not_normally_stocked, rohs, reach, msl, eccn, hts, origin, seen)
    select o, i, n.seller, n.code, blank(n.v->>'maker'), n.rank, blank(n.v->>'url'), blank(n.v->>'currency'), whole(n.v->'moq'), whole(n.v->'stock'), blank(n.v->>'packaging'),
           whole(n.v->'lead_days'), life(n.v->>'lifecycle'), day(n.v->'last_buy'), yes(n.v->'basic'), blank(n.v->>'replacement'),
           coalesce((n.v->'signals')::jsonb ? 'not normally stocked', false),
           blank(n.v->'compliance'->>'rohs'), blank(n.v->'compliance'->>'reach'), blank(n.v->'compliance'->>'msl'),
           blank(n.v->'compliance'->>'eccn'), blank(n.v->'compliance'->>'hts'), blank(n.v->'compliance'->>'origin'), at(n.v->'seen')
    from put_offer n
  on conflict (org, part, seller, code) do update set
    maker = excluded.maker, rank = excluded.rank, url = excluded.url, currency = excluded.currency, moq = excluded.moq, stock = excluded.stock, packaging = excluded.packaging,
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
