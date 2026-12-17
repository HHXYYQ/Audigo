import os, re, sys

src = r'D:\KGMusic\20.1.61.28014\kugou.skn'
outdir = r'D:\HJH\YM\Audigo\probe\kugou_skn'
os.makedirs(outdir, exist_ok=True)
data = open(src, 'rb').read()

starts = [m.start() for m in re.finditer(rb'<\?xml', data)]
print('xml starts', len(starts))
for idx, start in enumerate(starts):
    end = data.find(b'</Forms>', start, start + 2_000_000)
    if end < 0:
        end = data.find(b'</Form>', start, start + 2_000_000)
    if end < 0:
        continue
    end += len(b'</Forms>') if data.find(b'</Forms>', start, start + 2_000_000) >= 0 else len(b'</Form>')
    chunk = data[start:end]
    try:
        text = chunk.decode('utf-8', 'ignore')
    except Exception:
        continue
    first = text.splitlines()[0] if text else ''
    # capture Form name root
    m = re.search(r'<Form\s+name="([^"]+)"', text)
    name = m.group(1) if m else f'xml{idx}'
    if re.search(r'lyric|歌词|taskbar|任务栏', text, re.I) or re.search(r'lyric|歌词|taskbar|任务栏', name, re.I):
        fn = os.path.join(outdir, f'{idx:03d}_{re.sub(r"[^A-Za-z0-9_.-]+", "_", name)[:60]}.xml')
        open(fn, 'w', encoding='utf-8').write(text)
        print(hex(start), name, len(chunk), '->', os.path.basename(fn))
