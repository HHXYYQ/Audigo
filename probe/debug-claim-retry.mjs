// 验证权益假设：领取青年 VIP → 重试取直链，看试听是否变完整无损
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

const HASH = '5786B3CB9FB1174FF6E5013AA5BCF6DE';
const AID = '951688310';

console.log(
  JSON.stringify(
    await evalJs(`
  (async () => {
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const out = {};
    // 1. 领取前取直链（预期：试听或 null）
    try {
      const u0 = await invoke('kugou_song_url', { hash: '${HASH}', albumAudioId: '${AID}' });
      out.before = u0 ? { quality: u0.quality, bitrate: u0.bitrate, trial: u0.trial, dur: u0.durationMs } : null;
    } catch (e) { out.beforeErr = String(e); }
    // 2. 领取（最多 3 次，取到时长为止）
    out.claims = [];
    for (let i = 0; i < 3; i++) {
      try {
        const c = await invoke('kugou_claim_vip');
        out.claims.push(c);
        if (c > 0) break;
      } catch (e) {
        out.claims.push('ERR:' + String(e).slice(0, 50));
        break;
      }
      await new Promise((r) => setTimeout(r, 650));
    }
    // 3. 领取后取直链（预期：完整无损）
    try {
      const u1 = await invoke('kugou_song_url', { hash: '${HASH}', albumAudioId: '${AID}' });
      out.after = u1 ? { quality: u1.quality, bitrate: u1.bitrate, trial: u1.trial, dur: u1.durationMs } : null;
    } catch (e) { out.afterErr = String(e); }
    return JSON.stringify(out);
  })()
`),
    null,
    2,
  ),
);
ws.close();
