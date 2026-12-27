// The creature on this page is the real one, compiled for the web. The page is its
// world. The big words are the windows it walks on, and the bottom of the view is
// its floor.

const $ = (s, from = document) => from.querySelector(s);
const all = (s, from = document) => [...from.querySelectorAll(s)];
const clamp = (x, a, b) => Math.max(a, Math.min(b, x));

/** Page pixels to one of its own units. It is a little larger here than on a desktop. */
const size = () => innerWidth < 760 ? 1.15 : 1.5;
let Z = size();

const kept = {
  get(k) { try { return localStorage.getItem('blot.' + k); } catch { return null; } },
  set(k, v) { try { localStorage.setItem('blot.' + k, v); } catch { /* private windows keep nothing */ } },
};

/** Someone who asked for less movement finds it asleep, and can wake it. */
let still = matchMedia('(prefers-reduced-motion: reduce)').matches && !kept.get('awake');

// Talking to it

const { instance } = await WebAssembly.instantiate(await (await fetch('blot.wasm')).arrayBuffer(), {});
const blot = instance.exports, memory = blot.memory;
const words = new TextDecoder(), letters = new TextEncoder();
const heard = n => words.decode(new Uint8Array(memory.buffer, blot.text(0), n));
function tell(s) {
  const b = letters.encode(s);
  new Uint8Array(memory.buffer, blot.text(b.length), b.length).set(b);
  return b.length;
}
const shapes = [], tricks = [], foods = [];
for (const line of heard(blot.catalogue()).trim().split('\n')) {
  const [kind, a, b, ...rest] = line.split('\t');
  if (kind === 'shape') shapes.push(b);
  if (kind === 'trick') tricks.push(a);
  if (kind === 'food') foods.push({ name: a, colour: [b, ...rest] });
}
const say = text => { $('#say').textContent = text; };

let me = {};
function ask() {
  const [act, on, win, x, y, , , , , shape, lessons, prints, trick] = heard(blot.state()).split('\t');
  me = { act, on, win: +win, x: +x, y: +y, shape: +shape, lessons: lessons.split(',').map(Number), prints: +prints, trick };
}

function paint(canvas, which, scale) {
  const w = blot.canvas_w(which), h = blot.canvas_h(which);
  if (!w || !h) return;
  if (canvas.width < w || canvas.height < h) {
    canvas.width = Math.max(canvas.width, Math.ceil(w / 64) * 64);
    canvas.height = Math.max(canvas.height, Math.ceil(h / 64) * 64);
  }
  const c = canvas.getContext('2d');
  c.clearRect(0, 0, canvas.width, canvas.height);
  c.putImageData(new ImageData(new Uint8ClampedArray(memory.buffer, blot.pixels(which), w * h * 4), w, h), 0, 0);
  if (!scale) return;
  const k = scale / Z;
  canvas.style.width = canvas.width / k + 'px';
  canvas.style.height = canvas.height / k + 'px';
  canvas.style.transform = `translate(${blot.canvas_x(which) / k}px, ${blot.canvas_y(which) / k}px)`;
}

// Its world

// Where capital letters begin inside a line of the headline font.
const ABOVE_CAPITALS = 1.16 - .73;
let ledges = [], stale = true, awake = true;
const lines = all('[data-line]').map(el => ({ el, x: 0, y: 0, vx: 0, vy: 0, held: null, gone: false }));

/** Any line of big words can be thrown around or closed. It always comes home. */
for (const l of lines) {
  const shut = document.createElement('button');
  Object.assign(shut, { type: 'button', className: 'shut', textContent: '×', tabIndex: -1 });
  shut.setAttribute('aria-hidden', true);
  shut.onclick = () => {
    l.gone = stale = awake = true;
    l.el.classList.add('gone');
    setTimeout(() => {
      l.gone = false;
      stale = awake = true;
      l.el.classList.remove('gone');
      l.el.classList.add('back');
      setTimeout(() => l.el.classList.remove('back'), 400);
    }, 3600);
  };
  l.el.append(shut);
  l.el.addEventListener('pointerdown', e => {
    if (e.button || e.pointerType === 'touch' || e.target === shut) return;
    l.el.setPointerCapture(e.pointerId);
    l.held = { x: e.pageX - l.x, y: e.pageY - l.y, to: [l.x, l.y] };
    l.el.classList.add('up');
  });
  l.el.addEventListener('pointermove', e => { if (l.held) l.held.to = [e.pageX - l.held.x, e.pageY - l.held.y]; });
  for (const end of ['pointerup', 'pointercancel']) l.el.addEventListener(end, () => { l.held = null; });
}
function swing(dt) {
  for (const l of lines) {
    if (!l.held && !l.x && !l.y) continue;
    for (let left = dt; left > 0; left -= .008) {
      const h = Math.min(left, .008), [tx, ty, k, c] = l.held ? [...l.held.to, 900, 48] : [0, 0, 210, 13];
      l.vx += ((tx - l.x) * k - l.vx * c) * h;
      l.vy += ((ty - l.y) * k - l.vy * c) * h;
      l.x += l.vx * h;
      l.y += l.vy * h;
    }
    if (!l.held && Math.hypot(l.x, l.y) < .3 && Math.hypot(l.vx, l.vy) < 6) {
      l.x = l.y = l.vx = l.vy = 0;
      l.el.classList.remove('up');
    }
    l.el.style.transform = l.x || l.y ? `translate(${l.x}px, ${l.y}px)` : '';
    stale = awake = true;
  }
}

function measure() {
  stale = false;
  Z = size();
  ledges = [];
  all('[data-ledge]').forEach((el, i) => {
    if (!el.offsetParent) return;
    const r = el.getBoundingClientRect();
    ledges.push({ id: i + 1, name: el.dataset.ledge, x0: r.left + scrollX, x1: r.right + scrollX, y0: r.top + scrollY, y1: r.bottom + scrollY });
  });
  // The numbers stay the same when one goes away, so that it knows what it stands on.
  lines.forEach((l, i) => {
    if (l.gone) return;
    const px = parseFloat(getComputedStyle(l.el).fontSize), text = l.el.firstChild, range = document.createRange();
    range.selectNodeContents(text);
    const r = range.getBoundingClientRect(), y0 = r.top + scrollY + px * ABOVE_CAPITALS;
    const words = [...text.data.matchAll(/\S+/g)].map(m => {
      range.setStart(text, m.index);
      range.setEnd(text, m.index + m[0].length);
      return { word: m[0], x1: range.getBoundingClientRect().right + scrollX };
    });
    ledges.push({ id: 100 + i, name: 'words', words, x0: r.left + scrollX, x1: r.right + scrollX, y0, y1: y0 + px * .73 });
  });
  blot.clear_windows();
  for (const l of ledges) blot.add_window(l.id, l.x0 / Z, l.y0 / Z, l.x1 / Z, l.y1 / Z, tell(l.name));
}
const view = () => blot.view(scrollY / Z, document.documentElement.clientWidth / Z, innerHeight / Z);

/** Brings it back when the page has been scrolled away from it. */
let lost = 0;
function fetchBack(dt) {
  if (still) return;
  const y = me.y * Z - scrollY;
  const gone = y > innerHeight + 50 || y < -60 && me.act !== 'Hatch';
  lost = gone ? lost + dt : 0;
  if (lost > .35) dropAt(clamp(me.x * Z, 60, innerWidth - 60));
}
function dropAt(x, y = scrollY - 50) {
  lost = 0;
  blot.drop_in(x / Z, y / Z);
}

// The pointer

const pointer = { x: innerWidth * .6, y: innerHeight * .4, down: false };
let stirred = performance.now(), typed = false, holding = false, finger = null, swallow = false;
const at = e => Object.assign(pointer, { x: e.clientX, y: e.clientY });
const world = (x, y) => [(x + scrollX) / Z, (y + scrollY) / Z];
const onBlot = (x, y) => me.on !== 'behind' && !!blot.touches(...world(x, y));
const stop = e => { e.preventDefault(); e.stopPropagation(); };

function grab(x, y) {
  holding = pointer.down = true;
  blot.button_down(...world(x, y));
  document.body.classList.add('holding');
}
function letGo() {
  holding = pointer.down = false;
  blot.button_up();
  document.body.classList.remove('holding');
}
function lift() {
  finger = null;
  if (onBlot(pointer.x, pointer.y)) grab(pointer.x, pointer.y);
}

addEventListener('pointerdown', e => {
  if (!e.isPrimary) return;
  at(e);
  stirred = performance.now();
  swallow = awake = true;
  if (e.button === 0 && !e.target.closest?.('.file') && onBlot(e.clientX, e.clientY)) {
    stop(e);
    // A finger has to do both jobs, so a stroke pets and a long press lifts.
    if (e.pointerType === 'touch') finger = { x: e.clientX, y: e.clientY, at: performance.now(), far: 0 };
    else grab(e.clientX, e.clientY);
    return;
  }
  swallow = false;
}, true);
addEventListener('pointermove', e => {
  if (!e.isPrimary) return;
  at(e);
  stirred = performance.now();
  awake = true;
  if (finger) finger.far = Math.max(finger.far, Math.hypot(e.clientX - finger.x, e.clientY - finger.y));
  if (!holding) document.body.classList.toggle('over-blot', e.pointerType !== 'touch' && !e.buttons && onBlot(e.clientX, e.clientY));
}, true);
function up(e) {
  if (!e.isPrimary) return;
  if (finger) {
    const tapped = performance.now() - finger.at < 350 && finger.far < 9;
    finger = null;
    if (tapped) { grab(pointer.x, pointer.y); letGo(); }
  } else if (holding) letGo();
  awake = true;
}
addEventListener('pointerup', up, true);
addEventListener('pointercancel', up, true);
addEventListener('touchstart', e => {
  const t = e.touches[0];
  if (e.touches.length === 1 && onBlot(t.clientX, t.clientY)) e.preventDefault();
}, { passive: false });
for (const kind of ['mousedown', 'click', 'dblclick']) addEventListener(kind, e => { if (swallow && e.detail) stop(e); }, true);
addEventListener('keydown', () => { typed = awake = true; stirred = performance.now(); });
let scrolled = -1e9;
addEventListener('scroll', () => { awake = true; scrolled = performance.now(); }, { passive: true });

// Something to eat

const files = [
  { name: 'old invoice.pdf', food: 'Pdf', bytes: 214e3 },
  { name: 'beach.jpg', food: 'Picture', bytes: 3.2e6 },
  { name: 'draft 7.txt', food: 'Text', bytes: 9e3 },
];
const eaten = [];

function layFiles() {
  files.forEach((f, i) => {
    f.kind = Math.max(0, foods.findIndex(k => k.name === f.food));
    const c = `rgb(${foods[f.kind].colour})`;
    f.home = [i * Math.min(130, ($('#files').clientWidth - 118) / 2), i % 2 * 12];
    f.el = document.createElement('div');
    f.el.className = 'file';
    f.el.innerHTML = `<svg viewBox="0 0 40 48"><path d="M5 5a3 3 0 013-3h17l10 10v31a3 3 0 01-3 3H8a3 3 0 01-3-3z" fill="#fffdfc"/><path d="M25 2l10 10h-8a2 2 0 01-2-2z" fill="${c}"/><path d="M11 20h18M11 26h18M11 32h11" stroke="${c}" stroke-width="2.8" stroke-linecap="round"/></svg><span></span>`;
    $('span', f.el).textContent = f.name;
    $('#files').append(f.el);
    place(f, ...f.home);
    f.el.addEventListener('pointerdown', e => carry(f, e));
  });
}
const place = (f, x, y) => { f.el.style.transform = `translate(${x}px, ${y}px)`; };

function carry(f, e) {
  if (e.button) return;
  e.preventDefault();
  f.el.setPointerCapture(e.pointerId);
  f.el.classList.remove('home');
  f.el.classList.add('up');
  const from = [e.pageX - f.home[0], e.pageY - f.home[1]];
  let near = false;
  const move = m => {
    place(f, m.pageX - from[0], m.pageY - from[1]);
    near = !!blot.food_near(...world(m.clientX, m.clientY), f.kind);
  };
  const end = m => {
    f.el.removeEventListener('pointermove', move);
    f.el.classList.remove('up');
    blot.food_gone();
    f.el.classList.add('home');
    place(f, ...f.home);
    if (!near || m.type === 'pointercancel') return;
    f.el.classList.add('eaten');
    eaten.push(f);
    blot.eat(f.kind, f.bytes, ...world(m.clientX, m.clientY));
    $('#hint').textContent = 'Poke its belly to get it back';
    say('It ate ' + f.name);
    // On this page nothing stays gone for long.
    setTimeout(() => { if (eaten.includes(f)) returned(f); }, 14000);
  };
  f.el.addEventListener('pointermove', move);
  f.el.addEventListener('pointerup', end, { once: true });
  f.el.addEventListener('pointercancel', end, { once: true });
}
function returned(f) {
  if (!f) return;
  eaten.splice(eaten.indexOf(f), 1);
  const home = $('#files').getBoundingClientRect();
  f.el.classList.remove('eaten', 'home');
  const [x, y] = [me.x * Z - scrollX - home.left - 60, me.y * Z - scrollY - home.top - 60], [a, b] = f.home;
  if (!still) f.el.animate(Array.from({ length: 13 }, (_, n) => {
    const k = n / 12;
    return { transform: `translate(${x + (a - x) * k}px, ${y + (b - y) * k - Math.sin(k * Math.PI) * 130}px) scale(${.3 + .7 * Math.min(1, k * 2)})` };
  }), { duration: 720, delay: 340, fill: 'backwards', easing: 'ease-out' });
  if (!eaten.length) $('#hint').textContent = 'Feed it one';
}

// Everyone it can be

let model = null;
const waiting = [];
function portrait(canvas, i, trick) {
  const side = Math.round(canvas.clientWidth * devicePixelRatio) || 200;
  canvas.width = canvas.height = side;
  blot.pose(i);
  if (trick) blot.pose_trick(Math.random() * tricks.length | 0);
  blot.draw_pose(0, side / 122, side);
  paint(canvas, 2);
  return side;
}
function hang() {
  const any = document.createElement('button');
  Object.assign(any, { type: 'button', className: 'any', textContent: 'Anyone' });
  any.onclick = () => become(Math.random() * shapes.length | 0);
  const seen = new IntersectionObserver(list => {
    for (const e of list) if (e.isIntersecting) { seen.unobserve(e.target); waiting.push(e.target); }
  }, { rootMargin: '300px' });
  shapes.forEach((name, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.append(document.createElement('canvas'), name);
    b.dataset.shape = i;
    b.setAttribute('aria-pressed', false);
    b.onclick = () => become(i);
    b.onpointerenter = e => {
      if (e.pointerType === 'touch' || still || waiting.includes(b)) return;
      const canvas = $('canvas', b);
      model = { canvas, side: portrait(canvas, i, true), left: 1.6 };
    };
    $('#wall').append(b);
    seen.observe(b);
  });
  $('#wall').prepend(any);
}
function drawWall(dt) {
  if (model) {
    blot.draw_pose(dt, model.side / 122, model.side);
    paint(model.canvas, 2);
    if ((model.left -= dt) < 0) model = null;
  } else {
    for (const b of waiting.splice(0, 3)) portrait($('canvas', b), +b.dataset.shape);
  }
}
function mark(i) {
  for (const b of all('[data-shape]')) b.setAttribute('aria-pressed', +b.dataset.shape === i);
}
function become(i) {
  if (still) wake();
  blot.turn_into(i);
  mark(i);
  kept.set('site-shape', shapes[i]);
  say('Now it is ' + shapes[i]);
  awake = true;
}

function wake() {
  still = false;
  kept.set('awake', 'yes');
  $('#wake').hidden = true;
  blot.trick(0);
  awake = true;
}
$('#wake').onclick = wake;

// What it is up to, in as few words as possible

const SAYS = {
  Hatch: ['Something is dripping.'],
  Rest: ['Sitting on “{word}”.', 'Guarding the word “{word}”.', 'Thinking. Probably.', 'Doing nothing, and doing it well.'],
  Walk: ['Off for a walk.', 'It has somewhere to be.', 'Pacing.'],
  Look: ['It heard something.'],
  Leap: ['Hup.'],
  Mount: ['Climbing.'],
  Hang: ['Uh oh.'],
  Fall: ['Falling.'],
  Land: ['Ouch.'],
  Splat: ['Ouch.'],
  Glare: ['You did that.', 'It saw that.', 'It will remember this.'],
  Flinch: ['Careful.'],
  Held: ['Up we go.', 'Now throw it.'],
  Pet: ['It likes that.', 'More of that.'],
  Poke: ['Hey.'],
  Yawn: ['Somebody is tired.'],
  Sleep: ['Asleep on “{word}”.', 'Asleep. Whisper.'],
  Wake: ['Oh. You again.'],
  Greet: ['Oh. You again.'],
  Plot: ['It is planning something.'],
  Stare: ['It is staring at you.'],
  Tap: ['It wants something.'],
  Cross: ['Leaving footprints.'],
  Caught: ['Caught.'],
  Innocent: ['It was like that when it got here.'],
  Peek: ['You found it.'],
  Smell: ['It smells food.'],
  Eat: ['Eating {file}.'],
  Spit: ['Not that.'],
  Burp: ['Excuse it.'],
  Turn: ['One moment.'],
  Aha: ['It learned something.'],
  Hop: ['Hop.'],
  Spin: ['Nobody asked for a spin.'],
  Flip: ['A backflip.'],
  Puddle: ['It is a puddle now.'],
  Tall: ['Being tall.'],
  Wave: ['It waved.'],
  Shake: ['Shaking it off.'],
  Juggle: ['Juggling ink.'],
  Split: ['Now there are two of it.'],
  Bow: ['Thank you, thank you.'],
  Stomp: ['Stomping.'],
};
const HINTS = ['You can throw these words around.', 'Try closing the line it stands on.', 'Files are food.', 'It can be picked up.', 'Stroke it.'];
let told = '', toldAt = 0, quiet = 0;
function tellAll(now) {
  const what = me.trick || me.act;
  const l = ledges.find(l => l.id === me.win), x = me.x * Z;
  const word = l?.words?.find(w => x <= w.x1 + 4)?.word;
  const fits = (SAYS[what] ?? []).filter(s => word || !s.includes('{word}'));
  if (what !== told && fits.length && now - toldAt > (what === 'Rest' ? 2600 : 700)) {
    told = what;
    put(fits[Math.random() * fits.length | 0]);
    if (l?.name === 'button' && what === 'Rest') put('Sitting on the download button. Subtle.');
  } else if (now - toldAt > 9000 && now - quiet > 24000) {
    quiet = now;
    put(HINTS[Math.random() * HINTS.length | 0]);
  }
  function put(s) {
    toldAt = now;
    $('#now').textContent = s.replace('{word}', word).replace('{file}', eaten.at(-1)?.name ?? 'something');
    $('#now').hidden = false;
  }
}

// Which computer to talk about

const choose = which => { document.documentElement.dataset.on = which; stale = awake = true; };
for (const a of all('.get')) a.addEventListener('click', () => choose(a.dataset.for));
choose('windows');

// Living

let last = 0, due = 0, saved = 0;
const remember = () => { saved = performance.now(); kept.set('mind', heard(blot.save())); };

function step(now) {
  const dt = Math.min((now - last) / 1000, .4);
  last = now;
  if (finger && now - finger.at > 280 && finger.far < 9) lift();
  swing(dt);
  if (stale) measure();
  view();
  const d = new Date();
  blot.sense(...world(pointer.x, pointer.y), pointer.down, typed, (now - stirred) / 1000, Date.now() / 1000, d.getHours() + d.getMinutes() / 60, 0);
  typed = false;
  // Nobody visits a page to watch a drop dry.
  const fps = blot.tick(me.act === 'Hatch' ? dt * 1.6 : dt);
  // Falling off because someone scrolled is no reason to be cross with them.
  if (now - scrolled < 1500) blot.forgive();
  ask();
  if (!holding) fetchBack(dt);
  for (let e; (e = blot.next_event());) if (e === 1) returned(eaten[eaten.length - 1]);

  const scale = Z * Math.min(devicePixelRatio, 2);
  blot.draw(scale);
  paint($('#blot'), 0, scale);
  const l = me.on === 'behind' && ledges.find(l => l.id === me.win);
  if (l) {
    // Whatever it hides behind covers the rest of it.
    const c = $('#blot'), y = Math.round(l.y0 / Z * scale) - blot.canvas_y(0);
    c.getContext('2d').clearRect(0, y, c.width, c.height);
  }
  $('#prints').hidden = !(me.prints && blot.draw_marks(scale));
  if (!$('#prints').hidden) paint($('#prints'), 1, scale);
  tellAll(now);
  if (now - saved > 60000) remember();
  return fps;
}

function frame(now) {
  requestAnimationFrame(frame);
  drawWall(Math.min((now - last) / 1000, .05));
  if (now < due - 3 && !awake && !stale) return;
  awake = false;
  const fps = step(now);
  due = fps >= 60 ? 0 : now + 1000 / fps;
}

await document.fonts.ready;
layFiles();
hang();
measure();
view();
blot.sense(...world(pointer.x, pointer.y), false, false, 0, Date.now() / 1000, new Date().getHours(), 0);
const mind = kept.get('mind');
if (!(mind && blot.wake(tell(mind)))) blot.hatch(Math.random() * 2 ** 31);
else dropAt(innerWidth * .42);
const before = Math.max(0, shapes.indexOf(kept.get('site-shape') ?? 'Blot'));
blot.wear(before);
mark(before);
blot.set_calm(true);
ask();
if (still) {
  // All of this happens before anyone sees it.
  for (let n = 0; n < 300 && (me.on === 'air' || me.act === 'Hatch' || n < 60); n++) { blot.tick(.034); ask(); }
  blot.nap();
  for (let n = 0; n < 150; n++) blot.tick(.034);
  $('#wake').hidden = false;
}
new ResizeObserver(() => { stale = awake = true; }).observe(document.body);
addEventListener('pagehide', remember);
document.documentElement.dataset.alive = '';
last = saved = performance.now();
requestAnimationFrame(frame);

/** For looking at from the console. */
export const state = () => ({ ...me, size: Z, ledges });
