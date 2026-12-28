// Thumbnails and covers: render(n) draws picture n (thumb.html: 16:9, thumb.html?p: 9:16).
const PO = !!window.PORTRAIT, BLUR = PO ? ['alps-blur-p.png', 'gal-blur-p.png'] : ['alps-blur.png', 'gal-blur.png'], Z = 2, CX = SW / 2, CY = SH / 2;
const pics = [], pic = (bg, blur, f) => { const L = layer(1, { overflow: 'hidden', perspective: '2200px', background: bg }); L.blur = blur; f(L); pics.push(L); };
const GAL = '#000 center/cover no-repeat url(a/bg/wallpaper.jpg)', ALP = PO ? '38% 0/auto 1920px no-repeat url(a/bg/western-alps.jpg)' : 'center 0/1920px auto no-repeat url(a/bg/western-alps.jpg)', G = BLUR[1], A = BLUR[0];
const put3 = (L, F, x, y, s, ry, rx, rz, pose) => { const p = el(L, '', { left: x, top: y, width: 0, height: 0, transform: `rotateX(${rx}deg) rotateY(${ry}deg) rotateZ(${rz}deg) scale(${s / Z})` }), o = F(el(p, '', { left: 0, top: 0, zoom: Z })); o.pose(1e3, pose); return o; };
const big = (L, s, x, y, size, c = '#fff', st = {}) => text(L, s, x, y, size, { color: c, fontWeight: 800, letterSpacing: -size * .03 + 'px', textShadow: c === '#fff' ? '0 6px 40px rgba(0,0,0,.55)' : 'none', ...st }, 'w');
const shade = (L, bg) => el(L, '', { left: 0, top: 0, width: SW, height: SH, background: bg });
const logo = (L, x, y, s) => img(L, 'app/man-logo.svg', x, y, s, { filter: 'drop-shadow(0 0 30px rgba(38,234,117,.45))' });
const keycap = (L, x, y, s, r) => { const k = box(L, '', x, y, s, s, { borderRadius: s * .225, transform: `rotate(${r}deg)`, background: 'linear-gradient(#fff,#eff1f5)', boxShadow: `0 ${s * .16}px ${s * .36}px rgba(20,30,60,.28),0 ${s * .03}px ${s * .06}px rgba(20,30,60,.14),inset 0 ${-s * .025}px 0 rgba(30,40,70,.09)` }); img(k, 'app/man-logo.svg', s / 2, s * .49, s * .5); };
const WH = 'radial-gradient(90% 90% at 50% 42%,#ffffff 0%,#f3f4f8 60%,#dfe3ec 100%)';
if (!PO) {
  pic(GAL, G, L => { shade(L, 'linear-gradient(90deg,rgba(4,7,16,.86) 0%,rgba(4,7,16,.62) 38%,rgba(4,7,16,0) 70%)'); L.dim = 0; put3(L, x => Launcher(x, 904), 1372, 540, 1.09, -20, 6, 1.5); logo(L, 190, 250, 170); big(L, 'This is', 96, 480, 190); big(L, 'MAN.', 88, 690, 270); });
  pic(WH, A, L => { keycap(L, 1370, 540, 640, 7); big(L, 'One key.', 110, 450, 235, '#12151c'); big(L, 'Your whole computer.', 122, 640, 78, '#5d6472', { fontWeight: 600, letterSpacing: '-1px' }); });
  pic(ALP, A, L => { shade(L, 'linear-gradient(90deg,rgba(6,18,30,.62) 0%,rgba(6,18,30,.35) 34%,rgba(6,18,30,0) 60%)'); put3(L, Files, 1345, 550, 1.12, -16, 5, 1.5); big(L, 'Meet', 92, 420, 180); big(L, 'MAN.', 84, 610, 250); });
} else {
  pic(GAL, G, L => { shade(L, 'linear-gradient(180deg,rgba(4,7,16,.8) 0%,rgba(4,7,16,.35) 38%,rgba(4,7,16,0) 60%)'); put3(L, x => Launcher(x, 904), 545, 1220, 1.05, -11, 8, 1.5); logo(L, CX, 330, 170); big(L, 'This is MAN.', 0, 530, 164, '#fff', { cx: CX }); });
  pic(WH, A, L => { big(L, 'One key.', 0, 560, 230, '#12151c', { cx: CX }); keycap(L, CX, 1080, 600, 7); });
}
function render(n) { n = Math.round(n); pics.forEach((L, i) => show(L, i === n)); const L = pics[n]; behind = { src: L.blur, z: 1, dim: 0 }; seeThrough(); }
