import re, sys

path = r'D:\KGMusic\20.1.61.28014\kugou.dll'
d = open(path, 'rb').read()
start = 0x1da7800
end = 0x1da9600
chunk = d[start:end]
text = chunk.decode('utf-16le', 'ignore')
# print printable runs >= 4 chars
for m in re.finditer(r'[ -~\u4e00-\u9fff\u3000-\u303f]{4,}', text):
    s = m.group(0).strip()
    if s:
        print(s)
