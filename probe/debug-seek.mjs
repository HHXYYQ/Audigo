// 实测进度条 seek：调 player.seek(90000)，观察前端时钟与后端推送位置是否一致
const PORT = 9222;
const all = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
const main = all
  .filter((t) => t.type === 'page')
  .find((t) => {
    const h = new URL(t.url).hash;
    return h === '' || h === '#/' || h === '#';
  });
if (!main) throw new Error('未找到主窗口');

const ws = new WebSocket(main.webSocketDebuggerUrl);
await new Promise((res, rej) => {
  ws.addEventListener('open', res);
  ws.addEventListener('error', () => rej(new Error('ws error')));
});
let seq = 0;
function send(method, params = {}) {
  const id = ++seq;
  return new Promise((resolve, reject) => {
    const onMsg = (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id !== id) return;
      ws.removeEventListener('message', onMsg);
      m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m.result);
    };
    ws.addEventListener('message', onMsg);
    ws.send(JSON.stringify({ id, method, params }));
  });
}
async function evalJs(expression) {
  const r = await send('Runtime.evaluate', {
    expression,
    awaitPromise: true,
    returnByValue: true,
    userGesture: true,
  });
  if (r.exceptionDetails) {
    return { __exception: r.exceptionDetails.exception?.description || r.exceptionDetails.text };
  }
  return r.result.value;
}

const before = await evalJs(`
  (() => {
    const app = document.querySelector('#app').__vue_app__;
    const player = app.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({ status: player.state.status, pos: player.state.positionMs, dur: player.state.durationMs });
  })()
`);
console.log('BEFORE:', before);

// 模拟拖动：seek 到 90s
console.log('SEEK:', JSON.stringify(await evalJs(`
  (async () => {
    const app = document.querySelector('#app').__vue_app__;
    const player = app.config.globalProperties.$pinia._s.get('player');
    try {
      await player.seek(90000);
      return { ok: true };
    } catch (e) {
      return { ok: false, err: String(e && e.message || e) };
    }
  })()
`), null, 2));

for (const wait of [500, 1500, 3000]) {
  await new Promise((r) => setTimeout(r, wait === 500 ? 500 : wait - 1500 + 1500));
  const after = await evalJs(`
    (() => {
      const app = document.querySelector('#app').__vue_app__;
      const player = app.config.globalProperties.$pinia._s.get('player');
      const clock = app.config.globalProperties.$pinia._s.get('player');
      return JSON.stringify({ status: player.state.status, pos: player.state.positionMs });
    })()
  `);
  console.log(`+${wait}ms:`, after);
}
ws.close();
