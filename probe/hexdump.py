import sys
data = open(sys.argv[1],'rb').read()
for i in range(0, min(len(data), 512), 16):
    chunk = data[i:i+16]
    print(f'{i:04x}: ' + ' '.join(f'{b:02x}' for b in chunk))
