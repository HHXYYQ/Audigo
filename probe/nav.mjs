// 直接对一个 page target 发 Page.navigate，用来确认第二个窗口的 webview 是否还活着。
// 用法: node nav.mjs <url> [url-part]
const PORT = process.env.CDP_PORT || 9222
const all = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()
const pages = all.filter((t) => t.type === 'page')
const url = process.argv[2]
const match = process.argv[3]
const target = match ? pages.find((p) => p.url.includes(match)) : pages.find((p) => p.url === 'about:blank')
if (!target) throw new Error('target not found: ' + pages.map((p) => p.url).join(' | '))

const ws = new WebSocket(target.webSocketDebuggerUrl)
await new Promise((res, rej) => {
  ws.addEventListener('open', res)
  ws.addEventListener('error', rej)
})
let seq = 0
function send(method, params = {}) {
  const id = ++seq
  return new Promise((resolve, reject) => {
    const onMsg = (ev) => {
      const msg = JSON.parse(ev.data)
      if (msg.id !== id) return
      ws.removeEventListener('message', onMsg)
      msg.error ? reject(new Error(JSON.stringify(msg.error))) : resolve(msg.result)
    }
    ws.addEventListener('message', onMsg)
    ws.send(JSON.stringify({ id, method, params }))
  })
}
console.log('before:', target.url)
try {
  const r = await send('Page.navigate', { url })
  console.log('navigate result:', JSON.stringify(r))
} catch (e) {
  console.log('navigate failed:', e.message)
}
await new Promise((r) => setTimeout(r, 2500))
const after = await send('Runtime.evaluate', { expression: 'location.href', returnByValue: true })
console.log('after:', after.result.value)
ws.close()
