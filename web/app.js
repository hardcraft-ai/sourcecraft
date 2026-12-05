// SPDX-License-Identifier: Apache-2.0
// The SourceCraft pages: one bundle (data/catalogue.json) shown as tables that can be filtered,
// sorted and taken out as CSV or JSON. The problems come first: the Watch page lists the parts that
// may be lost or cannot be had, with the projects that need them.

const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const arr = (v) => (Array.isArray(v) ? v : []);

let data = null;
let sort = { view: '', key: '', up: false };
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
  const ok = arr(part.sources).filter((s) => (s.stock || 0) >= qty).map((s) => ({ s, p: unitPrice(s, qty) })).filter((x) => x.p != null);
  ok.sort((a, b) => inHome(a.p, a.s.currency) - inHome(b.p, b.s.currency));
  return ok[0] || null;
}

const money = (v, cur) => (v == null ? '' : `${v >= 1 ? v.toFixed(2) : v.toFixed(4)} ${cur || ''}`.trim());
const lifeWord = (l) => String(l || '').toLowerCase();
const BAD_LIFE = ['obsolete', 'discontinued', 'last time buy', 'last-time-buy', 'not recommended for new designs', 'nrnd'];

function openNeeds() {
  const done = new Set(arr(data.orders).filter((o) => /^(received|saatu|cancelled|peruttu)$/i.test(o.state || '')).map((o) => o.id));
  return arr(data.needs).filter((n) => !done.has(n.order));
}

// What to say about a part: [level, text], the worst first.
function problems(part, qty, needs) {
  const out = [];
  const life = lifeWord(part.lifecycle || part.facts?.lifecycle);
  if (BAD_LIFE.some((w) => life.includes(w))) out.push([life.includes('obsolete') || life.includes('discontinued') ? 'bad' : 'warn', part.lifecycle || part.facts?.lifecycle]);
  const sources = arr(part.sources);
  const stocked = sources.filter((s) => (s.stock || 0) > 0);
  const want = needs.reduce((t, n) => t + (n.qty || 0), 0);
  const short = want - (part.on_shelf || 0);
  if (short > 0) {
    const can = stocked.some((s) => s.stock >= short);
    out.push([can ? 'warn' : 'bad', `short ${short} for ${[...new Set(needs.map((n) => n.project))].join(', ')}${can ? '' : ', no seller has them'}`]);
  }
  if (sources.length && !sources.some((s) => (s.stock || 0) >= qty)) out.push(['warn', `no seller has ${qty}`]);
  if (sources.length && stocked.length <= 1 && !arr(part.alternates).length) out.push(['info', stocked.length ? 'single source' : 'no source in stock']);
  if (!sources.length) out.push(['info', 'no seller known']);
  const rank = { bad: 0, warn: 1, info: 2 };
  return out.sort((a, b) => rank[a[0]] - rank[b[0]]);
}

const tag = ([lvl, t]) => `<span class="tag ${lvl}">${esc(t)}</span>`;

// ---------------------------------------------------------------- views

function qtyNow() {
  return Math.max(1, Number($('#qty').value) || 1);
}

function needsByPart() {
  const m = new Map();
  for (const n of openNeeds()) if (n.part) m.set(n.part, [...(m.get(n.part) || []), n]);
  return m;
}

function partColumns(qty, byPart) {
  return [
    { key: 'id', label: 'Part', get: (p) => p.id, html: (p) => `<a href="#part/${esc(p.id)}" class="mono">${esc(p.id)}</a>${p.preferred ? ' <span class="star" title="preferred">★</span>' : ''}` },
    { key: 'mpn', label: 'Number', get: (p) => p.mpn, html: (p) => `<span class="mono">${esc(p.mpn)}</span>` },
    { key: 'maker', label: 'Maker', get: (p) => p.maker, cls: 'hide-s' },
    { key: 'description', label: 'Description', get: (p) => p.description, html: (p) => `<div class="clip" title="${esc(p.description)}">${esc(p.description)}</div>`, cls: 'hide-s' },
    { key: 'package', label: 'Package', get: (p) => p.facts?.package?.name || p.package, html: (p) => (p.facts ? `${esc(p.facts.package?.name)} <span class="tag ok" title="checked against the datasheet">✓</span>` : esc(p.package)) },
    { key: 'best', label: `Best for ${qty}`, get: (p) => { const b = best(p, qty); return b ? inHome(b.p, b.s.currency) : Infinity; }, html: (p) => { const b = best(p, qty); return b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : '<span class="muted">none in stock</span>'; }, csv: (p) => { const b = best(p, qty); return b ? `${b.p} ${b.s.currency} ${b.s.seller} ${b.s.code}` : ''; }, cls: 'num' },
    { key: 'on_shelf', label: 'Shelf', get: (p) => p.on_shelf || 0, cls: 'num' },
    { key: 'problems', label: 'Notes', get: (p) => problems(p, qty, byPart.get(p.id) || []).length, html: (p) => problems(p, qty, byPart.get(p.id) || []).map(tag).join(''), csv: (p) => problems(p, qty, byPart.get(p.id) || []).map((x) => x[1]).join('; ') },
  ];
}

function viewParts() {
  const qty = qtyNow();
  const byPart = needsByPart();
  return { name: 'parts', columns: partColumns(qty, byPart), rows: arr(data.parts) };
}

function viewWatch() {
  const qty = qtyNow();
  const byPart = needsByPart();
  // Only what matters: parts a project needs and the preferred ones. Old parts on the shelf that
  // nobody needs may well be obsolete; that is no risk to anyone.
  const rows = arr(data.parts).filter((p) => (byPart.has(p.id) || p.preferred) && problems(p, qty, byPart.get(p.id) || []).some((x) => x[0] !== 'info'));
  const cols = partColumns(qty, byPart);
  cols.splice(3, 1, { key: 'projects', label: 'Needed by', get: (p) => [...new Set((byPart.get(p.id) || []).map((n) => n.project))].join(', ') });
  const sev = (p) => { const w = problems(p, qty, byPart.get(p.id) || [])[0]; return w ? { bad: 0, warn: 1, info: 2 }[w[0]] : 3; };
  rows.sort((a, b) => sev(a) - sev(b));
  return { name: 'watch', columns: cols, rows, intro: 'Parts that projects need, and preferred parts, that may be lost or cannot be had: end of life, not enough stock anywhere, short on the shelf for what the projects need. The worst first.' };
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
      { key: 'best', label: 'Best offer', get: (n) => { const p = parts.get(n.part); return (p && best(p, n.qty || 1)?.p) ?? Infinity; }, html: (n) => { const p = parts.get(n.part); const b = p && best(p, n.qty || 1); return b ? `${esc(money(b.p, b.s.currency))} <span class="muted">${esc(b.s.seller)}</span>` : ''; }, cls: 'num' },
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

function viewPart(id) {
  const p = arr(data.parts).find((x) => x.id === id);
  if (!p) return `<div class="empty">No part ${esc(id)}.</div>`;
  const qty = qtyNow();
  const needs = needsByPart().get(p.id) || [];
  const lots = arr(data.lots).filter((l) => l.part === p.id && (l.left || 0) > 0);
  const src = arr(p.sources).map((s) => `<tr>
      <td>${esc(s.seller)}</td>
      <td class="mono">${s.url && /^https:\/\//.test(s.url) ? `<a href="${esc(s.url)}" rel="noopener">${esc(s.code)}</a>` : esc(s.code)}</td>
      <td class="num">${esc(s.stock ?? '')}</td><td class="num">${esc(s.moq ?? '')}</td>
      <td class="num">${esc(money(unitPrice(s, qty), s.currency))}</td>
      <td class="hide-s">${arr(s.breaks).map((b) => `${esc(b[0])}: ${esc(b[1])}`).join(' · ')}</td>
      <td class="muted hide-s">${esc(String(s.seen || '').slice(0, 10))}</td></tr>`).join('');
  return `<div class="card">
    <h2><span class="mono">${esc(p.mpn)}</span> ${p.preferred ? '<span class="star" title="preferred">★</span>' : ''}</h2>
    <div class="muted">${esc(p.id)} · ${esc(p.maker)}</div>
    <p>${esc(p.description)}</p>
    <div>${problems(p, qty, needs).map(tag).join('')}</div>
    <dl>
      ${p.package ? `<dt>Package (seller)</dt><dd>${esc(p.package)}</dd>` : ''}
      ${p.lifecycle ? `<dt>Lifecycle</dt><dd>${esc(p.lifecycle)}</dd>` : ''}
      ${p.datasheet && /^https?:\/\//.test(p.datasheet) ? `<dt>Datasheet</dt><dd><a href="${esc(p.datasheet)}" rel="noopener">${esc(p.datasheet)}</a></dd>` : ''}
      ${arr(p.alternates).length ? `<dt>Alternates</dt><dd class="mono">${arr(p.alternates).map(esc).join(', ')}</dd>` : ''}
      <dt>Shelf</dt><dd>${esc(p.on_shelf || 0)}${lots.length ? ` in ${lots.map((l) => `${esc(l.id)} <span class="mono">${esc(l.place || '?')}</span> (${esc(l.left)})`).join(', ')}` : ''}</dd>
      ${needs.length ? `<dt>Needed by</dt><dd>${needs.map((n) => `${esc(n.project)} ${esc(n.qty)}`).join(', ')}</dd>` : ''}
    </dl>
    ${p.facts ? factCard(p.facts) : '<p class="muted">Not checked against its datasheet yet: no public facts for this number.</p>'}
  </div>
  <div class="wide"><table><thead><tr><th>Seller</th><th>Code</th><th>Stock</th><th>Min</th><th>Each for ${qty}</th><th class="hide-s">Price breaks</th><th class="hide-s">Seen</th></tr></thead>
  <tbody>${src || '<tr><td colspan="7" class="muted">No seller known.</td></tr>'}</tbody></table></div>`;
}

function viewFact(mpn) {
  const f = arr(data.facts).find((x) => x.mpn === mpn);
  if (!f) return `<div class="empty">No facts for ${esc(mpn)}.</div>`;
  return `<div class="card"><h2 class="mono">${esc(f.mpn)}</h2><div class="muted">${esc(f.maker)}</div><p>${esc(f.description)}</p>${factCard(f)}</div>`;
}

// ---------------------------------------------------------------- tables

function filtered(t) {
  const q = $('#q').value.trim().toLowerCase();
  let rows = t.rows;
  if (q) rows = rows.filter((r) => t.columns.some((c) => String(c.get(r) ?? '').toLowerCase().includes(q)) || JSON.stringify(r).toLowerCase().includes(q));
  if (sort.view === t.name && sort.key) {
    const c = t.columns.find((x) => x.key === sort.key);
    if (c) {
      const k = (r) => c.get(r);
      rows = [...rows].sort((a, b) => {
        const x = k(a), y = k(b);
        const d = typeof x === 'number' && typeof y === 'number' ? x - y : String(x ?? '').localeCompare(String(y ?? ''), undefined, { numeric: true });
        return sort.up ? -d : d;
      });
    }
  }
  return rows;
}

function drawTable(t) {
  current = t;
  const rows = filtered(t);
  $('#count').textContent = `${rows.length} of ${t.rows.length}`;
  const head = t.columns.map((c) => `<th data-k="${c.key}" class="${c.cls || ''} ${sort.view === t.name && sort.key === c.key ? `sorted${sort.up ? ' up' : ''}` : ''}">${esc(c.label)}</th>`).join('');
  const shown = rows.slice(0, 2000);
  const body = shown.map((r) => `<tr>${t.columns.map((c) => `<td class="${c.cls || ''}">${c.html ? c.html(r) : esc(c.get(r))}</td>`).join('')}</tr>`).join('');
  $('#view').innerHTML = `${t.intro ? `<p class="muted">${esc(t.intro)}</p>` : ''}${rows.length ? `<div class="wide"><table><thead><tr>${head}</tr></thead><tbody>${body}</tbody></table></div>` : '<div class="empty">Nothing here.</div>'}`;
  for (const th of document.querySelectorAll('th[data-k]')) {
    th.onclick = () => {
      sort = { view: t.name, key: th.dataset.k, up: sort.view === t.name && sort.key === th.dataset.k ? !sort.up : false };
      drawTable(t);
    };
  }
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

// ---------------------------------------------------------------- routing

const VIEWS = { parts: viewParts, watch: viewWatch, stock: viewStock, needs: viewNeeds, facts: viewFacts };

function route() {
  const h = decodeURIComponent(location.hash.slice(1) || 'parts');
  const [name, arg] = h.split(/\/(.*)/s);
  for (const a of document.querySelectorAll('nav a')) a.classList.toggle('on', a.getAttribute('href') === `#${name}` || (name === 'part' && a.getAttribute('href') === '#parts') || (name === 'fact' && a.getAttribute('href') === '#facts'));
  const table = VIEWS[name];
  $('.bar').style.display = table ? '' : 'none';
  $('#qtyl').style.display = ['parts', 'watch'].includes(name) || name === 'part' ? '' : 'none';
  if (table) drawTable(table());
  else {
    current = null;
    $('#view').innerHTML = name === 'part' ? viewPart(arg) : name === 'fact' ? viewFact(arg) : '<div class="empty">Not here.</div>';
  }
  const w = viewWatch().rows.length;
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
  $('#gen').textContent = `${arr(data.parts).length} parts, made ${String(data.generated || '').slice(0, 16).replace('T', ' ')} UTC`;
  document.title = `SourceCraft · ${data.name || data.org}`;
  $('#q').oninput = () => current && drawTable(current);
  $('#qty').oninput = () => route();
  $('#csv').onclick = () => current && download(`${data.org}-${current.name}.csv`, 'text/csv', csvOf(current));
  $('#json').onclick = () => current && download(`${data.org}-${current.name}.json`, 'application/json', JSON.stringify(filtered(current), null, 2));
  window.onhashchange = route;
  route();
}

main();
