-- 0004: what the JSON store of 0001 holds goes into the tables of 0002, through the functions of 0003: the move
-- and every later write take a value apart the same way. First every field the JSON has is checked
-- against what the tables take: a field nowhere taken stops the move and is named, so that nothing is lost unseen.
-- Empty texts become nulls; a word the tables do not know (a lifecycle) is added as 'unknown' to be looked at.

set local sourcecraft.who = 'migration 0004';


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

insert into org (org) select org from json_part union select org from json_doc on conflict do nothing;

-- Parts first: everything else names them.
select count(part_put(org, id, body, null)) as parts from json_part;

-- The catalogue's own settings, then what names parts.
select count(doc_put(org, name, body, tag(doc_json(org, name)))) as documents from json_doc
  where name in ('catalogue', 'stock', 'needs', 'products', 'watch') or name like 'lib-fp-%' or name like 'lib-sym-%';

-- Price history in the order it came; lines of parts no longer in the catalogue go with them.
select count(price_add(r.org, r.part, r.body)) as price_lines from (
  select r.* from json_price r where exists (select 1 from part p where p.org = r.org and p.id = r.part) order by r.n) r;

select count(fact_put(maker, mpn, body, null)) as facts from json_fact;
insert into digest (maker, mpn, body) select maker, mpn, body from json_digest;
