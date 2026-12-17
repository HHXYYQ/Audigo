import ctypes, sys
from ctypes import wintypes

try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception:
    ctypes.windll.user32.SetProcessDPIAware()

user32 = ctypes.windll.user32
EnumWindows = user32.EnumWindows
EnumWindowsProc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

def get_text(hwnd):
    n = user32.GetWindowTextLengthW(hwnd)
    buf = ctypes.create_unicode_buffer(n + 1)
    user32.GetWindowTextW(hwnd, buf, n + 1)
    return buf.value

def get_class(hwnd):
    buf = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, buf, 256)
    return buf.value

def rect(hwnd):
    r = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(r))
    return (r.left, r.top, r.right, r.bottom)

rows = []
def cb(hwnd, lparam):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    title = get_text(hwnd)
    cls = get_class(hwnd)
    if title or cls:
        rows.append((hwnd, pid.value, cls, title, rect(hwnd), user32.IsWindowVisible(hwnd), user32.GetParent(hwnd)))
    return True
EnumWindows(EnumWindowsProc(cb), 0)

for hwnd, pid, cls, title, r, vis, parent in rows:
    if '歌词' in title or 'Lyric' in title or 'Lyric' in cls:
        print(f"hwnd={hwnd:#x} pid={pid} visible={vis} parent={parent:#x} rect={r} class={cls!r} title={title!r}")

# screenshot target if requested
if len(sys.argv) > 1:
    target = sys.argv[1]
    out = sys.argv[2]
    for hwnd, pid, cls, title, r, vis, parent in rows:
        if title == target:
            from PIL import ImageGrab
            img = ImageGrab.grab(bbox=r)
            img.save(out)
            print('saved', out, img.size)
            break
