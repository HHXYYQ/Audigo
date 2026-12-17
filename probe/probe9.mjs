// 探针 9：登录后 /song/url 原始响应 + 多首歌对比
import { readFileSync } from 'node:fs';
const BASE = 'http://127.0.0.1:3521';
const { token, userid } = JSON.parse(readFileSync('out/token.json', 'utf8'));
const { dfid } = JSON.parse(readFileSync('out/probe4.json', 'utf8'));
const cookie = `token=${token};userid=${userid};dfid=${dfid};KUGOU_API_PLATFORM=lite`;

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  url.searchParams.set('_t', String(Date.now() + Math.random()));
  const res = await fetch(url, { signal: AbortSignal.timeout(20000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j };
};
const brief = (o, n = 1800) => { const s = typeof o === 'string' ? o : JSON.stringify(o, null, 2); return s?.length > n ? s.slice(0, n) + '…' : s; };

// 1) 发如雪 原始
const r = await call('/song/url', { hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', album_audio_id: '32029513', quality: '128', cookie });
console.log('════ 发如雪 128 原始 ════');
console.log(brief(r.json, 1500));

// 2) 多首歌对比：搜几个不同歌手
console.log('\n════ 多首歌对比 ════');
const kws = ['稻香 周杰伦', '起风了 买辣椒也用券', '孤勇者 陈奕迅', '晴天 周杰伦'];
for (const kw of kws) {
  const s = await call('/search', { keywords: kw, page: 1, pagesize: 3, cookie });
  const list = s.json?.data?.lists ?? [];
  for (const x of list.slice(0, 1)) {
    const u = await call('/song/url', { hash: x.FileHash, album_audio_id: x.MixSongID, quality: '128', cookie });
    const d = u.json?.data;
    const item = Array.isArray(d) ? d[0] : d;
    const urlVal = item?.url;
    const urlStr = Array.isArray(urlVal) ? urlVal[0] : urlVal;
    console.log(`  ${x.SongName} / ${x.SingerName} | pay=${x.PayType} priv=${x.Privilege} | status=${u.json?.status} | url=${urlStr ? String(urlStr).slice(0, 80) : 'EMPTY'} | errcode=${u.json?.errcode ?? u.json?.error_code ?? '-'}`);
  }
}

// 3) 用户 VIP 详情
console.log('\n════ 用户 VIP 详情 ════');
const v = await call('/user/batch/union/vipinfo/v1', { cookie });
console.log(brief(v.json, 700));
const v2 = await call('/user/vip/detail', { cookie });
console.log('user/vip/detail:', brief(v2.json, 500));
