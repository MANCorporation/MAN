# blender -b --python icons.py -- SCENE SIZE SAMPLES CC0_FOLDER OUT.png   (SCENE: atelier, satchel, file, store)
import bpy, sys, math, os
import numpy as np
from mathutils import Matrix, Vector
SCENE, SIZE, SPP, CC0, OUT = sys.argv[sys.argv.index('--') + 1:]
SIZE, SPP = int(SIZE), int(SPP)
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene; R = math.radians

# ---- the studio: x right, y up, z to the camera; the tile is 2 wide around the middle
def studio(hdri, strength, key, turn=0):
    sc.render.engine = 'CYCLES'; c = sc.cycles
    c.samples = SPP; c.use_denoising = True; c.denoiser = 'OPENIMAGEDENOISE'; c.use_adaptive_sampling = True; c.adaptive_threshold = 0.01
    c.max_bounces = 8; c.sample_clamp_indirect = 6; c.device = 'CPU'
    p = bpy.context.preferences.addons['cycles'].preferences
    for t in ('OPTIX', 'CUDA'):
        try:
            p.compute_device_type = t; p.get_devices()
            g = [d for d in p.devices if d.type == t]
            if g:
                for d in p.devices: d.use = d.type == t
                c.device = 'GPU'; break
        except Exception: pass
    print('device', c.device)
    sc.render.threads_mode = 'FIXED'; sc.render.threads = 8
    sc.render.resolution_x = sc.render.resolution_y = SIZE; sc.render.film_transparent = True
    sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'; sc.render.filepath = OUT
    sc.view_settings.view_transform = 'Khronos PBR Neutral'
    cam = bpy.data.cameras.new('c'); cam.angle = 2 * math.atan(128 / 112 / 9); cam.clip_end = 50
    o = bpy.data.objects.new('c', cam); o.location = (0, 0, 9); sc.collection.objects.link(o); sc.camera = o
    w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; n = w.node_tree.nodes; l = w.node_tree.links
    e = n.new('ShaderNodeTexEnvironment'); e.image = bpy.data.images.load(f'{CC0}/hdri/{hdri}.hdr')
    m = n.new('ShaderNodeMapping'); m.vector_type = 'TEXTURE'; m.inputs['Rotation'].default_value = (R(-90), 0, 0)
    m2 = n.new('ShaderNodeMapping'); m2.inputs['Rotation'].default_value = (0, 0, R(turn))
    t = n.new('ShaderNodeTexCoord'); l.new(t.outputs['Generated'], m.inputs[0]); l.new(m.outputs[0], m2.inputs[0]); l.new(m2.outputs[0], e.inputs[0])
    l.new(e.outputs[0], n['Background'].inputs[0]); n['Background'].inputs[1].default_value = strength
    lamp((-3.2, 4.6, 5.2), 2.2, key, (1, .96, .90))
    lamp((4.6, 1.0, 2.6), 1.6, key * .22, (.80, .90, 1), 3.0)
    lamp((0, -1.5, 8.5), 3.5, key * .12, (1, 1, 1))
def lamp(at, size, power, color, tall=None):
    d = bpy.data.lights.new('l', 'AREA'); d.energy = power; d.color = color; d.size = size
    if tall: d.shape = 'RECTANGLE'; d.size_y = tall
    o = bpy.data.objects.new('l', d); o.location = at; o.rotation_euler = (-Vector(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)
def mesh(name, v, f, mat, smooth=True, **attr):
    m = bpy.data.meshes.new(name); m.from_pydata([tuple(map(float, p)) for p in v], [], [tuple(int(i) for i in q) for q in f]); m.update()
    if smooth: m.shade_smooth()
    for k, a in attr.items(): m.attributes.new(k, 'FLOAT', 'POINT').data.foreach_set('value', np.asarray(a, np.float32))
    m.materials.append(mat); o = bpy.data.objects.new(name, m); sc.collection.objects.link(o); return o
class Mat:
    def __init__(s, name, **k):
        s.m = bpy.data.materials.new(name); s.m.use_nodes = True; s.t = s.m.node_tree; s.b = s.t.nodes['Principled BSDF']
        for a, v in k.items(): s.b.inputs[a.replace('_', ' ')].default_value = v
    def n(s, kind, **k):
        o = s.t.nodes.new('ShaderNode' + kind)
        for a, v in k.items(): setattr(o, a, v)
        return o
    def l(s, a, b): s.t.links.new(a, b)
    def math(s, op, a, b, clamp=False):
        o = s.n('Math', operation=op, use_clamp=clamp)
        for i, x in enumerate((a, b)):
            if isinstance(x, (int, float)): o.inputs[i].default_value = x
            else: s.l(x, o.inputs[i])
        return o.outputs[0]
    def mix(s, f, a, b, how='MIX'):
        o = s.n('Mix', data_type='RGBA', blend_type=how); 
        for i, x in ((0, f), (6, a), (7, b)):
            if hasattr(x, 'links'): s.l(x, o.inputs[i])
            else: o.inputs[i].default_value = x
        return o.outputs[2]
def lin(h): return tuple(((c / 255 + .055) / 1.055) ** 2.4 if c > 10 else c / 3294.6 for c in bytes.fromhex(h)) + (1,)

# ---- the tile
def tile(top, bottom, blueprint=False):
    N = 72; r = .50; e = .05; z0 = -.26
    def ring(ins):
        P = []
        for q in range(4):
            for i in range(N):
                a = (i / N) * math.pi / 2; c, s = math.cos(a), math.sin(a); p = 2 / 2.5
                x, y = (1 - r) + (r - ins) * abs(c) ** p, (1 - r) + (r - ins) * abs(s) ** p
                for _ in range(q): x, y = -y, x
                P.append((x, y))
        return P
    rings = [(ring(0), z0)] + [(ring(e * (1 - math.sin(t))), -e + e * math.cos(t) * 1.0) for t in [math.pi / 2 * (1 - k / 10) for k in range(11)]]
    v = [(x, y, z) for P, z in rings for x, y in P]; n = 4 * N; f = []
    for k in range(len(rings) - 1):
        for i in range(n): j = (i + 1) % n; f.append((k * n + i, k * n + j, (k + 1) * n + j, (k + 1) * n + i))
    f.append([(len(rings) - 1) * n + i for i in range(n)])
    m = Mat('tile', Roughness=.38, Coat_Weight=.35, Coat_Roughness=.22)
    t = m.n('TexCoord'); s = m.n('SeparateXYZ'); m.l(t.outputs['Object'], s.inputs[0])
    g = m.n('MapRange'); g.inputs[1].default_value = -1; g.inputs[2].default_value = 1; m.l(s.outputs[1], g.inputs[0])
    col = m.mix(g.outputs[0], lin(bottom), lin(top))
    if blueprint:   # Openclipart 286251, "Blueprint Paper", CC0; its own blue is made brighter, its lines stay
        im = m.n('TexImage', extension='REPEAT', interpolation='Cubic'); im.image = bpy.data.images.load(f'{CC0}/blueprint.png'); im.image.colorspace_settings.name = 'Non-Color'
        W, H = im.image.size; k = 590 * W / 2048     # pixels for one unit
        mp = m.n('Mapping'); mp.inputs['Location'].default_value = (941.5 / 2048, 1 - 672 / 1448, 0); mp.inputs['Scale'].default_value = (k / W, k / H, 1)
        m.l(t.outputs['Object'], mp.inputs[0]); m.l(mp.outputs[0], im.inputs[0])
        rr = m.n('SeparateColor'); m.l(im.outputs[0], rr.inputs[0])
        line = m.math('MULTIPLY', m.math('SUBTRACT', rr.outputs[0], .135), 1.55, True)
        col = m.mix(line, col, (.86, .94, 1, 1))
    m.l(col, m.b.inputs['Base Color'])
    o = mesh('tile', v, f, m.m); o.data.polygons[-1].use_smooth = False
    return o

# ---- Atelier: Poly Haven's wooden_hammer_01 (CC0) on the blueprint
def atelier():
    studio('studio_small_09', .55, 330, 40)
    tile('49b4ff', '1552d8', True)
    bpy.ops.import_scene.gltf(filepath=f'{CC0}/wooden_hammer_01/wooden_hammer_01.gltf')
    o = bpy.data.objects['wooden_hammer_01']
    for q in o.data.vertices:    # a shorter handle, so that the head is large on a small icon
        if q.co.z < .085: q.co.z = .085 + (q.co.z - .085) * .74
    bpy.context.view_layer.update(); b = [o.matrix_world @ Vector(c) for c in o.bound_box]
    mid = sum(b, Vector()) / 8
    o.matrix_world = Matrix.Translation((-.02, -.095, .30)) @ Matrix.Rotation(R(-40), 4, 'Z') @ Matrix.Rotation(R(-7), 4, 'X') @ Matrix.Rotation(R(17), 4, 'Y') @ Matrix.Rotation(R(-90), 4, 'X') @ Matrix.Diagonal((8.1, -8.1, 8.1, 1)) @ Matrix.Translation(-mid) @ o.matrix_world
    mt = o.data.materials[0]; t = mt.node_tree; bs = next(n for n in t.nodes if n.type == 'BSDF_PRINCIPLED')
    # cleaner than the scan: a new hammer, with brighter steel and warmer wood
    def after(name, make):
        i = bs.inputs[name]; src = i.links[0].from_socket; out = make(src); t.links.new(out, i)
    metal = bs.inputs['Metallic'].links[0].from_socket
    def colour(src):
        hs = t.nodes.new('ShaderNodeHueSaturation'); hs.inputs['Saturation'].default_value = 1.45; hs.inputs['Value'].default_value = 2.3; t.links.new(src, hs.inputs['Color'])
        mx = t.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'; t.links.new(metal, mx.inputs[0]); 
        bw = t.nodes.new('ShaderNodeRGBToBW'); t.links.new(src, bw.inputs[0]); mr = t.nodes.new('ShaderNodeMapRange'); mr.inputs[1].default_value = .02; mr.inputs[2].default_value = .24; t.links.new(bw.outputs[0], mr.inputs[0])
        wd = t.nodes.new('ShaderNodeMix'); wd.data_type = 'RGBA'; wd.inputs[6].default_value = lin('74340c'); wd.inputs[7].default_value = lin('f0a550'); t.links.new(mr.outputs[0], wd.inputs[0])
        wm = t.nodes.new('ShaderNodeMix'); wm.data_type = 'RGBA'; wm.inputs[0].default_value = .88; t.links.new(hs.outputs[0], wm.inputs[6]); t.links.new(wd.outputs[2], wm.inputs[7]); t.links.new(wm.outputs[2], mx.inputs[6])
        st = t.nodes.new('ShaderNodeMix'); st.data_type = 'RGBA'; st.inputs[0].default_value = .22; st.inputs[6].default_value = (.66, .68, .71, 1); t.links.new(src, st.inputs[7])
        t.links.new(st.outputs[2], mx.inputs[7]); return mx.outputs[2]
    def rough(src):
        m = t.nodes.new('ShaderNodeMath'); m.operation = 'MULTIPLY'; m.inputs[1].default_value = .62; t.links.new(src, m.inputs[0]); return m.outputs[0]
    after('Base Color', colour); after('Roughness', rough)
    o.data.shade_smooth()

# ---- the satchel
W, H, D, RR = .62, .43, .20, .10
def puff(x, y): return .055 * np.clip(1 - (x / .64) ** 2, 0, 1) ** .8 * np.clip(1 - ((y + .06) / .39) ** 2, 0, 1) ** 1.6   # nothing left where the flap begins to bend
def warp(p):
    x, y, z = np.asarray(p, float).T
    k = (y + H) / (2 * H); lean = 1 - .055 * np.clip(k, 0, 1.0)
    return np.stack([x * lean, y - .012 * np.cos(x / W * 1.5) * np.clip(k, 0, 1), z * (1 - .10 * np.clip(k, 0, 1))], 1)
LL = RR * math.pi / 2
def down(y): return LL + (H - RR) - y      # the way along the bag at height y on its front
def path(x, s, off):
    x, s, off = np.broadcast_arrays(np.asarray(x, float), np.asarray(s, float), np.asarray(off, float))
    a = np.clip(s / RR, 0, math.pi / 2)
    y = H - RR + (RR + off) * np.cos(a); z = D - RR + (RR + off) * np.sin(a)
    z = z + np.minimum(s, 0); fr = np.maximum(s - LL, 0); y = y - fr
    z = z + np.where(s > LL, puff(x, y), 0)
    return np.stack([x, y, z], -1)
def outline(cx, cs, a, b, r, e, n):
    """a rounded rectangle in (x, s), `e` in from its edge, n points a side and corner"""
    a2, b2 = max(a - e, 1e-4), max(b - e, 1e-4); r2 = min(max(r - e, 0), a2, b2); arcs = []; P = []
    for q, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        arcs.append([(sx * (a2 - r2) + r2 * math.cos(w), sy * (b2 - r2) + r2 * math.sin(w)) for w in ((q + i / (n - 1)) * math.pi / 2 for i in range(n))])
    for q in range(4):
        (x0, y0), (x1, y1) = arcs[q][-1], arcs[(q + 1) % 4][0]
        P += arcs[q] + [(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n) for i in range(1, n)]
    P = np.array(P); return P[:, 0] + cx, P[:, 1] + cs
def sheet(name, mat, cx, cs, a, b, r, off, T, groove=None, n=40, soft=.006):
    m = min(a, b); rings = [(.02 if m > .03 else m * .5, 0), (.004, 0), (0, .25 * T), (0, .65 * T), (.004, .88 * T), (.012 if m > .02 else m * .4, T)]
    G = groove or -9; E0 = min(.10, m * .8)
    rings += [(e, T + soft * (1 - math.exp(-e / .03)) - (.0065 * math.exp(-((e - G) / .0075) ** 2) if groove else 0)) for e in np.linspace(.016, E0, 26)]
    top = rings[-1][1]; rings = [(e, h, 1) for e, h in rings] + [(E0, top, k) for k in np.linspace(1, 0, 90)[1:]]   # inside, the outline shrinks to the middle: no seam
    v = []; ed = []; N = []; d = 1e-3
    for e, h, k in rings:
        x, s = outline(cx, cs, a, b, r, e, n); x, s = cx + (x - cx) * k, cs + (s - cs) * k
        v.append(warp(path(x, s, off + h))); ed += [min(e / .02, 1)] * len(x)
        g = lambda dx, ds: warp(path(x + dx, s + ds, off + h)); q = np.cross(g(d, 0) - g(-d, 0), g(0, d) - g(0, -d)); N.append(q / np.linalg.norm(q, axis=1, keepdims=True))
    k = len(v[0]); f = [(i * k + j, i * k + (j + 1) % k, (i + 1) * k + (j + 1) % k, (i + 1) * k + j) for i in range(len(v) - 1) for j in range(k)]
    o = mesh(name, np.concatenate(v), f, mat, edge=ed)
    M = np.array([q.normal[:] for q in o.data.vertices]); i = (len(rings) - 89) * k; N = np.concatenate(N)   # and its normals come from the surface itself
    M[i:] = N[i:] * np.sign((N[i:i + k] * M[i:i + k]).sum(1).mean()); o.data.normals_split_custom_set_from_vertices(M.tolist())
    return o
def stitches(name, mat, P, up, length=.030, gap=.017, r=.0062):
    """thread along the closed or open line P (points on the surface), `up` its normals"""
    P = np.asarray(P); up = np.asarray(up); d = np.linalg.norm(np.diff(P, axis=0), axis=1); keep = np.r_[True, d > 1e-7]; P, up = P[keep], up[keep]
    c = np.r_[0, np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))]; n = max(1, round(c[-1] / (length + gap))); st = c[-1] / n; L = st * length / (length + gap)
    at = lambda q, A: np.array([np.interp(q, c, A[:, i]) for i in range(3)]); v = []; f = []
    for i in range(n):
        a, b = at(i * st + st / 2 - L / 2, P), at(i * st + st / 2 + L / 2, P); u = at(i * st + st / 2, up); u /= np.linalg.norm(u)
        t = b - a; t /= np.linalg.norm(t); s = np.cross(t, u); s /= np.linalg.norm(s); B = len(v); K, J = 13, 12
        for k in range(K):
            w = k / (K - 1); bow = math.sin(math.pi * w); rad = r * (min(1, bow * 1.8 + .12)) ** .5
            q = a + (b - a) * w + u * (bow * r * .55 - r * .35)
            for j in range(J): g = j / J * 2 * math.pi; v.append(q + s * rad * math.cos(g) * 1.12 + u * rad * math.sin(g))
        f += [(B + k * J + j, B + k * J + (j + 1) % J, B + (k + 1) * J + (j + 1) % J, B + (k + 1) * J + j) for k in range(K - 1) for j in range(J)]
    return mesh(name, warp(v), f, mat)
def sew(name, mat, cx, cs, a, b, rr, off, e, upto=None, **k):
    x, s = outline(cx, cs, a, b, rr, e, 60); x, s = np.r_[x, x[0]], np.r_[s, s[0]]
    if upto is not None:   # only the part in sight, as one line from side to side
        i = int(np.argmin(s)); x, s = np.r_[x[i:-1], x[:i + 1]], np.r_[s[i:-1], s[:i + 1]]; g = s > upto; x, s = x[g], s[g]
    P = path(x, s, off); stitches(name, mat, P, path(x, s, off + .01) - P, **k)
def tube(name, mat, P, rad, flat=1, closed=False, J=24, up=(0, 0, 1), bend=True):
    P = np.asarray(P, float); n = len(P); rad = np.broadcast_to(rad, n); T = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if closed else np.gradient(P, axis=0); v = []
    for p, t, q in zip(P, T, rad):
        t = t / np.linalg.norm(t); s = np.cross(t, up); s /= np.linalg.norm(s); u = np.cross(s, t)
        v += [p + s * q * math.cos(j / J * 2 * math.pi) + u * q * flat * math.sin(j / J * 2 * math.pi) for j in range(J)]
    f = [(i * J + j, i * J + (j + 1) % J, (i + 1) % n * J + (j + 1) % J, (i + 1) % n * J + j) for i in range(n if closed else n - 1) for j in range(J)]
    if not closed: f += [list(range(J))[::-1], [(n - 1) * J + j for j in range(J)]]
    return mesh(name, warp(v) if bend else v, f, mat, edge=[1] * len(v))
def leather(name, colour, dark, scale=1.7, rough=0):
    m = Mat(name, Coat_Weight=.22, Coat_Roughness=.28, Specular_IOR_Level=.5); t = m.n('TexCoord'); mp = m.n('Mapping'); mp.inputs['Scale'].default_value = (scale,) * 3; mp.inputs['Location'].default_value = (.37, .21, .13); m.l(t.outputs['Object'], mp.inputs[0])
    def pic(f):
        i = m.n('TexImage', projection='BOX', projection_blend=.3); i.image = bpy.data.images.load(f'{CC0}/brown_leather/{f}.jpg'); i.image.colorspace_settings.name = 'Non-Color'; m.l(mp.outputs[0], i.inputs[0]); return i.outputs[0]
    bw = m.n('RGBToBW'); m.l(pic('diffuse'), bw.inputs[0]); v = m.n('MapRange'); v.inputs[1].default_value = .18; v.inputs[2].default_value = .42; m.l(bw.outputs[0], v.inputs[0])
    big = m.n('TexNoise'); big.inputs['Scale'].default_value = 2.6; m.l(t.outputs['Object'], big.inputs['Vector'])
    f = m.math('ADD', m.math('MULTIPLY', v.outputs[0], .35), m.math('MULTIPLY', big.outputs[0], .75), True)
    col = m.mix(f, lin(dark), lin(colour)); a = m.n('Attribute', attribute_name='edge')
    col = m.mix(m.math('POWER', a.outputs['Fac'], 1.0), lin('3a1a0c'), col); m.l(col, m.b.inputs['Base Color'])
    ro = m.n('RGBToBW'); m.l(pic('rough'), ro.inputs[0]); m.l(m.math('ADD', m.math('MULTIPLY', ro.outputs[0], .45), .16 + rough), m.b.inputs['Roughness'])
    bp = m.n('Bump'); bp.inputs['Strength'].default_value = .38; bp.inputs['Distance'].default_value = .012; m.l(pic('displacement'), bp.inputs['Height']); m.l(bp.outputs[0], m.b.inputs['Normal'])
    return m.m
def satchel():
    main = leather('main', 'c9743a', '9a4d20'); trim = leather('trim', '8a4522', '5f2b12'); inner = leather('side', 'ab5c2a', '7d3c18')
    brass = Mat('brass', Base_Color=lin('ffdc94'), Metallic=1, Roughness=.22).m
    thread = Mat('thread', Base_Color=lin('f6e3bd'), Roughness=.65).m; hole = Mat('hole', Base_Color=lin('1c0d06'), Roughness=.8).m
    # the body: a soft box, its sides folding in a little
    n = 90; g = np.linspace(-1, 1, n); v = []; f = []; g = np.sign(g) * (1 - (1 - np.abs(g)) ** 1.5)
    for ax in range(3):
        for sg in (-1, 1):
            B = len(v)
            for i in range(n):
                for j in range(n): q = [0, 0, 0]; q[ax] = sg; q[(ax + 1) % 3] = g[i]; q[(ax + 2) % 3] = g[j]; v.append(q)
            for i in range(n - 1):
                for j in range(n - 1): a = B + i * n + j; f.append((a, a + n, a + n + 1, a + 1) if sg > 0 else (a, a + 1, a + n + 1, a + n))
    v = np.array(v) * (W, H, D); c = np.clip(v, (-W + RR, -H + RR, -D + RR), (W - RR, H - RR, D - RR)); d = v - c; ln = np.linalg.norm(d, axis=1, keepdims=True); v = c + d / np.maximum(ln, 1e-9) * RR
    x, y, z = v.T; fold = .065 * np.clip(1 - (z / (D - .03)) ** 2, 0, 1) ** 1.5 * np.clip((np.abs(x) - W + RR) / RR, 0, 1) * np.clip((H - y) / .35, 0, 1); x = x - np.sign(x) * fold
    z = z + np.where(z > D - RR, puff(x, y) * np.clip((z - D + RR) / RR, 0, 1), 0)
    mesh('body', warp(np.stack([x, y, z], 1)), f, main, edge=[1] * len(x))
    # piping along the front and back edges
    for sg in (1, -1):
        X, Y = outline(0, 0, W - .029, H - .029, RR * .9, 0, 30); P = np.stack([X, Y, np.full_like(X, sg * (D - .029))], 1); P = P[np.r_[True, np.linalg.norm(np.diff(P, axis=0), axis=1) > 1e-6]]
        tube('piping', trim, P, .019, closed=True)
    X, Y = outline(0, 0, W - .09, H - .09, .07, 0, 40); g = Y < .1; i = int(np.argmax(Y)); X, Y = np.r_[X[i:], X[:i]], np.r_[Y[i:], Y[:i]]; g = Y < .12
    Z = D + puff(X, Y); stitches('seam', thread, np.stack([X, Y, Z], 1)[g], np.tile((0, 0, 1), (g.sum(), 1)))
    # the flap over the top
    lo, hi = -.30, down(-.09); fa, fs, fh = .612, (lo + hi) / 2, (hi - lo) / 2; F0, FT = .021, .036
    sheet('flap', main, 0, fs, fa, fh, .19, F0, FT, groove=.050, soft=.012)
    sew('flapsew', thread, 0, fs, fa, fh, .19, F0 + FT + .0045, .050, upto=-.12)
    top = F0 + FT + .010
    for sx in (-1, 1):
        cx = .325 * sx; lo, hi = -.30, down(-.295); a, s, b = .062, (lo + hi) / 2, (hi - lo) / 2; T = .026
        sheet('strap', trim, cx, s, a, b, .060, top, T, groove=.015, soft=.004)
        sew('strapsew', thread, cx, s, a, b, .060, top + T + .0005, .015, upto=-.12, length=.019, gap=.012, r=.0040)
        st = top + T
        # the loop below, the brass buckle and its pin
        sheet('loop', trim, cx, down(-.178), .078, .027, .012, st - .012, .036, n=16, soft=.002)
        X, S = outline(cx, down(-.045), .096, .088, .034, 0, 20); P = path(X, S, st + .014); P = P[np.r_[True, np.linalg.norm(np.diff(P, axis=0), axis=1) > 1e-6]][:-1]
        tube('buckle', brass, P, .0185, closed=True, J=28)
        q = np.linspace(down(.045), down(-.142), 24); P = path(np.full(24, cx), q, st + .017 + .016 * np.sin(np.linspace(0, math.pi, 24)) + np.linspace(0, .012, 24)); tube('pin', brass, P, np.r_[[.0135] * 21, .012, .009, .004])
        tube('eye', hole, path(np.full(2, cx), np.full(2, down(-.246)), np.array([st, st + .0052])), .0095, up=(1, 0, 0))
        # the handle's tab with a rivet, and its ring
        hx = .185 * sx; y0 = H + top + .0
        sheet('tab', trim, hx, -.10, .052, .085, .03, F0 + FT + .006, .020, groove=None, n=16)
        a = np.linspace(0, 2 * math.pi, 48, endpoint=False); rx, ry = .050, .046
        P = np.stack([hx + rx * np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .7, y0 + .040 + ry * np.sign(np.sin(a)) * np.abs(np.sin(a)) ** .7, np.zeros(48)], 1); tube('ring', brass, P, .0135, closed=True)
    # the rolled handle
    a = np.linspace(math.pi, 0, 80); y0 = H + top + .072
    P = np.stack([.185 * np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .62, y0 + .185 * np.abs(np.sin(a)) ** .80, np.zeros(80)], 1)
    w = np.sin(np.linspace(0, math.pi, 80)); tube('handle', trim, P, .024 + .019 * np.clip(w * 1.5 - .25, 0, 1) ** .7, flat=1.05)
    for sx in (-1, 1): tube('cuff', brass, [(.185 * sx, y0 - .012 + k * .011, 0) for k in range(5)], [.027, .031, .031, .031, .027])
def place(rx, ry, at, size):
    M = Matrix.Translation(at) @ Matrix.Rotation(R(rx), 4, 'X') @ Matrix.Rotation(R(ry), 4, 'Y') @ Matrix.Scale(size, 4)
    for o in sc.objects:
        if o.type == 'MESH' and o.name.split('.')[0] not in ('tile', 'paper', 'corner'): o.matrix_world = M
def paper():
    w, h, k, r = .77, .99, .42, .10; P = []
    def arc(cx, cy, a0, a1, q=r, n=16): P.extend((cx + q * math.cos(R(a0 + (a1 - a0) * i / n)), cy + q * math.sin(R(a0 + (a1 - a0) * i / n))) for i in range(n + 1))
    arc(w - r, -h + r, -90, 0); e = .04; arc(w - e, h - k - e * .414, 0, 45, e, 6); arc(w - k - e * .414, h - e, 45, 90, e, 6); arc(-w + r, h - r, 90, 180); arc(-w + r, -h + r, 180, 270)
    n = len(P); T = .03; v = [(x, y, z) for z in (-T, 0) for x, y in P]; f = [list(range(n))[::-1], [n + i for i in range(n)]] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    m = Mat('paper', Roughness=.5, Coat_Weight=.15); t = m.n('TexCoord'); s = m.n('SeparateXYZ'); m.l(t.outputs['Object'], s.inputs[0]); g = m.n('MapRange'); g.inputs[1].default_value = -1; m.l(s.outputs[1], g.inputs[0])
    m.l(m.mix(g.outputs[0], lin('dfe7f5'), lin('fbfcff')), m.b.inputs['Base Color'])
    o = mesh('paper', v, f, m.m, smooth=False); b = o.modifiers.new('b', 'BEVEL'); b.width = .008; b.segments = 3; b.limit_method = 'ANGLE'
    N = 24; v = []; f = []; q = .09     # the folded corner, rounded where it lies on the sheet
    for i in range(N + 1):
        for j in range(N + 1):
            a, b_ = i / N * k, j / N * (k - i / N * k); 
            if a < q and b_ < q:
                dx, dy = q - a, q - b_; l = max(dx, dy) / max(math.hypot(dx, dy), 1e-9); a2, b2 = q - dx * l, q - dy * l
            else: a2, b2 = a, b_
            t = (k - a2 - b2) / k; v.append((w - k + a2, h - k + b2, .004 + .055 * math.sin(math.pi * min(t, 1) * .75)))
    f = [(i * (N + 1) + j, (i + 1) * (N + 1) + j, (i + 1) * (N + 1) + j + 1, i * (N + 1) + j + 1) for i in range(N) for j in range(N)]
    c = Mat('corner', Base_Color=lin('c9d9f4'), Roughness=.45); o = mesh('corner', v, f, c.m); s = o.modifiers.new('s', 'SOLIDIFY'); s.thickness = .008
def awning():
    # a shop's awning along the top: cloth stripes that fall forward and end in round tongues
    n, W0, J, K = 7, 1.86, 24, 30; w = W0 / n
    for i in range(n):
        x0 = -W0 / 2 + i * w; V = []; F = []
        for k in range(K + 1):
            v = k / K
            for j in range(J + 1):
                u = j / J; c = 2 * u - 1
                y = .905 - .40 * v ** 1.15; z = .20 + .62 * math.sin(v * math.pi / 2) ** .9
                if v > .80:                              # the tongue hangs straight down
                    q = (v - .80) / .20; y0 = .905 - .40 * .80 ** 1.15; z = .20 + .62 * math.sin(.80 * math.pi / 2) ** .9 + .05 * math.sin(q * math.pi / 2)
                    y = y0 - q * (.05 + .125 * math.sqrt(max(0, 1 - c * c)))
                V.append((x0 + w * u, y, z + .022 * (1 - c * c)))
        for k in range(K):
            for j in range(J):
                a = k * (J + 1) + j; F.append((a, a + J + 1, a + J + 2, a + 1))
        m = bpy.data.materials.new('cloth'); m.use_nodes = True; b = m.node_tree.nodes['Principled BSDF']
        b.inputs['Base Color'].default_value = lin('f4f6fb' if i % 2 else 'e5383b'); b.inputs['Roughness'].default_value = .62
        b.inputs['Sheen Weight'].default_value = .25
        o = mesh('awning', V, F, m); s = o.modifiers.new('s', 'SOLIDIFY'); s.thickness = .02; s.offset = 0
        e = o.modifiers.new('b', 'BEVEL'); e.width = .006; e.segments = 3
def store():
    studio('studio_small_09', .55, 330, 40); tile('2f7bf0', '0d2f94'); satchel(); place(14, -24, (-.005, -.270, .46), 1.02); awning()
if SCENE == 'atelier': atelier()
elif SCENE == 'store': store()
elif SCENE == 'satchel':
    studio('studio_small_09', .55, 330, 40); tile('2f7bf0', '0d2f94'); satchel(); place(14, -24, (-.005, -.130, .46), 1.19)
else:
    studio('studio_small_09', .55, 300, 40); paper(); satchel(); place(14, -24, (-.01, -.22, .34), .93)
bpy.ops.render.render(write_still=True)
