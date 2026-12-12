-- Indexes on the foreign keys that point at tables which grow with use. PostgreSQL indexes the referenced key, not the
-- referencing one: without these, removing a part or renaming it reads every lot, need, BOM line, alternate and
-- candidate row to check the key, and gathering a part's lots, needs and BOM lines reads whole tables too. Keys into the
-- small lookup tables (lifecycle, seller, level, state, kind) are left without: their rows are few and never go.
create index lot_part on lot (org, part);
create index need_part on need (org, part);
create index need_purchase on need (org, purchase);
create index bom_line_part on bom_line (org, part);
create index alternate_alt_part on alternate (org, alt_part);
create index candidate_chosen_as on candidate (org, chosen_as);

-- Statistics for the planner: tables filled by 0004 were never analysed.
do $$ declare t text; begin
  for t in select tablename from pg_tables where schemaname = current_schema() loop execute format('analyze %I', t); end loop;
end $$;
