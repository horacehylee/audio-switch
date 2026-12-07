import http from 'node:http';
import { writeFileSync } from 'node:fs';
import WebSocket from 'ws';

const list = await new Promise((resolve, reject) => {
  http.get('http://127.0.0.1:9223/json', (r) => {
    let d = '';
    r.on('data', (c) => (d += c));
    r.on('end', () => resolve(JSON.parse(d)));
  }).on('error', reject);
});
const page = list[0];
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
  await call('Runtime.enable');
  await call('Page.enable');
  await call('Runtime.evaluate', {
    expression: `document.querySelector('button.icon-btn').click()`,
  });
  await new Promise((r) => setTimeout(r, 800));
  const shot = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync('settings.png', Buffer.from(shot.result.data, 'base64'));
  console.log('saved settings.png');
  process.exit(0);
});
