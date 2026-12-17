// 打印每个 page target 的窗口尺寸 / label / hash，用来认出哪个是桌面歌词窗口。
const all = await (await fetch('http://127.0.0.1:9222/json')).json()
for (const t of all.filter((x) => x.type === 'page')) {
  const ws = new WebSocket(t.webSocketDebuggerUrl)
  await new Promise((res) => ws.addEventListener('open', res))
  let seq = 0
  const send = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = ++seq
      const onMsg = (ev) => {
        const msg = JSON.parse(ev.data)
        if (msg.id !== id) return
        ws.removeEventListener('message', onMsg)
        msg.error ? reject(new Error(JSON.stringify(msg.error))) : resolve(msg.result)
      }
      ws.addEventListener('message', onMsg)
      ws.send(JSON.stringify({ id, method, params }))
    })
  const r = await send('Runtime.evaluate', {
    expression:
      'JSON.stringify({w: innerWidth, h: innerHeight, label: window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label, hash: location.hash, line: document.querySelector(".overlay-line")?.textContent})',
    returnByValue: true,
  })
  console.log(t.url, '=>', r.result.value)
  ws.close()
}
