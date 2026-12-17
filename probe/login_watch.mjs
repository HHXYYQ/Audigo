// 概念版登录监听 + 登录后全链路验证（VIP 领取 → 播放地址）
import { writeFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const VIP_SONG = { name: '发如雪', hash: '1F7E7659B9FFF4FB6F71562A61BBC25F', mid: '32029513' };

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  url.searchParams.set('_t', String(Date.now() + Math.random()));
  const res = await fetch(url, { signal: AbortSignal.timeout(20000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j, setCookie: res.headers.getSetCookie?.() ?? [] };
};
const today = () => { const d = new Date(); const p = (n) => String(n).padStart(2, '0'); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`; };

// ── 1. 生成概念版二维码
const keyRes = await call('/login/qr/key');
const key = keyRes.json?.data?.qrcode;
if (!key) { console.log('FAIL 拿不到 qrKey'); process.exit(1); }
const createRes = await call('/login/qr/create', { key, qrimg: 1 });
const b64 = String(createRes.json?.data?.base64 || '').replace(/^data:image\/\w+;base64,/, '');
writeFileSync('out/login_qr.png', Buffer.from(b64, 'base64'));
console.log(`READY key=${key}`);
console.log(`QR_URL=${createRes.json?.data?.url}`);

// ── 2. 轮询
let token = null, userid = null;
const t0 = Date.now();
let last = -1;
while (Date.now() - t0 < 300000) {
  const r = await call('/login/qr/check', { key });
  const st = r.json?.data?.status;
  if (st !== last) { console.log(`[${Math.round((Date.now() - t0) / 1000)}s] status=${st}`); last = st; }
  if (st === 4) {
    token = r.json?.data?.token;
    userid = r.json?.data?.userid;
    if (!token) {
      const bag = Object.fromEntries(r.setCookie.map((c) => { const s = c.split(';')[0]; const i = s.indexOf('='); return [s.slice(0, i), s.slice(i + 1)]; }));
      token = bag.token; userid = bag.userid;
    }
    break;
  }
  if (st === 0) { console.log('EXPIRED'); process.exit(2); }
  await new Promise((x) => setTimeout(x, 2000));
}
if (!token) { console.log('TIMEOUT'); process.exit(3); }
console.log(`SUCCESS userid=${userid} tokenLen=${token.length}`);
writeFileSync('out/token.json', JSON.stringify({ token, userid, at: new Date().toISOString() }, null, 2));

const cookie = `token=${token};userid=${userid};KUGOU_API_PLATFORM=lite`;
const log = {};

// ── 3. 登录态确认
const me = await call('/user/detail', { cookie });
log.user = { status: me.status, name: me.json?.data?.nickname, vip: me.json?.data?.vip_type ?? me.json?.data?.vip, keys: me.json?.data ? Object.keys(me.json.data).slice(0, 12) : null };
console.log('\n[user/detail]', JSON.stringify(log.user));

// ── 4. VIP 状态
const st = await call('/youth/day/vip', { cookie, receive_day: today() });
log.vipStatus = st.json;
const inner = st.json?.data;
console.log('[youth/day/vip]', JSON.stringify(inner)?.slice(0, 300));

// ── 5. 领取（最多 8 次 × 3h）
const claims = [];
for (let i = 0; i < 8; i++) {
  const c = await call('/youth/vip', { cookie });
  const ok = c.json?.status === 1 && (c.json?.error_code === 0 || c.json?.error_code == null);
  claims.push({ i: i + 1, ok, data: c.json?.data });
  console.log(`[youth/vip ${i + 1}/8]`, ok ? 'OK' : 'STOP', JSON.stringify(c.json?.data)?.slice(0, 160));
  if (!ok) break;
  if (c.json?.data?.remain === 0) break;
  await new Promise((x) => setTimeout(x, 700));
}
log.claims = claims;

// ── 6. 领完再打 VIP 歌
const urls = {};
for (const q of ['128', '320', 'flac']) {
  const u = await call('/song/url', { hash: VIP_SONG.hash, album_audio_id: VIP_SONG.mid, quality: q, cookie });
  const item = Array.isArray(u.json?.data) ? u.json.data[0] : u.json?.data;
  urls[q] = {
    status: u.json?.status, errcode: u.json?.errcode ?? u.json?.error_code,
    url: item?.url ? String(item.url).slice(0, 120) : '',
    bitrate: item?.bitrate, ext: item?.extname, timeLength: item?.timeLength,
  };
  console.log(`[song/url ${q}]`, JSON.stringify(urls[q]).slice(0, 340));
}
log.urls = urls;
writeFileSync('out/after_login.json', JSON.stringify(log, null, 2));
console.log('\nDONE → out/after_login.json');
