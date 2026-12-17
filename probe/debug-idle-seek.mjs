// 验证 idle 状态下 seek 记忆：reload → seek(60000) → 确认位置保留 → toggle 从该位置起播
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

// 1. 刷新页面（触发会话恢复 → idle）
await send('Page.reload', {});
await new Promise((r) => setTimeout(r, 2500));
console.log('AFTER RELOAD:', JSON.stringify(await evalJs(`
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({ status: p.state.status, pos: p.state.positionMs, dur: p.state.durationMs });
  })()
`)));

// 2. idle 下 seek 到 60s
console.log('SEEK(60s):', JSON.stringify(await evalJs(`
  (async () => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    await p.seek(60000);
    return JSON.stringify({ pos: p.state.positionMs });
  })()
`)));

// 3. 等 1.2s 看位置是否被后端拉回
await new Promise((r) => setTimeout(r, 1200));
console.log('AFTER 1.2s:', JSON.stringify(await evalJs(`
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({ status: p.state.status, pos: p.state.positionMs });
  })()
`)));

// 4. toggle 起播，看起始位置
console.log('TOGGLE:', JSON.stringify(await evalJs(`
  (async () => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    await p.toggle();
    return JSON.stringify({ status: p.state.status, pos: p.state.positionMs });
  })()
`)));
await new Promise((r) => setTimeout(r, 2000));
console.log('AFTER 2s:', JSON.stringify(await evalJs(`
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({ status: p.state.status, pos: p.state.positionMs });
  })()
`)));
ws.close();
