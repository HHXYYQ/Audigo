// 端到端验证：
// 1) 注入会话数据并起播  2) 引擎播放中 reload 页面  3) 验证队列恢复+定位正确
const PORT = 9222;
async function connectMain() {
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
  return ws;
}
let seq = 0;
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

const track = (id, title) => ({
  id, path: '', title, artist: '测试歌手', album: '测试专辑', durationMs: 200000,
  format: '在线', sampleRate: null, bitDepth: null, bitrate: null, coverHash: null,
  addedAt: 0, playCount: 0, source: 'kugou', hash: 'H' + id, albumAudioId: 'A' + id,
});
const session = {
  queue: [track(1, '会话歌A'), track(2, '会话歌B'), track(3, '会话歌C')],
  index: 0, positionMs: 0, repeat: 'all', shuffle: false,
};

let ws = await connectMain();
// 清引擎状态：停掉可能在播的歌，等引擎停稳再注入会话并 reload
await evalJs(ws, `
  (async () => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    try { await p.stop(); } catch {}
    return 'stopping';
  })()
`);
await new Promise((r) => setTimeout(r, 1500));
await evalJs(ws, `
  (() => {
    localStorage.setItem('audigo.player.session', JSON.stringify(${JSON.stringify(session)}));
    location.reload();
    return 'reloading';
  })()
`);
ws.close();
await new Promise((r) => setTimeout(r, 3000));

// 此时引擎应已停（idle）、会话恢复 index 0 → 起播歌A
ws = await connectMain();
const boot = await evalJs(ws, `
  (async () => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    const bootState = JSON.stringify({ status: p.state.status, idx: p.index, qlen: p.queue.length, title: p.current?.title });
    try { await p.toggle(); } catch (e) { return bootState + ' toggleErr:' + String(e && e.message || e); }
    return bootState;
  })()
`);
console.log('BOOT+TOGGLE:', boot);
await new Promise((r) => setTimeout(r, 2500));
const playing = await evalJs(ws, `
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({ status: p.state.status, idx: p.index, title: p.current?.title, pos: p.state.positionMs });
  })()
`);
console.log('PLAYING:', playing);
ws.close();

// 引擎播放中 → reload 页面 → 验证队列恢复并定位
ws = await connectMain();
await send(ws, 'Page.reload', {});
ws.close();
await new Promise((r) => setTimeout(r, 3000));

ws = await connectMain();
const after = await evalJs(ws, `
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({
      status: p.state.status,
      idx: p.index,
      qlen: p.queue.length,
      curTitle: p.current?.title ?? null,
      pos: p.state.positionMs,
      dur: p.state.durationMs,
      sessionAlive: !!localStorage.getItem('audigo.player.session'),
    });
  })()
`);
console.log('AFTER RELOAD-WHILE-PLAYING:', after);

// 清理：停播放，清掉测试会话
await evalJs(ws, `
  (async () => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    try { await p.stop(); } catch {}
    localStorage.removeItem('audigo.player.session');
    return 'cleaned';
  })()
`);
ws.close();
