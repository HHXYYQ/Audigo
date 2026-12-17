// 检查桌面歌词窗口：连到标签为 lyrics-overlay 的页面，切到 /overlay 路由并读文本。
const all = await (await fetch('http://127.0.0.1:9222/json')).json()
const pages = all.filter((t) => t.type === 'page')
const target = pages.find((t) => t.url.includes('/#/') && !t.url.includes('settings'))
if (!target) {
  console.log('no second page:', pages.map((p) => p.url).join(' | '))
  process.exit(1)
}
const ws = new WebSocket(target.webSocketDebuggerUrl)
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

const label = await send('Runtime.evaluate', {
  expression: 'window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label || "n/a"',
  returnByValue: true,
})
console.log('window label:', label.result.value)

await send('Runtime.evaluate', { expression: "location.hash = '#/overlay'" })
await new Promise((r) => setTimeout(r, 2500))
const out = await send('Runtime.evaluate', {
  expression:
    'JSON.stringify({hash: location.hash, line: document.querySelector(".overlay-line")?.textContent, next: document.querySelector(".overlay-next")?.textContent})',
  returnByValue: true,
})
console.log('after switch:', out.result.value)
ws.close()
