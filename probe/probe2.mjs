// 探针 2：用 lite 搜索拿到的真实字段，打播放地址 / 歌词 / 特权
import { readFileSync, writeFileSync } from 'node:fs';

const BASE = 'http://127.0.0.1:3521';
const search = JSON.parse(readFileSync('out/D1_search.json', 'utf8'));
const songs = search.data.lists.slice(0, 3);

const call = async (path, params) => {
  const url = new URL(BASE + path);
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null) url.searchParams.set(k, v);
  const t0 = Date.now();
  const res = await fetch(url, { signal: AbortSignal.timeout(20000) });
  const text = await res.text();
  let json; try { json = JSON.parse(text); } catch { json = text; }
  return { status: res.status, ms: Date.now() - t0, json };
};

const brief = (o, n = 400) => {
  const s = typeof o === 'string' ? o : JSON.stringify(o);
  return s?.length > n ? s.slice(0, n) + '…' : s;
};

const results = { songs: [], probes: [] };

for (const s of songs) {
  const info = {
    name: s.SongName,
    singer: s.SingerName,
    hash: s.FileHash,
    mixSongId: s.MixSongID,
    audioid: s.Audioid,
    albumId: s.AlbumID,
    duration: s.Duration,
    privilege: s.Privilege,
    payType: s.PayType,
    heat: s.HeatLevel,
    qualityLevel: s.QualityLevel,
    sq: s.SQFileHash ? 'has SQ' : '-',
    hq: s.HQFileHash ? 'has HQ' : '-',
  };
  console.log('\n════', info.name, '/', info.singer);
  console.log('   ', brief(info, 500));

  for (const q of ['128', 'flac']) {
    const r = await call('/song/url', { hash: s.FileHash, album_audio_id: s.MixSongID, quality: q });
    const d = r.json?.data;
    const item = Array.isArray(d) ? d[0] : d?.url ? d : null;
    const url = item?.url ?? item?.play_url ?? '';
    const out = {
      status: r.status, ms: r.ms,
      keys: r.json && typeof r.json === 'object' ? Object.keys(r.json).join(',') : typeof r.json,
      urlHead: String(url).slice(0, 90),
      urlLen: String(url).length,
      bitrate: item?.bitrate, ext: item?.extname ?? item?.ext,
      filesize: item?.filesize, free_part: item?.free_part ?? item?.freePart,
      errcode: r.json?.error_code ?? r.json?.errcode, errmsg: r.json?.error_msg ?? r.json?.errmsg,
      raw: !url ? brief(r.json, 500) : undefined,
    };
    console.log(`   [url ${q}]`, brief(out, 460));
    results.probes.push({ song: info.name, kind: `url_${q}`, ...out });
  }

  const ly = await call('/lyric', { hash: s.FileHash, album_audio_id: s.MixSongID });
  const ld = ly.json?.data;
  console.log('   [lyric]', ly.status, ly.ms + 'ms', 'keys=', ly.json && typeof ly.json === 'object' ? Object.keys(ly.json).join(',') : '-', '| data keys=', ld && typeof ld === 'object' ? Object.keys(ld).join(',') : brief(ld, 200));
  if (ld) {
    for (const k of Object.keys(ld)) {
      const v = ld[k];
      if (typeof v === 'string' && v.length > 40) console.log(`       ${k}: ${brief(v.replace(/\n/g, '\\n'), 150)}`);
    }
  }
  results.probes.push({ song: info.name, kind: 'lyric', status: ly.status, keys: ld ? Object.keys(ld) : null });

  const pv = await call('/privilege/lite', { hash: s.FileHash, album_audio_id: s.MixSongID });
  console.log('   [privilege/lite]', pv.status, brief(pv.json?.data ?? pv.json, 300));

  results.songs.push(info);
}

// 未登录时账号接口的表现
const u = await call('/user/detail', {});
console.log('\n[user/detail 未登录]', u.status, brief(u.json, 300));

writeFileSync('out/probe2.json', JSON.stringify(results, null, 2));
console.log('\n→ out/probe2.json');
