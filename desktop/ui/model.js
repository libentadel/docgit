'use strict';
const $ = (s) => document.querySelector(s),
  $$ = (s) => [...document.querySelectorAll(s)];
const app = $('#app'),
  modal = $('#modal'),
  root = document.documentElement;
const I = (name, n = 18) =>
  `<svg width="${n}" height="${n}" class="ico" aria-hidden="true"><use href="#i-${name}"/></svg>`;
const logo = `<svg width="32" height="32" class="logo" aria-hidden="true"><use href="#mark"/></svg><b class="word">DocGit</b>`;
const btn = (action, body, cls = '', hint = '', attr = '') =>
  `<button data-do="${action}" class="${cls}" ${hint ? 'title="' + hint + '" aria-label="' + hint + '"' : ''} ${attr}>${body}</button>`;
const tool = (action, icon, hint, cls = '') => btn(action, I(icon), 'tool ' + cls, hint);
function chooser() {
  return (
    '<div class="templateList">' +
    templates
      .map((t, i) =>
        btn(
          'layout:' + t,
          `<span class="swatchView thumb${i}"><i></i><i></i><i></i></span><span><b>${t}</b><small>${['Keep the list, page and decision together.', 'Read a full page with notes in the margin.', 'Work through changes in a compact table.'][i]}</small></span>${I(layout === t ? 'check' : 'chevron-right', 18)}`,
          layout === t ? 'on' : '',
        ),
      )
      .join('') +
    '</div>'
  );
}
function zoomTools() {
  return `<div class="zoom">${btn('minus', I('minus', 16), 'tool', 'Smaller type', zoom <= 80 ? 'disabled' : '')}${btn('zoomreset', zoom + '%', 'mono', 'Reset type size')}${btn('plus', I('plus', 16), 'tool', 'Larger type', zoom >= 145 ? 'disabled' : '')}</div>`;
}
function tourArt(step) {
  return `<div class="tutorialArt phase${step}"><div class="orbit"></div><div class="orbit alt"></div>
 ${[0, 1, 2].map((j) => `<div class="sheet sheet${j}"><span class="minihead">${I('file-text', 13)} <i></i></span><strong>Bale Mountains</strong><div class="smallprint"></div><i></i><i></i><i></i><i></i></div>`).join('')}
 <div class="seal">${I(['layers', 'git-branch', 'check-check'][step], 28)}</div>
 </div>`;
}

const esc = (value) =>
  String(value ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
const count = (n, unit) => n + ' ' + unit + (n === 1 ? '' : 's');
const pad = (n) => String(n).padStart(2, '0');
const stem = (name) => name.replace(/\.docx$/i, '');
const shorten = (s, n = 30) => (s.length > n ? s.slice(0, n - 1) + '…' : s);
const templates = ['Studio', 'Margin', 'Ledger'],
  tones = ['ink', 'forest', 'clay'];
const versions = ['base', 'left', 'right', 'draft'];
const starts = ['Original', 'Return A', 'Return B'];
const accent = (k) => ({ left: 'a', right: 'b', base: 'base', combined: 'combined', draft: 'draft' })[k];
const media = matchMedia('(prefers-color-scheme:dark)');
const settings = { theme: 'auto', tone: 'ink', layout: 'Studio', zoom: 100, compact: false, reduce: false };
let zoom = 100,
  layout = 'Studio',
  view = 'home',
  vault = '',
  recent = '',
  demo = false,
  historyRows = [],
  doc = 0;
let ids = {},
  report = null,
  rows = [],
  answers = [],
  undoStack = [],
  current = 0,
  pick = null,
  filter = 'all',
  focusMode = false;
let past = 'left',
  pair = ['base', 'left'],
  tour = 0,
  desktop,
  waiting = null,
  busy = false,
  timer;
const reviewing = () => ['review', 'compare', 'history'].includes(view);
const rev = (n) => historyRows.find((r) => r.revision === n);
const titleFor = (n) => rev(n)?.label || 'Untitled';
const saved = () => answers.filter(Boolean).length;
const blocked = () => Boolean(report?.draft_blocked);
const conflict = (r) => ['conflict', 'ambiguous'].includes(r.kind) && !r.combined;
const visible = () =>
  rows
    .map((_, i) => i)
    .filter((i) => filter === 'all' || (filter === 'open' ? !answers[i] : conflict(rows[i])));
const sides = (r) => (r.combined ? ['base', 'left', 'right', 'combined'] : ['base', 'left', 'right']);
const suggest = (r) =>
  !r ? null : r.combined ? 'combined' : conflict(r) ? null : r.kind === 'right' ? 'right' : 'left';
const cuts = () => rows.filter(conflict).length;
const demoTitles = [
  'Survey schedule',
  'Walking routes',
  'Monitoring period',
  'Habitat notes',
  'Transport budget',
  'Data handover',
];
const sideName = (k) => {
  if (k === 'combined') return 'Combined';
  if (k === 'draft') return 'Your draft';
  if (k === 'base') return 'Original';
  const label = stem(titleFor(ids[k]));
  const other = k === 'left' ? 'right' : 'left';
  return (
    (ids[k] === ids.base ? 'Original' : shorten(label, 24)) +
    (ids[k] === ids.base || label === stem(titleFor(ids[other])) ? ' · ' + (k === 'left' ? 'A' : 'B') : '')
  );
};
const av = (k) =>
  `<span class="avatar ${accent(k)}">${k === 'left' ? 'A' : k === 'right' ? 'B' : I('file-text', 15)}</span>`;
function rowTitle(r, i) {
  if (demo && r.base_start === 4 + i * 2 && demoTitles[i]) return demoTitles[i];
  if (r.table) return `Table ${r.table} · R${r.row} C${r.column}`;
  if (r.styles) return 'Style · ¶ ' + r.base_start;
  if (r.image) return 'Image · ' + shorten(r.image.split('/').pop(), 21);
  if (r.links) return 'Web links';
  if (!r.base.length) return 'Insert before ¶ ' + r.base_start;
  return 'Paragraph ' + r.base_start + (r.base.length > 1 ? '–' + (r.base_start + r.base.length - 1) : '');
}
function rowNote(r) {
  if (r.move_group) return 'Linked move ' + r.move_group + '. This choice applies to every linked passage.';
  if (r.styles) return 'Choose the full paragraph styling. Review the listed properties before applying.';
  if (r.links) return 'Choose all web destinations together. Check each address before use.';
  if (r.image) return 'Check the source files. This choice affects every use of ' + r.image + '.';
  if (r.combined) return 'The two edits affect different words. You can keep both.';
  if (r.kind === 'ambiguous')
    return 'Repeated passages make alignment uncertain. Inspect the source documents.';
  if (conflict(r)) return 'Both copies changed this passage. Choose one version to keep.';
  return r.kind === 'both'
    ? 'Both copies propose the same text.'
    : 'This ' + (r.table ? 'cell' : 'passage') + ' changed in ' + sideName(r.kind) + '.';
}
function colors() {
  root.dataset.theme = settings.theme === 'auto' ? (media.matches ? 'dark' : 'light') : settings.theme;
  root.dataset.tone = settings.tone;
  root.dataset.layout = layout;
  root.classList.toggle('compact', settings.compact);
  root.classList.toggle('still', settings.reduce);
}
function say(text) {
  const m = $('#message');
  m.textContent = text;
  m.classList.add('show');
  clearTimeout(timer);
  timer = setTimeout(() => m.classList.remove('show'), 3800);
}
function readSetting(key) {
  return new Promise((resolve) => desktop.load(key, (s) => resolve(s)));
}
function storeSetting(key, data) {
  desktop.save(key, JSON.stringify(data), (ok) => {
    if (!ok) say('Could not save progress locally. Keep this window open.');
  });
}
function persist() {
  settings.zoom = zoom;
  settings.layout = layout;
  storeSetting('preferences', settings);
}
function progress() {
  if (!demo && !blocked()) storeSetting('choices/' + report.review_id, { answers, current });
}
function decode(s) {
  try {
    return JSON.parse(s) || {};
  } catch {
    return {};
  }
}
function call(action, args = {}) {
  return new Promise((resolve, reject) => {
    if (waiting) return reject(new Error('Another operation is in progress.'));
    waiting = { resolve, reject };
    desktop.run(action, args);
  });
}
const cancelled = Symbol('cancelled');
async function task(message, fn) {
  if (busy) return;
  busy = true;
  const shade = $('#busy');
  shade.hidden = false;
  shade.textContent = message;
  app.inert = true;
  try {
    await fn();
  } catch (error) {
    if (error !== cancelled)
      dialog('Could not finish', esc(error.message || error), '', btn('close', 'Close', 'solid'));
  } finally {
    busy = false;
    app.inert = false;
    shade.hidden = true;
  }
}
function bucket(r) {
  return r.table
    ? 'Table cell'
    : r.image
      ? 'Image'
      : r.links
        ? 'Links'
        : r.styles
          ? 'Formatting'
          : r.move_group
            ? 'Move'
            : 'Body text';
}
async function loadReview(selection) {
  const result = JSON.parse(await call('review', selection));
  const changes = [
    ...result.changes,
    ...result.table_changes.filter((c) => c.table),
    ...result.style_changes,
    ...result.image_changes,
    ...result.link_changes,
  ];
  const old = demo || result.draft_blocked ? {} : decode(await readSetting('choices/' + result.review_id));
  const valid =
    Array.isArray(old.answers) &&
    old.answers.length === changes.length &&
    changes.every((r, i) => old.answers[i] === null || sides(r).includes(old.answers[i]));
  releasePictures();
  ids = selection;
  report = result;
  rows = changes;
  answers = valid ? old.answers : rows.map(() => null);
  current = valid && Number.isInteger(old.current) && rows[old.current] ? old.current : 0;
  pick = answers[current] || suggest(rows[current]);
  undoStack = [];
  filter = 'all';
  focusMode = false;
  past = 'left';
  pair = ['base', 'left'];
  view = 'review';
  render();
  if (current) locate(false);
}
async function refresh(preferred = doc) {
  historyRows = JSON.parse(await call('history'));
  doc = rev(preferred)?.document || historyRows.at(-1)?.document || 0;
}
async function openVault(kind) {
  const path = await call(kind);
  releasePictures();
  vault = path;
  demo = kind === 'sample';
  if (!demo) recent = path;
  view = 'library';
  historyRows = [];
  doc = 0;
  report = null;
  rows = [];
  answers = [];
  ids = {};
  render();
  if (demo) {
    const list = JSON.parse(await call('history'));
    const labels = ['Bale Mountains.docx', 'Mekdes T.', 'Daniel A.'];
    for (let i = list.length; i < 3; i++) {
      await call('capture', { side: versions[i], parent: i ? 1 : 0, label: labels[i] });
    }
  }
  await refresh();
  render();
  if (demo) await loadReview({ base: 1, left: 2, right: 3 });
}
function applyDecision() {
  if (!pick || blocked() || !rows.length) return;
  const group = rows[current].move_group;
  const updates = [];
  rows.forEach((r, i) => {
    if (i === current || (group && group === r.move_group)) {
      updates.push([i, answers[i]]);
      answers[i] = pick;
    }
  });
  undoStack.push({ current, updates });
  const pending = visible().filter((i) => !answers[i]);
  let next = pending.find((i) => i > current) ?? pending[0];
  if (next === undefined) {
    filter = 'all';
    next = answers.findIndex((x) => !x);
  }
  if (next === -1) {
    render(true);
    progress();
    dialog(
      'Review complete',
      'Every change has a decision. Read the result before exporting a separate DOCX.',
      '',
      btn('close', 'Check choices', 'quiet') +
        btn('preview', 'Preview draft' + I('arrow-right', 16), 'solid'),
    );
  } else {
    go(next);
    progress();
    say(group ? 'Linked passages updated · Ctrl Z to undo' : 'Choice applied · Ctrl Z to undo');
  }
}
function undo() {
  const last = undoStack.pop();
  if (!last) return;
  for (const [i, answer] of last.updates) answers[i] = answer;
  filter = 'all';
  view = 'review';
  go(last.current);
  progress();
  say('Decision undone');
}
