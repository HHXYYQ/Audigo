// 分步诊断：1) 注入 session 2) 读回确认 3) reload 后读状态和 session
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

let ws = await connectMain();
const before = await evalJs(ws, `
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    const q = [{ id: 1, path: '', title: '会话歌A', artist: '测试歌手', album: '测试专辑', durationMs: 200000, format: '在线', sampleRate: null, bitDepth: null, bitrate: null, coverHash: null, addedAt: 0, playCount: 0, source: 'kugou', hash: 'H1', albumAudioId: 'A1' }];
    localStorage.setItem('audigo.player.session', JSON.stringify({ queue: q, index: 0, positionMs: 0, repeat: 'all', shuffle: false }));
    return JSON.stringify({
      status: p.state.status,
      backendTrackId: p.state.trackId,
      stored: localStorage.getItem('audigo.player.session') ? 'SET_OK' : 'SET_FAIL',
    });
  })()
`);
console.log('STEP1(inject):', before);
ws.close();

await new Promise((r) => setTimeout(r, 500));
ws = await connectMain();
const afterInject = await evalJs(ws, `
  (() => {
    const p = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('player');
    return JSON.stringify({
      sessionStillThere: !!localStorage.getItem('audigo.player.session'),
      sessionRestoredFlag: p.sessionRestored ?? 'not-exposed',
      status: p.state.status,
      qlen: p.queue.length,
    });
  })()
`);
console.log('STEP2(check):', afterInject);
ws.close();
