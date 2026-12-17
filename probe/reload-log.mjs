const all = await (await fetch('http://127.0.0.1:9222/json')).json()
const t = all.find(x => x.type === 'page')
const ws = new WebSocket(t.webSocketDebuggerUrl)
await new Promise(r => ws.addEventListener('open', r))
let id = 0
const logs = []
ws.addEventListener('message', ev => {
  const m = JSON.parse(ev.data)
  if (m.method === 'Runtime.exceptionThrown') logs.push('EXC ' + (m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text))
  if (m.method === 'Runtime.consoleAPICalled') logs.push('LOG ' + m.params.args.map(a => a.value ?? a.description).join(' '))
  if (m.method === 'Log.entryAdded') logs.push('LOGENTRY ' + m.params.entry.level + ' ' + m.params.entry.text)
})
const send = (method, params={}) => ws.send(JSON.stringify({id: ++id, method, params}))
send('Runtime.enable'); send('Log.enable'); send('Page.enable')
await new Promise(r => setTimeout(r, 300))
send('Page.reload')
await new Promise(r => setTimeout(r, 2500))
console.log(logs.join('\n') || 'no logs')
ws.close()
