"""Puts a second screen in a few places, carries him over with a real mouse, feeds
him there and unplugs it while he is on it. Only for a spare computer that has the
sample display driver. The first argument is the program that plugs it in."""
import ctypes, os, subprocess, sys, time
from ctypes import wintypes as w
from PIL import ImageGrab
import psutil, uiautomation as ui
import win32api, win32con

u = ctypes.windll.user32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
PLUG, SHOTS, FOOD = sys.argv[1], sys.argv[2], r'C:\food'
os.makedirs(SHOTS, exist_ok=True); os.makedirs(FOOD, exist_ok=True)
fails = []; name = 'start'

def shot(tag): ImageGrab.grab(all_screens=True).save(f'{SHOTS}/{name}-{tag}.png')
def check(what, ok):
    print(('ok    ' if ok else 'FAIL  ') + what, '' if ok else f'(he is at {where()})', flush=True)
    if not ok: fails.append(f'{name}, {what}'); shot(f'fail-{len(fails)}')
def move(x, y): u.SetCursorPos(int(x), int(y)); u.mouse_event(1, 0, 0, 0, 0)
def button(down): u.mouse_event(2 if down else 4, 0, 0, 0, 0)
def right(): u.mouse_event(8, 0, 0, 0, 0); u.mouse_event(16, 0, 0, 0, 0)
def key(k): u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0); time.sleep(.25)
def box(h): r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def middle(r): return (r[0] + r[2]) / 2, (r[1] + r[3]) / 2
def where(): return middle(box(u.FindWindowW('Blot', None)))
def inside(p, r): return r[0] <= p[0] <= r[2] and r[1] <= p[1] <= r[3]
def still():
    for _ in range(60):
        a = where(); time.sleep(.6); b = where()
        if abs(a[0] - b[0]) < 3 and abs(a[1] - b[1]) < 30: return b
    print('      he never stands still'); return where()
def glide(a, b, secs):
    n = max(2, int(secs * 60))
    for i in range(1, n + 1):
        k = i / n; k = k * k * (3 - 2 * k); move(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k); time.sleep(1 / 60)
def carry(to, tag=None):
    at = still(); move(*at); time.sleep(.3); at = where(); move(*at); time.sleep(.1); button(True); time.sleep(.25)
    glide(at, to, 1.2); time.sleep(.3)
    if tag: shot(tag)
    button(False)

def screens():
    out = []
    for m, _, _ in win32api.EnumDisplayMonitors():
        i = win32api.GetMonitorInfo(m); x, y = w.UINT(), w.UINT()
        ctypes.windll.shcore.GetDpiForMonitor(int(m), 0, ctypes.byref(x), ctypes.byref(y))
        out.append((i['Device'], i['Monitor'], i['Work'], x.value * 100 // 96))
    return out
def second():
    first = win32api.GetMonitorInfo(win32api.MonitorFromPoint((0, 0), 1))['Device']
    return next((s for s in screens() if s[0] != first), None)

def place(device, width, height, x, y):
    d = win32api.EnumDisplaySettings(device, win32con.ENUM_CURRENT_SETTINGS)
    d.PelsWidth, d.PelsHeight, d.Position_x, d.Position_y = width, height, x, y
    d.Fields = win32con.DM_POSITION | win32con.DM_PELSWIDTH | win32con.DM_PELSHEIGHT
    print('      put it there', win32api.ChangeDisplaySettingsEx(device, d, win32con.CDS_UPDATEREGISTRY), flush=True)

def magnify(device, steps):
    """What the slider in Settings does for one screen. Counts from the size Windows recommends."""
    paths, modes = w.UINT(), w.UINT(); u.GetDisplayConfigBufferSizes(2, ctypes.byref(paths), ctypes.byref(modes))
    p, m = (ctypes.c_ubyte * (72 * paths.value))(), (ctypes.c_ubyte * (64 * modes.value))()
    u.QueryDisplayConfig(2, ctypes.byref(paths), p, ctypes.byref(modes), m, None)
    for i in range(paths.value):
        who = bytes(p[72 * i:72 * i + 12])
        q = ctypes.create_string_buffer((1).to_bytes(4, 'little') + (84).to_bytes(4, 'little') + who + bytes(64), 84)
        u.DisplayConfigGetDeviceInfo(q)
        if q.raw[20:].decode('utf-16le').split('\0')[0] != device: continue
        s = ctypes.create_string_buffer((-4).to_bytes(4, 'little', signed=True) + (24).to_bytes(4, 'little') + who + steps.to_bytes(4, 'little', signed=True), 24)
        print('      magnified', u.DisplayConfigSetDeviceInfo(s), flush=True)

def explorer(r):
    subprocess.Popen(['explorer.exe', FOOD]); time.sleep(5)
    win = ui.WindowControl(searchDepth=1, ClassName='CabinetWClass'); win.SetFocus()
    u.MoveWindow(win.NativeWindowHandle, r[0], r[1], r[2] - r[0], r[3] - r[1], True); time.sleep(.6)
    u.MoveWindow(win.NativeWindowHandle, r[0], r[1], r[2] - r[0], r[3] - r[1], True); time.sleep(1.5)
    return win

print(screens(), 'he is at', where(), flush=True); shot('alone')
for name, width, height, x, y, steps in [('right', 1920, 1080, 1920, 0, 0), ('left', 1920, 1080, -1920, -140, 2), ('above', 1600, 900, 100, -900, 1)]:
    print(f'\n== {name}, {width} by {height} at {x} {y}, {steps} steps bigger', flush=True)
    plug = subprocess.Popen([PLUG], creationflags=subprocess.CREATE_NEW_CONSOLE); time.sleep(7)
    if not second(): u.SetDisplayConfig(0, None, 0, None, 0x84); time.sleep(4)
    if not second(): check('the screen is there', False); print(screens()); break
    device = second()[0]; place(device, width, height, x, y); time.sleep(2); magnify(device, steps); time.sleep(3)
    print(screens(), flush=True)
    _, full, work, percent = second(); k = percent / 100
    floor = (full[0], work[3] - 190 * max(k, 1), full[2], full[3])
    u.ShowWindow(u.FindWindowW('ConsoleWindowClass', None), 6)

    carry(middle(full), 'held'); time.sleep(3)
    check('he lands on the second screen', inside(where(), floor)); shot('landed')

    p = f'{FOOD}\\{name}.txt'; open(p, 'w').write('hello ' + name)
    win = explorer((full[0] + 60, full[1] + 200, full[0] + 60 + int(800 * k), full[1] + 200 + int(420 * k)))
    item = win.ListItemControl(Name=name + '.txt')
    if not item.Exists(2): item = win.ListItemControl(Name=name)
    b = item.BoundingRectangle; frm = (b.left + 24, (b.top + b.bottom) / 2)
    at = still(); move(*frm); time.sleep(.3); button(True); time.sleep(.15); glide(frm, at, .8)
    for _ in range(8): move(*where()); time.sleep(.05)
    button(False); time.sleep(1.5); shot('fed'); check('he eats there', not os.path.exists(p))
    words = u.FindWindowW('BlotWords', None)
    for _ in range(50):
        if u.IsWindowVisible(words): break
        time.sleep(.1)
    check('and talks there', bool(u.IsWindowVisible(words)) and inside(middle(box(words)), full)); print('      his words are at', box(words))
    at = still(); move(*at); time.sleep(.3); button(True); time.sleep(.12); button(False); time.sleep(2.6)
    check('a click on his belly brings it back', os.path.exists(p) and open(p).read() == 'hello ' + name)

    top = box(win.NativeWindowHandle); carry((top[0] + 520 * k, top[1] - 90 * k)); time.sleep(3); shot('window')
    at = where(); check('he stands on a window there', top[0] <= at[0] <= top[2] and top[1] - 190 * k <= at[1] <= top[1] + 10)
    win.GetWindowPattern().Close(); time.sleep(3); check('and falls when it closes', inside(where(), floor))

    at = still(); move(*at); time.sleep(.3); right(); time.sleep(1); shot('menu')
    menu = u.FindWindowW('#32768', None); check('his menu opens there', bool(menu) and bool(u.IsWindowVisible(menu)) and inside(middle(box(menu)), full))
    entry = ui.MenuItemControl(searchDepth=3, SubName='Turn into'); sheet = u.FindWindowW('BlotSheet', None)
    if entry.Exists(2): entry.Click(simulateMove=False); time.sleep(2.5); shot('everyone')
    sheet = u.FindWindowW('BlotSheet', None); check('the window with everyone opens there', bool(sheet) and bool(u.IsWindowVisible(sheet)) and inside(middle(box(sheet)), full))
    key(0x1B); key(0x1B); time.sleep(1)

    if not inside(where(), full): print('      he walked off, so he is carried back'); carry(middle(full)); time.sleep(3)
    plug.kill(); plug.wait(); time.sleep(6); print(screens(), flush=True)
    if second(): check('the screen is gone', False); break
    check('unplugged, and he is back on the first', inside(where(), screens()[0][1])); shot('unplugged')
    check('he still runs', bool(u.FindWindowW('Blot', None)))
name = 'asleep'
# A computer that sleeps stops everything and goes on later as if nothing had happened.
him = next(p for p in psutil.process_iter(['name']) if p.info['name'].lower() == 'blot.exe')
print('\n== asleep for 75 seconds', flush=True); him.suspend(); time.sleep(75); him.resume(); time.sleep(3)
spent = sum(him.cpu_times()[:2]); time.sleep(10); spent = sum(him.cpu_times()[:2]) - spent; print(f'      {spent * 10:.1f}% of one core afterwards')
check('he runs again and is not in a hurry', spent < 3); full = screens()[0][1]; check('he is where he can be seen', inside(where(), full))
p = f'{FOOD}\\asleep.txt'; open(p, 'w').write('hello asleep'); win = explorer((60, 200, 860, 620)); item = win.ListItemControl(Name='asleep.txt')
if not item.Exists(2): item = win.ListItemControl(Name='asleep')
b = item.BoundingRectangle; frm = (b.left + 24, (b.top + b.bottom) / 2)
at = still(); move(*frm); time.sleep(.3); button(True); time.sleep(.15); glide(frm, at, .8)
for _ in range(8): move(*where()); time.sleep(.05)
button(False); time.sleep(1.5); check('he still eats', not os.path.exists(p))
at = still(); move(*at); time.sleep(.3); button(True); time.sleep(.12); button(False); time.sleep(2.6); check('and gives it back', os.path.exists(p)); shot('end')
print(len(fails), 'failed', fails); sys.exit(bool(fails))
