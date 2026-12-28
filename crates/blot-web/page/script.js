'use strict';

const $ = (s, from = document) => from.querySelector(s);
const make = (tag, props = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...inside);
  return e;
};
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));
const ease = k => k * k * (3 - 2 * k);

const SHELF = 64;
const GRAB = 48;
let W = innerWidth, H = innerHeight, floor = H - SHELF;

// What is remembered between visits

const kept = {
  get(k) { try { return localStorage.getItem('blot.' + k); } catch { return null; } },
  set(k, v) { try { localStorage.setItem('blot.' + k, v); } catch { /* private windows keep nothing */ } },
};
const look = Object.assign({ desk: 'light', sound: false, calm: false, shape: 'Blot' }, JSON.parse(kept.get('look') || '{}'));
const keepLook = () => kept.set('look', JSON.stringify(look));

// Talking to the creature

let blot, memory;
const words = new TextDecoder(), letters = new TextEncoder();
const heard = n => words.decode(new Uint8Array(memory.buffer, blot.text(0), n));
function tell(s) {
  const b = letters.encode(s);
  new Uint8Array(memory.buffer, blot.text(b.length), b.length).set(b);
  return b.length;
}

const shapes = [], tricks = [], foods = [];
let me = { act: '', on: 'air', win: 0, x: 0, y: 0, joy: 1, energy: 1, pets: 0, meals: 0, shape: 0, lessons: [] };
function ask() {
  const [act, on, win, x, y, joy, energy, pets, meals, shape, lessons, prints] = heard(blot.state()).split('\t');
  me = { act, on, win: +win, x: +x, y: +y, joy: +joy, energy: +energy, pets: +pets, meals: +meals, shape: +shape,
    lessons: lessons.split(',').map(Number), prints: +prints };
}

function paint(canvas, which, side) {
  const w = blot.canvas_w(which), h = blot.canvas_h(which);
  if (!w || !h) return;
  const grow = n => side || Math.ceil(n / 64) * 64;
  if (canvas.width < w || canvas.height < h || side && canvas.width !== side) {
    canvas.width = Math.max(canvas.width, grow(w));
    canvas.height = Math.max(canvas.height, grow(h));
  }
  const c = canvas.getContext('2d');
  c.clearRect(0, 0, canvas.width, canvas.height);
  c.putImageData(new ImageData(new Uint8ClampedArray(memory.buffer, blot.pixels(which), w * h * 4), w, h), 0, 0);
}

/** Puts a drawn canvas where it belongs, given the scale it was drawn at. */
function place(canvas, which, k) {
  canvas.style.width = canvas.width / k + 'px';
  canvas.style.height = canvas.height / k + 'px';
  canvas.style.transform = `translate(${blot.canvas_x(which) / k}px, ${blot.canvas_y(which) / k}px)`;
}

// The desk itself

function paintDesk() {
  const c = $('#desk'), k = devicePixelRatio;
  c.hidden = look.desk !== 'busy';
  if (c.hidden) return;
  [c.width, c.height] = [W * k, H * k];
  const g = c.getContext('2d');
  g.scale(k, k);
  let seed = 11;
  const r = () => (seed = seed * 16807 % 2147483647) / 2147483647;
  const colours = ['#f0683f', '#ffcf87', '#9ed3f7', '#323a80', '#f6c5c1', '#f0a9a4', '#7fb069', '#151a4b'];
  g.fillStyle = '#fffdfc';
  g.fillRect(0, 0, W, H);
  for (let n = 0; n < W * H / 2100; n++) {
    const x = r() * W, y = r() * H, s = 18 + r() * 46, a = r() * 7;
    g.save();
    g.translate(x, y);
    g.rotate(a);
    g.fillStyle = colours[r() * colours.length | 0];
    g.beginPath();
    const kind = r() * 4 | 0;
    if (kind === 0) g.rect(-s / 2, -s / 3, s, s * .66);
    else if (kind === 1) g.arc(0, 0, s / 2, 0, 7);
    else if (kind === 2) g.arc(0, 0, s * .7, 0, Math.PI);
    else { g.moveTo(0, -s / 2); g.lineTo(s / 2, s / 2); g.lineTo(-s / 2, s / 3); }
    g.fill();
    g.restore();
  }
}

function setDesk(to) {
  look.desk = to;
  document.documentElement.dataset.desk = to;
  for (const b of document.querySelectorAll('.desk')) b.setAttribute('aria-pressed', b.dataset.to === to);
  paintDesk();
  keepLook();
}

// Windows

const KINDS = {
  terminal: { id: 1, title: 'Terminal', colour: '#151a4b', on: '#f6c5c1', w: 420, h: 260, at: [.05, .32] },
  notes: { id: 2, title: 'Notes', colour: '#ffcf87', w: 400, h: 444, at: [.4, .34] },
  diary: { id: 3, title: 'About him', colour: '#f0a9a4', w: 360, h: 560, at: [.6, .2] },
  shapes: { id: 4, title: 'Turn him into', colour: '#9ed3f7', w: 580, h: 440, at: [.2, .2] },
  eaten: { id: 5, title: 'What he ate', colour: '#f0683f', w: 340, h: 280, at: [.55, .45] },
};
const sheets = new Map();
let front = 1, focus = 0, moved = true;
const shut = '<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2 2l10 10M12 2L2 12" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/></svg>';

function layout(s) {
  s.w = Math.min(s.w, W - 16);
  s.h = Math.min(s.h, floor - 20);
  s.x = clamp(s.x, 90 - s.w, W - 90);
  s.y = clamp(s.y, 0, floor - GRAB);
  Object.assign(s.el.style, { width: s.w + 'px', height: s.h + 'px', transform: `translate(${s.x}px, ${s.y}px)`, zIndex: 100 + s.z * 10 });
  moved = true;
}

function open(name, at) {
  const k = KINDS[name];
  let s = sheets.get(name);
  if (s) return raise(s), s;
  const body = make('div', { className: 'page' }, $('#' + name).content.cloneNode(true));
  const title = make('h1', { textContent: k.title });
  const close = make('button', { className: 'shut', innerHTML: shut, ariaLabel: 'Close ' + k.title });
  const head = make('header', {}, title, close);
  const pull = make('div', { className: 'pull' });
  const el = make('section', { className: 'sheet', ariaLabel: k.title }, head, body, pull);
  el.style.setProperty('--colour', k.colour);
  if (k.on) el.style.setProperty('--on', k.on);
  const [x, y] = at || [k.at[0] * W, Math.max(k.at[1] * floor, 144)];
  s = { name, id: k.id, el, body, close, x: Math.round(x), y: Math.round(y), w: k.w, h: k.h, z: ++front };
  s.x = clamp(s.x, 8, Math.max(8, W - Math.min(k.w, W - 16) - 8));
  s.h = Math.min(s.h, floor - s.y - 24);
  if (s.h < 170) { s.h = 170; s.y = floor - 194; }
  sheets.set(name, s);
  $('#windows').append(el);
  close.onclick = () => shutSheet(s);
  el.addEventListener('pointerdown', () => raise(s), true);
  drag(head, e => {
    if (close.contains(e.target)) return null;
    const from = [s.x - e.clientX, s.y - e.clientY];
    return { move(e) { s.x = Math.round(from[0] + e.clientX); s.y = Math.round(from[1] + e.clientY); layout(s); } };
  });
  drag(pull, e => {
    const from = [s.w - e.clientX, s.h - e.clientY];
    return { move(e) { s.w = Math.max(250, from[0] + e.clientX); s.h = Math.max(160, from[1] + e.clientY); layout(s); } };
  });
  FILL[name](s);
  raise(s);
  return s;
}

function raise(s) {
  if (s.z !== front) s.z = ++front;
  focus = s.id;
  layout(s);
  tabs();
}

function shutSheet(s) {
  sheets.delete(s.name);
  if (focus === s.id) focus = 0;
  s.el.classList.add('leaving');
  setTimeout(() => s.el.remove(), 150);
  moved = true;
  tabs();
}

function tabs() {
  for (const b of $('#tabs').children) {
    b.classList.toggle('open', sheets.has(b.dataset.name));
    b.setAttribute('aria-pressed', sheets.has(b.dataset.name));
  }
}

const inOrder = () => [...sheets.values()].sort((a, b) => b.z - a.z);
function tellWindows() {
  blot.clear_windows();
  for (const s of inOrder()) blot.add_window(s.id, s.x, s.y, s.x + s.w, s.y + s.h, tell(s.name));
  moved = false;
}

/** Follows one pointer from press to release. `start` returns what to do, or null. */
function drag(el, start) {
  el.addEventListener('pointerdown', e => {
    if (e.button) return;
    const job = start(e);
    if (!job) return;
    e.preventDefault();
    try { el.setPointerCapture(e.pointerId); } catch { /* a made up pointer in tests */ }
    const move = e => job.move(e);
    const end = e => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', end);
      el.removeEventListener('pointercancel', end);
      job.end?.(e);
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', end);
    el.addEventListener('pointercancel', end);
  });
}

// Inside the windows

const FILL = {
  terminal(s) {
    const lines = $('.lines', s.body), input = $('input', s.body);
    const print = (t, you) => { lines.append(make('div', { textContent: t, className: you ? 'you' : '' })); s.body.scrollTop = 1e6; };
    print('not a real terminal. type help');
    $('form', s.body).onsubmit = e => {
      e.preventDefault();
      const t = input.value.trim();
      input.value = '';
      if (!t) return;
      print('> ' + t, true);
      const [word, ...rest] = t.split(/\s+/);
      if (word === 'clear') return lines.replaceChildren();
      const answer = command(word.toLowerCase(), rest.join(' '));
      if (answer) print(answer);
    };
    $('.screen', s.body).onclick = () => { if (!String(getSelection())) input.focus({ preventScroll: true }); };
  },
  notes() {},
  diary(s) {
    const row = (to, list) => to.append(...list.map(([t, f]) => make('button', { textContent: t, onclick: f })));
    row($('.moods', s.body), [
      ['Happy', () => blot.set_mood(1, 1)],
      ['Sad', () => blot.set_mood(0, .8)],
      ['Sleepy', () => blot.set_mood(me.joy, .05)],
    ]);
    row($('.pranks', s.body), ['Stare', 'Tap the glass', 'Leave footprints', 'Sit on the page'].map((t, i) => [t, () => prank(i)]));
    $('.lessons', s.body).append(...tricks.map(t => make('li', {}, t, make('span', { innerHTML: '<i></i><i></i><i></i>' }))));
    $('.forget', s.body).onclick = () => { blot.hatch(Math.random() * 2 ** 31); wear(0); remember(); };
    s.shown = '';
    write(s);
  },
  shapes(s) {
    const all = $('.packs', s.body);
    s.todo = [];
    for (const pack of new Set(shapes.map(x => x.pack))) {
      const grid = make('div', { className: 'pack' });
      shapes.forEach((shape, i) => {
        if (shape.pack !== pack) return;
        const c = make('canvas', { width: 1, height: 1 });
        const b = make('button', { onclick: () => become(i) }, c, shape.name);
        b.dataset.shape = i;
        b.setAttribute('aria-pressed', me.shape === i);
        b.onpointerenter = () => showOff(c, i);
        grid.append(b);
        s.todo.push([c, i]);
      });
      all.append(make('h2', { textContent: pack }), grid);
    }
  },
  eaten: listMeals,
};

const mood = () => {
  if (me.act === 'Sleep') return 'He’s asleep';
  if (me.energy < .15) return 'He needs a nap';
  if (me.joy > .8) return 'He loves you';
  if (me.joy > .5) return 'He’s in a good mood';
  if (me.joy > .22) return 'He wants attention';
  return 'He’s a bit sad, go pet him';
};

function write(s) {
  const now = [me.shape, mood(), me.pets, me.meals, me.lessons].join();
  if (now === s.shown) return;
  if (!s.shown || s.shape !== me.shape) portrait($('.who canvas', s.body), s.shape = me.shape, .78);
  s.shown = now;
  $('h2', s.body).textContent = me.shape ? `Blot, as a ${shapes[me.shape].name.toLowerCase()}`.replace(/ a ([aeiou])/, ' an $1') : 'Blot';
  $('.mood', s.body).textContent = mood();
  $('.pets', s.body).textContent = me.pets;
  $('.meals', s.body).textContent = me.meals;
  $('.lessons', s.body).querySelectorAll('li').forEach((li, i) => {
    li.classList.toggle('known', me.lessons[i] >= 2.6);
    li.querySelectorAll('i').forEach((dot, n) => dot.classList.toggle('on', me.lessons[i] >= n + .6));
  });
}

// Portraits

const TILE = 84;
function portrait(canvas, i, zoom = .74) {
  const side = Math.round(TILE * devicePixelRatio);
  blot.pose(i);
  blot.draw_pose(0, zoom * devicePixelRatio, side, true);
  paint(canvas, 2, side);
}

let model = null;
function showOff(canvas, i) {
  if (model) portrait(model.canvas, model.i);
  model = { canvas, i, left: 1.9 };
  blot.pose(i);
  blot.pose_trick([0, 5, 1][i % 3]);
}

function drawPictures(dt) {
  const s = sheets.get('shapes');
  if (!s) { model = null; return; }
  if (model) {
    const side = Math.round(TILE * devicePixelRatio);
    blot.draw_pose(dt, .74 * devicePixelRatio, side, true);
    paint(model.canvas, 2, side);
    if ((model.left -= dt) < 0) model = null;
  } else {
    for (let n = 0; n < 3 && s.todo.length; n++) portrait(...s.todo.shift());
  }
}

function wear(i) {
  blot.wear(i);
  look.shape = shapes[i].name;
  keepLook();
  marks(i);
}
function become(i) {
  blot.turn_into(i);
  look.shape = shapes[i].name;
  keepLook();
  marks(i);
}
function marks(i) {
  for (const b of document.querySelectorAll('.pack button')) b.setAttribute('aria-pressed', b.dataset.shape == i);
}

// Files and meals

const FILES = [
  { name: 'beach.jpg', food: 'Picture', bytes: 3.1e6 },
  { name: 'old invoice.pdf', food: 'Pdf', bytes: 2.4e5 },
  { name: 'budget.csv', food: 'Sheet', bytes: 1.8e4 },
  { name: 'demo tape.mp3', food: 'Music', bytes: 5.2e6 },
  { name: 'big backup.zip', food: 'Archive', bytes: 8.4e8 },
  { name: 'draft 7.txt', food: 'Text', bytes: 6e3 },
  { name: 'old photos', food: 'Folder', bytes: 9.6e7 },
  { name: 'in use.log', food: 'Text', bytes: 4e4, locked: true },
];
const meals = [];
let asked = null;

function icon(f) {
  const c = `rgb(${foods.find(x => x.name === f.food).colour})`;
  if (f.food === 'Folder') {
    return `<svg viewBox="0 0 40 48"><path d="M3 14a3 3 0 013-3h9l4 4h15a3 3 0 013 3v19a3 3 0 01-3 3H6a3 3 0 01-3-3z" fill="${c}"/><path d="M3 21h34v16a3 3 0 01-3 3H6a3 3 0 01-3-3z" fill="#fff" fill-opacity=".34"/></svg>`;
  }
  const lock = f.locked ? '<path d="M15 32v-3a5 5 0 0110 0v3" fill="none" stroke="#151a4b" stroke-width="2.4"/><rect x="12" y="31" width="16" height="11" rx="2.5" fill="#151a4b"/>' : '';
  return `<svg viewBox="0 0 40 48"><path d="M5 5a3 3 0 013-3h17l10 10v31a3 3 0 01-3 3H8a3 3 0 01-3-3z" fill="#fffdfc"${f.el ? ' stroke="#151a4b" stroke-opacity=".3"' : ''}/><path d="M25 2l10 10h-8a2 2 0 01-2-2z" fill="${c}"/><path d="M11 20h18M11 26h18M11 32h11" stroke="${c}" stroke-width="2.8" stroke-linecap="round"/>${lock}</svg>`;
}

/** How wide a file is, with its name. */
const WIDE = 112;
function homes() {
  const small = W < 700, down = Math.max(1, Math.floor((floor - 72) / 88));
  const across = small ? Math.max(1, Math.floor((W - 16) / 116)) : 1, gap = (W - 16) / across;
  FILES.forEach((f, i) => {
    f.home = small
      ? [8 + (i % across + .5) * gap - WIDE / 2, 72 + Math.floor(i / across) * 84]
      : [W - WIDE - 12 - Math.floor(i / down) * 116, 72 + (i % down) * 88];
    if (!f.placed) [f.x, f.y] = f.home;
    f.x = clamp(f.x, 0, W - WIDE);
    f.y = clamp(f.y, 0, floor - 60);
    put(f);
  });
}
const put = f => { f.el.style.transform = `translate(${f.x}px, ${f.y}px)`; };

function layFiles() {
  for (const f of FILES) {
    f.el = make('div', { className: 'file', innerHTML: icon(f) }, make('span', { textContent: f.name }));
    $('#files').append(f.el);
    drag(f.el, e => carry(f, e.clientX, e.clientY));
  }
  homes();
}

/** Used by the real pointer and by the helping hand. */
function carry(f, px, py) {
  const back = [f.x, f.y], from = [f.x - px, f.y - py];
  let near = false, x = px, y = py;
  const kind = foods.findIndex(k => k.name === f.food);
  f.el.classList.remove('home');
  f.el.classList.add('up');
  f.carried = true;
  return {
    move(e) {
      [x, y] = [e.clientX, e.clientY];
      [f.x, f.y] = [from[0] + x, from[1] + y];
      put(f);
      near = !!blot.food_near(x, y, kind);
    },
    end() {
      f.el.classList.remove('up');
      f.carried = false;
      blot.food_gone();
      if (!near) {
        f.placed = true;
        [f.x, f.y] = [clamp(f.x, 0, W - WIDE), clamp(f.y, 0, floor - 60)];
        return put(f);
      }
      [f.x, f.y] = back;
      f.el.classList.add('home');
      if (f.locked) {
        blot.refuse();
        put(f);
        return say('he can’t eat that one, something has it open');
      }
      if (f.food === 'Folder' && !(asked && asked.f === f && performance.now() - asked.at < 30000)) {
        asked = { f, at: performance.now() };
        blot.hesitate();
        put(f);
        return say('the whole folder? drop it again if you mean it');
      }
      asked = null;
      feed(f, x, y);
    },
  };
}

function feed(f, x = me.x + 60, y = me.y - 50) {
  f.el.hidden = true;
  blot.eat(foods.findIndex(k => k.name === f.food), f.bytes, x, y);
  meals.push(f);
  listMeals();
}

function giveBack(f) {
  if (!meals.includes(f)) return;
  blot.burp(foods.findIndex(k => k.name === f.food));
  returned(f);
}

/** Flies a file home, starting as the mouth opens. */
function returned(f) {
  if (!f) return;
  meals.splice(meals.indexOf(f), 1);
  listMeals();
  const [x, y] = [me.x - WIDE / 2, me.y - 60], [a, b] = [f.x, f.y];
  f.el.hidden = false;
  f.el.classList.remove('home');
  put(f);
  f.el.animate(Array.from({ length: 13 }, (_, n) => {
    const k = n / 12, up = Math.sin(k * Math.PI) * 130;
    return { transform: `translate(${x + (a - x) * k}px, ${y + (b - y) * k - up}px) scale(${.3 + .7 * Math.min(1, k * 2)})` };
  }), { duration: 720, delay: 340, fill: 'backwards', easing: 'ease-out' });
}

function listMeals() {
  const s = sheets.get('eaten');
  if (!s) return;
  const list = $('.eaten', s.body);
  list.replaceChildren(...meals.slice().reverse().map(f => {
    const li = make('li', { innerHTML: icon(f) }, make('span', { textContent: f.name }));
    li.append(make('button', { textContent: 'Give it back', onclick: () => giveBack(f) }));
    return li;
  }));
  if (!meals.length) list.append(make('li', { className: 'none', textContent: 'Nothing yet. Drag a file onto him' }));
}

let quiet;
function say(t) {
  $('#say').textContent = t;
  $('#say').classList.add('on');
  clearTimeout(quiet);
  quiet = setTimeout(() => $('#say').classList.remove('on'), 3800);
}

// The terminal

function command(word, rest) {
  const find = (list, name) => list.findIndex(x => (x.name || x).toLowerCase() === rest.toLowerCase());
  switch (word) {
    case 'help': return 'ls              what files are there\nfeed <file>     give him one\nback            get the last one back\nbe <shape>      turn him into something\nshapes          everything he can be\ntrick <name>    make him do a trick\nmood            how he’s feeling\nnap             put him to bed\nclear           clear this';
    case 'ls': return FILES.filter(f => !f.el.hidden).map(f => f.name).join('\n') || 'nothing left, he ate it all';
    case 'feed': {
      const f = FILES.find(f => f.name === rest && !f.el.hidden);
      if (!f) return `there’s no ${rest || 'file with no name'} here`;
      if (f.locked) { blot.refuse(); return 'something else has that open'; }
      feed(f);
      return '';
    }
    case 'back': return meals.length ? (giveBack(meals[meals.length - 1]), '') : 'he hasn’t eaten anything';
    case 'shapes': return shapes.map(s => s.name).join(', ');
    case 'be': { const i = find(shapes); if (i < 0) return 'he can’t be that. type shapes'; become(i); return ''; }
    case 'trick': { const i = find(tricks); if (i < 0) return 'he only knows ' + tricks.join(', ').toLowerCase(); blot.trick(i); return ''; }
    case 'mood': return mood();
    case 'nap': blot.nap(); return '';
    default: return `no idea what ${word} is. type help`;
  }
}

// Sound

let air, tunes = new Map();
function setSound(on) {
  look.sound = on;
  keepLook();
  if (on) { air ||= new AudioContext(); air.resume(); }
}
function play(which) {
  if (!look.sound || !air || air.state !== 'running') return;
  const turn = Math.random() * 4 | 0, key = which * 4 + turn;
  if (!tunes.has(key)) {
    const from = blot.sound(which, turn * 7919 + 1), n = blot.sound_len();
    const tune = air.createBuffer(1, n, 32000), out = tune.getChannelData(0);
    new Int16Array(memory.buffer, from, n).forEach((x, i) => { out[i] = x / 32768; });
    tunes.set(key, tune);
  }
  const s = air.createBufferSource();
  s.buffer = tunes.get(key);
  s.playbackRate.value = shapes[me.shape].pitch;
  s.connect(air.destination);
  s.start();
}

// The pointer

const pointer = { x: W / 2, y: H * .3, down: false };
let stirred = performance.now(), typed = false, holding = false, finger = null, awake = true;

function hidden(x, y) {
  if (me.on !== 'behind') return false;
  const mine = inOrder().find(s => s.id === me.win);
  return !!mine && inOrder().some(s => s.z >= mine.z && x > s.x && x < s.x + s.w && y > s.y && y < s.y + s.h);
}
const onBlot = (x, y) => !!blot.touches(x, y) && !hidden(x, y);

function grab(x, y) {
  holding = pointer.down = true;
  blot.button_down(x, y);
  document.body.classList.add('holding');
}
function letGo() {
  holding = pointer.down = false;
  blot.button_up();
  document.body.classList.remove('holding');
}
const stop = e => { e.preventDefault(); e.stopPropagation(); };

let swallow = false;
addEventListener('pointerdown', e => {
  if (!e.isPrimary) return;
  if (stage.running && e.isTrusted) stage.cancel();
  Object.assign(pointer, { x: e.clientX, y: e.clientY });
  stirred = performance.now();
  awake = true;
  if (look.sound) setSound(true);
  if (!e.target.closest?.('.menu, #tabs, [aria-haspopup]')) hush();
  swallow = false;
  if (e.button === 0 && onBlot(e.clientX, e.clientY)) {
    stop(e);
    swallow = true;
    // A finger has to do both jobs, so a stroke pets and a long press lifts.
    if (e.pointerType === 'touch') finger = { x: e.clientX, y: e.clientY, at: performance.now(), far: 0 };
    else grab(e.clientX, e.clientY);
    return;
  }
  pointer.down = true;
  if (e.target === document.body || e.target === document.documentElement || e.target.id === 'files') focus = 0;
}, true);
addEventListener('pointermove', e => {
  if (!e.isPrimary || stage.running && !e.isTrusted) return;
  if (!stage.hand) Object.assign(pointer, { x: e.clientX, y: e.clientY });
  stirred = performance.now();
  awake = true;
  if (finger) {
    finger.far = Math.max(finger.far, Math.hypot(e.clientX - finger.x, e.clientY - finger.y));
    if (Math.hypot(e.clientX - me.x, e.clientY - me.y) > 52) lift();
  }
  if (!holding) document.body.classList.toggle('over-blot', e.pointerType !== 'touch' && !e.buttons && onBlot(e.clientX, e.clientY));
}, true);
function lift() {
  finger = null;
  grab(onBlot(pointer.x, pointer.y) ? pointer.x : me.x, onBlot(pointer.x, pointer.y) ? pointer.y : me.y);
}
function up(e) {
  if (!e.isPrimary) return;
  if (finger) {
    const quick = performance.now() - finger.at < 350 && finger.far < 9;
    finger = null;
    if (quick) { grab(pointer.x, pointer.y); letGo(); }
  } else if (holding) letGo();
  pointer.down = false;
  awake = true;
}
addEventListener('pointerup', up, true);
addEventListener('pointercancel', up, true);
// Touching Blot never moves the text cursor away from where you were typing.
for (const kind of ['mousedown', 'click', 'dblclick']) addEventListener(kind, e => { if (swallow) stop(e); }, true);
addEventListener('contextmenu', e => { if (onBlot(e.clientX, e.clientY)) stop(e); }, true);
addEventListener('keydown', e => { typed = awake = true; stirred = performance.now(); if (e.key === 'Escape') hush(); });
// Real files are none of its business here.
addEventListener('dragover', e => e.preventDefault());
addEventListener('drop', e => { e.preventDefault(); blot.refuse(); say('just the fake files please, not your real ones'); });

// Moments, acted out by a helping hand

const stage = {
  running: null, hand: false, waits: [],
  until(ready, longest = 8) {
    return new Promise((yes, no) => this.waits.push({ ready, yes, no, by: performance.now() + longest * 1000 }));
  },
  wait(s) { const t = performance.now() + s * 1000; return this.until(() => performance.now() >= t, s + 1); },
  check() {
    for (const w of this.waits.splice(0)) {
      if (w.ready()) w.yes(true);
      else if (performance.now() > w.by) w.yes(false);
      else this.waits.push(w);
    }
  },
  cancel() {
    for (const w of this.waits.splice(0)) w.no('stopped');
    this.rest();
  },
  rest() {
    if (holding) letGo();
    this.hand = false;
    this.running?.classList.remove('busy');
    this.running = null;
    $('#hand').className = '';
  },
  async play(button, scene) {
    if (this.running) this.cancel();
    this.running = button;
    button.classList.add('busy');
    try { await scene(); this.rest(); } catch (e) { if (e !== 'stopped') { this.rest(); throw e; } }
  },
  show() {
    if (this.hand) return;
    this.hand = true;
    $('#hand').className = 'on';
    [pointer.x, pointer.y] = [clamp(pointer.x, 20, W - 20), clamp(pointer.y, 20, H - 20)];
  },
  async move(to, seconds, also) {
    this.show();
    const from = [pointer.x, pointer.y], start = performance.now();
    await this.until(() => {
      const k = Math.min(1, (performance.now() - start) / 1000 / seconds), [x, y] = typeof to === 'function' ? to() : to;
      [pointer.x, pointer.y] = [from[0] + (x - from[0]) * ease(k), from[1] + (y - from[1]) * ease(k)];
      also?.({ clientX: pointer.x, clientY: pointer.y });
      stirred = performance.now();
      return k >= 1;
    }, seconds + 2);
  },
  press(on) { $('#hand').classList.toggle('down', on); },
};

const calmly = () => stage.until(() => !['Hatch', 'Fall', 'Fly', 'Hang', 'Land', 'Splat', 'Eat', 'Burp', 'Held'].includes(me.act), 7);

/** Lifts it onto a window if it is not standing on one. */
async function ontoWindow() {
  await calmly();
  const mine = [...sheets.values()].find(s => s.id === me.win);
  if (me.on === 'edge' && mine && mine.w > 200) return mine;
  const roomy = inOrder().filter(s => s.y > 110 && s.w > 200 && s.y < floor - 80);
  const s = roomy[0] || open('notes', [W * .3, Math.max(180, floor * .5)]);
  raise(s);
  await stage.move(() => [me.x, me.y], .45);
  grab(pointer.x, pointer.y);
  stage.press(true);
  await stage.move([s.x + s.w * .45, s.y - 74], .8);
  await stage.wait(.28);
  letGo();
  stage.press(false);
  await stage.until(() => me.on === 'edge', 3);
  await calmly();
  await stage.wait(.5);
  return s;
}

async function closeWith(s) {
  const r = s.close.getBoundingClientRect();
  await stage.move([r.x + r.width / 2, r.y + r.height / 2], .6);
  stage.press(true);
  await stage.wait(.16);
  stage.press(false);
  shutSheet(s);
}

function prank(i) {
  if (!focus && sheets.size) focus = inOrder()[0].id;
  blot.prank(i);
}

const MOMENTS = {
  async Hatch() { blot.hatch_again(); await stage.until(() => me.act !== 'Hatch', 9); },
  async Fall() {
    const s = await ontoWindow();
    await closeWith(s);
    await stage.move([s.x + s.w + 60, s.y - 40], .4);
    await stage.wait(3.4);
    open(s.name, [s.x, s.y]);
  },
  async Gulp() {
    await calmly();
    const f = FILES.find(f => !f.el.hidden && !f.locked && f.food !== 'Folder');
    if (!f) return say('he ate everything. open What he ate to get it back');
    await stage.move([f.x + WIDE / 2, f.y + 28], .5);
    stage.press(true);
    const job = carry(f, pointer.x, pointer.y);
    await stage.move(() => [me.x + 34, me.y - 46], 1, e => job.move(e));
    await stage.wait(.35);
    job.move({ clientX: pointer.x, clientY: pointer.y });
    job.end();
    stage.press(false);
    await stage.wait(2.4);
  },
  async Peek() {
    await ontoWindow();
    $('#hand').className = '';
    if (!blot.peek()) say('he needs a wider window to hide behind');
    await stage.wait(.4);
    await stage.until(() => me.act !== 'Peek', 12);
  },
  async Caught() {
    await calmly();
    await stage.move(() => [clamp(me.x + (me.x > W / 2 ? -300 : 300), 20, W - 20), me.y - 120], .5);
    blot.prank(1);
    await stage.until(() => me.act === 'Tap', 5);
    await stage.wait(1.3);
    await stage.move(() => [me.x + 26, me.y - 40], .26);
    await stage.until(() => me.act === 'Caught', 1);
    await stage.wait(3);
  },
  async Nap() { blot.nap(); await stage.until(() => me.act === 'Sleep', 5); },
};

const MOMENT_NAMES = {
  Gulp: 'Feed him a file', Fall: 'Close his window', Caught: 'Catch him tapping',
  Peek: 'Make him hide', Nap: 'Put him to bed', Hatch: 'Hatch him again',
};

// The menus over the shelf. Only one is open at a time.
const menus = [];
function hush(but) {
  for (const { button, menu } of menus) {
    if (menu === but) continue;
    menu.classList.remove('on');
    button.setAttribute('aria-expanded', false);
  }
}
function popup(button, menu) {
  menus.push({ button, menu });
  button.setAttribute('aria-haspopup', 'true');
  button.setAttribute('aria-expanded', false);
  button.onclick = () => {
    hush(menu);
    const on = menu.classList.toggle('on');
    button.setAttribute('aria-expanded', on);
    if (!on) return;
    menu.style.left = menu.style.bottom = '';
    const r = button.getBoundingClientRect(), w = menu.offsetWidth;
    Object.assign(menu.style, { left: clamp(r.left + r.width / 2 - w / 2, 8, W - w - 8) + 'px', bottom: SHELF + 8 + 'px' });
  };
}

function fillShelf() {
  $('#tabs').append(...Object.entries(KINDS).map(([name, k]) => {
    const b = make('button', { textContent: k.title });
    b.dataset.name = name;
    b.style.setProperty('--colour', k.colour);
    b.onclick = () => {
      const s = sheets.get(name);
      if (s && s.z === front) shutSheet(s); else open(name);
      hush();
    };
    return b;
  }));
  $('#moments').append(...Object.entries(MOMENT_NAMES).map(([name, text]) => {
    const b = make('button', { textContent: text });
    b.dataset.moment = name;
    b.onclick = () => { hush(); stage.play(b, MOMENTS[name]); };
    return b;
  }));
  $('#tricks').append(...tricks.map((t, i) => make('button', { textContent: t, onclick: () => blot.trick(i) })));

  const flip = (text, get, set) => {
    const b = make('button', { textContent: text, className: 'switch' });
    const show = () => b.setAttribute('aria-pressed', get());
    b.onclick = () => { set(!get()); show(); };
    show();
    return b;
  };
  const desks = [['light', 'Pink desk'], ['dark', 'Blue desk'], ['busy', 'Messy desk']].map(([to, text]) => {
    const b = make('button', { className: 'desk', textContent: text, onclick: () => setDesk(to) });
    b.dataset.to = to;
    return b;
  });
  $('#settings').append(...desks,
    flip('Sound', () => look.sound, setSound),
    flip('Keep him calm', () => look.calm, on => { look.calm = on; blot.set_calm(on); keepLook(); }));
  popup($('#do'), $('#stuff'));
  popup($('#set'), $('#settings'));
  popup($('#more'), $('#tabs'));
}

// Living

let last = 0, due = 0, saved = 0, wantSave = false;

/** Milliseconds a frame would take at full sharpness. */
let cost = 0;
/** Full sharpness, unless a detailed shape is moving too fast for this computer to keep up. */
function sharpness(moving) {
  const full = devicePixelRatio;
  if (!moving || cost < 9) return full;
  return Math.max(1, Math.ceil(full * Math.sqrt(9 / cost) * 8) / 8);
}
const timing = { frames: 0, work: 0, worst: 0 };

function remember() {
  [saved, wantSave] = [performance.now(), false];
  kept.set('mind', heard(blot.save()));
}

function step(now) {
  const dt = Math.min((now - last) / 1000, .4);
  last = now;
  if (finger && now - finger.at > 280 && finger.far < 9) lift();
  if (moved) tellWindows();
  const d = new Date();
  blot.sense(pointer.x, pointer.y, pointer.down, typed, (now - stirred) / 1000, Date.now() / 1000, d.getHours() + d.getMinutes() / 60, focus);
  typed = false;
  const fps = blot.tick(dt);
  ask();
  for (let e; (e = blot.next_event());) {
    if (e === 1) returned(meals[meals.length - 1]);
    else if (e === 2) wantSave = true;
    else play(e - 10);
  }

  const k = sharpness(fps >= 60), start = performance.now();
  blot.draw(k);
  paint($('#blot'), 0);
  place($('#blot'), 0, k);
  cost += ((performance.now() - start) * (devicePixelRatio / k) ** 2 - cost) * .08;
  const mine = me.on === 'behind' && [...sheets.values()].find(s => s.id === me.win);
  $('#blot').style.zIndex = mine ? 99 + mine.z * 10 : 900;
  const prints = $('#prints');
  prints.hidden = !(me.prints && blot.draw_marks(devicePixelRatio));
  if (!prints.hidden) { paint(prints, 1); place(prints, 1, devicePixelRatio); }
  if (stage.hand) $('#hand').style.transform = `translate(${pointer.x}px, ${pointer.y}px)`;

  const diary = sheets.get('diary');
  if (diary) write(diary);
  if (wantSave && now - saved > 4000 || now - saved > 60000) remember();
  return fps;
}

function frame(now) {
  requestAnimationFrame(frame);
  drawPictures(Math.min((now - last) / 1000, .05));
  stage.check();
  if (now < due - 3 && !awake && !moved && !stage.hand) return;
  awake = false;
  const start = performance.now();
  const fps = step(now);
  const took = performance.now() - start;
  timing.frames++;
  timing.work += took;
  timing.worst = Math.max(timing.worst, took);
  due = fps >= 60 ? 0 : now + 1000 / fps;
}

function resized() {
  [W, H] = [innerWidth, innerHeight];
  hush();
  floor = H - SHELF;
  blot.screen(W, H, floor);
  paintDesk();
  homes();
  for (const s of sheets.values()) layout(s);
  awake = true;
}

async function begin() {
  const packed = atob($('#wasm').textContent);
  const { instance } = await WebAssembly.instantiate(Uint8Array.from(packed, c => c.charCodeAt(0)), {});
  $('#wasm').remove();
  blot = instance.exports;
  memory = blot.memory;
  for (const line of heard(blot.catalogue()).trim().split('\n')) {
    const [kind, a, b, c, d] = line.split('\t');
    if (kind === 'shape') shapes.push({ pack: a, name: b, pitch: +c });
    if (kind === 'trick') tricks.push(a);
    if (kind === 'food') foods.push({ name: a, colour: [b, c, d] });
  }
  blot.screen(W, H, floor);
  layFiles();
  fillShelf();
  setDesk(look.desk);
  if (W >= 700) open('terminal');
  // Under the files on a phone, so that they can be reached.
  if (W < 700) open('notes', [0, Math.min(332, floor * .5)]); else open('notes');
  tellWindows();
  blot.sense(pointer.x, pointer.y, false, false, 0, Date.now() / 1000, new Date().getHours(), 0);
  const mind = kept.get('mind');
  if (!(mind && blot.wake(tell(mind)))) blot.hatch(Math.random() * 2 ** 31);
  const shape = shapes.findIndex(s => s.name === look.shape);
  if (shape > 0) blot.wear(shape);
  const mixed = () => blot.mix_turn_into(tell(location.hash)) && marks(-1);
  mixed();
  addEventListener('hashchange', mixed);
  blot.set_calm(look.calm);
  ask();
  addEventListener('resize', resized);
  addEventListener('pagehide', remember);
  last = saved = performance.now();
  requestAnimationFrame(frame);
}
begin();
