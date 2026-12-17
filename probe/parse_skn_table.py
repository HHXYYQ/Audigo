import struct

path = r'D:\KGMusic\20.1.61.28014\kugou.skn'
d = open(path, 'rb').read()
count = struct.unpack_from('<I', d, 0)[0]
print('count', count)

p = 8
entries = []
for i in range(count):
    nlen = d[p]
    p += 1
    name = d[p:p+nlen].decode('utf-16le', 'ignore')
    p += nlen
    off, size = struct.unpack_from('<II', d, p)
    p += 8
    entries.append((name, off, size))

print('end table', hex(p), 'names', len(entries))
for name, off, size in entries:
    if '歌词' in name or 'Lyric' in name or 'lyric' in name:
        print(repr(name), hex(off), size)
