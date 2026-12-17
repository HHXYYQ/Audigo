// KuGou lite 探针 —— 逐个打接口，打印形状，原始 JSON 落盘到 out/
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const BASE = 'http://127.0.0.1:3521';
const OUT = join(dirname(fileURLToPath(import.meta.url)), 'out');
mkdirSync(OUT, { recursive: true });

const short = (v, n = 160) => {
  const s = typeof v === 'string' ? v : JSON.stringify(v);
  if (s == null) return String(v);
  return s.length > n ? s.slice(0, n) + `…(${s.length})` : s;
};

const shape = (v, depth = 0) => {
  if (v === null) return 'null';
  if (Array.isArray(v)) return `Array(${v.length})` + (v.length && depth < 1 ? ` of ${shape(v[0], depth + 1)}` : '');
  if (typeof v === 'object') {
    const keys = Object.keys(v);
    if (depth >= 2) return `{${keys.slice(0, 6).join(',')}${keys.length > 6 ? ',…' : ''}}`;
    return `{${keys.slice(0, 14).map((k) => `${k}:${shape(v[k], depth + 1)}`).join(', ')}${keys.length > 14 ? `, …+${keys.length - 14}` : ''}}`;
  }
  return typeof v;
};

async function probe(name, path, params = {}, opt = {}) {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const t0 = Date.now();
  let status = 0, body = null, text = '';
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(opt.timeout ?? 20000) });
    status = res.status;
    text = await res.text();
    try { body = JSON.parse(text); } catch { body = text; }
  } catch (e) {
    body = { __fetch_error: String(e) };
  }
  const ms = Date.now() - t0;
  writeFileSync(join(OUT, `${name}.json`), typeof body === 'string' ? body : JSON.stringify(body, null, 2));
  const err = body && (body.error || body.errmsg || body.msg);
  console.log(`\n── ${name}  ${path}  [${status}] ${ms}ms`);
  if (typeof body === 'string') console.log('   raw:', short(body, 200));
  else {
    const keys = Object.keys(body);
    console.log('   keys:', keys.slice(0, 12).join(','));
    if (err) console.log('   msg:', short(err, 200));
    const data = body.data ?? body;
    console.log('   data:', short(shape(data), 420));
  }
  return body;
}

const only = process.argv[2] || 'all';
const want = (k) => only === 'all' || only === k;

// ── A. 登录（lite 身份下是否可用）
let qrKey;
if (want('login')) {
  const k = await probe('A1_login_qr_key', '/login/qr/key');
  qrKey = k?.data?.qrcode ?? k?.data?.key ?? k?.qrcode;
  console.log('   → qrKey =', short(qrKey, 80));
  if (qrKey) {
    const c = await probe('A2_login_qr_create', '/login/qr/create', { key: qrKey, qrimg: 1 });
    const qrUrl = c?.data?.qrcode ?? c?.data?.url;
    const qrImg = c?.data?.qrimg;
    if (qrUrl) console.log('   → qrUrl =', short(qrUrl, 120));
    if (qrImg) {
      const b64 = String(qrImg).replace(/^data:image\/\w+;base64,/, '');
      writeFileSync(join(OUT, 'login_qr.png'), Buffer.from(b64, 'base64'));
      console.log('   → 二维码已存 out/login_qr.png');
    }
    await probe('A3_login_qr_check', '/login/qr/check', { key: qrKey });
  }
  await probe('A4_captcha_sent_shape', '/captcha/sent', { mobile: '13800000000' }, { timeout: 15000 });
}

// ── B. 发现页
if (want('discover')) {
  await probe('B1_home_discover', '/home/discover');
  await probe('B2_discovery_card_recommend', '/discovery/card/recommend');
  await probe('B3_discovery_card_channel', '/discovery/card/channel');
  await probe('B4_discovery_card_lab', '/discovery/card/lab');
}

// ── C. 排行榜
if (want('rank')) {
  const rl = await probe('C1_rank_list', '/rank/list');
  const list = rl?.data?.info ?? rl?.data?.list ?? [];
  const first = Array.isArray(list) ? list[0] : null;
  if (first) {
    const rid = first.rankid ?? first.rankId ?? first.id;
    console.log('   → 第一个榜单 rankid =', rid, ' name =', first.rankname ?? first.name);
    await probe('C2_rank_info', '/rank/info', { rankid: rid });
    await probe('C3_rank_audio', '/rank/audio', { rankid: rid, page: 1, pagesize: 5 });
  }
}

// ── D. 搜索 → 播放地址 → 歌词
if (want('song')) {
  const s = await probe('D1_search', '/search', { keywords: '周杰伦', page: 1, pagesize: 5 });
  const lists = s?.data?.lists ?? [];
  const fl = lists[0]?.songs ?? s?.data?.info ?? [];
  const song = Array.isArray(fl) ? fl[0] : null;
  if (song) {
    console.log('   → 样本:', short({ hash: song.hash, album_audio_id: song.album_audio_id, name: song.name ?? song.songname, singer: song.singer_name ?? song.singername }, 240));
    const h = song.hash, aaid = song.album_audio_id;
    await probe('D2_song_url_128', '/song/url', { hash: h, album_audio_id: aaid, quality: '128' });
    await probe('D3_song_url_flac', '/song/url', { hash: h, album_audio_id: aaid, quality: 'flac' });
    await probe('D4_lyric', '/lyric', { hash: h, album_audio_id: aaid });
    await probe('D5_song_ranking', '/song/ranking', { hash: h });
  }
}

console.log('\n完成，原始响应在 out/');
