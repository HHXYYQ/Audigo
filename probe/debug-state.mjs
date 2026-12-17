// 连主窗口（hash #/ 或空）读 player store 状态，并可触发 toggle 抓异常
// 用法: node debug-state.mjs [toggle]
const PORT = 9222;

const all = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
const pages = all.filter((t) => t.type === 'page');
const main = pages.find((t) => {
  const h = new URL(t.url).hash;
  return h === '' || h === '#/' || h === '#';
});
if (!main) {
  console.log('未找到主窗口, 全部 targets:');
  for (const x of pages) console.log(`${x.title}\t${x.url}`);
  process.exit(1);
}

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

const stateExpr = `(() => {
  const app = document.querySelector('#app').__vue_app__;
  const player = app.config.globalProperties.$pinia._s.get('player');
  const c = player.current;
  let session = null;
  try { session = JSON.parse(localStorage.getItem('audigo.player.session') || 'null'); } catch {}
  return JSON.stringify({
    status: player.state.status,
    index: player.index,
    queueLen: player.queue.length,
    pos: player.state.positionMs,
    dur: player.state.durationMs,
    error: player.state.error,
    cur: c ? { id: c.id, title: c.title, source: c.source, hash: !!c.hash, albumAudioId: !!c.albumAudioId, durationMs: c.durationMs } : null,
    sessionPos: session ? session.positionMs : null,
    sessionIdx: session ? session.index : null,
    sessionQueueLen: session ? (session.queue || []).length : null,
  });
})()`;

console.log('STATE:', JSON.stringify(await evalJs(stateExpr), null, 2));

if (process.argv[2] === 'toggle') {
  console.log('TOGGLE:', JSON.stringify(await evalJs(`
    (async () => {
      const app = document.querySelector('#app').__vue_app__;
      const player = app.config.globalProperties.$pinia._s.get('player');
      try {
        await player.toggle();
        return { ok: true, statusAfter: player.state.status, pos: player.state.positionMs, dur: player.state.durationMs, err: player.state.error };
      } catch (e) {
        return { ok: false, err: String(e && e.message || e) };
      }
    })()
  `), null, 2));
  await new Promise((r) => setTimeout(r, 2500));
  console.log('AFTER 2.5s:', JSON.stringify(await evalJs(`
    (() => {
      const app = document.querySelector('#app').__vue_app__;
      const player = app.config.globalProperties.$pinia._s.get('player');
      return JSON.stringify({ status: player.state.status, pos: player.state.positionMs, dur: player.state.durationMs, err: player.state.error });
    })()
  `), null, 2));
}
ws.close();
