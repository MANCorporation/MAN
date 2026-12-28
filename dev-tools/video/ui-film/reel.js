// The vertical film (Reels, Shorts): 1080x1920. It begins at bar 8 of the long film, so the
// drop comes after 13.7 s. render(t): t = seconds of this film; inside, u = time in the song's bars.
// Words stay out of the top 220 px and the bottom 380 px, where the apps put their buttons.
const BLUR = ['alps-blur-p.png', 'gal-blur-p.png'], CX = SW / 2, CY = SH / 2, START = T(8), DROP = T(16), END = T(36, 8), BX = T(9, 8);
let alpZ = 1.1, galZ = 1.1;
const white = layer(1), alps = layer(2), gal = layer(2), black = layer(60, { background: '#000' }); white.id = 'white'; alps.id = 'alps'; gal.id = 'gal';
white.style.background = 'radial-gradient(900px 1300px at 50% 46%,#ffffff 0%,#f4f5f8 60%,#e7eaf0 100%)';
const INK = '#15181f', w1 = Words('This is MAN.', 158, 960, INK), w2 = Words('The MAN Bar.', 122, 430, INK), wF = Words('Your files.', 122, 335, INK), w3 = Words('One key.', 196, 960, INK);
const wL = Words('All your apps.', 116, 330, '#fff'), wV = Words('Your music.', 116, 380, '#fff'), wW = Words('At a glance.', 116, 300, '#fff'), wD = Words('Light. Or dark.', 116, 440, '#fff');
const world = layer(10), filesP = el(world, '', { left: 0, top: 0 }), files = Files(filesP), BW = 970, barP = el(world, '', { left: 0, top: 0, width: BW + 20, height: 50, transformOrigin: '0 0' }), bar = Bar(barP, 800);
const seed = layer(12), dot = box(seed, '', CX, CY, 50, 50, { borderRadius: 25, background: '#101728' });
const keyL = layer(14), key = box(keyL, '', CX, CY, 330, 330, { borderRadius: 74, background: 'linear-gradient(#ffffff,#f1f2f5)', boxShadow: '0 40px 90px rgba(20,30,60,.22),0 6px 16px rgba(20,30,60,.12),inset 0 -6px 0 rgba(30,40,70,.07),inset 0 1px 0 #fff' }); img(key, 'app/man-logo.svg', 165, 161, 158);
const Z = 2, persp = z => { const L = layer(z, { perspective: '2400px' }), p = el(L, '', { left: CX, top: CY, width: 0, height: 0 }), i = el(p, '', { left: 0, top: 0, zoom: Z }); return { L, p, i }; };
const lp = persp(20), launch = Launcher(lp.i, 904), vp = persp(22), verse = Verse(vp.i), wd = persp(24), wg = [0, 1, 2].map(() => { const p = el(wd.p, '', { left: 0, top: 0 }); p.i = el(p, '', { left: 0, top: 0, zoom: Z }); return p; }), clock = Clock(wg[0].i), wea = Weather(wg[1].i), cal = Cal(wg[2].i), cp = persp(25), calc = Calc(cp.i), sp = persp(26), setL = Settings(sp.i, false), dk = persp(27), setD = Settings(dk.i, true); dk.L.classList.add('nog');
const dim = layer(3, { background: '#070b16' }), bar2L = layer(30), bar2 = Bar(bar2L, BW);
const fin = layer(28, { perspective: '1500px' }), finC = el(fin, '', { left: CX, top: CY, width: 0, height: 0, transformStyle: 'preserve-3d' });
const FIN = [[Files, 0, 18, 0, 1.0, 0], [Verse, 0, -572, -200, .72, 3], [x => Launcher(x, 904), -188, 588, -160, .635, 6], [Calc, 318, 588, -60, .94, 9]].map(([F, X, Y, z, S, k]) => { const p = el(finC, '', { left: 0, top: 0, width: 0, height: 0 }), q = (2140 - z) / 1500; return { p, o: F(el(p, '', { left: 0, top: 0, zoom: Z })), x: X * q, y: Y * q, z, s: S * q / Z, k, F }; });
const ptrL = layer(50), ptr = el(ptrL, 'ic', { left: 0, top: 0, width: 84, height: 84, backgroundImage: 'url(a/cursor.svg)', transformOrigin: '12% 12%' }), flash = layer(55, { background: '#fff' });
const endL = layer(70); endL.innerHTML = '<svg width="330" height="330" viewBox="-260 200 4616 3700" style="left:375px;top:520px;overflow:visible"><path d="M653 642 H3443 L4096 3268 L3348 3453 L2838 1414 H1257 L748 3453 L0 3268 Z" fill="none" stroke="#26ea75" stroke-width="34" stroke-linejoin="round"/><path d="M653 642 H3443 L4096 3268 L3348 3453 L2838 1414 H1257 L748 3453 L0 3268 Z" fill="#26ea75"/></svg>';
const lg = endL.firstChild, [lgS, lgF] = lg.querySelectorAll('path'), LEN = lgS.getTotalLength(); lgS.style.strokeDasharray = LEN; lgS.style.position = lgF.style.position = 'static';
const ct = (s, y, size, st) => text(endL, s, 0, y, size, { cx: CX, ...st }, 'w');
const eN = ct('MAN', 940, 150, { cx: CX + 12, fontWeight: 800, letterSpacing: '24px' }), eT = ct('Your computer, simple again.', 1070, 54, { fontWeight: 500 }), eU = ct('mancorporation.com', 1260, 52, { fontWeight: 700 }), eW = [ct('MAN 10 is a TEST version: try it,', 1420, 34, { color: '#a9b1c2' }), ct('and keep a copy of your important files.', 1466, 34, { color: '#a9b1c2' })];
const click = (t, at) => 1 - .16 * Math.sin(Math.PI * cl((t - at + .09) / .2));
const SX = 122, SS = 1.42, DKX = CX + SS * (221 - SX), DKY = 1010 + SS * -115;

function render(time) { const t = time + START;
  show(white, t < T(16, 4)); show(gal, t >= DROP - .001 && t < T(32) + .1); show(black, t >= T(32)); black.style.opacity = P(t, T(32), .12, E.lin);
  { const p = P(t, DROP, .75, E.out); gal.style.clipPath = p < 1 ? `circle(${(p * 1180).toFixed(1)}px at ${CX}px ${CY}px)` : 'none'; const s = galZ = mix(1.5, 1.04, P(t, DROP, 1.6)) + .003 * Math.max(0, t - DROP); gal.style.transform = `translate(${CX}px,${CY}px) scale(${s}) translate(${-CX}px,${-CY}px)`; }
  const dm = keys(t, [[0, 0], [T(24) - .1, .6, .5, E.out3], [T(30) - .1, .2, .6, E.out3]]); show(dim, t > T(23) && t < T(32)); dim.style.opacity = dm;
  if (show(alps, t >= BX && t < T(15, 1))) { const p = P(t, BX, 1.15, E.out), q = P(t, T(14, 9), .42, E.io), c = CY * (1 - p * (1 - q)); alps.style.clipPath = `inset(${c.toFixed(1)}px 0 ${c.toFixed(1)}px 0)`; alpZ = mix(1.3, 1.06, p) + .006 * (t - BX); alps.style.transform = `translate(${CX}px,${CY}px) scale(${alpZ}) translate(${-CX}px,${-CY}px)`; }
  behind = t < T(15, 8) ? { src: 'alps-blur-p.png', z: alpZ, dim: 0 } : { src: 'gal-blur-p.png', z: galZ, dim: dm };
  w1(t, [T(8) - .28, T(8, 4) - .05, T(8, 8) - .05], T(9, 2));
  if (show(seed, t > T(9, 4) && t < BX + .02)) put(dot, { s: P(t, T(9, 4), .4, E.spr) * mix(1, .86, P(t, T(9, 7), .1, E.io3)) });
  // the MAN Bar: [x in the middle, zoom, y]
  if (show(world, t >= BX && t < T(15, 1))) {
    const b = keys(t, [[0, [410, 1, CY]], [BX, [205, 2.6, CY], .9, E.out], [T(10, 9), [405, 2.6, CY], .95, E.io], [T(11, 2), [610, 2.6, CY], .7, E.io], [T(11, 10), [410, 1.3, 1000], .9, E.io], [T(12, 4), [410, 1.3, 1450], .5, E.io], [T(14, 9), [410, 1.3, 2050], .4, E.in]]), z = b[1];
    barP.style.transform = `translate(${CX - b[0] * z}px,${b[2] - 25 * z}px) scale(${z})`;
    const w = P(t, BX, .8, E.out), full = mix(50, 800, w), c0 = mix(410, 410, w); bar.e.style.left = c0 - full / 2 + 'px'; bar.e.style.width = full + 'px'; bar.e.style.borderRadius = mix(25, 20, w) + 'px'; bar.tint.style.background = `rgba(16,23,40,${mix(1, .46, P(t, BX, .6, E.io3))})`;
    const off = 10 - (c0 - full / 2), I = bar.it, IN = [[I.logo, T(9, 10)], [I.over, T(9, 12)], [I.page, T(9, 14)], [I.sep1, T(9, 15)], ...I.apps.map((a, i) => [a, T(10, 2 * i)]), [I.sep2, T(10, 12)], [I.trash, T(10, 13)], [I.stat, T(11)], ...I.st.map((a, i) => [a, T(11, 1 + i)]), [I.clock, T(11, 3)], [I.date, T(11, 4)], [I.time, T(11, 6)]];
    IN.forEach(([e, t0]) => { const p = P(t, t0 - .02, .95), f = cl((t - t0 + .02) / .18); put(e, { x: off + 150 * (1 - p), o: f }); });
    const hv = [0, 1, 2, 3, 4, 5].map(i => i === 1 && t > T(12, 3) && t < T(13) ? cl((t - T(12, 3)) / .15) : 0);
    I.apps.forEach((a, i) => { a.hov.style.opacity = hv[i]; a.i.style.transform = `translateY(${-2.5 * hv[i]}px) scale(${(1 + .1 * hv[i]) * (i === 1 ? click(t, T(12, 8)) : 1)})`; });
    const fo = T(12, 8), o = P(t, fo, .7, E.out); if (show(filesP, t >= fo)) { files.pose(t, { a: fo + S16 * .5, rows: T(12, 11), fold: T(13) - .1, open: T(14), out: T(14, 7) });
      const c = keys(t, [[0, [0, 1.17]], [T(13), [96, 1.5], 1.0, E.io], [T(14, 8), [0, 1.0], .4, E.io]]), sh = P(t, T(14, 8), .42, E.in), s = c[1] * mix(.06, 1, o) * mix(1, .03, sh);
      filesP.style.transform = `translate(${mix(CX - (410 - 240) * 1.3, CX - c[0] * c[1], o)}px,${mix(1450, 880, o) + (CY - 880) * sh}px) scale(${s})`; files.e.style.opacity = cl((t - fo) / .08) * (1 - cl((sh - .8) * 5)); }
  }
  w2(t, [T(11, 8), T(11, 10), T(11, 12)], T(12, 8)); wF(t, [T(12, 14), T(13)], T(14, 6));
  { let q = null; if (t > T(12, 1) && t < T(12, 15)) { const p = P(t, T(12, 1), .7, E.out); q = [mix(900, CX - (410 - 240) * 1.3 + 8, p), mix(1750, 1460, p), cl((t - T(12, 1)) / .15) * (1 - P(t, T(12, 11), .25, E.out3)), click(t, T(12, 8))]; }
    else if (t > T(13, 9) && t < T(14, 6)) { const p = P(t, T(13, 9), .6, E.out), s = 1.5; q = [mix(1000, CX + s * (201 + 96 - 445 - 96) + 20, p), mix(1500, 880 + s * (7 + 269 - 275) + 10, p), cl((t - T(13, 9)) / .15) * (1 - P(t, T(14, 2), .25, E.out3)), click(t, T(14))]; }
    else if (t > T(28, 8) && t < T(29, 12)) { const p = P(t, T(28, 8), .8, E.out); q = [mix(1000, DKX, p), mix(1700, DKY, p), cl((t - T(28, 8)) / .2) * (1 - P(t, T(29, 4), .3, E.out3)), click(t, T(29))]; }
    if (show(ptrL, !!q)) { ptr.style.transform = `translate(${q[0] - 10}px,${q[1] - 10}px) scale(${q[3]})`; ptr.style.opacity = q[2]; } }
  w3(t, [T(15), T(15, 2)], T(15, 4), .35);
  if (show(keyL, t > T(15, 4) && t < T(16, 5))) { const p = P(t, T(15, 5), .55, E.out), d = P(t, T(15, 12), S16 * 3.4, E.io3), g = P(t, DROP, .4, E.out); key.style.transform = `translateY(${10 * d}px) scale(${mix(.55, 1, p) * (1 + .02 * (t - T(15, 5))) * mix(1, .9, d) * mix(1, 5, g)})`; key.style.opacity = cl((t - T(15, 5)) / .2) * (1 - cl(g * 1.5)); }
  show(flash, t >= DROP && t < DROP + .4); flash.style.opacity = .75 * (1 - P(t, DROP, .35, E.out3));
  if (show(lp.L, t >= DROP && t < T(20))) { launch.pose(t, { a: DROP - S16, burst: T(16, 1), type: T(18, 1), go: T(19) }); const p = P(t, DROP, 1.0, E.out), q = P(t, T(19, 1), .55, E.io), s = mix(.35, 1.12, p) * (1 + .006 * (t - DROP)) * mix(1, 1.9, q); lp.p.style.transform = `translateY(${20 + 30 * (1 - p)}px) rotateX(${mix(28, 0, P(t, DROP, 1.6))}deg) rotateY(${mix(-14, 0, P(t, DROP, 2.2))}deg) translate(${400 * q}px,${250 * q}px) scale(${s / Z})`; launch.e.style.opacity = cl(p * 2) * (1 - cl((q - .55) * 3)); }
  wL(t, [T(16, 8), T(16, 9), T(16, 10)], T(18));
  const V0 = T(19, 5); if (show(vp.L, t >= T(19, 3) && t < T(24, 3))) { verse.pose(t, { a: V0, hero: T(19, 10), cards: T(20, 8) - .03, moods: T(21, 8) - .03, player: T(22, 8) - .03, play: T(23) });
    const p = P(t, T(19, 3), 1.1, E.out), q = P(t, T(24) - .32, .32, E.in), r = P(t, T(19, 3), 3, E.out3), c = keys(t, [[0, [0, 0, .815]], [T(20, 4), [-230, 110, 1.75], 1.2, E.io], [T(21), [140, 120, 1.75], 1.7, E.io], [T(22, 4), [0, 0, .815], 1.1, E.io]]);
    vp.p.style.transform = `translate(${-1300 * q}px,${20}px) rotateX(${mix(22, 0, r)}deg) rotateY(${mix(-26, 0, r) + 18 * q}deg) scale(${mix(.4, 1, p) * c[2] / Z}) translate(${-c[0] * Z}px,${-c[1] * Z}px)`; verse.e.style.opacity = cl(p * 2.5); }
  wV(t, [T(22, 12), T(22, 14)], T(23, 12));
  if (show(bar2L, t >= T(16, 2) && t < T(32))) { const p = P(t, T(16, 2), .9), I = bar2.it, m = keys(t, [[0, [495, 1.08, 1860]], [T(23, 2), [735, 2.05, 1500], .85, E.io], [T(24) - .34, [735, 2.05, 2100], .34, E.in], [T(24), [495, 1.08, 2050], .02, E.lin], [T(30), [495, 1.08, 1860], .8, E.out], [T(31, 8), [495, 1.08, 2050], .5, E.in]]);
    bar2L.style.transform = `translate(${CX - m[0] * m[1]}px,${m[2] - 25 * m[1] + 160 * (1 - p)}px) scale(${m[1]})`; const sg = P(t, T(23, 1), .7, E.spr); put(I.song, { x: 60 * (1 - sg), o: cl((t - T(23, 1)) / .12) }); I.eq.forEach((g, i) => g.style.transform = `scaleY(${.35 + .6 * Math.abs(Math.sin((t - V0) * Math.PI / (S16 * 4) + i * 1.1))})`); }
  if (show(wd.L, t >= T(24) - .05 && t < T(26, 4))) { [[clock, T(24), -258, -190], [wea, T(24, 4), 258, -190], [cal, T(24, 8), 0, 440]].forEach(([o, a, x, y], i) => { o.pose(t, a + S16); const p = P(t, a - .03, .95, E.out), q = P(t, T(25, 12) + i * .05, .36, E.in); wg[i].style.transform = `translate(${x}px,${y + 1000 * (1 - p) - 1700 * q}px) rotateX(${mix(40, 0, p)}deg) scale(${(mix(.8, 1.13, p) + .008 * (t - a)) / Z})`; o.e.style.opacity = cl((t - a + .03) / .2); }); }
  wW(t, [T(24, 8), T(24, 9), T(24, 10)], T(25, 11));
  if (show(cp.L, t >= T(26) - .05 && t < T(28, 4))) { calc.pose(t, { a: T(26), press: [[T(27), '1'], [T(27, 2), '0'], [T(27, 4), '+'], [T(27, 6), '4'], [T(27, 8), '=']] }); const p = P(t, T(26) - .03, 1, E.out), q = P(t, T(28) - .34, .34, E.in), r = P(t, T(26), 3.0, E.out3), z = P(t, T(26, 13), .9, E.io); cp.p.style.transform = `translate(${1200 * q}px,${1200 * (1 - p) - 40 - 60 * z}px) rotateX(${mix(24, 0, r)}deg) rotateY(${mix(30, -4, r) - 20 * q}deg) scale(${(2.05 + .35 * z) / Z})`; calc.e.style.opacity = cl((t - T(26) + .03) / .15); }
  if (show(sp.L, t >= T(28) - .05 && t < T(30, 3))) { const p = P(t, T(28) - .03, .95, E.out), q = P(t, T(30) - .3, .4, E.in), f = P(t, T(28, 4), .9, E.io), tf = `translate(0px,${50 + 1100 * (1 - p)}px) rotateX(${mix(26, 0, p)}deg) scale(${mix(.7, mix(1.06, SS, f), p) * mix(1, .3, q) / Z}) translate(${-SX * f * Z}px,0px)`; sp.p.style.transform = dk.p.style.transform = tf; setL.e.style.opacity = setD.e.style.opacity = cl((t - T(28) + .03) / .07) * (1 - cl((q - .6) * 2.5)); setL.pose(t, { a: T(28) }); const d = P(t, T(29), 1.0, E.out3); if (show(dk.L, d > 0)) { setD.pose(t); dk.L.style.clipPath = `circle(${d * 1500}px at ${DKX}px ${DKY}px)`; } } else show(dk.L, false);
  wD(t, [T(29) - .02, T(29, 4), T(29, 5)], T(29, 13));
  if (show(fin, t >= T(30) - .1 && t < T(32) + .05)) { const z = P(t, T(30), 2.6, E.out), q = P(t, T(31, 9), T(32) - T(31, 9), E.in); finC.style.transform = `translateZ(${mix(500, -640, z)}px) rotateY(${mix(-16, 0, P(t, T(30), 2.6, E.out3))}deg) rotateX(${mix(8, 0, z)}deg)`;
    FIN.forEach((f, i) => { const t0 = T(30) + S16 * f.k * .8 - .05, p = P(t, t0, 1.05, E.out), far = 1 + (1 - p) * 1.6 + 2.6 * q, sx = i === 1 ? 700 * (1 - p) : 0; f.p.style.transform = `translate3d(${f.x * far + sx}px,${i ? f.y * far : 1000 * (1 - p)}px,${f.z + 700 * (1 - p) + (i ? 0 : 1500 * q)}px) scale(${f.s})`; f.o.e.style.opacity = cl((t - t0) / (i ? .22 : .08)) * (1 - cl((q - .8) * 5)); if (!f.set) { f.o.pose(1e3, f.F === Calc ? { done: 1 } : {}); f.set = 1; } }); }
  if (show(endL, t >= T(32))) { const d = P(t, T(32, 1), 1.5, E.io3), f = P(t, T(32, 14), .8, E.out3), z = 1 + .02 * (t - T(32)) / 3, m = P(t, T(33, 2), 1.1, E.io); lgS.style.strokeDashoffset = LEN * (1 - d); lgS.style.opacity = 1 - f; lgF.style.opacity = f; lg.style.transform = `translateY(${mix(240, 0, m)}px) scale(${z * mix(1.25, 1, m)})`; lg.style.filter = f ? `drop-shadow(0 0 ${36 * f}px rgba(38,234,117,.35))` : 'none';
    slide(eN, t, T(33, 5), { dy: 60, d: 1.1, b: 8 }); slide(eT, t, T(33, 11), { dy: 36, d: 1.1, b: 5 }); slide(eU, t, T(34, 2), { dy: 30, d: 1.1 }); eW.forEach(e => slide(e, t, T(34, 6), { d: 1 })); endL.style.opacity = 1 - P(t, END - .7, .6, E.io3); }
  seeThrough();
}
