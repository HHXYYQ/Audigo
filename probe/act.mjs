// 按窗口宽度挑页面执行 JS。主窗口 1280 宽，桌面歌词窗口 880 宽。
// 用法: node act.mjs 880 "location.hash='#/overlay'"
const width = Number(process.argv[2])
const expr = process.argv[3]
const all = await (await fetch('http://127.0.0.1:9222/json')).json()

async function evalIn(target, expression, awaitPromise) {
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
  const r = await send('Runtime.evaluate', {
    expression,
    awaitPromise,
    returnByValue: true,
    userGesture: true,
  })
  ws.close()
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text)
  return r.result.value
}

// 先量宽度，再决定操作谁
let hit = null
for (const t of all.filter((x) => x.type === 'page')) {
  const w = await evalIn(t, 'innerWidth', false)
  if (w === width) {
    hit = t
    break
  }
}
if (!hit) throw new Error('没有宽度为 ' + width + ' 的窗口')
const out = await evalIn(hit, `(async () => { ${expr} })()`, true)
console.log(JSON.stringify(out, null, 2))
