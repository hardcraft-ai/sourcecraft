-- The board fab that a quote's parts were priced at is the "fab" (PCBCraft says so since its fabs and the makers of
-- parts were told apart); "maker" is still read for quotes written before. doc_put as in 0006, the parts' fab taken
-- by either name.
create or replace function doc_put(o text, d text, b json, known text) returns text language plpgsql as $$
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
      union all select odd(q->'parts', array['fab', 'maker', 'basic_kinds', 'extended_kinds', 'unknown', 'without_makers_number', 'cost_a_board',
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
               blank(coalesce(q->'parts'->>'fab', q->'parts'->>'maker')), whole(q->'parts'->'basic_kinds'), whole(q->'parts'->'extended_kinds'), whole(q->'parts'->'unknown'),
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
      union all select odd(v, array['part', 'level', 'what', 'flag', 'used_by', 'slack_days'], 'warnings[]') from json_array_elements(arr(b->'warnings')) v
    ) y where x is not null;
    if bad is not null then raise exception '%: fields the tables do not take: %', d, bad; end if;
    -- The watch's last word is made again whole each time: what it said before is not history.
    delete from warning where org = o;
    insert into warning (org, n, part, level, what, flag, slack_days)
      select o, n, v->>'part', v->>'level', v->>'what', blank(v->>'flag'), (v->>'slack_days')::numeric from json_array_elements(arr(b->'warnings')) with ordinality w(v, n);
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
