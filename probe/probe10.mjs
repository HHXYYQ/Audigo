// 探针 10：控制变量 —— 逐个请求，看 data 结构、是否风控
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

const probeOne = async (label, s, quality = '128') => {
  const r = await call('/song/url', { hash: s.hash, album_audio_id: s.mid, quality, cookie });
  const body = r.json;
  const d = body?.data;
  let arr;
  if (d == null) arr = [];
  else if (Array.isArray(d)) arr = d;
  else arr = [d];
  const item = arr[0];
  const u = item?.url;
  const first = Array.isArray(u) ? u[0] : typeof u === 'string' ? u : '';
  console.log(`  ${label} [${quality}] http=${r.status} status=${body?.status} errcode=${body?.errcode ?? body?.error_code ?? '-'} dataType=${Array.isArray(d) ? 'array' : typeof d} items=${arr.length} url=${first ? String(first).slice(0, 95) : 'EMPTY'} ${item?.timeLength ? 'timeLength=' + item.timeLength : ''} ${item?.bitRate ? 'bitRate=' + item.bitRate : ''}`);
  return { label, quality, status: body?.status, url: first ? String(first) : '', bitRate: item?.bitRate, timeLength: item?.timeLength, fileSize: item?.fileSize, raw: body };
};

console.log('════ 逐首、带间隔 ════');
const songs = [
  { label: '发如雪', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513' },
];
// 从搜索取其他歌
for (const kw of ['稻香 周杰伦', '孤勇者 陈奕迅']) {
  const s = await call('/search', { keywords: kw, page: 1, pagesize: 2, cookie });
  const x = (s.json?.data?.lists ?? [])[0];
  if (x) songs.push({ label: `${x.SongName}/${x.SingerName}`, hash: x.FileHash, mid: x.MixSongID, pay: x.PayType, priv: x.Privilege });
}

const out = [];
for (const s of songs) {
  out.push(await probeOne(s.label, s));
  await new Promise((x) => setTimeout(x, 1500)); // 间隔，排除风控
}

console.log('\n════ 发如雪 三档音质 ════');
for (const q of ['128', '320', 'flac']) {
  out.push(await probeOne('发如雪', songs[0], q));
  await new Promise((x) => setTimeout(x, 1500));
}

console.log('\n════ 再打一次稻香（看是否稳定）════');
const again = songs.find((s) => s.label.includes('稻香'));
if (again) out.push(await probeOne('稻香(二次)', again));

const fail = out.find((o) => o.label.includes('稻香'));
if (fail?.raw) {
  console.log('\n稻香原始响应:');
  console.log(JSON.stringify(fail.raw).slice(0, 700));
}
writeFileSyncSafe(out);

function writeFileSyncSafe(data) {
  import('node:fs').then(({ writeFileSync }) => writeFileSync('out/probe10.json', JSON.stringify(data, null, 2)));
}
