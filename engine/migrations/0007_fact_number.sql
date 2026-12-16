-- A fact's row is known by the file name of its number (letters, digits, - . _; the rest as -), and that was given back as the
-- part's number too: facts of MT41K256M16TW-107:P were kept, and never found by it. The number as the maker writes it gets a
-- column, as the maker's name has, and fact_json and fact_put are as in 0003 with it read and written. Rows there already take
-- theirs from a catalogue's part whose number gives that file name.
alter table fact add column number text;
update fact f set number = coalesce(
  (select min(trim(p.mpn)) from part p where regexp_replace(trim(p.mpn), '[^A-Za-z0-9._-]', '-', 'g') = f.mpn), f.mpn);
alter table fact alter column number set not null;

create or replace function fact_json(fm text, fn text) returns json language sql stable as $$
  select json_strip_nulls(json_build_object(
    'mpn', f.number, 'maker', f.maker_name, 'description', f.description,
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

create or replace function fact_put(fm text, fn text, b json, known text) returns text language plpgsql as $$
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
  insert into fact (maker, mpn, number, maker_name, description, lifecycle, marking, package, pins, pitch, body_width, body_length, exposed_pad)
    values (fm, fn, coalesce(blank(b->>'mpn'), fn), coalesce(blank(b->>'maker'), fm), coalesce(b->>'description', ''), life(b->>'lifecycle'), blank(b->>'marking'),
            blank(b->'package'->>'name'), whole(b->'package'->'pins'), num(b->'package'->'pitch'), num(b->'package'->'body'->0),
            num(b->'package'->'body'->1), yes(b->'package'->'exposed_pad'))
  on conflict (maker, mpn) do update set number = excluded.number, maker_name = excluded.maker_name, description = excluded.description,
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
