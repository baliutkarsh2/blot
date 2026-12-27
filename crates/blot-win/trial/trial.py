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
    r = w.RECT(); h = u.FindWindowW('Blot', None); u.GetWindowRect(h, ctypes.byref(r))
    return (r.left + r.right) / 2, (r.top + r.bottom) / 2, r.right - r.left, r.bottom - r.top
def under(x, y):
    h = u.WindowFromPoint(w.POINT(int(x), int(y))); b = ctypes.create_unicode_buffer(99); u.GetClassNameW(h, b, 99); return b.value
def read(name):
    try: return open(f'{DATA}/{name}', encoding='utf-8').read()
    except OSError: return ''

def carry(item, secs=1.0, hold=.4, tag=None):
    """Drags something from Explorer onto him like a person would."""
    r = item.BoundingRectangle; x, y = r.left + 24, (r.top + r.bottom) / 2
    move(x, y); time.sleep(.3); button(True); time.sleep(.15)
    n = int(secs * 60)
    for i in range(1, n + 1):
        bx, by, *_ = where(); k = i / n; k = k * k * (3 - 2 * k)
        move(x + (bx - x) * k, y + (by - y) * k); time.sleep(1 / 60)
    t = time.time()
    while time.time() - t < hold:
        bx, by, *_ = where(); move(bx, by); time.sleep(.05)
    if tag: shot(tag + '-over')
    print('      letting go over', under(bx, by), [round(v) for v in where()], flush=True)
    button(False)

def belly(tag=None):
    bx, by, *_ = where(); move(bx - 60, by - 60); time.sleep(.2); bx, by, *_ = where(); move(bx, by); time.sleep(.25)
    print('      clicking on', under(bx, by), flush=True); button(True); time.sleep(.12); button(False); time.sleep(.2)
    if tag: time.sleep(.5); shot(tag)

shot('00-before')
os.makedirs(FOOD, exist_ok=True); made = {}
for i in range(6):
    p = f'{FOOD}\\letter {i}.txt'; open(p, 'wb').write(b'hello %d\r\n' % i * 900); made[p] = hashlib.sha256(open(p, 'rb').read()).hexdigest()
subprocess.Popen(['explorer.exe', FOOD]); time.sleep(6)
win = ui.WindowControl(searchDepth=1, ClassName='CabinetWClass'); win.SetFocus()
u.MoveWindow(win.NativeWindowHandle, 60, 40, 760, 420, True); time.sleep(1.5); shot('01-explorer')
print('screen', u.GetSystemMetrics(0), u.GetSystemMetrics(1), 'he is at', where(), flush=True)
for i in range(6):
    p = f'{FOOD}\\letter {i}.txt'; item = win.ListItemControl(Name=os.path.basename(p))
    if not item.Exists(3): item = win.ListItemControl(Name=f'letter {i}')
    if not item.Exists(3): check('found the file in Explorer', False); shot('no-item'); break
    carry(item, secs=[1.0, .5, 1.6, .8, .35, 1.0][i], hold=[.4, .1, 1.0, .0, .0, .6][i], tag=f'1{i}')
    time.sleep(.5); shot(f'1{i}-just-dropped'); time.sleep([2.4, 3, 6, .2, 1, 4][i])
    check(f'letter {i} was eaten', not os.path.exists(p)); belly(f'1{i}-clicked'); time.sleep(2.6)
    back = os.path.exists(p) and hashlib.sha256(open(p, 'rb').read()).hexdigest() == made[p]
    check(f'letter {i} came back the same', back); shot(f'1{i}-after')
time.sleep(1); print(read('blot.txt')); print('meals:', read('meals.txt')); print(len(fails), 'failed'); sys.exit(bool(fails))
