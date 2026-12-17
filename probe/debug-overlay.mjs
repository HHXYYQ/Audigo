// 诊断桌面歌词/任务栏窗口：歌词数据、播放状态是否同步
const PORT = 9222;
const all = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();

let seq = 0;
function connect(wsUrl) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(wsUrl);
    ws.addEventListener('open', () => resolve(ws));
    ws.addEventListener('error', () => reject(new Error('ws error')));
  });
}
function send(ws, method, params = {}) {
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
async function evalJs(ws, expression) {
  const r = await send(ws, 'Runtime.evaluate', {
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

const expr = `(() => {
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia;
  const p = pinia._s.get('player');
  const l = pinia._s.get('lyrics');
  return JSON.stringify({
    status: p.state.status,
    trackId: p.state.trackId,
    queueLen: p.queue.length,
    curTitle: p.current?.title ?? null,
    lyricDoc: l.doc ? { lines: l.doc.lines?.length, firstLine: l.doc.lines?.[0]?.text } : null,
    activeIndex: l.activeIndex,
    loading: l.loading ?? null,
    err: l.error ?? null,
  });
})()`;

for (const name of ['overlay', 'taskbar', 'main']) {
  const t = all.find((x) =>
    name === 'main'
      ? new URL(x.url).hash === '' || new URL(x.url).hash === '#/'
      : x.url.includes('#/' + name),
  );
  if (!t) {
    console.log(`${name}: 未找到`);
    continue;
  }
  const ws = await connect(t.webSocketDebuggerUrl);
  console.log(`${name}:`, JSON.stringify(await evalJs(ws, expr)));
  ws.close();
}
