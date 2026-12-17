// 探针 7：绕开 2 分钟缓存，生成全新二维码
import { writeFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const ts = Date.now();
const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  url.searchParams.set('timestamp', String(ts)); // 破 apicache
  const res = await fetch(url, { signal: AbortSignal.timeout(25000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j };
};

const k = await call('/login/qr/key');
const key = k.json?.data?.qrcode;
console.log('新 qrKey:', key);
const c = await call('/login/qr/create', { key, qrimg: 1, timestamp: ts });
const d = c.json?.data ?? {};
const b64 = String(d.base64 || '').replace(/^data:image\/\w+;base64,/, '');
const png = Buffer.from(b64, 'base64');
writeFileSync('out/login_qr.png', png);
console.log('二维码:', png.length, 'bytes | url:', d.url);
writeFileSync('out/login_session.json', JSON.stringify({ key, url: d.url, created: Date.now() }, null, 2));
