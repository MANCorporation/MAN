# trailer-laptop.py — the 3D laptop shots of the MAN trailer, built from
# scratch in Blender (no downloaded models): a generic laptop in MAN navy
# aluminium with the MAN arch on the lid, on black, lit like a product film.
#
#   blender -b --factory-startup -P dev-tools/video/trailer-laptop.py -- SHOT OUTDIR SCREEN.png LOGO.png [--draft]
#
# SHOT: s1 (macro slide along the closed edge), s2 (turntable, lid logo),
# s3 (lid opens, screen wakes), s4 (push into the screen: the last frame shows
# exactly the 1920x1080 screen, so the cut to real footage is invisible),
# s5 (pull back out of the screen). 4 s each at 30 fps -> OUTDIR/SHOT/####.png
import math, os, sys
import bpy, bmesh
from mathutils import Vector

argv = sys.argv[sys.argv.index('--') + 1:]
SHOT, OUT, SCREEN, LOGO = argv[:4]
DRAFT = '--draft' in argv
FPS, SECONDS = 30, 4
NF = FPS * SECONDS

# laptop size (m): 16:9 screen 0.288 x 0.162
W, D = 0.312, 0.214          # footprint
HB, HL = 0.0105, 0.0055      # base and lid thickness
RC = 0.013                   # corner radius
SW, SH = 0.288, 0.162        # screen
OPEN = math.radians(-112)    # open lid angle (about X at the hinge)

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
if os.environ.get('GPU') == '1':          # same settings, rendered on the NVIDIA card (CUDA)
    cp = bpy.context.preferences.addons['cycles'].preferences
    cp.compute_device_type = 'CUDA'
    cp.get_devices()
    for d in cp.devices:
        d.use = d.type == 'CUDA'
    sc.cycles.device = 'GPU'
sc.cycles.samples = 10 if DRAFT else int(os.environ.get('SAMPLES', '32'))
sc.cycles.use_denoising = True
sc.cycles.denoiser = 'OPENIMAGEDENOISE'
sc.cycles.use_adaptive_sampling = True
sc.cycles.adaptive_threshold = 0.02
sc.cycles.max_bounces = 4
sc.cycles.diffuse_bounces = 2
sc.cycles.glossy_bounces = 3
sc.cycles.transmission_bounces = 2
sc.cycles.caustics_reflective = False
sc.cycles.caustics_refractive = False
sc.render.use_persistent_data = True
sc.render.resolution_x, sc.render.resolution_y = (640, 360) if DRAFT else (1920, 1080)
sc.render.use_overwrite = False      # keep frames already rendered (resume)
sc.render.fps = FPS
sc.frame_start, sc.frame_end = 1, NF
sc.render.use_motion_blur = not DRAFT
sc.render.motion_blur_shutter = 0.4
sc.view_settings.view_transform = 'AgX'
sc.view_settings.look = 'AgX - Medium High Contrast'
sc.render.image_settings.file_format = 'PNG'
sc.render.filepath = os.path.join(OUT, SHOT, '')
world = bpy.data.worlds.new('black')
world.use_nodes = True
world.node_tree.nodes['Background'].inputs['Color'].default_value = (0, 0, 0, 1)
world.node_tree.nodes['Background'].inputs['Strength'].default_value = 0
sc.world = world


# ── materials ──
def principled(name, color, metal=0.0, rough=0.5, **kw):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value = (*color, 1)
    b.inputs['Metallic'].default_value = metal
    b.inputs['Roughness'].default_value = rough
    for k, v in kw.items():
        b.inputs[k].default_value = v
    return m, b


ALU, _ = principled('alu', (0.085, 0.11, 0.19), metal=1.0, rough=0.3)
ALU_DARK, _ = principled('alu-dark', (0.05, 0.06, 0.08), metal=1.0, rough=0.35)
KEY, _ = principled('key', (0.006, 0.007, 0.01), rough=0.75, **{'Specular IOR Level': 0.12})
PAD, _ = principled('pad', (0.075, 0.095, 0.16), metal=1.0, rough=0.45)
BEZEL, _ = principled('bezel', (0.003, 0.003, 0.004), rough=0.12)
PORT, _ = principled('port', (0.0, 0.0, 0.0), rough=1.0, **{'Specular IOR Level': 0.0})

# screen: the MAN desktop glowing through glass
SCR, sb = principled('screen', (0, 0, 0), rough=0.06)
nt = SCR.node_tree
tex = nt.nodes.new('ShaderNodeTexImage')
tex.image = bpy.data.images.load(os.path.abspath(SCREEN))
tex.interpolation = 'Cubic'
nt.links.new(tex.outputs['Color'], sb.inputs['Emission Color'])
sb.inputs['Emission Strength'].default_value = 1.0
SCREEN_POWER = sb.inputs['Emission Strength']

# lid logo: the MAN arch, polished, with a faint MAN-green glow
LOGOM, lb = principled('logo', (0.85, 0.9, 0.95), metal=1.0, rough=0.08)
lt = LOGOM.node_tree
ltex = lt.nodes.new('ShaderNodeTexImage')
ltex.image = bpy.data.images.load(os.path.abspath(LOGO))
lb.inputs['Emission Color'].default_value = (0.15, 0.9, 0.45, 1)
lb.inputs['Emission Strength'].default_value = 0.6
lt.links.new(ltex.outputs['Alpha'], lb.inputs['Alpha'])


# ── geometry ──
def rrect(name, w, d, h, r, mat, bevel=0.0018, seg=12):
    """Rounded-rectangle slab, bottom at z=0, centred in x/y."""
    bm = bmesh.new()
    pts = []
    for cx, cy, a0 in ((w / 2 - r, d / 2 - r, 0), (-w / 2 + r, d / 2 - r, 90),
                       (-w / 2 + r, -d / 2 + r, 180), (w / 2 - r, -d / 2 + r, 270)):
        for i in range(seg + 1):
            a = math.radians(a0 + 90 * i / seg)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    vs = [bm.verts.new((x, y, 0)) for x, y in pts]
    f = bm.faces.new(vs)
    ext = bmesh.ops.extrude_face_region(bm, geom=[f])
    bmesh.ops.translate(bm, vec=(0, 0, h), verts=[v for v in ext['geom'] if isinstance(v, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    ob.data.materials.append(mat)
    if bevel:
        m = ob.modifiers.new('bevel', 'BEVEL')
        m.width, m.segments, m.limit_method = bevel, 4, 'ANGLE'
    for p in ob.data.polygons:
        p.use_smooth = True
    return ob


def box(name, size, loc, mat, parent=None, bevel=0.0):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc)
    ob = bpy.context.object
    ob.name = name
    ob.scale = size
    ob.data.materials.append(mat)
    if bevel:
        m = ob.modifiers.new('bevel', 'BEVEL')
        m.width, m.segments = bevel, 3
    if parent:
        ob.parent = parent
    return ob


root = bpy.data.objects.new('laptop', None)
bpy.context.collection.objects.link(root)

base = rrect('base', W, D, HB, RC, ALU)
base.parent = root
# keyboard: 6 rows of keys, trackpad, speaker strips
kw, kgap, rows = 0.0158, 0.0019, 6
cols = 14
x0 = -(cols * kw + (cols - 1) * kgap) / 2 + kw / 2
for r in range(rows):
    for c in range(cols):
        w = kw
        if r == 5 and c == 6:      # space bar spans 5 keys
            w = 5 * kw + 4 * kgap
        elif r == 5 and 6 < c < 11:
            continue
        x = x0 + c * (kw + kgap) + (w - kw) / 2
        y = 0.064 - r * (kw * (0.62 if r == 0 else 1) + kgap) + (0.003 if r == 0 else 0)
        box(f'key{r}_{c}', (w, kw * (0.62 if r == 0 else 1), 0.0012), (x, y, HB + 0.0003), KEY, root, bevel=0.0009)
pad = rrect('pad', 0.125, 0.075, 0.0004, 0.008, PAD, bevel=0)
pad.location = (0, -0.058, HB - 0.0001)
pad.parent = root
for sx in (-1, 1):
    box(f'port{sx}', (0.0005, 0.009, 0.0032), (sx * (W / 2 + 0.0001), 0.035, HB / 2), PORT, root, bevel=0.0012)
    box(f'port{sx}b', (0.0005, 0.009, 0.0032), (sx * (W / 2 + 0.0001), 0.020, HB / 2), PORT, root, bevel=0.0012)
hinge = box('hingebar', (W * 0.72, 0.006, 0.006), (0, D / 2 - 0.003, HB + 0.001), ALU_DARK, root, bevel=0.0028)

# the lid turns about an empty on the back edge; it is modelled closed
# (lying on the base, screen side down)
pivot = bpy.data.objects.new('pivot', None)
bpy.context.collection.objects.link(pivot)
pivot.parent = root
pivot.location = (0, D / 2, HB + 0.0014)
lid = rrect('lid', W, D, HL, RC, ALU)
lid.parent = pivot
lid.location = (0, -D / 2, 0)
bez = rrect('bezel', W - 0.004, D - 0.004, 0.0002, RC - 0.002, BEZEL, bevel=0)
bez.parent = pivot
bez.location = (0, -D / 2, -0.00015)
bpy.ops.mesh.primitive_plane_add(size=1)
scr = bpy.context.object
scr.name = 'screen'
scr.scale = (SW, SH, 1)
scr.rotation_euler = (math.pi, 0, 0)               # faces the base when closed, image upright when open
scr.parent = pivot
scr.location = (0, -D / 2 - 0.004, -0.0002)
scr.data.materials.append(SCR)
bpy.ops.mesh.primitive_plane_add(size=1)
logo = bpy.context.object
logo.name = 'lidlogo'
logo.scale = (0.05, 0.05, 1)
logo.parent = pivot
logo.location = (0, -D / 2, HL + 0.0002)
logo.data.materials.append(LOGOM)

# screen centre target (follows the lid)
target = bpy.data.objects.new('screen-centre', None)
bpy.context.collection.objects.link(target)
target.parent = pivot
target.location = (0, -D / 2 - 0.004, -0.0003)


# ── lights: soft top, two rim strips, a sweeping highlight ──
def area(name, loc, rot, size, power, shape='RECTANGLE', sy=None, color=(1, 1, 1)):
    d = bpy.data.lights.new(name, 'AREA')
    d.shape = shape
    d.size = size
    if sy:
        d.size_y = sy
    d.energy = power
    d.color = color
    ob = bpy.data.objects.new(name, d)
    bpy.context.collection.objects.link(ob)
    ob.location = loc
    ob.rotation_euler = rot
    return ob


area('top', (0, 0.05, 0.9), (0, 0, 0), 0.9, 14)
area('rimL', (-0.75, 0.55, 0.32), (math.radians(70), 0, math.radians(-125)), 1.4, 120, sy=0.08, color=(0.75, 0.85, 1))
area('rimR', (0.75, 0.55, 0.3), (math.radians(70), 0, math.radians(125)), 1.4, 90, sy=0.08, color=(0.8, 0.88, 1))
sweep = area('sweep', (-0.6, -0.5, 0.25), (math.radians(65), 0, math.radians(-40)), 1.0, 0, sy=0.05)

cam_d = bpy.data.cameras.new('cam')
cam = bpy.data.objects.new('cam', cam_d)
bpy.context.collection.objects.link(cam)
sc.camera = cam
cam_d.sensor_fit = 'HORIZONTAL'
cam_d.sensor_width = 36
cam_d.clip_start = 0.002
aim = bpy.data.objects.new('aim', None)
bpy.context.collection.objects.link(aim)
tr = cam.constraints.new('TRACK_TO')
tr.target, tr.track_axis, tr.up_axis = aim, 'TRACK_NEGATIVE_Z', 'UP_Y'


def key(ob, path, frame, value):
    """Keyframe (Blender's default Bezier keys ease in and out)."""
    setattr(ob, path, value)
    ob.keyframe_insert(path, frame=frame)


def power(ob_input, frame, v):
    ob_input.default_value = v
    ob_input.keyframe_insert('default_value', frame=frame)


def dof(dist, fstop):
    cam_d.dof.use_dof = True
    cam_d.dof.focus_object = aim
    cam_d.dof.aperture_fstop = fstop


# ── the shots ──
if SHOT == 's1':        # macro: glide along the closed front edge, a highlight runs along it
    pivot.rotation_euler = (0, 0, 0)
    cam_d.lens = 70
    key(cam, 'location', 1, Vector((-0.34, -0.22, 0.045)))
    key(cam, 'location', NF, Vector((-0.33, 0.10, 0.03)))
    key(aim, 'location', 1, Vector((-0.156, -0.06, 0.006)))
    key(aim, 'location', NF, Vector((-0.156, 0.045, 0.006)))
    dof(0, 2.8)
    sweep.data.energy = 45
    bpy.data.lights['top'].energy = 5
    key(sweep, 'location', 1, Vector((-0.6, -0.7, 0.3)))
    key(sweep, 'location', NF, Vector((-0.6, 0.5, 0.3)))
    SCREEN_POWER.default_value = 0
elif SHOT == 's2':      # turntable, high angle: the lid with its MAN arch
    pivot.rotation_euler = (0, 0, 0)
    key(root, 'rotation_euler', 1, Vector((0, 0, math.radians(35))))
    key(root, 'rotation_euler', NF, Vector((0, 0, math.radians(-15))))
    cam_d.lens = 50
    cam.location = (0, -0.48, 0.42)
    aim.location = (0, 0, 0.005)
    dof(0, 5.6)
    sweep.data.energy = 60
    key(sweep, 'location', 1, Vector((-0.8, -0.4, 0.5)))
    key(sweep, 'location', NF, Vector((0.8, -0.4, 0.5)))
    SCREEN_POWER.default_value = 0
elif SHOT == 's3':      # side view: the lid opens, the screen wakes
    root.rotation_euler = (0, 0, math.radians(-62))
    key(pivot, 'rotation_euler', 1, Vector((0, 0, 0)))
    key(pivot, 'rotation_euler', int(NF * 0.12), Vector((0, 0, 0)))
    key(pivot, 'rotation_euler', int(NF * 0.85), Vector((OPEN, 0, 0)))
    power(SCREEN_POWER, int(NF * 0.45), 0)
    power(SCREEN_POWER, int(NF * 0.9), 1.0)
    cam_d.lens = 45
    key(cam, 'location', 1, Vector((-0.55, -0.30, 0.09)))
    key(cam, 'location', NF, Vector((-0.50, -0.36, 0.12)))
    key(aim, 'location', 1, Vector((0, 0.0, 0.012)))
    key(aim, 'location', NF, Vector((0, 0.02, 0.085)))
    dof(0, 4.0)
elif SHOT in ('s4', 's5'):  # push into / pull out of the screen
    pivot.rotation_euler = (OPEN, 0, 0)
    bpy.context.view_layer.update()
    c = target.matrix_world.translation.copy()
    n = (target.matrix_world.to_3x3() @ Vector((0, 0, -1))).normalized()  # screen normal (towards the viewer)
    cam_d.lens = 50
    fill = SW * cam_d.lens / cam_d.sensor_width           # distance where the screen fills the frame
    near = c + n * fill
    far = c + n * 0.62 + Vector((0.42, 0, 0.18)) if SHOT == 's4' else c + n * 0.66 + Vector((-0.45, 0, 0.22))
    aim_far = c + Vector((0, 0, -0.05))
    if SHOT == 's4':
        key(cam, 'location', 1, far)
        key(cam, 'location', NF, near)
        key(aim, 'location', 1, aim_far)
        key(aim, 'location', NF, c)
    else:
        key(cam, 'location', 1, near)
        key(cam, 'location', NF, far)
        key(aim, 'location', 1, c)
        key(aim, 'location', NF, aim_far)
    cam_d.dof.use_dof = False

os.makedirs(os.path.join(OUT, SHOT), exist_ok=True)
STILL = [int(a.split('=')[1]) for a in argv if a.startswith('--still=')]
if STILL:
    sc.frame_set(STILL[0])
    sc.render.filepath = os.path.join(OUT, SHOT, f'still{STILL[0]:04}.png')
    bpy.ops.render.render(write_still=True)
else:
    bpy.ops.render.render(animation=True)
