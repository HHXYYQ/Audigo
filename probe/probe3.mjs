// 探针 3：分离变量 —— 免费歌 vs VIP 歌；随机 dfid vs 固定 dfid；带不带 edt
import { readFileSync, writeFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const STABLE_DFID = '3f8a1c9e7b2d4f6a8c0e1b3d'; // 24 位，固定
const brief = (o, n = 300) => { const s = typeof o === 'string' ? o : JSON.stringify(o); return s?.length > n ? s.slice(0, n) + '…' : s; };

const call = async (path, params) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const res = await fetch(url, { signal: AbortSignal.timeout(20000) });
  const text = await res.text();
  let json; try { json = JSON.parse(text); } catch { json = text; }
  return { status: res.status, json };
};

const summarizeUrl = (r) => {
  const d = r.json?.data;
  const item = Array.isArray(d) ? d[0] : d;
  return {
    http: r.status,
    errcode: r.json?.errcode ?? r.json?.error_code,
    error: r.json?.error ?? r.json?.error_msg,
    ssaCode: r.json?.ssaCode,
    hasEdt: !!r.json?.edt,
    url: item?.url ? item.url.slice(0, 100) : '',
    bitrate: item?.bitrate, ext: item?.extname,
    free: item?.free_part,
  };
};

// 1) 找免费歌
const kw = ['生日快乐', '纯音乐 钢琴', '小星星'];
const cands = [];
for (const k of kw) {
  const s = await call('/search', { keywords: k, page: 1, pagesize: 10 });
  const list = s.json?.data?.lists ?? [];
  for (const x of list) cands.push({ kw: k, name: x.SongName, singer: x.SingerName, hash: x.FileHash, mid: x.MixSongID, pay: x.PayType, priv: x.Privilege });
}
const free = cands.find((c) => c.pay === 0 && c.priv <= 0) || cands.find((c) => c.pay === 0) || cands[0];
const vip = { name: '发如雪', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513', pay: 3, priv: 10 };

console.log('候选（前 8）:');
cands.slice(0, 8).forEach((c) => console.log(`   pay=${c.pay} priv=${c.priv}  ${c.name} / ${c.singer}`));
console.log('\n选中免费样本:', brief(free));

const rows = [];
// 2) 免费歌：随机 dfid
rows.push({ case: '免费歌 / 随机dfid', ...summarizeUrl(await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128' })) });
// 3) 免费歌：固定 dfid
rows.push({ case: '免费歌 / 固定dfid', ...summarizeUrl(await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128', cookie: `dfid=${STABLE_DFID}` })) });
// 4) VIP 歌：固定 dfid
rows.push({ case: 'VIP歌 / 固定dfid', ...summarizeUrl(await call('/song/url', { hash: vip.hash, album_audio_id: vip.mid, quality: '128', cookie: `dfid=${STABLE_DFID}` })) });
// 5) VIP 歌：dfid + free_part=1
rows.push({ case: 'VIP歌 / 固定dfid+试听', ...summarizeUrl(await call('/song/url', { hash: vip.hash, album_audio_id: vip.mid, quality: '128', free_part: 1, cookie: `dfid=${STABLE_DFID}` })) });
// 6) 免费歌：加 edt/sid（拿第一次返回的）
const first = await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128' });
if (first.json?.edt) {
  rows.push({ case: '免费歌 / 带edt+sid', ...summarizeUrl(await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128', edt: first.json.edt, sid: first.json.sid, ssaCode: first.json.ssaCode })) });
}

console.table(rows);

// 7) 歌词
const ly = await call('/lyric', { hash: free.hash, album_audio_id: free.mid });
console.log('\n歌词:', ly.status, brief(ly.json, 400));
writeFileSync('out/probe3.json', JSON.stringify({ free, vip, rows, lyric: ly.json }, null, 2));
