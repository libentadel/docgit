(async () => {
  const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const assert = (value, name) => {
    if (!value) throw Error(name);
  };
  const shot = async (key) => {
    await delay(850);
    window.checkpoint = key;
    while (window.checkpoint) await delay(50);
  };
  for (let n = 0; n < 80 && !document.querySelector('main button'); n++) await delay(50);
  const click = async (...commands) => {
    for (const cmd of commands) {
      const button = (modal.open ? modal : app).querySelector('[data-do="' + cmd + '"]');
      assert(
        button && !button.disabled,
        cmd + ' missing or disabled ' + document.body.innerText.slice(0, 500),
      );
      button.click();
      while (busy) await delay(25);
      await delay(20);
    }
  };
  await shot('home');
  await click('welcome', 'guide:1', 'guide:2', 'sample');
  assert(rows.length === 6 && pick === 'combined' && !blocked(), 'Practice report');
  await shot('studio');
  assert(document.querySelector('.docPicture')?.naturalWidth === 2172, 'Embedded image');
  await click('apply', 'undo', 'templates', 'layout:Margin', 'theme');
  assert(saved() === 0 && layout === 'Margin', 'Undo and layout');
  await shot('margin');
  await click('templates', 'layout:Ledger', 'jump:2', 'pick:left', 'apply');
  assert(answers[2] === 'left', 'Decision');
  assert(
    !document.querySelector('[data-do="jump:1"] .proposal>span:nth-child(2) mark'),
    'Unchanged proposal',
  );
  await shot('ledger');
  await click('view:compare', 'swap');
  await shot('compare');
  await click('view:history', 'past:right');
  await shot('history');
  await click('settings', 'mode:light', 'reduce', 'close', 'templates', 'layout:Studio', 'home', 'new');
  for (let i = 0; i < 3; i++) await click('capture:' + (i ? 1 : 0), 'choose:' + (i ? 1 : 0));
  assert(historyRows.length === 3, 'Real captures');
  await shot('library');
  await click('verify', 'close', 'backup', 'close', 'reviewSelected');
  assert(!demo && rows.length === 6 && ids.right === 3, 'Stored review');
  await click('apply', 'apply', 'pick:left', 'apply', 'apply', 'pick:right', 'apply', 'apply');
  assert(saved() === 6 && modal.open, 'All decisions');
  await click('preview');
  assert(modal.innerText.includes('Visit six sites in May.'), 'Combined preview');
  await click('export');
  assert(modal.innerText.includes('Draft exported'), modal.innerText);
  await click('close', 'view:history', 'past:base', 'restore:1', 'close', 'home', 'recent', 'reviewSelected');
  assert(saved() === 6, 'Persistent progress');
  await click('preview', 'export');
  assert(modal.innerText.includes('already exists'), 'Existing output refused');
  await click('close', 'library', 'capture:0', 'choose:0', 'capture:4', 'choose:4', 'reviewSelected');
  assert(rows.length === 2 && rows[0].table && rows[1].styles, 'Table and formatting');
  assert(!document.querySelector('img') && app.textContent.includes('<img'), 'Literal markup');
  await shot('table');
  await click('library', 'capture:4', 'choose:4', 'reviewSelected');
  assert(blocked() && !document.querySelector('[data-do=apply]'), 'Blocked document');
  await click('details', 'close');
  window.checkpoint = 'done';
})().catch((error) => {
  window.checkpoint = 'error ' + error.message + ' ' + error.stack;
});
