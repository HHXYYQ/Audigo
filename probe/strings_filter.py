import sys, re

path = sys.argv[1]
pattern = re.compile(sys.argv[2] if len(sys.argv) > 2 else r'lyric|歌词|taskbar|任务栏|desktop|桌面|widget|bar|form|xml', re.I)
data = open(path, 'rb').read()

def clean(s):
    return ''.join(ch if (0x20 <= ord(ch) < 0xD800 or 0xE000 <= ord(ch) <= 0xFFFD) else ' ' for ch in s)

# UTF-16LE runs
print('--- UTF16 ---')
i = 0
count = 0
while i < len(data) - 3:
    chars = []
    start = i
    while i + 1 < len(data):
        cp = data[i] | (data[i+1] << 8)
        if cp == 0 or cp < 0x20 or 0xD800 <= cp <= 0xDFFF or cp > 0xFFFD:
            break
        chars.append(chr(cp))
        i += 2
    if len(chars) >= 3:
        s = ''.join(chars)
        if pattern.search(s):
            print(f'{start:08x}  {clean(s)[:220]}')
            count += 1
        i += 2
    else:
        i += 1
print('utf16 matches', count)

# ASCII runs
print('--- ASCII ---')
count = 0
for m in re.finditer(rb'[\x20-\x7e]{4,}', data):
    s = m.group().decode('ascii', 'ignore')
    if pattern.search(s):
        print(f'{m.start():08x}  {s[:220]}')
        count += 1
print('ascii matches', count)
