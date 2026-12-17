// 探针 11：正确解析（顶层对象）→ 三档音质 + 真实下载
import { readFileSync, writeFileSync } from 'node:fs';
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

const getUrl = async (song, quality) => {
  const r = await call('/song/url', { hash: song.hash, album_audio_id: song.mid, quality, cookie });
  const b = r.json ?? {};
  const url = Array.isArray(b.url) ? b.url[0] : typeof b.url === 'string' ? b.url : '';
  return {
    quality,
    status: b.status,
    errcode: b.errcode ?? b.error_code ?? 0,
    url,
    bitRate: b.bitRate,
    ext: b.extName,
    fileSize: b.fileSize,
    timeLength: b.timeLength,
    backup: Array.isArray(b.backupUrl) ? b.backupUrl.length : 0,
  };
};

const rows = [];
const songs = [
  { label: '发如雪 / 周杰伦', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513' },
  { label: '稻香 / 周杰伦', hash: null, mid: null, kw: '稻香 周杰伦' },
];
for (const s of songs) {
  if (!s.hash) {
    const q = await call('/search', { keywords: s.kw, page: 1, pagesize: 2, cookie });
    const x = (q.json?.data?.lists ?? [])[0];
    s.hash = x.FileHash; s.mid = x.MixSongID;
  }
  for (const q of ['128', '320', 'flac']) {
    const r = await getUrl(s, q);
    rows.push({ song: s.label, ...r });
    await new Promise((x) => setTimeout(x, 1200));
  }
}

console.table(rows.map((r) => ({
  歌曲: r.song, 请求: r.quality, status: r.status,
  'bitRate(kbps)': r.bitRate ? Math.round(r.bitRate / 1000) : '-',
  格式: r.ext ?? '-', '时长(s)': r.timeLength ?? '-',
  '大小(MB)': r.fileSize ? (r.fileSize / 1048576).toFixed(2) : '-',
  CDN: r.url ? new URL(r.url).host : 'EMPTY',
})));

// 真实下载 flac 头部
const flacRow = rows.find((r) => r.song.startsWith('发如雪') && r.quality === 'flac');
if (flacRow?.url) {
  const res = await fetch(flacRow.url, { headers: { Range: 'bytes=0-65535' }, signal: AbortSignal.timeout(25000) });
  const buf = Buffer.from(await res.arrayBuffer());
  writeFileSync('out/sample_flac.bin', buf);
  console.log(`\nflac 下载: HTTP ${res.status} | ${buf.length} bytes | 头部: ${buf.subarray(0, 4).toString('hex')} | fLaC=${buf.subarray(0, 4).toString() === 'fLaC'}`);
}

writeFileSync('out/probe11.json', JSON.stringify(rows, null, 2));
