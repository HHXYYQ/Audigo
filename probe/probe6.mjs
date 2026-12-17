// 探针 6：生成登录二维码 + 真实下载一段音频验证 URL
import { writeFileSync, readFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const dfid = JSON.parse(readFileSync('out/probe4.json', 'utf8')).dfid;

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const res = await fetch(url, { signal: AbortSignal.timeout(25000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j, setCookie: res.headers.getSetCookie?.() ?? [] };
};

// ── 1. 真实下载验证
const free = { name: '生日快乐 (网友改编)', hash: '1A0643BDB4FF0CB75FD37796D12CC4CB', mid: '180308451' };
const r = await call('/song/url', { hash: free.hash, album_audio_id: free.mid, quality: '128', cookie: `dfid=${dfid}` });
const audioUrl = r.json?.url?.[0];
console.log('音频地址:', audioUrl?.slice(0, 120));
if (audioUrl) {
  const res = await fetch(audioUrl, { headers: { Range: 'bytes=0-131071' }, signal: AbortSignal.timeout(25000) });
  const buf = Buffer.from(await res.arrayBuffer());
  writeFileSync('out/sample.mp3', buf);
  const head = buf.subarray(0, 4).toString('hex');
  console.log('下载:', res.status, buf.length, 'bytes | 头部 hex:', head, '| 是MP3帧头(ID3或FFFB):', head.startsWith('494433') || head.startsWith('fffb') || head.startsWith('fff3'));
}

// ── 2. 登录二维码
const k = await call('/login/qr/key');
const key = k.json?.data?.qrcode;
console.log('\nqrKey:', key);
const c = await call('/login/qr/create', { key, qrimg: 1 });
const d = c.json?.data ?? {};
console.log('create keys:', Object.keys(d).join(','));
const b64raw = d.base64 || d.qrimg || d.qrcode_img || '';
const b64 = String(b64raw).replace(/^data:image\/\w+;base64,/, '');
if (b64) {
  const png = Buffer.from(b64, 'base64');
  writeFileSync('out/login_qr.png', png);
  console.log('二维码已存 out/login_qr.png', png.length, 'bytes');
} else {
  console.log('没有 base64 图片，只有 url：', d.url);
}
const chk = await call('/login/qr/check', { key });
console.log('当前状态:', JSON.stringify(chk.json));

writeFileSync('out/login_session.json', JSON.stringify({ key, url: d.url, created: Date.now() }, null, 2));
