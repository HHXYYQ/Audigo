// 探针 5：看 /song/url 200 之后到底返回了什么
import { readFileSync } from 'node:fs';
const BASE = 'http://127.0.0.1:3521';
const dfid = JSON.parse(readFileSync('out/probe4.json', 'utf8')).dfid;
const brief = (o, n = 2000) => { const s = typeof o === 'string' ? o : JSON.stringify(o, null, 2); return s?.length > n ? s.slice(0, n) + '…' : s; };

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const res = await fetch(url, { signal: AbortSignal.timeout(25000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j };
};

const free = { name: '生日快乐 (网友改编)', hash: '1A0643BDB4FF0CB75FD37796D12CC4CB', mid: '180308451' };
const vip = { name: '发如雪', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513' };

const r1 = await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128', cookie: `dfid=${dfid}` });
console.log('════ 免费歌 128 完整响应 ════');
console.log(brief(r1.json, 2600));

const r2 = await call('/song/url', { hash: vip.hash, album_audio_id: vip.mid, quality: '128', cookie: `dfid=${dfid}` });
console.log('\n════ VIP 歌 128 完整响应 ════');
console.log(brief(r2.json, 2600));

// 试听模式
const r3 = await call('/song/url', { hash: vip.hash, album_audio_id: vip.mid, quality: '128', free_part: 1, cookie: `dfid=${dfid}` });
console.log('\n════ VIP 歌 128 + free_part=1 ════');
console.log(brief(r3.json, 1600));
