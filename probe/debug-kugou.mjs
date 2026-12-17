// 读酷狗登录态 + 该歌曲的可用音质
const PORT = 9222;
const all = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json();
const pages = all.filter((t) => t.type === 'page');
const main = pages.find((t) => {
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

console.log(JSON.stringify(await evalJs(`
  (async () => {
    const app = document.querySelector('#app').__vue_app__;
    const api = app.config.globalProperties.$pinia._s.get('ui') ? null : null;
    // api 模块不是 store，走 window 上暴露不了；直接从 favorites 等侧面拿不到。
    // 改从 settings store 无关——直接 import 不行，用 __TAURI_INTERNALS__.invoke
    const invoke = window.__TAURI_INTERNALS__.invoke;
    const session = await invoke('kugou_session');
    let quality = null, qualityErr = null;
    try {
      quality = await invoke('kugou_song_quality', { hash: '洛' });
    } catch (e) { qualityErr = String(e); }
    return JSON.stringify({ session, qualityErr });
  })()
`), null, 2));
ws.close();
