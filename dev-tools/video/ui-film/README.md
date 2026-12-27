# The MAN interface film

`film.js` draws MAN's interface itself: `render(t)` puts every part where it belongs at second `t`.
Times are bars and sixteenths of the song (140 BPM): `T(bar, sixteenth)`.

- `make.sh SONG.mp3 OUT.mp4 WORKDIR`: the whole film, 3840x2160 at 60 frames a second (about 20 minutes; WORKDIR in /tmp).
- `still.py OUT.png COLUMNS SCALE 8:3 12:0 ...`: a sheet of stills at those bars.
- `render.py`: draws the frames with headless Firefox (Marionette).

`a/` is not in git: MAN's own artwork copied from an image (`app` and `fold`: scalable icons, `sym`: symbolic icons,
`bg`: /usr/share/backgrounds/man, `cursor.svg`: MAN-Cursors default, `AdwaitaSans-Regular.ttf`).
The song is not in git either: ODESZA, "Loyal", from 20.62 s. It is copyrighted; publishing needs a licence.
