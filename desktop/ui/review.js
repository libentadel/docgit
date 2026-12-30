'use strict';

// All text that originated in a DOCX, vault or filename is escaped at the
// presentation boundary. The reader never follows links or loads attachments.
function styleText(properties) {
  const names = {
    pStyle: 'Style',
    jc: 'Alignment',
    b: 'Bold',
    i: 'Italic',
    u: 'Underline',
    sz: 'Half-points',
    rStyle: 'Run style',
    color: 'Color',
    highlight: 'Highlight',
    strike: 'Strike',
  };
  const desc = ([k, v]) => (names[k] || k) + (v ? ' · ' + v : '');
  return (
    properties
      .map((p) =>
        p.properties
          ? p.properties.map(desc).join(', ') + ' (bytes ' + p.utf8_bytes.join('–') + ')'
          : desc([p.property, p.value]),
      )
      .join('\n') || 'No explicit styling'
  );
}
function plain(r, k) {
  if (!r[k].length) return '<em class="absent">Absent</em>';
  return esc(r[k].join('\n')) || '<em class="absent">Empty paragraph</em>';
}
function picture(hash) {
  return report.context.media[hash]
    ? `<img class="docPicture" data-img="${hash}" alt="Embedded picture">`
    : '';
}
function releasePictures() {
  for (const source of Object.values(report?.context.media || {})) {
    if (source.startsWith('blob:')) URL.revokeObjectURL(source);
  }
}
function showPictures(container) {
  for (const img of container.querySelectorAll('img[data-img]')) {
    const media = report.context.media;
    const key = img.dataset.img,
      source = media[key];
    if (source.startsWith('data:')) {
      const [header, data] = source.split(',');
      const raw = atob(data);
      const bytes = new Uint8Array(raw.length);
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
      media[key] = URL.createObjectURL(new Blob([bytes], { type: header.slice(5, -7) }));
    }
    img.src = media[key];
  }
}
// A single changed sentence often sits inside a long paragraph. Trim only
// whole, unchanged sentences shared by every proposal in the same group.
function excerpt(r, k) {
  if (!r.words || r.styles || r.image || r.links || r[k].length !== 1) return wording(r, k);
  if (sides(r).some((side) => !r.words[side] && JSON.stringify(r[side]) !== JSON.stringify(r.base)))
    return wording(r, k);
  const diffs = Object.values(r.words);
  const first = Math.min(...diffs.map((d) => (d[0][0] === 'equal' ? d[0][1].length : 0)));
  const last = Math.min(...diffs.map((d) => (d.at(-1)[0] === 'equal' ? d.at(-1)[1].length : 0)));
  const text = r[k][0];
  const head = text.slice(0, first).match(/^.*[.?!。።]\s+/u)?.[0] || '';
  const tail = last ? text.slice(-last).match(/[.?!。።](\s+.*)$/u)?.[1] || '' : '';
  if (!head && !tail) return wording(r, k);
  const trim = (t) => t.slice(head.length, t.length - tail.length);
  const shortened = { ...r, base: r.base.map(trim), [k]: [trim(text)] };
  if (r.words[k]) {
    const runs = r.words[k].map((x) => x.slice());
    if (head) runs[0][1] = runs[0][1].slice(head.length);
    if (tail) runs.at(-1)[1] = runs.at(-1)[1].slice(0, -tail.length);
    shortened.words = { [k]: runs };
  }
  return wording(shortened, k);
}
function wording(r, k, against = 'base') {
  if (r.styles) return plain(r, k) + '<small class="property">' + esc(styleText(r.styles[k])) + '</small>';
  if (r.image) return picture(r[k][0]) + '<span class="digest">' + plain(r, k) + '</span>';
  if (k === against || !r[k].length) return plain(r, k);
  // When the other copy is unchanged, compare with the original's word runs.
  if (against !== 'base' && JSON.stringify(r[against]) === JSON.stringify(r.base)) against = 'base';
  if (k !== 'base' && JSON.stringify(r[k]) === JSON.stringify(r.base)) k = 'base';
  const side = k === 'base' ? against : k;
  const runs = r.words?.[side];
  if (!runs || (against !== 'base' && k !== 'base')) {
    return JSON.stringify(r[k]) === JSON.stringify(r[against])
      ? plain(r, k)
      : `<mark class="${accent(k)}">${plain(r, k)}</mark>`;
  }
  const insertion = k !== 'base';
  const filtered = runs.filter(([op]) => op !== (insertion ? 'delete' : 'insert'));
  return (
    filtered
      .map(([op, value]) => {
        if (op === 'equal') {
          return esc(value);
        }
        let cls = accent(k);
        if (k === 'combined')
          cls = r.words.left?.some(([cmd, t]) => cmd === 'insert' && t === value) ? 'a' : 'b';
        return `<mark class="${cls}">${esc(value)}</mark>`;
      })
      .join('') || plain(r, k)
  );
}
function selection(i, source) {
  if (source === 'live') return (i === current && pick) || answers[i] || suggest(rows[i]) || 'base';
  return source === 'draft' ? answers[i] || 'base' : source;
}
function para(i, source, interactive) {
  const r = rows[i],
    k = selection(i, source);
  const other =
    view === 'compare' && interactive
      ? selection(
          i,
          pair.find((x) => x !== source),
        )
      : 'base';
  let text = wording(r, k, other);
  if (!interactive && source === 'draft' && !r.image && !r.styles) text = plain(r, k);
  if (!interactive && source === 'draft' && !r[k].length) return '';
  if (source === 'live' && k === 'base' && !answers[i] && !(i === current && pick) && conflict(r)) {
    text = '<mark class="conf">' + plain(r, 'base') + '</mark>';
  }
  const extra = r.styles || r.image || r.links || r.table;
  const marker = interactive
    ? btn(
        'jump:' + i,
        answers[i] ? I('check', 14) : i + 1,
        'pin ' + (answers[i] ? 'pdone' : ''),
        'Review change ' + (i + 1),
      )
    : '';
  return `<div class="para ${interactive && current === i ? 'target' : ''}" ${interactive ? 'data-do="jump:' + i + '"' : ''}>
        ${marker}${extra ? '<small class="property">' + esc(rowTitle(r, i)) + '</small>' : ''}<span class="verbatim">${text}</span></div>`;
}
function paper(source = 'live', interactive = true) {
  const ctx = report.context;
  const body = new Map(),
    cells = new Map(),
    at = new Map();
  const parts = [],
    graphics = new Map();
  for (const draw of ctx.drawings)
    graphics.set(draw.paragraph, (graphics.get(draw.paragraph) || '') + picture(draw.hash));
  rows.forEach((r, i) => {
    if (r.table) cells.set([r.table, r.row, r.column].join('/'), i);
    else if (r.image || r.links) parts.push(i);
    else body.set(r.base_start - 1, i);
  });
  ctx.table_after.forEach((pos, t) => {
    if (!at.has(pos)) at.set(pos, []);
    at.get(pos).push(t);
  });
  const manual = report.table_changes.find((c) => !c.table);
  function table(t) {
    if (manual) return '<p class="property">Table layout needs manual review. See Review details.</p>';
    const lines = ctx.tables[t]
      .map((row, y) =>
        row
          .map((cell, x) => {
            const i = cells.get([t + 1, y + 1, x + 1].join('/'));
            return i === undefined
              ? `<div class="fixedCell"><small>R${y + 1} · C${x + 1}</small> ${esc(cell.join('\n'))}</div>`
              : para(i, source, interactive);
          })
          .join(''),
      )
      .join('');
    return `<section class="docTable"><h3>Table ${t + 1}</h3>${lines}</section>`;
  }
  let content = '';
  for (let n = 0; n <= ctx.body.length; ) {
    for (const t of at.get(n) || []) content += table(t);
    const i = body.get(n);
    if (i !== undefined) {
      content += para(i, source, interactive);
      if (rows[i].base.length) content += graphics.get(n) || '';
      if (rows[i].base.length) {
        n += rows[i].base.length;
        continue;
      }
    }
    if (n === ctx.body.length) break;
    const text = esc(ctx.body[n]);
    if (demo && n === 1) content += `<div class="subhead">${text}</div>`;
    else if (demo && n > 1 && n % 2 === 0) content += `<h3><span>${pad(n / 2)}</span>${text}</h3>`;
    else if (ctx.headings[n] === 'heading') content += '<h3>' + text + '</h3>';
    else if (ctx.headings[n] === 'title' || (n === 0 && text.length < 95 && text.trim()))
      content += '<h1>' + text + '</h1>';
    else content += '<div class="para verbatim">' + (text || '&nbsp;') + '</div>';
    content += graphics.get(n) || '';
    n++;
  }
  if (manual) {
    const side = versions.indexOf(source);
    const tables = manual.tables[side > 0 && side < 3 ? side : 0];
    content += '<h3>Tables · manual review</h3><pre>' + esc(JSON.stringify(tables, null, 2)) + '</pre>';
  }
  if (parts.length)
    content += '<h3>Document parts</h3>' + parts.map((i) => para(i, source, interactive)).join('');
  const heading = demo ? 'BALE &nbsp; / &nbsp; FIELD STUDIES' : esc(shorten(stem(titleFor(ids.base)), 31));
  return `<article class="paper" style="--scale:${zoom / 100}"><div class="running"><span>${heading}</span><span>${demo ? 'VOL. 04 · 2026' : 'READING VIEW'}</span></div>
        ${content || '<p class="empty">No body text detected.</p>'}
        <div class="running end"><span>${demo ? 'ETHIOPIA &nbsp; / &nbsp; OROMIA' : 'DOCGIT'}</span><span>${demo ? 'PRACTICE REPORT' : 'END OF REVIEW'}</span></div></article>`;
}
function steps() {
  return `<div class="step">${tool('prev', 'chevron-left', 'Previous change · K')}<span class="mono">${rows.length ? current + 1 : 0} / ${rows.length}</span>${tool('next', 'chevron-right', 'Next change · J')}</div>`;
}
function tabs() {
  return (
    '<div class="switcher">' +
    ['all', 'open', 'conflicts']
      .map((f, i) =>
        btn(
          'filter:' + f,
          ['All', 'Open', 'Conflicts ' + cuts()][i],
          filter === f ? 'on' : '',
          '',
          f === 'conflicts' && !cuts() ? 'disabled' : '',
        ),
      )
      .join('') +
    '</div>'
  );
}
function undoTool() {
  return btn(
    'undo',
    I('undo-2', 16),
    'tool',
    'Undo last decision · Ctrl Z',
    undoStack.length ? '' : 'disabled',
  );
}
function status(i) {
  const r = rows[i];
  if (answers[i]) return 'Kept · ' + esc(sideName(answers[i]));
  if (conflict(r)) return '<span class="amber">Needs a choice</span>';
  if (r.combined) return 'Two edits';
  return r.kind === 'both' ? 'Both copies' : esc(sideName(r.kind));
}
function queue() {
  const list = visible()
    .map((i) =>
      btn(
        'jump:' + i,
        `<span class="order">${answers[i] ? I('circle-check', 19) : pad(i + 1)}</span><span class="entry"><b>${esc(rowTitle(rows[i], i))}</b><small>${status(i)}</small></span>${!answers[i] && conflict(rows[i]) ? I('circle-alert', 16) : i === current ? I('chevron-right', 16) : ''}`,
        'qitem ' + (current === i ? 'selected ' : '') + (answers[i] ? 'decided' : ''),
        '',
        current === i ? 'aria-current="step"' : '',
      ),
    )
    .join('');
  const people = ['left', 'right']
    .map((k) => `<div class="person">${av(k)}<span>${esc(sideName(k))}</span><small>r${ids[k]}</small></div>`)
    .join('');
  const percent = Math.round((saved() / Math.max(1, rows.length)) * 100);
  return `<aside class="queue"><div class="qtop"><div class="row"><h2>Changes</h2>${undoTool()}</div>
        <div class="row tally"><span>${blocked() ? 'Read-only review' : saved() + ' of ' + rows.length + ' reviewed'}</span><b>${blocked() ? '' : percent + '%'}</b></div>
        <div class="progress"><i style="background:var(--accent);flex:${percent}"></i><i style="flex:${100 - percent}"></i></div>${tabs()}</div>
        <div class="qlist">${list || '<p class="empty">No matching changes.</p>'}</div>
        <div class="people"><div class="label">Returned copies</div>${people}</div></aside>`;
}
function decisionBottom() {
  if (!rows.length || blocked())
    return `<div class="decBottom">${btn('details', 'Review details', 'outlined wide')}</div>`;
  const label = answers[current]
    ? 'Update choice'
    : pick === 'combined'
      ? 'Keep both edits'
      : pick === 'base'
        ? 'Keep original'
        : 'Keep selection';
  return `<div class="decBottom">${btn('apply', label + I('arrow-right', 17), 'solid wide', '', pick ? '' : 'disabled')}
        ${layout === 'Ledger' && innerWidth > 920 ? btn('tocanvas', I('book-open', 16) + ' Read on page', 'wide skip') : btn('next', 'Skip for now', 'wide skip')}</div>`;
}
function options(r, small = false) {
  return sides(r)
    .map((k) => {
      const name = esc(sideName(k)),
        checked = pick === k;
      const content = small
        ? name + (checked ? I('check', 16) : '')
        : `<span class="optop">${k === 'combined' ? I('git-merge', 16) : av(k)}<b>${name}</b><span class="spacer"></span><span class="radio">${I('check', 13)}</span></span>
            <span class="quote verbatim">${excerpt(r, k)}</span>`;
      return btn(
        'pick:' + k,
        content,
        small ? (checked ? 'picked' : '') : 'option ' + (checked ? 'chosen ' : '') + accent(k),
        '',
        'aria-pressed="' + checked + '"',
      );
    })
    .join('');
}
function inspector(margin) {
  const r = rows[current];
  return `<aside class="inspect"><div class="decHeader">
        <div class="row"><span class="label">${margin ? 'In the margin' : 'Change ' + pad(current + 1)}</span>${steps()}</div>
        <h2>${esc(rowTitle(r, current))}</h2><p>${esc(rowNote(r))}</p>${blocked() ? '<p class="amber">Read only · ' + esc(report.draft_blocked) + '</p>' : ''}</div>
        <div class="optionlist">${options(r)}</div>${decisionBottom()}</aside>`;
}
function ledger() {
  const r = rows[current];
  const list = visible()
    .map((i) => {
      const c = rows[i],
        state = answers[i] ? 'Reviewed' : conflict(c) ? 'Conflict' : 'Open';
      return btn(
        'jump:' + i,
        `<span class="mono">${pad(i + 1)}</span><span class="topic"><b>${esc(rowTitle(c, i))}</b><small>${bucket(c)}</small></span>
            <span>${excerpt(c, 'base')}</span><span class="proposal">${['left', 'right'].map((k) => `<span>${av(k)} ${excerpt(c, k)}</span>`).join('')}</span>
            <span class="rowState ${answers[i] ? 'ok' : conflict(c) ? 'amber' : ''}">${I(answers[i] ? 'circle-check' : conflict(c) ? 'circle-alert' : 'circle-dot', 15)} ${state}</span>`,
        'ledgerGrid line ' + (i === current ? 'sel' : ''),
      );
    })
    .join('');
  return `<div class="workspace ledger"><div class="ledtop"><div class="row"><h2>Review log</h2>
        <span class="label">${blocked() ? 'Read only' : saved() + ' / ' + rows.length + ' done'}</span><div class="spacer"></div>${tabs()}${undoTool()}</div></div>
        <div class="ledgerBody"><div class="ledgerList"><div class="ledgerGrid legend"><span>No.</span><span>Passage</span><span>Original</span><span>Proposals</span><span>Review</span></div>
        ${list || '<p class="empty">No matching changes.</p>'}</div>
        <aside class="ledgerDec"><div class="row"><span class="label">${esc(rowTitle(r, current))}</span>${steps()}</div>
        <h2>In context</h2><div class="extract verbatim">${wording(r, pick || 'base')}</div>
        <p>${esc(blocked() ? report.draft_blocked : rowNote(r))}</p><div class="ledchoose"><h4>${blocked() ? 'Inspect copy' : 'Keep in draft'}</h4>${options(r, true)}</div>
        ${decisionBottom()}</aside></div></div>`;
}
function review() {
  if (layout === 'Ledger' && innerWidth > 920 && !focusMode && rows.length) return ledger();
  const margin = layout === 'Margin';
  const info = margin
    ? undoTool() + ' ' + saved() + ' of ' + rows.length + ' reviewed'
    : '<span class="tinyDot"></span>Proposed text';
  const empty = `<aside class="inspect"><div class="decHeader"><h2>No selectable edits</h2><p>${esc(report.draft_blocked || 'These copies may differ in layout or other parts. Check the review details and original files.')}</p></div>${decisionBottom()}</aside>`;
  return `<div class="workspace ${margin ? 'margin' : 'read'} ${focusMode ? 'focus' : ''}">${margin ? '' : queue()}
        <section class="desk"><div class="bar"><div class="row">${info}</div>${zoomTools()}${tool('focus', focusMode ? 'minimize-2' : 'maximize-2', 'Toggle focus · F')}</div>
        <div class="scroll pageScroll">${paper()}</div></section>${rows.length ? inspector(margin) : empty}</div>`;
}
function selectVersion(k, i) {
  return `<label class="source">${av(k)}<b>${esc(sideName(k))}</b>${I('chevron-down', 15)}
        <select aria-label="${i ? 'Right' : 'Left'} document" data-pair="${i}">${versions
          .filter((v) => v !== 'draft' || !blocked())
          .map((v) => `<option value="${v}" ${v === k ? 'selected' : ''}>${esc(sideName(v))}</option>`)
          .join('')}</select></label>`;
}
function compare() {
  return `<div class="workspace compare"><div class="pairtop">${selectVersion(pair[0], 0)}<div class="switchpair">${tool('swap', 'arrow-left-right', 'Swap documents')}</div>${selectVersion(pair[1], 1)}
        <div class="extras">${zoomTools()}<i class="vline"></i>${steps()}</div></div>
        <div class="panes">${pair.map((k, i) => `<div class="scroll paired pageScroll ${i ? 'after' : 'before'}">${paper(k)}</div>`).join('')}</div>
        <div class="pairfoot"><span>${I('link-2', 16)} Synced scrolling</span><div class="row">${rows.length ? '<b>' + esc(rowTitle(rows[current], current)) + '</b><i class="vline"></i><span>' + status(current) + '</span>' : 'No selectable changes'}</div>
        ${btn('view:review', 'Return to review' + I('arrow-right', 16), 'solid')}</div></div>`;
}

function historyView() {
  const branches = `<svg class="branches" viewBox="0 0 1000 160" preserveAspectRatio="none" aria-hidden="true"><g fill="none" stroke-width="2.5"><path class="lineA" d="M103 80H200C257 80 241 36 306 36H484"/><path class="lineB" d="M103 80H200C257 80 241 124 306 124H484"/><path class="lineA" stroke-dasharray="5 5" d="M484 36H670C735 36 714 80 779 80H887"/><path class="lineB" stroke-dasharray="5 5" d="M484 124H670C735 124 714 80 779 80H887"/></g></svg>`;

  const copy = rev(ids[past]),
    draft = past === 'draft';
  const nodes = versions
    .map((k) =>
      btn(
        'past:' + k,
        `<span class="nodeicon">${k === 'draft' ? I('git-merge', 20) : av(k)}</span><span><b>${esc(sideName(k))}</b>
        <small>${k === 'draft' ? (blocked() ? 'Read only' : saved() + ' reviewed') : 'r' + ids[k] + ' · ' + esc(rev(ids[k]).utc.slice(5, 10))}</small></span>`,
        'node ' + accent(k) + (past === k ? ' active' : ''),
        '',
        blocked() && k === 'draft' ? 'disabled' : '',
      ),
    )
    .join('');
  const facts = draft
    ? `<p>${saved()} of ${rows.length} choices applied. Open changes use the original wording. Export to a new file to keep a DOCX copy.</p>`
    : `<dl><dt>Captured · UTC</dt><dd>${esc(copy.utc)}</dd><dt>Parent</dt><dd>${copy.parent ? 'Revision ' + copy.parent : 'First capture'}</dd></dl>
        <div class="digest">SHA-256 · ${esc(copy.sha256)}</div>`;
  return `<div class="workspace trace"><div class="trhead"><div><span class="label">Current review</span><h2>Version history</h2></div>
        <div class="row badges">${new Set(Object.values(ids)).size} saved ${new Set(Object.values(ids)).size === 1 ? 'copy' : 'copies'}<i class="vline"></i>${btn('library', 'All revisions' + I('arrow-right', 15), 'quiet')}</div></div>
        <div class="mapbox">${branches}${nodes}</div><div class="trbody"><aside class="trinfo">
        <span class="label">${draft ? 'Working draft' : 'Revision ' + copy.revision}</span><h2>${esc(draft ? 'Your draft' : copy.label)}</h2>${facts}
        ${btn('pastcompare', I('columns-2', 16) + ' Compare copies', 'solid wide')}
        ${draft ? btn('preview', 'Preview draft', 'outlined wide') : btn('restore:' + copy.revision, I('copy', 16) + ' Restore a copy…', 'outlined wide')}</aside>
        <div class="desk"><div class="bar"><span class="row">${I('eye', 17)} ${esc(sideName(past))}</span>${zoomTools()}${tool('pastpreview', 'expand', 'View full page')}</div>
        <div class="scroll pageScroll">${paper(past, false)}</div></div></div></div>`;
}
function render(keep = false) {
  const positions = new Map();
  const selections = keep ? $$('.selectCopies select').map((e) => [e.id, e.value]) : [];
  if (!keep) $('#message').classList.remove('show');
  const scrollables = '.pageScroll,.qlist,.ledgerList,.inspect,.ledgerDec,.libraryList,.records';
  if (keep) $$(scrollables).forEach((el) => positions.set(el.className, el.scrollTop));
  const active = document.activeElement?.dataset.do;
  colors();
  root.classList.toggle('steady', keep);
  app.innerHTML = header() + { home, library, review, compare, history: historyView }[view]() + footer();
  if (selections.length && view === 'library') {
    $('.selection').innerHTML = selectionPanel(
      historyRows.filter((r) => r.document === doc),
      Number(selections[0][1]),
    );
    for (const [id, val] of selections) $('#' + id).value = val;
  }
  showPictures(app);
  if (keep && active) app.querySelector('[data-do="' + active + '"]')?.focus({ preventScroll: true });
  for (const el of $$(scrollables)) el.scrollTop = positions.get(el.className) || 0;
  if (view === 'compare') {
    let syncing = false;
    const panes = $$('.paired');
    panes.forEach(
      (el, i) =>
        (el.onscroll = () => {
          if (syncing) return;
          const other = panes[1 - i];
          syncing = true;
          other.scrollTop =
            (el.scrollTop / Math.max(1, el.scrollHeight - el.clientHeight)) *
            (other.scrollHeight - other.clientHeight);
          requestAnimationFrame(() => (syncing = false));
        }),
    );
  }
}
function locate(soft = true) {
  if (!reviewing() || view === 'history') return;
  $$('.pageScroll').forEach((el) => {
    const marker = el.querySelector('.target');
    if (!marker) return;
    const r = marker.getBoundingClientRect(),
      zone = el.getBoundingClientRect();
    if (r.top < zone.top + 20 || r.bottom > zone.bottom - 25) {
      const top = r.top - zone.top + el.scrollTop - el.clientHeight * 0.3;
      const animate = soft && !settings.reduce && !matchMedia('(prefers-reduced-motion: reduce)').matches;
      el.scrollTo({ top: Math.max(0, top), behavior: animate ? 'smooth' : 'instant' });
    }
  });
  $('.qitem.selected,.line.sel')?.scrollIntoView({ block: 'nearest' });
}
function go(index) {
  if (!rows[index]) return;
  current = index;
  pick = answers[current] || suggest(rows[current]);
  if (!visible().includes(current)) filter = 'all';
  render(true);
  locate();
  const panel = $('.inspect,.ledgerDec');
  if (panel) panel.scrollTop = 0;
}
function next(by = 1) {
  let list = visible();
  if (!list.length) {
    filter = 'all';
    list = visible();
  }
  if (list.length) go(list[(list.indexOf(current) + by + list.length) % list.length]);
}
function show(page) {
  view = page;
  focusMode = false;
  filter = 'all';
  render();
  if (current && reviewing()) locate(false);
}
