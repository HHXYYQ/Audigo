import re, os, sys

path = r'D:\KGMusic\20.1.61.28014\kugou.dll'
d = open(path, 'rb').read()
for key in [b'TaskbarLyric', b'TaskbarLyricWnd', b'Shell_TrayWnd', b'TaskbarLyricWindow', b'taskbar lyric', b'TaskbarLyricForm']:
    print(key, [hex(m.start()) for m in re.finditer(key, d, re.I)][:10])

# print UTF-16 strings containing TaskbarLyric or 任务栏歌词 nearby
for m in re.finditer(b'TaskbarLyric', d):
    s = max(0, m.start()-200); e = m.start()+300
    chunk = d[s:e]
    for enc in ('utf-16le', 'utf-8'):
        try:
            text = chunk.decode(enc, 'ignore')
            clean = ''.join(ch if ch.isprintable() else ' ' for ch in text)
            print(hex(m.start()), enc, clean[-250:])
            break
        except Exception:
            pass
