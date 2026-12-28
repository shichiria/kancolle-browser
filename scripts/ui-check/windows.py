"""List and capture the windows of the isolated debug build (Windows only).

python windows.py list                      windows of the app, topmost first
python windows.py shot LABEL OUT.png        one window alone, never what is around it
python windows.py game OUT.png [TITLE=PNG]  the game window with its overlays, each
                                            drawn from a transparent picture of its page
python windows.py front|minimize|restore|close LABEL
python windows.py move LABEL X Y            put a window somewhere
python windows.py at X Y                    window that gets a click there
python windows.py foreground                title of the active window, if it is ours

Refuses to run unless the isolated build is the only one of its kind: the
everyday application has the same file name and the same window titles.
"""
import ctypes
import json
import os
import sys
import urllib.request
from ctypes import wintypes

user32 = ctypes.windll.user32
user32.GetDC.restype = ctypes.c_void_p
for name in ("CreateCompatibleDC", "CreateCompatibleBitmap", "SelectObject"):
    getattr(ctypes.windll.gdi32, name).restype = ctypes.c_void_p
ctypes.windll.shcore.SetProcessDpiAwareness(2)
EXE = "kancolle-browser.exe"


def pid_of(hwnd):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return pid.value


def isolated_build_runs():
    """Its WebView answers on the debugging port noted in its own data folder."""
    folder = os.environ.get("UI_CHECK_IDENTIFIER", "com.eo.kancolle-browser.uitest")
    note = os.path.join(os.environ["LOCALAPPDATA"], folder, "EBWebView", "DevToolsActivePort")
    try:
        with open(note, encoding="utf-8") as file:
            port = int(file.readline())
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version", timeout=2) as answer:
            return "webSocketDebuggerUrl" in json.load(answer)
    except (OSError, ValueError):
        return False


def exe_of(hwnd):
    handle = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid_of(hwnd))
    name = ctypes.create_unicode_buffer(520)
    size = wintypes.DWORD(520)
    ctypes.windll.kernel32.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(size))
    ctypes.windll.kernel32.CloseHandle(handle)
    return name.value.rsplit("\\", 1)[-1]


def describe(hwnd):
    title = ctypes.create_unicode_buffer(200)
    user32.GetWindowTextW(hwnd, title, 200)
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    client = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(client))
    origin = wintypes.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(origin))
    style = user32.GetWindowLongW(hwnd, -20) & 0xFFFFFFFF
    return {
        "hwnd": hwnd,
        "pid": pid_of(hwnd),
        "title": title.value,
        "rect": [rect.left, rect.top, rect.right, rect.bottom],
        "client": [origin.x, origin.y, origin.x + client.right, origin.y + client.bottom],
        "visible": bool(user32.IsWindowVisible(hwnd)),
        "minimized": bool(user32.IsIconic(hwnd)),
        "topmost": bool(style & 0x8),
        "clickthrough": bool(style & 0x20),
        "owned": bool(user32.GetWindow(hwnd, 4)),
    }


def app_windows():
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(hwnd, _):
        if exe_of(hwnd) == EXE:
            window = describe(hwnd)
            if window["title"]:
                found.append(window)
        return True

    user32.EnumWindows(visit, 0)
    if len({window["pid"] for window in found}) > 1:
        sys.exit("another kancolle-browser.exe is running; close it before the checks")
    return found


def find(title):
    return next(window for window in app_windows() if window["title"] == title)


def picture(window):
    """Draw one window off screen, so nothing else on the desktop is captured."""
    from PIL import Image

    gdi32 = ctypes.windll.gdi32
    left, top, right, bottom = window["client"]
    width, height = right - left, bottom - top
    handle = ctypes.c_void_p
    screen = handle(user32.GetDC(0))
    memory = handle(gdi32.CreateCompatibleDC(screen))
    bitmap = handle(gdi32.CreateCompatibleBitmap(screen, width, height))
    gdi32.SelectObject(memory, bitmap)
    user32.PrintWindow(handle(window["hwnd"]), memory, 3)  # client area, full content
    header = (ctypes.c_uint32 * 10)(40, width, -height & 0xFFFFFFFF, 1 | 32 << 16)
    pixels = ctypes.create_string_buffer(width * height * 4)
    gdi32.GetDIBits(memory, bitmap, 0, height, pixels, header, 0)
    gdi32.DeleteObject(bitmap)
    gdi32.DeleteDC(memory)
    user32.ReleaseDC(0, screen)
    return Image.frombuffer("RGBA", (width, height), pixels, "raw", "BGRA", 0, 1).copy()


def game_picture(pages):
    from PIL import Image

    game = find("KanColle")
    result = picture(game)
    result.putalpha(255)
    # Windows are listed topmost first; draw the overlays from the bottom up.
    for window in reversed(app_windows()):
        if window["owned"] and window["visible"] and window["title"] in pages:
            offset = tuple(window["client"][axis] - game["client"][axis] for axis in (0, 1))
            result.alpha_composite(Image.open(pages[window["title"]]).convert("RGBA"), offset)
    return result.convert("RGB")


def main(command, *args):
    if not isolated_build_runs():
        sys.exit("the isolated build is not running (see scripts/ui-check/README.md)")
    if command == "list":
        print(json.dumps(app_windows(), ensure_ascii=False))
    elif command == "shot":
        picture(find(args[0])).convert("RGB").save(args[1])
    elif command == "game":
        game_picture(dict(page.split("=", 1) for page in args[1:])).save(args[0])
    elif command == "at":
        point = wintypes.POINT(int(args[0]), int(args[1]))
        window = user32.GetAncestor(user32.WindowFromPoint(point), 2)
        found = describe(window) if exe_of(window) == EXE else {"title": "(another application)"}
        print(json.dumps(found, ensure_ascii=False))
    elif command == "foreground":
        # Never print the title of somebody else's window.
        active = user32.GetForegroundWindow()
        print(describe(active)["title"] if exe_of(active) == EXE else "(another application)")
    elif command == "move":
        user32.SetWindowPos(find(args[0])["hwnd"], 0, int(args[1]), int(args[2]), 0, 0, 0x15)
    else:
        hwnd = find(args[0])["hwnd"]
        {
            "front": lambda: user32.SetForegroundWindow(hwnd),
            "minimize": lambda: user32.ShowWindow(hwnd, 6),
            "restore": lambda: user32.ShowWindow(hwnd, 9),
            "close": lambda: user32.PostMessageW(hwnd, 0x10, 0, 0),
        }[command]()


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(*sys.argv[1:])
