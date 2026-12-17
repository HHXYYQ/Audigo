// 用当前曲目的真实 hash 调 kugou_song_url / kugou_song_quality，并试播另一首对比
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
    const app = document.querySelector('#app').__vue_app__;
    const player = app.config.globalProperties.$pinia._s.get('player');
    const cur = player.current;
    const out = { title: cur.title, hash: cur.hash, albumAudioId: cur.albumAudioId };
    try {
      const q = await invoke('kugou_song_quality', { hash: cur.hash });
      out.quality = q;
    } catch (e) { out.qualityErr = String(e); }
    try {
      const u = await invoke('kugou_song_url', { hash: cur.hash, albumAudioId: cur.albumAudioId });
      out.url = u ? { quality: u.quality, ext: u.ext, bitrate: u.bitrate, urlHead: u.url.slice(0, 80) } : null;
    } catch (e) { out.urlErr = String(e); }
    // 对比：队列里的另一首
    const other = player.queue.find((t) => t.id !== cur.id && t.hash);
    if (other) {
      out.otherTitle = other.title;
      try {
        const u2 = await invoke('kugou_song_url', { hash: other.hash, albumAudioId: other.albumAudioId });
        out.otherUrl = u2 ? { quality: u2.quality } : null;
      } catch (e) { out.otherErr = String(e); }
    }
    return JSON.stringify(out);
  })()
`),
    null,
    2,
  ),
);
ws.close();
