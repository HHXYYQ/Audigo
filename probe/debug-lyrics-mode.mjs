// 验证歌词窗口二选一互斥：desktop → taskbar → off，读设置状态和窗口可见性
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

async function setMode(mode, open) {
  return evalJs(`
    (async () => {
      const s = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('settings');
      await s.setLyricsWindow('${mode}', ${open});
      return JSON.stringify({ desktop: s.settings.showDesktopLyrics, taskbar: s.settings.showTaskbarLyrics });
    })()
  `);
}

async function winVisible(label) {
  return evalJs(`
    (async () => {
      const invoke = window.__TAURI_INTERNALS__.invoke;
      try {
        const vis = await invoke('plugin:window|is_visible', { label: '${label}' });
        return vis;
      } catch (e) {
        return 'ERR:' + String(e).slice(0, 60);
      }
    })()
  `);
}

console.log('STEP1 desktop=true :', await setMode('desktop', true),
  '| overlay vis:', await winVisible('lyrics-overlay'),
  '| taskbar vis:', await winVisible('lyrics-taskbar'));
console.log('STEP2 taskbar=true :', await setMode('taskbar', true),
  '| overlay vis:', await winVisible('lyrics-overlay'),
  '| taskbar vis:', await winVisible('lyrics-taskbar'));
console.log('STEP3 desktop=false:', await setMode('desktop', false),
  '| overlay vis:', await winVisible('lyrics-overlay'),
  '| taskbar vis:', await winVisible('lyrics-taskbar'));
console.log('PERSIST:', await evalJs(`
  (() => {
    const s = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('settings');
    return JSON.stringify({ desktop: s.settings.showDesktopLyrics, taskbar: s.settings.showTaskbarLyrics });
  })()
`));
ws.close();
