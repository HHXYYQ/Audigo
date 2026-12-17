// 直接对"甲乙丙丁 (Live)"的真实 hash 调 kugou_song_url，重试验证是否偶发失败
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

console.log(
  JSON.stringify(
    await evalJs(`
  (async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const out = [];
    for (let attempt = 1; attempt <= 3; attempt++) {
      try {
        const u = await invoke('kugou_song_url', { hash: '5786B3CB9FB1174FF6E5013AA5BCF6DE', albumAudioId: '951688310' });
        out.push({ attempt, result: u ? { quality: u.quality, bitrate: u.bitrate } : null });
      } catch (e) {
        out.push({ attempt, err: String(e) });
      }
      if (attempt < 3) await new Promise((r) => setTimeout(r, 800));
    }
    return JSON.stringify(out);
  })()
`),
    null,
    2,
  ),
);
ws.close();
