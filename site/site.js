// The creature on this page is the real one, compiled for the web. The page is its
// world. The big words are the windows it walks on, and the bottom of the view is
// its floor.

import { heap } from './heap.js';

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
  const [act, on, win, x, y, , , , , shape, lessons, prints, trick, recipe] = heard(blot.state()).split('\t');
  me = { act, on, win: +win, x: +x, y: +y, shape: +shape, lessons: lessons.split(',').map(Number), prints: +prints, trick, recipe };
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
  Object.assign(shut, { type: 'button', className: 'shut', tabIndex: -1 });
  shut.innerHTML = '<svg viewBox="0 0 14 14"><path d="M2 2l10 10M12 2L2 12" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/></svg>';
  shut.setAttribute('aria-hidden', true);
  shut.onclick = () => {
    l.gone = stale = awake = true;
    l.el.classList.add('gone');
    setTimeout(() => {
      l.gone = false;
      stale = awake = true;
      l.el.classList.remove('gone');
      l.el.classList.add('back');
      setTimeout(() => l.el.classList.remove('back'), 320);
    }, 3600);
  };
  l.el.append(shut);
  l.el.addEventListener('pointerdown', e => {
    if (e.button || e.pointerType === 'touch' || shut.contains(e.target)) return;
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
/** The ball comes along when someone scrolls away from it. */
let ballLost = 0;
function rollBack(dt) {
  if (!blot.ball_out()) return;
  const y = heard(blot.ball_state()).split('\t')[1] * Z - scrollY;
  ballLost = y > innerHeight + 60 || y < -innerHeight ? ballLost + dt : 0;
  if (ballLost < .8) return;
  ballLost = 0;
  blot.put_away_ball();
  blot.take_out_ball();
}
function dropAt(x, y = scrollY - 50) {
  lost = 0;
  blot.drop_in(x / Z, y / Z);
}

// The pointer

const pointer = { x: innerWidth * .6, y: innerHeight * .4, down: false };
let stirred = performance.now(), typed = false, holding = false, throwing = false, finger = null, swallow = false;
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
  if (e.button === 0 && blot.ball_out() && blot.grab_ball(...world(e.clientX, e.clientY))) {
    stop(e);
    throwing = pointer.down = true;
    document.body.classList.add('holding');
    return;
  }
  if (e.button === 0 && !e.target.closest?.('.file, .toy') && onBlot(e.clientX, e.clientY)) {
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
  if (!holding) document.body.classList.toggle('over-blot', e.pointerType !== 'touch' && !e.buttons && (onBlot(e.clientX, e.clientY) || !!blot.touches_ball(...world(e.clientX, e.clientY))));
}, true);
function up(e) {
  if (!e.isPrimary) return;
  if (throwing) {
    throwing = pointer.down = false;
    blot.drop_ball();
    document.body.classList.remove('holding');
  }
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
  if (e.touches.length === 1 && (throwing || onBlot(t.clientX, t.clientY))) e.preventDefault();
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
    f.home = [i * Math.min(132, ($('#files').clientWidth - 120) / 2), i % 2 * 12];
    f.el = document.createElement('div');
    f.el.className = 'file';
    f.el.innerHTML = `<svg viewBox="0 0 40 48"><path d="M5 5a3 3 0 013-3h17l10 10v31a3 3 0 01-3 3H8a3 3 0 01-3-3z" fill="#fffdfc"/><path d="M25 2l10 10h-8a2 2 0 01-2-2z" fill="${c}"/><path d="M11 20h18M11 26h18M11 32h11" stroke="${c}" stroke-width="2.8" stroke-linecap="round"/></svg><span></span>`;
    $('span', f.el).textContent = f.name;
    $('#files').append(f.el);
    place(f, ...f.home);
    f.el.addEventListener('pointerdown', e => carry(f, e));
    // A swipe that starts on a file scrolls the page. Holding the file first picks it up.
    f.el.addEventListener('touchmove', e => {
      // A busy page can notice the finger late, so what counts is when it moved.
      if (f.up && e.timeStamp - f.since < 250) put(f);
      if (f.up) e.preventDefault();
    }, { passive: false });
    f.el.addEventListener('contextmenu', e => { if (f.up) e.preventDefault(); });
  });
}
const place = (f, x, y) => { f.el.style.transform = `translate(${x}px, ${y}px)`; };

function pick(f) {
  f.up = true;
  f.el.classList.remove('home');
  f.el.classList.add('up');
}
function put(f) {
  f.up = false;
  f.el.classList.remove('up');
  blot.food_gone();
  f.el.classList.add('home');
  place(f, ...f.home);
}
function feed(f, x, y) {
  put(f);
  f.el.classList.add('eaten');
  eaten.push(f);
  blot.eat(f.kind, f.bytes, ...world(x, y));
  $('#hint').textContent = 'quick, click his belly';
  say('He ate ' + f.name);
  // On this page nothing stays gone for long.
  setTimeout(() => { if (eaten.includes(f)) returned(f); }, 14000);
}

function carry(f, e) {
  if (e.button || f.flying) return;
  const touch = e.pointerType === 'touch';
  if (!touch) e.preventDefault();
  f.el.setPointerCapture(e.pointerId);
  const from = [e.pageX - f.home[0], e.pageY - f.home[1]], start = [e.clientX, e.clientY];
  let near = false, far = 0;
  f.since = e.timeStamp;
  const held = touch ? setTimeout(pick, 250, f) : pick(f);
  const move = m => {
    far = Math.max(far, Math.hypot(m.clientX - start[0], m.clientY - start[1]));
    if (!f.up) return;
    place(f, m.pageX - from[0], m.pageY - from[1]);
    near = !!blot.food_near(...world(m.clientX, m.clientY), f.kind);
  };
  const end = m => {
    clearTimeout(held);
    f.el.removeEventListener('pointermove', move);
    for (const kind of ['pointerup', 'pointercancel']) f.el.removeEventListener(kind, end);
    if (m.type === 'pointercancel') put(f);
    else if (near) feed(f, m.clientX, m.clientY);
    else if (far < 9) toss(f);
    else put(f);
  };
  f.el.addEventListener('pointermove', move);
  for (const kind of ['pointerup', 'pointercancel']) f.el.addEventListener(kind, end);
}

/** One click is enough, then it flies over to him. */
function toss(f) {
  pick(f);
  f.flying = true;
  const began = performance.now(), [a, b] = f.home;
  const fly = () => {
    const k = still ? 1 : Math.min(1, (performance.now() - began) / 560), home = $('#files').getBoundingClientRect();
    const x = me.x * Z - scrollX, y = me.y * Z - scrollY;
    place(f, a + (x - home.left - 60 - a) * k, b + (y - home.top - 36 - b) * k - Math.sin(k * Math.PI) * 70);
    awake = true;
    const near = !!blot.food_near(...world(x, y), f.kind);
    if (k < 1) return requestAnimationFrame(fly);
    f.flying = false;
    if (near && me.on !== 'behind') feed(f, x, y);
    else put(f);
  };
  fly();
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
  if (!eaten.length) $('#hint').textContent = 'he’s hungry';
}

// Everyone he can be

/** A body, a head, a tail and a coat, as catalogue numbers. */
const plain = who => new Set(who).size === 1;
const pose = who => plain(who) ? blot.pose(who[0]) : blot.mix_pose(tell(heard(blot.mix_of(...who)).split('\t')[0]));
function nameOf(who) {
  if (plain(who)) return shapes[who[0]].toLowerCase();
  const [first, second] = [who[0], ...who.slice(1).filter(i => i !== who[0])];
  return `${shapes[first]} ${shapes[second]}`.toLowerCase();
}

/** Paints one and finds its middle, since some are mostly ears. */
function draw(canvas, who, scale) {
  const side = Math.round(150 * scale);
  pose(who);
  blot.pose_trick(Math.random() * tricks.length | 0);
  blot.draw_pose(.03, scale, side, false);
  canvas.width = canvas.height = side;
  paint(canvas, 2);
  const px = new Uint32Array(memory.buffer, blot.pixels(2), side * side);
  let x0 = side, x1 = 0, y0 = side, y1 = 0;
  for (let y = 0; y < side; y += 2) for (let x = 0; x < side; x += 2) {
    if (px[y * side + x] >>> 24 < 90) continue;
    if (x < x0) x0 = x;
    if (x > x1) x1 = x;
    if (y < y0) y0 = y;
    if (y > y1) y1 = y;
  }
  return { x: (x0 + x1) / 2, y: (y0 + y1) / 2, r: Math.sqrt((x1 - x0) * (y1 - y0)) * .47, side };
}

// A link can say who he should be, like #tiger or #cow.tiger.tiger.cow
const slug = name => name.toLowerCase().replaceAll(' ', '-');
const linkTo = who => location.origin + location.pathname + '#' + (plain(who) ? [who[0]] : who).map(i => slug(shapes[i])).join('.');
function linked() {
  const who = location.hash.slice(1).split('.').map(n => shapes.findIndex(s => slug(s) === n));
  if (who.includes(-1) || ![1, 4].includes(who.length)) return null;
  history.replaceState(null, '', location.pathname);
  return who.length === 1 ? Array(4).fill(who[0]) : who;
}
let him = null;
async function pass(url, button) {
  if (button.told) return;
  if (navigator.share && matchMedia('(pointer: coarse)').matches) {
    try { return await navigator.share({ url }); } catch (e) { if (e.name === 'AbortError') return; }
  }
  button.told = button.textContent;
  try {
    await navigator.clipboard.writeText(url);
    button.textContent = 'Link copied';
  } catch {
    history.replaceState(null, '', url);
    button.textContent = 'Copy the address up top';
  }
  setTimeout(() => { button.textContent = button.told; button.told = null; }, 2500);
}
$('#send').onclick = e => pass(linkTo(him), e.currentTarget);

const an = name => (/^[aeiou]/.test(name) && !/^uni/.test(name) ? 'an ' : 'a ') + name;
function retitle(who) {
  const name = nameOf(who), line = $('#now-a');
  $('#pit [data-line]').firstChild.data = 'Now he’s ' + (name === 'blot' ? 'just' : an(name).split(' ')[0]);
  line.firstChild.data = name;
  $('#send').hidden = name === 'blot';
  line.style.fontSize = name.length > 13 ? `min(1em, ${94 / name.length}vw)` : '';
  stale = true;
}
function become(who) {
  if (still) wake();
  const recipe = plain(who) ? '' : heard(blot.mix_of(...who)).split('\t')[0];
  if (recipe) blot.mix_turn_into(tell(recipe));
  else blot.turn_into(who[0]);
  retitle(who);
  kept.set('site-shape', who.join());
  him = who;
  say('Now he is ' + nameOf(who));
  awake = true;
}
/** The one below keeps its body and gets the coat and the tail of the other. */
function both(a, b) {
  const gives = (role, i, or) => blot.mix_gives(role, i) ? i : or;
  const coat = gives(3, a[3], b[3]);
  // One of the two has to show, whatever they are.
  const who = [b[0], coat === a[3] ? b[1] : a[1], gives(2, a[2], b[2]), coat];
  become(who);
  note('great. a ' + nameOf(who), 4000);
  return who;
}
const crowd = heap($('#heap'), shapes, { draw, nameOf, picked: become, mixed: both, calm: () => still });
$('#shake').onclick = crowd.shake;

/** The one under the pointer comes to life. */
let model = null, lively = 0;
function liven(toy, dt) {
  if (toy !== model) {
    model = toy;
    lively = 0;
    if (toy && !still) { pose(toy.who); blot.pose_trick(Math.random() * tricks.length | 0); lively = 1.7; }
  }
  if (!model || lively <= 0) return;
  lively -= dt;
  const side = model.canvas.width;
  blot.draw_pose(dt, side / 150, side, false);
  paint(model.canvas, 2);
}

// His diary, which is about whoever is on the page

let page = '', reading = false, readAt = 0;
function write(line) {
  const [day, date, , text] = line.split('\t');
  if (text === page) return;
  page = text;
  $('#day').textContent = day;
  $('#date').textContent = date;
  $('#entry').replaceChildren(...text.split(' ').map((w, i) => {
    const span = document.createElement('span');
    span.textContent = w + ' ';
    span.style.animationDelay = i * 45 + 'ms';
    return span;
  }));
}
function keepDiary(now) {
  if (reading || now - readAt < 1500) return;
  readAt = now;
  write(heard(blot.diary_today()));
}
$('#other').onclick = () => {
  reading = !reading;
  $('#other').textContent = reading ? 'Back to today' : 'Read a random day';
  $('#whose').textContent = reading ? 'hey, that’s private' : 'He wrote this just now. It’s about you.';
  if (reading) write(heard(blot.diary_sample(Math.random() * 1e6 | 0)));
  readAt = 0;
};

// The ball

function ball(out) {
  if (still) wake();
  if (out) blot.take_out_ball(); else blot.put_away_ball();
  $('#ball').setAttribute('aria-pressed', out);
  awake = true;
}
$('#ball').onclick = () => ball(!blot.ball_out());

function wake() {
  still = false;
  kept.set('awake', 'yes');
  $('#wake').hidden = true;
  blot.trick(0);
  awake = true;
}
$('#wake').onclick = wake;

// What he is up to

const SAYS = {
  Hatch: ['hang on, he’s hatching'],
  Rest: ['he’s sitting on “{word}”', 'he’s just sitting there', 'nothing going on'],
  Walk: ['going for a walk', 'he’s walking'],
  Look: ['he heard something'],
  Leap: ['jump'],
  Mount: ['climbing up'],
  Hang: ['oh no'],
  Fall: ['whoops'],
  Land: ['ow'],
  Splat: ['ouch'],
  Glare: ['he’s mad at you', 'he saw that'],
  Flinch: ['you scared him'],
  Held: ['you can throw him', 'put him down'],
  Pet: ['aw he likes that'],
  Poke: ['hey'],
  Yawn: ['he’s tired'],
  Sleep: ['shh he’s asleep'],
  Wake: ['he’s up'],
  Greet: ['he says hi'],
  Stare: ['he’s staring at you'],
  Tap: ['he wants something'],
  Cross: ['great, footprints'],
  Peek: ['he’s hiding'],
  Smell: ['he smells food'],
  Eat: ['he’s eating {file}'],
  Spit: ['he didn’t like that'],
  Burp: ['burp'],
  Turn: ['hang on'],
  Aha: ['he learned a trick'],
  Play: ['he’s got the ball', 'he’s playing'],
  Dance: ['he’s dancing'],
  Hop: ['hop'],
  Spin: ['wheee'],
  Flip: ['backflip'],
  Puddle: ['he’s a puddle. it’s fine, he does that'],
  Tall: ['he can also be tall'],
  Wave: ['hi'],
  Shake: ['brrr'],
  Juggle: ['he’s juggling'],
  Split: ['wait there’s two of him'],
  Bow: ['he’s bowing'],
  Stomp: ['stomp stomp'],
};
const HINTS = ['you can drag the big words around', 'try closing the word he’s standing on', 'you can pick him up and throw him', 'pet him, he likes it'];
// What he does when nobody asked.
const IDLE = ['Rest', 'Walk', 'Look', 'Leap', 'Mount', 'Hang', 'Fall', 'Land', 'Splat', 'Yawn', 'Sleep', 'Wake', 'Stare', 'Tap', 'Cross', 'Hop'];
/** On a phone he only goes on about it from up on the big words, where nothing is in the way. */
const hushed = what => innerWidth < 760 && me.on !== 'edge' && IDLE.includes(what);
let told = '', toldAt = 0, quiet = 0, hint = 0, until = 0, above = null;
const links = all('.top a');
/** Whether something there would leave the links at the top alone. */
const free = (x, y, w, h) => scrollY > 90 || !links.some(a => {
  const r = a.getBoundingClientRect();
  return x < r.right + 8 && x + w > r.left - 8 && y < r.bottom + 4 && y + h > r.top - 8;
});
/** Keeps the words over his head. */
function follow() {
  const el = $('#now');
  if (el.hidden) return;
  const now = performance.now();
  el.classList.toggle('old', now - toldAt > Math.max(2600, until - toldAt) || now > until && hushed(told));
  const w = el.offsetWidth, h = el.offsetHeight, tall = 92 * Z / 1.5, y = me.y * Z - scrollY;
  const x = me.x * Z - scrollX, high = y - tall - h + 6;
  // Beside him when there is no room above, or under his feet on a phone.
  const middle = clamp(x - w / 2, 10, innerWidth - w - 24), level = Math.max(8, y - tall / 2 - 16);
  const right = x + 62 + w < innerWidth - 20, left = x - 62 - w > 10;
  const to = high >= 4 && free(middle, high, w, h) ? [middle, high] : right ? [x + 62, level] : left ? [x - 62 - w, level] : [middle, y + 14];
  above = above && Math.hypot(above[0] - to[0], above[1] - to[1]) < 400 ? above.map((v, i) => v + (to[i] - v) * .25) : to;
  el.style.transform = `translate(${above[0].toFixed(1)}px, ${above[1].toFixed(1)}px)`;
}
function note(text, ms = 0) {
  toldAt = performance.now();
  until = toldAt + ms;
  $('#now').textContent = text;
  $('#now').hidden = false;
}
function tellAll(now) {
  if (now < until) return;
  const what = me.trick || me.act;
  const l = ledges.find(l => l.id === me.win), x = me.x * Z;
  const word = l?.words?.find(w => x <= w.x1 + 4)?.word;
  if (hushed(what)) return;
  const fits = (SAYS[what] ?? []).filter(s => word || !s.includes('{word}'));
  if (what !== told && fits.length && now - toldAt > (what === 'Rest' ? 2600 : 600)) {
    told = what;
    const s = l?.name === 'button' && what === 'Rest' ? 'he’s sitting on the download button' : fits[Math.random() * fits.length | 0];
    note(s.replace('{word}', word?.toLowerCase()).replace('{file}', eaten.at(-1)?.name ?? 'something'));
  } else if (now - toldAt > 7000 && now - quiet > 18000) {
    quiet = now;
    note(HINTS[hint++ % HINTS.length], 3500);
  }
}

// Living

let last = 0, due = 0, saved = 0, drawn = 0;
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
  rollBack(dt);
  $('#toy').hidden = !blot.draw_ball(scale);
  if (!$('#toy').hidden) paint($('#toy'), 3, scale);
  $('#ground').hidden = !blot.draw_ball_ground(scale);
  if (!$('#ground').hidden) paint($('#ground'), 4, scale);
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
  follow();
  keepDiary(now);
  if (now - saved > 60000) remember();
  return fps;
}

function frame(now) {
  requestAnimationFrame(frame);
  const since = Math.min((now - drawn) / 1000, .05);
  drawn = now;
  liven(crowd.tick(since), since);
  if (now < due - 3 && !awake && !stale) return;
  awake = false;
  const fps = step(now);
  due = fps >= 60 ? 0 : now + 1000 / fps;
}

await document.fonts.ready;
layFiles();
measure();
view();
blot.sense(...world(pointer.x, pointer.y), false, false, 0, Date.now() / 1000, new Date().getHours(), 0);
const mind = kept.get('mind');
if (!(mind && blot.wake(tell(mind)))) blot.hatch(Math.random() * 2 ** 31);
else dropAt(innerWidth * .42);
const sent = linked();
const before = sent ?? (kept.get('site-shape') ?? '').split(',').map(Number);
if (before.length === 4 && before.every(i => i < shapes.length)) {
  if (plain(before)) blot.wear(before[0]); else blot.mix_wear(tell(heard(blot.mix_of(...before)).split('\t')[0]));
  if (new Set(before).size > 1 || before[0]) retitle(before);
  him = before;
}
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
if (sent) {
  kept.set('site-shape', sent.join());
  setTimeout(() => note('somebody sent you ' + an(nameOf(sent)), 5000), 3200);
}
addEventListener('hashchange', () => { const who = linked(); if (who) become(who); });
last = saved = performance.now();
requestAnimationFrame(frame);

/** For looking at from the console. */
export const state = () => ({ ...me, size: Z, ledges, toys: crowd.toys() });

// The big button is for the computer this page is open on
const machine = navigator.userAgentData?.platform || navigator.platform || '';
const phone = /android|iphone|ipad/i.test(navigator.userAgent) || (/mac/i.test(machine) && navigator.maxTouchPoints > 1);
for (const box of all('.gets')) {
  const main = $('.get', box), words = $('.small', box), other = $('.other', box);
  if (!main || !other) continue;
  if (phone) {
    words.firstChild.data = 'He’s free, but he only lives on computers. Send it to yours.';
    other.remove();
    main.textContent = 'Send me the link';
    main.href = location.origin + location.pathname;
    main.onclick = e => { e.preventDefault(); pass(main.href, main); };
  } else if (/mac/i.test(machine)) {
    [main.href, other.href] = [other.href, main.href];
    words.firstChild.data = 'It’s free. This one’s for Macs, macOS 14 and up.';
    other.textContent = 'Got Windows?';
  }
}

const clip = $('#clip'), roll = $('#roll');
let wanted = !still, seen = false;
const project = () => {
  roll.textContent = wanted ? 'Pause' : 'Play';
  if (wanted && seen) clip.play().catch(() => {});
  else clip.pause();
};
roll.onclick = clip.onclick = () => { wanted = !wanted; project(); };
new IntersectionObserver(([e]) => { seen = e.isIntersecting; project(); }, { threshold: .25 }).observe(clip);
project();
