// 换算 VIP 有效期 + 手动领取概念版 VIP + 重测直链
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
    const now = Math.floor(Date.now() / 1000);
    const s = await invoke('kugou_session');
    const fmt = (ts) => new Date(ts * 1000).toLocaleString('zh-CN');
    const out = {
      now: fmt(now),
      vipUntil: fmt(s.vipUntil),
      vipValidDays: ((s.vipUntil - now) / 86400).toFixed(2),
    };
    // 手动触发一次青年 VIP 领取
    try {
      const claimed = await invoke('kugou_claim_vip');
      out.claimVipHours = claimed;
      out.claimVipUntil = fmt(now + claimed * 3600);
    } catch (e) {
      out.claimErr = String(e);
    }
    // 领取后再取直链
    try {
      const u = await invoke('kugou_song_url', { hash: '5786B3CB9FB1174FF6E5013AA5BCF6DE', albumAudioId: '951688310' });
      out.urlAfterClaim = u ? { quality: u.quality, bitrate: u.bitrate } : null;
    } catch (e) {
      out.urlErr = String(e);
    }
    return JSON.stringify(out);
  })()
`),
    null,
    2,
  ),
);
ws.close();
