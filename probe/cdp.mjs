// 通过 WebView2 的 CDP 端口驱动 AudiGo 窗口，用来做界面点击验证。
// 前提：启动 exe 时带 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
//
// 用法：
//   node cdp.mjs list
//   node cdp.mjs eval "document.title"
//   node cdp.mjs eval-async "await new Promise(r=>setTimeout(r,500)); 1"
//   node cdp.mjs shot D:\HJH\YM\Audigo\docs\screenshots\lyrics.png

const PORT = process.env.CDP_PORT || 9222;

async function targets() {
  const res = await fetch(`http://127.0.0.1:${PORT}/json`);
  return res.json();
}

async function pick() {
  const all = await targets();
  const pages = all.filter((t) => t.type === 'page');
  if (!pages.length) throw new Error('没有 page target，应用可能没带 remote-debugging 启动');
  const want = process.env.CDP_TARGET;
  if (want === 'main') {
    const hit = pages.find((t) => {
      const hash = new URL(t.url).hash;
      return hash === '' || hash === '#/' || hash === '#';
    });
    if (!hit) throw new Error('没找到主窗口页面');
    return hit;
  }
  if (want) {
    const hit = pages.find((t) => t.url.includes(want) || t.title.includes(want));
    if (!hit) throw new Error('没找到目标页面: ' + want);
    return hit;
  }
  // 主窗口和桌面歌词窗口标题、URL 都一样，只能按视口宽度区分：
  // 主窗口 1280，歌词窗口 880。默认挑最宽的那个，需要另一个用 CDP_TARGET 或 act.mjs。
  let best = pages[0];
  let bestWidth = -1;
  for (const page of pages) {
    const width = await pageWidth(page).catch(() => 0);
    if (width > bestWidth) {
      bestWidth = width;
      best = page;
    }
  }
  return best;
}

function pageWidth(target) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    let id = 0;
    ws.addEventListener('error', () => reject(new Error('ws error')));
    ws.addEventListener('open', () => {
      const onMsg = (ev) => {
        const msg = JSON.parse(ev.data);
        if (msg.id !== id) return;
        ws.removeEventListener('message', onMsg);
        ws.close();
        resolve(msg.result?.result?.value ?? 0);
      };
      ws.addEventListener('message', onMsg);
      id = 1;
      ws.send(
        JSON.stringify({
          id,
          method: 'Runtime.evaluate',
          params: { expression: 'innerWidth', returnByValue: true },
        }),
      );
    });
    setTimeout(() => reject(new Error('timeout')), 3000);
  });
}

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    ws.addEventListener('open', () => resolve(ws));
    ws.addEventListener('error', (e) => reject(new Error('ws error: ' + e.message)));
  });
}

let seq = 0;
function send(ws, method, params = {}) {
  const id = ++seq;
  return new Promise((resolve, reject) => {
    const onMsg = (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.id !== id) return;
      ws.removeEventListener('message', onMsg);
      if (msg.error) reject(new Error(method + ': ' + JSON.stringify(msg.error)));
      else resolve(msg.result);
    };
    ws.addEventListener('message', onMsg);
    ws.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(ws, expression, awaitPromise) {
  const r = await send(ws, 'Runtime.evaluate', {
    expression,
    awaitPromise,
    returnByValue: true,
    userGesture: true,
  });
  if (r.exceptionDetails) {
    throw new Error('JS 异常: ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
  }
  return r.result.value;
}

const [cmd, ...rest] = process.argv.slice(2);
const t = await pick();
const ws = await connect(t.webSocketDebuggerUrl);

if (cmd === 'list') {
  const all = await targets();
  for (const x of all) console.log(`${x.type}\t${x.title}\t${x.url}`);
} else if (cmd === 'eval') {
  console.log(JSON.stringify(await evaluate(ws, rest[0], false), null, 2));
} else if (cmd === 'eval-async') {
  console.log(JSON.stringify(await evaluate(ws, `(async () => { ${rest[0]} })()`, true), null, 2));
} else if (cmd === 'shot') {
  const r = await send(ws, 'Page.captureScreenshot', { format: 'png' });
  const fs = await import('node:fs');
  fs.writeFileSync(rest[0], Buffer.from(r.data, 'base64'));
  console.log('saved ' + rest[0]);
} else {
  console.error('未知命令: ' + cmd);
  process.exitCode = 2;
}

ws.close();
