//! Draws MAN's realistic icons by following light through small scenes of distance fields.
//! icons3d SCENE SIZE SAMPLES OUT.rgba   (SCENE: atelier, satchel, file); png.py makes the PNGs.
use std::ops::{Add, Mul, Neg, Sub};
#[derive(Clone, Copy, Default)]
struct V(f32, f32, f32);
impl Add for V { type Output = V; fn add(self, o: V) -> V { V(self.0 + o.0, self.1 + o.1, self.2 + o.2) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { V(self.0 - o.0, self.1 - o.1, self.2 - o.2) } }
impl Mul<f32> for V { type Output = V; fn mul(self, s: f32) -> V { V(self.0 * s, self.1 * s, self.2 * s) } }
impl Mul for V { type Output = V; fn mul(self, o: V) -> V { V(self.0 * o.0, self.1 * o.1, self.2 * o.2) } }
impl Neg for V { type Output = V; fn neg(self) -> V { self * -1.0 } }
impl V {
    fn dot(self, o: V) -> f32 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    fn cross(self, o: V) -> V { V(self.1 * o.2 - self.2 * o.1, self.2 * o.0 - self.0 * o.2, self.0 * o.1 - self.1 * o.0) }
    fn len(self) -> f32 { self.dot(self).sqrt() }
    fn unit(self) -> V { self * (1.0 / self.len().max(1e-9)) }
    fn mix(self, o: V, t: f32) -> V { self * (1.0 - t) + o * t }
}
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }
fn box2(x: f32, y: f32) -> f32 { x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) }
fn box3(p: V, h: V, r: f32) -> f32 {
    let q = V(p.0.abs() - h.0 + r, p.1.abs() - h.1 + r, p.2.abs() - h.2 + r);
    V(q.0.max(0.0), q.1.max(0.0), q.2.max(0.0)).len() + q.0.max(q.1).max(q.2).min(0.0) - r
}
/// a rounded rectangle whose corners flow into the sides, as on a Mac-like tile
fn squircle(x: f32, y: f32, h: f32, r: f32) -> f32 {
    let (a, b) = ((x.abs() - h + r).max(0.0), (y.abs() - h + r).max(0.0));
    let n = (a.powf(2.6) + b.powf(2.6)).powf(1.0 / 2.6);
    n + (x.abs() - h + r).max(y.abs() - h + r).min(0.0) - r
}
fn capsule(p: V, a: V, b: V, r: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    (pa - ba * (pa.dot(ba) / ba.dot(ba)).clamp(0.0, 1.0)).len() - r
}
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ z.wrapping_mul(2147483647u32 as i32 - 58)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177); h ^= h >> 16;
    h = h.wrapping_mul(2246822519); h ^= h >> 13;
    h as f32 / u32::MAX as f32
}
fn noise(p: V) -> f32 {
    let (i, j, k) = (p.0.floor(), p.1.floor(), p.2.floor());
    let (x, y, z) = (p.0 - i, p.1 - j, p.2 - k);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (i, j, k) = (i as i32, j as i32, k as i32);
    let row = |b: i32, c: i32| mix(hash(i, j + b, k + c), hash(i + 1, j + b, k + c), s(x));
    mix(mix(row(0, 0), row(1, 0), s(y)), mix(row(0, 1), row(1, 1), s(y)), s(z))
}
/// the pebbles of leather: how far to the nearest border between two cells
fn pebbles(p: V) -> f32 {
    let (i, j, k) = (p.0.floor() as i32, p.1.floor() as i32, p.2.floor() as i32);
    let (mut a, mut b) = (9f32, 9f32);
    for c in -1..=1 { for d in -1..=1 { for e in -1..=1 {
        let (x, y, z) = (i + c, j + d, k + e);
        let q = V(x as f32 + hash(x, y, z), y as f32 + hash(x + 71, y, z), z as f32 + hash(x, y + 37, z)) - p;
        let l = q.dot(q);
        if l < a { b = a; a = l } else if l < b { b = l }
    } } }
    b.sqrt() - a.sqrt()
}
#[derive(Clone, Copy)]
struct Turn([V; 3]);
impl Turn {
    /// about z, then x, then y (degrees)
    fn new(x: f32, y: f32, z: f32) -> Turn {
        let r = |v: V| {
            let (s, c) = z.to_radians().sin_cos(); let v = V(v.0 * c - v.1 * s, v.0 * s + v.1 * c, v.2);
            let (s, c) = x.to_radians().sin_cos(); let v = V(v.0, v.1 * c - v.2 * s, v.1 * s + v.2 * c);
            let (s, c) = y.to_radians().sin_cos(); V(v.0 * c + v.2 * s, v.1, -v.0 * s + v.2 * c)
        };
        Turn([r(V(1., 0., 0.)), r(V(0., 1., 0.)), r(V(0., 0., 1.))])
    }
    fn after(self, o: Turn) -> Turn { let f = |v: V| self.0[0] * v.0 + self.0[1] * v.1 + self.0[2] * v.2; Turn([f(o.0[0]), f(o.0[1]), f(o.0[2])]) }
    fn undo(&self, v: V) -> V { V(self.0[0].dot(v), self.0[1].dot(v), self.0[2].dot(v)) }
}
#[derive(Clone, Copy, PartialEq)]
enum M { Tile, Steel, Wood, Grip, Leather, Flap, Strap, Handle, Brass, Paper, Fold }
#[derive(Clone, Copy, PartialEq)]
enum Kind { Atelier, Satchel, File }
struct Scene { kind: Kind, turn: Turn, at: V, size: f32 }
struct Surface { color: V, metal: bool, rough: f32, bump: f32 }

fn hammer(p: V) -> (f32, M) {
    // the head
    let c = p - V(0.0, 0.62, 0.0);
    let block = box3(c, V(0.135, 0.135, 0.125), 0.035);
    let r = c.1.hypot(c.2);
    let neck = box2(r - mix(0.112, 0.092, step(-0.12, -0.30, c.0)), (c.0 + 0.22).abs() - 0.14);
    let poll = box2(r - 0.150 + 0.022, (c.0 + 0.405).abs() - 0.085 + 0.022) - 0.022;
    let (rr, q) = (0.62, (c.0 - 0.06, c.1 + 0.62 - 0.012));
    let (a, l) = (q.0.atan2(q.1), q.0.hypot(q.1) - rr);
    let end = 1.02; let t = (a / end).clamp(0.0, 1.0);
    let (thick, wide, gap) = (mix(0.112, 0.012, t.powf(0.75)), mix(0.105, 0.165, t), mix(-0.035, 0.050, t));
    let (u, w, s) = (l.abs() - thick + 0.008, (c.2.abs() - wide + 0.008).max(gap - c.2.abs() + 0.008), ((a - end) * rr + 0.008).max(-a * rr));
    let claw = V(u.max(0.), w.max(0.), s.max(0.)).len() + u.max(w).max(s).min(0.) - 0.008;
    let head = smin(smin(smin(block, neck, 0.07), claw, 0.08), poll, 0.035);
    // the handle
    let y = p.1;
    let wide = 0.066 + 0.026 * step(-0.25, -0.85, y) + 0.010 * step(-0.90, -1.02, y) + 0.008 * step(0.2, 0.55, y);
    let shaft = |extra: f32, lo: f32, hi: f32| {
        let (a, b) = (wide + extra, wide * 0.80 + extra);
        let k = ((p.0 / a).powi(2) + (p.2 / b).powi(2)).sqrt();
        let side = (k - 1.0) * b;
        let mid = (lo + hi) / 2.0;
        box2(side + 0.02, (y - mid).abs() - (hi - lo) / 2.0 + 0.02) - 0.02
    };
    let wood = shaft(0.0, -1.0, 0.785);
    let ridge = if y < -0.42 && y > -0.98 { 0.0035 * (0.5 - 0.5 * (y * std::f32::consts::TAU / 0.056).cos()).powi(3) } else { 0.0 };
    let grip = shaft(0.013, -1.06, -0.34) + ridge;
    let mut best = (head, M::Steel);
    if wood < best.0 { best = (wood, M::Wood) }
    if grip < best.0 { best = (grip, M::Grip) }
    best
}
const BODY: V = V(0.62, 0.45, 0.20);
fn body(p: V) -> f32 {
    let puff = 0.05 * (1.0 - (p.0 / 0.66).powi(2)).max(0.0) * (1.0 - ((p.1 + 0.08) / 0.55).powi(2)).max(0.0);
    let slim = 0.035 * step(-0.45, 0.45, p.1);
    box3(p, V(BODY.0 - slim * 0.7, BODY.1, BODY.2 + puff - slim), 0.10)
}
fn flap_edge(p: V) -> f32 {
    let q = (p.0.abs() - 0.60 + 0.20, (p.1 - 0.5).abs() - 0.60 + 0.20);
    box2(q.0, q.1) - 0.20
}
fn strap_edge(p: V) -> f32 { let x = p.0.abs() - 0.31; let q = (x.abs() - 0.058 + 0.05, (p.1 - 0.5).abs() - 0.80 + 0.05); box2(q.0, q.1) - 0.05 }
fn bag(p: V) -> (f32, M) {
    let u = body(p);
    let mut best = (u, M::Leather);
    let mut put = |d: f32, m: M| if d < best.0 { best = (d, m) };
    let layer = |lo: f32, hi: f32, edge: f32, r: f32| box2((u - (lo + hi) / 2.0).abs() - (hi - lo) / 2.0 + r, edge + r) - r;
    let back = if p.2 < 0.0 && p.1 < 0.30 { 0.30 - p.1 } else { 0.0 };
    let tuck = p.0.abs() - mix(0.60, 0.44, step(0.06, -0.16, p.2));
    put(layer(-0.01, 0.040, flap_edge(p).max(back).max(tuck), 0.014), M::Flap);
    put(layer(0.030, 0.066, strap_edge(p).max(back), 0.011), M::Strap);
    if p.2 > 0.0 {
        // the loop that holds the strap, the buckle's frame and its pin
        let x = p.0.abs() - 0.31;
        put(layer(0.050, 0.088, box2(x.abs() - 0.070, (p.1 + 0.170).abs() - 0.024), 0.012), M::Strap);
        let y = p.1 + 0.035;
        let ring = box2(x.abs() - 0.088 + 0.03, y.abs() - 0.078 + 0.03) - 0.03;
        put((ring + 0.004).hypot(u - 0.080) - 0.0185, M::Brass);
        put(capsule(V(x, y, u - 0.084), V(0.0, 0.074, 0.0), V(0.0, -0.080, 0.010), 0.0115), M::Brass);
    }
    // the handle on top, held by two brass loops
    let q = p - V(0.0, BODY.1 + 0.055, 0.0);
    let (x, y) = (q.0, q.1);
    let n = (x.abs() / 0.225).powf(2.5) + (y.max(0.0) / 0.185).powf(2.5);
    let ringd = if y > 0.0 { (n.powf(0.4) - 1.0) * 0.20 } else { x.abs() - 0.225 };
    let low = (-y - 0.02).max(0.0);
    let thick = mix(0.030, 0.042, step(0.06, 0.18, y));
    put(V(ringd, low, q.2 * 0.72).len() - thick, M::Handle);
    let b = V(x.abs() - 0.225, y + 0.012, q.2);
    put(box3(b, V(0.050, 0.030, 0.066), 0.018), M::Brass);
    best
}
impl Scene {
    fn new(kind: Kind) -> Scene {
        let (turn, at, size) = match kind {
            Kind::Atelier => (Turn::new(0., 0., -43.0).after(Turn::new(-7.0, 33.0, 0.0)), V(-0.02, -0.02, 0.30), 0.95),
            Kind::Satchel => (Turn::new(13.0, -24.0, 0.0), V(0.0, -0.115, 0.42), 1.22),
            Kind::File => (Turn::new(13.0, -24.0, 0.0), V(-0.01, -0.22, 0.30), 0.92),
        };
        Scene { kind, turn, at, size }
    }
    fn local(&self, p: V) -> V {
        let q = self.turn.undo(p - self.at) * (1.0 / self.size);
        if self.kind == Kind::Atelier { q + V(0.03, -0.09, 0.0) } else { q }
    }
    fn field(&self, p: V) -> (f32, M) {
        let mut best = if self.kind == Kind::File {
            let k = 0.40; let r = std::f32::consts::FRAC_1_SQRT_2;
            let flat = box2(p.0.abs() - 0.76 + 0.09, p.1.abs() - 0.98 + 0.09) - 0.09;
            let cut = (p.0 + p.1 - (0.76 + 0.98 - k)) * r;
            let e = 0.006;
            let sheet = box2(flat.max(cut) + e, (p.2 + 0.02).abs() - 0.02 + e) - e;
            // the folded corner, lifting a little from the sheet
            let (x, y) = (p.0 - (0.76 - k), p.1 - (0.98 - k));
            let tri = (x + y - k) * r;
            let corner = (box2(0.07 - x, 0.07 - y) - 0.07).max(tri + 0.004);
            let lift = 0.010 + 0.16 * (-tri).max(0.0);
            let fold = box2(corner + e, (p.2 - lift).abs() - 0.008 + e) - e;
            if fold < sheet { (fold, M::Fold) } else { (sheet, M::Paper) }
        } else {
            let e = 0.045;
            (box2(squircle(p.0, p.1, 1.0, 0.52) + e, (p.2 + 0.12).abs() - 0.12 + e) - e, M::Tile)
        };
        let l = self.local(p);
        let hull = if self.kind == Kind::Atelier { box3(l - V(0.02, -0.14, 0.0), V(0.62, 0.95, 0.2), 0.05) } else { box3(l - V(0., 0.10, 0.), V(0.68, 0.62, 0.36), 0.05) };
        let (d, m) = if hull > 0.08 { (hull, M::Tile) } else if self.kind == Kind::Atelier { hammer(l) } else { bag(l) };
        if d * self.size < best.0 { best = (d * self.size, m) }
        best
    }
    fn normal(&self, p: V, e: f32) -> V {
        let f = |v: V| v * self.field(p + v * e).0;
        (f(V(1., -1., -1.)) + f(V(-1., -1., 1.)) + f(V(-1., 1., -1.)) + f(V(1., 1., 1.))).unit()
    }
    fn march(&self, o: V, d: V, far: f32) -> Option<(f32, M)> {
        let mut t = 0.0;
        for _ in 0..220 {
            let (h, m) = self.field(o + d * t);
            if h < 0.0004 { return Some((t, m)) }
            t += h * 0.82;
            if t > far { return None }
        }
        None
    }
    /// what the surface is made of here; `bump` is a height that bends the light
    fn surface(&self, p: V, m: M) -> Surface {
        let l = self.local(p);
        let s = |color: V, metal: bool, rough: f32, bump: f32| Surface { color, metal, rough, bump };
        let thread = |edge: f32, inset: f32, along: f32, period: f32, r: f32| -> f32 {
            let a = (along / period).rem_euclid(1.0) - 0.5;
            let d = (edge + inset).hypot((a.abs() * period - period * 0.27).max(0.0));
            1.0 - step(r * 0.7, r, d)
        };
        match m {
            M::Tile => {
                let t = (p.1 * 0.5 + 0.5).clamp(0.0, 1.0);
                if self.kind == Kind::Atelier {
                    let mut c = V(0.010, 0.060, 0.42).mix(V(0.055, 0.33, 0.95), t);
                    let line = |d: f32, w: f32| 1.0 - step(w * 0.5, w * 0.5 + 0.005, d.abs());
                    let grid = |x: f32, s: f32| ((x / s + 0.5).rem_euclid(1.0) - 0.5) * s;
                    let g = line(grid(p.0, 0.1), 0.002).max(line(grid(p.1, 0.1), 0.002)) * 0.10;
                    let g = g.max(line(grid(p.0, 0.5), 0.004).max(line(grid(p.1, 0.5), 0.004)) * 0.20);
                    // the drawing under the hammer: an app's window, being made
                    let q = (p.0, p.1);
                    let win = box2(q.0.abs() - 0.70 + 0.12, q.1.abs() - 0.54 + 0.12) - 0.12;
                    let mut d = line(win, 0.017);
                    if win < 0.0 {
                        d = d.max(line(q.1 - 0.34, 0.012));
                        for i in 0..3 { d = d.max(line((q.0 + 0.56 - i as f32 * 0.105).hypot(q.1 - 0.44) - 0.030, 0.012)) }
                        d = d.max(line(box2((q.0 - 0.40).abs() - 0.10, (q.1 + 0.36).abs() - 0.0) - 0.065, 0.012));
                        d = d.max(line(box2((q.0 + 0.47).abs() - 0.10, (q.1 - 0.08).abs() - 0.10) - 0.03, 0.012));
                    }
                    let inside = if squircle(p.0, p.1, 1.0, 0.52) < -0.045 { 1.0 } else { 0.0 };
                    c = c.mix(V(0.80, 0.92, 1.0), g.max(d * 0.62) * inside);
                    s(c, false, 0.30, 0.0)
                } else {
                    s(V(0.004, 0.012, 0.085).mix(V(0.030, 0.150, 0.62), t), false, 0.28, 0.0)
                }
            }
            M::Steel => {
                let n = noise(V(l.0 * 9.0, l.1 * 160.0, l.2 * 160.0));
                s(V(0.70, 0.72, 0.75), true, 0.17 + 0.07 * n, 0.00010 * n)
            }
            M::Wood => {
                let wob = noise(V(l.0 * 6., l.1 * 1.6, l.2 * 6.)) * 1.4;
                let rings = ((l.0 * 0.8 + l.2 * 0.5) * 60.0 + wob * 5.0).sin() * 0.5 + 0.5;
                let fine = noise(V(l.0 * 130., l.1 * 5., l.2 * 130.));
                let c = V(0.66, 0.345, 0.125).mix(V(0.40, 0.165, 0.048), rings * 0.55 + fine * 0.30);
                s(c, false, 0.20, 0.0004 * fine)
            }
            M::Grip => s(V(0.020, 0.022, 0.030), false, 0.36, 0.00015 * noise(l * 160.0)),
            M::Leather | M::Flap | M::Strap | M::Handle => {
                let base = match m { M::Leather => V(0.290, 0.098, 0.028), M::Flap => V(0.400, 0.140, 0.040), _ => V(0.200, 0.062, 0.020) };
                let grain = step(0.0, 0.28, pebbles(l * 58.0));
                let cloud = noise(l * 5.0) * 0.6 + noise(l * 13.0) * 0.4;
                let mut c = base * (0.82 + 0.34 * cloud) * (0.95 + 0.05 * grain);
                let mut bump = 0.00042 * grain;
                let mut rough = 0.36;
                let (edge, inset, period, r) = match m {
                    M::Flap => (flap_edge(l), 0.050, 0.050, 0.0085),
                    M::Strap => (strap_edge(l), 0.017, 0.036, 0.0048),
                    M::Leather => (box2(l.0.abs() - 0.60 + 0.12, l.1.abs() - 0.44 + 0.12) - 0.12, 0.055, 0.050, 0.0085),
                    _ => (9.0, 0.0, 1.0, 0.1),
                };
                if l.2 > 0.05 && edge < 1.0 {
                    let e = 0.002;
                    let shift = |v: V| match m { M::Flap => flap_edge(v), M::Strap => strap_edge(v), _ => box2(v.0.abs() - 0.48, v.1.abs() - 0.32) };
                    let (gx, gy) = ((shift(l + V(e, 0., 0.)) - shift(l - V(e, 0., 0.))).abs(), (shift(l + V(0., e, 0.)) - shift(l - V(0., e, 0.))).abs());
                    let along = if gy > gx { l.0 } else { l.1 };
                    let th = thread(edge, inset, along, period, r);
                    let groove = 1.0 - step(r, r * 2.4, (edge + inset).abs());
                    c = c * (1.0 - 0.30 * groove);
                    bump -= 0.0030 * groove;
                    c = c.mix(V(0.80, 0.60, 0.36), th);
                    bump += 0.0075 * th;
                    rough = mix(rough, 0.6, th);
                    // the cut edge is burnished dark
                    c = c * mix(0.45, 1.0, step(-0.004, -0.022, edge));
                }
                s(c, false, rough, bump)
            }
            M::Brass => s(V(0.93, 0.66, 0.30), true, 0.19, 0.0),
            M::Paper => {
                let t = (p.1 * 0.5 + 0.5).clamp(0.0, 1.0);
                s(V(0.70, 0.75, 0.84).mix(V(0.86, 0.88, 0.91), t), false, 0.55, 0.0)
            }
            M::Fold => s(V(0.52, 0.62, 0.80), false, 0.40, 0.0),
        }
    }
}
struct Rng(u64);
impl Rng { fn next(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; ((self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 40) as f32) / (1u32 << 24) as f32 } }
fn frame(n: V) -> (V, V) { let a = if n.0.abs() > 0.8 { V(0., 1., 0.) } else { V(1., 0., 0.) }; let t = n.cross(a).unit(); (t, n.cross(t)) }
const KEY: V = V(-0.42, 0.66, 0.62);
const KEY_COS: f32 = 0.945;
const KEY_LIGHT: f32 = 15.0;
/// the studio: a soft lamp up left, a long strip on the right, a bright ceiling and a dim floor
fn studio(d: V, key: bool) -> V {
    let sky = mix(0.10, 0.95, step(-0.5, 1.0, d.1));
    let mut c = V(0.92, 0.97, 1.08) * sky;
    let strip = step(0.72, 0.80, d.0) * step(-0.55, -0.35, d.1) * (1.0 - step(0.55, 0.75, d.1)) * step(-0.2, 0.1, d.2);
    c = c + V(1.0, 0.95, 0.88) * (3.2 * strip);
    let front = step(0.90, 0.99, d.dot(V(0.25, 0.10, 0.96).unit()));
    c = c + V(1., 1., 1.) * (0.55 * front);
    // a dark card, so that metal has something to be dark against
    let card = step(0.05, 0.25, -d.1) * step(0.2, 0.5, d.2);
    c = c * (1.0 - 0.55 * card);
    if key { let k = d.dot(KEY.unit()); c = c + V(1.0, 0.97, 0.92) * (KEY_LIGHT * step(KEY_COS - 0.012, KEY_COS + 0.004, k)) }
    c
}
fn trace(sc: &Scene, mut o: V, mut d: V, rng: &mut Rng) -> Option<V> {
    let (mut sum, mut thr, mut key) = (V::default(), V(1., 1., 1.), true);
    for bounce in 0..5 {
        let Some((t, m)) = sc.march(o, d, if bounce == 0 { 20.0 } else { 6.0 }) else {
            if bounce == 0 { return None }
            let mut e = studio(d, key);
            if bounce > 1 { e = V(e.0.min(3.), e.1.min(3.), e.2.min(3.)) }
            return Some(sum + thr * e);
        };
        let p = o + d * t;
        let g = sc.normal(p, 0.0007);
        let mat = sc.surface(p, m);
        let mut n = g;
        if mat.bump != 0.0 || matches!(m, M::Leather | M::Flap | M::Strap) {
            let (a, b) = frame(g); let e = 0.0016;
            let h = |v: V| sc.surface(p + v * e, m).bump - mat.bump;
            n = (g - a * (h(a) / e * 0.8) - b * (h(b) / e * 0.8)).unit();
        }
        if n.dot(d) > -0.02 { n = (n - d * (n.dot(d) + 0.03)).unit() }
        let v = -d;
        // GGX: choose a tiny mirror, then decide whether the light leaves by it
        let a2 = (mat.rough * mat.rough).powi(2);
        let (r1, r2) = (rng.next(), rng.next());
        let ct = ((1.0 - r1) / (1.0 + (a2 - 1.0) * r1)).sqrt(); let st = (1.0 - ct * ct).max(0.0).sqrt();
        let (s, c) = (r2 * std::f32::consts::TAU).sin_cos();
        let (ta, tb) = frame(n);
        let h = ta * (st * c) + tb * (st * s) + n * ct;
        let vh = v.dot(h).max(0.0);
        let f = (1.0 - vh).powi(5);
        let base = p + g * 0.0016;
        if !mat.metal {
            // straight to the lamp: its light and its glint, so that no path has to find it by luck
            let k = KEY.unit(); let (x, y) = frame(k);
            let cz = 1.0 - rng.next() * (1.0 - KEY_COS); let sz = (1.0 - cz * cz).sqrt();
            let (s, c) = (rng.next() * std::f32::consts::TAU).sin_cos();
            let l = x * (sz * c) + y * (sz * s) + k * cz;
            let nl = n.dot(l);
            if nl > 0.0 && g.dot(l) > 0.0 && sc.march(base, l, 4.0).is_none() {
                let half = (l + v).unit(); let (nh, nv) = (n.dot(half), n.dot(v).max(0.05));
                let fr = 0.045 + 0.955 * (1.0 - v.dot(half).max(0.0)).powi(5) * (1.0 - mat.rough);
                let k = (mat.rough * mat.rough) / 2.0;
                let gg = |x: f32| x / (x * (1.0 - k) + k);
                let glint = a2 / (nh * nh * (a2 - 1.0) + 1.0).powi(2) * gg(nl) * gg(nv) * fr / (4.0 * nl * nv);
                sum = sum + thr * (mat.color * (1.0 - fr) + V(1., 1., 1.) * glint) * V(1.0, 0.97, 0.92) * (KEY_LIGHT * nl * 2.0 * (1.0 - KEY_COS));
            }
            key = false;
        }
        let mirror = mat.metal || { let fr = 0.045 + 0.955 * f * (1.0 - mat.rough); let pick = fr.clamp(0.10, 0.9); let yes = rng.next() < pick; thr = thr * if yes { fr / pick } else { (1.0 - fr) / (1.0 - pick) }; yes };
        if mirror {
            let r = d - h * (2.0 * d.dot(h));
            let nl = n.dot(r);
            if nl <= 0.0 || g.dot(r) <= 0.0 { return Some(sum) }
            let k = (mat.rough * mat.rough) / 2.0;
            let gg = |x: f32| x / (x * (1.0 - k) + k);
            let w = gg(nl) * gg(n.dot(v).max(0.02)) * vh / (n.dot(v).max(0.02) * ct.max(0.02));
            if mat.metal { thr = thr * mat.color.mix(V(1., 1., 1.), f) }
            thr = thr * w.min(2.0);
            d = r; // the lamp's own spark after a dull bounce is only speckle
        } else {
            thr = thr * mat.color;
            let (r1, r2) = (rng.next(), rng.next() * std::f32::consts::TAU);
            let q = r1.sqrt();
            d = (ta * (q * r2.cos()) + tb * (q * r2.sin()) + n * (1.0 - r1).sqrt()).unit();
            if g.dot(d) <= 0.0 { return Some(sum) }
        }
        o = base;
        if thr.0.max(thr.1).max(thr.2) < 0.01 { break }
    }
    Some(sum)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let kind = match a[1].as_str() { "atelier" => Kind::Atelier, "satchel" => Kind::Satchel, "file" => Kind::File, _ => panic!("atelier, satchel or file") };
    let (size, samples): (usize, u32) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let sc = Scene::new(kind);
    let mut out = vec![0u8; size * size * 4];
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows: Vec<std::sync::Mutex<&mut [u8]>> = out.chunks_mut(size * 4).map(std::sync::Mutex::new).collect();
    let threads = std::env::var("THREADS").ok().and_then(|t| t.parse().ok()).unwrap_or(8);
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
        let y = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if y >= size { break }
        let mut row = rows[y].lock().unwrap();
        for x in 0..size {
            let mut rng = Rng(((y * size + x) as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15)); rng.next(); rng.next();
            let (mut c, mut hit) = (V::default(), 0u32);
            for _ in 0..samples {
                let half = 128.0 / 112.0;
                let (u, v) = (((x as f32 + rng.next()) / size as f32 * 2.0 - 1.0) * half, (1.0 - (y as f32 + rng.next()) / size as f32 * 2.0) * half);
                let eye = V(0.0, 0.0, 9.0);
                if let Some(l) = trace(&sc, eye, (V(u, v, 0.0) - eye).unit(), &mut rng) {
                    c = c + V(l.0.min(12.0), l.1.min(12.0), l.2.min(12.0)); hit += 1;
                }
            }
            if hit == 0 { continue }
            let c = c * (1.0 / hit as f32);
            let tone = |v: f32| { let v = v * 0.92; let v = if v < 0.55 { v } else { 0.55 + 0.45 * (1.0 - (-(v - 0.55) / 0.45).exp()) };
                let g = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }; (g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 };
            row[x * 4..x * 4 + 4].copy_from_slice(&[tone(c.0), tone(c.1), tone(c.2), (hit as f32 / samples as f32 * 255.0 + 0.5) as u8]);
        }
    }); });
    drop(rows);
    std::fs::write(&a[4], out).unwrap();
}
