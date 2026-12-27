// Everyone it can be, in one heap. They can be thrown, and one dropped on another
// becomes both.

const FALL = 2300, STEP = 1 / 420, MOST = 104;

/**
 * draw(canvas, who, scale) paints a creature and says where its middle is and how
 * big it is. picked(who) and mixed(a, b) hear what people do. A creature is a list
 * of four numbers, for its body, head, tail and coat.
 */
export function heap(box, everyone, { draw, picked, mixed, nameOf, calm }) {
  const tag = box.querySelector('.tag');
  let toys = [], waiting = everyone.map((_, i) => [i, i, i, i]), W = 0, H = 0, k = 1, quiet = 0, seen = false;
  let held = null, under = null, over = null;

  function measure() {
    const w = box.clientWidth, h = box.clientHeight, narrow = w < 760;
    const was = k;
    // Small enough for the heap to stay under the words.
    k = Math.sqrt(w * (narrow ? 400 : 330) * .8 / (everyone.length * 2290));
    if (Math.abs(k / was - 1) > .04) for (const t of toys) paint(t);
    [W, H] = [w, h];
    quiet = 0;
  }

  function paint(t) {
    const dpr = Math.min(devicePixelRatio, 2);
    const { x, y, r, side } = draw(t.canvas, t.who, k * dpr);
    t.r = r / dpr;
    t.el.style.width = t.el.style.height = t.r * 2 + 'px';
    Object.assign(t.canvas.style, {
      width: side / dpr + 'px', height: side / dpr + 'px',
      left: t.r - x / dpr + 'px', top: t.r - y / dpr + 'px', transformOrigin: `${x / dpr}px ${y / dpr}px`,
    });
  }

  function add(who, x, y, fresh) {
    const el = document.createElement('button'), canvas = document.createElement('canvas');
    el.type = 'button';
    el.className = fresh ? 'toy new' : 'toy';
    el.setAttribute('aria-label', nameOf(who));
    el.append(canvas);
    const t = { el, canvas, who, x: 0, y: 0, vx: (Math.random() - .5) * 300, vy: 0, a: (Math.random() - .5) * 2, w: (Math.random() - .5) * 6, r: 30 };
    paint(t);
    t.x = x ?? t.r + Math.random() * (W - t.r * 2);
    t.y = y ?? -t.r - Math.random() * 200;
    if (fresh) [t.a, t.vy] = [0, -500];
    box.append(el);
    toys.push(t);
    quiet = 0;
    listen(t);
    return t;
  }
  function drop(t) {
    t.el.remove();
    toys = toys.filter(o => o !== t);
  }

  function listen(t) {
    let from = null;
    t.el.addEventListener('pointerdown', e => {
      if (e.button) return;
      const r = box.getBoundingClientRect();
      from = { x: e.clientX, y: e.clientY, far: 0 };
      if (e.pointerType === 'touch') return;
      t.el.setPointerCapture(e.pointerId);
      held = t;
      t.to = [e.clientX - r.left, e.clientY - r.top];
      t.el.classList.add('held');
      quiet = 0;
    });
    t.el.addEventListener('pointermove', e => {
      if (!from) return;
      from.far = Math.max(from.far, Math.hypot(e.clientX - from.x, e.clientY - from.y));
      if (held !== t) return;
      const r = box.getBoundingClientRect();
      t.to = [e.clientX - r.left, e.clientY - r.top];
      quiet = 0;
    });
    const end = () => {
      const other = under;
      if (held === t) { held = null; t.el.classList.remove('held'); }
      aim(null);
      quiet = 0;
      if (from && from.far > 7 && other && Math.hypot(t.vx, t.vy) < 900) join(t, other);
    };
    t.el.addEventListener('pointerup', end);
    t.el.addEventListener('pointercancel', () => { from = null; end(); });
    t.el.addEventListener('click', e => {
      const dragged = e.detail && from?.far > 7;
      from = null;
      if (dragged) return;
      t.vy -= 620;
      t.w += (Math.random() - .5) * 16;
      quiet = 0;
      picked(t.who);
    });
    t.el.addEventListener('pointerenter', e => { if (e.pointerType !== 'touch') over = t; });
    t.el.addEventListener('focus', () => { if (t.el.matches(':focus-visible')) over = t; });
    for (const gone of ['pointerleave', 'blur']) t.el.addEventListener(gone, () => { if (over === t) over = null; });
  }

  function aim(t) {
    if (t === under) return;
    under?.el.classList.remove('under');
    under = t;
    t?.el.classList.add('under');
  }

  function join(a, b) {
    drop(a);
    drop(b);
    over = null;
    const mixes = toys.filter(t => new Set(t.who).size > 1);
    if (toys.length + 3 > MOST && mixes.length) drop(mixes[0]);
    const who = mixed(a.who, b.who);
    add(who, b.x, b.y, true);
    // Nobody is ever used up.
    for (const t of [a, b]) if (new Set(t.who).size === 1) waiting.push(t.who);
  }

  function step(h) {
    for (const t of toys) {
      if (t === held) {
        t.vx = Math.max(-3200, Math.min(3200, (t.to[0] - t.x) * 24));
        t.vy = Math.max(-3200, Math.min(3200, (t.to[1] - t.y) * 24));
      } else t.vy += FALL * h;
      t.ox = t.x;
      t.oy = t.y;
      t.x += t.vx * h;
      t.y += t.vy * h;
    }
    const touching = [];
    for (let i = 0; i < toys.length; i++) {
      const a = toys[i];
      if (a === held) continue;
      for (let j = i + 1; j < toys.length; j++) {
        const b = toys[j], dx = b.x - a.x, dy = b.y - a.y, far = a.r + b.r;
        if (b === held || dx > far || dx < -far || dy > far || dy < -far) continue;
        const d = Math.hypot(dx, dy) || .01;
        if (d >= far) continue;
        const nx = dx / d, ny = dy / d, deep = Math.min((far - d) / 2, .9);
        a.x -= nx * deep; a.y -= ny * deep;
        b.x += nx * deep; b.y += ny * deep;
        touching.push([a, b, nx, ny, (b.vx - a.vx) * nx + (b.vy - a.vy) * ny]);
      }
    }
    for (const t of toys) {
      if (t === held) continue;
      const wall = t.x < t.r ? -1 : t.x > W - t.r ? 1 : 0;
      if (wall) { t.x = wall < 0 ? t.r : W - t.r; touching.push([t, null, wall, 0, -t.vx * wall]); }
      if (t.y > H - t.r) { t.y = H - t.r; touching.push([t, null, 0, 1, -t.vy]); }
    }
    for (const t of toys) if (t !== held) { t.vx = (t.x - t.ox) / h; t.vy = (t.y - t.oy) / h; }
    for (const [a, b, nx, ny, hit] of touching) {
      // They bounce a little, and roll instead of sliding.
      const kick = hit < -140 ? -hit * .34 : 0, share = b ? .5 : 1;
      a.vx -= nx * kick * share; a.vy -= ny * kick * share;
      if (b) { b.vx += nx * kick * share; b.vy += ny * kick * share; }
      const tx = -ny, ty = nx;
      const slide = ((b?.vx ?? 0) - a.vx) * tx + ((b?.vy ?? 0) - a.vy) * ty - a.w * a.r - (b ? b.w * b.r : 0);
      const j = slide / (b ? 6 : 3) * .6;
      a.vx += tx * j; a.vy += ty * j; a.w += 2 * j / a.r;
      if (b) { b.vx -= tx * j; b.vy -= ty * j; b.w += 2 * j / b.r; }
    }
    for (const t of toys) {
      // Heavy at the bottom, so most of them end up on their feet.
      t.w += (-Math.sin(t.a) * 46 - t.w * 2.4) * h;
      t.a += t.w * h;
    }
  }

  function place() {
    for (const t of toys) {
      t.el.style.transform = `translate(${t.x - t.r}px, ${t.y - t.r}px)`;
      t.canvas.style.transform = `rotate(${t.a}rad)`;
    }
    const t = held ?? over;
    tag.hidden = !t;
    if (!t) return;
    tag.textContent = under ? `${nameOf(held.who)} + ${nameOf(under.who)}` : nameOf(t.who);
    const x = Math.max(8, Math.min(W - tag.offsetWidth - 8, t.x - tag.offsetWidth / 2));
    tag.style.transform = `translate(${x}px, ${t.y - t.r - 44}px)`;
  }

  /** Returns the creature under the pointer, so that it can be brought to life. */
  function tick(dt) {
    if (!seen || !W) return null;
    if (waiting.length && toys.length < MOST + 2) for (const who of waiting.splice(0, calm() ? 6 : 1)) add(who);
    if (quiet > .7) { place(); return over; }
    const fast = calm() ? 10 : 1, n = Math.max(1, Math.round(Math.min(dt, .04) * fast / STEP));
    for (let i = 0; i < n; i++) step(STEP);
    if (held) {
      let best = null, near = 1e9;
      for (const o of toys) {
        const d = Math.hypot(o.x - held.x, o.y - held.y);
        if (o !== held && d < near && d < (o.r + held.r) * .62) [best, near] = [o, d];
      }
      aim(best);
    }
    const busy = held || waiting.length || toys.some(t => Math.abs(t.vx) + Math.abs(t.vy) > 14 || Math.abs(t.w) > .25);
    quiet = busy ? 0 : quiet + dt;
    place();
    return over;
  }

  function shake() {
    for (const t of toys) {
      t.vx += (Math.random() - .5) * 1700;
      t.vy -= 700 + Math.random() * 1100;
      t.w += (Math.random() - .5) * 24;
    }
    quiet = 0;
  }

  new ResizeObserver(measure).observe(box);
  new IntersectionObserver(list => { seen = list.at(-1).isIntersecting; }, { rootMargin: '60px' }).observe(box);
  return { tick, shake, repaint: paint, toys: () => toys };
}
