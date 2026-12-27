// The MAN interface film. Everything is drawn by render(t): t = seconds of film.
// Time is counted in bars and sixteenths of the song (140 BPM): T(bar, sixteenth).
const S16 = 60 / 140 / 4, T = (b, s = 0) => (b * 16 + s) * S16;
const cl = x => x < 0 ? 0 : x > 1 ? 1 : x, mix = (a, b, x) => a + (b - a) * x;
const E = {
  out: x => 1 - Math.pow(1 - x, 5), out3: x => 1 - Math.pow(1 - x, 3), in: x => x * x * x * x, lin: x => x,
  io: x => x < .5 ? 16 * x ** 5 : 1 - Math.pow(-2 * x + 2, 5) / 2, io3: x => x < .5 ? 4 * x ** 3 : 1 - Math.pow(-2 * x + 2, 3) / 2,
  spr: x => x >= 1 ? 1 : 1 - Math.exp(-6.5 * x) * Math.cos(7.2 * x) * (1 - x * x * x),
};
const P = (t, t0, d, e = E.out) => e(cl((t - t0) / d));
function keys(t, k, e = E.io) { // [[time, value|array, duration]...]: moves to a value, starting at time
  let v = k[0][1];
  for (let i = 1; i < k.length; i++) { const [a, b, d, f] = k[i]; if (t <= a) break;
    const p = P(t, a, d, f || e); v = Array.isArray(b) ? b.map((x, j) => mix(v[j], x, p)) : mix(v, b, p); }
  return v;
}
const stage = document.getElementById('stage');
function el(par, cls = '', st = {}, txt) { const e = document.createElement('div'); e.className = cls;
  for (const k in st) { const v = st[k]; e.style[k] = typeof v === 'number' && !/zoom|opacity|zIndex|fontWeight|lineHeight/.test(k) ? v + 'px' : v; }
  if (txt !== undefined) e.textContent = txt; par.appendChild(e); return e; }
// x,y are the centre when given width/height through box()
const box = (par, cls, cx, cy, w, h, st = {}, txt) => el(par, cls, { left: cx - w / 2, top: cy - h / 2, width: w, height: h, ...st }, txt);
const sym = (par, n, cx, cy, s, color, st = {}) => box(par, 'sym', cx, cy, s, s, { maskImage: `url(a/sym/${n}-symbolic.svg)`, color, ...st });
const img = (par, n, cx, cy, s, st = {}) => box(par, 'ic', cx, cy, s, s, { backgroundImage: `url(a/${n})`, ...st });
const text = (par, s, x, cy, size, st = {}, cls = 't') => { // left aligned, or centred with st.cx
  const { cx, right, ...r } = st; const h = Math.round(size * 1.34);
  const o = { top: cy - h / 2, height: h, lineHeight: h + 'px', fontSize: size, whiteSpace: 'nowrap', ...r };
  if (cx !== undefined) { o.left = cx - 600; o.width = 1200; o.textAlign = 'center'; } else if (right !== undefined) { o.left = right - 1200; o.width = 1200; o.textAlign = 'right'; } else o.left = x;
  return el(par, cls, o, s); };
function put(e, { x = 0, y = 0, s = 1, sx, r = 0, o = 1, b = 0, tf } = {}) {
  e.style.opacity = o; e.style.visibility = o < .002 ? 'hidden' : 'visible';
  e.style.transform = tf || `translate(${x.toFixed(3)}px,${y.toFixed(3)}px)${r ? ` rotate(${r}deg)` : ''}${sx !== undefined ? ` scale(${sx},${s})` : s !== 1 ? ` scale(${s.toFixed(5)})` : ''}`;
  e.style.filter = b > .15 ? `blur(${b.toFixed(2)}px)` : 'none';
}
// Slides in at t0 from (dx,dy), and out again at t1.
function slide(e, t, t0, { dx = 0, dy = 0, d = .95, s = 1, e: ez = E.out, b = 0, t1 = 1e9, ox = -dx, oy = -dy, od = .4, os = 1 } = {}) {
  const p = P(t, t0, d, ez), q = P(t, t1, od, E.in), f = cl((t - t0) / (d * .35));
  put(e, { x: dx * (1 - p) + ox * q, y: dy * (1 - p) + oy * q, s: mix(s, 1, p) * mix(1, os, q), o: f * (1 - q), b: b * (1 - cl(p)) });
}
const all = []; // things drawn every frame
const layer = (z, st = {}) => el(stage, 'l', { zIndex: z, ...st });
const show = (e, on) => { e.style.display = on ? 'block' : 'none'; return on; };

// ---------- the parts of MAN ----------
function Bar(par) {
  const e = el(par, 'bar', { left: 10, top: 0, width: 1900 }), X = x => x - 10, it = {};
  const g = () => el(e, '', { left: 0, top: 0, width: 1900, height: 48 });
  it.logo = g(); img(it.logo, 'app/man-logo.svg', X(33), 24, 24);
  it.over = g(); el(it.over, '', { left: X(74), top: 17, width: 9, height: 8, border: '2px solid #fff', borderRadius: 2 }); el(it.over, '', { left: X(68), top: 24, width: 7, height: 7, border: '2px solid #fff', borderRadius: 2 });
  it.page = g(); box(it.page, 'pill', X(125.5), 24, 56, 10, {}); it.dot = box(it.page, '', X(119), 24, 20, 7, { background: '#fff', borderRadius: 9 }); box(it.page, '', X(139), 24, 7, 7, { background: 'rgba(255,255,255,.45)', borderRadius: 9 });
  it.sep1 = g(); box(it.sep1, '', X(161), 24, 1, 22, { background: 'rgba(255,255,255,.24)' });
  it.apps = ['man-pcd', 'org.gnome.Nautilus', 'org.gnome.Software', 'org.gnome.TextEditor', 'org.gnome.Calculator', 'org.gnome.Yelp'].map((n, i) => { const a = g();
    a.hov = box(a, '', X(192 + 48 * i), 24, 38, 38, { background: 'rgba(255,255,255,.17)', borderRadius: 12, opacity: 0 }); a.i = img(a, `app/${n}.svg`, X(192 + 48 * i), 24, 32); return a; });
  it.sep2 = g(); box(it.sep2, '', X(460), 24, 1, 22, { background: 'rgba(255,255,255,.24)' });
  it.trash = g(); img(it.trash, 'app/user-trash.svg', X(490), 24, 32);
  it.stat = g(); box(it.stat, 'pill', X(1697), 24, 104, 35);
  it.st = ['network-wired', 'audio-volume-high', 'system-shutdown'].map((n, i) => { const a = g(); sym(a, n, X(1669 + 28 * i), 24, 16, '#fff'); return a; });
  it.clock = g(); box(it.clock, 'pill', X(1831), 24, 152, 35);
  it.date = g(); text(it.date, 'Jan 1', X(1783), 24, 15, { fontWeight: 700 }, 'w'); it.time = g(); text(it.time, '9:41 AM', X(1833), 24, 15, { fontWeight: 700 }, 'w');
  it.song = g(); const sg = box(it.song, 'pill', X(1543), 24, 178, 35, { background: 'linear-gradient(180deg,rgba(255,120,70,.12),rgba(255,110,70,.55))', borderColor: 'rgba(255,170,120,.7)', overflow: 'hidden' });
  Cover(it.song, X(1472), 24, 26, 7); text(it.song, 'Loyal', X(1494), 24, 14.5, { fontWeight: 700 }, 'w'); it.eq = [0, 1, 2, 3].map(i => el(it.song, '', { left: X(1600 + i * 5), top: 17, width: 3, height: 14, background: '#fff', borderRadius: 2 }));
  put(it.song, { o: 0 });
  return { e, it };
}
function Cover(par, cx, cy, s, r) { const c = box(par, '', cx, cy, s, s, { borderRadius: r, overflow: 'hidden', background: 'linear-gradient(165deg,#ffd9a0 0%,#ff9a62 38%,#e4486b 70%,#5b2a86 100%)' });
  box(c, '', s * .5, s * .52, s * .5, s * .5, { borderRadius: '50%', background: 'linear-gradient(180deg,#fff7dc,#ffc36e)' });
  for (let i = 0; i < 4; i++) box(c, '', s / 2, s * (.62 + i * .09), s, s * (.015 + i * .011), { background: '#4b1f6f' }); return c; }

function Win(par, w, h) { return el(par, 'win', { left: -w / 2, top: -h / 2, width: w, height: h }); } // centred on 0,0 of its parent
function winButtons(par, x, y) { const g = el(par, '', { left: 0, top: 0 }); box(g, 'rb', x, y, 98, 44); ['window-minimize', 'window-maximize', 'window-close'].forEach((n, i) => sym(g, n, x - 30 + 30 * i, y, 15, '#2e3034')); return g; }

function Files(par) {
  const e = Win(par, 890, 550), it = { rows: [], fold: [], pics: [], head: [] };
  const sb = it.sb = el(e, 'pane', { left: 7, top: 7, width: 186, height: 534 }), mn = it.mn = el(e, 'pane', { left: 201, top: 7, width: 680, height: 534 });
  const h = (par, f) => { const g = el(par, '', { left: 0, top: 0 }); f(g); it.head.push(g); return g; };
  h(sb, g => { box(g, 'rb', 28, 28, 42, 42); sym(g, 'system-search', 28, 28, 16, '#2e3034'); }); h(sb, g => text(g, 'Files', 0, 28, 15, { cx: 93 }, 't b')); h(sb, g => { box(g, 'rb', 158, 28, 42, 42); sym(g, 'open-menu', 158, 28, 16, '#2e3034'); });
  h(mn, g => { box(g, 'rb', 28, 28, 42, 42, { opacity: .5 }); sym(g, 'go-previous', 28, 28, 16, '#aaa'); }); h(mn, g => { box(g, 'rb', 78, 28, 42, 42, { opacity: .5 }); sym(g, 'go-next', 78, 28, 16, '#aaa'); });
  it.path = h(mn, g => { el(g, 'path', { left: 106, top: 11, width: 341, height: 34 }); it.pi1 = sym(g, 'user-home', 127, 28, 16, '#2e3034'); it.pt1 = text(g, 'Home', 141, 28, 15, {}, 't b'); it.pi2 = sym(g, 'folder-pictures', 127, 28, 16, '#2e3034'); it.pt2 = text(g, 'Pictures', 141, 28, 15, {}, 't b'); sym(g, 'view-more', 429, 28, 16, '#2e3034'); });
  h(mn, g => { box(g, 'rb', 475, 28, 42, 42); sym(g, 'folder-saved-search', 475, 28, 16, '#2e3034'); }); h(mn, g => { box(g, 'rb', 534, 28, 58, 42); sym(g, 'view-list', 522, 28, 16, '#2e3034'); sym(g, 'pan-down', 550, 28, 16, '#2e3034'); });
  h(mn, g => winButtons(g, 622, 28));
  const R = [['user-home', 'Home', 80], ['document-open-recent', 'Recent', 118], ['starred', 'Starred', 156], ['network-workgroup', 'Network', 194], ['user-trash', 'Trash', 232], ['folder-documents', 'Documents', 283], ['folder-music', 'Music', 321], ['folder-pictures', 'Pictures', 359], ['folder-videos', 'Videos', 397], ['folder-download', 'Downloads', 435], ['folder-satchels', 'Satchels', 473]];
  it.sel = el(sb, 'sel', { left: 6, top: 62, width: 174, height: 36 }); it.line = el(sb, '', { left: 6, top: 257, width: 174, height: 1, background: '#dcdcde' });
  R.forEach(([i, n, y]) => { const g = el(sb, '', { left: 0, top: 0 }); g.s = sym(g, i, 28, y, 16, '#2e3034'); g.x = text(g, n, 44, y, 15); it.rows.push(g); });
  const F = [['user-desktop', 'Desktop'], ['folder-documents', 'Documents'], ['folder-download', 'Downloads'], ['folder-music', 'Music'], ['folder-pictures', 'Pictures'], ['folder-projects', 'Projects'], ['folder-publicshare', 'Public'], ['folder-satchels', 'Satchels'], ['folder-templates', 'Templates'], ['folder-videos', 'Videos']];
  F.forEach(([i, n], k) => { const x = 96 + 162 * (k % 4), y = 131 + 138 * (k / 4 | 0), g = el(mn, '', { left: x, top: y, width: 0, height: 0 }); img(g, `fold/${i}.svg`, 0, 0, 96); text(g, n, 0, 62, 15, { cx: 0 }); it.fold.push(g); });
  const V = [['golden-gate', 'Golden Gate', '50% 40%', 260], ['yosemite', 'Yosemite', '50% 50%', 200], ['western-alps', 'Western Alps', '50% 50%', 200], ['wallpaper', 'Andromeda', '50% 50%', 190], ['hintersee', 'Hintersee', '50% 60%', 190], ['western-alps', 'Morning', '15% 80%', 420], ['wallpaper', 'Deep Space', '88% 90%', 420], ['golden-gate', 'Harbour', '85% 70%', 520], ['yosemite', 'Valley', '20% 85%', 430]];
  V.forEach(([f, n, pos, z], k) => { const x = 119 + 221 * (k % 3), y = 130 + 153 * (k / 3 | 0), g = el(mn, '', { left: x, top: y, width: 0, height: 0 }); box(g, '', 0, 0, 196, 112, { borderRadius: 9, background: `url(a/bg/${f}.jpg) ${pos}/${z}px auto`, boxShadow: '0 2px 7px rgba(0,0,0,.25)' }); text(g, n, 0, 72, 14, { cx: 0 }); it.pics.push(g); });
  const white = (g, p) => { const c = p > .5 ? '#fff' : ''; g.s.style.color = c || 'inherit'; g.x.style.color = c || ''; g.s.style.background = c || '#2e3034'; };
  return { e, it, w: 890, h: 550, pose(t, k = {}) { // k: start times
    const a = k.a ?? -99, open = k.open ?? 1e9, out = k.out ?? 1e9;
    
    it.head.forEach((g, i) => slide(g, t, a + S16 * (1 + i * 1.1), { dy: -52, d: .9, t1: out + i * .02, od: .3 }));
    const ra = k.rows ?? a, fa = k.fold ?? a;
    it.rows.forEach((g, i) => { slide(g, t, ra + S16 * i * 1.25, { dx: -120, d: 1.05, t1: out + S16 * i * .7, od: .3 }); });
    slide(it.line, t, ra + S16 * 6, { dx: -120, d: .8, t1: out }); 
    const m = P(t, open, .5, E.out); put(it.sel, { x: -190 * (1 - P(t, ra, .6)) - 190 * P(t, out, .3, E.in), y: 279 * m }); white(it.rows[0], P(t, ra, .3) * (1 - m) > .5 ? 1 : 0); white(it.rows[7], m > .6 ? 1 : 0);
    it.fold.forEach((g, i) => { const t0 = fa + S16 * 2 * i, p = P(t, t0, 1.15), q = P(t, open + (i === 4 ? 0 : .012 * i), i === 4 ? .5 : .28, i === 4 ? E.out : E.in);
      put(g, { y: 170 * (1 - p), s: mix(.8, 1, p) * (i === 4 ? mix(1, 1.9, q) : mix(1, .86, q)), o: cl((t - t0) / .22) * (1 - q) }); });
    it.pics.forEach((g, i) => slide(g, t, open + .18 + S16 * i, { dy: 210, s: .84, d: 1.05, t1: out + S16 * (8 - i) * .6, oy: 260, od: .34 }));
    const c = m > .5; it.pi1.style.opacity = it.pt1.style.opacity = c ? 0 : 1 - 2 * m; it.pi2.style.opacity = it.pt2.style.opacity = c ? 2 * m - 1 : 0;
  } };
}

const CATS = [['', ['com.man.Verse|Verse', 'org.gnome.Calculator|Calculator', 'org.gnome.Nautilus|Files', 'org.gnome.Calendar|Calendar', 'man-pcd|PCD', 'org.gnome.Settings|Settings', 'marquee|Marquee']],
  ['Creativity', ['org.gnome.Decibels|Audio Player', 'org.gnome.Snapshot|Camera', 'org.gnome.SimpleScan|Scanner', 'org.gnome.Papers|Documents', 'org.gnome.Loupe|Image Viewer', 'org.gnome.Music|Music', 'org.gnome.Showtime|Video Player']],
  ['Productivity', ['org.gnome.TextEditor|Text Editor', 'org.gnome.Contacts|Contacts', 'org.gnome.Maps|Maps', 'org.gnome.clocks|Clocks', 'org.gnome.Weather|Weather', 'org.gnome.Characters|Characters', 'org.gnome.Connections|Connections']],
  ['Utilities', ['com.man.Chronos|Chronos', 'com.man.Snapshots|Snapshots', 'com.man.CopyText|Copy Text', 'com.man.WidgetGallery|Widgets', 'org.gnome.Console|Terminal', 'org.gnome.Software|Software', 'org.gnome.Resources|Resources']],
  ['Other', ['org.gnome.Yelp|Help', 'org.gnome.Logs|Logs', 'org.gnome.baobab|Disk Usage', 'org.gnome.DiskUtility|Disks', 'org.gnome.font-viewer|Fonts', 'com.man.Updater|Updates', 'org.gnome.Tecla|Keyboard']]];
function Launcher(par) {
  const e = el(par, 'glass', { left: -447, top: -356, width: 894, height: 712, borderRadius: 30, overflow: 'hidden' }), it = { apps: [], tabs: [], heads: [] };
  it.grid = sym(e, 'view-app-grid', 42, 39, 24, 'rgba(255,255,255,.8)'); it.ph = text(e, 'Applications', 70, 39, 29, { color: 'rgba(255,255,255,.5)', fontWeight: 400 }, 'w');
  it.typed = text(e, '', 70, 39, 29, { fontWeight: 400 }, 'w'); it.caret = el(e, '', { left: 68, top: 22, width: 2, height: 34, background: '#fff' });
  el(e, '', { left: 22, top: 70, width: 850, height: 1, background: 'rgba(255,255,255,.13)' }); it.l2 = el(e, '', { left: 22, top: 126, width: 850, height: 1, background: 'rgba(255,255,255,.13)' });
  let x = 22; [['Social', 106], ['Creativity', 134], ['Productivity & Finance', 226], ['Games', 112], ['Utilities', 117], ['Other', 103]].forEach(([n, w]) => { const g = el(e, 'pill', { left: x, top: 82, width: w, height: 33 }); text(g, n, 0, 15.5, 15, { cx: w / 2 - 1, fontWeight: 700 }, 'w'); it.tabs.push(g); x += w + 10; });
  const vp = it.vp = el(e, '', { left: 0, top: 128, width: 894, height: 584, overflow: 'hidden' }), sc = it.sc = el(vp, '', { left: 0, top: 0 });
  let y = 56; CATS.forEach(([n, l], c) => { if (n) { it.heads.push(text(sc, n, 32, y - 26, 15, { fontWeight: 700 }, 'w')); y += 30; }
    l.forEach((a, i) => { const [ic, nm] = a.split('|'), g = el(sc, '', { left: 81 + 122 * i, top: y, width: 0, height: 0 }); img(g, `app/${ic}.svg`, 0, 0, 64); g.n = text(g, nm, 0, 50, 14, { cx: 0 }, 'w'); g.px = 81 + 122 * i; g.py = y; it.apps.push(g); }); y += 128; });
  return { e, it, w: 894, h: 712, pose(t, k = {}) {
    const a = k.a ?? -99, burst = k.burst ?? a, down = k.down ?? 1e9, up = k.up ?? 1e9, type = k.type ?? 1e9, go = k.go ?? 1e9, word = 'verse', n = t < type ? 0 : Math.min(5, 1 + Math.floor((t - type) / S16 / 1.5 + 1e-6));
    slide(it.grid, t, a + S16 * 1, { dx: -60 }); slide(it.ph, t, a + S16 * 2, { dx: -80 }); if (n) it.ph.style.opacity = 0;
    it.typed.textContent = word.slice(0, n); it.caret.style.left = 68 + [0, 15, 31.5, 42, 56, 73][n] + 'px'; it.caret.style.opacity = (t - a) > .3 && (n && t < type + .7 || Math.floor((t - a) / (S16 * 4)) % 2 === 0) ? 1 : 0;
    it.tabs.forEach((g, i) => slide(g, t, a + S16 * (2 + i), { dx: 260, d: .8 }));
    const sy = -330 * P(t, down, .8, E.io) + 330 * P(t, up, .5, E.out); put(it.sc, { y: sy });
    const f = P(t, type + S16 * 1.5, .3, E.out3);
    it.heads.forEach((g, i) => { const p = P(t, burst + S16 * (3 + i), .6); put(g, { x: -80 * (1 - p), o: p * (1 - f) }); });
    it.apps.forEach((g, i) => { const c = i % 7, r = i / 7 | 0, dist = Math.hypot(c - 3, (r - 1.6) * 1.1), t0 = burst + dist * S16 * .75, p = P(t, t0, .95, E.spr);
      let X = (366 - (g.px - 81)) * (1 - p) , Y = (250 - g.py) * (1 - p), s = mix(.15, 1, p), o = cl((t - t0) / .12);
      if (i === 0) { const q = P(t, type + S16 * 7, .55, E.out); s *= mix(1, 1.45, q) * (1 - .1 * Math.sin(Math.PI * cl((t - go) / .22))); X += 14 * q; Y += 16 * q; g.n.style.opacity = 1; } else { s *= mix(1, .55, f); o *= 1 - f; }
      put(g, { x: X, y: Y, s, o }); });
  } };
}

const SONGS = [['Night Drive', 'Nova Lane', '#0f2027,#2c5364,#ff7e5f'], ['Paper Moon', 'The Lanterns', '#fbd786,#f7797d,#c6426e'], ['Glasshouse', 'Mira Vale', '#134e5e,#71b280,#e0f2c3'], ['Slow Orbit', 'Kepler', '#20124d,#6a3093,#a044ff'], ['Salt & Light', 'Harbour', '#a1c4fd,#c2e9fb,#ffffff'], ['Low Sun', 'Oda', '#f12711,#f5af19,#ffe29f'], ['Pine', 'North Room', '#0b3d2e,#2e8b57,#a8e063']];
function Verse(par) {
  const e = el(par, '', { left: -640, top: -418, width: 1280, height: 836, borderRadius: 14, overflow: 'hidden', background: 'radial-gradient(900px 600px at 62% 40%,#26304f,#151b2d 70%)', border: '1px solid rgba(255,255,255,.2)', boxShadow: '0 40px 100px rgba(0,0,0,.55)' }), it = { rows: [], cards: [], moods: [] };
  el(e, '', { left: 0, top: 0, width: 1280, height: 37, background: '#1a2236' }); text(e, 'Verse', 0, 18, 15, { cx: 640, fontWeight: 700 }, 'w'); ['window-minimize', 'window-maximize', 'window-close'].forEach((n, i) => { box(e, '', 1193 + 34 * i, 18, 28, 28, { borderRadius: 99, background: 'rgba(255,255,255,.12)' }); sym(e, n, 1193 + 34 * i, 18, 14, '#fff'); });
  it.side = el(e, '', { left: 9, top: 46, width: 198, height: 706, borderRadius: 14, background: 'rgba(255,255,255,.035)', border: '1px solid rgba(255,255,255,.07)' });
  it.sel = el(it.side, '', { left: 9, top: 9, width: 178, height: 38, borderRadius: 14, background: 'linear-gradient(#5b9ff5,#438ce8)', boxShadow: '0 4px 14px rgba(70,140,235,.45)' });
  [['user-home', 'Home', 28], ['system-search', 'Search', 69], ['view-list', 'Library', 110], ['folder-music', 'Local music', 151], ['', 'Albums', 196], ['starred', 'Liked songs', 230], ['list-add', 'New album', 271]].forEach(([i, n, y]) => { const g = el(it.side, '', { left: 0, top: 0 }); if (i) sym(g, i, 31, y, 16, '#fff'); text(g, n, i ? 52 : 21, y, i ? 13.5 : 11.5, { fontWeight: 600, opacity: i ? 1 : .55 }, 'w'); it.rows.push(g); });
  const m = el(e, '', { left: 216, top: 46, width: 1055, height: 706, borderRadius: 14, overflow: 'hidden', background: 'rgba(255,255,255,.03)', border: '1px solid rgba(255,255,255,.07)' });
  const hero = it.hero = el(m, '', { left: 27, top: 25, width: 1002, height: 244, borderRadius: 16, overflow: 'hidden', background: 'linear-gradient(105deg,#6d2f79 0%,#b8446a 48%,#f08a58 100%)' });
  it.ht = [text(hero, 'FRESH SPIN', 26, 64, 11.5, { fontWeight: 700, letterSpacing: '1.4px', color: '#ffd9c4' }, 'w'), text(hero, 'Loyal', 25, 100, 40, { fontWeight: 800 }, 'w'), text(hero, 'ODESZA', 27, 136, 13.5, { opacity: .8 }, 'w')];
  const b1 = el(hero, '', { left: 0, top: 0 }), b2 = el(hero, '', { left: 0, top: 0 }); it.hb = [b1, b2]; it.play = el(b1, '', { left: 26, top: 152, width: 92, height: 38, borderRadius: 99, background: 'linear-gradient(#5b9ff5,#438ce8)' }); sym(it.play, 'media-playback-start', 29, 19, 16, '#fff'); text(it.play, 'Play', 45, 19, 13.5, { fontWeight: 700 }, 'w');
  const bb = el(b2, 'pill', { left: 126, top: 152, width: 145, height: 38 }); sym(bb, 'media-playlist-shuffle', 29, 18, 15, '#fff'); text(bb, 'Another one', 46, 18, 13.5, { fontWeight: 700 }, 'w');
  it.disc = box(hero, '', 802, 122, 184, 184, { borderRadius: '50%', background: 'repeating-radial-gradient(circle,#0b0b0d 0 2px,#1c1c20 3px 4px)' }); it.shine = box(it.disc, '', 92, 92, 184, 184, { borderRadius: '50%', background: 'conic-gradient(transparent 0 8%,rgba(255,255,255,.2) 13%,transparent 19% 58%,rgba(255,255,255,.2) 63%,transparent 69%)' }); Cover(it.disc, 92, 92, 62, '50%');
  it.cover = el(hero, '', { left: 0, top: 0 }); const cv = Cover(it.cover, 802, 122, 192, 12); cv.style.boxShadow = '0 12px 30px rgba(0,0,0,.4)';
  it.d = text(m, 'Discover', 27, 312, 20, { fontWeight: 700, color: '#9cc3ff' }, 'w'); it.m = text(m, 'Pick a mood', 27, 576, 20, { fontWeight: 700 }, 'w');
  SONGS.forEach(([n, a, c], i) => { const g = el(m, '', { left: 28 + 158 * i, top: 344, width: 142, height: 190 }), q = c.split(','); const k = el(g, '', { left: 0, top: 0, width: 142, height: 142, borderRadius: 20, overflow: 'hidden', background: `linear-gradient(${120 + i * 37}deg,${c})` });
    if (i % 3 === 0) box(k, '', 71, 71, 74, 74, { borderRadius: '50%', border: `10px solid rgba(255,255,255,.75)` }); else if (i % 3 === 1) box(k, '', 71, 84, 80, 80, { borderRadius: '50%', background: 'rgba(255,255,255,.82)' }); else [0, 1, 2].forEach(j => box(k, '', 41 + 30 * j, 71, 14, 88 - Math.abs(j - 1) * 34, { borderRadius: 9, background: 'rgba(255,255,255,.8)' }));
    text(g, n, 4, 161, 13, { fontWeight: 700 }, 'w'); text(g, a, 4, 177, 11.5, { opacity: .6 }, 'w'); it.cards.push(g); });
  [['Chill', '#8ea6d6,#54648f'], ['Commute', '#d3a52c,#6a5312'], ['Energize', '#e2566a,#7a1d33'], ['Feel good', '#7fd19a,#33694a'], ['Focus', '#a7a9b8,#55586a'], ['Party', '#9a6ae8,#472a86'], ['Sleep', '#4f7fd9,#1f2f63']].forEach(([n, c], i) => { const g = el(m, '', { left: 27 + 144.5 * i, top: 602, width: 135, height: 62, borderRadius: 13, background: `linear-gradient(170deg,${c})`, border: '1px solid rgba(255,255,255,.18)' }); text(g, n, 12, 46, 13.5, { fontWeight: 700 }, 'w'); it.moods.push(g); });
  const pl = it.pl = el(e, '', { left: 170, top: 760, width: 940, height: 68, borderRadius: 34, background: 'linear-gradient(rgba(74,80,102,.97),rgba(48,53,72,.97))', border: '1px solid rgba(255,255,255,.18)', boxShadow: '0 12px 34px rgba(0,0,0,.4)' });
  sym(pl, 'media-playlist-shuffle', 32, 34, 14, 'rgba(255,255,255,.7)'); sym(pl, 'media-skip-backward', 68, 34, 22, '#fff'); it.p1 = sym(pl, 'media-playback-start', 111, 34, 24, '#fff'); it.p2 = sym(pl, 'media-playback-pause', 111, 34, 24, '#fff'); sym(pl, 'media-skip-forward', 152, 34, 22, '#fff'); sym(pl, 'media-playlist-repeat', 188, 34, 14, 'rgba(255,255,255,.7)');
  it.pn = el(pl, '', { left: 0, top: 0 }); Cover(it.pn, 239, 28, 38, 7); text(it.pn, 'Loyal', 268, 28, 15, { fontWeight: 700 }, 'w'); text(it.pn, 'ODESZA', 314, 28, 13.5, { opacity: .65 }, 'w');
  el(pl, '', { left: 220, top: 51, width: 572, height: 3, borderRadius: 3, background: 'rgba(255,255,255,.25)' }); it.pg = el(pl, '', { left: 220, top: 51, width: 572, height: 3, borderRadius: 3, background: '#fff', transformOrigin: '0 0' }); sym(pl, 'view-list', 866, 34, 17, '#6aa9ff'); sym(pl, 'audio-volume-high', 904, 34, 18, '#fff');
  return { e, it, w: 1280, h: 836, pose(t, k = {}) {
    const a = k.a ?? -99, h = k.hero ?? a, c = k.cards ?? a, mo = k.moods ?? a, p = k.player ?? a, pl = k.play ?? a;
    slide(it.side, t, a, { dx: -80 }); it.rows.forEach((g, i) => slide(g, t, a + S16 * (1 + i), { dx: -90 })); slide(it.sel, t, a + S16, { dx: -200 });
    slide(it.hero, t, h, { dy: 90, s: .94, d: .8 }); it.ht.forEach((g, i) => { slide(g, t, h + S16 * (1.5 + i), { dx: -70 }); }); it.ht[2].style.opacity *= .8; it.hb.forEach((g, i) => slide(g, t, h + S16 * (5 + i), { dy: 60 }));
    slide(it.cover, t, h + S16 * 2, { dx: 340, d: .85 }); const v = P(t, h + S16 * 8, .8); put(it.disc, { x: 80 * v, o: v > 0 ? 1 : 0 }); it.shine.style.transform = `rotate(${20 * Math.sin(t * 1.4)}deg)`;
    slide(it.d, t, c - S16, { dx: -70 }); it.cards.forEach((g, i) => slide(g, t, c + S16 * i, { dx: 420, d: .9 })); slide(it.m, t, mo - S16, { dx: -70 }); it.moods.forEach((g, i) => slide(g, t, mo + S16 * i, { dy: 130, d: .8 }));
    slide(it.pl, t, p, { dy: 120, d: .8, e: E.spr }); const on = t >= pl; it.p1.style.opacity = on ? 0 : 1; it.p2.style.opacity = on ? 1 : 0; slide(it.pn, t, pl, { dy: 24, d: .5 }); it.pg.style.transform = `scaleX(${cl(.003 + Math.max(0, t - pl) * .055)})`; it.pl.style.overflow = 'hidden';
    it.play.style.transform = `scale(${1 - .09 * Math.sin(Math.PI * cl((t - pl + .06) / .24))})`;
  } };
}

function Clock(par) { const e = box(par, 'glass', 0, 0, 440, 520, { borderRadius: 44 }), it = { ticks: [], nums: [] }; const f = el(e, '', { left: 219, top: 225, width: 0, height: 0 });
  box(f, '', 0, 0, 372, 372, { borderRadius: '50%', background: 'rgba(255,255,255,.045)', border: '1px solid rgba(255,255,255,.16)' });
  for (let i = 0; i < 60; i++) { const g = el(f, '', { left: -1.5, top: -174, width: i % 5 ? 1.5 : 4, height: i % 5 ? 7 : 16, borderRadius: 3, background: i % 5 ? 'rgba(255,255,255,.4)' : '#fff', transformOrigin: `${i % 5 ? .75 : 2}px 174px` }); it.ticks.push(g); }
  ['12', '3', '6', '9'].forEach((n, i) => it.nums.push(text(f, n, 0, [-136, 0, 136, 0][i], 30, { cx: [0, 136, 0, -136][i], fontWeight: 700 }, 'w')));
  const hand = (w, l, c) => el(f, '', { left: -w / 2, top: -l, width: w, height: l + 14, borderRadius: w, background: c, transformOrigin: `${w / 2}px ${l}px`, boxShadow: '0 2px 8px rgba(0,0,0,.35)' }); it.h = hand(11, 86, '#fff'); it.m = hand(9, 134, '#fff'); it.s = hand(3.5, 150, '#4a96f3'); box(f, '', 0, 0, 20, 20, { borderRadius: 99, background: '#4a96f3' });
  it.c = text(e, 'London', 0, 466, 27, { cx: 219, fontWeight: 700 }, 'w');
  return { e, pose(t, a) { it.ticks.forEach((g, i) => { const p = P(t, a + i * .008, .5); g.style.transform = `rotate(${i * 6}deg) translateY(${(1 - p) * 40}px)`; g.style.opacity = p; }); it.nums.forEach((g, i) => { const p = P(t, a + S16 * (1 + i), .5); g.style.opacity = p; g.style.transform = `scale(${mix(.5, 1, p)})`; });
    const p = P(t, a + S16, 1.5, E.out), sc = Math.max(0, t - a), H = 9 + 41 / 60; it.h.style.transform = `rotate(${mix(-120, H * 30, p)}deg)`; it.m.style.transform = `rotate(${mix(-500, 246 + sc * .1, p)}deg)`; it.s.style.transform = `rotate(${mix(-300, 100, p) + (Math.floor(sc) + P(sc % 1, 0, .16, E.spr)) * 6}deg)`; slide(it.c, t, a + S16 * 5, { dy: 30 }); } }; }
function Weather(par) { const e = box(par, 'glass', 0, 0, 440, 520, { borderRadius: 44, overflow: 'hidden' }), it = { days: [] };
  it.sun = box(e, '', 150, 130, 130, 130, { borderRadius: '50%', background: 'radial-gradient(circle at 40% 35%,#ffe48a,#ffb52e)', boxShadow: '0 0 70px rgba(255,190,70,.55)' });
  it.cl = el(e, '', { left: 130, top: 120, width: 190, height: 90 }); [[60, 56, 72], [104, 38, 92], [146, 58, 66]].forEach(([x, y, d]) => box(it.cl, '', x, y, d, d, { borderRadius: '50%', background: '#fff' })); el(it.cl, '', { left: 26, top: 52, width: 152, height: 40, borderRadius: 30, background: '#fff' });
  it.n = text(e, '21°', 0, 278, 100, { cx: 230, fontWeight: 300 }, 'w'); it.d = text(e, 'Partly sunny', 0, 350, 23, { cx: 219, opacity: .8 }, 'w');
  ['Sat', 'Sun', 'Mon', 'Tue'].forEach((n, i) => { const g = el(e, '', { left: 70 + 100 * i, top: 0 }); text(g, n, 0, 414, 17, { cx: 0, opacity: .65 }, 'w'); text(g, [22, 24, 19, 20][i] + '°', 0, 456, 26, { cx: 3, fontWeight: 700 }, 'w'); it.days.push(g); });
  return { e, pose(t, a) { const p = P(t, a, 1.1); put(it.sun, { y: 170 * (1 - p), x: 0, o: cl(p * 3), r: 0 }); slide(it.cl, t, a + S16 * 3, { dx: 260, d: 1.2 }); it.n.textContent = Math.round(21 * P(t, a + S16 * 2, .9, E.out3)) + '°'; slide(it.n, t, a + S16 * 2, { dy: 50 }); slide(it.d, t, a + S16 * 4, { dy: 40 }); it.days.forEach((g, i) => slide(g, t, a + S16 * (6 + i), { dy: 70 })); } }; }
function Cal(par) { const e = box(par, 'glass', 0, 0, 440, 520, { borderRadius: 44 }), it = { d: [], w: [] }; it.t = text(e, 'January', 34, 56, 31, { fontWeight: 700 }, 'w'); 'SMTWTFS'.split('').forEach((c, i) => it.w.push(text(e, c, 0, 112, 16, { cx: 48 + 57 * i, opacity: .6, fontWeight: 700 }, 'w')));
  it.on = box(e, '', 48 + 57 * 5, 168, 46, 46, { borderRadius: 99, background: '#3584e4' }); for (let d = 1; d <= 31; d++) { const k = d + 4, g = text(e, String(d), 0, 168 + 62 * (k / 7 | 0), 22, { cx: 48 + 57 * (k % 7), fontWeight: 600 }, 'w'); g.k = k; it.d.push(g); }
  return { e, pose(t, a) { slide(it.t, t, a, { dx: -70 }); it.w.forEach((g, i) => { slide(g, t, a + S16 * (1 + i * .5), { dy: -30 }); g.style.opacity *= .6; }); it.d.forEach(g => { const c = g.k % 7, r = g.k / 7 | 0; slide(g, t, a + S16 * (2 + (c + r) * .9), { dy: 34, d: .6 }); }); const p = P(t, a + S16 * 12, .6, E.spr); put(it.on, { s: p, o: p > 0 ? 1 : 0 }); } }; }

function Calc(par) {
  const e = Win(par, 360, 602), it = { k: [], h: [] }, pn = el(e, 'pane', { left: 7, top: 7, width: 344, height: 586 });
  const h = f => { const g = el(pn, '', { left: 0, top: 0 }); f(g); it.h.push(g); }; h(g => text(g, 'Basic', 0, 26, 14.5, { cx: 134 }, 't b')); h(g => { box(g, 'rb', 206, 26, 40, 40); sym(g, 'open-menu', 206, 26, 15, '#2e3034'); }); h(g => winButtons(g, 288, 26));
  el(pn, '', { left: 0, top: 56, width: 344, height: 212, background: '#f0f0f1' }); it.hist = text(pn, '10 + 4', 0, 226, 19, { right: 326, color: '#77787c' }); it.disp = text(pn, '', 0, 302, 40, { right: 326, fontWeight: 600 });
  const L = [['C', '↑n', '↓n', '÷', 'mod'], ['7', '8', '9', '×', '%'], ['4', '5', '6', '−', '( )'], ['1', '2', '3', '+', '='], ['0', '.', 'x', 'f(x)', '']];
  L.forEach((r, j) => r.forEach((c, i) => { if (!c) return; const eq = c === '=', g = box(pn, 'key', 38 + 67 * i, 365 + 48 * j + (eq ? 24 : 0), 62, eq ? 92 : 43, eq ? { background: 'linear-gradient(#5b9ff5,#3079dc)' } : {}); text(g, c, 0, eq ? 46 : 21.5, 16.5, { cx: 31, fontWeight: i < 3 && j ? 700 : 500, color: eq ? '#fff' : '#2e3034' }); g.c = c; g.i = i; g.j = j; it.k.push(g); }));
  return { e, it, w: 360, h: 602, pose(t, k = {}) { const a = k.a ?? -99, pr = k.press || [], last = pr.filter(p => t >= p[0]);
    it.h.forEach((g, i) => slide(g, t, a + S16 * (1 + i), { dy: -50 })); it.k.forEach((g, n) => { const t0 = a + S16 * (.5 + n * .42), side = g.i < 2 ? -1 : g.i > 2 ? 1 : 0; const p = P(t, t0, .8); let s = 1; for (const [pt, c] of pr) if (c === g.c) s -= .14 * Math.sin(Math.PI * cl((t - pt + .03) / .22)); put(g, { x: side * 190 * (1 - p), y: (side ? 0 : 160) * (1 - p) + 40 * (1 - p), s, o: cl((t - t0) / .2) }); });
    const str = k.done ? '14' : last.map(p => p[1]).join(''), eq = str.includes('=') || k.done; it.disp.textContent = eq ? '14' : str.replace('+', ' + '); it.hist.style.opacity = eq ? 1 : 0; const lp = last.length ? last[last.length - 1][0] : -9, q = P(t, lp, .35); it.disp.style.transform = `translateY(${(1 - q) * (eq ? 34 : 10)}px)`; it.disp.style.fontSize = eq ? '58px' : '40px'; } };
}

function Settings(par, dark) {
  const e = Win(par, 980, 640); if (dark) e.classList.add('dark'); const ink = dark ? '#f3f4f6' : '#2e3034', it = { rows: [], dots: [], cards: [], pics: [] };
  const sb = el(e, 'pane', { left: 7, top: 7, width: 237, height: 624 }), mn = el(e, 'pane', { left: 252, top: 7, width: 720, height: 624 }); it.sb = sb; it.mn = mn;
  it.hd = el(sb, '', { left: 0, top: 0 }); box(it.hd, 'rb', 28, 28, 42, 42); sym(it.hd, 'system-search', 28, 28, 16, ink); text(it.hd, 'Settings', 0, 28, 15, { cx: 118 }, 't b'); box(it.hd, 'rb', 209, 28, 42, 42); sym(it.hd, 'open-menu', 209, 28, 16, ink);
  it.sel = el(sb, 'sel', { left: 6, top: 319, width: 225, height: 43 });
  [['org.gnome.Settings-network', 'Network'], ['org.gnome.Settings-bluetooth', 'Bluetooth'], ['org.gnome.Settings-display', 'Displays'], ['org.gnome.Settings-sound', 'Sound'], ['org.gnome.Settings-power', 'Power'], ['org.gnome.Settings-multitasking', 'Multitasking'], ['org.gnome.Settings-appearance', 'Appearance'], ['org.gnome.Settings-applications', 'Apps'], ['org.gnome.Settings-notifications', 'Notifications'], ['org.gnome.Settings-search', 'Search'], ['org.gnome.Settings-online-accounts', 'Online Accounts'], ['org.gnome.Settings-privacy', 'Privacy']].forEach(([i, n], k) => { const g = el(sb, '', { left: 0, top: 0 }), y = 70.5 + 45 * k, s = k === 6; sym(g, i, 28, y, 16, s ? '#fff' : ink); text(g, n, 48, y, 15, s ? { color: '#fff' } : {}); it.rows.push(g); });
  text(mn, 'Appearance', 0, 24, 15, { cx: 359 }, 't b'); winButtons(mn, 661, 24).querySelectorAll('.sym').forEach(x => x.style.background = ink);
  const card = (y, h, f) => { const g = el(mn, '', { left: 0, top: 0 }); f(g, el(g, 'card', { left: 82, top: y, width: 555, height: h })); it.cards.push(g); };
  card(112, 197, (g, c) => { text(g, 'Style', 82, 89, 15, {}, 't b'); [['Default', 0], ['Dark', 1]].forEach(([n, d], i) => { const x = 178 + 199 * i, b = box(c, '', x, 86, 170, 127, { borderRadius: 8, background: 'url(a/bg/wallpaper.jpg) center/cover', overflow: 'hidden' }); el(b, '', { left: 60, top: 18, width: 85, height: 65, borderRadius: 6, background: '#262728' }); el(b, '', { left: 25, top: 44, width: 85, height: 64, borderRadius: 6, background: d ? '#2c2d2f' : '#fafafa' }); if (i === (dark ? 1 : 0)) box(c, '', x, 86, 178, 135, { borderRadius: 11, border: '3px solid #3584e4' }); text(c, n, 0, 174, 15, { cx: x }); }); });
  card(373, 58, (g, c) => { text(g, 'Accent Color', 82, 350, 15, {}, 't b'); ['#3584e4', '#2190a4', '#3a944a', '#c88800', '#ed5b00', '#e62d42', '#d56199', '#9141ac', '#6f8396'].forEach((k, i) => { it.dots.push(box(c, '', 109 + 42 * i, 29, 24, 24, { borderRadius: 99, background: k })); }); });
  card(495, 160, (g, c) => { text(g, 'Background', 82, 472, 15, {}, 't b'); ['golden-gate', 'hintersee', 'wallpaper'].forEach((k, i) => it.pics.push(box(c, '', 115 + 162 * i, 69, 144, 108, { borderRadius: 7, background: `url(a/bg/${k}.jpg) center/cover` }))); });
  return { e, it, w: 980, h: 640, pose(t, k = {}) { const a = k.a ?? -99;  slide(it.hd, t, a + S16 * 2, { dy: -50 }); it.rows.forEach((g, i) => slide(g, t, a + S16 * (2 + i * .8), { dx: -120 })); slide(it.sel, t, a + S16 * 4, { dx: -240 });
    it.cards.forEach((g, i) => slide(g, t, a + S16 * (3 + 2.5 * i), { dy: 150, d: .9 })); it.dots.forEach((g, i) => { const p = P(t, a + S16 * (8 + i * .7), .7, E.spr); put(g, { s: p, o: p > 0 ? 1 : 0 }); }); it.pics.forEach((g, i) => slide(g, t, a + S16 * (10 + i), { dy: 90, s: .8 })); } };
}

// ---------- the scenes ----------
const white = layer(1), gal = layer(2), black = layer(60, { background: '#000' }); white.id = 'white'; gal.id = 'gal';
// Words that rise one after the other
function Words(str, size, y, color, z = 40, st = {}) { const L = layer(z), r = el(L, '', { left: 0, top: y - size * .75, width: 1920, height: size * 1.5, display: 'flex', justifyContent: 'center', gap: size * .26, lineHeight: size * 1.5 + 'px', fontSize: size, color, fontWeight: 700, letterSpacing: -size * .022 + 'px', ...st });
  const w = str.split(' ').map(x => { const e = el(r, '', { position: 'relative', whiteSpace: 'nowrap' }, x); return e; });
  return (t, times, out, dy = .5) => { if (!show(L, t > times[0] - .05 && t < out + .6)) return; w.forEach((e, i) => { const t0 = times[Math.min(i, times.length - 1)] + (i >= times.length ? (i - times.length + 1) * .07 : 0), p = P(t, t0, .8), q = P(t, out + i * .025, .35, E.in); put(e, { y: size * dy * (1 - p) - size * .4 * q, o: cl((t - t0) / .3) * (1 - q), b: size * .12 * (1 - p) + size * .1 * q }); }); }; }
const w1 = Words('This is MAN.', 150, 540, '#15181f'), w2 = Words('The MAN Bar.', 104, 350, '#15181f'), w2b = Words('Everything you need. Nothing you don’t.', 34, 442, '#6c717c', 40, { fontWeight: 500 }), w3 = Words('One key.', 170, 540, '#15181f'), w4 = Words('Made for music.', 0.001, 0, '#fff');
const wWid = Words('Always at a glance.', 60, 150, '#fff'), wDark = Words('Light. Or dark.', 60, 78, '#fff');

const world = layer(10), cam = el(world, '', { left: 0, top: 0, width: 1920, height: 1080, transformOrigin: '0 0' });
const filesP = el(cam, '', { left: 960, top: 492 }), files = Files(filesP), barP = el(cam, '', { left: 0, top: 0, width: 1920, height: 50, transformOrigin: '960px 25px' }), bar = Bar(barP);
const seed = layer(12), dot = box(seed, '', 960, 540, 50, 50, { borderRadius: 25, background: '#101728' });
const keyL = layer(14), key = box(keyL, '', 960, 540, 250, 250, { borderRadius: 56, background: 'linear-gradient(#ffffff,#f1f2f5)', boxShadow: '0 40px 90px rgba(20,30,60,.22),0 6px 16px rgba(20,30,60,.12),inset 0 -5px 0 rgba(30,40,70,.07),inset 0 1px 0 #fff' }); img(key, 'app/man-logo.svg', 125, 122, 120);
const Z = 2; // things inside 3D layers are laid out at twice their size, so they stay sharp
const persp = z => { const L = layer(z, { perspective: '2200px' }), p = el(L, '', { left: 960, top: 540, width: 0, height: 0 }), i = el(p, '', { left: 0, top: 0, zoom: Z }); return { L, p, i }; };
const lp = persp(20), launch = Launcher(lp.i), vp = persp(22), verse = Verse(vp.i), wd = persp(24), wg = [0, 1, 2].map(() => { const p = el(wd.p, '', { left: 0, top: 0 }); p.i = el(p, '', { left: 0, top: 0, zoom: Z }); return p; }), clock = Clock(wg[0].i), cal = Cal(wg[1].i), wea = Weather(wg[2].i), cp = persp(25), calc = Calc(cp.i), sp = persp(26), setL = Settings(sp.i, false), dk = persp(27), setD = Settings(dk.i, true);
const dim = layer(3, { background: '#070b16' });
const bar2L = layer(30), bar2 = Bar(bar2L);
// the end: everything at once
const fin = layer(32, { perspective: '1500px' }), finC = el(fin, '', { left: 960, top: 540, width: 0, height: 0, transformStyle: 'preserve-3d' });
const FIN = [[Files, 0, 62, 0, .72, 0], [Verse, -628, -222, -260, .4375, 3], [x => Settings(x, true), 628, -222, -220, .571, 6], [Launcher, 628, 185, -120, .548, 9], [Calc, -492, 178, -60, .58, 11], [Clock, -768, 142, -180, .52, 13], [Cal, -120, -318, -320, .5, 15], [Weather, 120, -318, -320, .5, 17]].map(([F, X, Y, z, S, k]) => { const p = el(finC, '', { left: 0, top: 0, width: 0, height: 0 }), q = (2140 - z) / 1500; return { p, o: F(el(p, '', { left: 0, top: 0, zoom: Z })), x: X * q, y: Y * q, z, s: S * q / Z, k, F }; });
const ptrL = layer(50), ptr = el(ptrL, 'ic', { left: 0, top: 0, width: 58, height: 58, backgroundImage: 'url(a/cursor.svg)', transformOrigin: '12% 12%' });
const flash = layer(55, { background: '#fff' });
// the last picture
const endL = layer(70); endL.innerHTML = '<svg id="lg" width="230" height="230" viewBox="-260 200 4616 3700" style="left:845px;top:300px;overflow:visible"><path d="M653 642 H3443 L4096 3268 L3348 3453 L2838 1414 H1257 L748 3453 L0 3268 Z" fill="none" stroke="#26ea75" stroke-width="34" stroke-linejoin="round"/><path d="M653 642 H3443 L4096 3268 L3348 3453 L2838 1414 H1257 L748 3453 L0 3268 Z" fill="#26ea75"/></svg>';
const lg = endL.firstChild, [lgS, lgF] = lg.querySelectorAll('path'), LEN = lgS.getTotalLength ? lgS.getTotalLength() : 20000; lgS.style.position = lgF.style.position = 'static'; lgS.style.strokeDasharray = LEN;
const eN = text(endL, 'MAN', 0, 590, 92, { cx: 960 + 8, fontWeight: 800, letterSpacing: '16px' }, 'w'), eT = text(endL, 'Your computer, simple again.', 0, 678, 34, { cx: 960, fontWeight: 500, opacity: .85 }, 'w'), eU = text(endL, 'mancorporation.com', 0, 838, 30, { cx: 960, fontWeight: 600 }, 'w'), eW = text(endL, 'MAN 10 is a TEST version: try it, and keep a copy of your important files.', 0, 980, 24, { cx: 960, color: '#a9b1c2' }, 'w');

const DROP = T(16), END = 67.2;
function click(t, at) { return 1 - .16 * Math.sin(Math.PI * cl((t - at + .09) / .2)); }

function render(t) {
  // backgrounds
  show(white, t < T(16, 4)); show(gal, t >= DROP - .001 && t < T(32) + .1); show(black, t >= T(32));
  { const p = P(t, DROP, .75, E.out); gal.style.clipPath = p < 1 ? `circle(${(p * 1180).toFixed(1)}px at 960px 540px)` : 'none'; const s = mix(1.5, 1.06, P(t, DROP, 1.6)) + .012 * Math.max(0, t - DROP) / 4; gal.style.transform = `translate(960px,540px) scale(${s}) translate(-960px,-540px)`; }
  const dm = keys(t, [[0, 0], [T(24) - .1, .62, .5, E.out3], [T(30) - .1, .25, .6, E.out3]]); show(dim, t > T(23) && t < T(32)); dim.style.opacity = dm;
  // opening words, the dot that becomes the bar
  w1(t, [T(0, 1), T(0, 4), T(0, 8)], T(1, 7)); 
  const BX = T(2);
  if (show(seed, t > T(1, 11) && t < BX + .02)) { const p = P(t, T(1, 12), .4, E.spr); put(dot, { s: p * mix(1, .86, P(t, T(1, 15), .1, E.io3)), o: 1 }); }
  // camera on the bar: [x of the bar in the middle, zoom, y on screen]
  const bc = keys(t, [[0, [960, 1, 540]], [BX, [262, 3.45, 540], 1.1, E.out], [T(4, 5), [1658, 3.45, 540], .85, E.io], [T(5, 10), [960, .93, 610], 1.1, E.io], [T(7, 8), [960, 1, 1047], .8, E.io], [T(14, 9), [960, 1, 1180], .4, E.in]]);
  const drift = t > BX + 1 && t < T(4, 5) + .4 ? 1 + .01 * (t - BX - 1) : 1 + (t < T(5, 10) + .5 && t >= T(4, 5) + .4 ? 0 : 0);
  if (show(world, t >= BX && t < T(15, 2))) {
    const z = bc[1]; barP.style.transformOrigin = '0 0'; barP.style.transform = `translate(${960 - bc[0] * z}px,${bc[2] - 25 * z}px) scale(${z})`;
    const w = P(t, BX, .9, E.out), full = mix(50, 1900, w), cx = mix(960, 960, w); bar.e.style.left = cx - full / 2 + 'px'; bar.e.style.width = full + 'px'; bar.e.style.borderRadius = mix(25, 20, w) + 'px';
    const off = -(cx - full / 2 - 10); const I = bar.it; // the parts keep their place while the bar grows
    const IN = [[I.logo, T(2, 4)], [I.over, T(2, 8)], [I.page, T(2, 10)], [I.sep1, T(2, 12)], ...I.apps.map((a, i) => [a, [T(2, 14), T(3, 2), T(3, 4), T(3, 8), T(3, 10), T(3, 13)][i]]), [I.sep2, T(3, 15)], [I.trash, T(4)], [I.stat, T(4, 10)], ...I.st.map((a, i) => [a, T(4, 12 + i * 1.5)]), [I.clock, T(5)], [I.date, T(5, 2)], [I.time, T(5, 4)]];
    IN.forEach(([e, t0]) => { const r = e === I.stat || e === I.clock || e === I.date || e === I.time || I.st.includes(e), p = P(t, t0 - .02, 1.05), f = cl((t - t0 + .02) / .2); put(e, { x: off + (r ? 190 : 150) * (1 - p), o: f }); });
    // hovering
    const hv = [0, 1, 2, 3, 4, 5].map(i => cl(1 - Math.abs(ptrX(t) - (192 + 48 * i)) / 26) * (t > T(6, 6) && t < T(8, 2) ? 1 : 0));
    I.apps.forEach((a, i) => { a.hov.style.opacity = hv[i]; a.i.style.transform = `translateY(${-2.5 * hv[i]}px) scale(${(1 + .1 * hv[i]) * (i === 1 ? click(t, T(8)) : 1)})`; });
    // Files
    const fo = T(8), o = P(t, fo, .75, E.out); show(filesP, t >= fo);
    files.pose(t, { a: fo + S16, rows: T(8, 6), fold: T(9, 4), open: T(12), out: T(14) });
    const sh = P(t, T(14, 6), .55, E.in), fs = mix(.06, 1.6, o) * mix(1, .02, sh); filesP.style.transform = `translate(${mix(240 - 960, 0, o)}px,${mix(1047 - 492, 0, o) + 48 * sh}px) scale(${fs})`; filesP.style.opacity = cl((t - fo) / .1) * (1 - cl((sh - .8) * 5));
    const fx = 960 + 1.6 * (201 + 96 - 445), fy = 492 + 1.6 * (7 + 269 - 275);
    const c = keys(t, [[0, [960, 540, 1]], [T(8, 8), [960, 520, 1.05], T(3), E.lin], [T(11, 1), [fx + 40, fy + 20, 2.35], 1.3, E.io], [T(12, 1), [960, 505, 1.1], 1.0, E.io], [T(13, 10), [960, 540, 1], .7, E.io]]);
    cam.style.transform = `translate(${960 - c[0] * c[2]}px,${540 - c[1] * c[2]}px) scale(${c[2]})`;
  }
  w2(t, [T(6), T(6, 2), T(6, 4)], T(7, 10)); w2b(t, [T(6, 8)], T(7, 9));
  // pointer
  { let q = null; if (t > T(6, 6) && t < T(8, 10)) { const z = bc[1]; q = [960 + (ptrX(t) - bc[0]) * z, bc[2] + 6 + ptrY(t), cl((t - T(6, 6)) / .2) * (1 - P(t, T(8, 4), .3, E.out3)), click(t, T(8))]; }
    else if (t > T(11, 6) && t < T(12, 8)) { const p = P(t, T(11, 6), .95, E.out); q = [mix(1500, 960 - 30, p), mix(1000, 540, p), cl((t - T(11, 6)) / .2) * (1 - P(t, T(12, 3), .25, E.out3)), click(t, T(12))]; }
    else if (t > T(28, 8) && t < T(29, 12)) { const p = P(t, T(28, 8), .8, E.out); q = [mix(1700, DKX, p), mix(1020, DKY, p), cl((t - T(28, 8)) / .2) * (1 - P(t, T(29, 4), .3, E.out3)), click(t, T(29))]; }
    if (show(ptrL, !!q)) { ptr.style.transform = `translate(${q[0] - 7}px,${q[1] - 7}px) scale(${q[3]})`; ptr.style.opacity = q[2]; } }
  // one key
  w3(t, [T(15), T(15, 2)], T(15, 4), .35);
  if (show(keyL, t > T(15, 4) && t < T(16, 5))) { const p = P(t, T(15, 5), .55, E.out), d = P(t, T(15, 12), S16 * 3.4, E.io3), g = P(t, DROP, .4, E.out); key.style.transform = `translateY(${8 * d}px) scale(${mix(.55, 1, p) * (1 + .02 * (t - T(15, 5))) * mix(1, .9, d) * mix(1, 5.5, g)})`; key.style.opacity = cl((t - T(15, 5)) / .2) * (1 - cl(g * 1.5)); }
  show(flash, t >= DROP && t < DROP + .4); flash.style.opacity = .75 * (1 - P(t, DROP, .35, E.out3));
  // launcher
  if (show(lp.L, t >= DROP && t < T(20))) { launch.pose(t, { a: DROP - S16, burst: T(16, 1), down: T(17), up: T(17, 8), type: T(18, 1), go: T(19) }); const p = P(t, DROP, 1.0, E.out), q = P(t, T(19, 1), .55, E.io); const s = mix(.35, 1.2, p) * (1 + .008 * (t - DROP)) * mix(1, 1.9, q); lp.p.style.transform = `translateY(${-50 + 30 * (1 - p)}px) rotateX(${mix(28, 0, P(t, DROP, 1.6))}deg) rotateY(${mix(-10, 0, P(t, DROP, 2.2))}deg) translate(${330 * q * 1.2}px,${150 * q}px) scale(${s / Z})`; lp.p.style.opacity = cl(p * 2) * (1 - cl((q - .55) * 3)); }
  // Verse
  const V0 = T(19, 5); if (show(vp.L, t >= T(19, 3) && t < T(24, 3))) { verse.pose(t, { a: V0, hero: T(19, 10), cards: T(20, 8) - .03, moods: T(21, 8) - .03, player: T(22, 8) - .03, play: T(23) }); const p = P(t, T(19, 3), 1.1, E.out), q = P(t, T(24) - .32, .32, E.in), r = P(t, T(19, 3), 4.2, E.out3), c = P(t, T(21, 4), 1.3, E.io); vp.p.style.transform = `translate(${-1500 * q}px,${-44 - 150 * c + 150 * P(t, T(23, 2), .8, E.io)}px) rotateX(${mix(22, 0, r)}deg) rotateY(${mix(-26, 0, r) + 18 * q}deg) scale(${(mix(.4, 1.1, p) + .22 * c - .4 * P(t, T(23, 2), .8, E.io)) / Z})`; vp.p.style.opacity = cl(p * 2.5); }
  // the bar at the bottom, with the song
  if (show(bar2L, t >= T(16, 2) && t < T(32))) { const p = P(t, T(16, 2), .9), I = bar2.it, m = keys(t, [[0, [960, 1, 1047]], [T(23, 4), [1610, 2.7, 960], .85, E.io], [T(24) - .34, [1610, 2.7, 1300], .34, E.in], [T(24), [960, 1, 1200], .02, E.lin], [T(30), [960, 1, 1047], .8, E.out], [T(31, 8), [960, 1, 1200], .5, E.in]]);
    bar2L.style.transform = `translate(${960 - m[0] * m[1]}px,${m[2] - 25 * m[1] + 120 * (1 - p)}px) scale(${m[1]})`; const sg = P(t, T(23, 3), .7, E.spr); put(I.song, { x: 60 * (1 - sg), o: cl((t - T(23, 3)) / .12) }); I.eq.forEach((g, i) => g.style.transform = `scaleY(${.35 + .6 * Math.abs(Math.sin((t - V0) * Math.PI / (S16 * 4) + i * 1.1))})`); }
  // widgets
  if (show(wd.L, t >= T(24) - .05 && t < T(26, 4))) { const W = [[clock, T(24), -500], [cal, T(24, 4), 0], [wea, T(24, 8), 500]]; W.forEach(([o, a, x], i) => { o.pose(t, a + S16); const p = P(t, a - .03, .95, E.out), q = P(t, T(25, 12) + i * .05, .36, E.in); wg[i].style.transform = `translate(${x}px,${44 + 620 * (1 - p) - 900 * q}px) rotateX(${mix(40, 0, p)}deg) scale(${(mix(.8, 1.08, p) + .012 * (t - a)) / Z})`; wg[i].style.opacity = cl((t - a + .03) / .2); }); }
  wWid(t, [T(24, 8), T(24, 9), T(24, 10), T(24, 12)], T(25, 11));
  // calculator
  if (show(cp.L, t >= T(26) - .05 && t < T(28, 4))) { calc.pose(t, { a: T(26), press: [[T(27), '1'], [T(27, 2), '0'], [T(27, 4), '+'], [T(27, 6), '4'], [T(27, 8), '=']] }); const p = P(t, T(26) - .03, 1, E.out), q = P(t, T(28) - .34, .34, E.in), r = P(t, T(26), 3.0, E.out3), z = keys(t, [[0, 0], [T(26, 13), 1, .9]]); cp.p.style.transform = `translate(${1500 * q}px,${700 * (1 - p) - 300 * z}px) rotateX(${mix(24, 0, r)}deg) rotateY(${mix(30, -4, r) - 20 * q}deg) scale(${(1.52 + .62 * z) / Z})`; cp.p.style.opacity = cl((t - T(26) + .03) / .15); }
  // settings, light to dark
  if (show(sp.L, t >= T(28) - .05 && t < T(30, 3))) { const p = P(t, T(28) - .03, .95, E.out), q = P(t, T(30) - .3, .4, E.in), sc = mix(.7, 1.34, p) + .01 * (t - T(28)), tf = `translate(0px,${46 + 700 * (1 - p)}px) rotateX(${mix(26, 0, p)}deg) scale(${sc * mix(1, .3, q) / Z})`; sp.p.style.transform = dk.p.style.transform = tf; sp.p.style.opacity = dk.p.style.opacity = cl((t - T(28) + .03) / .07) * (1 - cl((q - .6) * 2.5)); setL.pose(t, { a: T(28) }); const d = P(t, T(29), 1.0, E.out3); if (show(dk.L, d > 0)) { setD.pose(t); dk.L.style.clipPath = `circle(${d * 1500}px at ${DKX}px ${DKY}px)`; } } else show(dk.L, false);
  wDark(t, [T(29) - .02, T(29, 4), T(29, 5)], T(29, 13));
  // everything
  if (show(fin, t >= T(30) - .1 && t < T(32) + .05)) { const z = P(t, T(30), 2.6, E.out), q = P(t, T(31, 9), T(32) - T(31, 9), E.in); finC.style.transform = `translateZ(${mix(500, -640, z)}px) rotateY(${mix(-16, 0, P(t, T(30), 2.6, E.out3))}deg) rotateX(${mix(8, 0, z)}deg)`;
    FIN.forEach((f, i) => { const t0 = T(30) + S16 * f.k * .8 - .05, p = P(t, t0, 1.05, E.out); f.p.style.transform = `translate3d(${f.x * (1 + (1 - p) * 1.3 + 2.4 * q)}px,${f.y * (1 + (1 - p) * 1.3 + 2.4 * q) + (i ? 0 : 500 * (1 - p) - f.y * 3.4 * q)}px,${f.z + 700 * (1 - p) + (i ? 0 : 1500 * q)}px) rotateY(${-f.x * .02 * (1 - p)}deg) scale(${f.s})`; f.p.style.opacity = cl((t - t0) / (i ? .22 : .08)) * (1 - cl((q - .8) * 5)); if (!f.set) { f.o.pose(1e3, [Clock, Cal, Weather].includes(f.F) ? 990 : f.F === Calc ? { done: 1 } : {}); f.set = 1; } }); }
  // the end
  black.style.opacity = P(t, T(32), .12, E.lin);
  if (show(endL, t >= T(32))) { const d = P(t, T(32, 4), 2.3, E.io3), f = P(t, T(33, 8), .9, E.out3), out = P(t, END - 1.5, 1.2, E.io3); lgS.style.strokeDashoffset = LEN * (1 - d); lgS.style.opacity = 1 - f; lgF.style.opacity = f; const z = 1 + .02 * (t - T(32)) / 3; lg.style.transform = `translateY(${mix(115, 0, P(t, T(34) - .2, 1.2, E.io))}px) scale(${z * mix(1.25, 1, P(t, T(34) - .2, 1.2, E.io))})`; lg.style.filter = f ? `drop-shadow(0 0 ${28 * f}px rgba(38,234,117,.35))` : 'none';
    slide(eN, t, T(34, 2), { dy: 46, d: 1.2, b: 8 }); slide(eT, t, T(34, 10), { dy: 30, d: 1.2, b: 5 }); eT.style.opacity *= .85; slide(eU, t, T(35, 6), { dy: 24, d: 1.2 }); slide(eW, t, T(35, 8), { dy: 0, d: 1.2 }); endL.style.opacity = 1 - out; }
}
function ptrX(t) { const p = P(t, T(6, 6), 1.0, E.out), q = P(t, T(7, 1), T(7, 9) - T(7, 1), E.io3); return mix(mix(900, 196, p), 432, q) - (432 - 240) * P(t, T(7, 9), T(7, 15) - T(7, 9), E.io3); }
function ptrY(t) { return 330 * (1 - P(t, T(6, 6), 1.0, E.out)); }
const DKX = 960 + 1.35 * (252 + 82 + 178 + 199 - 490), DKY = 540 + 46 + 1.35 * (7 + 112 + 86 - 320);
async function ready() { await document.fonts.load('700 20px A'); await document.fonts.ready; const u = new Set(); document.querySelectorAll('*').forEach(e => { for (const p of ['backgroundImage', 'maskImage']) for (const m of (e.style[p] || '').matchAll(/url\("?([^")]+)/g)) u.add(m[1]); }); u.add('a/bg/wallpaper.jpg');
  const bad = []; await Promise.all([...u].map(s => { const i = new Image(); i.src = s; return i.decode().catch(() => bad.push(s)); })); if (bad.length) document.title = 'MISSING ' + bad; window.bad = bad; render(0); await new Promise(r => setTimeout(r, 300)); }
