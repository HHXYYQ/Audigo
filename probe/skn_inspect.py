import struct, sys, re

path = sys.argv[1]
data = open(path, 'rb').read()
print('size', len(data))
print('head', data[:64].hex(' '))

# UTF-16LE strings
out = []
i = 0
while i < len(data) - 4:
    # try decode a run of utf-16le chars
    start = i
    chars = []
    while i + 1 < len(data):
        cp = data[i] | (data[i+1] << 8)
        if cp == 0 or cp < 0x20 or cp > 0xFFFD:
            break
        chars.append(chr(cp))
        i += 2
    if len(chars) >= 4:
        s = ''.join(chars)
        if re.search(r'[A-Za-z\u4e00-\u9fff]', s) and not s.startswith('\\x'):
            out.append((start, s))
        # skip terminator
        i += 2
    else:
        i += 1

for off, s in out[:120]:
    print(f'{off:08x}  {s[:180]}')
print('utf16 strings', len(out))
