// 恢复用户状态：桌面歌词开、任务栏关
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
const r = await send('Runtime.evaluate', {
  expression: `
    (async () => {
      const s = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('settings');
      await s.setLyricsWindow('desktop', true);
      return JSON.stringify({ desktop: s.settings.showDesktopLyrics, taskbar: s.settings.showTaskbarLyrics });
    })()
  `,
  awaitPromise: true,
  returnByValue: true,
  userGesture: true,
});
console.log(r.result.value);
ws.close();
