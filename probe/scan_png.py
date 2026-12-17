import struct, sys

path = r'D:\KGMusic\20.1.61.28014\kugou.skn'
data = open(path, 'rb').read()
sig = b'\x89PNG\r\n\x1a\n'
i = 0
found = []
while True:
    i = data.find(sig, i)
    if i < 0:
        break
    # IHDR starts 8 bytes after sig
    try:
        w, h = struct.unpack('>II', data[i+16:i+24])
        found.append((i, w, h))
    except Exception:
        pass
    i += 1
print('PNG count', len(found))
for off, w, h in found:
    if w >= 300 or h >= 100 or (w >= 100 and h >= 40):
        print(hex(off), w, h)
