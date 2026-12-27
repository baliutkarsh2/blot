"""Throws files at Blot in a hurry and says where each one ended up. With "plain"
it throws them at an ordinary window instead, to see what Windows itself does.
It takes over the pointer, so only run it on a spare computer."""
import collections, ctypes, os, subprocess, sys, time
from ctypes import wintypes as w
from PIL import ImageGrab
import uiautomation as ui

u = ctypes.windll.user32
ctypes.windll.shcore.SetProcessDpiAwareness(2)
WHO = sys.argv[1]; FOOD = r'C:\food'; GOT = r'C:\got.txt'; DESK = os.path.expanduser(r'~\Desktop')

if WHO == 'window':
    import pythoncom, win32api, win32con, win32gui
    from win32com.server.util import wrap
    class Target:
        _com_interfaces_ = [pythoncom.IID_IDropTarget]
        _public_methods_ = ['DragEnter', 'DragOver', 'DragLeave', 'Drop']
        def DragEnter(self, data, keys, at, effect): return 1
        def DragOver(self, keys, at, effect): return 1
        def DragLeave(self): pass
        def Drop(self, data, keys, at, effect):
            m = data.GetData((win32con.CF_HDROP, None, 1, -1, pythoncom.TYMED_HGLOBAL))
            open(GOT, 'a').write(win32api.DragQueryFile(m.data_handle, 0) + '\n'); return 1
    c = win32gui.WNDCLASS(); c.lpszClassName = 'Plain'; c.lpfnWndProc = {}; c.hbrBackground = 6; win32gui.RegisterClass(c)
    h = win32gui.CreateWindowEx(0x88, 'Plain', 'Plain', 0x90000000, 890, 930, 140, 110, 0, 0, 0, None)
    pythoncom.OleInitialize(); pythoncom.RegisterDragDrop(h, wrap(Target())); win32gui.PumpMessages()

def move(x, y): u.SetCursorPos(int(x), int(y)); u.mouse_event(1, 0, 0, 0, 0)
def button(down): u.mouse_event(2 if down else 4, 0, 0, 0, 0)
def where():
    # With the net around him the window is a big square and he is in the middle of it.
    r = w.RECT(); u.GetWindowRect(u.FindWindowW('Blot' if WHO == 'blot' else 'Plain', None), ctypes.byref(r))
    return (r.left + r.right) / 2, (r.top + r.bottom) / 2 if r.bottom - r.top > 125 else r.bottom - 36
def box():
    r = w.RECT(); u.GetWindowRect(u.FindWindowW('Blot' if WHO == 'blot' else 'Plain', None), ctypes.byref(r)); return r.left, r.top, r.right, r.bottom
def near(b): return ImageGrab.grab((b[0] - 120, b[1] - 120, b[2] + 120, b[3] + 120))
def under(x, y):
    h = u.WindowFromPoint(w.POINT(int(x), int(y))); b = ctypes.create_unicode_buffer(99); u.GetClassNameW(h, b, 99); return b.value

if WHO == 'plain': subprocess.Popen([sys.executable, __file__, 'window', '']); time.sleep(4)
os.makedirs('shots', exist_ok=True); os.makedirs(FOOD, exist_ok=True)
for i in range(1, 25): open(f'{FOOD}\\n{i}.txt', 'w').write('hi')
subprocess.Popen(['explorer.exe', FOOD]); time.sleep(6)
win = ui.WindowControl(searchDepth=1, ClassName='CabinetWClass'); win.SetFocus(); u.MoveWindow(win.NativeWindowHandle, 40, 40, 860, 880, True); time.sleep(1.5)
def place(name):
    for n in (name, name[:-4]) * 3:
        try:
            item = win.ListItemControl(Name=n)
            if item.Exists(.8, .1):
                # Explorer may have scrolled sideways, and then the name starts under the list of places.
                rows = item.GetParentControl().BoundingRectangle; r = item.BoundingRectangle
                if r.left >= rows.left - 4: return r.left + 24, (r.top + r.bottom) / 2
                print('scrolled sideways', name, r.left, rows.left, flush=True)
                item.GetParentControl().GetScrollPattern().SetScrollPercent(0, -1); time.sleep(.4)
        except Exception as e: print('Explorer did not answer', e, flush=True); time.sleep(.5)

# Right on him, and where a hand lets go when the file covers him.
AIM = [(0, 0), (20, 12), (-24, 8), (0, 24)]
ends = collections.defaultdict(collections.Counter); n = thrown = 0
for off in AIM:
    for secs in {'quick': (.12, .25), 'easy': (.4, .8)}[sys.argv[2]]:
        for hold in (0, .06, .2):
            n += 1; name = f'n{n}.txt'; p = f'{FOOD}\\{name}'; at = place(name)
            if not at: print('the file did not show up', name, flush=True); ImageGrab.grab().save(f'shots/{n:02}-lost.png'); continue
            thrown += 1; X, Y = at; move(X, Y); time.sleep(.15); what = ui.ControlFromPoint(int(X), int(Y)); what = f'{what.ControlTypeName} {what.Name}'; button(True); time.sleep(.12)
            for i in range(1, int(secs * 60) + 1):
                k = i / int(secs * 60); k = k * k * (3 - 2 * k); bx, by = where(); bx += off[0]; by += off[1]; move(X + (bx - X) * k, Y + (by - Y) * k); time.sleep(1 / 60)
            time.sleep(hold); over = under(bx, by); there = box(); here = near(there); button(False); let_go = time.time(); got = False
            time.sleep(.7); after = box(); near(after).save(f'shots/{n:02}.png')
            while not got and time.time() - let_go < 5:
                got = not os.path.exists(p) and not os.path.exists(f'{DESK}\\{name}') if WHO == 'blot' else name in (open(GOT).read() if os.path.exists(GOT) else '')
                time.sleep(.05)
            end = 'taken' if got else 'DESKTOP' if os.path.exists(f'{DESK}\\{name}') else 'STAYED'
            ends[secs, hold][end] += 1; print(f'{secs:4} s, held {hold:4} s, off {off}, carrying {what}, over {over} {end} after {time.time() - let_go:.1f} s, picture {n:02}', flush=True)
            if not got: here.save(f'shots/{n:02}-let-go.png'); print(f'   let go at {bx:.0f} {by:.0f}, he was in {there} and then in {after}, now in {box()}', flush=True); ImageGrab.grab().save(f'shots/{n:02}-missed.png')
            if os.path.exists(f'{DESK}\\{name}'): os.remove(f'{DESK}\\{name}')
for k, c in sorted(ends.items()): print('SUM', k, dict(c))
missed = thrown - sum(c['taken'] for c in ends.values()); print(f'SUM {thrown} thrown, {missed} missed', flush=True); sys.exit(bool(missed) or thrown < 20)
