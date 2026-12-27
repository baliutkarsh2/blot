"""Lives with an installed Blot for a few minutes, using a real mouse and a real
Explorer window. It takes over the pointer, so only run it on a spare computer."""
import ctypes, glob, hashlib, os, subprocess, sys, time
from ctypes import wintypes as w
from PIL import ImageGrab
import uiautomation as ui

u = ctypes.windll.user32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
SHOTS = sys.argv[1]; os.makedirs(SHOTS, exist_ok=True)
DATA = os.environ['LOCALAPPDATA'] + r'\Blot'; FOOD = r'C:\food'
fails = []

def shot(name): ImageGrab.grab().save(f'{SHOTS}/{name}.png')
def check(what, ok): print(('ok    ' if ok else 'FAIL  ') + what, flush=True); fails.extend([] if ok else [what])
def move(x, y): u.SetCursorPos(int(x), int(y)); u.mouse_event(1, 0, 0, 0, 0)
def button(down): u.mouse_event(2 if down else 4, 0, 0, 0, 0)
def where():
    """His middle. A file that flies out of his mouth is in the same window, and then he is where he was."""
    global seen
    r = w.RECT(); h = u.FindWindowW('Blot', None); u.GetWindowRect(h, ctypes.byref(r)); k = u.GetDpiForSystem() / 96
    if r.bottom - r.top < 190 * k or not seen: seen = ((r.left + r.right) / 2, (r.top + r.bottom) / 2, r.right - r.left, r.bottom - r.top)
    return seen
seen = None
def under(x, y):
    h = u.WindowFromPoint(w.POINT(int(x), int(y))); b = ctypes.create_unicode_buffer(99); u.GetClassNameW(h, b, 99); return b.value
def read(name):
    try: return open(f'{DATA}/{name}', encoding='utf-8').read()
    except OSError: return ''

def carry(item, secs=1.0, hold=.4, off=(0, 0), tag=None):
    """Drags something from Explorer onto him like a person would."""
    r = item.BoundingRectangle; x, y = r.left + 24, (r.top + r.bottom) / 2
    move(x, y); time.sleep(.3); button(True); time.sleep(.15)
    n = int(secs * 60)
    for i in range(1, n + 1):
        bx, by, *_ = where(); bx += off[0]; by += off[1]; k = i / n; k = k * k * (3 - 2 * k)
        move(x + (bx - x) * k, y + (by - y) * k); time.sleep(1 / 60)
    t = time.time()
    while time.time() - t < hold:
        bx, by, *_ = where(); bx += off[0]; by += off[1]; move(bx, by); time.sleep(.05)
    if tag: shot(tag + '-over')
    print('      letting go over', under(bx, by), [round(v) for v in where()], flush=True)
    button(False)

def belly(hold=.12, shake=0, tag=None):
    bx, by, *_ = where(); move(bx - 60, by - 60); time.sleep(.2); bx, by, *_ = where(); move(bx, by); time.sleep(.25)
    print('      clicking on', under(bx, by), 'for', hold, 's, moving', shake, flush=True)
    button(True); time.sleep(hold / 2); move(bx + shake, by); time.sleep(hold / 2); button(False); time.sleep(.2)
    if tag: time.sleep(.5); shot(tag)

def words():
    h = u.FindWindowW('BlotWords', None); r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
    return ((r.left + r.right) / 2, (r.top + r.bottom) / 2) if h and u.IsWindowVisible(h) else None

def key(k): u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0); time.sleep(.25)

shot('00-before')
d = FOOD + r'\album'; os.makedirs(d); open(d + r'\one.txt', 'w').write('one'); made = {}
for i in range(13):
    p = f'{FOOD}\\letter {i}.txt'; open(p, 'wb').write(b'hello %d\r\n' % i * 900); made[p] = hashlib.sha256(open(p, 'rb').read()).hexdigest()
subprocess.Popen(['explorer.exe', FOOD]); time.sleep(6)
win = ui.WindowControl(searchDepth=1, ClassName='CabinetWClass'); win.SetFocus()
k = u.GetDpiForSystem() / 96; u.MoveWindow(win.NativeWindowHandle, 60, 40, int(760 * k), int(480 * k), True); time.sleep(1.5); shot('01-explorer')
print('scale', u.GetDpiForSystem(), 'screen', u.GetSystemMetrics(0), u.GetSystemMetrics(1), 'he is at', where(), flush=True)
def find(name):
    item = win.ListItemControl(Name=name)
    if not item.Exists(2): item = win.ListItemControl(Name=os.path.splitext(name)[0])
    if not item.Exists(3): return None
    # A list that has scrolled leaves its heading where the file was.
    for _ in range(12):
        top = win.HeaderControl().BoundingRectangle.bottom if win.HeaderControl().Exists(1) else 0; r = item.BoundingRectangle
        if r.top >= top and r.bottom <= win.BoundingRectangle.bottom - 60: break
        move((r.left + r.right) / 2, win.BoundingRectangle.bottom - 120); u.mouse_event(0x800, 0, 0, 120 if r.top < top else -120, 0); time.sleep(.5)
    return item

HOLD, SHAKE, OFF = [.1, .6, 1.0, 1.8, .3, .1], [0, 3, 6, 10, 4, 0], [(0, 0), (22, 0), (-24, -6), (0, -30), (12, 18), (0, 0)]
for i in range(13):
    p = f'{FOOD}\\letter {i}.txt'; item = find(os.path.basename(p))
    if not item: check('found the file in Explorer', False); shot('no-item'); break
    n = min(i, 5); carry(item, secs=[.8, .5, 1.2, .8, .35, .8][n], hold=[.4, .1, .6, .0, .0, .4][n], off=OFF[n])
    time.sleep([4, 1.5, 6, .2, 1, 3 + i * .117][n]); shot(f'1{i}-fed')
    check(f'letter {i} was eaten', not os.path.exists(p))
    if i >= 5:
        # The rest of them by a click on what he says.
        at = words(); check('he says how to get it back', at is not None)
        if at: move(*at); time.sleep(.2); button(True); time.sleep(.05 + i % 3 * .09); button(False)
    else: belly(HOLD[i], SHAKE[i])
    time.sleep(2.6); back = os.path.exists(p) and hashlib.sha256(open(p, 'rb').read()).hexdigest() == made[p]
    check(f'letter {i} came back the same', back)

for turn in (1, 2):
    item = find('album')
    if not item: check('found the folder', False); break
    carry(item, .7, .2); time.sleep(1.2); shot(f'2{turn}-folder'); check(f'folder, drop {turn}', os.path.exists(d) == (turn == 1)); time.sleep(2)
belly(); time.sleep(3); check('the folder is back', os.path.exists(d + r'\one.txt'))

bx, by, *_ = where(); move(bx, by); time.sleep(.3); u.mouse_event(8, 0, 0, 0, 0); u.mouse_event(16, 0, 0, 0, 0); time.sleep(1); shot('30-menu')
for _ in range(20): key(0x28)
key(0x1B); time.sleep(.5)
bx, by, *_ = where(); move(bx, by); time.sleep(.3); u.mouse_event(8, 0, 0, 0, 0); u.mouse_event(16, 0, 0, 0, 0); time.sleep(.8); key(0x54); time.sleep(.6); shot('31-tricks'); key(0x27); time.sleep(.4); shot('32-tricks'); key(0x28); key(0x0D); time.sleep(.45); shot('33-trick'); time.sleep(2)

# He may be up in the air when somebody clicks.
def his_menu():
    h = u.FindWindowW('#32768', None); pid = w.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(pid)); him = w.DWORD(); u.GetWindowThreadProcessId(u.FindWindowW('Blot', None), ctypes.byref(him))
    return bool(h) and u.IsWindowVisible(h) and pid.value == him.value
def right(): u.mouse_event(8, 0, 0, 0, 0); u.mouse_event(16, 0, 0, 0, 0)
def aim():
    # Drops that fly off him make his window bigger, so the smallest one counts. He may also be walking, or up on the edge of the screen.
    for _ in range(12):
        seen = []
        for _ in range(16): seen.append(where()); time.sleep(.05)
        x, y = min(seen, key=lambda r: r[2] * r[3])[:2]; move(x, y); time.sleep(.3)
        if max(r[0] for r in seen) - min(r[0] for r in seen) < 12 and under(x, y) == 'Blot' and y > u.GetSystemMetrics(1) * .8: break
    return x, y
for n, late in enumerate([.1, .15, .2, .25, .3, .35, .4, .45, .5, .55]):
    bx, by = aim(); right(); time.sleep(.8); key(0x54); time.sleep(.4); key(0x27); u.keybd_event(0x0D, 0, 0, 0); u.keybd_event(0x0D, 0, 2, 0)
    time.sleep(late); r = where(); on = under(bx, by); right(); time.sleep(.6); shot(f'4{n}-in-the-air')
    check(f'his menu opens {late} s into a hop, pointer {bx, by} on {on}, his window {[round(v) for v in r]}', his_menu()); key(0x1B); key(0x1B); time.sleep(1.5)
print(read('blot.txt')); print(read('settings.txt')); print('meals:', read('meals.txt')); print(len(fails), 'failed', fails); sys.exit(bool(fails))
