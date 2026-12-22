# man-desktop-shell: MAN's Dock, Blur, Window Tiling and system dialog look

`build.py SOURCES debs/man-desktop-shell_1.14_all.deb` turns two GPL GNOME Shell programs (Blur, Window Tiling) into
parts of MAN: names, settings schemas (`com.man.desktop.*`), D-Bus names and menus become MAN's,
their preference windows are removed, and Settings has the options (`cc-man-tweaks.c`, Appearance
and Multitasking). `check_no_names` fails the build if a name is left outside license files.
Their licenses stay in force: each folder keeps `COPYING`, `NOTICE` and the upstream copyright
comments, and `THIRD-PARTY-NOTICES.md` names them. Never remove those; source must stay available.

They still load through GNOME Shell's extension loader (system extensions in
`/usr/share/gnome-shell/extensions`), as that is the only supported way to change the Shell without
carrying patches to it. The image hides the Extensions app. `man-look` is MAN's own stylesheet.

`man-dock/` is MAN's own dock, written for MAN. On the desktop it shows a second copy of the Shell's
own dash (same icons, menus and look, see-through for the blur), hides when a window is in its way and
comes back at the screen edge (no pressure: VMs, tablets and touchscreens cannot do that). In the
Activities view it fades away and the Shell's dash, untouched, shows in the same place: the view
lays itself out as without a dock, also in always-show mode (`_updateWorkAreaBox`).

MAN's other changes beyond names: the dock's blur
is live (`static-blur=false`), and Window Tiling is off until turned on in Settings.

`upstream/` (in git despite `*.tar.gz` being ignored, because the source offer needs it; made from these sources):
- `blur-my-shell` https://github.com/aunetx/blur-my-shell `309ebdca21`
- `tilingshell` https://github.com/domferr/tilingshell tag 18.0 (TypeScript source)
- `tilingshell-release`: its release zip of 18.0, which `build.py` uses

The default blur is stronger (radius 60 instead of 30).

1.6: MAN Login shows an account without a picture as its initials on a colour
(the colour Settings picks: `g_str_hash(username) % 9`) everywhere the Shell
draws an Avatar. `update()` is guarded: setting a style makes the Shell call
it again at once.

1.7: **MAN Glass** (`man-glass/`, MAN's own): the glass look, like Aero on Windows.
- `man-glass-check` (man-glass-check.service, every start, before the login screen)
  decides whether this computer is fast enough: real graphics driver (amdgpu, nvidia,
  xe, asahi, i915 from Skylake on), at least ~6 GB memory and 4 processors; virtual
  machines, software graphics, radeon/nouveau and old Intel chips get "no". Writes
  /var/lib/man/glass-capable (yes/no, reason code, details) and the app lists
  /var/lib/man/glass-apps (libadwaita apps) and glass-opaque-apps (GTK 3 / Qt / SDL
  programs: nothing is blurred behind them).
- `com.man.desktop.glass` `mode` auto/on/off (Settings → Appearance → Glass Effects),
  `see-through-windows`, `animations`.
- Glass on: `.man-glass` on the Shell's uiGroup (stylesheet: tinted glass with a light top
  rim on the top bar, menus, Quick Settings, notifications, pop-ups, switchers, dialogs,
  app folders and the desktop dock; no shadows, MAN Blur would blur them as a box),
  MAN Blur enabled, also behind app windows (enable-all with the opaque list), a MAN
  block in ~/.config/gtk-4.0/gtk.css with see-through libadwaita colours, softer
  open/close animations (per-actor ease() wrapper: the Shell's handlers are bound
  before extensions load). Never the Activities view or its dash.
- Glass off: MAN Blur disabled (nothing blurs), the gtk.css block removed, dock solid.
  Apps read gtk.css only at start (a theme change does not reload it): windows opened
  while glass was on keep their blur until they close, then MAN Blur stops.
- man-look adds man-glass to enabled-extensions for accounts with their own list.

## MAN Cursors (1.9)

`man-cursors/make-cursors.py` draws MAN's mouse pointers with cairo (white
rounded shapes, MAN navy outline, soft shadow; busy = ring with a turning MAN
blue arc) and build.py puts the theme in `/usr/share/icons/MAN-Cursors`:
`cursors_scalable/NAME/` (SVG + metadata.json: GNOME Shell 51 draws the pointer
itself from these and ignores Xcursor files) and `cursors/` (Xcursor, 24-96 px,
for X11 and other programs). Default via the gschema override and, for the
login screen, `login-system/96-man-login`. `--sheet OUT.png` shows them all.

## 1.10 (2026-12-08): status pills in the MAN Bar

`man-bar/pills.js`: what is playing (the cover, downloaded once into
~/.cache/man-bar/covers if it is a web address, or the player's app icon; the pill
glows in the cover's most vivid colour), the next alarm within 12 hours (amber),
running and paused timers (blue) and the stopwatch (teal) from MAN's Clocks
(see ../README.md), and screen recording (red, with the time; GNOME's own
recording indicator is taken out of the bar while the extension runs; a click stops
the recording; apps recording through the portal count too). Keys `show-clocks`
and `show-recording` in com.man.desktop.bar (no Settings rows yet). Includes MAN
Cursors from 1.9. Test VM helpers: dev-tools/vm/bar/ (filmvm.sh, reinstall.sh,
mpris-mock.py).

## 1.11 (2026-12-09): the small player

A click on the song pill opens a small player above (or below) it: the cover, the song,
artist and album, the app that plays it (a click there brings its window), where in the
song (drag or click to jump; the bar asks the player once a second while it is open and
counts in between, and follows its Seeked signal), and previous / play-pause / next.
It is tinted with the cover's colour and keeps the bar shown while it is open (it is a
menu of the panel's menu manager). A middle click on the pill plays or pauses as before.
When an app has its own MPRIS player (like Verse), the one WebKit makes by itself for its
page (`org.mpris.MediaPlayer2.APP.Sandboxed.instance-N`) is not shown, so the song
shows once, with the app's own title and buttons.

1.13: **MAN Widgets** (`man-widgets/`, MAN's own): the sidebar of glass and the places of the widgets.
The widgets themselves are windows of `src/man-widgets/` (package man-widgets, API in `WIDGETS.md`);
this part keeps their windows out of every list, lays the sidebar out in pages and does the dragging.
Pitfalls: `trackChrome` throws on parameters it does not know (GNOME 51 has only `trackFullscreen` and
`affectsStruts`); a GTK window with `resizable: false` never gets smaller again, so the host uses size
hints; WebKit 2.54 without compositing forgets see-through pages when a part of them changes.
Also in 1.13: Copy Text in the screenshot tool (`src/man-copy-text/`), and Quick Look stays centred.

Security fixes between two .upd files come from `src/man-security-updates/` (its rules are at the top
of the program), with a switch in Settings -> Updates (`man-security-updates.patch`).

1.14: the bar shows plugged-in drives and the Trash next to the apps (`man-bar/places.js`; words from
Files' own translations; Files empties the Trash and asks first; two switches in Settings -> MAN Bar).
Notifications have their navy glass again: GNOME 51 gives a banner both `.notification-banner` and
`.message`, and the faint card style won.
