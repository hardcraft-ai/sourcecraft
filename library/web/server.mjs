// The parts library's page, straight from its database: node server.mjs
// PARTS_DB (a connection address; the role needs only to read), PARTS_PORT 8795, PARTS_HOST 127.0.0.1, PARTS_URL the
// public address, PARTS_HEAD a file with what the place it runs in adds to <head>, PARTS_WISH where the form for missing parts is sent.
import { createHash } from "node:crypto";
import http from "node:http";
import fs from "node:fs";
import zlib from "node:zlib";
import { promisify } from "node:util";
import pg from "pg";

const env = process.env, here = new URL(".", import.meta.url), HOME = env.PARTS_URL || "https://parts.hardcraft.ai";
const db = new pg.Pool({ connectionString: env.PARTS_DB, max: 5, statement_timeout: 8000, connectionTimeoutMillis: 5000 });
db.on("error", e => console.error("database:", e.message));
const page = fs.readFileSync(new URL("page.html", here), "utf8"), license = fs.readFileSync(new URL("../LICENSE", here), "utf8");
const WISH = env.PARTS_WISH || "";       // without it the page has no form
const head = env.PARTS_HEAD ? fs.readFileSync(env.PARTS_HEAD, "utf8") : "";
const h = s => String(s ?? "").replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
const PER = 48, MOST = 2000, ISSUE = "https://github.com/hardcraft-ai/sourcecraft/issues/new?template=works-on-a-board.yml";
const deflate = promisify(zlib.deflateRaw), gzip = promisify(zlib.gzip);

const FIELDS = `p.id, p.title, p.grp, p.footprint, p.basis, p.symbol, m.footprint is not null as model, to_jsonb(s) - 'part' as source,
  (select facts->'attributes' from reading where part = p.id) as attributes,
  (select facts->>'mpn' from reading where part = p.id) as mpn,
  (select facts->'land_pattern' from reading where part = p.id) as land,
  (select jsonb_agg(jsonb_build_object('id', o.id, 'maker', os.maker, 'mpn', oq.facts->>'mpn', 'status', oq.facts->'attributes'->'status'->>'value', 'same', o.footprint = p.footprint) order by os.maker)
    from part o join source os on os.part = o.id join reading oq on oq.part = o.id where o.family = p.family and o.id <> p.id) as others,
  coalesce((select jsonb_agg(jsonb_build_object('same_footprint', same_footprint, 'who', who, 'board', board, 'day', day, 'link', link) order by day)
    from proven where part = p.id), '[]') as proven,
  (select jsonb_agg(jsonb_build_object('id', d.id, 'kind', d.kind, 'title', d.title, 'items', (select jsonb_agg(jsonb_build_object('impact', i->'impact', 'only', i->'only')) from jsonb_array_elements(d.facts->'items') i)) order by d.kind, d.id)
    from part_doc x join doc d on d.id = x.doc where x.part = p.id) as docs`;
const FROM = "from part p left join model m on m.footprint = p.footprint left join source s on s.part = p.id";
const DRAWN = `select ${FIELDS}, f.body as foot_body, f.svg as foot_svg, y.svg as sym_svg ${FROM} join footprint f on f.name = p.footprint left join symbol y on y.name = p.symbol`;
const PROVED = "exists (select from proven v where v.part = p.id and v.same_footprint)";

// ---- asking ------------------------------------------------------------------------------------------------

function wanted(q) {
  const words = (q.get("q") || "").slice(0, 200).toLowerCase().replace(/(\d)\s*x\s*(\d)/g, "$1x$2").split(/\s+/).filter(Boolean).slice(0, 8);
  const by = [], where = ["true"];
  if (words.length) { by.push(words.map(w => "%" + w.replace(/[\\%_]/g, "\\$&") + "%")); where.push(`p.find like all($${by.length}::text[])`); }
  if (q.get("group")) { by.push(q.get("group").slice(0, 80)); where.push(`p.grp = $${by.length}`); }
  if (q.get("proven")) where.push(PROVED);
  return { by, where: where.join(" and "), from: Math.min(Math.max(parseInt(q.get("from")) || 0, 0), 1e6) };
}

async function list(q) {
  const w = wanted(q), n = await db.query(`select count(*)::int n from part p where ${w.where}`, w.by);
  const r = await db.query(`${DRAWN} where ${w.where} order by p.pos, p.id limit ${PER} offset ${w.from}`, w.by);
  return { total: n.rows[0].n, from: w.from, rows: r.rows };
}

// ---- drawing -----------------------------------------------------------------------------------------------

const a = (text, href) => `<a href="${h(href)}" target="_blank" rel="noopener">${h(text)}</a>`;

// Searches by the maker's own order number. No seller's data stands on the page: their terms forbid keeping it.
const SELLERS = [["DigiKey", "https://www.digikey.com/en/products/result?keywords="], ["Mouser", "https://www.mouser.com/c/?q="], ["LCSC", "https://www.lcsc.com/search?q="]];
const ROHS = { "compliant": "RoHS compliant", "exempt": "RoHS by exemption", "not compliant": "not RoHS compliant" };
const LIFE = { "active": "active", "nrnd": "NOT FOR NEW DESIGNS", "last time buy": "LAST TIME BUY", "obsolete": "OBSOLETE", "preview": "preview" };

/** What the maker's documents say of the part itself: [text, page], for the card and the README. */
function said(p) {
  const A = p.attributes || {}, out = [], v = k => A[k]?.value, put = (k, text) => A[k] && out.push([text, A[k].page]);
  const span = k => `${String(v(k)?.[0]).replace("-", "\u2212")} to ${v(k)?.[1]} °C`;
  if (A.status) out.push([`${LIFE[v("status")] || v("status")}${A.status.day ? ` (${A.status.day})` : ""}`, A.status.page, A.status.url]);
  put("rohs", (ROHS[v("rohs")] || v("rohs")) + (v("rohs_exemption") ? ` ${v("rohs_exemption")}` : ""));
  put("reach", `REACH: ${v("reach")}`);
  put("halogen_free", v("halogen_free") ? "halogen free" : "not halogen free");
  put("msl", `MSL ${v("msl")}${v("reflow_peak") ? `, ${v("reflow_peak")} °C peak` : ""}`);
  put("temp_ambient", `${span("temp_ambient")} ambient`);
  put("temp_junction", `${span("temp_junction")} junction`);
  put("lead_finish", `finish ${v("lead_finish")}`);
  put("qualification", v("qualification"));
  put("marking", `marked ${v("marking")}`);
  put("packing", v("packing"));
  return out;
}

/** The solder paste as the footprint has it, counted from what is drawn: the page never says another thing than the file. */
function pasted(body, land) {
  if (!body?.includes('"F.Paste"')) return "";
  const pads = body.split("(pad ").slice(1), size = s => (s.match(/\(size ([\d.]+) ([\d.]+)\)/) || []).slice(1).map(Number), n = v => String(Math.round(v * 100) / 100);
  const only = pads.filter(s => s.startsWith('""') && s.includes('(layers "F.Paste")')), margin = body.match(/\(solder_paste_margin (-?[\d.]+)\)/);
  const out = [margin ? `the leads' pads with a margin of ${margin[1].replace("-", "\u2212")} mm, as the maker says` : "the leads' pads in full"];
  if (only.length && only.every(s => s.includes(" custom "))) out.push(`the ring in ${only.length} parts, clear of the hole`);
  else if (only.length) {
    const ep = pads.find(s => s.includes("pad_prop_heatsink")), [w, l] = size(only[0]), [W, L] = ep ? size(ep) : [];
    const share = ep && Math.round(only.reduce((sum, s) => { const [x, y] = size(s); return sum + x * y; }, 0) / (W * L) * 100);
    out.push(`the centre pad ${only.length === 1 ? `in one window of ${n(w)} \u00d7 ${n(l)} mm` : `in ${only.length} windows of ${n(w)} \u00d7 ${n(l)} mm`}${ep ? `, ${share} % of it${land?.paste_coverage ? ", the maker's figure" : ""}` : ""}`);
  }
  return `Solder paste: ${out.join("; ")}${land?.stencil ? `; the maker's stencil is ${land.stencil} mm` : ""}`;
}

function facts(p) {
  const s = p.source, out = [], at = (n, u) => a(`p.\u00a0${n}`, `${u}#page=${n}`);
  if (s) {
    const where = s.package_url ? "on the maker's own sheet " : "";
    out.push(`<li>${a(`${s.maker} datasheet`, s.url)} ${h(s.revision)}: pins ${s.pins_url ? `in ${a(s.pins_doc, s.pins_url)}` : at(s.pins_page, s.url)}, package ${where}${at(s.package_page, s.package_url || s.url)}</li>`);
    const ends = ["nrnd", "last time buy", "obsolete"].includes(p.attributes?.status?.value), all = said(p), told = ends ? all.slice(1) : all;
    if (ends) out.unshift(`<li class="no">${h(all[0][0])}, says the maker (${all[0][2] ? a("product page", all[0][2]) : at(all[0][1], s.url)})</li>`);
    if (told.length) out.push(`<li>The maker says: ${told.map(([text]) => h(text)).join(" · ")} (${[...new Set(told.map(x => x[1]).filter(Boolean))].sort((x, y) => x - y).map(n => at(n, s.url)).join(", ")})</li>`);
    out.push(`<li>${p.mpn ? `Order number ${h(p.mpn)}: look` : "Look"} it up at ${SELLERS.map(([n, u]) => a(n, u + encodeURIComponent(p.mpn || p.id))).join(", ")}</li>`);
    if (p.others) out.push(`<li>Same pins, other makers: ${p.others.map(o => `<a href="/part/${encodeURIComponent(o.id)}">${h(o.maker)} ${h(o.mpn)}</a>${o.status || !o.same ? ` (${[o.status && h(LIFE[o.status] || o.status), !o.same && "footprint of its own"].filter(Boolean).join(", ")})` : ""}`).join(", ")}</li>`);
    if (s.note) out.push(`<li>${h(s.note)}</li>`);
    const paste = pasted(p.foot_body, p.land);
    if (paste) out.push(`<li>${h(paste)}</li>`);
    out.push(`<li>${s.reads === 2 ? "Read twice, both the same" : "Read once"}${s.fetched ? `, ${h(s.fetched)}` : ""}${s.checked && s.checked > s.fetched ? `, still the same ${h(s.checked)}` : ""}</li>`);
  } else out.push(`<li>${p.basis ? `Drawn from: ${h(p.basis)}` : "Datasheet page not recorded yet"}</li>`);
  for (const d of p.docs || []) out.push(`<li${touches(d, p) ? ' class="no"' : ""}><a href="/part/${encodeURIComponent(p.id)}#${h(d.id)}">${h(d.kind === "kit" ? `How the maker uses it: ${d.title}` : `Errata: ${counted(d, p)}`)}</a></li>`);
  const boards = l => l.map(b => `${b.link ? a(b.board, b.link) : h(b.board)} (${h(b.who)}, ${h(b.day)})`).join(", ");
  const ours = p.proven.filter(b => b.same_footprint), other = p.proven.filter(b => !b.same_footprint);
  if (ours.length) out.push(`<li class="yes">Works on a real board: ${boards(ours)}</li>`);
  if (other.length) out.push(`<li>Part works on a board with another footprint: ${boards(other)}</li>`);
  if (!ours.length) {
    const tell = `${ISSUE}&title=${encodeURIComponent("Works on a board: " + p.id)}&part=${encodeURIComponent(p.id)}`;
    out.push(`<li>${other.length ? "This footprint is not yet proven." : "Not yet proven on a board."} ${a("I built one", tell)}</li>`);
  }
  return `<ul class="facts">${out.join("")}</ul>`;
}

// ---- errata sheets and development kits, digested ----------------------------------------------------------------

const bare = n => String(n).toUpperCase().replace(/[^A-Z0-9]/g, "");
/** The document's items that tell of this part: some errata are of one size or package of the family only. */
const own = (d, p) => (d.items || []).filter(e => !e.only?.length || e.only.some(o => bare(p.mpn || p.id).startsWith(bare(o)) || bare(o).startsWith(bare(p.mpn || p.id))));
const touches = (d, p) => own(d, p).filter(e => e.impact === "circuit").length;
const counted = (d, p) => { const n = own(d, p).length, c = touches(d, p); return `${n} known fault${n === 1 ? "" : "s"}${c ? `, ${c} to know before the board is drawn` : ""}`; };
const DOCS = `select d.id, d.kind, d.maker, d.title, d.url, d.revision, d.day, d.fetched::text, d.reads, d.covers, d.facts from doc d`;
// Within a kind, the faults of the most silicon revisions come first.
const open_ = r => { const { facts, ...d } = r, n = e => e.affects?.length || 0; return { ...d, ...facts, items: d.kind === "kit" ? facts.items : [...facts.items].sort((x, y) => n(y) - n(x)) }; };
const docsOf = async part => (await db.query(`${DOCS} join part_doc x on x.doc = d.id where x.part = $1 order by d.kind, d.id`, [part])).rows.map(open_);
const IMPACT = [["circuit", "Know these before the board is drawn"], ["limits", "Figures worse than the datasheet's"], ["firmware", "For the firmware"]];
const place = e => [e.page && `${e.doc === "schematic" ? "schematic " : ""}p. ${e.page}`, e.section && `section ${e.section}`].filter(Boolean).join(", ");

/** The digests on the part's own page. */
function digests(D, p) {
  const at = (d, e) => { const w = place(e), u = (e.doc === "schematic" ? d.schematic_url : d.url) || ""; return !w ? "" : ` <small>(${e.page && /\.pdf($|[?#])/i.test(u) ? a(w, `${u.split("#")[0]}#page=${e.page}`) : h(w)})</small>`; };
  const foot = d => `${d.note ? `<p>${h(d.note)}</p>` : ""}<p class="from">In our own words from ${a(`${d.maker} ${d.id}`, d.url)}, revision ${h(d.revision)}${d.day ? ` (${h(d.day)})` : ""}, fetched ${h(d.fetched)}; ${d.reads === 2 ? "held against the document by a second reader" : "read once"}. The maker's document is what counts. <a href="/doc/${encodeURIComponent(d.id)}.md">As text</a></p>`;
  const fault = (d, e) => `<li><b>${h(e.block)}: ${h(e.title)}</b>${at(d, e)}<br>${h(e.what)}<br><b>Way round:</b> ${h(e.workaround || "none given")}${e.affects?.length ? `<br><small>Silicon ${h(e.affects.join(", "))}${d.silicon?.length && e.affects.length < d.silicon.length ? `; not in ${h(d.silicon.filter(s => !e.affects.includes(s)).join(", "))}` : ""}</small>` : ""}</li>`;
  return D.map(d => {
    const top = `<section class="doc" id="${h(d.id)}"><h2>${d.kind === "kit" ? "How the maker uses it: " : "Errata: "}${h(d.title)}</h2><p>${h(d.summary)}</p>`;
    if (d.kind === "kit") {
      const more = [d.mounted && h(`${d.mounted} is mounted`), d.page_url && a("the kit's page", d.page_url), d.schematic_url && a("its schematic", d.schematic_url)].filter(Boolean).join(", ");
      return `${top}<dl>${d.items.map(e => `<dt>${h(e.block)}</dt><dd>${h(e.text)}${at(d, e)}</dd>`).join("")}</dl>${more ? `<p>The kit: ${more}.</p>` : ""}${foot(d)}</section>`;
    }
    const mine = own(d, p), rest = d.items.length - mine.length;
    return top + IMPACT.map(([k, name]) => {
      const l = mine.filter(e => e.impact === k), list = `<ul>${l.map(e => fault(d, e)).join("")}</ul>`;
      return !l.length ? "" : k === "firmware" ? `<details><summary>${name}: ${l.length}</summary>${list}</details>` : `<h3>${name}</h3>${list}`;
    }).join("") + (rest ? `<p>${rest} more in the document, of other parts it covers.</p>` : "") + foot(d) + "</section>";
  }).join("\n");
}

/** The same as plain text, for the ZIP, a project's own library and programs. */
function written(d) {
  const w = e => place(e) && ` (${place(e)})`, list = l => l.map(e => `- **${e.block}: ${e.title}**${w(e)}\n  ${e.what}\n  Way round: ${e.workaround || "none given"}\n  Silicon: ${(e.affects || []).join(", ")}${e.only?.length ? `; only ${e.only.join(", ")}` : ""}\n`).join("");
  const body = d.kind === "kit" ? d.items.map(e => `- **${e.block}**${w(e)}: ${e.text}\n`).join("") + [["Mounted", d.mounted], ["Kit", d.page_url], ["Schematic", d.schematic_url]].filter(x => x[1]).map(([k, u]) => `\n${k}: ${u}\n`).join("")
    : IMPACT.map(([k, name]) => [name, d.items.filter(e => e.impact === k)]).filter(x => x[1].length).map(([name, l]) => `## ${name}\n\n${list(l)}`).join("\n");
  return `# ${d.title}\n\n${d.summary}\n\nCovers: ${d.covers.join(", ")}\nFrom: ${d.maker} ${d.id}, revision ${d.revision}${d.day ? ` (${d.day})` : ""}, ${d.url}, fetched ${d.fetched}\nA digest in SourceCraft's own words, ${d.reads === 2 ? "held against the document by a second reader" : "read once"}; the maker's document is what counts. CC0.\n${d.note ? `\n${d.note}\n` : ""}\n${body}`;
}

function card(p) {
  const big = p.model ? `<img alt="3D model of ${h(p.title)}" loading="lazy" width="440" height="330" src="/img/${encodeURIComponent(p.footprint)}.png">` : `<div class="pic">${p.foot_svg}</div>`;
  return `<li class="card" data-id="${h(p.id)}" data-title="${h(p.title)}"><div class="big">${big}</div>
<div class="two"><div class="pic">${p.sym_svg || ""}</div><div class="pic">${p.foot_svg}</div></div>
<h2><a href="/part/${encodeURIComponent(p.id)}">${h(p.title)}</a></h2><code>${h(p.footprint)}</code>${facts(p)}<button type="button" class="put">Put in the basket</button></li>`;
}

const asked = WISH ? page : page.replace(/<!--wish-->[^]*<!--\/wish-->\n/, "");
const fill = o => asked.replace(/@@([A-Z]+)@@/g, (m, k) => ({ WISH, ASK: WISH && ' <a href="#wish">Ask for it</a>.', ...o })[k] ?? "");

async function home(q) {
  const [l, g, n] = await Promise.all([list(q), db.query("select grp, min(pos) from part group by grp order by 2"),
    db.query(`select count(*)::int n, count(*) filter (where ${PROVED})::int ok from part p`)]);
  const { n: all, ok } = n.rows[0], now = q.get("group") || "";
  const chip = (name, v, on, text) => `<button type="button" class="chip" data-${name}="${h(v)}" aria-pressed="${on}">${h(text)}</button>`;
  const chips = [chip("group", "", !now, "All"), ...g.rows.map(r => chip("group", r.grp, now === r.grp, r.grp))];
  if (ok) chips.push(chip("proven", "1", !!q.get("proven"), "Proven on a board"));
  return fill({
    TITLE: "Free KiCad symbols, footprints and 3D models, CC0 | SourceCraft", URL: HOME + "/", HEAD: head, LICENSE: h(license),
    DESC: `${all} KiCad parts with symbol, footprint and 3D model that belong together. Pick the ones you need, download them as one ZIP. CC0: free for any use.`,
    CHIPS: chips.join(" "), Q: h((q.get("q") || "").slice(0, 200)), CARDS: l.rows.map(card).join("\n"), TOTAL: l.total, SHOWN: l.from + l.rows.length, ALL: all,
  });
}

async function one(id) {
  const r = await db.query(`${DRAWN} where p.id = $1`, [id]), p = r.rows[0];
  if (!p) return null;
  const all = (await db.query("select count(*)::int n from part")).rows[0].n;
  return fill({
    TITLE: `${h(p.title)}: KiCad symbol and footprint | SourceCraft`, URL: `${HOME}/part/${encodeURIComponent(p.id)}`, HEAD: head, LICENSE: h(license),
    DESC: `${h(p.title)}: free KiCad symbol, footprint ${h(p.footprint)}${p.model ? " and 3D model" : ""} that belong together, CC0. Download as a ZIP.`,
    CHIPS: `<a class="chip" href="/">All ${all} parts</a>`, CARDS: card(p), DOCS: digests(p.docs ? await docsOf(id) : [], p), TOTAL: 1, SHOWN: 1, ALL: all,
  });
}

// ---- the ZIP, written out file by file ---------------------------------------------------------------------

async function zip(res, files) {
  const dir = [], d = new Date();
  let at = 0, count = 0;
  const time = d.getHours() << 11 | d.getMinutes() << 5 | d.getSeconds() >> 1, day = (d.getFullYear() - 1980) << 9 | (d.getMonth() + 1) << 5 | d.getDate();
  const send = b => {
    at += b.length;
    if (res.destroyed || res.write(b)) return null;
    return new Promise(ok => { const done = () => { res.off("drain", done); res.off("close", done); ok(); }; res.on("drain", done); res.on("close", done); });
  };
  for await (const [name, text] of files) {
    if (res.destroyed) return;
    const raw = Buffer.from(text), n = Buffer.from(name), small = await deflate(raw);
    const f = Buffer.alloc(26);                       // the fields both headers share
    for (const [v, o] of [[20, 0], [0x800, 2], [8, 4], [time, 6], [day, 8], [n.length, 22]]) f.writeUInt16LE(v, o);
    f.writeUInt32LE(zlib.crc32(raw), 10); f.writeUInt32LE(small.length, 14); f.writeUInt32LE(raw.length, 18);
    const tail = Buffer.alloc(14);
    tail.writeUInt32LE(at, 10);
    dir.push(Buffer.concat([Buffer.from([80, 75, 1, 2, 20, 0]), f, tail, n]));
    count++;
    await send(Buffer.concat([Buffer.from([80, 75, 3, 4]), f, n, small]));
  }
  const all = Buffer.concat(dir), end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(count, 8); end.writeUInt16LE(count, 10); end.writeUInt32LE(all.length, 12); end.writeUInt32LE(at, 16);
  await send(all);
  res.end(end);
}

// The symbol with the part's own datasheet, maker and order number in its fields: a bill of materials needs no more.
function dressed(p) {
  const s = p.source, safe = v => String(v).replace(/["\\\n]/g, "");
  if (!s || !p.body) return p.body;
  const field = (k, v) => `(property "${k}" "${safe(v)}" (at 0 0 0) (hide yes) (effects (font (size 1.27 1.27))))`;
  const more = p.mpn ? `${field("Manufacturer", s.maker)}\n\t\t${field("MPN", p.mpn)}\n\t\t` : "";
  return p.body.replace('(property "Datasheet" ""', () => `${more}(property "Datasheet" "${s.url.replace(/["\\\s]/g, encodeURIComponent)}"`);
}

// ---- for programs: every part without its drawings, and the drawings of the parts named --------------------------

let told = null;                                     // the index as it was made last, kept for a minute
async function index() {
  if (!told || Date.now() - told.at > 60000) {
    const r = await db.query(`select p.id, p.title, p.grp as "group", p.footprint, p.family, s.maker, q.facts->>'mpn' as mpn, to_jsonb(s) - 'part' - 'maker' as source,
      q.facts->'attributes' as attributes, ${PROVED} as proven, left(md5(p.sum || f.sum || coalesce(m.sum, '')), 12) as rev,
      (select jsonb_agg(jsonb_build_object('id', d.id, 'kind', d.kind, 'title', d.title, 'revision', d.revision) order by d.kind, d.id) from part_doc x join doc d on d.id = x.doc where x.part = p.id) as docs
      from part p join footprint f on f.name = p.footprint left join model m on m.footprint = p.footprint left join source s on s.part = p.id left join reading q on q.part = p.id order by p.pos, p.id`);
    const text = JSON.stringify({ library: HOME, license: "CC0-1.0", parts: r.rows });
    told = { at: Date.now(), text, tag: `"${createHash("md5").update(text).digest("hex")}"` };
  }
  return told;
}

async function drawings(ids) {
  const P = (await db.query(`select ${FIELDS}, p.body ${FROM} where p.id = any($1) order by p.pos, p.id`, [ids])).rows;
  const F = (await db.query("select f.name, f.body, m.step from footprint f left join model m on m.footprint = f.name where f.name = any($1)", [[...new Set(P.map(p => p.footprint))]])).rows;
  return { parts: P.map(p => ({ id: p.id, symbol: dressed(p), footprint: p.footprint })), footprints: F };
}

async function* shelf(ids) {                          // ids null: the whole library
  const R = "sourcecraft/";
  const P = (await db.query(`select ${FIELDS}, p.body ${FROM} ${ids ? "where p.id = any($1)" : ""} order by p.pos, p.id`, ids ? [ids] : [])).rows;
  const power = (await db.query("select body from supply order by pos")).rows.map(r => r.body);
  yield [R + "sourcecraft.kicad_sym", `(kicad_symbol_lib\n\t(version 20241209)\n\t(generator "sourcecraft")\n\t${[...P.filter(p => p.body).map(dressed), ...power].join("\n\t")}\n)\n`];
  for (const f of new Set(P.map(p => p.footprint))) {
    const { body, step } = (await db.query("select f.body, m.step from footprint f left join model m on m.footprint = f.name where f.name = $1", [f])).rows[0];
    yield [`${R}sourcecraft.pretty/${f}.kicad_mod`, body];
    if (step) yield [`${R}sourcecraft.3dshapes/${f}.step`, step];
  }
  const papers = (await db.query(`${DOCS} where exists (select from part_doc x where x.doc = d.id and x.part = any($1)) order by d.id`, [P.map(p => p.id)])).rows.map(open_);
  for (const d of papers) yield [`${R}notes/${d.id}.md`, written(d)];
  const src = p => {
    const s = p.source;
    if (!s) return p.basis ? "drawn from: " + p.basis : "datasheet page not recorded yet";
    return `${s.maker} datasheet ${s.revision}, ${s.pins_url ? `pins in ${s.pins_doc}, ${s.pins_url}` : `pins p. ${s.pins_page}`}, ${s.url}; package p. ${s.package_page}${s.package_url ? ", " + s.package_url : ""}`;
  };
  yield [R + "README.txt", `SourceCraft parts for KiCad 9 or newer. CC0: free for any use. ${HOME}

Unzip into the folder of your .kicad_pro, so that this folder is sourcecraft/ beside it. Then in KiCad:
  Preferences > Manage Symbol Libraries > Project: add \${KIPRJMOD}/sourcecraft/sourcecraft.kicad_sym as sourcecraft
  Preferences > Manage Footprint Libraries > Project: add \${KIPRJMOD}/sourcecraft/sourcecraft.pretty as sourcecraft

Check each part against its datasheet before you order boards.

Parts:
${P.map(p => `  ${p.id}: ${p.title}\n    ${src(p)}${p.mpn ? `\n    order number ${p.mpn}` : ""}\n${said(p).length ? `    the maker says: ${said(p).map(([text]) => text).join("; ")}\n` : ""}${(p.docs || []).map(d => `    ${d.kind === "kit" ? `how the maker uses it (${d.title})` : `errata, ${counted(d, p)}`}: notes/${d.id}.md\n`).join("")}    ${p.proven.some(b => b.same_footprint) ? "works on a real board" : "not yet proven on a board"}`).join("\n")}
`];
  yield [R + "LICENSE.txt", license];
}

// ---- answering ---------------------------------------------------------------------------------------------

const HTML = "text/html; charset=utf-8", TEXT = "text/plain; charset=utf-8", JSON_ = "application/json; charset=utf-8";

async function answer(req, res) {
  const u = new URL(req.url, "http://x"), path = u.pathname;
  const out = async (type, body, more = {}, code = 200) => {
    const z = body.length > 1400 && type !== "image/png" && /\bgzip\b/.test(req.headers["accept-encoding"] || "");
    const b = z ? await gzip(body) : Buffer.from(body);
    res.writeHead(code, { "Content-Type": type, "Content-Length": b.length, "Cache-Control": "no-cache", Vary: "Accept-Encoding", ...(z ? { "Content-Encoding": "gzip" } : {}), ...more });
    res.end(req.method === "HEAD" ? undefined : b);
  };
  if (path === "/zip" && ["GET", "POST"].includes(req.method)) {
    let names = u.searchParams.get("parts") || "";
    if (req.method === "POST") {
      let b = "";
      for await (const c of req) { b += c; if (b.length > 200000) return out(TEXT, "Too long.\n", { Connection: "close" }, 413); }
      names = new URLSearchParams(b).get("parts") || "";
    }
    let ids = null;
    if (!(req.method === "GET" && u.searchParams.get("all"))) {
      ids = [...new Set(names.split(",").map(i => i.trim()).filter(Boolean))];
      if (!ids.length || ids.length > MOST) return out(TEXT, `Name the parts, at most ${MOST}: /zip?parts=R_0603,2N7002\n`, {}, 400);
      const have = new Set((await db.query("select id from part where id = any($1)", [ids])).rows.map(r => r.id)), gone = ids.filter(i => !have.has(i));
      if (gone.length) return out(TEXT, `No such part: ${gone.slice(0, 20).join(", ")}\n`, {}, 404);
    }
    res.writeHead(200, { "Content-Type": "application/zip", "Content-Disposition": 'attachment; filename="sourcecraft-parts.zip"', "Cache-Control": "no-store" });
    return zip(res, shelf(ids));
  }
  if (!["GET", "HEAD"].includes(req.method)) return out(TEXT, "Not here.\n", { Allow: "GET, HEAD" }, 405);
  if (path === "/") return out(HTML, await home(u.searchParams));
  if (path === "/cards") { const l = await list(u.searchParams); return out(HTML, l.rows.map(card).join("\n"), { "X-Total": l.total, "X-Shown": l.from + l.rows.length }); }
  if (path === "/api/parts") { const l = await list(u.searchParams); return out(JSON_, JSON.stringify({ total: l.total, from: l.from, parts: l.rows.map(({ foot_svg, sym_svg, foot_body, ...p }) => ({ ...p, paste: pasted(foot_body, p.land) })) })); }
  if (path === "/api/index") {
    const i = await index();
    if (req.headers["if-none-match"] === i.tag) { res.writeHead(304, { ETag: i.tag }); return res.end(); }
    return out(JSON_, i.text, { ETag: i.tag });
  }
  if (path === "/api/drawings") {
    const ids = [...new Set((u.searchParams.get("parts") || "").split(",").map(i => i.trim()).filter(Boolean))];
    if (!ids.length || ids.length > 100) return out(TEXT, "Name the parts, at most 100: /api/drawings?parts=R_0603,2N7002\n", {}, 400);
    return out(JSON_, JSON.stringify(await drawings(ids)));
  }
  if (path === "/api/docs") return out(JSON_, JSON.stringify(await docsOf((u.searchParams.get("part") || "").slice(0, 100))));
  if (path === "/healthz") { const n = (await db.query("select count(*)::int n from part")).rows[0].n; return out(JSON_, JSON.stringify({ ok: n > 0, parts: n }), {}, n ? 200 : 503); }
  if (path === "/robots.txt") return out(TEXT, `User-agent: *\nAllow: /\nDisallow: /u/\nDisallow: /zip\nDisallow: /cards\n\nSitemap: ${HOME}/sitemap.xml\n`);
  if (path === "/sitemap.xml") {
    const r = (await db.query("select id, to_char(changed, 'YYYY-MM-DD') d from part order by pos, id limit 49000")).rows;
    const last = r.reduce((m, x) => x.d > m ? x.d : m, "2026-12-26"), line = (l, d) => `<url><loc>${l}</loc><lastmod>${d}</lastmod></url>`;
    return out("application/xml", `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[line(HOME + "/", last), ...r.map(x => line(`${HOME}/part/${encodeURIComponent(x.id)}`, x.d))].join("\n")}\n</urlset>\n`);
  }
  let m = path.match(/^\/img\/([^/]+)\.png$/);
  if (m) {
    const r = (await db.query("select png, md5(png) tag from model where footprint = $1", [decodeURIComponent(m[1])])).rows[0];
    if (r) {
      const tag = `"${r.tag}"`;
      if (req.headers["if-none-match"] === tag) { res.writeHead(304, { ETag: tag }); return res.end(); }
      return out("image/png", r.png, { ETag: tag, "Cache-Control": "public, max-age=86400" });
    }
  }
  m = path.match(/^\/doc\/([^/]+)\.md$/);
  if (m) {
    const r = (await db.query(`${DOCS} where d.id = $1`, [decodeURIComponent(m[1])])).rows[0];
    return r ? out("text/markdown; charset=utf-8", written(open_(r))) : out(TEXT, "Not here.\n", {}, 404);
  }
  m = path.match(/^\/part\/([^/]+)$/);
  const t = m && await one(decodeURIComponent(m[1]));
  return t ? out(HTML, t) : out(TEXT, "Not here.\n", {}, 404);
}

const server = http.createServer((req, res) => answer(req, res).catch(e => {
  const bad = e instanceof URIError || e.code === "ERR_INVALID_URL";
  if (!bad) console.error(req.method, req.url, e.message);
  if (res.headersSent) return res.destroy();
  res.writeHead(bad ? 400 : 503, { "Content-Type": TEXT });
  res.end(bad ? "Not an address.\n" : "The library is away for a moment.\n");
}));
server.requestTimeout = 30000;
server.listen(+env.PARTS_PORT || 8795, env.PARTS_HOST || "127.0.0.1", () => console.log("parts: listening on", server.address()));
