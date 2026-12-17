import ctypes, ctypes.wintypes as wt
from ctypes import wintypes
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
        try:
            rows.append((hwnd, pid.value, cls, title, rect(hwnd), user32.IsWindowVisible(hwnd), user32.GetParent(hwnd)))
        except Exception:
            pass
    return True
EnumWindows(EnumWindowsProc(cb), 0)

for hwnd, pid, cls, title, r, vis, parent in rows:
    if pid in (33256, 17220, 26000, 28516, 34344, 34780) or 'lyric' in title.lower() or '歌词' in title or 'Shell_TrayWnd' in cls or 'Tray' in cls:
        print(f"hwnd={hwnd:#x} pid={pid} visible={vis} parent={parent:#x} rect={r} class={cls!r} title={title!r}")
