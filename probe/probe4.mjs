// 探针 4：设备注册拿稳定 dfid → 再取播放地址；歌词走 search/lyric → lyric
import { writeFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const brief = (o, n = 320) => { const s = typeof o === 'string' ? o : JSON.stringify(o); return s?.length > n ? s.slice(0, n) + '…' : s; };

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const res = await fetch(url, { signal: AbortSignal.timeout(25000) });
  const text = await res.text();
  let json; try { json = JSON.parse(text); } catch { json = text; }
  const cookies = res.headers.getSetCookie?.() ?? [];
  return { status: res.status, json, cookies };
};

// ── 1. 设备注册
const reg = await call('/register/dev');
console.log('[register/dev]', reg.status);
console.log('   body:', brief(reg.json, 400));
console.log('   set-cookie:', reg.cookies.map((c) => c.split(';')[0]).join(' | '));
let dfid = reg.json?.data?.dfid;
if (!dfid) {
  const hit = reg.cookies.find((c) => c.startsWith('dfid='));
  dfid = hit?.split(';')[0]?.slice(5);
}
console.log('   → dfid =', dfid);
if (!dfid) { console.log('设备注册失败，终止'); process.exit(1); }

const cookieStr = `dfid=${dfid}`;
const free = { name: '生日快乐 (网友改编)', hash: '1A0643BDB4FF0CB75FD37796D12CC4CB', mid: '180308451' };
const vip = { name: '发如雪', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513' };

const urlCase = async (label, song, q, extra = {}) => {
  const r = await call('/song/url', { hash: song.hash, album_audio_id: song.mid, quality: q, cookie: cookieStr, ...extra });
  const d = r.json?.data;
  const item = Array.isArray(d) ? d[0] : d;
  const out = {
    label, http: r.status,
    errcode: r.json?.errcode ?? r.json?.error_code,
    error: r.json?.error ?? r.json?.error_msg,
    url: item?.url ? item.url.slice(0, 110) : '',
    bitrate: item?.bitrate, ext: item?.extname, free: item?.free_part,
  };
  console.log('   ', brief(out, 380));
  return out;
};

console.log('\n── 播放地址（带注册 dfid）');
const a = await urlCase('免费/128', free, '128');
const b = await urlCase('VIP/128', vip, '128');
const c = await urlCase('VIP/320', vip, '320');
const d2 = await urlCase('VIP/flac', vip, 'flac');

// ── 2. 歌词
console.log('\n── 歌词');
const sl = await call('/search/lyric', { hash: vip.hash, album_audio_id: vip.mid, duration: 299000 });
console.log('[search/lyric]', sl.status, brief(sl.json?.data ?? sl.json, 400));
const cand = sl.json?.data?.candidates?.[0] ?? sl.json?.candidates?.[0];
if (cand) {
  const ly = await call('/lyric', { id: cand.id, accesskey: cand.accesskey, fmt: 'krc', decode: 1 });
  const b2 = ly.json;
  console.log('[lyric]', ly.status, 'keys=', b2 && typeof b2 === 'object' ? Object.keys(b2).join(',') : '-');
  if (b2?.decodeContent) console.log('   decodeContent:', brief(b2.decodeContent.replace(/\n/g, '\\n'), 260));
  else if (b2?.content) console.log('   content(head):', brief(b2.content, 200));
  writeFileSync('out/lyric_sample.json', JSON.stringify(b2, null, 2));
}

writeFileSync('out/probe4.json', JSON.stringify({ dfid, urls: [a, b, c, d2] }, null, 2));
