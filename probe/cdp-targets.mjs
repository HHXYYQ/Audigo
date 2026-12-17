const port = process.env.CDP_PORT || 9222
const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json()
for (const page of pages.filter((t) => t.type === 'page')) {
  const ws = new WebSocket(page.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    ws.onopen = resolve
    ws.onerror = reject
  })
  const result = await new Promise((resolve) => {
    ws.onmessage = (event) => {
      const msg = JSON.parse(event.data)
      if (msg.id === 1) resolve(msg)
    }
    ws.send(
      JSON.stringify({
        id: 1,
        method: 'Runtime.evaluate',
        params: {
          expression: '({ w: innerWidth, h: innerHeight, title: document.title, hash: location.hash })',
          returnByValue: true,
        },
      }),
    )
  })
  console.log(page.url, JSON.stringify(result.result?.result?.value))
  ws.close()
}
