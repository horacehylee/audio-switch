import http from 'node:http';
import { writeFileSync } from 'node:fs';
import { execSync } from 'node:child_process';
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

const getDefault = async () => {
  const st = await call('Runtime.evaluate', {
    returnByValue: true,
    awaitPromise: true,
    expression: `__TAURI_INTERNALS__.invoke('get_state').then(v => v.devices.filter(x => x.isDefault).map(x => x.name)[0]).catch(e => 'ERR ' + e)`,
  });
  return st.result?.result?.value;
};

ws.on('open', async () => {
  await call('Runtime.enable');
  await call('Page.enable');
  const shot = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync('popup-open.png', Buffer.from(shot.result.data, 'base64'));
  const before = await getDefault();
  console.log('default before:', before);
  // Inject one physical-style ScrollLock press (down + up).
  execSync(
    `powershell -NoProfile -Command "Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public static class K{[DllImport(\\"user32.dll\\")]public static extern void keybd_event(byte vk,byte scan,uint flags,UIntPtr extra);}'; [K]::keybd_event(0x91,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [K]::keybd_event(0x91,0,2,[UIntPtr]::Zero)"`,
  );
  await new Promise((r) => setTimeout(r, 600));
  const after = await getDefault();
  console.log('default after:', after);
  await new Promise((r) => setTimeout(r, 400));
  const shot2 = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync('popup-after.png', Buffer.from(shot2.result.data, 'base64'));
  process.exit(0);
});
