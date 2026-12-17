// 探针 8：发现页细节 —— channel 补 dfid 重试 / home 内容 / 榜单列表
import { readFileSync, writeFileSync } from 'node:fs';
const BASE = 'http://127.0.0.1:3521';
const { dfid } = JSON.parse(readFileSync('out/probe4.json', 'utf8'));
const ts = Date.now();

const call = async (path, params = {}) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  url.searchParams.set('ts', String(ts));
  const res = await fetch(url, { signal: AbortSignal.timeout(25000) });
  const t = await res.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  return { status: res.status, json: j };
};
const brief = (o, n = 260) => { const s = typeof o === 'string' ? o : JSON.stringify(o); return s?.length > n ? s.slice(0, n) + '…' : s; };

console.log('── card/channel 带 dfid 重试');
const ch = await call('/discovery/card/channel', { cookie: `dfid=${dfid}` });
console.log('  ', ch.status, brief(ch.json, 300));

console.log('\n── card/lab 带 dfid');
const lab = await call('/discovery/card/lab', { cookie: `dfid=${dfid}` });
console.log('  ', lab.status, 'list=', lab.json?.data?.list?.length, 'title=', lab.json?.data?.card_info?.card_title);
(lab.json?.data?.list ?? []).slice(0, 9).forEach((x, i) => console.log(`    [${i}]`, brief({ id: x.id ?? x.channel_id, name: x.name ?? x.channel_name ?? x.title, type: x.type }, 160)));

console.log('\n── home/discover 内容');
const hd = await call('/home/discover', { cookie: `dfid=${dfid}` });
const items = hd.json?.data?.items ?? [];
console.log('   items=', items.length);
items.forEach((it, i) => {
  const s = it.song_info;
  console.log(`    [${i}] item_type=${it.item_type} alg=${brief(it.alg_path, 40)} | song=${s?.name ?? s?.songname ?? '-'} / ${s?.singer_name ?? s?.singername ?? '-'} | keys=${Object.keys(it).join(',')}`);
});

console.log('\n── card/recommend 结构');
const rc = await call('/discovery/card/recommend', { cookie: `dfid=${dfid}` });
const d = rc.json?.data ?? {};
console.log('   responses=', d.responses?.length, 'card_rank=', d.card_rank?.length);
(d.responses ?? []).forEach((r, i) => {
  const dd = r?.data?.data ?? r?.data ?? r;
  console.log(`    resp[${i}] keys=${Object.keys(r).join(',')} | card_title=${dd?.card_info?.card_title ?? r?.card_title ?? '-'} | list=${dd?.list?.length ?? '-'}`);
});
console.log('   card_rank 前 6:', (d.card_rank ?? []).slice(0, 6).map((x) => `${x.rankid}:${x.rankname}`).join(' | '));

console.log('\n── 榜单列表前 10');
const rl = await call('/rank/list', { cookie: `dfid=${dfid}` });
(rl.json?.data?.info ?? []).slice(0, 10).forEach((x) => console.log(`    ${x.rankid}  ${x.rankname}`));

writeFileSync('out/discover_detail.json', JSON.stringify({ channel: ch.json, lab: lab.json, home: hd.json, card: rc.json }, null, 2));
