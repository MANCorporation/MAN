# The MAN interface film

The interface of MAN is drawn by code: `render(t)` puts every part where it belongs at second `t`.
Times are bars and sixteenths of the song (140 BPM): `T(bar, sixteenth)`.

- `parts.js`: MAN's bar, windows, Launcher, Verse, widgets and the Navy Glass (shared)
- `film.html` + `film.js`: the wide film. `reel.html` + `reel.js`: the vertical one. `thumb.html` + `thumb.js`: thumbnails (`?p` = vertical)
- `make.sh film|reel SONG.mp3 OUT.mp4 WORKDIR`: a whole film at 60 frames a second (about 30 minutes; WORKDIR in /tmp)
- `still.py OUT.png COLUMNS SCALE 8:3 12:0 ...`: a sheet of stills at those bars. Vertical: `PAGE=reel.html SIZE=1080x1920 BAR0=8`
- `render.py`: draws the frames with headless Firefox (Marionette)

Navy Glass: Firefox's `backdrop-filter` does not blur properly here, so each pane holds a blurred copy of the
wallpaper (`a/bg/*-blur*.png`), put over the real one with `getBoxQuads` in every frame, also when tilted.
What is inside a tilted layer needs `zoom: 2`, or it gets soft.

`a/` is not in git: MAN's own artwork copied from an image (`app` and `fold`: scalable icons, `sym`: symbolic icons,
`bg`: /usr/share/backgrounds/man, `cursor.svg`: MAN-Cursors default, `AdwaitaSans-Regular.ttf`). The blurred ones:
crop to 1920x1080 (or 1080x1920), `gblur=sigma=15`, saturation 1.3 to 1.4.
The song is not in git either: ODESZA, "Loyal", from 20.62 s (vertical: 34.33 s). It is copyrighted; publishing needs a licence.
