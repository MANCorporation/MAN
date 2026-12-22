# Making widgets for MAN

A widget is a small web page. If you can write a little HTML, CSS and JavaScript, you can
make one. It lives in the sidebar or anywhere on the desktop, and you can share it as one
`.widget` file.

## Your first widget

```bash
man-widget new Hello        # makes a folder with a working widget
man-widget run Hello        # puts it on your desktop; save a file and it reloads
man-widget pack Hello       # makes com.example.hello-1.0.widget to share
```

Double-click a `.widget` file to install it.

## widget.json

```json
{
  "api": 1,
  "id": "com.example.hello",
  "name": "Hello",
  "description": "Says hello.",
  "author": "Your name",
  "version": "1.0",
  "main": "index.html",
  "icon": "icon.svg",
  "size": {
    "sidebar": { "height": 120 },
    "desktop": { "width": 280, "height": 200 }
  },
  "permissions": {
    "network": ["api.example.com", "*.example.org"],
    "media": true,
    "system": true
  },
  "settings": [
    { "key": "who", "type": "text", "label": "Say hello to", "default": "MAN" }
  ]
}
```

- **id**: small letters, dots between the parts, yours alone. An update keeps the same id.
- **size**: in the sidebar every widget is 188 wide; you choose the height. On the desktop
  you choose both. A widget changes size when it is dragged in or out.
- **permissions**: ask only for what you need. People see the list before they install.
- **settings**: MAN makes the settings window for you. Types: `text`, `switch`, `number`
  (`min`, `max`, `step`), `choice` (`"choices": [["value", "Label"], …]`), `folder` (a folder
  of pictures) and `place` (a town; needs `geocoding-api.open-meteo.com` in `network`).

## The look

```html
<link rel="stylesheet" href="/man/theme.css">
<div class="man-tile">…</div>
```

gives you a tile of MAN's liquid glass, with its fonts and buttons. The desktop draws the
real glass behind the tile, the same as the MAN Bar's: the wallpaper frosted, light bent
at the edge. Do not paint your own gloss or shadows over it.

- `man-tile` fills the widget. For another shape, put `man-glass` on any element: the glass
  takes its size and its `border-radius` (`50%` makes it round). One per widget.
- The page is see-through everywhere else, so a widget needs no tile at all.
- `<html>` has `data-place="sidebar"` or `"desktop"`, and `data-glass="on"` or `"off"` (off on
  slow computers: the tile is solid then).
- Colours: `var(--man-accent)` is the user's, `--man-dim` for less important text,
  `--man-fill` and `--man-fill-more` for areas on the glass, `--man-line` for thin lines.
- For lively movement, `transition: transform .3s var(--man-spring)`. Move things with
  `transform` and `opacity`: that stays smooth.

## The `man` object

| | |
|---|---|
| `man.settings` | the user's settings, like `man.settings.who` |
| `man.on('settings', f)` | they changed |
| `man.place`, `man.on('place', f)` | `'sidebar'` or `'desktop'`; it was moved |
| `man.on('accent', f)` | the accent colour changed |
| `man.locale` | the user's language, like `'cs'`, for `toLocaleString()` |
| `man.t('Hello')` | your translation (see below); also `<span data-t="Hello">` |
| `await man.storage.get(key)`, `.set(key, value)` | remembers things (1 MB) |
| `await man.fetch(url, {method, headers, body})` | a web address from `network`: `.ok`, `.status`, `.json()`, `.text()` |
| `man.on('media', f)` | what is playing: `{title, artist, album, cover, playing}` or `null` (needs `media`) |
| `man.media.playPause()`, `.next()`, `.previous()`, `.open()` | the player's buttons (needs `media`) |
| `man.on('system', f)` | every 2 seconds: `{cpu: 0…1, memory: {used, total}, disk: {used, total}, battery: {level, charging}}` (needs `system`) |
| `await man.pictures(key)`, `man.picture(key, name)` | the pictures of a `folder` setting; one as an image address |
| `man.open(url)` | opens a web page in the browser |
| `man.resize(height)` | changes the widget's height |
| `man.openSettings()` | opens the settings window |

The user drags a widget by any part of it, buttons too: held and moved is a drag, a
click stays a click. Fields and text that is being written keep the mouse. Put
`data-no-drag` on other things that need the mouse, like a drawing area.

Keep your own buttons out of the top right corner (about 54 × 26): MAN's settings and
remove buttons show there while the pointer is over the widget.

## Languages

Put translations in `locales/`, one file per language, with your English text as the key:

`locales/cs.json`: `{ "Hello": "Ahoj", "Says hello.": "Pozdraví." }`

They are used for `man.t()`, and for the name, description and settings labels.

## What a widget cannot do

Each widget runs in its own sandbox. It cannot read your files, use websites it did not
name, load scripts from the internet, open windows, or see other widgets. Everything has to
be in the package (up to 50 MB).
