import { readFileSync } from "node:fs";
const d = (n) => JSON.parse(readFileSync(`out/${n}.json`, "utf8"));
const S = (v, n=300) => { const s = typeof v === "string" ? v : JSON.stringify(v); return s?.length > n ? s.slice(0,n)+"…" : s; };

const s = d("D1_search");
console.log("== search data keys:", Object.keys(s.data).join(","));
console.log("== lists len:", s.data.lists.length);
s.data.lists.slice(0,3).forEach((l,i) => console.log(`  lists[${i}] keys:`, Object.keys(l).join(","), "| type:", S(l.type,40), "| songs?", Array.isArray(l.songs) ? l.songs.length : "no"));
const first = s.data.lists.find(l => Array.isArray(l.songs))?.songs?.[0];
console.log("== first song:", S(first, 700));

const ch = d("B3_discovery_card_channel");
console.log("\n== channel err:", S(ch.error_msg, 200), "| status:", ch.status, "| data:", S(ch.data, 200));

const hd = d("B1_home_discover");
console.log("\n== home items:", hd.data.items.map(i => ({ t: i.title ?? i.name ?? i.module_id, keys: Object.keys(i).slice(0,8) })));
