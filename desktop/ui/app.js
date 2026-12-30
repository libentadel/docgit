'use strict';
function header() {
  const inside = reviewing();
  const name = inside ? titleFor(doc) : view === 'library' ? vault.split('/').pop() : '';
  const tabs = inside
    ? ['review', 'compare', 'history']
        .map((v, i) =>
          btn(
            'view:' + v,
            I(['book-open', 'columns-2', 'history'][i], 17) + v[0].toUpperCase() + v.slice(1),
            'tab ' + (view === v ? 'active' : ''),
            '',
            view === v ? 'aria-current="page"' : '',
          ),
        )
        .join('')
    : '';
  let primary = '';
  if (inside)
    primary = blocked()
      ? btn(
          'details',
          I('circle-alert', 17) + '<span>Read only</span>',
          'outlined',
          'Review export restrictions',
        )
      : btn('preview', I('eye', 16) + '<span>Preview draft</span>', 'solid', 'Preview the draft and export');
  else if (view === 'library')
    primary = demo
      ? btn('home', 'Exit practice', 'outlined')
      : btn('capture:0', I('plus', 16) + ' New document', 'solid');
  else if (vault) primary = btn('library', I('library', 16) + ' Back to vault', 'outlined');
  return `<header><div class="identity">${btn('home', logo, 'brand', 'DocGit home')}
        ${name ? '<i class="vline"></i>' + btn(inside ? 'library' : 'home', I(inside ? 'file-text' : 'folder-open', 17) + '<span>' + esc(name) + '</span>' + I('chevron-down', 14), 'filename', inside ? 'Open vault library' : 'Switch vaults') : ''}</div>
        <nav>${tabs}</nav><div class="right">${inside ? tool('library', 'library', 'Vault library') : ''}
        ${tool('theme', root.dataset.theme === 'dark' ? 'sun' : 'moon', 'Switch theme · T')}${tool('settings', 'settings-2', 'Reading preferences')}${primary}</div></header>`;
}
function footer() {
  const inside = reviewing();
  return `<footer>${btn('welcome', I('book-open-check', 16) + ' Quick start', 'guide')}<i class="vline"></i>
        <span class="footstatus">${I('hard-drive', 15)} ${demo && view !== 'home' ? 'Temporary practice vault' : 'On this device'}</span>
        ${inside ? '<span class="centerlabel">' + btn('templates', I('layers', 15) + ' Layout · ' + layout + I('chevrons-up-down', 13), 'laybtn', 'Choose review layout') + '</span>' : ''}
        <span class="spacer"></span>${inside ? btn('details', I('info', 14) + ' Review details') + btn('keys', I('keyboard', 16) + ' Shortcuts') : btn('about', 'About DocGit')}</footer>`;
}
function home() {
  return `<div class="workspace home"><div class="start">
        <div class="introText"><span class="label">Document version control</span>
        <h1>Keep every<br>version in reach.</h1>
        <p>Save an original, compare returned copies and put the changes you choose into a new Word document.</p>
        <div class="row">${btn('new', I('plus', 18) + ' Create vault', 'solid')}${btn('open', I('folder-open', 18) + ' Open vault', 'outlined')}</div>
        ${recent ? btn('recent', I('history', 18) + '<span><small>Recent vault</small><b>' + esc(recent) + '</b></span>' + I('arrow-up-right', 17), 'resume') : ''}
        </div>
        <div class="example"><div class="running"><span>BALE &nbsp; / &nbsp; FIELD STUDIES</span><span>01</span></div>
        <div class="landscape" role="img" aria-label="Blue mountains beneath a red sun"></div>
        <h2>Bale Mountains</h2>
        <p>Two colleagues edited the same sentence. Try combining their suggestions in a practice vault.</p>
        ${btn('sample', 'Try the sample ' + I('arrow-right', 17), 'exampleLink')}</div>
        </div></div>`;
}
function library() {
  const docs = historyRows.filter((r) => !r.parent).reverse();
  const currentDoc = rev(doc);
  const revisions = historyRows.filter((r) => r.document === doc);
  const list = docs
    .map((r) =>
      btn(
        'document:' + r.revision,
        I('file-text', 18) +
          `<span class="entry"><b>${esc(r.label)}</b><small>${esc(r.utc.slice(0, 10))} · r${r.revision}</small></span>`,
        'qitem ' + (doc === r.revision ? 'selected' : ''),
      ),
    )
    .join('');
  const records = revisions
    .slice()
    .reverse()
    .map(
      (r) => `<div class="revision">
        <span class="mono">r${r.revision}</span><span class="entry"><b>${esc(r.label)}</b>
        <small>${r.parent ? 'From r' + r.parent : 'Original'} · ${esc(r.utc)} UTC</small></span>
        ${!demo ? btn('capture:' + r.revision, I('git-branch', 15) + ' Add copy', 'quiet', 'Capture a revision based on r' + r.revision) : ''}
        ${btn('restore:' + r.revision, I('download', 15) + ' Restore', 'outlined', 'Restore revision ' + r.revision + ' to a new file')}</div>`,
    )
    .join('');
  const central = currentDoc
    ? `<div class="docHeader"><div><span class="label">${count(revisions.length, 'revision')}</span>
        <h2>${esc(currentDoc.label)}</h2></div>${report && rev(ids.base)?.document === doc ? btn('resume', 'Resume review', 'outlined') : ''}</div>
        <div class="selection">${selectionPanel(revisions)}</div><div class="records">${records}</div>`
    : `<div class="newVault">${I('files', 42)}<h2>Save your first original</h2>
        <p>Choose a saved DOCX file. DocGit keeps an exact copy here. Use Add copy to store each reviewer’s version under the original.</p>${btn('capture:0', 'Choose original…', 'solid')}</div>`;
  return `<div class="workspace library"><aside><h2>Documents</h2>
        <div class="libraryList">${list || '<p class="empty">This vault is empty.</p>'}</div>
        <div class="actions">${
          btn('refresh', I('rotate-ccw', 16) + ' Refresh') +
          btn('verify', I('shield-check', 16) + ' Verify vault') +
          btn('backup', I('copy', 16) + ' Back up vault…') +
          btn('home', I('folder-open', 16) + ' Switch vault')
        }</div></aside>
        <div class="libBody">${central}</div></div>`;
}
function selectionPanel(revisions, base = doc) {
  const allowed = new Set([base]);
  for (const r of revisions) if (allowed.has(r.parent)) allowed.add(r.revision);
  const returns = revisions.filter((r) => allowed.has(r.revision) && r.revision !== base);
  const combo = (
    side,
    items,
    selected,
  ) => `<label>${side === 'base' ? 'Original' : side === 'left' ? 'Copy A' : 'Copy B'}
        <select id="${side}">${items.map((r) => `<option value="${r.revision}" ${selected === r.revision ? 'selected' : ''}>r${r.revision} · ${esc(r.label)}</option>`).join('')}</select></label>`;
  const choices = [...returns, rev(base)];
  return `<div class="selectCopies">${combo('base', revisions, base)}
        ${combo('left', choices, returns.at(-2)?.revision || returns.at(-1)?.revision || base)}
        ${combo('right', choices, returns.length >= 2 ? returns.at(-1).revision : base)}
        ${btn('reviewSelected', 'Review' + I('arrow-right', 16), 'solid', '', '' + (returns.length ? '' : 'disabled'))}</div>
        <p>${returns.length ? 'Select descendants of the original. To review a single copy, use the original for Copy B.' : 'Add a copy to this original, or choose an earlier original with saved copies.'}</p>`;
}
function dialog(title, desc = '', content = '', buttons = '', cls = '', art = '') {
  modal.className = cls;
  modal.innerHTML =
    art +
    tool('close', 'x', 'Close', 'close') +
    `<div class="dialogbody">${cls === 'intro' ? '<span class="label">Quick start &nbsp; / &nbsp; 0' + (tour + 1) + ' of 03</span>' : ''}
        <h2 id="modtitle">${title}</h2>${desc ? '<p>' + desc + '</p>' : ''}${content}
        ${buttons ? '<div class="modalFoot">' + buttons + '</div>' : ''}</div>`;
  showPictures(modal);
  if (!modal.open) modal.showModal();
  (modal.querySelector('input') || modal.querySelector('.solid') || modal.querySelector('.close'))?.focus({
    preventScroll: true,
  });
}
function preferences() {
  const buttons = (list, action, option, names, icons) =>
    '<div class="row modes">' +
    list.map((k, i) => btn(action + ':' + k, icons[i] + names[i], option === k ? 'on' : '')).join('') +
    '</div>';
  dialog(
    'Reading preferences',
    'Your settings are saved on this device.',
    `<div class="prefs"><h4>Appearance</h4>${buttons(
      ['auto', 'light', 'dark'],
      'mode',
      settings.theme,
      ['System', 'Light', 'Dark'],
      ['monitor', 'sun', 'moon'].map((x) => I(x, 17)),
    )}
        <h4>Accent</h4>${buttons(
          tones,
          'tone',
          settings.tone,
          ['Ink', 'Pine', 'Clay'],
          ['#3453df', '#067769', '#b43f26'].map(
            (x) => '<span class="swatch" style="background:' + x + '"></span>',
          ),
        )}
        <div class="prefrow">Document type size ${zoomTools()}</div>${[
          ['compact', 'Compact change list'],
          ['reduce', 'Reduce motion'],
        ]
          .map(([k, t]) =>
            btn(
              k,
              t + '<span class="toggle"></span>',
              'prefrow ' + (settings[k] ? 'on' : ''),
              '',
              'aria-pressed="' + settings[k] + '"',
            ),
          )
          .join('')}</div>`,
    btn('close', 'Done', 'solid'),
    'preferences',
  );
}
function guide(i) {
  tour = i;
  const [title, text] = [
    [
      'Start with an original',
      'Create a vault in a private folder. Choose New document to save the DOCX you sent out. Keep an independent backup of your vault.',
    ],
    [
      'Add the returned copies',
      'Choose Add copy on the original for each return. Select the original and two copies, then choose Review. For one return, use the original again for Copy B.',
    ],
    [
      'Keep the edits you want',
      'Select a proposal to see it on the page. Apply your choices, then use Preview draft to export a separate DOCX. Your originals stay intact.',
    ],
  ][tour];
  dialog(
    title,
    text,
    `<div class="introfoot"><span class="dots">${[0, 1, 2].map((n) => btn('guide:' + n, '', i === n ? 'here' : '', 'Step ' + (n + 1))).join('')}</span>
        ${i ? btn('guide:' + (i - 1), 'Back', 'quiet') : btn('close', 'Skip guide', 'quiet')}
        ${i < 2 ? btn('guide:' + (i + 1), 'Next' + I('arrow-right', 16), 'solid') : btn(reviewing() ? 'close' : 'sample', reviewing() ? 'Continue' : 'Try the sample', 'solid')}</div>`,
    '',
    'intro',
    tourArt(i),
  );
}
function details() {
  const sections = [
    ['Package changes', report.changed_parts],
    ['Possible moves', report.possible_moves],
    ['Manual table review', report.table_changes.filter((c) => !c.table)],
    ['Comments, images and table spans', report.annotations],
    ['Direct formatting', report.formatting],
    ['Tracked changes', report.tracked_changes],
  ];
  const panels = sections
    .filter(([, info]) => info && (!Array.isArray(info) || info.length))
    .map(
      ([name, info]) =>
        `<details><summary>${name}</summary><pre>${esc(JSON.stringify(info, null, 2))}</pre></details>`,
    )
    .join('');
  dialog(
    'Review details',
    esc(report.warning),
    `<p>${
      blocked()
        ? '<strong>Read only · ' + esc(report.draft_blocked) + '</strong>'
        : 'Check formatting, images and page layout in your editor. ' +
          (demo ? 'The practice files are temporary.' : 'Applied choices are saved on this device.')
    }</p>${panels}`,
    (saved() ? btn('reset', 'Reset decisions', 'quiet') : '') + btn('close', 'Done', 'solid'),
    'detailsPanel',
  );
}
function preview(source = 'draft') {
  const draft = source === 'draft',
    remaining = rows.length - saved();
  const note = remaining
    ? count(remaining, 'open change') + ' · Original wording retained.'
    : 'All changes reviewed.';
  const canExport = draft && !blocked() && !remaining && rows.length;
  const controls = canExport
    ? btn('export', I('download', 16) + ' Export DOCX…', 'solid')
    : btn('close', 'Back', 'outlined');
  dialog(
    draft ? 'Draft preview' : esc(sideName(source)),
    (draft ? note : 'Saved revision ' + ids[source]) + ' Simplified layout.',
    `<div class="previewScroll">${paper(source, false)}</div><div class="exportBar"><span>Check layout in your editor.</span>${controls}</div>`,
    '',
    'full',
  );
}
function capturePrompt(parent) {
  dialog(
    parent ? 'Add a returned copy' : 'Capture an original',
    parent
      ? 'Based on r' + parent + ' · ' + esc(titleFor(parent))
      : 'Choose a saved Word document up to 32 MiB. Your source file stays untouched.',
    '<label class="caption">Revision label <small>Optional</small><input id="label" maxlength="120" placeholder="Use filename"></label>',
    btn('close', 'Cancel', 'quiet') + btn('choose:' + parent, 'Choose DOCX…', 'solid'),
  );
}

async function action(command) {
  if (busy) return;
  const [op, value] = command.split(':');
  const num = Number(value);
  switch (op) {
    case 'home':
    case 'library':
      show(op);
      break;
    case 'new':
    case 'open':
    case 'recent':
    case 'sample':
      modal.close();
      await task(op === 'sample' ? 'Preparing practice documents…' : 'Opening vault…', () => openVault(op));
      break;
    case 'document':
      doc = num;
      render();
      break;
    case 'refresh':
      await task('Refreshing…', async () => {
        await refresh();
        render();
      });
      break;
    case 'capture':
      capturePrompt(num);
      break;
    case 'choose': {
      const label = $('#label').value;
      modal.close();
      await task('Saving a revision…', async () => {
        const id = Number(await call('capture', { label, parent: num }));
        const existing = Boolean(rev(id));
        await refresh(id);
        render();
        say((existing ? 'Identical copy already saved as r' : 'Saved revision r') + id);
      });
      break;
    }
    case 'reviewSelected': {
      const selected = Object.fromEntries(
        ['base', 'left', 'right'].map((k) => [k, Number($('#' + k).value)]),
      );
      await task('Comparing copies…', () => loadReview(selected));
      break;
    }
    case 'verify':
      await task('Verifying vault…', async () => {
        const message = await call('verify'),
          info = JSON.parse(await call('stats'));
        dialog(
          'Vault verified',
          esc(message),
          `<dl><dt>Revisions</dt><dd>${info.revisions}</dd><dt>Vault size</dt>
                <dd>${(info.database_bytes / 1048576).toFixed(2)} MiB</dd><dt>Schema</dt><dd>${info.schema}</dd></dl>`,
          btn('close', 'Done', 'solid'),
        );
      });
      break;
    case 'backup':
    case 'restore':
    case 'export': {
      const isExport = op === 'export';
      if (isExport && (blocked() || saved() !== rows.length || !rows.length)) return;
      const request = isExport
        ? { ...ids, decisions: { review_id: report.review_id, choices: answers }, name: stem(titleFor(doc)) }
        : op === 'restore'
          ? { revision: num, name: stem(titleFor(num)) }
          : {};
      modal.close();
      await task(
        isExport
          ? 'Validating and exporting draft…'
          : op === 'backup'
            ? 'Verifying backup…'
            : 'Restoring copy…',
        async () => {
          const path = await call(isExport ? 'draft' : op, request);
          const title = isExport ? 'Draft exported' : op === 'backup' ? 'Backup complete' : 'Copy restored';
          dialog(
            title,
            'Saved separately. Your original files are unchanged.',
            '<div class="restoreline">' + I('circle-check') + esc(path) + '</div>',
            btn('close', 'Done', 'solid'),
          );
        },
      );
      break;
    }
    case 'close':
      modal.close();
      break;
    case 'guide':
      guide(num);
      break;
    case 'welcome':
      guide(0);
      break;
    case 'about':
      dialog(
        'DocGit',
        'Local version control for Word documents. Vaults and backups are unencrypted. Choose private folders and use trusted DOCX files.',
        '<p>The app stores your last vault location, preferences and review choices on this device. Practice documents are temporary.</p>',
        btn('close', 'Done', 'solid'),
      );
      break;
    case 'templates':
      dialog('Review layouts', 'Switch layouts without losing your place or decisions.', chooser());
      break;
    case 'tocanvas':
    case 'layout':
      layout = op === 'tocanvas' ? 'Margin' : value;
      settings.tone = tones[templates.indexOf(layout)];
      modal.close();
      show('review');
      persist();
      break;
    case 'settings':
      preferences();
      break;
    case 'mode':
    case 'tone':
    case 'reduce':
    case 'compact':
    case 'theme':
    case 'plus':
    case 'minus':
    case 'zoomreset':
      if (op === 'mode') settings.theme = value;
      if (op === 'tone') settings.tone = value;
      if (op === 'reduce' || op === 'compact') settings[op] = !settings[op];
      if (op === 'theme') settings.theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
      if (op === 'plus' || op === 'minus' || op === 'zoomreset')
        zoom = op === 'zoomreset' ? 100 : Math.max(80, Math.min(145, zoom + (op === 'plus' ? 5 : -5)));
      render(true);
      persist();
      if (modal.open) preferences();
      else if (current) locate(false);
      break;
    case 'details':
      details();
      break;
    case 'keys':
      dialog(
        'Keyboard shortcuts',
        '',
        '<dl>' +
          [
            ['Next / previous', 'J / K'],
            ['Select proposal', '1 – 4'],
            ['Apply choice', 'Enter'],
            ['Undo decision', 'Ctrl or ⌘ Z'],
            ['Focus', 'F'],
            ['Switch theme', 'T'],
            ['Shortcuts', '?'],
            ['Close', 'Esc'],
          ]
            .map(([k, v]) => '<dt>' + k + '</dt><dd><kbd>' + v + '</kbd></dd>')
            .join('') +
          '</dl>',
      );
      break;
    case 'reset':
      dialog(
        'Reset this review?',
        'Clear saved choices for these copies. Files and revisions are unaffected.',
        '',
        btn('close', 'Cancel', 'quiet') + btn('clear', 'Reset choices', 'solid'),
      );
      break;
    case 'clear':
      modal.close();
      answers = rows.map(() => null);
      undoStack = [];
      filter = 'all';
      view = 'review';
      focusMode = false;
      go(0);
      progress();
      break;
    case 'undo':
      undo();
      break;
    case 'resume':
      show('review');
      break;
    case 'view':
      show(value);
      break;
    case 'preview':
      preview();
      break;
    case 'pastpreview':
      preview(past);
      break;
    case 'past':
      past = value;
      render();
      break;
    case 'pastcompare':
      pair = ['base', past === 'base' ? 'left' : past];
      show('compare');
      break;
    case 'swap':
      pair.reverse();
      render(true);
      break;
    case 'jump':
      go(num);
      break;
    case 'pick':
      pick = value;
      render(true);
      locate();
      break;
    case 'focus':
      focusMode = !focusMode;
      render(true);
      locate(false);
      break;
    case 'prev':
      next(-1);
      break;
    case 'next':
      next();
      break;
    case 'filter':
      filter = value;
      if (visible().length) go(visible().includes(current) ? current : visible()[0]);
      else render(true);
      break;
    case 'apply':
      applyDecision();
      break;
  }
}
document.addEventListener('click', (event) => {
  const target = event.target.closest('[data-do]');
  if (target && !target.disabled) action(target.dataset.do);
});
document.addEventListener('change', (event) => {
  const input = event.target;
  if (input.id === 'base') {
    $('.selection').innerHTML = selectionPanel(
      historyRows.filter((r) => r.document === doc),
      Number(input.value),
    );
  } else if (input.dataset.pair !== undefined) {
    const i = Number(input.dataset.pair);
    if (pair[1 - i] === input.value) pair[1 - i] = pair[i];
    pair[i] = input.value;
    render(true);
  }
});
document.addEventListener('keydown', (e) => {
  if (busy || modal.open || e.target.matches('input,select,textarea') || e.altKey) return;
  const k = e.key.toLowerCase();
  if (e.ctrlKey || e.metaKey) {
    if (k === 'z' && reviewing()) {
      e.preventDefault();
      undo();
    }
    return;
  }
  if (k === 't') action('theme');
  if (!reviewing()) return;
  if (k === '?') action('keys');
  if (view === 'history') return;
  if (k === 'j' || k === 'k') {
    e.preventDefault();
    next(k === 'j' ? 1 : -1);
  }
  if (view !== 'review') return;
  if (k === 'f' || (k === 'escape' && focusMode)) action('focus');
  if (!rows[current]) return;
  if (/^[1-4]$/.test(k)) {
    const side = sides(rows[current])[Number(k) - 1];
    if (!side) return;
    action('pick:' + side);
    $('.chosen,.picked')?.focus({ preventScroll: true });
  }
  if (k === 'enter' && (!e.target.closest('button') || e.target.closest('[data-do^="pick:"]'))) {
    e.preventDefault();
    applyDecision();
  }
});
media.onchange = colors;
let wide = innerWidth > 920;
window.addEventListener('resize', () => {
  if (wide !== innerWidth > 920) {
    wide = !wide;
    render(true);
  }
});
new QWebChannel(qt.webChannelTransport, async (channel) => {
  desktop = channel.objects.desktop;
  desktop.completed.connect((ok, result) => {
    const job = waiting;
    waiting = null;
    if (!job) return;
    if (ok) job.resolve(result);
    else job.reject(result ? new Error(result) : cancelled);
  });
  const pref = decode(await readSetting('preferences'));
  recent = await readSetting('recent');
  if (['auto', 'light', 'dark'].includes(pref.theme)) settings.theme = pref.theme;
  if (tones.includes(pref.tone)) settings.tone = pref.tone;
  if (templates.includes(pref.layout)) layout = pref.layout;
  if (Number.isInteger(pref.zoom) && pref.zoom >= 80 && pref.zoom <= 145) zoom = pref.zoom;
  settings.compact = pref.compact === true;
  settings.reduce = pref.reduce === true;
  render();
});
