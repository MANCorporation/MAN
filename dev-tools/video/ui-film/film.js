const BLUR = ['alps-blur.png', 'gal-blur.png'];
// ---------- the scenes ----------
const white = layer(1), alps = layer(2), gal = layer(2), black = layer(60, { background: '#000' }); white.id = 'white'; alps.id = 'alps'; gal.id = 'gal';
const w1 = Words('This is MAN.', 150, 540, '#15181f'), w2 = Words('The MAN Bar.', 104, 150, '#15181f'), w2b = Words('Everything you need. Nothing you don’t.', 34, 240, '#2b3340', 40, { fontWeight: 500 }), w3 = Words('One key.', 170, 540, '#15181f'), w4 = Words('Made for music.', 0.001, 0, '#fff');
const wWid = Words('Always at a glance.', 60, 150, '#fff'), wDark = Words('Light. Or dark.', 60, 78, '#fff');

const world = layer(10), cam = el(world, '', { left: 0, top: 0, width: 1920, height: 1080, transformOrigin: '0 0' });
const filesP = el(cam, '', { left: 960, top: 492 }), files = Files(filesP), barP = el(cam, '', { left: 0, top: 0, width: 1920, height: 50, transformOrigin: '960px 25px' }), bar = Bar(barP);
const seed = layer(12), dot = box(seed, '', 960, 540, 50, 50, { borderRadius: 25, background: '#101728' });
const keyL = layer(14), key = box(keyL, '', 960, 540, 250, 250, { borderRadius: 56, background: 'linear-gradient(#ffffff,#f1f2f5)', boxShadow: '0 40px 90px rgba(20,30,60,.22),0 6px 16px rgba(20,30,60,.12),inset 0 -5px 0 rgba(30,40,70,.07),inset 0 1px 0 #fff' }); img(key, 'app/man-logo.svg', 125, 122, 120);
const Z = 2; // things inside 3D layers are laid out at twice their size, so they stay sharp
const persp = z => { const L = layer(z, { perspective: '2200px' }), p = el(L, '', { left: 960, top: 540, width: 0, height: 0 }), i = el(p, '', { left: 0, top: 0, zoom: Z }); return { L, p, i }; };
const lp = persp(20), launch = Launcher(lp.i), vp = persp(22), verse = Verse(vp.i), wd = persp(24), wg = [0, 1, 2].map(() => { const p = el(wd.p, '', { left: 0, top: 0 }); p.i = el(p, '', { left: 0, top: 0, zoom: Z }); return p; }), clock = Clock(wg[0].i), cal = Cal(wg[1].i), wea = Weather(wg[2].i), cp = persp(25), calc = Calc(cp.i), sp = persp(26), setL = Settings(sp.i, false), dk = persp(27), setD = Settings(dk.i, true); dk.L.classList.add('nog');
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

const BX = T(2); let alpZ = 1.1, galZ = 1.1;
function render(t) {
  // backgrounds
  show(white, t < T(16, 4)); show(gal, t >= DROP - .001 && t < T(32) + .1); show(black, t >= T(32));
  { const p = P(t, DROP, .75, E.out); gal.style.clipPath = p < 1 ? `circle(${(p * 1180).toFixed(1)}px at 960px 540px)` : 'none'; const s = mix(1.5, 1.06, P(t, DROP, 1.6)) + .012 * Math.max(0, t - DROP) / 4; galZ = s; gal.style.transform = `translate(960px,540px) scale(${s}) translate(-960px,-540px)`; }
  const dm = keys(t, [[0, 0], [T(24) - .1, .62, .5, E.out3], [T(30) - .1, .25, .6, E.out3]]); show(dim, t > T(23) && t < T(32)); dim.style.opacity = dm;
  if (show(alps, t >= BX && t < T(15, 2))) { const p = P(t, BX, 1.25, E.out), q = P(t, T(14, 8), .5, E.io), c = 540 * (1 - p * (1 - q)); alps.style.clipPath = `inset(${c.toFixed(1)}px 0 ${c.toFixed(1)}px 0)`; const z = alpZ = mix(1.3, 1.08, p) + .004 * (t - BX); alps.style.transform = `translate(960px,540px) scale(${z}) translate(-960px,-540px)`; }
  behind = t < T(15, 8) ? { src: 'alps-blur.png', z: alpZ, dim: 0 } : { src: 'gal-blur.png', z: galZ, dim: dm };
  // opening words, the dot that becomes the bar
  w1(t, [T(0, 1), T(0, 4), T(0, 8)], T(1, 7)); 
  if (show(seed, t > T(1, 11) && t < BX + .02)) { const p = P(t, T(1, 12), .4, E.spr); put(dot, { s: p * mix(1, .86, P(t, T(1, 15), .1, E.io3)), o: 1 }); }
  // camera on the bar: [x of the bar in the middle, zoom, y on screen]
  const bc = keys(t, [[0, [960, 1, 540]], [BX, [262, 3.45, 540], 1.1, E.out], [T(4, 5), [1658, 3.45, 540], .85, E.io], [T(5, 10), [960, .93, 610], 1.1, E.io], [T(7, 8), [960, 1, 1047], .8, E.io], [T(14, 9), [960, 1, 1180], .4, E.in]]);
  const drift = t > BX + 1 && t < T(4, 5) + .4 ? 1 + .01 * (t - BX - 1) : 1 + (t < T(5, 10) + .5 && t >= T(4, 5) + .4 ? 0 : 0);
  if (show(world, t >= BX && t < T(15, 2))) {
    const z = bc[1]; barP.style.transformOrigin = '0 0'; barP.style.transform = `translate(${960 - bc[0] * z}px,${bc[2] - 25 * z}px) scale(${z})`;
    const w = P(t, BX, .9, E.out), full = mix(50, 1900, w), cx = mix(960, 960, w); bar.e.style.left = cx - full / 2 + 'px'; bar.e.style.width = full + 'px'; bar.e.style.borderRadius = mix(25, 20, w) + 'px'; bar.tint.style.background = `rgba(16,23,40,${mix(1, .46, P(t, BX, .7, E.io3))})`;
    const off = -(cx - full / 2 - 10); const I = bar.it; // the parts keep their place while the bar grows
    const IN = [[I.logo, T(2, 4)], [I.over, T(2, 8)], [I.page, T(2, 10)], [I.sep1, T(2, 12)], ...I.apps.map((a, i) => [a, [T(2, 14), T(3, 2), T(3, 4), T(3, 8), T(3, 10), T(3, 13)][i]]), [I.sep2, T(3, 15)], [I.trash, T(4)], [I.stat, T(4, 10)], ...I.st.map((a, i) => [a, T(4, 12 + i * 1.5)]), [I.clock, T(5)], [I.date, T(5, 2)], [I.time, T(5, 4)]];
    IN.forEach(([e, t0]) => { const r = e === I.stat || e === I.clock || e === I.date || e === I.time || I.st.includes(e), p = P(t, t0 - .02, 1.05), f = cl((t - t0 + .02) / .2); put(e, { x: off + (r ? 190 : 150) * (1 - p), o: f }); });
    // hovering
    const hv = [0, 1, 2, 3, 4, 5].map(i => cl(1 - Math.abs(ptrX(t) - (192 + 48 * i)) / 26) * (t > T(6, 6) && t < T(8, 2) ? 1 : 0));
    I.apps.forEach((a, i) => { a.hov.style.opacity = hv[i]; a.i.style.transform = `translateY(${-2.5 * hv[i]}px) scale(${(1 + .1 * hv[i]) * (i === 1 ? click(t, T(8)) : 1)})`; });
    // Files
    const fo = T(8), o = P(t, fo, .75, E.out); show(filesP, t >= fo);
    files.pose(t, { a: fo + S16, rows: T(8, 6), fold: T(9, 4), open: T(12), out: T(14) });
    const sh = P(t, T(14, 6), .55, E.in), fs = mix(.06, 1.6, o) * mix(1, .02, sh); filesP.style.transform = `translate(${mix(240 - 960, 0, o)}px,${mix(1047 - 492, 0, o) + 48 * sh}px) scale(${fs})`; files.e.style.opacity = cl((t - fo) / .1) * (1 - cl((sh - .8) * 5));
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
  if (show(lp.L, t >= DROP && t < T(20))) { launch.pose(t, { a: DROP - S16, burst: T(16, 1), down: T(17), up: T(17, 8), type: T(18, 1), go: T(19) }); const p = P(t, DROP, 1.0, E.out), q = P(t, T(19, 1), .55, E.io); const s = mix(.35, 1.2, p) * (1 + .008 * (t - DROP)) * mix(1, 1.9, q); lp.p.style.transform = `translateY(${-50 + 30 * (1 - p)}px) rotateX(${mix(28, 0, P(t, DROP, 1.6))}deg) rotateY(${mix(-10, 0, P(t, DROP, 2.2))}deg) translate(${330 * q * 1.2}px,${150 * q}px) scale(${s / Z})`; launch.e.style.opacity = cl(p * 2) * (1 - cl((q - .55) * 3)); }
  // Verse
  const V0 = T(19, 5); if (show(vp.L, t >= T(19, 3) && t < T(24, 3))) { verse.pose(t, { a: V0, hero: T(19, 10), cards: T(20, 8) - .03, moods: T(21, 8) - .03, player: T(22, 8) - .03, play: T(23) }); const p = P(t, T(19, 3), 1.1, E.out), q = P(t, T(24) - .32, .32, E.in), r = P(t, T(19, 3), 4.2, E.out3), c = P(t, T(21, 4), 1.3, E.io); vp.p.style.transform = `translate(${-1500 * q}px,${-44 - 150 * c + 150 * P(t, T(23, 2), .8, E.io)}px) rotateX(${mix(22, 0, r)}deg) rotateY(${mix(-26, 0, r) + 18 * q}deg) scale(${(mix(.4, 1.1, p) + .22 * c - .4 * P(t, T(23, 2), .8, E.io)) / Z})`; verse.e.style.opacity = cl(p * 2.5); }
  // the bar at the bottom, with the song
  if (show(bar2L, t >= T(16, 2) && t < T(32))) { const p = P(t, T(16, 2), .9), I = bar2.it, m = keys(t, [[0, [960, 1, 1047]], [T(23, 4), [1610, 2.7, 960], .85, E.io], [T(24) - .34, [1610, 2.7, 1300], .34, E.in], [T(24), [960, 1, 1200], .02, E.lin], [T(30), [960, 1, 1047], .8, E.out], [T(31, 8), [960, 1, 1200], .5, E.in]]);
    bar2L.style.transform = `translate(${960 - m[0] * m[1]}px,${m[2] - 25 * m[1] + 120 * (1 - p)}px) scale(${m[1]})`; const sg = P(t, T(23, 3), .7, E.spr); put(I.song, { x: 60 * (1 - sg), o: cl((t - T(23, 3)) / .12) }); I.eq.forEach((g, i) => g.style.transform = `scaleY(${.35 + .6 * Math.abs(Math.sin((t - V0) * Math.PI / (S16 * 4) + i * 1.1))})`); }
  // widgets
  if (show(wd.L, t >= T(24) - .05 && t < T(26, 4))) { const W = [[clock, T(24), -500], [cal, T(24, 4), 0], [wea, T(24, 8), 500]]; W.forEach(([o, a, x], i) => { o.pose(t, a + S16); const p = P(t, a - .03, .95, E.out), q = P(t, T(25, 12) + i * .05, .36, E.in); wg[i].style.transform = `translate(${x}px,${44 + 620 * (1 - p) - 900 * q}px) rotateX(${mix(40, 0, p)}deg) scale(${(mix(.8, 1.08, p) + .012 * (t - a)) / Z})`; o.e.style.opacity = cl((t - a + .03) / .2); }); }
  wWid(t, [T(24, 8), T(24, 9), T(24, 10), T(24, 12)], T(25, 11));
  // calculator
  if (show(cp.L, t >= T(26) - .05 && t < T(28, 4))) { calc.pose(t, { a: T(26), press: [[T(27), '1'], [T(27, 2), '0'], [T(27, 4), '+'], [T(27, 6), '4'], [T(27, 8), '=']] }); const p = P(t, T(26) - .03, 1, E.out), q = P(t, T(28) - .34, .34, E.in), r = P(t, T(26), 3.0, E.out3), z = keys(t, [[0, 0], [T(26, 13), 1, .9]]); cp.p.style.transform = `translate(${1500 * q}px,${700 * (1 - p) - 300 * z}px) rotateX(${mix(24, 0, r)}deg) rotateY(${mix(30, -4, r) - 20 * q}deg) scale(${(1.52 + .62 * z) / Z})`; calc.e.style.opacity = cl((t - T(26) + .03) / .15); }
  // settings, light to dark
  if (show(sp.L, t >= T(28) - .05 && t < T(30, 3))) { const p = P(t, T(28) - .03, .95, E.out), q = P(t, T(30) - .3, .4, E.in), sc = mix(.7, 1.34, p) + .01 * (t - T(28)), tf = `translate(0px,${46 + 700 * (1 - p)}px) rotateX(${mix(26, 0, p)}deg) scale(${sc * mix(1, .3, q) / Z})`; sp.p.style.transform = dk.p.style.transform = tf; setL.e.style.opacity = setD.e.style.opacity = cl((t - T(28) + .03) / .07) * (1 - cl((q - .6) * 2.5)); setL.pose(t, { a: T(28) }); const d = P(t, T(29), 1.0, E.out3); if (show(dk.L, d > 0)) { setD.pose(t); dk.L.style.clipPath = `circle(${d * 1500}px at ${DKX}px ${DKY}px)`; } } else show(dk.L, false);
  wDark(t, [T(29) - .02, T(29, 4), T(29, 5)], T(29, 13));
  // everything
  if (show(fin, t >= T(30) - .1 && t < T(32) + .05)) { const z = P(t, T(30), 2.6, E.out), q = P(t, T(31, 9), T(32) - T(31, 9), E.in); finC.style.transform = `translateZ(${mix(500, -640, z)}px) rotateY(${mix(-16, 0, P(t, T(30), 2.6, E.out3))}deg) rotateX(${mix(8, 0, z)}deg)`;
    FIN.forEach((f, i) => { const t0 = T(30) + S16 * f.k * .8 - .05, p = P(t, t0, 1.05, E.out); f.p.style.transform = `translate3d(${f.x * (1 + (1 - p) * 1.3 + 2.4 * q)}px,${f.y * (1 + (1 - p) * 1.3 + 2.4 * q) + (i ? 0 : 500 * (1 - p) - f.y * 3.4 * q)}px,${f.z + 700 * (1 - p) + (i ? 0 : 1500 * q)}px) rotateY(${-f.x * .02 * (1 - p)}deg) scale(${f.s})`; f.o.e.style.opacity = cl((t - t0) / (i ? .22 : .08)) * (1 - cl((q - .8) * 5)); if (!f.set) { f.o.pose(1e3, [Clock, Cal, Weather].includes(f.F) ? 990 : f.F === Calc ? { done: 1 } : {}); f.set = 1; } }); }
  // the end
  black.style.opacity = P(t, T(32), .12, E.lin);
  if (show(endL, t >= T(32))) { const d = P(t, T(32, 4), 2.3, E.io3), f = P(t, T(33, 8), .9, E.out3), out = P(t, END - 1.5, 1.2, E.io3); lgS.style.strokeDashoffset = LEN * (1 - d); lgS.style.opacity = 1 - f; lgF.style.opacity = f; const z = 1 + .02 * (t - T(32)) / 3; lg.style.transform = `translateY(${mix(115, 0, P(t, T(34) - .2, 1.2, E.io))}px) scale(${z * mix(1.25, 1, P(t, T(34) - .2, 1.2, E.io))})`; lg.style.filter = f ? `drop-shadow(0 0 ${28 * f}px rgba(38,234,117,.35))` : 'none';
    slide(eN, t, T(34, 2), { dy: 46, d: 1.2, b: 8 }); slide(eT, t, T(34, 10), { dy: 30, d: 1.2, b: 5 }); eT.style.opacity *= .85; slide(eU, t, T(35, 6), { dy: 24, d: 1.2 }); slide(eW, t, T(35, 8), { dy: 0, d: 1.2 }); endL.style.opacity = 1 - out; }
  seeThrough();
}
function ptrX(t) { const p = P(t, T(6, 6), 1.0, E.out), q = P(t, T(7, 1), T(7, 9) - T(7, 1), E.io3); return mix(mix(900, 196, p), 432, q) - (432 - 240) * P(t, T(7, 9), T(7, 15) - T(7, 9), E.io3); }
function ptrY(t) { return 330 * (1 - P(t, T(6, 6), 1.0, E.out)); }
const DKX = 960 + 1.35 * (252 + 82 + 178 + 199 - 490), DKY = 540 + 46 + 1.35 * (7 + 112 + 86 - 320);
