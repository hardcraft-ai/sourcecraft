// SPDX-License-Identifier: Apache-2.0
import { mountTable } from './formcraft-table.js';
// The SourceCraft pages: one bundle (data/catalogue.json) shown as tables that can be filtered,
// sorted and taken out as CSV or JSON. The problems come first: the Watch page lists the parts that
// may be lost or cannot be had, with the projects that need them.

const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const arr = (v) => (Array.isArray(v) ? v : []);

let data = null;
let current = null; // the table shown: { name, columns, rows }

// ---------------------------------------------------------------- figures

// The price of one piece when buying qty from a source: the break at or below qty (or the first).
function unitPrice(s, qty) {
  const b = arr(s.breaks).filter((x) => Array.isArray(x)).sort((a, c) => a[0] - c[0]);
  if (!b.length) return null;
  let p = b[0][1];
  for (const [n, v] of b) if (n <= Math.max(qty, s.moq || 1)) p = v;
  return p;
}

// The cheapest source in stock for qty pieces. Prices in different currencies are compared through
// the catalogue's own rates (catalogue.json: "currency" and "rates", one unit of each in the home
// currency); a currency without a rate is compared as it is.
function inHome(v, cur) {
  const r = data.rates?.[cur];
  return typeof r === 'number' ? v * r : v;
}

function best(part, qty) {
  const ok = arr(part.sources).filter((s) => !s.other_maker && (s.stock || 0) >= qty).map((s) => ({ s, p: unitPrice(s, qty) })).filter((x) => x.p != null);
  ok.sort((a, b) => inHome(a.p, a.s.currency) - inHome(b.p, b.s.currency));
  return ok[0] || null;
}

// Every price is told in the catalogue's own currency when it has one and a rate for the seller's
// (at today's rate, older prices too: a guide); the seller's own figures stay in its price breaks' title.
const home = () => data.currency || '';
function toHome(v, cur) {
  const r = data.rates?.[cur];
  return home() && cur && cur !== home() && typeof r === 'number' ? { v: v * r, cur: home() } : { v, cur: cur || home() };
}
const money = (v, cur) => {
  if (v == null) return '';
  const h = toHome(v, cur);
  return `${h.v >= 1 ? h.v.toFixed(2) : h.v.toFixed(4)} ${h.cur || ''}`.trim();
};
const lifeWord = (l) => String(l || '').toLowerCase();
const BAD_LIFE = ['obsolete', 'discontinued', 'last time buy', 'last-time-buy', 'not recommended for new designs', 'nrnd'];

function openNeeds() {
  const done = new Set(arr(data.orders).filter((o) => /^(received|saatu|cancelled|peruttu)$/i.test(o.state || '')).map((o) => o.id));
  return arr(data.needs).filter((n) => !done.has(n.order));
}

// What to say about a part: [level, text], the worst first. The watch comes from the engine (it
// knows the products and their states); only "no seller has N" depends on the number asked here.
function warningsOf(id) {
  return arr(data.watch).filter((w) => w.part === id);
}

function problems(part, qty) {
  const out = warningsOf(part.id).map((w) => [w.level, w.what]);
  const sources = arr(part.sources);
  if (qty > 1 && sources.length && !sources.some((s) => (s.stock || 0) >= qty)) out.push(['warn', `no seller has ${qty}`]);
  const rank = { bad: 0, warn: 1, info: 2 };
  return out.sort((a, b) => rank[a[0]] - rank[b[0]]);
}

function usedBy(id) {
  const out = [];
  for (const p of arr(data.products)) for (const l of arr(p.bom)) if (l.part === id) out.push({ p, l });
  return out;
}

const tag = ([lvl, t]) => `<span class="tag ${lvl}${String(t).length > 44 ? ' long' : ''}">${esc(t)}</span>`;

// A part's alternates: links to other parts of the catalogue, each of a kind. All but a functional
// one fit the board as it is; a pin-compatible one says what it does not do.
const KIND = {
  equal: ['ok', 'the same part under another number: another packing, a grade as good or better'],
  'drop-in': ['ok', 'another part with the same package, pins and ratings: nothing else changes'],
  'pin-compatible': ['info', 'fits the board, but does not do quite the same: see what differs'],
  functional: ['warn', 'does the job on another footprint: only in a new revision of the board'],
};
const kindTag = (k) => `<span class="tag ${(KIND[k] || ['info'])[0]}" title="${esc((KIND[k] || [0, 'kind not said: counts as drop-in'])[1])}">${esc(k || 'alternate')}</span>`;
const altNorm = (a) => (typeof a === 'string' ? { mpn: a, kind: '' } : a);
const stockOf = (p) => arr(p.sources).reduce((n, s) => n + (s.stock || 0), 0);
function conditions(a) {
  return [a.differs && `differs: ${a.differs}`, arr(a.needs).length && `needs ${arr(a.needs).join(', ')}`, a.kind === 'functional' && 'needs a new revision of the board'].filter(Boolean).join('; ');
}
// The parts a part is an alternate of.
function standsFor(id) {
  const out = [];
  for (const p of arr(data.parts)) for (const a of arr(p.alternates).map(altNorm)) if (a.part === id) out.push({ p, a });
  return out;
}
// Candidates to take the part's place, found before it is gone (sourcecraft candidates find):
// a proposal each, its kind as judged by the seller's parameters, to be read and approved.
function candidatesOf(p) {
  const c = p.candidates;
  if (!c) return '';
  const list = arr(c.list);
  const kindTag = (k) => `<span class="tag ${k === 'functional' ? 'warn' : k === 'pin-compatible' ? 'info' : 'ok'}" title="as judged by the seller's parameters: a proposal until its datasheet and pinout are read">${esc(k)}?</span>`;
  const rows = list.map((x) => `<tr>
      <td>${kindTag(x.kind)}</td>
      <td class="mono">${x.url && /^https:\/\//.test(x.url) ? `<a href="${esc(x.url)}" rel="noopener">${esc(x.mpn)}</a>` : esc(x.mpn)}${x.part ? ` <a href="#part/${esc(x.part)}" class="muted">${esc(x.part)}</a>` : ''}</td>
      <td>${esc(x.maker)}${x.other_maker ? ' <span class="tag info" title="another maker: a second source">2nd source</span>' : ''}</td>
      <td class="mono hide-s">${esc(x.package)}</td>
      <td class="num">${esc(x.stock)}</td>
      <td class="num">${x.price ? esc(money(x.price, x.currency)) : ''}</td>
      <td class="muted">${arr(x.differs).map(esc).join('<br>')}${arr(x.check).length ? `<br><b>check</b> ${arr(x.check).map(esc).join('; ')}` : ''}</td>
      <td>${chooser(p, x)}</td></tr>`).join('');
  return `<div class="card"><h3>Candidates in its place</h3>
    <p class="muted">${arr(c.why).length ? `At risk: ${arr(c.why).map(esc).join('; ')}. ` : ''}Found ${esc(String(c.found || '').slice(0, 10))} with DigiKey's substitutes and parameter search, in stock, the most interchangeable and other makers first. Each is a proposal: read its datasheet and pinout, then approve it as an alternate.</p>
    ${list.length ? `<div class="wide"><table><thead><tr><th>Kind</th><th>Number</th><th>Maker</th><th class="hide-s">Package</th><th>Stock</th><th>Each</th><th>Differs</th><th></th></tr></thead><tbody>${rows}</tbody></table></div>` : '<p class="muted">Nothing in stock doing its job was found: search by hand, or ask the maker.</p>'}
  </div>`;
}

// The choice of a candidate: a button where the pages are served on this machine (sourcecraft serve),
// else the command, copied with a click.
function chooser(p, x) {
  const chosen = arr(p.alternates).map(altNorm).some((a) => a.mpn.toUpperCase() === String(x.mpn).toUpperCase());
  const cmd = `sourcecraft candidates choose ${p.id} ${x.mpn}${chosen ? ' --remove' : ''}`;
  const attrs = `data-part="${esc(p.id)}" data-mpn="${esc(x.mpn)}" data-on="${chosen ? '0' : '1'}" data-cmd="${esc(cmd)}"`;
  if (data.editable) {
    return `<button class="choose${chosen ? ' chosen' : ''}" ${attrs} title="${chosen ? 'chosen as an alternate: click to take the choice back' : `take it into the catalogue as a ${esc(x.kind)} alternate, what differs written with it`}">${chosen ? 'Chosen ✓' : 'Choose'}</button><span class="said muted"></span>`;
  }
  return `${chosen ? '<span class="tag ok">chosen</span> ' : ''}<button class="choose copy" ${attrs} title="copies the command: ${esc(cmd)} (or serve the pages with sourcecraft serve to choose here)">${chosen ? 'Undo…' : 'Choose…'}</button><span class="said muted"></span>`;
}

document.addEventListener('click', async (e) => {
  const b = e.target.closest('button.choose');
  if (!b) return;
  const said = b.nextElementSibling;
  if (b.classList.contains('copy')) {
    try {
      await navigator.clipboard.writeText(b.dataset.cmd);
      said.textContent = ' command copied';
    } catch {
      said.textContent = ` ${b.dataset.cmd}`;
    }
    return;
  }
  b.disabled = true;
  said.textContent = ' …';
  try {
    const r = await fetch('api/candidates', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-SourceCraft': '1' }, body: JSON.stringify({ part: b.dataset.part, mpn: b.dataset.mpn, on: b.dataset.on === '1' }) });
    const t = await r.text();
    if (!r.ok) { said.textContent = ` ${t}`; b.disabled = false; return; }
    data = await (await fetch('data/catalogue.json', { cache: 'no-store' })).json();
    route();
  } catch (err) {
    said.textContent = ` ${err.message}`;
    b.disabled = false;
  }
});

// Taking an approved alternate away, for a choice made by mistake: a button where the pages are
// served on this machine, else the command, copied with a click.
function unchooser(p, a) {
  const alt = a.part || a.mpn;
  const cmd = `sourcecraft alternate ${p.id} ${alt} --remove`;
  const attrs = `data-part="${esc(p.id)}" data-alt="${esc(alt)}" data-mpn="${esc(a.mpn)}" data-cmd="${esc(cmd)}"`;
  return data.editable
    ? `<button class="unalt" ${attrs} title="no longer an alternate of ${esc(p.mpn)}: the part stays in the catalogue">Remove</button><span class="said muted"></span>`
    : `<button class="unalt copy" ${attrs} title="copies the command: ${esc(cmd)}">Remove…</button><span class="said muted"></span>`;
}

document.addEventListener('click', async (e) => {
  const b = e.target.closest('button.unalt');
  if (!b) return;
  const said = b.nextElementSibling;
  if (b.classList.contains('copy')) {
    try {
      await navigator.clipboard.writeText(b.dataset.cmd);
      said.textContent = ' command copied';
    } catch {
      said.textContent = ` ${b.dataset.cmd}`;
    }
    return;
  }
  if (!confirm(`${b.dataset.mpn} is no longer an alternate of ${b.dataset.part}: what was written with it (its kind, what differs, the note) goes with it.`)) return;
  b.disabled = true;
  said.textContent = ' …';
  try {
    const r = await fetch('api/alternates', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-SourceCraft': '1' }, body: JSON.stringify({ part: b.dataset.part, alt: b.dataset.alt }) });
    const t = await r.text();
    if (!r.ok) { said.textContent = ` ${t}`; b.disabled = false; return; }
    data = await (await fetch('data/catalogue.json', { cache: 'no-store' })).json();
    route();
  } catch (err) {
    said.textContent = ` ${err.message}`;
    b.disabled = false;
  }
});

function alternatesOf(p, qty) {
  const parts = new Map(arr(data.parts).map((x) => [x.id, x]));
  const order = ['equal', 'drop-in', '', 'pin-compatible', 'functional'];
  const alts = arr(p.alternates).map(altNorm).sort((a, b) => order.indexOf(a.kind || '') - order.indexOf(b.kind || ''));
  const back = standsFor(p.id);
  if (!alts.length && !back.length) return '';
  const row = (a) => {
    const o = parts.get(a.part);
    const b = o && best(o, qty);
    return `<tr><td>${kindTag(a.kind)}</td>
      <td class="mono">${o ? `<a href="#part/${esc(o.id)}">${esc(o.mpn || o.id)}</a>` : esc(a.mpn)}</td>
      <td class="num">${o ? esc(stockOf(o)) : '<span class="muted" title="not a part of the catalogue: nobody has been asked">?</span>'}</td>
      <td class="num">${b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : ''}</td>
      <td>${esc(conditions(a))}</td><td class="muted hide-s">${esc(a.note || '')}</td>
      <td>${unchooser(p, a)}</td></tr>`;
  };
  return `${alts.length ? `<h3>Alternates</h3>
  <div class="wide below"><table><thead><tr><th>Kind</th><th>Part</th><th>Stock</th><th>Each for ${esc(qty)}</th><th>On what conditions</th><th class="hide-s">Note</th><th></th></tr></thead>
  <tbody>${alts.map(row).join('')}</tbody></table></div>` : ''}
  ${back.length ? `<p class="muted">May take the place of ${back.map(({ p: o, a }) => `<a href="#part/${esc(o.id)}" class="mono">${esc(o.mpn || o.id)}</a> ${kindTag(a.kind)}${conditions(a) ? ` <span title="${esc(conditions(a))}">(${esc(conditions(a))})</span>` : ''}`).join(', ')}</p>` : ''}`;
}

// ---------------------------------------------------------------- views

function qtyNow() {
  return Math.max(1, Number($('#qty').value) || 1);
}

function needsByPart() {
  const m = new Map();
  for (const n of openNeeds()) if (n.part) m.set(n.part, [...(m.get(n.part) || []), n]);
  return m;
}

function partColumns(qty) {
  return [
    { key: 'id', label: 'Part', get: (p) => p.id, html: (p) => `<a href="#part/${esc(p.id)}" class="mono">${esc(p.id)}</a>${p.preferred ? (arr(p.gaps).length ? ` <span class="muted" title="preferred, but: ${esc(arr(p.gaps).join('; '))}">☆</span>` : ' <span class="star" title="preferred">★</span>') : ''}` },
    { key: 'mpn', label: 'Number', get: (p) => p.mpn, html: (p) => `<span class="mono">${esc(p.mpn)}</span>` },
    { key: 'maker', label: 'Maker', get: (p) => p.maker, cls: 'hide-s' },
    { key: 'description', label: 'Description', get: (p) => p.description, html: (p) => `<div class="clip" title="${esc(p.description)}">${esc(p.description)}</div>`, cls: 'hide-s' },
    { key: 'package', label: 'Package', get: (p) => p.facts?.package?.name || p.package, html: (p) => (p.facts ? `${esc(p.facts.package?.name)} <span class="tag ok" title="checked against the datasheet">✓</span>` : esc(p.package)) },
    { key: 'best', label: `Best for ${qty}`, get: (p) => { const b = best(p, qty); return b ? inHome(b.p, b.s.currency) : Infinity; }, html: (p) => { const b = best(p, qty); return b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : '<span class="muted">none in stock</span>'; }, csv: (p) => { const b = best(p, qty); return b ? `${b.p} ${b.s.currency} ${b.s.seller} ${b.s.code}` : ''; }, cls: 'num' },
    { key: 'on_shelf', label: 'Shelf', get: (p) => p.on_shelf || 0, cls: 'num' },
    { key: 'life', label: 'Life', width: 14, get: (p) => ({ ended: 0, high: 1, medium: 2, low: 3 })[p.life?.risk] ?? 4, html: (p) => lifeTag(p), csv: (p) => p.life?.risk || '' },
    { key: 'trend', label: 'Stock', get: (p) => goneOf(p)?.days ?? Infinity, html: (p) => `${spark(p)}${goneWords(p) ? `<div class="small">${goneWords(p)}</div>` : ''}`, csv: (p) => { const g = goneOf(p); return g ? `out ${g.on}` : ''; }, cls: 'hide-s' },
    { key: 'problems', label: 'Notes', get: (p) => problems(p, qty).length, html: (p) => problems(p, qty).map(tag).join(''), csv: (p) => problems(p, qty).map((x) => x[1]).join('; ') },
  ];
}

function viewParts() {
  const qty = qtyNow();
  return { name: 'parts', columns: partColumns(qty), rows: arr(data.parts), rowHeight: 48 };
}

function viewWatch() {
  const parts = new Map(arr(data.parts).map((p) => [p.id, p]));
  const rank = { bad: 0, warn: 1, info: 2 };
  return {
    name: 'watch',
    rows: arr(data.watch),
    head: runningOut(),
    intro: 'Parts at risk, the worst first: those of products in pilot or production, then products in development or proof of concept, then what projects need and the preferred parts. End of life (as the sellers say it, or likely soon by a notice, a suggested replacement or the age of the part), RoHS by an exemption that ends, REACH, PFAS, too little stock anywhere for a year of building, a single source, short on the shelf. A part no seller has is measured against its alternates: one that fits the board may be fitted on its conditions; when only a functional one is left, the board needs a new revision.',
    columns: [
      { key: 'level', label: 'Level', get: (w) => rank[w.level] ?? 3, html: (w) => tag([w.level, w.level]), csv: (w) => w.level },
      { key: 'part', label: 'Part', get: (w) => w.part, html: (w) => (w.part ? `<a href="#part/${esc(w.part)}" class="mono">${esc(w.part)}</a>` : '') },
      { key: 'mpn', label: 'Number', get: (w) => parts.get(w.part)?.mpn || '', html: (w) => `<span class="mono">${esc(parts.get(w.part)?.mpn || '')}</span>` },
      { key: 'what', label: 'What', get: (w) => w.what, html: (w) => `${w.flag === 'revision' ? '<span class="tag bad" title="the part is gone and what could take its place does not fit the board">new revision needed</span> ' : ''}${w.flag === 'rohs-exemption' ? '<span class="tag warn" title="the part is RoHS compliant only by an exemption, which ends">RoHS exemption</span> ' : ''}${w.flag === 'library' ? '<span class="tag info" title="its footprint, model or symbol changed after the board took it">library changed</span> ' : ''}${w.flag === 'board' ? '<span class="tag warn" title="the board\'s own drawing and the product\'s bill name different parts">board ≠ bill</span> ' : ''}${w.flag === 'candidates' ? '<span class="tag info" title="at risk before any seller is out: candidates to take its place, found with DigiKey">candidates</span> ' : ''}${w.flag === 'maker' ? '<span class="tag warn" title="the code is another maker\'s part of the same number">other maker</span> ' : ''}${w.flag === 'find-alternate' ? '<span class="tag bad" title="the part is going out of production and nothing that fits is recorded in its place: find an alternate now">find alternate</span> ' : ''}${esc(w.what)}` },
      { key: 'trend', label: 'Stock', get: (w) => goneOf(parts.get(w.part) || {})?.days ?? Infinity, html: (w) => { const p = parts.get(w.part); return p ? `${spark(p)}${goneWords(p) ? `<div class="small">${goneWords(p)}</div>` : ''}` : ''; }, csv: (w) => { const g = goneOf(parts.get(w.part) || {}); return g ? `out ${g.on}` : ''; } },
      { key: 'used_by', label: 'Used by', get: (w) => arr(w.used_by).join(', '), html: (w) => arr(w.used_by).map((u) => { const m = /^(.*) \((\w+)\)$/.exec(u); return m ? `<a href="#product/${esc(m[1])}">${esc(m[1])}</a> <span class="tag ${m[2] === 'prod' ? 'ok' : 'info'}">${esc(m[2])}</span>` : esc(u); }).join(' ') },
    ],
  };
}

function viewProducts() {
  const order = { prod: 0, pilot: 1, dev: 2, poc: 3, obsolete: 4 };
  const count = (p, lvl) => arr(data.watch).filter((w) => w.level === lvl && arr(w.used_by).some((u) => u.startsWith(`${p.id} (`))).length;
  return {
    name: 'products',
    rows: arr(data.products),
    intro: 'The boards made, each in its state: poc (proof of concept), dev, pilot, prod, obsolete. What a product in pilot or production uses must not be lost; the watch measures it against a year of building.',
    columns: [
      { key: 'id', label: 'Product', get: (p) => p.id, html: (p) => `<a href="#product/${esc(p.id)}">${esc(p.id)}</a>` },
      { key: 'name', label: 'Name', get: (p) => p.name },
      { key: 'state', label: 'State', get: (p) => order[p.state] ?? 9, html: (p) => `<span class="tag ${p.state === 'prod' ? 'ok' : p.state === 'obsolete' ? 'warn' : 'info'}">${esc(p.state)}</span>${p.hold ? ' <span class="tag warn" title="set aside for now: sellers with a daily quota are not asked about its parts">on hold</span>' : ''}`, csv: (p) => `${p.state}${p.hold ? ' (on hold)' : ''}` },
      { key: 'rev', label: 'Rev', get: (p) => p.rev || '' },
      { key: 'build', label: 'Boards a year', get: (p) => p.build || 0, cls: 'num' },
      { key: 'lines', label: 'Lines', get: (p) => arr(p.bom).length, cls: 'num' },
      { key: 'runs', label: 'Runs', get: (p) => arr(p.runs).reduce((a, r) => a + (r.boards || 0), 0), cls: 'num', html: (p) => (arr(p.runs).length ? `${arr(p.runs).reduce((a, r) => a + (r.boards || 0), 0)} <span class="muted">in ${arr(p.runs).length}</span>` : ''), csv: (p) => arr(p.runs).reduce((a, r) => a + (r.boards || 0), 0) },
      { key: 'cost', label: 'Parts each', get: (p) => cost(p).v, html: (p) => esc(cost(p).text), csv: (p) => cost(p).text, cls: 'num' },
      { key: 'risk', label: 'Watch', get: (p) => count(p, 'bad') * 1000 + count(p, 'warn'), html: (p) => { const b = count(p, 'bad'), w = count(p, 'warn'); return (b ? tag(['bad', `${b} bad`]) : '') + (w ? tag(['warn', `${w} warning${w > 1 ? 's' : ''}`]) : '') || tag(['ok', 'ok']); }, csv: (p) => `${count(p, 'bad')} bad, ${count(p, 'warn')} warnings` },
    ],
  };
}

// What the parts of one board cost at a year's quantity, in the home currency when rates are known.
function cost(p) {
  const parts = new Map(arr(data.parts).map((x) => [x.id, x]));
  let v = 0, missing = 0;
  for (const l of arr(p.bom)) {
    const part = parts.get(l.part);
    const n = Math.max(1, (l.qty || 0) * Math.max(1, p.build || 1));
    const b = part && best(part, n);
    if (b) v += inHome(b.p, b.s.currency) * (l.qty || 0);
    else missing++;
  }
  const cur = data.currency || '';
  return { v, text: `${v.toFixed(2)} ${cur}${missing ? ` + ${missing} lines without an offer` : ''}`.trim() };
}

// Under a line of a product: what may take the part's place, with its conditions, so that it is
// never fitted silently. A functional one cannot go on a board that exists.
function altLines(part, parts, product) {
  const order = ['equal', 'drop-in', '', 'pin-compatible', 'functional'];
  return arr(part.alternates).map(altNorm).sort((a, b) => order.indexOf(a.kind || '') - order.indexOf(b.kind || '')).map((a) => {
    const o = parts.get(a.part);
    const c = conditions(a);
    const no = a.kind === 'functional' && product.state !== 'poc';
    return `<div class="alt${no ? ' no' : ''}" title="${esc(c)}">${kindTag(a.kind)} ${o ? `<a href="#part/${esc(o.id)}" class="mono">${esc(o.mpn || o.id)}</a> <span class="muted">${esc(stockOf(o))} in stock</span>` : `<span class="mono">${esc(a.mpn)}</span>`}${c ? ` <span class="muted">${esc(c)}</span>` : ''}</div>`;
  }).join('');
}

// What the product's parts have cost a board over time: a point from the engine whenever a price at
// the year's quantity moved or the bill changed. A guide, not an account.
function costChart(p) {
  const WHY = { first: 'first noted', bill: 'the bill changed', prices: 'prices moved', offers: 'offers came or went' };
  const cur = arr(p.costs).map((c) => c.currency).filter(Boolean).pop() || data.currency || '';
  const pts = arr(p.costs).map((c) => ({ t: Date.parse(c.at), v: c.v, c, say: `${money(c.v, cur)}: ${WHY[c.why] || c.why}` })).filter((x) => !Number.isNaN(x.t));
  if (!pts.length) return '';
  const last = pts[pts.length - 1];
  // The line runs on to today at the last cost, so that a quiet month shows as flat.
  if (Date.now() - last.t > DAY) pts.push({ t: Date.now(), v: last.v, c: last.c, say: `${money(last.v, cur)}: today` });
  if (pts.length < 2) return '';
  const first = pts[0].v, now = last.v;
  const ch = first ? ((now - first) / first) * 100 : 0;
  const bills = arr(p.costs).filter((c) => c.why === 'bill').map((c) => String(c.at).slice(0, 10));
  const missing = last.c.missing ? `; ${last.c.missing} of ${last.c.lines} lines without an offer are not counted` : '';
  return `<div class="card"><h3>Parts a board${cur ? `, ${esc(cur)}` : ''}</h3>
    <div class="narrow">${lineChart({ points: pts, color: 'var(--accent)', zero: false, unit: `${p.name || p.id} parts a board` })}</div>
    <p class="muted">${esc(money(first, cur))} on ${esc(dayText(pts[0].t))}, ${esc(money(now, cur))} now (${ch >= 0 ? '+' : ''}${esc(ch.toFixed(1))} %)${bills.length ? `; the bill changed on ${esc(bills.join(', '))}` : ''}${esc(missing)}. Each line at the cheapest seller in stock for ${esc(Math.max(1, p.build || 1))} board${(p.build || 1) > 1 ? 's' : ''}: a guide, not a quote.</p></div>`;
}

// What the board's own KiCad project said when its library was taken (cad take --project).
function boardOf(p) {
  const b = p.board;
  if (!b) return '';
  const name = String(b.project || '').replace(/\/+$/, '').split('/').pop();
  const d = arr(b.differs);
  return `<p class="muted">Board drawing ${esc(name)} read ${esc(b.read)}: ${d.length ? `<span class="tag warn">${d.length} differ${d.length === 1 ? 's' : ''} from the bill</span>` : '<span class="tag ok">matches the bill</span>'}</p>
    ${d.length ? `<ul class="muted">${d.map((x) => `<li><a href="#part/${esc(x.part)}" class="mono">${esc(x.part)}</a> ${esc(x.what)}</li>`).join('')}</ul>` : ''}`;
}

function viewProduct(id) {
  const p = arr(data.products).find((x) => x.id === id);
  if (!p) return `<div class="empty">No product ${esc(id)}.</div>`;
  const parts = new Map(arr(data.parts).map((x) => [x.id, x]));
  const n = Math.max(1, p.build || 1);
  const rows = arr(p.bom).map((l) => {
    const part = parts.get(l.part);
    const b = part && best(part, Math.max(1, (l.qty || 0) * n));
    return `<tr><td class="num">${esc(l.qty)}</td>
      <td>${part ? `<a href="#part/${esc(part.id)}" class="mono">${esc(part.mpn || part.id)}</a>${l.part_rev ? ` <span class="tag ${part.rev > l.part_rev ? 'warn' : 'info'}" title="${part.rev > l.part_rev ? `the board took rev ${esc(l.part_rev)}; the part is at rev ${esc(part.rev)}: check it on the next revision` : 'the revision of the part the board took'}">rev ${esc(l.part_rev)}${part.rev > l.part_rev ? ` → ${esc(part.rev)}` : ''}</span>` : ''}${altLines(part, parts, p)}` : '<span class="tag warn">no number</span>'}</td>
      <td>${esc(l.value)}</td><td class="mono hide-s">${esc(l.footprint)}</td>
      <td class="num">${b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : ''}</td>
      <td>${part ? problems(part, 1).map(tag).join('') : ''}${arr(p.board?.differs).filter((d) => d.part === l.part).map((d) => `<span class="tag warn" title="${esc(d.what)}">≠ board</span>`).join('')}</td>
      <td class="muted hide-s"><div class="clip">${esc(l.refs)}</div></td></tr>`;
  }).join('');
  return `<div class="card"><h2>${esc(p.name || p.id)}</h2>
    <div><span class="tag ${p.state === 'prod' ? 'ok' : 'info'}">${esc(p.state)}</span>${p.hold ? ' <span class="tag warn" title="set aside for now: sellers with a daily quota are not asked about its parts">on hold</span>' : ''} <span class="muted">${esc(p.id)}${p.rev ? ` · rev ${esc(p.rev)}` : ''} · ${esc(p.build || 0)} boards a year${p.order ? ` · next order ${esc(p.order.boards)} boards on ${esc(p.order.on)}` : ''} · parts ${esc(cost(p).text)} a board</span></div>
    <p class="muted">${complianceOf(p)}</p>
    ${boardOf(p)}
    ${arr(p.states).length ? `<p class="muted">${arr(p.states).map((s) => `${esc(s.hold === true ? 'on hold' : s.hold === false ? 'taken up again' : s.state)} ${esc(String(s.at || '').slice(0, 10))}`).join(' → ')}</p>` : ''}
  </div>
  ${costChart(p)}
  <div class="wide"><table><thead><tr><th>Qty</th><th>Part</th><th>Value</th><th class="hide-s">Footprint</th><th>Each for ${esc(n)} boards</th><th>Watch</th><th class="hide-s">References</th></tr></thead>
  <tbody>${rows || '<tr><td colspan="7" class="muted">No bill of materials yet.</td></tr>'}</tbody></table></div>
  ${runsOf(p)}${quotesOf(p)}`;
}

function viewStock() {
  const parts = new Map(arr(data.parts).map((p) => [p.id, p]));
  return {
    name: 'stock',
    rows: arr(data.lots).filter((l) => (l.left || 0) > 0),
    columns: [
      { key: 'id', label: 'Lot', get: (l) => l.id, html: (l) => `<span class="mono">${esc(l.id)}</span>` },
      { key: 'part', label: 'Part', get: (l) => l.part, html: (l) => `<a href="#part/${esc(l.part)}" class="mono">${esc(l.part)}</a>` },
      { key: 'mpn', label: 'Number', get: (l) => parts.get(l.part)?.mpn, html: (l) => `<span class="mono">${esc(parts.get(l.part)?.mpn)}</span>` },
      { key: 'left', label: 'Left', get: (l) => l.left || 0, cls: 'num' },
      { key: 'qty', label: 'Came', get: (l) => l.qty || 0, cls: 'num hide-s' },
      { key: 'place', label: 'Place', get: (l) => l.place || '', html: (l) => (l.place ? `<span class="mono">${esc(l.place)}</span>` : '<span class="muted">?</span>') },
      { key: 'price', label: 'Paid', get: (l) => l.price ?? Infinity, html: (l) => esc(money(l.price, l.currency)), csv: (l) => (l.price == null ? '' : `${l.price} ${l.currency || ''}`), cls: 'num hide-s' },
      { key: 'date', label: 'Date', get: (l) => l.date || '', cls: 'hide-s' },
      { key: 'description', label: 'Description', get: (l) => parts.get(l.part)?.description, html: (l) => `<div class="clip">${esc(parts.get(l.part)?.description)}</div>`, cls: 'hide-s' },
    ],
  };
}

function viewNeeds() {
  const parts = new Map(arr(data.parts).map((p) => [p.id, p]));
  const orders = new Map(arr(data.orders).map((o) => [o.id, o]));
  return {
    name: 'needs',
    rows: openNeeds(),
    columns: [
      { key: 'id', label: 'Need', get: (n) => n.id, html: (n) => `<span class="mono">${esc(n.id)}</span>` },
      { key: 'project', label: 'Project', get: (n) => n.project },
      { key: 'qty', label: 'Qty', get: (n) => n.qty || 0, cls: 'num' },
      { key: 'part', label: 'Part', get: (n) => parts.get(n.part)?.mpn || n.description, html: (n) => (n.part ? `<a href="#part/${esc(n.part)}" class="mono">${esc(parts.get(n.part)?.mpn || n.part)}</a>` : esc(n.description)) },
      { key: 'shelf', label: 'Shelf', get: (n) => parts.get(n.part)?.on_shelf || 0, cls: 'num' },
      { key: 'best', label: 'Best offer', get: (n) => { const p = parts.get(n.part); const b = p && best(p, n.qty || 1); return b ? inHome(b.p, b.s.currency) : Infinity; }, html: (n) => { const p = parts.get(n.part); const b = p && best(p, n.qty || 1); return b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : ''; }, cls: 'num' },
      { key: 'order', label: 'Order', get: (n) => n.order || '', html: (n) => { const o = orders.get(n.order); return o ? `<span class="tag ${/received|saatu/i.test(o.state) ? 'ok' : 'info'}">${esc(o.state)}</span> <span class="mono muted">${esc(o.number || '')}</span>` : ''; } },
      { key: 'note', label: 'Note', get: (n) => n.note, html: (n) => `<div class="clip" title="${esc(n.note)}">${esc(n.note)}</div>`, cls: 'hide-s' },
    ],
  };
}

function viewFacts() {
  return {
    name: 'facts',
    rows: arr(data.facts),
    intro: 'Public facts about parts, the same for everyone: the package as the datasheet gives it, the marking printed on the part, the footprints that fit. Each read from the maker\'s datasheet and written in our own words.',
    columns: [
      { key: 'mpn', label: 'Number', get: (f) => f.mpn, html: (f) => `<a href="#fact/${encodeURIComponent(f.mpn)}" class="mono">${esc(f.mpn)}</a>` },
      { key: 'maker', label: 'Maker', get: (f) => f.maker },
      { key: 'package', label: 'Package', get: (f) => f.package?.name },
      { key: 'marking', label: 'Marking', get: (f) => f.marking || '', html: (f) => `<span class="mono">${esc(f.marking || '')}</span>` },
      { key: 'description', label: 'Description', get: (f) => f.description, html: (f) => `<div class="clip" title="${esc(f.description)}">${esc(f.description)}</div>`, cls: 'hide-s' },
    ],
  };
}

// The marking drawn as it would be read off the part: fixed text white, what changes grey.
function chip(marking) {
  if (!marking) return '';
  const lines = marking.split('|').map((l) => l.trim()).filter(Boolean);
  const line = (l) => esc(l).replace(/\{([^}]*)\}/g, '<span class="var">$1</span>');
  return `<div class="chip" title="Marking: ${esc(marking)}">${lines.map((l) => `<div>${line(l)}</div>`).join('')}</div>`;
}

function factCard(f) {
  if (!f) return '';
  const p = f.package || {};
  const pkg = [p.name, p.pins && `${p.pins} pins`, p.pitch && `pitch ${p.pitch} mm`, Array.isArray(p.body) && `body ${p.body[0]} × ${p.body[1]} mm`, p.exposed_pad && 'exposed pad'].filter(Boolean).join(', ');
  return `<h3>Facts</h3>
  <dl>
    <dt>Package</dt><dd>${esc(pkg)}</dd>
    ${f.marking ? `<dt>Marking</dt><dd>${chip(f.marking)} <span class="mono muted">${esc(f.marking)}</span></dd>` : '<dt>Marking</dt><dd class="muted">none given in the datasheet</dd>'}
    ${arr(f.footprints).length ? `<dt>Footprints</dt><dd class="mono">${arr(f.footprints).map(esc).join('<br>')}</dd>` : ''}
    ${f.lifecycle ? `<dt>Lifecycle</dt><dd>${esc(f.lifecycle)}</dd>` : ''}
    ${arr(f.read).map((r) => `<dt>Read</dt><dd>${esc(r.on)}: ${esc(arr(r.facts).join(', '))} from <a href="${esc(r.doc)}" rel="noopener">the datasheet</a>${r.where ? ` (${esc(r.where)})` : ''}</dd>`).join('')}
  </dl>`;
}

// Editing in the database with FormCraft (forms/README.md): where the site serves the forms under edit/, a part's page
// links to its record there. Found once at start: edit/api/user answers JSON only from a FormCraft server.
let canEdit = false;
async function findEdit() {
  try {
    const r = await fetch('edit/api/user', { cache: 'no-store', redirect: 'manual' });
    canEdit = r.ok && /json/.test(r.headers.get('content-type') || '');
  } catch { canEdit = false; }
}
function editLink(form, key) {
  if (!canEdit) return '';
  const href = `edit/?form=${encodeURIComponent(form)}&key=${encodeURIComponent(JSON.stringify(key))}`;
  return ` · <a href="${esc(href)}" title="edit this record in the database (FormCraft)">Edit</a>`;
}

function viewPart(id) {
  const p = arr(data.parts).find((x) => x.id === id);
  if (!p) return `<div class="empty">No part ${esc(id)}.</div>`;
  const qty = qtyNow();
  const needs = needsByPart().get(p.id) || [];
  const lots = arr(data.lots).filter((l) => l.part === p.id && (l.left || 0) > 0);
  const src = arr(p.sources).map((s) => `<tr>
      <td><a href="#sellers" onclick="showSeller('${esc(s.seller)}')">${esc(sellerName(s.seller))}</a>${sellerSays(s, p)}</td>
      <td class="mono">${offerLink(s)}</td>
      <td>${s.other_maker ? `<span class="tag warn" title="another maker's part of the same number">${esc(s.maker)}</span>` : esc(s.maker || '')}</td>
      <td class="num">${esc(s.stock ?? '')}</td><td class="num">${esc(s.moq ?? '')}</td>
      <td class="num">${s.lead_days ? esc(s.lead_days) : ''}</td>
      <td class="num">${esc(money(unitPrice(s, qty), s.currency))}</td>
      <td class="hide-s" title="${esc(`${s.seller}'s own: ${arr(s.breaks).map((b) => `${b[0]}: ${b[1]}`).join(' · ')} ${s.currency || ''}`)}">${arr(s.breaks).map((b) => `${esc(b[0])}: ${esc(money(b[1], s.currency).replace(/ \S+$/, ''))}`).join(' · ')}${arr(s.breaks).length ? ` <span class="muted">${esc(toHome(1, s.currency).cur)}</span>` : ''}</td>
      <td class="muted hide-s">${esc(String(s.seen || '').slice(0, 10))}</td></tr>`).join('');
  return `<div class="card"><div class="topgrid"><div>
    <h2><span class="mono">${esc(p.mpn)}</span>${p.rev ? ` <span class="tag info" title="the part's revision: raised when its footprint, 3D model or symbol changes">rev ${esc(p.rev)}</span>` : ''} ${p.preferred ? (arr(p.gaps).length ? `<span class="muted" title="preferred, but: ${esc(arr(p.gaps).join('; '))}">☆</span>` : '<span class="star" title="preferred">★</span>') : ''}</h2>
    <div class="muted">${[p.id, p.maker].filter(Boolean).map(esc).join(' · ')}${editLink('part', { org: data.org, id: p.id })}</div>
    <p>${esc(p.description)}</p>
    <div>${problems(p, qty).map(tag).join('')}</div>
    <dl>
      ${p.package ? `<dt>Package (seller)</dt><dd>${esc(p.package)}</dd>` : ''}
      ${p.lifecycle ? `<dt>Lifecycle</dt><dd>${esc(p.lifecycle)}</dd>` : ''}
      ${p.datasheet && /^https?:\/\//.test(p.datasheet) ? `<dt>Datasheet</dt><dd><a href="${esc(p.datasheet)}" rel="noopener">${esc(p.datasheet)}</a></dd>` : ''}
      ${p.preferred && arr(p.gaps).length ? `<dt>Not yet preferred</dt><dd>${arr(p.gaps).map(esc).join('; ')}</dd>` : ''}
      <dt>Shelf</dt><dd>${esc(p.on_shelf || 0)}${lots.length ? ` in ${lots.map((l) => `${esc(l.id)} <span class="mono">${esc(l.place || '?')}</span> (${esc(l.left)})`).join(', ')}` : ''}</dd>
      ${usedBy(p.id).length ? `<dt>Products</dt><dd>${usedBy(p.id).map(({ p: pr, l }) => `<a href="#product/${esc(pr.id)}">${esc(pr.id)}</a> <span class="tag info">${esc(pr.state)}</span>${l.part_rev ? ` <span class="tag ${p.rev > l.part_rev ? 'warn' : 'info'}">uses rev ${esc(l.part_rev)}</span>` : ''} ${esc(l.qty)} × <span class="muted">${esc(l.refs)}</span>`).join('<br>')}</dd>` : ''}
      ${needs.length ? `<dt>Needed by</dt><dd>${needs.map((n) => `${esc(n.project)} ${esc(n.qty)}`).join(', ')}</dd>` : ''}
    </dl>
    ${p.facts ? factCard(p.facts) : '<p class="muted">Not checked against its datasheet yet: no public facts for this number.</p>'}
  </div>${cadPanel(p)}</div></div>
  ${lifeCard(p)}
  ${libraryCard(p)}
  ${publicCard(p)}
  ${alternatesOf(p, qty)}
  ${candidatesOf(p)}
  <div class="wide"><table><thead><tr><th>Seller</th><th>Code</th><th title="whose part the seller sells under the code">Maker</th><th>Stock</th><th>Min</th><th title="days the maker takes to deliver when the seller has none">Lead, days</th><th>Each for ${qty}</th><th class="hide-s">Price breaks</th><th class="hide-s">Seen</th></tr></thead>
  <tbody>${src || '<tr><td colspan="9" class="muted">No seller known.</td></tr>'}</tbody></table></div>
  ${overTime(p, qty)}`;
}

// The part in the public parts library: its free drawings, and what its maker says of it, with the page it was read on.
function publicCard(p) {
  const l = p.library;
  if (!l) return p.waits ? `<div class="card"><h3>Free drawings</h3><p><span class="tag warn">not in the parts library</span> This catalogue takes parts into use only from there: the part waits until it is drawn.</p></div>` : '';
  const a = l.attributes || {}, s = l.source || {}, v = (k) => a[k]?.value;
  const said = [['rohs', 'RoHS'], ['reach', 'REACH'], ['msl', 'MSL'], ['lead_finish', 'Lead finish'], ['qualification', 'Qualification'], ['marking', 'Marking'], ['packing', 'Packing']].filter(([k]) => v(k) !== undefined);
  const web = (u) => /^https?:\/\//.test(u || '');
  return `<div class="card"><h3>Free drawings</h3>
    <p>${web(l.page) ? `<a href="${esc(l.page)}" rel="noopener">${esc(l.id)}</a>` : esc(l.id)}: symbol, footprint <span class="mono">${esc(l.footprint)}</span> and 3D model of SourceCraft's own (CC0)${l.proven ? ' <span class="tag ok" title="a board was made with this footprint, and it works">proven</span>' : ''}${l.status ? ` <span class="tag ${{ active: 'ok', obsolete: 'bad', 'last time buy': 'bad', nrnd: 'warn' }[l.status] || 'info'}" title="the maker's own word">${esc(l.status)}</span>` : ''}</p>
    <dl>${said.map(([k, n]) => `<dt>${n}</dt><dd>${esc(v(k))}</dd>`).join('')}
      ${web(s.url) ? `<dt>Read from</dt><dd><a href="${esc(s.url)}" rel="noopener">${esc(l.maker)}, ${esc(s.revision)}</a>${s.fetched ? `, ${esc(s.checked || s.fetched)}` : ''}</dd>` : ''}
      <dt>Into a project</dt><dd class="mono">sourcecraft parts add PROJECT ${esc(l.id)}</dd></dl></div>`;
}

// The life ahead and the compliance of a part, with the reasons and the notices of change.
const LIFE_TAG = { ended: 'bad', high: 'bad', medium: 'warn', low: 'ok' };
function lifeTag(p) {
  const l = p.life;
  if (!l) return '';
  return `<span class="tag ${LIFE_TAG[l.risk] || 'info'}" title="${esc(arr(l.why).join('; ') || 'nothing says it is going')}">life: ${esc(l.risk)}${l.years ? `, ${esc(l.years[0])}–${esc(l.years[1])} y` : ''}</span>`;
}
function lifeCard(p) {
  const l = p.life || {};
  const c = p.compliance || {};
  const d = p.declared || {};
  const names = { rohs: 'RoHS', reach: 'REACH', msl: 'Moisture (MSL)', eccn: 'Export (ECCN)', hts: 'Customs (HTS)', origin: 'Made in' };
  const comp = Object.keys(names).filter((k) => c[k]).map((k) => `<dt>${esc(names[k])}</dt><dd>${esc(c[k])}</dd>`).join('');
  const findings = arr(p.compliance_findings).map((f) => `<div>${tag([f.level, f.level])} ${esc(f.what)}</div>`).join('');
  const notices = [...arr(p.notices)].reverse().map((n) => `<tr><td>${esc(String(n.at || '').slice(0, 10))}</td><td>${esc(sellerName(n.seller))}</td><td>${esc(n.kind)}</td><td>${esc(n.what)}${n.link && /^https:\/\//.test(n.link) ? ` <a href="${esc(n.link)}" rel="noopener">notice</a>` : ''}</td></tr>`).join('');
  const pcns = arr(p.pcns).map((n) => `<tr><td>${esc(n.date || '')}</td><td>${esc(n.listed || '')}</td><td>${esc(n.type)}</td><td>${esc(n.what)}${n.link && /^https:\/\//.test(n.link) ? ` <a href="${esc(n.link)}" rel="noopener">PDF</a>` : ''}</td></tr>`).join('');
  return `<div class="card"><h3>Life and compliance</h3>
    <div>${lifeTag(p)} <span class="muted">kind: ${esc(l.kind || 'part')}</span></div>
    ${arr(l.why).length ? `<ul class="why">${arr(l.why).map((w) => `<li>${esc(w)}</li>`).join('')}</ul>` : '<p class="muted">Nothing the sellers say, nor its age, tells that it is going.</p>'}
    ${findings}
    <dl>${comp}
      ${d.introduced ? `<dt>Came out</dt><dd>${esc(d.introduced)}</dd>` : ''}
      ${arr(d.rohs_exemptions).length ? `<dt>RoHS exemptions</dt><dd>${arr(d.rohs_exemptions).map(esc).join(', ')}</dd>` : ''}
      ${d.pfas ? `<dt>PFAS</dt><dd>${esc(d.pfas)}</dd>` : ''}
      ${d.declaration && /^https:\/\//.test(d.declaration) ? `<dt>Declaration</dt><dd><a href="${esc(d.declaration)}" rel="noopener">${esc(d.declaration)}</a>${d.checked ? ` <span class="muted">read ${esc(d.checked)}</span>` : ''}</dd>` : ''}
    </dl>
    ${!comp && !d.checked ? '<p class="muted">Nothing said of its compliance yet: a refresh reads what the sellers say; the maker\'s declaration is kept with sourcecraft declare.</p>' : ''}
    ${notices ? `<details open><summary>Notices of change (${arr(p.notices).length})</summary><div class="wide"><table><thead><tr><th>Seen</th><th>From</th><th>Kind</th><th>What</th></tr></thead><tbody>${notices}</tbody></table></div></details>` : ''}
    ${pcns ? `<details><summary>The maker's notices of change, as DigiKey lists them (${arr(p.pcns).length})</summary><div class="wide"><table><thead><tr><th>Given</th><th>Listed by DigiKey</th><th>Type</th><th>What</th></tr></thead><tbody>${pcns}</tbody></table></div></details>` : ''}
  </div>`;
}

// What the products' parts say of compliance, counted.
function complianceOf(p) {
  const parts = new Map(arr(data.parts).map((x) => [x.id, x]));
  const used = arr(p.bom).map((l) => parts.get(l.part)).filter(Boolean);
  const rohs = { yes: 0, exemption: 0, no: 0, unknown: 0 };
  let pfasKnown = 0, risky = 0;
  for (const x of used) {
    const r = String(x.compliance?.rohs || '').toLowerCase();
    if (!r) rohs.unknown++;
    else if (r.includes('non') || r.startsWith('not')) rohs.no++;
    else if (r.includes('exemption') || arr(x.declared?.rohs_exemptions).length) rohs.exemption++;
    else rohs.yes++;
    if (x.declared?.pfas) pfasKnown++;
    if (['high', 'ended'].includes(x.life?.risk)) risky++;
  }
  return `RoHS: ${rohs.yes} compliant${rohs.exemption ? `, <span class="tag warn">${rohs.exemption} by exemption</span>` : ''}${rohs.no ? `, <span class="tag bad">${rohs.no} not</span>` : ''}${rohs.unknown ? `, ${rohs.unknown} not said` : ''} · PFAS declared for ${pfasKnown} of ${used.length} · ${risky ? `<span class="tag bad">${risky} near their end of life</span>` : 'none near its end of life'}`;
}

function viewFact(mpn) {
  const f = arr(data.facts).find((x) => x.mpn === mpn);
  if (!f) return `<div class="empty">No facts for ${esc(mpn)}.</div>`;
  return `<div class="card"><h2 class="mono">${esc(f.mpn)}</h2><div class="muted">${esc(f.maker)}</div><p>${esc(f.description)}</p>${factCard(f)}</div>`;
}

// ---------------------------------------------------------------- stock and price over time

// Every answer of a seller is a line of the part's history. Each seller gets its own pair of small
// charts (its stock from zero, its price in its own currency), so that a seller with millions on
// the shelf does not flatten one with hundreds, and no two currencies share an axis. The engine
// reads the slope of the last weeks (`trends`); the dashed line carries it on.
const DAY = 86400000;
const seriesColor = (id) => { const i = arr(data.sellers).findIndex((s) => s.id === id); return i >= 0 && i < 8 ? `var(--series-${i + 1})` : 'var(--muted)'; };
const compact = (v) => (Math.abs(v) >= 1e6 ? `${+(v / 1e6).toFixed(Math.abs(v) >= 1e7 ? 0 : 1)}M` : Math.abs(v) >= 1e4 ? `${Math.round(v / 1e3)}K` : Math.abs(v) >= 100 ? Math.round(v).toLocaleString('en-US') : String(+v.toPrecision(3)));
function niceTop(v) {
  if (!(v > 0)) return 1;
  const p = 10 ** Math.floor(Math.log10(v));
  return [1, 2, 2.5, 5, 10].map((m) => m * p).find((x) => x >= v);
}
const dayText = (t) => new Date(t).toISOString().slice(0, 10);

let charts = []; // the charts on the page, for the pointer: { points: [{ t, v, say }], x, y }

// One line over time. `zero`: the axis starts from nothing (stock); else it fits the values (price).
// `perDay`: the slope to carry on from the last point, dashed.
// need: a level the stock must stay over (the coming order's pieces, less the shelf), drawn as a
// line; until: the order day, drawn as a mark and kept on the axis when it is near.
function lineChart({ points, color, zero, perDay, unit, need, until }) {
  const W = 320, H = 120, L = 46, R = 12, T = 10, B = 22;
  const t0 = points[0].t, tl = points[points.length - 1].t;
  let ahead = perDay ? Math.min(30 * DAY, Math.max(3 * DAY, (tl - t0) * 0.5)) : 0;
  if (until && until > tl && until - tl <= 60 * DAY) ahead = Math.max(ahead, until - tl + DAY);
  const tEnd = Math.max(tl + ahead, t0 + DAY);
  const vals = points.map((p) => p.v);
  let lo = zero ? 0 : Math.min(...vals), hi = Math.max(...vals, need || 0);
  if (zero) hi = niceTop(hi);
  else {
    // A price moves little: the axis spans a tenth above and below at least, so that a change of a
    // thousandth does not look like a fall.
    const mid = (lo + hi) / 2, half = Math.max((hi - lo) * 0.6, Math.abs(mid) * 0.1) || 1;
    lo = Math.max(0, mid - half); hi = mid + half;
  }
  const x = (t) => L + ((t - t0) / (tEnd - t0)) * (W - L - R);
  const y = (v) => T + (1 - (v - lo) / (hi - lo || 1)) * (H - T - B);
  const ticks = [lo, (lo + hi) / 2, hi];
  const grid = ticks.map((v) => `<line class="grid" x1="${L}" x2="${W - R}" y1="${y(v).toFixed(1)}" y2="${y(v).toFixed(1)}"/><text class="tick" x="${L - 6}" y="${(y(v) + 3.5).toFixed(1)}" text-anchor="end">${esc(zero ? compact(v) : v >= 100 ? v.toFixed(0) : v >= 1 ? v.toFixed(2) : String(+v.toPrecision(2)))}</text>`).join('');
  const path = points.map((p, i) => `${i ? 'L' : 'M'}${x(p.t).toFixed(1)},${y(p.v).toFixed(1)}`).join('');
  const dots = (points.length <= 14 ? points : points.slice(-1)).map((p) => `<circle class="dot" cx="${x(p.t).toFixed(1)}" cy="${y(p.v).toFixed(1)}" r="4" fill="${color}"/>`).join('');
  let trend = '';
  if (perDay) {
    const last = points[points.length - 1];
    let te = tEnd, ve = last.v + (perDay * (te - last.t)) / DAY;
    if (ve < lo) { te = last.t + ((lo - last.v) / perDay) * DAY; ve = lo; }
    if (ve > hi) { te = last.t + ((hi - last.v) / perDay) * DAY; ve = hi; }
    trend = `<line class="trend" x1="${x(last.t).toFixed(1)}" y1="${y(last.v).toFixed(1)}" x2="${x(te).toFixed(1)}" y2="${y(ve).toFixed(1)}" stroke="${color}"/>`;
  }
  const needLine = need ? `<line class="need" x1="${L}" x2="${W - R}" y1="${y(need).toFixed(1)}" y2="${y(need).toFixed(1)}"/><text class="tick need" x="${L + 3}" y="${(y(need) - 3).toFixed(1)}">need ${esc(compact(need))}</text>` : '';
  const dayMark = until && until <= tEnd && until >= t0 ? `<line class="need" x1="${x(until).toFixed(1)}" x2="${x(until).toFixed(1)}" y1="${T}" y2="${H - B}"/><text class="tick need" x="${(x(until) - 3).toFixed(1)}" y="${(H - B - 4).toFixed(1)}" text-anchor="end">order</text>` : '';
  const n = charts.push({ points, x, y, W, H, T, B }) - 1;
  const dates = `<text class="tick" x="${L}" y="${H - 6}">${esc(dayText(t0))}</text>${tl - t0 >= DAY && x(tl) - L >= (ahead ? 100 : 70) ? `<text class="tick" x="${x(tl).toFixed(1)}" y="${H - 6}" text-anchor="${ahead ? 'middle' : 'end'}">${esc(dayText(tl))}</text>` : ''}`;
  return `<svg class="chart" data-n="${n}" viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(unit)}: ${esc(compact(points[0].v))} on ${esc(dayText(t0))}, ${esc(compact(vals[vals.length - 1]))} on ${esc(dayText(tl))}">
    ${grid}${dates}${needLine}${dayMark}${trend}<path class="line" d="${path}" stroke="${color}"/>${dots}<line class="cross" y1="${T}" y2="${H - B}" hidden/></svg>`;
}

// All the sellers' stock of a part over time: each answer updates its seller, the rest carry on.
function stockSeries(p) {
  const hist = arr(p.history).filter((h) => h.at && h.seller).map((h) => ({ h, t: Date.parse(h.at) })).filter((x) => !Number.isNaN(x.t)).sort((a, b) => a.t - b.t);
  // A seller first asked later is counted from the start with its first answer: else the sum
  // would seem to rise the day it was first asked.
  const now = new Map();
  for (const { h } of hist) if (!now.has(h.seller)) now.set(h.seller, h.stock || 0);
  const out = [];
  for (const { h, t } of hist) {
    now.set(h.seller, h.stock || 0);
    const v = [...now.values()].reduce((a, b) => a + b, 0);
    if (out.length && t - out[out.length - 1].t < DAY / 2) out[out.length - 1] = { t, v, say: `${v.toLocaleString('en-US')} in stock, all sellers` };
    else out.push({ t, v, say: `${v.toLocaleString('en-US')} in stock, all sellers` });
  }
  return out;
}

// How fast the part goes at all sellers together this week, pieces a day.
const burnAll = (p) => arr(p.burns).reduce((a, b) => a + (b.per_day > 0 ? b.per_day : 0), 0);

// When every seller is out, in days, and whether that comes before the coming order.
function goneOf(p) {
  const f = p.forecast;
  if (!f || f.gone_in_days == null) return null;
  const before = p.order_need ? f.gone_in_days < p.order_need.days : false;
  return { days: f.gone_in_days, on: dayText(Date.now() + f.gone_in_days * DAY), last: f.last, before };
}

// A small picture of a part's stock: the line of all sellers, dashed on at this week's rate, and
// the order's need when one is coming. Red when every seller is out within a month or before the order.
function spark(p) {
  const pts = stockSeries(p);
  if (pts.length < 2) return '';
  const W = 96, H = 26, P = 2;
  const t0 = pts[0].t, tl = pts[pts.length - 1].t;
  const g = goneOf(p);
  const per = burnAll(p);
  const ahead = per > 0 ? Math.min(30 * DAY, Math.max(3 * DAY, (tl - t0) * 0.3)) : 0;
  const tEnd = Math.max(tl + ahead, t0 + DAY);
  const need = p.order_need && p.order_need.short > 0 ? p.order_need.short : 0;
  const hi = Math.max(...pts.map((x) => x.v), need, 1);
  const x = (t) => P + ((t - t0) / (tEnd - t0)) * (W - 2 * P);
  const y = (v) => P + (1 - v / hi) * (H - 2 * P);
  const d = pts.map((q, i) => `${i ? 'L' : 'M'}${x(q.t).toFixed(1)},${y(q.v).toFixed(1)}`).join('');
  const alarm = g && (g.days <= limit('out_soon_days', 30) || g.before);
  // The same inks as the life tag: stock running out is bad whatever the life says.
  const ink = { bad: 'var(--bad)', warn: 'var(--warn)', info: 'var(--info)' }[alarm ? 'bad' : LIFE_TAG[p.life && p.life.risk]] || 'var(--accent)';
  let trend = '';
  if (per > 0) {
    const last = pts[pts.length - 1];
    let te = tEnd, ve = last.v - (per * (te - last.t)) / DAY;
    if (ve < 0) { te = last.t + (last.v / per) * DAY; ve = 0; }
    trend = `<line class="trend" x1="${x(last.t).toFixed(1)}" y1="${y(last.v).toFixed(1)}" x2="${x(te).toFixed(1)}" y2="${y(ve).toFixed(1)}" stroke="${ink}"/>`;
  }
  const needLine = need ? `<line class="need" x1="${P}" x2="${W - P}" y1="${y(need).toFixed(1)}" y2="${y(need).toFixed(1)}"/>` : '';
  const say = `${compact(pts[pts.length - 1].v)} in stock now${per > 0 ? `, going ${compact(per)} a day` : ''}${g ? `, every seller out about ${g.on}` : ''}${need ? `; the order needs ${compact(need)}` : ''}`;
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${esc(say)}"><title>${esc(say)}</title>${needLine}<path class="line" d="${d}" stroke="${ink}"/>${trend}</svg>`;
}

// The forecast in words, for a table cell.
function goneWords(p) {
  const g = goneOf(p);
  if (!g || (g.days > 365 && !g.before)) return '';
  const n = Math.max(1, Math.round(g.days));
  return `out in ~${n} d <span class="muted">${esc(g.on)}</span>${g.before ? ' <span class="tag bad" title="every seller is out before the order day">before order</span>' : ''}`;
}

// The parts that run out soonest, each with its stock drawn large: every seller out within running_out_days (60)
// or before the coming order.
function runningOut() {
  const list = arr(data.parts).filter((p) => { const g = goneOf(p); return g && (g.days <= limit('running_out_days', 60) || g.before); }).sort((a, b) => goneOf(a).days - goneOf(b).days).slice(0, 12);
  if (!list.length) return '';
  const cards = list.map((p) => {
    const pts = stockSeries(p);
    if (pts.length < 2) return '';
    const g = goneOf(p);
    const need = p.order_need && p.order_need.short > 0 ? p.order_need.short : 0;
    const until = p.order_need ? Date.parse(`${p.order_need.on}T12:00:00Z`) : 0;
    const color = g.days <= limit('out_soon_days', 30) || g.before ? 'var(--bad)' : 'var(--warn)';
    return `<div class="card"><h3><a href="#part/${esc(p.id)}" class="mono">${esc(p.mpn || p.id)}</a> <span class="muted">${esc(p.id)}</span></h3>
      ${lineChart({ points: pts, color, zero: true, perDay: -burnAll(p), unit: `${p.mpn} stock, all sellers`, need, until })}
      <p class="muted">Going ${esc(compact(burnAll(p)))} a day this week: every seller out in about ${esc(Math.max(1, Math.round(g.days)))} days (${esc(g.on)}, ${esc(sellerName(g.last))} the last)${p.order_need ? `; the order of ${esc(p.order_need.on)} needs ${esc(p.order_need.short)}` : ''}.</p></div>`;
  }).join('');
  return `<h3>Running out</h3><p class="muted">The stock of all sellers together, the dashed line at the rate it went this week, the grey line and mark the coming order.</p><div class="cards fill">${cards}</div>`;
}

// What the engine read from the history, in words.
function trendWords(t) {
  if (!t) return 'A trend needs three answers over two days.';
  const per = t.stock_per_day;
  const stock = Math.abs(per) < 0.005 ? 'Stock steady' : `Stock ${per > 0 ? '+' : '−'}${compact(Math.abs(per))} a day${t.out_in_days != null ? `, gone in about ${Math.round(t.out_in_days)} days at this rate (${dayText(Date.now() + t.out_in_days * DAY)})` : ''}`;
  const month = t.price ? ((t.price_per_day || 0) * 30) / t.price * 100 : 0;
  const price = t.price == null ? '' : Math.abs(month) < 0.1 ? ', price steady' : `, price ${month > 0 ? '+' : '−'}${Math.abs(month).toFixed(1)} % a month`;
  return `${stock}${price}. ${t.points} answers in ${Math.round(t.days)} days.`;
}

function overTime(p, qty) {
  const hist = arr(p.history).filter((h) => h.at && h.seller);
  if (!hist.length) return '';
  const sellers = [...new Set(hist.map((h) => h.seller))];
  const cards = sellers.map((id) => {
    // The code the seller answers with now: another packing is another stock.
    const mine = hist.filter((h) => h.seller === id);
    const code = mine[mine.length - 1].code;
    const lines = mine.filter((h) => h.code === code).map((h) => ({ h, t: Date.parse(h.at) })).filter((l) => !Number.isNaN(l.t));
    const t = arr(p.trends).find((x) => x.seller === id && x.code === code);
    const cur = toHome(1, lines[lines.length - 1].h.currency || '').cur;
    const color = seriesColor(id);
    const stock = lines.map(({ h, t: at }) => ({ t: at, v: h.stock || 0, say: `${(h.stock || 0).toLocaleString('en-US')} in stock` }));
    const price = lines.map(({ h, t: at }) => ({ t: at, v: unitPrice(h, qty), cur: h.currency, say: `${money(unitPrice(h, qty), h.currency)} each for ${qty}` })).filter((x) => x.v != null).map((x) => ({ ...x, v: toHome(x.v, x.cur).v }));
    const priceSlope = t && t.price ? ((t.price_per_day || 0) / t.price) * (price.length ? price[price.length - 1].v : 0) : 0;
    // This week's burn, when the stock is going: it says more of the coming days than a month's slope.
    const burn = arr(p.burns).find((b) => b.seller === id);
    const perDay = burn && burn.per_day > 0 ? -burn.per_day : t ? t.stock_per_day : 0;
    const need = p.order_need && p.order_need.short > 0 ? p.order_need.short : 0;
    const until = p.order_need ? Date.parse(`${p.order_need.on}T12:00:00Z`) : 0;
    const left = stock.length ? stock[stock.length - 1].v : 0;
    const burnWords = burn && burn.per_day > 0 ? `Going ${compact(burn.per_day)} a day this week${left > 0 ? `: gone in about ${Math.max(1, Math.round(left / burn.per_day))} day${Math.round(left / burn.per_day) > 1 ? 's' : ''}` : ''}. ` : '';
    return `<div class="card">
      <h3><span class="key" style="background:${color}"></span>${esc(sellerName(id))} <span class="mono muted">${esc(code)}</span></h3>
      <div class="ctitle">Stock, pieces</div>${lineChart({ points: stock, color, zero: true, perDay, unit: `${sellerName(id)} stock`, need, until })}
      ${price.length ? `<div class="ctitle">Each for ${esc(qty)}, ${esc(cur)}</div>${lineChart({ points: price, color, zero: false, perDay: priceSlope, unit: `${sellerName(id)} price` })}` : ''}
      <p class="muted">${esc(burnWords)}${esc(trendWords(t))}</p></div>`;
  }).join('');
  const rows = [...hist].reverse().map((h) => `<tr><td>${esc(String(h.at).slice(0, 16).replace('T', ' '))}</td><td>${esc(sellerName(h.seller))}</td><td class="mono">${esc(h.code)}</td><td class="num">${esc(h.stock ?? '')}</td><td class="num">${esc(money(unitPrice(h, qty), h.currency))}</td><td class="num">${h.lead_days ? esc(h.lead_days) : ''}</td></tr>`).join('');
  return `<h3>Stock and price over time</h3>
    <p class="muted">Every answer of a seller is kept, one a day shown here, the last 180 days. The dashed line carries on how fast the stock went this week, or else the slope of the last 30 days.${p.order_need ? ` The grey line is what the order of ${esc(p.order_need.on)} needs (${esc(p.order_need.qty)}${p.order_need.short < p.order_need.qty ? `, ${esc(p.order_need.short)} after the shelf` : ''}), the mark its day.` : ''}</p>
    <div class="cards">${cards}</div>
    <details><summary>Every answer shown above, as a table (${hist.length})</summary>
    <div class="wide"><table><thead><tr><th>Asked (UTC)</th><th>Seller</th><th>Code</th><th>Stock</th><th>Each for ${esc(qty)}</th><th>Lead, days</th></tr></thead><tbody>${rows}</tbody></table></div></details>`;
}

// The pointer finds the day: a hairline snaps to the nearest answer and a note says what it was.
function wireCharts() {
  const tip = $('#tip');
  for (const svg of document.querySelectorAll('svg.chart')) {
    const c = charts[Number(svg.dataset.n)];
    const cross = svg.querySelector('.cross');
    if (!c) continue;
    const show = (e) => {
      const box = svg.getBoundingClientRect();
      const px = ((e.clientX - box.left) / box.width) * c.W;
      const near = c.points.reduce((a, b) => (Math.abs(c.x(b.t) - px) < Math.abs(c.x(a.t) - px) ? b : a));
      cross.setAttribute('x1', c.x(near.t)); cross.setAttribute('x2', c.x(near.t)); cross.removeAttribute('hidden');
      tip.textContent = '';
      const strong = document.createElement('strong');
      strong.textContent = near.say;
      tip.append(strong, document.createElement('br'), document.createTextNode(new Date(near.t).toISOString().slice(0, 16).replace('T', ' ') + ' UTC'));
      tip.hidden = false;
      const w = tip.offsetWidth;
      tip.style.left = `${Math.min(window.innerWidth - w - 8, Math.max(8, e.clientX + 12))}px`;
      tip.style.top = `${e.clientY + 14}px`;
    };
    svg.addEventListener('pointermove', show);
    svg.addEventListener('pointerdown', show);
    svg.addEventListener('pointerleave', () => { cross.setAttribute('hidden', ''); tip.hidden = true; });
  }
}

// ---------------------------------------------------------------- sellers

// A seller sells the parts. The engine tells which there are and how each is asked; what each
// offers is with the parts.
const sellerOf = (id) => arr(data.sellers).find((s) => s.id === id);
const sellerName = (id) => sellerOf(id)?.name || id;
const offerLink = (s) => (s.url && /^https:\/\//.test(s.url) ? `<a href="${esc(s.url)}" rel="noopener">${esc(s.code)}</a>` : esc(s.code));
// The seller's own word of the part, when it is not the part's lifecycle.
const sellerSays = (s, p) => (s.lifecycle && s.lifecycle !== p.lifecycle ? ` <span class="tag ${BAD_LIFE.includes(lifeWord(s.lifecycle)) ? 'warn' : 'info'}" title="what this seller says of the part">${esc(s.lifecycle)}</span>` : '');
const SELLER_HOW = { key: 'asked with your own key', open: 'asked from its public search', recorded: 'not read yet: links and codes are recorded' };

// Open the Sellers page with one seller's offers.
function showSeller(id) {
  searchList('sellers', sellerName(id));
}
window.showSeller = showSeller;

function viewSellers() {
  const qty = qtyNow();
  const rows = arr(data.parts).flatMap((p) => arr(p.sources).map((s) => ({ p, s })));
  // Sellers the engine names, and any other a part has an offer from.
  const ids = [...new Set([...arr(data.sellers).map((s) => s.id), ...rows.map((r) => r.s.seller)])];
  const cheapest = new Map();
  for (const p of arr(data.parts)) { const b = best(p, qty); if (b) cheapest.set(b.s.seller, (cheapest.get(b.s.seller) || 0) + 1); }
  const head = ids.map((id) => {
    const s = sellerOf(id) || { id, name: id };
    const mine = rows.filter((r) => r.s.seller === id);
    const parts = new Set(mine.map((r) => r.p.id)).size;
    const inStock = new Set(mine.filter((r) => (r.s.stock || 0) >= qty).map((r) => r.p.id)).size;
    const seen = mine.map((r) => String(r.s.seen || '')).sort().pop() || '';
    const how = SELLER_HOW[s.how] || 'not a seller SourceCraft knows';
    const key = s.how === 'key' && s.key === false ? ' <span class="tag warn" title="the machine that made these pages has no key for it">no key</span>' : '';
    return `<div class="card"><h2>${s.url ? `<a href="${esc(s.url)}" rel="noopener">${esc(s.name)}</a>` : esc(s.name)}</h2>
      <div class="muted">${esc(how)}${key}${s.daily ? `<br>${esc(s.daily)} questions a day: a refresh of everything asks it about the parts of active products only` : ''}</div>
      <p>${parts ? `<a href="#sellers" onclick="showSeller('${esc(id)}')">${parts} of ${arr(data.parts).length} parts</a>` : 'no part has an offer from it'}${parts ? ` · ${inStock} in stock for ${qty} · cheapest for ${cheapest.get(id) || 0}${seen ? ` · asked ${esc(seen.slice(0, 10))}` : ''}` : ''}</p></div>`;
  }).join('');
  return {
    name: 'sellers',
    rows,
    head: `<div class="cards">${head}</div>`,
    intro: 'Sellers sell the parts; board fabs make the boards. Below, every offer a seller has made for a part of the catalogue: filter by a seller, a number or a maker.',
    columns: [
      { key: 'seller', label: 'Seller', get: (r) => sellerName(r.s.seller), html: (r) => `${esc(sellerName(r.s.seller))}${sellerSays(r.s, r.p)}` },
      { key: 'part', label: 'Part', get: (r) => r.p.id, html: (r) => `<a href="#part/${esc(r.p.id)}" class="mono">${esc(r.p.id)}</a>` },
      { key: 'mpn', label: 'Number', get: (r) => r.p.mpn, html: (r) => `<span class="mono">${esc(r.p.mpn)}</span>` },
      { key: 'maker', label: 'Maker', get: (r) => r.p.maker, cls: 'hide-s' },
      { key: 'code', label: 'Code', get: (r) => r.s.code, html: (r) => `<span class="mono">${offerLink(r.s)}</span>` },
      { key: 'offer_maker', label: 'Sold as', get: (r) => r.s.maker || '', html: (r) => (r.s.other_maker ? `<span class="tag warn" title="another maker's part of the same number">${esc(r.s.maker)}</span>` : esc(r.s.maker || '')), cls: 'hide-s' },
      { key: 'stock', label: 'Stock', get: (r) => r.s.stock ?? -1, html: (r) => esc(r.s.stock ?? ''), csv: (r) => r.s.stock ?? '', cls: 'num' },
      { key: 'moq', label: 'Min', get: (r) => r.s.moq ?? 0, html: (r) => esc(r.s.moq ?? ''), cls: 'num hide-s' },
      { key: 'lead', label: 'Lead, days', get: (r) => r.s.lead_days || 0, html: (r) => (r.s.lead_days ? esc(r.s.lead_days) : ''), csv: (r) => r.s.lead_days || '', cls: 'num' },
      { key: 'each', label: `Each for ${qty}`, get: (r) => { const u = unitPrice(r.s, qty); return u == null ? Infinity : inHome(u, r.s.currency); }, html: (r) => { const b = best(r.p, qty); return `${esc(money(unitPrice(r.s, qty), r.s.currency))}${b && b.s === r.s ? ' <span class="tag ok" title="the cheapest in stock for this many">best</span>' : ''}`; }, csv: (r) => `${unitPrice(r.s, qty) ?? ''} ${r.s.currency || ''}`.trim(), cls: 'num' },
      { key: 'packaging', label: 'Packing', get: (r) => r.s.packaging || '', cls: 'hide-s' },
      { key: 'seen', label: 'Seen', get: (r) => String(r.s.seen || '').slice(0, 10), cls: 'muted hide-s' },
    ],
    search: (r) => `${sellerName(r.s.seller)} ${r.s.seller} ${r.s.code} ${r.p.id} ${r.p.mpn} ${r.p.maker} ${r.s.lifecycle || ''} ${r.s.packaging || ''}`,
  };
}

// ---------------------------------------------------------------- fabs and runs

// A fab makes the boards (and assembles them); a seller sells the parts; a maker makes a part.
const oz = (s) => (s.inner_oz > 0 ? `${s.outer_oz}/${s.inner_oz} oz` : `${s.outer_oz} oz`);
const fabOf = (id) => arr(data.fabs).find((f) => f.id === id);
const stackName = (s) => (s.template ? `${s.name} (${s.template})` : s.name);

// The build-up of a run in the fab's catalogue as it is now: the same name, layers, thickness and copper.
function stackIndex(fab, s) {
  const f = fabOf(fab);
  if (!f || !s) return -1;
  return arr(f.stackups).findIndex((x) => x.name === s.name && x.layers === s.layers && x.thickness === s.thickness && x.outer_oz === s.outer_oz && x.inner_oz === s.inner_oz && (x.template || '') === (s.template || ''));
}

function limitsTable(f) {
  const l = f.limits || {};
  const keys = Object.keys(l).sort((a, b) => a - b);
  if (!keys.length) return '';
  const row = (k) => `<tr><td>${esc(k)}${k === keys[keys.length - 1] && keys.length > 1 ? '+' : ''}</td><td class="num">${esc(l[k].track)}</td><td class="num">${esc(l[k].space)}</td><td class="num">${esc(l[k].via_drill)} / ${esc(l[k].via_dia)}</td><td class="num">${esc(l[k].edge)}</td><td class="num">${esc(l[k].hole_to_hole)}${l[k].pad_hole_to_hole ? ` / ${esc(l[k].pad_hole_to_hole)}` : ''}</td><td class="num">${l[k].hole_to_track ? `${esc(l[k].hole_to_track)} / ${esc(l[k].pth_to_track)} / ${esc(l[k].npth_to_track)}` : ''}</td><td class="num">${l[k].hole_to_inner_copper ? `${esc(l[k].hole_to_inner_copper)} / ${esc(l[k].pth_to_inner_copper)}` : ''}</td></tr>`;
  return `<div class="wide"><table class="limits"><thead><tr><th>Layers</th><th>Track</th><th>Space</th><th>Via drill / pad</th><th>To edge</th><th title="between two via holes / between two pad holes">Hole to hole, via / pad</th><th title="from the hole's wall to a track of another net: a via / a plated pad hole / an unplated hole">Hole to track, via / plated / unplated</th><th title="on inner layers, from the hole's wall to any copper of another net: a via / a plated pad hole">Hole to inner copper, via / plated</th></tr></thead><tbody>${keys.map(row).join('')}</tbody></table></div><p class="muted">Smallest features made without extra cost, mm.${f.via_in_pad ? ` Vias in pads: ${esc(f.via_in_pad.fill)}, the default from ${esc(f.via_in_pad.default_from_layers)} layers, vias ${esc(arr(f.via_in_pad.via)[0])} to ${esc(arr(f.via_in_pad.via)[1])} mm.` : ''}</p>`;
}

// What a fab says beyond its smallest features: its wish beside each least, what costs more, its
// tolerances, solder mask and print, and how it assembles. A board drawn at the wish keeps a margin.
function marginsOf(f) {
  const w = f.wished || {};
  const keys = Object.keys(w).sort((a, b) => a - b);
  const l = f.limits || {};
  const pair = (k, key) => (w[k][key] != null && l[k][key] != null ? `${esc(w[k][key])} <span class="muted">(least ${esc(l[k][key])})</span>` : '');
  const wished = keys.length ? `<h3>Wished, and the least</h3><div class="wide"><table class="limits"><thead><tr><th>Layers</th><th title="copper left round a plated pad's hole, each side">Ring of a plated pad</th><th>Plated pad's hole to track</th><th title="how much wider a via's pad is than its hole">Via pad over its hole</th><th title="two tracks of one net: this far apart, or joined">Same net's tracks</th><th>To a V-cut edge</th></tr></thead>
    <tbody>${keys.map((k) => `<tr><td>${esc(k)}${k === keys[keys.length - 1] && keys.length > 1 ? '+' : ''}</td><td class="num">${pair(k, 'ring')}</td><td class="num">${pair(k, 'pth_to_track')}</td><td class="num">${pair(k, 'via_dia_over_drill')}</td><td class="num">${esc(l[k].same_net_space ?? '')}</td><td class="num">${esc(l[k].edge_vcut ?? '')}</td></tr>`).join('')}</tbody></table></div>
    <p class="muted">mm. The fab's wish where it names more than a minimum: a board drawn so keeps a margin against the fab's own tolerances.</p>` : '';
  const t = f.tolerances;
  const said = (o, list) => list.filter(([k]) => o[k] != null).map(([k, before, after]) => `${before}${esc(o[k])}${after}`);
  const tol = t ? `<dt>Tolerances</dt><dd>${[...said(t, [['track_width_pct', 'track width ±', ' %']]), ...(t.hole ? [`hole +${esc(arr(t.hole)[0])}/${esc(arr(t.hole)[1])} mm`] : []), ...said(t, [['hole_position', "hole's place ±", ' mm'], ['plating_um', 'plating in holes ', ' µm'], ['outline', 'outline ±', ' mm'], ['vcut', 'V-cut ±', ' mm'], ['thickness_pct', 'thickness ±', ' %'], ['impedance_pct', 'impedance ±', ' %']])].join(', ')}</dd>` : '';
  const v = f.via;
  const via = v ? `<dt>Vias</dt><dd>smallest ${esc(v.smallest?.drill)}/${esc(v.smallest?.dia)} mm${v.smallest_thin ? ` (${esc(v.smallest_thin.drill)}/${esc(v.smallest_thin.dia)} on boards up to ${esc(v.smallest_thin.max_thickness)} mm with ${esc(v.smallest_thin.finish)})` : ''}; extra cost for ${arr(v.extra_cost).map((e) => (e.dia_under ? `a hole of ${esc(e.drill_at_most)} or less with a pad under ${esc(e.dia_under)}` : `a hole of ${esc(e.drill_at_most)} or less`)).join(', or ')}</dd>` : '';
  const cu = f.copper ? `<dt>Track and space by copper</dt><dd>${arr(f.copper.track_space).map((r) => `${esc(r.oz)} oz ${r.layers <= 2 ? '2 layers' : 'more layers'} ${esc(r.min)}`).join(' · ')} mm</dd>` : '';
  const m = f.mask;
  const mask = m ? `<dt>Solder mask</dt><dd>opening ${m.expansion ? `${esc(m.expansion)} mm wider than the pad` : "the pad's own size"}; a bridge between two pads needs a gap of ${arr(m.bridge_needs_gap).map((g) => `${esc(g.oz)} oz ${esc(arr(g.colours).join('/') || 'any colour')}: ${esc(g.gap)}`).join(' · ')} mm. The colour is a choice of making.</dd>` : '';
  const si = f.silk ? `<dt>Print</dt><dd>line ${esc(f.silk.line)} mm, text ${esc(f.silk.height)} mm high${f.silk.to_pad != null ? `, ${esc(f.silk.to_pad)} mm from a pad` : ''}</dd>` : '';
  const a = f.assembly;
  let asm = '';
  if (a) {
    const ks = Object.entries(a.kinds || {});
    const attr = [['Sides with parts', (k) => k.sides], ['Layers', (k) => arr(k.layers).join(k.sides === 1 ? ', ' : '–')], ['Thickness, mm', (k) => (k.thickness ? arr(k.thickness).join('–') : 'any')], ['Board, mm', (k) => arr(k.board).map((b) => arr(b).join(' × ')).join(' to ')], ['Smallest chip', (k) => k.smallest_chip], ['Pin pitch from, mm', (k) => k.pin_pitch], ['BGA pitch from, mm', (k) => k.bga_pitch], ['Paste inspected', (k) => (k.paste_inspection ? 'yes' : 'no')], ['Reflow peak, °C', (k) => k.reflow_peak], ['Rails and fiducials', (k) => (k.rails ? 'needed' : 'not needed')]];
    const kinds = a.spacing ? arr(a.spacing.packages) : [];
    const at = new Map(arr(a.spacing?.pairs).flatMap(([x, y, mm]) => [[`${x}/${y}`, mm], [`${y}/${x}`, mm]]));
    const spacing = kinds.length ? `<h3>Room between parts</h3><div class="wide"><table class="limits spacing"><thead><tr><th></th>${kinds.map((k) => `<th>${esc(k)}</th>`).join('')}</tr></thead><tbody>${kinds.map((x, i) => `<tr><th>${esc(x)}</th>${kinds.map((y, j) => `<td class="num${j < i ? ' muted' : ''}">${esc(at.get(`${x}/${y}`) ?? '')}</td>`).join('')}</tr>`).join('')}</tbody></table></div>
      <p class="muted">The least room the fab's assembly recommends between two parts, mm, edge to edge: for paste printing, inspection and rework, and placing. Round a QFN or a BGA it is far wider than placing needs, which collides with a bypass capacitor's wish to sit close: a choice to show, not to make silently. <span class="mono">sourcecraft fab spacing ${esc(f.id)} A B</span></p>` : '';
    asm = `<h3>Assembly</h3><div class="wide"><table class="limits"><thead><tr><th></th>${ks.map(([n]) => `<th>${esc(n)}</th>`).join('')}</tr></thead><tbody>${attr.map(([label, g]) => `<tr><td>${esc(label)}</td>${ks.map(([, k]) => `<td>${esc(g(k) ?? '')}</td>`).join('')}</tr>`).join('')}</tbody></table></div>
      <p class="muted">A board past any gate of the cheaper kind goes to the other.${a.rails && a.fiducial ? ` Rails ${esc(a.rails.width)} mm wide; fiducials of ${esc(a.fiducial.copper)} mm copper in a ${esc(a.fiducial.opening)} mm mask opening, ${esc(a.fiducial.to_edge)} mm from the edge.` : ''}</p>${spacing}`;
  }
  const c = f.metal_core;
  let metal = '';
  if (c) {
    const q = c.prices;
    const usd = (x) => (x != null ? esc(Number(x).toFixed(2)) : '');
    metal = `<h3>Metal core</h3><dl><dt>Base</dt><dd>${arr(c.base).map(esc).join(' or ')}, ${arr(c.layers).map(esc).join(' or ')} layers, ${arr(c.thickness).map(esc).join(' to ')} mm thick, copper ${arr(c.copper_oz).map(esc).join(' to ')} oz</dd><dt>Dielectric</dt><dd>${arr(c.conductivity).map(esc).join(', ')} W/mK; on 1 layer ${arr(c.dielectric_um).map(esc).join(', ')} µm</dd>${arr(c.structures).map((s) => `<dt>${esc(s.layers)} layers</dt><dd>${esc(s.name)}: ${esc(s.what)}${s.default ? " (the order form's default)" : ''}</dd>`).join('')}</dl>
      ${q ? `<div class="wide"><table class="limits"><thead><tr><th>Board, mm</th><th>Aluminium, 1 layer</th><th>Aluminium, 2 layers</th><th>FR-4, 2 layers</th></tr></thead><tbody>${arr(q.rows).map((r) => `<tr><td>${arr(r.board).map(esc).join(' × ')}</td><td class="num">${usd(r.aluminium_1)}</td><td class="num">${usd(r.aluminium_2)}</td><td class="num">${usd(r.fr4_2)}</td></tr>`).join('')}</tbody></table></div><p class="muted">${esc(q.currency)} for ${esc(q.boards)} boards on ${esc(q.on)}, without ${esc(q.without)}. ${esc(q.what)}.</p>` : ''}`;
  }
  const dl = [via, cu, tol, mask, si].join('');
  return `${wished}${dl ? `<dl>${dl}</dl>` : ''}${metal}${asm}`;
}

function viewFabs() {
  const rows = arr(data.fabs).flatMap((f) => arr(f.stackups).map((s, i) => ({ ...s, fab: f.id, fabName: f.name, i })));
  const runs = new Map();
  for (const p of arr(data.products)) for (const r of arr(p.runs)) { const k = `${r.fab}/${stackIndex(r.fab, r.stackup)}`; runs.set(k, (runs.get(k) || 0) + 1); }
  const head = arr(data.fabs).map((f) => `<div class="card"><h2><a href="#fab/${esc(f.id)}">${esc(f.name)}</a></h2><div class="muted">${esc(f.kind || 'board fab')} · checked ${esc(f.checked)} · ${arr(f.stackups).length} layer build-ups</div>${limitsTable(f)}</div>`).join('');
  return {
    name: 'fabs',
    rows,
    head,
    intro: 'Board fabs make the boards and assemble them; sellers sell the parts. Below, every layer build-up a fab offers: filter by layers or thickness (for instance "6 layers 1.6"), open one for its plies.',
    columns: [
      { key: 'fab', label: 'Fab', get: (s) => s.fabName },
      { key: 'name', label: 'Build-up', get: (s) => stackName(s), html: (s) => `<a href="#stackup/${esc(s.fab)}/${s.i}">${esc(stackName(s))}</a>${s.default ? ' <span class="tag ok">default</span>' : ''}` },
      { key: 'layers', label: 'Layers', get: (s) => s.layers, cls: 'num', csv: (s) => s.layers },
      { key: 'thickness', label: 'mm', get: (s) => s.thickness, cls: 'num' },
      { key: 'copper', label: 'Copper', get: (s) => oz(s) },
      { key: 'plies', label: 'Dielectrics', get: (s) => [...new Set(arr(s.stack).filter((p) => p.type !== 'copper').map((p) => p.material))].join(', ') },
      { key: 'runs', label: 'Runs', get: (s) => runs.get(`${s.fab}/${s.i}`) || 0, cls: 'num', html: (s) => (runs.get(`${s.fab}/${s.i}`) ? esc(runs.get(`${s.fab}/${s.i}`)) : '') },
    ],
    search: (s) => `${s.layers} layers ${s.thickness} ${oz(s)} ${stackName(s)} ${s.fabName}`,
  };
}

function plies(s) {
  const st = arr(s.stack);
  const total = st.reduce((a, p) => a + (p.thickness || 0), 0) || 1;
  let cu = 0;
  const coppers = st.filter((p) => p.type === 'copper').length;
  const rows = st.map((p) => {
    let label = p.type;
    if (p.type === 'copper') { label = cu === 0 ? 'F.Cu' : cu === coppers - 1 ? 'B.Cu' : `In${cu}.Cu`; cu++; }
    const h = Math.max(4, Math.round((p.thickness / total) * 260));
    return `<div class="ply ${esc(p.type)}"><div class="what" title="${esc(p.type)}">${esc(label)}</div><div class="bar" style="height:${h}px" title="${esc(p.thickness)} mm"></div></div>`;
  }).join('');
  const table = st.map((p) => `<tr><td>${esc(p.type)}</td><td class="num">${esc(p.thickness)}</td><td>${esc(p.material || '')}</td><td class="num">${esc(p.epsilon_r ?? '')}</td></tr>`).join('');
  return `<div class="stack">${rows}</div><div class="wide"><table><thead><tr><th>Ply</th><th>mm</th><th>Material</th><th>εr</th></tr></thead><tbody>${table}</tbody>
    <tfoot><tr><td class="muted">in all</td><td class="num">${esc(total.toFixed(4))}</td><td colspan="2"></td></tr></tfoot></table></div>`;
}

function viewStackup(arg) {
  const [fab, i] = String(arg || '').split('/');
  const f = fabOf(fab);
  const s = f && arr(f.stackups)[Number(i)];
  if (!s) return `<div class="empty">No such build-up.</div>`;
  const used = arr(data.products).flatMap((p) => arr(p.runs).map((r, n) => ({ p, r, n })).filter(({ r }) => r.fab === fab && stackIndex(fab, r.stackup) === Number(i)));
  return `<div class="card"><h2>${esc(stackName(s))}</h2>
    <div class="muted"><a href="#fab/${esc(f.id)}">${esc(f.name)}</a> · ${esc(s.layers)} layers · ${esc(s.thickness)} mm · ${esc(oz(s))}${s.default ? ' · the fab\'s default' : ''}</div>
    ${s.note ? `<p class="muted">${esc(s.note)}</p>` : ''}
    ${plies(s)}
    <p class="muted">Read from <a href="${esc(s.source)}">${esc(s.source)}</a>.</p>
    ${used.length ? `<h3>Runs made with it</h3><p>${used.map(({ p, r, n }) => `<a href="#run/${esc(p.id)}/${n + 1}">${esc(p.id)} #${n + 1}</a> ${esc(r.on)}, ${esc(r.boards)} boards`).join('<br>')}</p>` : ''}
  </div>`;
}

function viewFab(id) {
  const f = fabOf(id);
  if (!f) return `<div class="empty">No fab ${esc(id)}.</div>`;
  const hdi = f.hdi ? `<h3>HDI</h3><dl><dt>Layers</dt><dd>${esc(arr(f.hdi.layers).join('–'))}</dd><dt>Order</dt><dd>up to ${esc(f.hdi.max_order)}</dd>
    ${f.hdi.laser ? `<dt>Laser vias</dt><dd>${esc(arr(f.hdi.laser.drills).join(', '))} mm, ring ${esc(f.hdi.laser.ring)} mm, filled</dd>` : ''}
    ${f.hdi.buried ? `<dt>Buried vias</dt><dd>${esc(arr(f.hdi.buried.drill).join('–'))} mm, core at least ${esc(f.hdi.buried.core_min)} mm</dd>` : ''}</dl>` : '';
  const counts = {};
  for (const s of arr(f.stackups)) counts[s.layers] = (counts[s.layers] || 0) + 1;
  return `<div class="card"><h2>${esc(f.name)}</h2><div class="muted">${esc(f.kind || 'board fab')} · checked ${esc(f.checked)}</div>
    <p>${esc(f.service || '')}</p>${limitsTable(f)}
    ${marginsOf(f)}
    <h3>Layer build-ups</h3><p>${Object.entries(counts).map(([l, n]) => `<a href="#fabs" onclick="searchList('fabs', '${esc(l)} layers')">${esc(l)} layers</a> ${esc(n)}`).join(' · ')}</p>
    ${hdi}
    <h3>Notes</h3><ul>${arr(f.notes).map((n) => `<li>${esc(n)}</li>`).join('')}</ul>
    <h3>Read from</h3><p>${arr(f.sources).map((s) => `<a href="${esc(s)}">${esc(s)}</a>`).join('<br>')}</p></div>`;
}

function runsOf(p) {
  const rows = arr(p.runs).map((r, n) => {
    const s = r.stackup || {};
    const i = stackIndex(r.fab, s);
    const f = fabOf(r.fab);
    return `<tr><td><a href="#run/${esc(p.id)}/${n + 1}">${esc(r.on)}</a></td><td>${esc(r.rev || '')}</td><td>${f ? `<a href="#fab/${esc(f.id)}">${esc(f.name)}</a>` : esc(r.fab)}</td><td class="num">${esc(r.boards)}</td>
      <td>${i >= 0 ? `<a href="#stackup/${esc(r.fab)}/${i}">${esc(stackName(s))}</a>` : esc(stackName(s))} <span class="muted">${esc(s.layers)} L, ${esc(s.thickness)} mm, ${esc(oz(s))}</span></td>
      <td class="mono">${esc(r.order || '')}</td><td class="muted">${Object.entries(r.options || {}).map(([k, v]) => `${esc(k)} ${esc(v)}`).join(', ')}</td></tr>`;
  }).join('');
  return rows ? `<h3>Production runs</h3><div class="wide"><table><thead><tr><th>On</th><th>Rev</th><th>Fab</th><th>Boards</th><th>Build-up</th><th>Order</th><th>Chosen</th></tr></thead><tbody>${rows}</tbody></table></div>` : '';
}

function quotesOf(p) {
  const rows = arr(p.quotes).map((q) => {
    const f = q.figures || {};
    const fab = q.fab || q.maker;
    return `<tr><td>${esc(q.on)}</td><td>${esc(q.rev || '')}</td><td>${esc(fabOf(fab)?.name || fab)}</td><td class="num">${esc(q.boards)}</td><td class="num">${esc(money(Number(q.total), q.currency))}</td><td class="num">${esc(money(Number(q.a_board), q.currency))}</td>
      <td class="muted">${esc(f.width)} × ${esc(f.height)} mm, ${esc(f.layers)} L${f.thickness ? `, ${esc(f.thickness)} mm` : ''}</td>
      <td class="muted">${Object.entries(q.lines || {}).map(([k, v]) => `${esc(k)} ${esc(v)}`).join(', ')}${q.options ? `<br>${Object.entries(q.options).map(([k, v]) => `${esc(k)} ${esc(v)}`).join(', ')}` : ''}</td></tr>`;
  }).join('');
  return rows ? `<h3>Quotes</h3><div class="wide"><table><thead><tr><th>On</th><th>Rev</th><th>Fab</th><th>Boards</th><th>Total</th><th>A board</th><th>Board</th><th>Lines</th></tr></thead><tbody>${rows}</tbody></table></div>` : '';
}

function viewRun(arg) {
  const [id, n] = String(arg || '').split('/');
  const p = arr(data.products).find((x) => x.id === id);
  const r = p && arr(p.runs)[Number(n) - 1];
  if (!r) return `<div class="empty">No such run.</div>`;
  const s = r.stackup || {};
  const f = fabOf(r.fab);
  return `<div class="card"><h2><a href="#product/${esc(p.id)}">${esc(p.name || p.id)}</a>, run ${esc(n)}</h2>
    <dl><dt>On</dt><dd>${esc(r.on)}</dd><dt>Revision</dt><dd>${esc(r.rev || '–')}</dd><dt>Fab</dt><dd>${f ? `<a href="#fab/${esc(f.id)}">${esc(f.name)}</a>` : esc(r.fab)}</dd>
    <dt>Boards</dt><dd>${esc(r.boards)}</dd><dt>Order</dt><dd class="mono">${esc(r.order || '–')}</dd>
    ${Object.entries(r.options || {}).map(([k, v]) => `<dt>${esc(k)}</dt><dd>${esc(v)}</dd>`).join('')}
    ${r.note ? `<dt>Note</dt><dd>${esc(r.note)}</dd>` : ''}</dl>
    <h3>Build-up as the fab had it then: ${esc(stackName(s))}</h3>
    <div class="muted">${esc(s.layers)} layers · ${esc(s.thickness)} mm · ${esc(oz(s))}</div>
    ${plies(s)}</div>`;
}

// ---------------------------------------------------------------- tables

// The lists are drawn by FormCraft's table (formcraft-table.js, fetched at build time, see web/README.md): search,
// a filter per column, sort on several columns (Shift), columns to pick and widen, keys (arrows, Enter opens, / searches,
// Alt+F filters, space selects, Cmd/Ctrl+C copies). Each list remembers its query and columns in this browser.
let fcTable = null;
// A link that opens a list already searched (a seller's offers, the build-ups of a layer count): taken by the next
// drawing of that list, whichever comes first, the link's page change or this call.
let nextSearch = null;
function searchList(view, text) {
  nextSearch = { view, text };
  if (current?.name === view) drawTable(current);
}
window.searchList = searchList;

/** The rows as the list shows them now (filtered and sorted): what CSV and JSON take. */
function filtered(t) {
  return fcTable && current === t ? fcTable.result() : t.rows;
}

/** Enter or a double click on a row: the first page the row links to (its part, product, fab …). */
function openRow(t, r) {
  const html = t.columns.map((c) => (c.html ? c.html(r) : '')).join('');
  const m = /href="(#[^"]+)"/.exec(html);
  if (m) location.hash = m[1].replace(/&amp;/g, '&');
}

function drawTable(t) {
  current = t;
  charts = [];
  fcTable?.destroy();
  fcTable = null;
  $('#count').textContent = '';
  $('#view').innerHTML = `${t.head || ''}${t.intro ? `<p class="muted">${esc(t.intro)}</p>` : ''}${t.rows.length ? '<div class="fc-list"></div>' : '<div class="empty">Nothing here.</div>'}`;
  const el = $('#view .fc-list');
  if (el) {
    el.style.setProperty('--fit', `${t.rows.length * (t.rowHeight || 36) + 150}px`);
    fcTable = mountTable(el, {
      columns: t.columns.map((c) => ({ key: c.key, label: c.label, get: c.get, text: c.csv, html: c.html, cls: c.cls, width: c.width, type: c.type })),
      rows: t.rows,
      rowHeight: t.rowHeight || 36,
      storageKey: `sourcecraft-${t.name}`,
      ...(nextSearch?.view === t.name ? { search: nextSearch.text } : {}),
      lang: 'en',
      onOpen: (r) => openRow(t, r),
    });
    if (nextSearch?.view === t.name) nextSearch = null;
  }
  wireCharts();
}

function download(name, type, text) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

function csvOf(t) {
  const cell = (v) => { const s = String(v ?? ''); return /[",\n;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s; };
  const rows = filtered(t);
  return [t.columns.map((c) => cell(c.label)).join(','), ...rows.map((r) => t.columns.map((c) => cell(c.csv ? c.csv(r) : c.get(r))).join(','))].join('\n') + '\n';
}

// ---------------------------------------------------------------- the part's library

// The footprint, symbol and 3D model the catalogue keeps for a part (sourcecraft cad take), read
// from data/lib/<document>.json when the part's page opens.
const libDoc = (kind, name) => `lib-${kind}-${String(name).replace(/:/g, '__').replace(/[^A-Za-z0-9._-]/g, '-')}`;
const libCache = new Map();
function libFetch(doc) {
  if (!libCache.has(doc)) libCache.set(doc, fetch(`data/lib/${doc}.json`).then((r) => (r.ok ? r.json() : null)).catch(() => null));
  return libCache.get(doc);
}

function cadPanel(p) {
  const v = p.view || {};
  if (!v.footprint && !v.symbol) return '';
  return `<div class="cad" data-fp="${esc(v.footprint ? libDoc('fp', v.footprint) : '')}" data-sym="${esc(v.symbol ? libDoc('sym', v.symbol) : '')}">
    <canvas class="model" width="640" height="480" aria-label="3D model of ${esc(p.mpn)}: drag to turn it"></canvas>
    <div class="cadpics"><figure class="fp"><figcaption>${esc(v.footprint || '')}</figcaption></figure><figure class="sym"><figcaption>${esc(v.symbol || '')}</figcaption></figure></div>
  </div>`;
}

const LEVEL_TAG = { bad: 'bad', warn: 'warn', info: 'info', ok: 'ok' };
function libraryCard(p) {
  const v = p.view || {};
  if (!v.footprint && !v.symbol && !arr(p.revs).length) return '';
  const checks = arr(v.checks).map((c) => `<div>${`<span class="tag ${LEVEL_TAG[c.level] || 'info'}">${esc(c.level)}</span>`} ${esc(c.what)}</div>`).join('');
  const revs = [...arr(p.revs)].reverse().map((r) => `<tr><td class="num">${esc(r.rev)}</td><td>${esc(String(r.at || '').slice(0, 10))}</td><td>${esc(r.what)}</td></tr>`).join('');
  return `<div class="card"><h3>Footprint, symbol and 3D model</h3>
    <p class="muted">Kept in the catalogue and handed out from it: <span class="mono">sourcecraft cad export DIR --product ID</span> writes a board's library. ${v.checked ? `Checked ${esc(v.checked)}.` : ''}</p>
    ${checks}
    <p class="dl" data-fp="${esc(v.footprint ? libDoc('fp', v.footprint) : '')}" data-sym="${esc(v.symbol ? libDoc('sym', v.symbol) : '')}"></p>
    ${revs ? `<details><summary>Changes (rev ${esc(p.rev)})</summary><div class="wide"><table><thead><tr><th>Rev</th><th>Day</th><th>What changed</th></tr></thead><tbody>${revs}</tbody></table></div></details>` : ''}
  </div>`;
}

// KiCad's drawing put in the page as it is, without anything that could run, and cropped to what
// is drawn (KiCad's page leaves room around the part).
function svgInto(fig, svg, alt) {
  if (!svg) { fig.insertAdjacentHTML('afterbegin', '<span class="muted">not drawn</span>'); return; }
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml');
  const el = doc.documentElement;
  if (!el || el.nodeName !== 'svg') return;
  el.querySelectorAll('script, foreignObject, iframe, a').forEach((x) => x.remove());
  for (const x of [el, ...el.querySelectorAll('*')]) for (const at of [...x.attributes]) if (/^on/i.test(at.name) || /^\s*javascript:/i.test(at.value) || at.name === 'href' || at.name === 'xlink:href') x.removeAttribute(at.name);
  const node = document.importNode(el, true);
  node.removeAttribute('width'); node.removeAttribute('height');
  node.classList.add('zoom');
  node.setAttribute('role', 'img'); node.setAttribute('aria-label', alt);
  fig.insertAdjacentElement('afterbegin', node);
  try {
    const b = node.getBBox();
    if (b.width > 0 && b.height > 0) {
      const m = Math.max(b.width, b.height) * 0.06;
      node.setAttribute('viewBox', `${b.x - m} ${b.y - m} ${b.width + 2 * m} ${b.height + 2 * m}`);
    }
  } catch { /* not drawn yet: KiCad's own frame stays */ }
}

// A drawing seen large over the page; a click or Escape closes it.
document.addEventListener('click', (e) => {
  const pic = e.target.closest('svg.zoom');
  const open = document.querySelector('.lightbox');
  if (open) { open.remove(); return; }
  if (!pic) return;
  const box = document.createElement('div');
  box.className = 'lightbox';
  const big = pic.cloneNode(true);
  big.classList.remove('zoom');
  const say = document.createElement('div');
  say.textContent = pic.getAttribute('aria-label') || '';
  box.append(big, say);
  document.body.append(box);
});
document.addEventListener('keydown', (e) => { if (e.key === 'Escape') document.querySelector('.lightbox')?.remove(); });

function saveFile(name, text, type) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type: type || 'text/plain' }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}

function wireCad() {
  for (const box of document.querySelectorAll('.cad')) {
    if (box.dataset.fp) libFetch(box.dataset.fp).then((d) => {
      if (!d) return;
      svgInto(box.querySelector('.fp'), d.svg, `footprint ${d.footprint}`);
      if (d.mesh) model3d(box.querySelector('canvas.model'), JSON.parse(d.mesh));
      else box.querySelector('canvas.model').hidden = true;
    });
    else box.querySelector('canvas.model').hidden = true;
    if (box.dataset.sym) libFetch(box.dataset.sym).then((d) => d && svgInto(box.querySelector('.sym'), d.svg, `symbol ${d.symbol}`));
  }
  for (const dl of document.querySelectorAll('p.dl')) {
    const links = [];
    const done = () => { dl.innerHTML = links.length ? `Download: ${links.join(' · ')}` : ''; };
    Promise.all([dl.dataset.fp && libFetch(dl.dataset.fp), dl.dataset.sym && libFetch(dl.dataset.sym)]).then(([fp, sym]) => {
      const keep = [];
      if (fp) {
        const n = String(fp.footprint).split(':').pop();
        keep.push([`${n}.kicad_mod`, fp.kicad_mod]);
        if (fp.step) keep.push([fp.model_name || `${n}.step`, fp.step]);
      }
      if (sym) keep.push([`${String(sym.symbol).split(':').pop()}.kicad_sym`, `(kicad_symbol_lib\n\t(version 20241209)\n\t(generator "sourcecraft")\n\t${sym.kicad_sym}\n)\n`]);
      keep.forEach(([name], i) => links.push(`<a href="#" data-i="${i}">${esc(name)}</a>`));
      done();
      dl.querySelectorAll('a').forEach((a) => a.addEventListener('click', (e) => { e.preventDefault(); const [name, text] = keep[Number(a.dataset.i)]; saveFile(name, text); }));
      const src = (fp || sym || {}).source;
      if (src) dl.insertAdjacentHTML('beforeend', ` <span class="muted small">(${esc(src)})</span>`);
    });
  }
}

// A part's 3D model turning slowly on its own, as a figure in a game waits; drag to turn it, and a
// moment after it is let go it carries on by itself. WebGL 2, no library.
function model3d(canvas, mesh) {
  const gl = canvas.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: false });
  if (!gl) { canvas.hidden = true; return; }
  const tris = [];
  let lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (const part of arr(mesh.parts)) for (let k = 0; k < part.p.length; k += 3) for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a], part.p[k + a]); hi[a] = Math.max(hi[a], part.p[k + a]); }
  const mid = lo.map((l, a) => (l + hi[a]) / 2);
  const radius = Math.max(1, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2) / 1000;
  for (const part of arr(mesh.parts)) {
    const c = part.c.match(/\w\w/g).map((h) => parseInt(h, 16) / 255);
    const P = (i) => [(part.p[i * 3] - mid[0]) / 1000, (part.p[i * 3 + 1] - mid[1]) / 1000, (part.p[i * 3 + 2] - mid[2]) / 1000];
    for (let k = 0; k + 2 < part.i.length; k += 3) {
      const a = P(part.i[k]), b = P(part.i[k + 1]), d = P(part.i[k + 2]);
      const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], w = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
      let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
      const l = Math.hypot(...n) || 1; n = n.map((x) => x / l);
      for (const q of [a, b, d]) tris.push(...q, ...n, ...c);
    }
  }
  const vs = `#version 300 es
  in vec3 p; in vec3 n; in vec3 c; uniform mat4 m; uniform mat4 v; out vec3 vn; out vec3 vc;
  void main() { vn = mat3(m) * n; vc = c; gl_Position = v * m * vec4(p, 1.0); }`;
  const fs = `#version 300 es
  precision mediump float; in vec3 vn; in vec3 vc; out vec4 o;
  void main() { vec3 nn = normalize(vn); float k = abs(dot(nn, normalize(vec3(0.4, 0.8, 0.6)))); float r = abs(dot(nn, normalize(vec3(-0.6, 0.3, 0.7)))); o = vec4(vc * (0.32 + 0.55 * k + 0.2 * r), 1.0); }`;
  const sh = (t, src) => { const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram();
  gl.attachShader(prog, sh(gl.VERTEX_SHADER, vs)); gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, fs)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { canvas.hidden = true; return; }
  gl.useProgram(prog);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(tris), gl.STATIC_DRAW);
  [['p', 0], ['n', 12], ['c', 24]].forEach(([name, off]) => { const at = gl.getAttribLocation(prog, name); gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 3, gl.FLOAT, false, 36, off); });
  const count = tris.length / 9;
  const um = gl.getUniformLocation(prog, 'm'), uv = gl.getUniformLocation(prog, 'v');
  gl.enable(gl.DEPTH_TEST);
  const mul = (a, b) => { const o = new Array(16).fill(0); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k]; return o; };
  const rotY = (t) => [Math.cos(t), 0, -Math.sin(t), 0, 0, 1, 0, 0, Math.sin(t), 0, Math.cos(t), 0, 0, 0, 0, 1];
  const rotX = (t) => [1, 0, 0, 0, 0, Math.cos(t), Math.sin(t), 0, 0, -Math.sin(t), Math.cos(t), 0, 0, 0, 0, 1];
  let yaw = 0.6, pitch = 0.55, drag = null, letGo = -1e9;
  canvas.addEventListener('pointerdown', (e) => { drag = { x: e.clientX, y: e.clientY }; canvas.setPointerCapture(e.pointerId); });
  canvas.addEventListener('pointermove', (e) => {
    if (!drag) return;
    yaw += (e.clientX - drag.x) * 0.012; pitch = Math.max(-1.4, Math.min(1.4, pitch + (e.clientY - drag.y) * 0.012));
    drag = { x: e.clientX, y: e.clientY };
  });
  const up = () => { drag = null; letGo = performance.now(); };
  canvas.addEventListener('pointerup', up); canvas.addEventListener('pointercancel', up);
  let last = performance.now();
  const frame = (now) => {
    if (!canvas.isConnected) return;
    const dt = Math.min(0.1, (now - last) / 1000); last = now;
    const idle = !drag && now - letGo > 1500;
    if (idle) yaw += dt * 0.45;
    const t = now / 1000;
    // At rest it breathes: a slow nod and a small rise and fall.
    const nod = idle ? 0.07 * Math.sin(t * 0.8) : 0;
    const rise = idle ? 0.05 * radius * Math.sin(t * 1.3) : 0;
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (canvas.width !== w * devicePixelRatio || canvas.height !== h * devicePixelRatio) { canvas.width = w * devicePixelRatio; canvas.height = h * devicePixelRatio; }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const model = mul(rotX(pitch + nod), rotY(yaw));
    const f = 1 / Math.tan(0.35), aspect = w / Math.max(1, h), dist = radius * 3.2, near = radius * 0.1, far = radius * 10;
    const proj = [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0];
    const view = mul(proj, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, rise, -dist, 1]);
    gl.uniformMatrix4fv(um, false, model); gl.uniformMatrix4fv(uv, false, view);
    gl.drawArrays(gl.TRIANGLES, 0, count);
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
}

// ---------------------------------------------------------------- settings

// Every setting: what it is now, where it is kept and how it is changed. The catalogue's own
// (currency, rates, the watch's limits) are changed here when the pages are served by
// `sourcecraft serve` on this machine; elsewhere the command to give is shown.
const limit = (k, d) => (typeof data.limits?.[k] === 'number' ? data.limits[k] : d);

function viewSettings() {
  const all = arr(data.settings);
  if (!all.length) return `<div class="empty">${data.demo ? 'The demo shows no settings.' : 'No settings in this bundle: make the pages again with a newer sourcecraft.'}</div>`;
  const groups = [...new Set(all.map((s) => s.group))];
  const FROM = { catalogue: 'ok', 'built in': 'info', 'this machine': 'warn', environment: 'warn' };
  const cell = (s) => {
    if (!data.editable || !s.edit) return esc(s.value);
    const unset = s.from === 'built in' && s.edit !== 'number';
    const v = s.edit === 'rates' || unset ? '' : s.value;
    const ph = s.edit === 'rates' ? 'USD=0.92,GBP=1.17 or ecb' : s.edit === 'currency' ? 'EUR' : '';
    return `<form class="set" data-key="${esc(s.key)}"><input name="v" value="${esc(v)}" placeholder="${esc(ph)}" aria-label="${esc(s.key)}"${s.edit === 'number' ? ' inputmode="decimal"' : ''}> <button>Set</button>${s.edit === 'number' && s.from === 'catalogue' ? ' <button name="d" value="1" title="back to the built-in value">Default</button>' : ''}${s.edit === 'rates' ? ` <span class="muted">${esc(s.value)}</span>` : ''}<span class="said muted"></span></form>`;
  };
  const tables = groups.map((g) => `<h3>${esc(g)}</h3><div class="wide"><table><thead><tr><th>Setting</th><th>Now</th><th>Kept</th><th>What it does</th><th class="hide-s">To change</th></tr></thead><tbody>${all.filter((s) => s.group === g).map((s) => `<tr><td class="mono">${esc(s.key)}</td><td>${cell(s)}</td><td><span class="tag ${FROM[s.from] || 'info'}">${esc(s.from)}</span></td><td class="muted">${esc(s.what)}</td><td class="mono small hide-s">${esc(s.change)}</td></tr>`).join('')}</tbody></table></div>`).join('');
  return `<div class="card"><h2>Settings</h2><p class="muted">${data.editable ? 'Served on this machine: the catalogue&#39;s settings are changed here, each change a commit of the catalogue.' : 'As they were when the pages were made. The catalogue&#39;s are changed with the command shown, or here when the pages are served by <span class="mono">sourcecraft serve</span>; this machine&#39;s with its settings.json or the environment.'}</p></div>${tables}`;
}

document.addEventListener('submit', async (e) => {
  const f = e.target.closest('form.set');
  if (!f) return;
  e.preventDefault();
  const said = f.querySelector('.said');
  const value = e.submitter?.name === 'd' ? 'default' : f.v.value;
  said.textContent = ' …';
  try {
    const r = await fetch('api/settings', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-SourceCraft': '1' }, body: JSON.stringify({ key: f.dataset.key, value }) });
    const t = await r.text();
    if (!r.ok) { said.textContent = ` ${t}`; return; }
    data = await (await fetch('data/catalogue.json', { cache: 'no-store' })).json();
    route();
  } catch (err) {
    said.textContent = ` ${err.message}`;
  }
});

// ---------------------------------------------------------------- routing

const VIEWS = { products: viewProducts, parts: viewParts, watch: viewWatch, stock: viewStock, needs: viewNeeds, facts: viewFacts, sellers: viewSellers, fabs: viewFabs };

function route() {
  const h = decodeURIComponent(location.hash.slice(1) || 'watch');
  const [name, arg] = h.split(/\/(.*)/s);
  for (const a of document.querySelectorAll('nav a')) a.classList.toggle('on', a.getAttribute('href') === `#${name}` || (name === 'part' && a.getAttribute('href') === '#parts') || (name === 'fact' && a.getAttribute('href') === '#facts') || (['product', 'run'].includes(name) && a.getAttribute('href') === '#products') || (['fab', 'stackup'].includes(name) && a.getAttribute('href') === '#fabs'));
  const table = VIEWS[name];
  charts = [];
  $('#tip').hidden = true;
  $('.bar').style.display = table ? '' : 'none';
  $('#qtyl').style.display = ['parts', 'watch', 'sellers'].includes(name) || name === 'part' ? '' : 'none';
  if (table) drawTable(table());
  else {
    current = null;
    $('#view').innerHTML = name === 'part' ? viewPart(arg) : name === 'product' ? viewProduct(arg) : name === 'fact' ? viewFact(arg) : name === 'fab' ? viewFab(arg) : name === 'stackup' ? viewStackup(arg) : name === 'run' ? viewRun(arg) : name === 'settings' ? viewSettings() : '<div class="empty">Not here.</div>';
    wireCharts();
    wireCad();
  }
  const w = arr(data.watch).filter((x) => x.level === 'bad').length;
  const wa = document.querySelector('nav a[href="#watch"]');
  wa.innerHTML = `Watch${w ? `<span class="n">${w}</span>` : ''}`;
}

async function main() {
  try {
    const r = await fetch('data/catalogue.json', { cache: 'no-store' });
    data = await r.json();
  } catch (e) {
    $('#view').innerHTML = `<div class="empty">The catalogue could not be read: ${esc(e.message)}</div>`;
    return;
  }
  $('#org').textContent = data.name || data.org || '';
  $('#demo').hidden = !data.demo;
  $('#about').hidden = !data.demo;
  $('#gen').textContent = `${arr(data.parts).length} parts, made ${String(data.generated || '').slice(0, 16).replace('T', ' ')} UTC${data.version ? `, SourceCraft ${data.version}` : ''}`;
  if (!data.demo) document.title = `SourceCraft · ${data.name || data.org}`;
  $('#qty').oninput = () => route();
  $('#csv').onclick = () => current && download(`${data.org}-${current.name}.csv`, 'text/csv', csvOf(current));
  $('#json').onclick = () => current && download(`${data.org}-${current.name}.json`, 'application/json', JSON.stringify(filtered(current), null, 2));
  window.onhashchange = route;
  route();
  await findEdit();
  if (canEdit) route();
}

main();
