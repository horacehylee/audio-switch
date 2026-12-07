import http from 'node:http';
import WebSocket from 'ws';

const list = await new Promise((resolve, reject) => {
  http.get('http://127.0.0.1:9223/json', (r) => {
    let d = '';
    r.on('data', (c) => (d += c));
    r.on('end', () => resolve(JSON.parse(d)));
  }).on('error', reject);
});
const page = list.find((t) => t.type === 'page');
const ws = new WebSocket(page.webSocketDebuggerUrl);

let n = 0;
const call = (method, params = {}) =>
  new Promise((resolve) => {
    const id = ++n;
    ws.send(JSON.stringify({ id, method, params }));
    ws.on('message', function h(m) {
      const d = JSON.parse(m);
      if (d.id === id) {
        ws.off('message', h);
        resolve(d);
      }
    });
  });

ws.on('open', async () => {
  const errors = [];
  ws.on('message', (m) => {
    const d = JSON.parse(m);
    if (d.method === 'Runtime.exceptionThrown')
      errors.push(
        'EXC: ' +
          (d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text) +
          '\n' +
          (d.params.exceptionDetails.stackTrace?.callFrames ?? [])
            .slice(0, 6)
            .map((f) => `  ${f.functionName || '(anon)'} @ ${f.url}:${f.lineNumber}:${f.columnNumber}`)
            .join('\n')
      );
    if (d.method === 'Runtime.consoleAPICalled' && d.params.type === 'error')
      errors.push('ERR: ' + JSON.stringify(d.params.args).slice(0, 400));
    if (d.method === 'Log.entryAdded' && d.params.entry.level === 'error')
      errors.push('LOG: ' + JSON.stringify(d.params.entry).slice(0, 400));
  });
  await call('Runtime.enable');
  await call('Log.enable');
  await call('Page.enable');
  const probe = await call('Runtime.evaluate', {
    returnByValue: true,
    expression: `JSON.stringify({
      appLen: document.getElementById('app').innerHTML.length,
      hasTauri: !!window.__TAURI_INTERNALS__,
    })`,
  });
  console.log('page:', probe.result?.result?.value);
  await call('Page.reload');
  await new Promise((r) => setTimeout(r, 3000));
  const after = await call('Runtime.evaluate', {
    returnByValue: true,
    expression: `document.getElementById('app').innerHTML.length`,
  });
  console.log('appLen after reload:', after.result?.result?.value);
  console.log(errors.join('\n') || 'no console errors');
  const state = await call('Runtime.evaluate', {
    returnByValue: true,
    awaitPromise: true,
    expression: `window.__TAURI_INTERNALS__.invoke('get_state')
      .then((v) => 'OK:' + JSON.stringify(v).slice(0, 200))
      .catch((e) => 'ERR:' + (e?.message ?? e))`,
  });
  console.log('invoke:', state.result?.result?.value);
  process.exit(0);
});
